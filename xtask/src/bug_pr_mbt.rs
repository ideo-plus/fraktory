//! `cargo xtask bug-pr-mbt`: bug PR triage, closing issue reference extraction, and shift-left evidence validation
//! (`.github/workflows/bug-pr-mbt.yml`).
//!
//! All pure policy decisions live in `fraktory_tool_decision::workflow::bug_pr_mbt` and
//! `fraktory_tool_decision::local_gate::evidence::since`. This module is the thin I/O shell: it queries GitHub via
//! `gh api graphql`, inspects git diffs, parses Markdown sections, and formats Japanese summaries.

mod markdown;

use std::{
  collections::BTreeSet,
  env,
  fs::OpenOptions,
  io::Write,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use fraktory_tool_decision::{
  local_gate::evidence::{check_since, SinceVerdict},
  workflow::{
    bug_pr_mbt::{decide_bug_pr, decide_triage, EventKind, TriageDecision, TriageInput},
    queue_pr_number,
  },
};
use quint_lean::Json;

use self::markdown::{
  body_has_mbt_or_shift_left_declaration, evaluate_issue_shift_left, extract_closing_issue_refs,
  parse_shift_left_section,
};
use crate::{ci::step_summary, quint_lean::repository_root};

const USAGE: &str = "使い方: cargo xtask bug-pr-mbt <triage | judge> --repo <owner/name> --since <RFC3339-UTC> \
                     [--event <pull_request|merge_group|workflow_dispatch>] [--number <PR番号>] \
                     [--base <SHA>] [--head <SHA>] [--head-ref <ref>] [--expect-head <SHA>] \
                     [--github-output <path>] [--root <ディレクトリ>]";

const BUG_LABEL: &str = "bug";

const PR_QUERY: &str = r#"
query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) {
    nameWithOwner
    defaultBranchRef { name }
    pullRequest(number: $number) {
      number
      title
      body
      createdAt
      baseRefName
      headRefOid
      labels(first: 100) { totalCount nodes { name } }
      closingIssuesReferences(first: 50, after: $after, excludeUserLinked: true) {
        totalCount
        pageInfo { hasNextPage endCursor }
        nodes {
          number
          repository { nameWithOwner }
          labels(first: 100) { totalCount nodes { name } }
        }
      }
    }
  }
}
"#;

const PR_FILES_QUERY: &str = r#"
query($owner: String!, $name: String!, $number: Int!, $after: String) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      headRefOid
      files(first: 100, after: $after) {
        totalCount
        pageInfo { hasNextPage endCursor }
        nodes { path }
      }
    }
  }
}
"#;

const ISSUE_LABELS_QUERY: &str = r#"
query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    issueOrPullRequest(number: $number) {
      __typename
      ... on Issue {
        number
        labels(first: 100) { totalCount nodes { name } }
      }
    }
  }
}
"#;

enum Mode {
  Triage,
  Judge,
}

struct Options {
  mode: Mode,
  event: String,
  repo: String,
  since: String,
  number: Option<u64>,
  base: Option<String>,
  head: Option<String>,
  head_ref: Option<String>,
  expect_head: Option<String>,
  github_output: Option<PathBuf>,
  root: PathBuf,
}

struct PullRequestFacts {
  title: String,
  body: String,
  created_at: String,
  head_oid: String,
  targets_default_branch: bool,
  has_bug_label: bool,
  closed_bug_issues: Vec<u64>,
}

/// Runs `cargo xtask bug-pr-mbt`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let options = match parse_args(args) {
    | Ok(options) => options,
    | Err(message) => {
      eprintln!("{message}");
      eprintln!("{USAGE}");
      return ExitCode::from(2);
    },
  };
  match options.mode {
    | Mode::Triage => run_triage(&options),
    | Mode::Judge => run_judge(&options),
  }
}

fn parse_args(args: &[String]) -> Result<Options, String> {
  let Some(first) = args.first().map(String::as_str) else {
    return Err("サブコマンド（triage または judge）が必要です。".to_owned());
  };
  let mode = match first {
    | "triage" => Mode::Triage,
    | "judge" => Mode::Judge,
    | other => return Err(format!("不明なサブコマンドです: {other}")),
  };

  let mut event = "pull_request".to_owned();
  let mut repo: Option<String> = None;
  let mut since: Option<String> = None;
  let mut number: Option<u64> = None;
  let mut base: Option<String> = None;
  let mut head: Option<String> = None;
  let mut head_ref: Option<String> = None;
  let mut expect_head: Option<String> = None;
  let mut github_output: Option<PathBuf> = None;
  let mut root: Option<PathBuf> = None;

  let mut i = 1usize;
  while i < args.len() {
    match args[i].as_str() {
      | "--event" => {
        i += 1;
        event = args.get(i).ok_or_else(|| "--event に値が必要です。".to_owned())?.clone();
      },
      | "--repo" => {
        i += 1;
        repo = Some(args.get(i).ok_or_else(|| "--repo に値が必要です。".to_owned())?.clone());
      },
      | "--since" => {
        i += 1;
        since = Some(args.get(i).ok_or_else(|| "--since に値が必要です。".to_owned())?.clone());
      },
      | "--number" => {
        i += 1;
        let raw = args.get(i).ok_or_else(|| "--number に値が必要です。".to_owned())?;
        if !raw.is_empty() {
          let parsed: u64 = raw.parse().map_err(|_| format!("--number が正の整数ではありません: {raw}"))?;
          if parsed == 0 {
            return Err("--number は 1 以上を指定してください。".to_owned());
          }
          number = Some(parsed);
        }
      },
      | "--base" => {
        i += 1;
        let raw = args.get(i).ok_or_else(|| "--base に値が必要です。".to_owned())?;
        if !raw.is_empty() {
          base = Some(raw.clone());
        }
      },
      | "--head" => {
        i += 1;
        let raw = args.get(i).ok_or_else(|| "--head に値が必要です。".to_owned())?;
        if !raw.is_empty() {
          head = Some(raw.clone());
        }
      },
      | "--head-ref" => {
        i += 1;
        let raw = args.get(i).ok_or_else(|| "--head-ref に値が必要です。".to_owned())?;
        if !raw.is_empty() {
          head_ref = Some(raw.clone());
        }
      },
      | "--expect-head" => {
        i += 1;
        let raw = args.get(i).ok_or_else(|| "--expect-head に値が必要です。".to_owned())?;
        if !raw.is_empty() {
          expect_head = Some(raw.clone());
        }
      },
      | "--github-output" => {
        i += 1;
        let raw = args.get(i).ok_or_else(|| "--github-output に値が必要です。".to_owned())?;
        if !raw.is_empty() {
          github_output = Some(PathBuf::from(raw));
        }
      },
      | "--root" => {
        i += 1;
        let raw = args.get(i).ok_or_else(|| "--root に値が必要です。".to_owned())?;
        root = Some(PathBuf::from(raw));
      },
      | other => return Err(format!("不明な引数です: {other}")),
    }
    i += 1;
  }

  let repo = repo
    .or_else(|| env::var("GITHUB_REPOSITORY").ok().filter(|v| !v.is_empty()))
    .ok_or_else(|| "--repo（または GITHUB_REPOSITORY）が必要です。".to_owned())?;
  let since = since.ok_or_else(|| "--since <RFC3339-UTC> が必要です。".to_owned())?;
  let root = match root {
    | Some(path) => path,
    | None => repository_root().unwrap_or_else(|_| PathBuf::from(".")),
  };

  Ok(Options { mode, event, repo, since, number, base, head, head_ref, expect_head, github_output, root })
}

fn run_triage(options: &Options) -> ExitCode {
  let event_kind = EventKind::parse(options.event.as_bytes());
  if matches!(event_kind, EventKind::Other) {
    let decision = decide_triage(TriageInput::new(event_kind, false, false, 0, false, SinceVerdict::Enforce, false));
    if let Err(err) = write_github_output(options.github_output.as_deref(), decision.should_judge()) {
      eprintln!("{err}");
      return ExitCode::from(2);
    }
    emit_summary(&format!("bug-pr-mbt triage: イベント `{}` は対象外のためスキップします。\n", options.event));
    return ExitCode::SUCCESS;
  }

  let Some(pr_number) = options.number else {
    eprintln!("bug-pr-mbt triage: --number が必要です。");
    return ExitCode::from(2);
  };

  let (facts_opt, api_error) = match fetch_pull_request(&options.repo, pr_number, options.expect_head.as_deref()) {
    | Ok(facts) => (Some(facts), None),
    | Err(err) => (None, Some(err)),
  };

  let decision = if let Some(ref facts) = facts_opt {
    let since_verdict = check_since(facts.created_at.as_bytes(), options.since.as_bytes());
    let has_decl = body_has_mbt_or_shift_left_declaration(&facts.body);
    let closed_count = u32::try_from(facts.closed_bug_issues.len()).unwrap_or(u32::MAX);
    decide_triage(TriageInput::new(
      event_kind,
      facts.targets_default_branch,
      facts.has_bug_label,
      closed_count,
      has_decl,
      since_verdict,
      false,
    ))
  } else {
    decide_triage(TriageInput::new(event_kind, false, false, 0, false, SinceVerdict::Enforce, true))
  };

  if let Err(err) = write_github_output(options.github_output.as_deref(), decision.should_judge()) {
    eprintln!("{err}");
    return ExitCode::from(2);
  }
  let summary = format_triage_summary(pr_number, facts_opt.as_ref(), decision, &options.since, api_error.as_deref());
  emit_summary(&summary);

  match decision {
    | TriageDecision::Judge
    | TriageDecision::SkipNonBug
    | TriageDecision::SkipGrandfathered
    | TriageDecision::SkipUnsupportedEvent => ExitCode::SUCCESS,
    | TriageDecision::FailInvalidTimestamp | TriageDecision::FailApiError => ExitCode::from(2),
  }
}

fn run_judge(options: &Options) -> ExitCode {
  let event_kind = EventKind::parse(options.event.as_bytes());
  if matches!(event_kind, EventKind::Other) {
    let decision = decide_triage(TriageInput::new(event_kind, false, false, 0, false, SinceVerdict::Enforce, false));
    let outcome = decide_bug_pr(decision, 0);
    emit_summary(&format!("bug-pr-mbt judge: イベント `{}` は対象外のためスキップします。\n", options.event));
    return ExitCode::from(outcome.exit_code());
  }

  let pr_number = if matches!(event_kind, EventKind::MergeGroup) {
    match resolve_merge_group_pr_number(options) {
      | Some(n) => n,
      | None => {
        // merge_group で PR 番号を特定できない（例: 直接 ref 形式外）場合でも
        // exit 2 でキューを阻害しない。まず --since 形式のみ検証し、正常なら安全スキップ。
        let since_check = check_since(options.since.as_bytes(), options.since.as_bytes());
        let decision =
          decide_triage(TriageInput::new(EventKind::MergeGroup, true, false, 0, false, since_check, false));
        let outcome = decide_bug_pr(decision, 0);
        emit_summary("bug-pr-mbt judge (merge_group): 対象のバグ PR が検出されないため安全スキップします。\n");
        return ExitCode::from(outcome.exit_code());
      },
    }
  } else {
    let Some(n) = options.number else {
      eprintln!("bug-pr-mbt judge: pull_request / workflow_dispatch には --number が必要です。");
      return ExitCode::from(2);
    };
    n
  };

  let expect_head = if matches!(event_kind, EventKind::MergeGroup) { None } else { options.expect_head.as_deref() };
  let facts = match fetch_pull_request(&options.repo, pr_number, expect_head) {
    | Ok(facts) => facts,
    | Err(err) => {
      let decision = decide_triage(TriageInput::new(event_kind, false, false, 0, false, SinceVerdict::Enforce, true));
      let outcome = decide_bug_pr(decision, 0);
      emit_summary(&format!("bug-pr-mbt judge: GitHub API 取得失敗（Fail Closed）: {err}\n"));
      return ExitCode::from(outcome.exit_code());
    },
  };

  let since_verdict = check_since(facts.created_at.as_bytes(), options.since.as_bytes());
  let has_decl = body_has_mbt_or_shift_left_declaration(&facts.body);
  let closed_count = u32::try_from(facts.closed_bug_issues.len()).unwrap_or(u32::MAX);
  let triage = decide_triage(TriageInput::new(
    event_kind,
    facts.targets_default_branch,
    facts.has_bug_label,
    closed_count,
    has_decl,
    since_verdict,
    false,
  ));

  if !triage.should_judge() {
    let outcome = decide_bug_pr(triage, 0);
    let summary = format_triage_summary(pr_number, Some(&facts), triage, &options.since, None);
    emit_summary(&summary);
    return ExitCode::from(outcome.exit_code());
  }

  // `has_bug_label` や MBT/shift-left 宣言のみがある PR も将来の MBT 経路照合枠として意図的に
  // `TriageDecision::Judge` へ進める設計としている。現段の shift-left 検査は同一リポジトリの
  // `bug` close 先 issue ごとに適用するため、0 件の場合は注記を出して通過する。
  if facts.closed_bug_issues.is_empty() {
    let outcome = decide_bug_pr(triage, 0);
    emit_summary(&format!(
      "### Bug PR MBT / Shift-Left 判定（PR #{pr_number}）\n\n- 対象となる同一リポジトリの `bug` close 先 issue はありません（通過）。\n"
    ));
    return ExitCode::from(outcome.exit_code());
  }

  let changed_files = match resolve_changed_files(options, pr_number, &facts.head_oid) {
    | Ok(files) => files,
    | Err(err) => {
      emit_summary(&format!("bug-pr-mbt judge: 変更ファイル一覧の取得に失敗（Fail Closed）: {err}\n"));
      return ExitCode::from(2);
    },
  };

  let parsed = parse_shift_left_section(&facts.body);
  let mut failed_count = 0u32;
  let mut report = format!(
    "### Bug PR MBT / Shift-Left 判定（PR #{pr_number}: {}）\n\n| Issue | 判定 | 詳細 |\n| --- | --- | --- |\n",
    facts.title.replace('|', "\\|")
  );

  for &issue in &facts.closed_bug_issues {
    let (verdict, detail) = evaluate_issue_shift_left(issue, &parsed, &changed_files);
    if !verdict.passes() {
      failed_count = failed_count.saturating_add(1);
    }
    let mark = if verdict.passes() { "PASS" } else { "FAIL" };
    report.push_str(&format!("| #{issue} | {mark} | {} |\n", detail.replace('|', "\\|")));
  }

  let outcome = decide_bug_pr(triage, failed_count);
  report.push_str(&format!("\n- 総合判定: `{outcome:?}`（終了コード {}）\n", outcome.exit_code()));
  emit_summary(&report);
  ExitCode::from(outcome.exit_code())
}

fn resolve_changed_files(
  options: &Options,
  pr_number: u64,
  expected_head_oid: &str,
) -> Result<BTreeSet<String>, String> {
  if let Some(base_ref) = options.base.as_deref() {
    collect_changed_files_git(&options.root, base_ref, options.head.as_deref())
  } else {
    // `workflow_dispatch` 等で `--base` が省略された場合は GitHub GraphQL の PR files を参照する。
    fetch_pull_request_files(&options.repo, pr_number, expected_head_oid)
  }
}

fn resolve_merge_group_pr_number(options: &Options) -> Option<u64> {
  if let Some(n) = options.number {
    return Some(n);
  }
  let head_ref = options.head_ref.as_deref()?;
  let (start, end) = queue_pr_number(head_ref.as_bytes())?;
  head_ref[start..end].parse::<u64>().ok()
}

fn read_pr_has_bug_label(pr: &Json, number: u64) -> Result<bool, String> {
  let labels_conn = pr.get("labels").ok_or_else(|| "PR の labels を取得できません。".to_owned())?;
  let labels_total =
    json_usize(labels_conn.get("totalCount")).ok_or_else(|| "labels.totalCount が不正です。".to_owned())?;
  let label_nodes = labels_conn
    .get("nodes")
    .and_then(Json::as_array)
    .ok_or_else(|| "labels.nodes が配列ではありません。".to_owned())?;
  if label_nodes.len() != labels_total {
    return Err(format!("PR #{number} のラベルを全件取得できません（{}/{labels_total}）。", label_nodes.len()));
  }
  Ok(label_nodes.iter().any(|node| node.get("name").and_then(Json::as_str) == Some(BUG_LABEL)))
}

fn collect_closing_bug_nodes(
  pr: &Json,
  repo_full: &str,
  seen_closing_numbers: &mut BTreeSet<u64>,
  closed_bug_issues: &mut BTreeSet<u64>,
) -> Result<(usize, usize, Option<String>), String> {
  let closing =
    pr.get("closingIssuesReferences").ok_or_else(|| "closingIssuesReferences を取得できません。".to_owned())?;
  let total_count = json_usize(closing.get("totalCount"))
    .ok_or_else(|| "closingIssuesReferences.totalCount が不正です。".to_owned())?;
  let nodes = closing
    .get("nodes")
    .and_then(Json::as_array)
    .ok_or_else(|| "closingIssuesReferences.nodes が配列ではありません。".to_owned())?;
  for node in nodes {
    let Some(issue_num) = json_u64(node.get("number")) else {
      continue;
    };
    let issue_repo = node.get("repository").and_then(|r| r.get("nameWithOwner")).and_then(Json::as_str);
    let issue_labels = node.get("labels").ok_or_else(|| format!("issue #{issue_num} の labels を取得できません。"))?;
    let il_total = json_usize(issue_labels.get("totalCount"))
      .ok_or_else(|| format!("issue #{issue_num} の labels.totalCount が不正です。"))?;
    let il_nodes = issue_labels
      .get("nodes")
      .and_then(Json::as_array)
      .ok_or_else(|| format!("issue #{issue_num} の labels.nodes が配列ではありません。"))?;
    if il_nodes.len() != il_total {
      return Err(format!("issue #{issue_num} のラベルを全件取得できません（{}/{il_total}）。", il_nodes.len()));
    }
    let is_same_repo = issue_repo.is_some_and(|r| r.eq_ignore_ascii_case(repo_full));
    if is_same_repo {
      seen_closing_numbers.insert(issue_num);
      let has_bug = il_nodes.iter().any(|l| l.get("name").and_then(Json::as_str) == Some(BUG_LABEL));
      if has_bug {
        closed_bug_issues.insert(issue_num);
      }
    }
  }
  let page_info =
    closing.get("pageInfo").ok_or_else(|| "closingIssuesReferences.pageInfo がありません。".to_owned())?;
  let next_cursor = if matches!(page_info.get("hasNextPage"), Some(Json::Bool(true))) {
    Some(
      page_info
        .get("endCursor")
        .and_then(Json::as_str)
        .ok_or_else(|| "closingIssuesReferences の次ページ cursor がありません。".to_owned())?
        .to_owned(),
    )
  } else {
    None
  };
  Ok((nodes.len(), total_count, next_cursor))
}

fn fetch_pull_request(repo: &str, number: u64, expect_head: Option<&str>) -> Result<PullRequestFacts, String> {
  let Some((owner, name)) = repo.split_once('/') else {
    return Err(format!("--repo の形式が owner/name ではありません: {repo}"));
  };

  let mut after: Option<String> = None;
  let mut first_title: Option<String> = None;
  let mut first_body: Option<String> = None;
  let mut first_created_at: Option<String> = None;
  let mut first_base_ref: Option<String> = None;
  let mut first_head_oid: Option<String> = None;
  let mut default_branch: Option<String> = None;
  let mut name_with_owner: Option<String> = None;
  let mut has_bug_label = false;
  let mut seen_closing_numbers: BTreeSet<u64> = BTreeSet::new();
  let mut closed_bug_issues: BTreeSet<u64> = BTreeSet::new();
  let mut total_closing_nodes = 0usize;
  let mut expected_closing_total: Option<usize>;

  loop {
    let mut vars =
      vec![("owner", owner.to_owned(), false), ("name", name.to_owned(), false), ("number", number.to_string(), true)];
    if let Some(ref cursor) = after {
      vars.push(("after", cursor.clone(), false));
    }
    let data = gh_graphql(PR_QUERY, &vars)?;
    let repo_obj = data.get("repository").ok_or_else(|| "GraphQL 応答に repository がありません。".to_owned())?;
    let pr = repo_obj.get("pullRequest").ok_or_else(|| format!("PR #{number} を取得できません。"))?;
    if matches!(pr, Json::Null) {
      return Err(format!("PR #{number} が見つかりません。"));
    }

    let title = pr.get("title").and_then(Json::as_str).unwrap_or("").to_owned();
    let body = pr.get("body").and_then(Json::as_str).unwrap_or("").to_owned();
    let created_at =
      pr.get("createdAt").and_then(Json::as_str).ok_or_else(|| "PR の createdAt がありません。".to_owned())?.to_owned();
    let base_ref = pr
      .get("baseRefName")
      .and_then(Json::as_str)
      .ok_or_else(|| "PR の baseRefName がありません。".to_owned())?
      .to_owned();
    let head_oid = pr
      .get("headRefOid")
      .and_then(Json::as_str)
      .ok_or_else(|| "PR の headRefOid がありません。".to_owned())?
      .to_owned();

    if let Some(expected) = expect_head {
      if head_oid != expected {
        return Err(format!("PR #{number} の head SHA が一致しません（期待 {expected} / 実際 {head_oid}）。"));
      }
    }

    if let Some(ref prev_head) = first_head_oid {
      if prev_head != &head_oid || first_body.as_deref() != Some(body.as_str()) {
        return Err(format!("PR #{number} の head または本文がページ取得の途中で変化しました。"));
      }
    } else {
      first_title = Some(title);
      first_body = Some(body);
      first_created_at = Some(created_at);
      first_base_ref = Some(base_ref);
      first_head_oid = Some(head_oid);
      default_branch =
        repo_obj.get("defaultBranchRef").and_then(|d| d.get("name")).and_then(Json::as_str).map(str::to_owned);
      name_with_owner = repo_obj.get("nameWithOwner").and_then(Json::as_str).map(str::to_owned);
      has_bug_label = read_pr_has_bug_label(pr, number)?;
    }

    let repo_full = name_with_owner.as_deref().unwrap_or(repo);
    let (page_len, total_count, next_cursor) =
      collect_closing_bug_nodes(pr, repo_full, &mut seen_closing_numbers, &mut closed_bug_issues)?;
    total_closing_nodes += page_len;
    expected_closing_total = Some(total_count);
    let Some(cursor) = next_cursor else {
      break;
    };
    after = Some(cursor);
  }

  if let Some(expected_total) = expected_closing_total {
    if total_closing_nodes != expected_total {
      return Err(format!(
        "PR #{number} の close 先 issue を全件取得できません（{total_closing_nodes}/{expected_total}）。"
      ));
    }
  }

  let title = first_title.unwrap_or_default();
  let body = first_body.unwrap_or_default();
  let created_at = first_created_at.unwrap_or_default();
  let base_ref = first_base_ref.unwrap_or_default();
  let head_oid = first_head_oid.unwrap_or_default();
  let repo_full = name_with_owner.as_deref().unwrap_or(repo);

  // 本文・タイトルから純粋パーサで同一リポジトリの close 参照を抽出し、
  // closingIssuesReferences にまだ載っていない issue があれば bug ラベルを確認する。
  let mut parsed_refs = extract_closing_issue_refs(&body, repo_full);
  parsed_refs.extend(extract_closing_issue_refs(&title, repo_full));
  for issue_num in parsed_refs {
    if seen_closing_numbers.contains(&issue_num) {
      continue;
    }
    if fetch_issue_has_bug_label(owner, name, issue_num)? {
      closed_bug_issues.insert(issue_num);
    }
  }

  let targets_default_branch = default_branch.as_deref().is_some_and(|def| def == base_ref);
  Ok(PullRequestFacts {
    title,
    body,
    created_at,
    head_oid,
    targets_default_branch,
    has_bug_label,
    closed_bug_issues: closed_bug_issues.into_iter().collect(),
  })
}

fn fetch_pull_request_files(repo: &str, number: u64, expected_head_oid: &str) -> Result<BTreeSet<String>, String> {
  let Some((owner, name)) = repo.split_once('/') else {
    return Err(format!("--repo の形式が owner/name ではありません: {repo}"));
  };
  let mut after: Option<String> = None;
  let mut files: BTreeSet<String> = BTreeSet::new();
  let mut total_nodes = 0usize;
  let mut expected_total: Option<usize>;

  loop {
    let mut vars =
      vec![("owner", owner.to_owned(), false), ("name", name.to_owned(), false), ("number", number.to_string(), true)];
    if let Some(ref cursor) = after {
      vars.push(("after", cursor.clone(), false));
    }
    let data = gh_graphql(PR_FILES_QUERY, &vars)?;
    let pr = data
      .get("repository")
      .and_then(|r| r.get("pullRequest"))
      .ok_or_else(|| format!("PR #{number} の files を取得できません。"))?;
    if matches!(pr, Json::Null) {
      return Err(format!("PR #{number} が見つかりません。"));
    }
    let page_head = pr
      .get("headRefOid")
      .and_then(Json::as_str)
      .ok_or_else(|| format!("PR #{number} の files 応答に headRefOid がありません。"))?;
    if page_head != expected_head_oid {
      return Err(format!(
        "PR #{number} の head SHA が変更ファイル取得中に一致しません（期待 {expected_head_oid} / 実際 {page_head}）。"
      ));
    }
    let files_conn = pr.get("files").ok_or_else(|| format!("PR #{number} の files 接続がありません。"))?;
    let total_count =
      json_usize(files_conn.get("totalCount")).ok_or_else(|| "files.totalCount が不正です。".to_owned())?;
    expected_total = Some(total_count);
    let nodes = files_conn
      .get("nodes")
      .and_then(Json::as_array)
      .ok_or_else(|| "files.nodes が配列ではありません。".to_owned())?;
    total_nodes += nodes.len();
    for node in nodes {
      if let Some(path) = node.get("path").and_then(Json::as_str) {
        if !path.is_empty() {
          files.insert(path.to_owned());
        }
      }
    }
    let page_info = files_conn.get("pageInfo").ok_or_else(|| "files.pageInfo がありません。".to_owned())?;
    if !matches!(page_info.get("hasNextPage"), Some(Json::Bool(true))) {
      break;
    }
    after = Some(
      page_info
        .get("endCursor")
        .and_then(Json::as_str)
        .ok_or_else(|| "files の次ページ cursor がありません。".to_owned())?
        .to_owned(),
    );
  }

  if let Some(expected) = expected_total {
    if total_nodes != expected {
      return Err(format!("PR #{number} の変更ファイル一覧を全件取得できません（{total_nodes}/{expected}）。"));
    }
  }
  Ok(files)
}

fn is_only_issue_or_pr_not_found(errors: &Json) -> bool {
  let Some(items) = errors.as_array() else {
    return false;
  };
  if items.is_empty() {
    return false;
  }
  items.iter().all(|entry| {
    let is_not_found = entry.get("type").and_then(Json::as_str) == Some("NOT_FOUND");
    let path_matches = entry.get("path").and_then(Json::as_array).is_some_and(|path| {
      path.len() == 2 && path[0].as_str() == Some("repository") && path[1].as_str() == Some("issueOrPullRequest")
    });
    is_not_found && path_matches
  })
}

fn fetch_issue_has_bug_label(owner: &str, name: &str, issue_number: u64) -> Result<bool, String> {
  let vars = vec![
    ("owner", owner.to_owned(), false),
    ("name", name.to_owned(), false),
    ("number", issue_number.to_string(), true),
  ];
  let (success, parsed, stderr) = gh_graphql_raw(ISSUE_LABELS_QUERY, &vars)?;
  if let Some(errors) = parsed.get("errors") {
    if !matches!(errors, Json::Null) {
      if is_only_issue_or_pr_not_found(errors) {
        return Ok(false);
      }
      return Err(format!("GraphQL エラー: {}", stderr.trim()));
    }
  }
  if !success {
    return Err(format!("gh api graphql が失敗しました: {}", stderr.trim()));
  }
  let Some(node) = parsed.get("data").and_then(|d| d.get("repository")).and_then(|r| r.get("issueOrPullRequest"))
  else {
    return Ok(false);
  };
  if matches!(node, Json::Null) {
    return Ok(false);
  }
  if node.get("__typename").and_then(Json::as_str) != Some("Issue") {
    return Ok(false);
  }
  let labels = node.get("labels").ok_or_else(|| format!("issue #{issue_number} の labels を取得できません。"))?;
  let total = json_usize(labels.get("totalCount"))
    .ok_or_else(|| format!("issue #{issue_number} の labels.totalCount が不正です。"))?;
  let nodes = labels
    .get("nodes")
    .and_then(Json::as_array)
    .ok_or_else(|| format!("issue #{issue_number} の labels.nodes が不正です。"))?;
  if nodes.len() != total {
    return Err(format!("issue #{issue_number} のラベルを全件取得できません（{}/{total}）。", nodes.len()));
  }
  Ok(nodes.iter().any(|l| l.get("name").and_then(Json::as_str) == Some(BUG_LABEL)))
}

fn gh_graphql_raw(query: &str, vars: &[(&str, String, bool)]) -> Result<(bool, Json, String), String> {
  let mut cmd = Command::new("gh");
  cmd.args(["api", "graphql", "-f", &format!("query={query}")]);
  for (key, value, is_typed) in vars {
    cmd.arg(if *is_typed { "-F" } else { "-f" });
    cmd.arg(format!("{key}={value}"));
  }
  let output = cmd.output().map_err(|err| format!("gh api graphql を起動できません: {err}"))?;
  let stdout = String::from_utf8_lossy(&output.stdout);
  let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
  let parsed = Json::read("gh api graphql", &stdout).map_err(|err| {
    let detail = if stderr.trim().is_empty() { err.to_string() } else { stderr.trim().to_owned() };
    format!("GraphQL 応答 JSON の解析に失敗: {detail}")
  })?;
  Ok((output.status.success(), parsed, stderr))
}

fn gh_graphql(query: &str, vars: &[(&str, String, bool)]) -> Result<Json, String> {
  let (success, parsed, stderr) = gh_graphql_raw(query, vars)?;
  if !success {
    return Err(format!("gh api graphql が失敗しました: {}", stderr.trim()));
  }
  if let Some(errors) = parsed.get("errors") {
    if !matches!(errors, Json::Null) {
      return Err(format!("GraphQL エラー: {}", stderr.trim()));
    }
  }
  parsed.get("data").cloned().ok_or_else(|| "GraphQL 応答に data がありません。".to_owned())
}

fn json_u64(value: Option<&Json>) -> Option<u64> {
  match value? {
    | Json::Number(digits) => digits.parse::<u64>().ok(),
    | _ => None,
  }
}

fn json_usize(value: Option<&Json>) -> Option<usize> {
  match value? {
    | Json::Number(digits) => digits.parse::<usize>().ok(),
    | _ => None,
  }
}

fn collect_changed_files_git(root: &Path, base_ref: &str, head: Option<&str>) -> Result<BTreeSet<String>, String> {
  let head_ref = head.unwrap_or("HEAD");
  let range = format!("{base_ref}...{head_ref}");
  let mut cmd = Command::new("git");
  cmd.current_dir(root).args(["-c", "core.quotepath=false", "diff", "--name-only", &range]);
  let output = cmd.output().map_err(|err| format!("git diff --name-only を起動できません: {err}"))?;
  if !output.status.success() {
    // merge_group 等で 3-dot が使えない場合は 2-dot へフォールバック。
    let mut fallback = Command::new("git");
    fallback.current_dir(root).args([
      "-c",
      "core.quotepath=false",
      "diff",
      "--name-only",
      &format!("{base_ref}..{head_ref}"),
    ]);
    let fb_out = fallback.output().map_err(|err| format!("git diff --name-only (2-dot) を起動できません: {err}"))?;
    if !fb_out.status.success() {
      return Err(String::from_utf8_lossy(&fb_out.stderr).trim().to_owned());
    }
    return Ok(
      String::from_utf8_lossy(&fb_out.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect(),
    );
  }
  Ok(
    String::from_utf8_lossy(&output.stdout)
      .lines()
      .map(str::trim)
      .filter(|line| !line.is_empty())
      .map(str::to_owned)
      .collect(),
  )
}

fn write_github_output(path: Option<&Path>, judge: bool) -> Result<(), String> {
  let Some(path) = path else {
    return Ok(());
  };
  let mut file = OpenOptions::new()
    .create(true)
    .append(true)
    .open(path)
    .map_err(|err| format!("GITHUB_OUTPUT ({}) を開けません: {err}", path.display()))?;
  writeln!(file, "judge={judge}").map_err(|err| format!("GITHUB_OUTPUT ({}) へ書き込めません: {err}", path.display()))
}

fn format_triage_summary(
  pr_number: u64,
  facts: Option<&PullRequestFacts>,
  decision: TriageDecision,
  since: &str,
  api_error: Option<&str>,
) -> String {
  let mut out = format!("### Bug PR MBT トリアージ（PR #{pr_number}）\n\n");
  if let Some(err) = api_error {
    out.push_str(&format!("- 結果: `FailApiError`（Fail Closed）\n- 詳細: {err}\n"));
    return out;
  }
  if let Some(facts) = facts {
    out.push_str(&format!(
      "- HEAD: `{}` / 作成日時: `{}` / `--since`: `{since}`\n- 判定: `{decision:?}`（judge={}）\n",
      facts.head_oid,
      facts.created_at,
      decision.should_judge()
    ));
  } else {
    out.push_str(&format!("- 判定: `{decision:?}`（judge={}）\n", decision.should_judge()));
  }
  out
}

fn emit_summary(text: &str) {
  print!("{text}");
  if env::var_os("GITHUB_STEP_SUMMARY").is_some() {
    if let Err(err) = step_summary(text) {
      eprintln!("{err}");
    }
  }
}
