//! `cargo xtask requirements-trace-daily`: runs the daily requirements traceability checks
//! (`mise run trace-requirements` and `mise run check-attractor-spec-sections`), publishes a Japanese Markdown table
//! to `GITHUB_STEP_SUMMARY`, and manages an automated GitHub issue on failure/recovery
//! (`.github/workflows/requirements-trace-daily.yml`).
//!
//! All policy decisions live in `fraktory_tool_decision::workflow::requirements_trace_daily`. This module is the thin
//! I/O shell: it invokes `mise`, queries and mutates GitHub issues via `gh`, and enforces Fail Closed on missing
//! repository configuration or GitHub API failures.

use std::{
  env,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use fraktory_tool_decision::workflow::requirements_trace_daily::{
  decide, is_managed_issue, DailyInput, IssueAction, MANAGED_ISSUE_MARKER,
};
use quint_lean::Json;

use crate::{ci::step_summary, command, quint_lean::repository_root};

const USAGE: &str = "使い方: cargo xtask requirements-trace-daily [--root <ディレクトリ>] [--repo <owner/name>] \
                     [--run-url <URL>] [--dry-run]";
const DEFAULT_REPOSITORY: &str = "ideo-plus/fraktory";
const ISSUE_TITLE: &str = "日次の要求トレーサビリティ検査が破綻しています（requirements-trace-daily）";
const EXCERPT_MAX_CHARS: usize = 3000;

struct Options {
  root: PathBuf,
  repo: String,
  run_url: String,
  dry_run: bool,
}

struct CheckResult {
  name: &'static str,
  ok: bool,
  exit_code: Option<i32>,
  output: String,
}

/// Runs `cargo xtask requirements-trace-daily`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let options = match parse_args(args) {
    | Ok(options) => options,
    | Err(message) => {
      eprintln!("{message}");
      eprintln!("{USAGE}");
      return ExitCode::from(2);
    },
  };

  // 1 つ目の検査が落ちても 2 つ目まで必ず実行し、両方の結果を要約・issue 本文へ載せる。
  let trace = run_mise_check(&options.root, "trace-requirements");
  let spec = run_mise_check(&options.root, "check-attractor-spec-sections");

  let (managed_open_issues, api_error) = match fetch_managed_open_issues(&options.repo) {
    | Ok(issues) => (issues, None),
    | Err(error) => (Vec::new(), Some(error)),
  };

  let input = DailyInput::new(trace.ok, spec.ok, !managed_open_issues.is_empty(), api_error.is_some());
  let action = decide(input);

  let (issue_note, mutation_failed) =
    execute_action(action, &options, &trace, &spec, &managed_open_issues, api_error.as_deref());

  let summary = render_summary(&trace, &spec, action, &issue_note, options.dry_run);
  print!("{summary}");
  if env::var_os("GITHUB_STEP_SUMMARY").is_some() {
    if let Err(error) = step_summary(&summary) {
      eprintln!("{error}");
    }
  }

  if api_error.is_some() || mutation_failed {
    return ExitCode::from(2);
  }
  if action.exits_cleanly() {
    ExitCode::SUCCESS
  } else {
    ExitCode::FAILURE
  }
}

fn parse_args(args: &[String]) -> Result<Options, String> {
  let mut root: Option<PathBuf> = None;
  let mut repo: Option<String> = None;
  let mut run_url: Option<String> = None;
  let mut dry_run = false;

  let mut index = 0usize;
  while index < args.len() {
    match args[index].as_str() {
      | "--root" => {
        index += 1;
        let value = args.get(index).ok_or_else(|| "--root にパスが必要".to_owned())?;
        root = Some(PathBuf::from(value));
      },
      | "--repo" => {
        index += 1;
        let value = args.get(index).ok_or_else(|| "--repo に owner/name が必要".to_owned())?;
        if value.is_empty() {
          return Err("--repo が空".to_owned());
        }
        repo = Some(value.clone());
      },
      | "--run-url" => {
        index += 1;
        let value = args.get(index).ok_or_else(|| "--run-url に URL が必要".to_owned())?;
        run_url = Some(value.clone());
      },
      | "--dry-run" => {
        dry_run = true;
      },
      | other => return Err(format!("不明な引数: {other}")),
    }
    index += 1;
  }

  let root = match root {
    | Some(path) => path,
    | None => repository_root()?,
  };
  let repo = match repo.or_else(|| env::var("GITHUB_REPOSITORY").ok().filter(|value| !value.is_empty())) {
    | Some(value) => value,
    | None if env::var_os("GITHUB_ACTIONS").is_some_and(|value| value == "true") => {
      return Err(
        "GITHUB_ACTIONS=true 環境では --repo または GITHUB_REPOSITORY の指定が必須（Fail Closed）".to_owned(),
      );
    },
    | None => DEFAULT_REPOSITORY.to_owned(),
  };
  let run_url = run_url.or_else(|| env::var("RUN_URL").ok()).unwrap_or_default();

  Ok(Options { root, repo, run_url, dry_run })
}

fn run_mise_check(root: &Path, task: &'static str) -> CheckResult {
  match Command::new("mise").args(["run", task]).current_dir(root).output() {
    | Ok(output) => {
      let mut bytes = output.stdout;
      if !bytes.is_empty() && !bytes.ends_with(b"\n") && !output.stderr.is_empty() {
        bytes.push(b'\n');
      }
      bytes.extend_from_slice(&output.stderr);
      let text = String::from_utf8_lossy(&bytes).trim_end_matches('\n').to_owned();
      CheckResult { name: task, ok: output.status.success(), exit_code: output.status.code(), output: text }
    },
    | Err(error) => {
      CheckResult {
        name: task, ok: false, exit_code: None, output: format!("mise run {task} を起動できない: {error}")
      }
    },
  }
}

/// Queries open issues in `repo` (regardless of labels, so relabeling never causes duplicates or missed closes) and
/// returns the sorted issue numbers whose body contains [`MANAGED_ISSUE_MARKER`]. Pull requests and issues without the
/// marker are strictly ignored.
fn fetch_managed_open_issues(repo: &str) -> Result<Vec<u64>, String> {
  let endpoint = format!("repos/{repo}/issues?state=open&per_page=100");
  let output = command::separate("gh", &["api", "--paginate", "--slurp", &endpoint]);
  if !output.success {
    let detail = first_nonempty(&output.error, &output.text);
    return Err(format!("gh api {endpoint}: {detail}"));
  }
  parse_managed_open_issues(&endpoint, &output.text)
}

fn parse_managed_open_issues(endpoint: &str, raw_json: &str) -> Result<Vec<u64>, String> {
  let json = Json::read(endpoint, raw_json).map_err(|error| format!("{endpoint}: {error}"))?;
  let Json::Array(top) = json else {
    return Err(format!("{endpoint}: 応答 JSON が配列でない"));
  };

  let mut managed = Vec::new();
  for item in &top {
    match item {
      | Json::Array(page) => {
        for entry in page {
          collect_managed_issue(endpoint, entry, &mut managed)?;
        }
      },
      | Json::Object(_) => {
        collect_managed_issue(endpoint, item, &mut managed)?;
      },
      | _ => return Err(format!("{endpoint}: 応答 JSON の要素が object でも配列でもない")),
    }
  }
  managed.sort_unstable();
  managed.dedup();
  Ok(managed)
}

fn collect_managed_issue(endpoint: &str, item: &Json, out: &mut Vec<u64>) -> Result<(), String> {
  let Json::Object(_) = item else {
    return Err(format!("{endpoint}: ページ内の要素が object でない"));
  };
  // Pull request は GitHub REST Issues API に混ざるため除外する。
  if item.get("pull_request").is_some_and(|value| !matches!(value, Json::Null)) {
    return Ok(());
  }
  if let Some(state) = item.get("state") {
    let Some(state_str) = state.as_str() else {
      return Err(format!("{endpoint}: issue の state が文字列でない"));
    };
    if !state_str.eq_ignore_ascii_case("open") {
      return Ok(());
    }
  }
  let number = match item.get("number") {
    | Some(Json::Number(digits)) => {
      digits.parse::<u64>().map_err(|_| format!("{endpoint}: issue の number が正の整数でない: {digits:?}"))?
    },
    | _ => return Err(format!("{endpoint}: issue に number が無い")),
  };
  let body = match item.get("body") {
    | Some(Json::String(text)) => text.as_str(),
    | Some(Json::Null) | None => "",
    | Some(_) => return Err(format!("{endpoint}: issue #{number} の body が文字列でも null でもない")),
  };
  if is_managed_issue(body.as_bytes()) {
    out.push(number);
  }
  Ok(())
}

fn execute_action(
  action: IssueAction,
  options: &Options,
  trace: &CheckResult,
  spec: &CheckResult,
  managed_open_issues: &[u64],
  api_error: Option<&str>,
) -> (String, bool) {
  match action {
    | IssueAction::NoOp => ("無操作（正常・該当 open issue なし）".to_owned(), false),
    | IssueAction::FailApiError => {
      let detail = api_error.unwrap_or("不明な GitHub API エラー");
      eprintln!("GitHub API エラー（Fail Closed）: {detail}");
      (format!("Fail Closed（GitHub API エラーにより issue 操作を中止: {detail}）"), false)
    },
    | IssueAction::OpenIssue => {
      if options.dry_run {
        return ("dry-run: 新規 issue を起票予定（実行せず）".to_owned(), false);
      }
      let body = render_open_issue_body(trace, spec, &options.run_url);
      let output = command::separate(
        "gh",
        &[
          "issue",
          "create",
          "--repo",
          &options.repo,
          "--title",
          ISSUE_TITLE,
          "--body",
          &body,
          "--label",
          "bug",
          "--label",
          "severity:major",
        ],
      );
      if output.success {
        let created = output.text.trim();
        let note = if created.is_empty() {
          "新規 issue を起票しました".to_owned()
        } else {
          format!("新規 issue を起票しました（{created}）")
        };
        (note, false)
      } else {
        let detail = first_nonempty(&output.error, &output.text);
        eprintln!("gh issue create に失敗しました（Fail Closed）: {detail}");
        (format!("新規起票に失敗（Fail Closed）: {detail}"), true)
      }
    },
    | IssueAction::UpdateIssue => {
      let Some(&target) = managed_open_issues.first() else {
        eprintln!("内部整合エラー: UpdateIssue だが対象 issue が空（Fail Closed）");
        return ("更新対象の issue が見つかりません（Fail Closed）".to_owned(), true);
      };
      if options.dry_run {
        return (format!("dry-run: 既存の管理対象 issue #{target} へコメント更新予定（実行せず）"), false);
      }
      let target_str = target.to_string();
      let body = render_update_comment_body(trace, spec, &options.run_url);
      let output =
        command::separate("gh", &["issue", "comment", &target_str, "--repo", &options.repo, "--body", &body]);
      if output.success {
        (format!("既存の管理対象 issue #{target} へ失敗継続コメントを追記しました"), false)
      } else {
        let detail = first_nonempty(&output.error, &output.text);
        eprintln!("gh issue comment #{target} に失敗しました（Fail Closed）: {detail}");
        (format!("issue #{target} へのコメント更新に失敗（Fail Closed）: {detail}"), true)
      }
    },
    | IssueAction::CloseIssue => {
      if options.dry_run {
        let list = format_issue_list(managed_open_issues);
        return (format!("dry-run: 回復した管理対象 issue（{list}）をクローズ予定（実行せず）"), false);
      }
      let comment = render_recovery_comment_body(&options.run_url);
      let mut closed = Vec::new();
      for &number in managed_open_issues {
        let num_str = number.to_string();
        let output =
          command::separate("gh", &["issue", "close", &num_str, "--repo", &options.repo, "--comment", &comment]);
        if !output.success {
          let detail = first_nonempty(&output.error, &output.text);
          eprintln!("gh issue close #{number} に失敗しました（Fail Closed）: {detail}");
          return (format!("issue #{number} のクローズに失敗（Fail Closed）: {detail}"), true);
        }
        closed.push(number);
      }
      let list = format_issue_list(&closed);
      (format!("回復を確認し、管理対象 issue（{list}）をクローズしました"), false)
    },
  }
}

fn render_open_issue_body(trace: &CheckResult, spec: &CheckResult, run_url: &str) -> String {
  let marker = std::str::from_utf8(MANAGED_ISSUE_MARKER).unwrap_or("<!-- fraktory:requirements-trace-daily -->");
  let mut body = String::new();
  body.push_str(marker);
  body.push_str("\n\n");
  body.push_str("日次の要求トレーサビリティ検査（`requirements-trace-daily`）で破綻を検出しました。\n\n");
  append_check_details(&mut body, trace, spec, run_url);
  body
}

fn render_update_comment_body(trace: &CheckResult, spec: &CheckResult, run_url: &str) -> String {
  let mut body = String::new();
  body.push_str("日次の要求トレーサビリティ検査（`requirements-trace-daily`）で破綻が継続しています。\n\n");
  append_check_details(&mut body, trace, spec, run_url);
  body
}

fn render_recovery_comment_body(run_url: &str) -> String {
  let mut body = String::new();
  body.push_str("日次の要求トレーサビリティ検査（`requirements-trace-daily`）の両検査が正常通過したため、この issue を自動クローズします。\n\n");
  body.push_str("- `mise run trace-requirements`: PASS\n");
  body.push_str("- `mise run check-attractor-spec-sections`: PASS\n");
  if !run_url.trim().is_empty() {
    body.push_str(&format!("\n実行ログ: {}\n", run_url.trim()));
  }
  body
}

fn append_check_details(body: &mut String, trace: &CheckResult, spec: &CheckResult, run_url: &str) {
  body.push_str("| 検査 | 結果 | 終了コード |\n|---|---|---|\n");
  for check in [trace, spec] {
    let status = if check.ok { "PASS" } else { "FAIL" };
    let code = check.exit_code.map_or_else(|| "-".to_owned(), |c| c.to_string());
    body.push_str(&format!("| `{}` | {} | {} |\n", check.name, status, code));
  }
  body.push('\n');
  for check in [trace, spec] {
    if !check.ok {
      body.push_str(&format!(
        "### `{}` の出力抜粋\n\n```text\n{}\n```\n\n",
        check.name,
        truncate_excerpt(&check.output)
      ));
    }
  }
  if !run_url.trim().is_empty() {
    body.push_str(&format!("実行ログ: {}\n", run_url.trim()));
  }
}

fn render_summary(
  trace: &CheckResult,
  spec: &CheckResult,
  action: IssueAction,
  issue_note: &str,
  dry_run: bool,
) -> String {
  let mut out = String::new();
  out.push_str("## 日次の要求トレーサビリティ検査（requirements-trace-daily）\n\n");
  out.push_str("| 検査 | 結果 | 要約 |\n|---|---|---|\n");
  for check in [trace, spec] {
    let status = if check.ok { "PASS" } else { "FAIL" };
    let first = check.output.lines().find(|line| !line.trim().is_empty()).unwrap_or(if check.ok {
      "正常通過"
    } else {
      "出力なし"
    });
    out.push_str(&format!("| `{}` | {} | {} |\n", check.name, status, escape_table_cell(first)));
  }
  out.push('\n');
  let mode = if dry_run { "（dry-run）" } else { "" };
  out.push_str(&format!("- 判定アクション{mode}: `{action:?}`\n"));
  out.push_str(&format!("- issue 操作結果: {issue_note}\n"));
  out
}

fn truncate_excerpt(text: &str) -> String {
  let trimmed = text.trim();
  if trimmed.is_empty() {
    return "(出力なし)".to_owned();
  }
  let count = trimmed.chars().count();
  if count <= EXCERPT_MAX_CHARS {
    return trimmed.to_owned();
  }
  let head: String = trimmed.chars().take(EXCERPT_MAX_CHARS).collect();
  format!("{head}\n...（以下 {} 文字を省略）", count - EXCERPT_MAX_CHARS)
}

fn escape_table_cell(text: &str) -> String {
  let trimmed = text.trim();
  let limited: String = trimmed.chars().take(120).collect();
  limited.replace('|', "\\|")
}

fn format_issue_list(issues: &[u64]) -> String {
  issues.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ")
}

fn first_nonempty<'a>(primary: &'a str, fallback: &'a str) -> &'a str {
  let p = primary.trim();
  if !p.is_empty() {
    p
  } else {
    fallback.trim()
  }
}
