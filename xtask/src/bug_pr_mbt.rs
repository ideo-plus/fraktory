//! `cargo xtask bug-pr-mbt`: bug PR triage, closing issue reference extraction, and shift-left evidence validation
//! (`.github/workflows/bug-pr-mbt.yml`).
//!
//! All pure policy decisions live in `fraktory_tool_decision::workflow::bug_pr_mbt` and
//! `fraktory_tool_decision::local_gate::evidence::since`. This module is the thin I/O shell: it queries GitHub via
//! `gh api graphql`, inspects git diffs, parses Markdown sections, and formats Japanese summaries.

use std::{
  collections::{BTreeMap, BTreeSet},
  env,
  fs::OpenOptions,
  io::Write,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use fraktory_tool_decision::{
  local_gate::evidence::{check_since, SinceVerdict},
  workflow::{
    bug_pr_mbt::{
      decide_bug_pr, decide_shift_left, decide_triage, next_closing_issue_ref, EventKind, ShiftLeftInput,
      ShiftLeftStage, ShiftLeftVerdict, TriageDecision, TriageInput,
    },
    queue_pr_number,
  },
};
use quint_lean::Json;

use crate::{ci::step_summary, quint_lean::repository_root};

const USAGE: &str = "使い方: cargo xtask bug-pr-mbt <triage | judge> --repo <owner/name> --since <RFC3339-UTC> \
                     [--event <pull_request|merge_group|workflow_dispatch>] [--number <PR番号>] \
                     [--base <SHA>] [--head <SHA>] [--head-ref <ref>] [--expect-head <SHA>] \
                     [--github-output <path>] [--root <ディレクトリ>]";

const SHIFT_LEFT_HEADING: &str = "未然に防げなかった理由（シフトレフト）";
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

const ISSUE_LABELS_QUERY: &str = r#"
query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name) {
    issue(number: $number) {
      number
      labels(first: 100) { totalCount nodes { name } }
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

struct ParsedShiftLeft {
  has_heading: bool,
  stages: BTreeMap<u64, Vec<String>>,
  checks: BTreeMap<u64, Vec<String>>,
  reasons: BTreeMap<u64, Vec<String>>,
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
    let _ = write_github_output(options.github_output.as_deref(), decision.should_judge());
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

  let _ = write_github_output(options.github_output.as_deref(), decision.should_judge());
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

  // バグ issue を 1 件も閉じていない（PR ラベルのみ、または宣言のみ）の場合は shift-left 対象 issue 0 件で通過。
  if facts.closed_bug_issues.is_empty() {
    let outcome = decide_bug_pr(triage, 0);
    emit_summary(&format!(
      "### Bug PR MBT / Shift-Left 判定（PR #{pr_number}）\n\n- 対象となる同一リポジトリの `bug` close 先 issue はありません（通過）。\n"
    ));
    return ExitCode::from(outcome.exit_code());
  }

  let changed_files = match collect_changed_files(&options.root, options.base.as_deref(), options.head.as_deref()) {
    | Ok(files) => files,
    | Err(err) => {
      emit_summary(&format!("bug-pr-mbt judge: git 差分の取得に失敗（Fail Closed）: {err}\n"));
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
    seen_closing_numbers.insert(issue_num);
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
    let has_bug = il_nodes.iter().any(|l| l.get("name").and_then(Json::as_str) == Some(BUG_LABEL));
    if is_same_repo && has_bug {
      closed_bug_issues.insert(issue_num);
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

fn fetch_issue_has_bug_label(owner: &str, name: &str, issue_number: u64) -> Result<bool, String> {
  let vars = vec![
    ("owner", owner.to_owned(), false),
    ("name", name.to_owned(), false),
    ("number", issue_number.to_string(), true),
  ];
  let data = gh_graphql(ISSUE_LABELS_QUERY, &vars)?;
  let Some(issue) = data.get("repository").and_then(|r| r.get("issue")) else {
    return Ok(false);
  };
  if matches!(issue, Json::Null) {
    return Ok(false);
  }
  let labels = issue.get("labels").ok_or_else(|| format!("issue #{issue_number} の labels を取得できません。"))?;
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

fn gh_graphql(query: &str, vars: &[(&str, String, bool)]) -> Result<Json, String> {
  let mut cmd = Command::new("gh");
  cmd.args(["api", "graphql", "-f", &format!("query={query}")]);
  for (key, value, is_typed) in vars {
    cmd.arg(if *is_typed { "-F" } else { "-f" });
    cmd.arg(format!("{key}={value}"));
  }
  let output = cmd.output().map_err(|err| format!("gh api graphql を起動できません: {err}"))?;
  let stdout = String::from_utf8_lossy(&output.stdout);
  let stderr = String::from_utf8_lossy(&output.stderr);
  let parsed = Json::read("gh api graphql", &stdout).map_err(|err| {
    let detail = if stderr.trim().is_empty() { err.to_string() } else { stderr.trim().to_owned() };
    format!("GraphQL 応答 JSON の解析に失敗: {detail}")
  })?;
  if !output.status.success() {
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

fn extract_closing_issue_refs(text: &str, repo: &str) -> BTreeSet<u64> {
  let bytes = text.as_bytes();
  let repo_bytes = repo.as_bytes();
  let mut refs = BTreeSet::new();
  let mut start = 0usize;
  while let Some(found) = next_closing_issue_ref(bytes, repo_bytes, start) {
    refs.insert(found.issue_number);
    start = found.next_pos;
  }
  refs
}

fn strip_html_comments_and_fences(body: &str) -> Vec<String> {
  // Remove HTML comments first.
  let mut cleaned = String::with_capacity(body.len());
  let bytes = body.as_bytes();
  let mut i = 0usize;
  while i < bytes.len() {
    if bytes[i..].starts_with(b"<!--") {
      if let Some(rel_end) = body[i + 4..].find("-->") {
        i = i + 4 + rel_end + 3;
        continue;
      } else {
        break;
      }
    }
    let ch = body[i..].chars().next().unwrap_or('\0');
    cleaned.push(ch);
    i += ch.len_utf8();
  }

  let mut lines = Vec::new();
  let mut fence: Option<(char, usize)> = None;
  for line in cleaned.lines() {
    let trimmed_start = line.trim_start_matches(' ');
    let leading_spaces = line.len() - trimmed_start.len();
    if let Some((fch, flen)) = fence {
      if leading_spaces <= 3 {
        let count = trimmed_start.chars().take_while(|&c| c == fch).count();
        let rest = &trimmed_start[count..];
        if count >= flen && rest.chars().all(|c| c == ' ' || c == '\t' || c == '\r') {
          fence = None;
        }
      }
      continue;
    }
    if leading_spaces <= 3 {
      if let Some(first) = trimmed_start.chars().next() {
        if first == '`' || first == '~' {
          let count = trimmed_start.chars().take_while(|&c| c == first).count();
          let rest = &trimmed_start[count..];
          if count >= 3 && (first != '`' || !rest.contains('`')) {
            fence = Some((first, count));
            continue;
          }
        }
      }
    }
    lines.push(line.to_owned());
  }
  lines
}

fn body_has_mbt_or_shift_left_declaration(body: &str) -> bool {
  for line in strip_html_comments_and_fences(body) {
    let trimmed = strip_list_marker(&line);
    if heading_text(&line) == Some(SHIFT_LEFT_HEADING) {
      return true;
    }
    if trimmed.starts_with("MBT #") || trimmed.starts_with("MBT 対象外") {
      return true;
    }
  }
  false
}

fn heading_level_and_text(line: &str) -> Option<(usize, &str)> {
  let trimmed_start = line.trim_start_matches(' ');
  if line.len() - trimmed_start.len() > 3 {
    return None;
  }
  let hashes = trimmed_start.bytes().take_while(|&b| b == b'#').count();
  if hashes == 0 || hashes > 6 {
    return None;
  }
  let rest = &trimmed_start[hashes..];
  if !rest.starts_with(' ') && !rest.starts_with('\t') {
    return None;
  }
  let text = rest.trim().trim_end_matches('#').trim();
  Some((hashes, text))
}

fn heading_text(line: &str) -> Option<&str> {
  heading_level_and_text(line).map(|(_, text)| text)
}

fn strip_list_marker(line: &str) -> &str {
  let trimmed = line.trim_start_matches(' ');
  if let Some(rest) =
    trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")).or_else(|| trimmed.strip_prefix("+ "))
  {
    return rest.trim_start();
  }
  let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
  if digits > 0 && trimmed[digits..].starts_with(". ") {
    return trimmed[digits + 2..].trim_start();
  }
  trimmed
}

fn parse_entry_line(line: &str) -> Option<(&'static str, u64, String)> {
  let stripped = strip_list_marker(line);
  let (kind, rest) = if let Some(r) = stripped.strip_prefix("段") {
    ("段", r)
  } else if let Some(r) = stripped.strip_prefix("足す検査") {
    ("足す検査", r)
  } else {
    let r = stripped.strip_prefix("足さない理由")?;
    ("足さない理由", r)
  };
  let rest = rest.trim_start();
  let rest = rest.strip_prefix('#')?;
  let digit_len = rest.bytes().take_while(u8::is_ascii_digit).count();
  if digit_len == 0 {
    return None;
  }
  let issue: u64 = rest[..digit_len].parse().ok()?;
  let after_num = &rest[digit_len..];
  let after_num = after_num.trim_start();
  let value =
    after_num.strip_prefix(':').or_else(|| after_num.strip_prefix('：')).unwrap_or(after_num).trim().to_owned();
  Some((kind, issue, value))
}

fn parse_shift_left_section(body: &str) -> ParsedShiftLeft {
  let mut has_heading = false;
  let mut section_level: Option<usize> = None;
  let mut stages: BTreeMap<u64, Vec<String>> = BTreeMap::new();
  let mut checks: BTreeMap<u64, Vec<String>> = BTreeMap::new();
  let mut reasons: BTreeMap<u64, Vec<String>> = BTreeMap::new();

  for line in strip_html_comments_and_fences(body) {
    if let Some((level, text)) = heading_level_and_text(&line) {
      if let Some(active) = section_level {
        if level <= active {
          break;
        }
      } else if text == SHIFT_LEFT_HEADING {
        has_heading = true;
        section_level = Some(level);
        continue;
      }
    }
    if section_level.is_some() {
      if let Some((kind, issue, value)) = parse_entry_line(&line) {
        match kind {
          | "段" => stages.entry(issue).or_default().push(value),
          | "足す検査" => checks.entry(issue).or_default().push(value),
          | "足さない理由" => reasons.entry(issue).or_default().push(value),
          | _ => {},
        }
      }
    }
  }

  ParsedShiftLeft { has_heading, stages, checks, reasons }
}

fn is_nothing_text(text: &str) -> bool {
  let trimmed =
    text.trim().trim_matches(|c| matches!(c, '（' | '）' | '(' | ')' | '「' | '」' | '。' | '.' | ' ' | '\t'));
  if trimmed.is_empty() {
    return true;
  }
  let stripped = trimmed.strip_prefix("特に").unwrap_or(trimmed);
  if matches!(stripped, "なし" | "無し" | "ない") {
    return true;
  }
  let lower = stripped.to_ascii_lowercase();
  matches!(lower.as_str(), "n/a" | "na" | "none") || stripped.chars().all(|c| c == '-')
}

fn extract_backtick_spans(text: &str) -> Vec<String> {
  let mut spans = Vec::new();
  let mut parts = text.split('`');
  let _ = parts.next();
  while let Some(code) = parts.next() {
    if parts.next().is_some() {
      let trimmed = code.trim();
      if !trimmed.is_empty() {
        spans.push(trimmed.to_owned());
      }
    }
  }
  spans
}

fn extract_other_issue_refs(text: &str, own_issue: u64) -> Vec<u64> {
  let bytes = text.as_bytes();
  let mut found = BTreeSet::new();
  let mut i = 0usize;
  while i < bytes.len() {
    if bytes[i] == b'#' {
      let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_' || bytes[i - 1] == b'/');
      if prev_ok {
        let mut j = i + 1;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
          j += 1;
        }
        if j > i + 1 && (j == bytes.len() || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_')) {
          if let Ok(num) = text[i + 1..j].parse::<u64>() {
            if num > 0 && num != own_issue {
              found.insert(num);
            }
          }
        }
        i = j;
        continue;
      }
    }
    i += 1;
  }
  found.into_iter().collect()
}

fn check_entry_has_evidence(issue: u64, text: &str, changed_files: &BTreeSet<String>) -> bool {
  if is_nothing_text(text) {
    return false;
  }
  if !extract_other_issue_refs(text, issue).is_empty() {
    return true;
  }
  extract_backtick_spans(text).iter().any(|span| changed_files.contains(span))
}

fn evaluate_issue_shift_left(
  issue: u64,
  parsed: &ParsedShiftLeft,
  changed_files: &BTreeSet<String>,
) -> (ShiftLeftVerdict, String) {
  let stages = parsed.stages.get(&issue).map(Vec::as_slice).unwrap_or(&[]);
  let checks = parsed.checks.get(&issue).map(Vec::as_slice).unwrap_or(&[]);
  let reasons = parsed.reasons.get(&issue).map(Vec::as_slice).unwrap_or(&[]);

  let stage_count = u32::try_from(stages.len()).unwrap_or(u32::MAX);
  let stage_valid = !stages.is_empty() && stages.iter().all(|s| ShiftLeftStage::parse(s.trim().as_bytes()).is_some());
  let has_check_entry = !checks.is_empty();
  let check_has_evidence = has_check_entry && checks.iter().all(|c| check_entry_has_evidence(issue, c, changed_files));
  let has_reason_entry = !reasons.is_empty();
  let reason_valid = has_reason_entry && reasons.iter().all(|r| !is_nothing_text(r));

  let verdict = decide_shift_left(ShiftLeftInput::new(
    parsed.has_heading,
    stage_count,
    stage_valid,
    has_check_entry,
    check_has_evidence,
    has_reason_entry,
    reason_valid,
  ));

  let detail = match verdict {
    | ShiftLeftVerdict::PassWithCheck => format!("段: {} / 足す検査あり", stages.join("・")),
    | ShiftLeftVerdict::PassWithReason => format!("段: {} / 足さない理由あり（人手確認対象）", stages.join("・")),
    | ShiftLeftVerdict::FailMissingHeading => format!("見出し `{SHIFT_LEFT_HEADING}` がありません"),
    | ShiftLeftVerdict::FailMissingStage => format!("`段 #{issue}:` がありません"),
    | ShiftLeftVerdict::FailDuplicateStage => format!("`段 #{issue}:` が複数行あります（1 つだけ記載してください）"),
    | ShiftLeftVerdict::FailInvalidStage => {
      format!(
        "段 `{}` は許可された 7 段階（設計・Spec・Quint・静的検査・試験の強さ・レビュー・CI・運用）外です",
        stages.join("・")
      )
    },
    | ShiftLeftVerdict::FailConflictingCheckAndReason => {
      "`足す検査` と `足さない理由` の両方が記載されています".to_owned()
    },
    | ShiftLeftVerdict::FailMissingCheckAndReason => {
      format!("`足す検査 #{issue}:` も `足さない理由 #{issue}:` もありません")
    },
    | ShiftLeftVerdict::FailInvalidCheckEvidence => {
      format!("`足す検査 #{issue}:` にこの PR の差分ファイルパス（バッククォート囲み）または別 issue 番号（#{issue} 以外）がありません")
    },
    | ShiftLeftVerdict::FailInvalidReason => format!("`足さない理由 #{issue}:` が空または「なし」のみです"),
  };

  (verdict, detail)
}

fn collect_changed_files(root: &Path, base: Option<&str>, head: Option<&str>) -> Result<BTreeSet<String>, String> {
  let Some(base_ref) = base else {
    return Ok(BTreeSet::new());
  };
  let head_ref = head.unwrap_or("HEAD");
  let range = format!("{base_ref}...{head_ref}");
  let mut cmd = Command::new("git");
  cmd.current_dir(root).args(["diff", "--name-only", &range]);
  let output = cmd.output().map_err(|err| format!("git diff --name-only を起動できません: {err}"))?;
  if !output.status.success() {
    // merge_group 等で 3-dot が使えない場合は 2-dot へフォールバック。
    let mut fallback = Command::new("git");
    fallback.current_dir(root).args(["diff", "--name-only", &format!("{base_ref}..{head_ref}")]);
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
