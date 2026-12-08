//! Deterministic Rust `gh` CLI stub for `xtask merge-pr` integration tests.
//!
//! Reads and mutates `GH_STUB_DIR/state.json`, appends every invocation to `GH_STUB_DIR/calls`, verifies every
//! `--jq` filter that `xtask merge-pr` passes, and responds to `pr view`, `pr checks`, `repo view`, `workflow run`,
//! `run view`, `api`, and `pr merge` without shelling out to `jq`.

mod state;

use std::{
  env,
  fs::OpenOptions,
  io::Write,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use state::{load_state, save_state, PullRequestRecord, StubState, CALLS_FILE};

const PR_VIEW_JQ: &str = r#""\(.number) \(.headRefOid) \(.state)""#;
const PR_CHECKS_JQ: &str = r#".[] | "\(.bucket) \(.name)""#;
const REPO_VIEW_JQ: &str = r#""\(.owner.login) \(.name)""#;
const RUN_VIEW_JQ: &str = r#""\(.status) \(.createdAt) \(.url) \(.conclusion)""#;
const THREADS_JQ: &str =
  r#".data.repository.pullRequest.reviewThreads | "\(.totalCount) \([.nodes[] | select(.isResolved | not)] | length)""#;
const MERGE_QUEUE_JQ: &str =
  r#".data.repository.pullRequest | "\(.id) \(.isMergeQueueEnabled) \(.isInMergeQueue) \(.headRefOid)""#;
const AFTER_MERGE_JQ: &str =
  r#".data.repository.pullRequest | "\(.state) \(.isInMergeQueue) \(.autoMergeRequest != null) \(.headRefOid)""#;
const ENQUEUE_JQ: &str = r#".data.enqueuePullRequest.mergeQueueEntry.state // """#;
const REVIEWS_JQ_PREFIX: &str =
  r#"[.data.repository.pullRequest.reviews.nodes[] | select(.submittedAt != null and .updatedAt >= ""#;
const REVIEWS_JQ_SUFFIX: &str = r#"")] | length"#;
const COMMENTS_JQ: &str = "length";

fn main() -> ExitCode {
  let args: Vec<String> = env::args().skip(1).collect();
  let Some(dir) = env::var_os("GH_STUB_DIR").map(PathBuf::from) else {
    eprintln!("GH_STUB_DIR is not set");
    return ExitCode::FAILURE;
  };
  if let Err(error) = append_call(&dir, &args.join(" ")) {
    eprintln!("{error}");
    return ExitCode::FAILURE;
  }
  let mut stub = match load_state(&dir) {
    | Ok(state) => state,
    | Err(error) => {
      eprintln!("{error}");
      return ExitCode::FAILURE;
    },
  };
  let (jq_filter, positional) = extract_jq_filter(&args);
  let code = dispatch(&dir, &mut stub, jq_filter.as_deref(), &positional);
  ExitCode::from(code)
}

fn append_call(dir: &Path, line: &str) -> Result<(), String> {
  let path = dir.join(CALLS_FILE);
  let mut file = OpenOptions::new()
    .create(true)
    .append(true)
    .open(&path)
    .map_err(|error| format!("failed to open {}: {error}", path.display()))?;
  writeln!(file, "{line}").map_err(|error| format!("failed to write {}: {error}", path.display()))
}

fn extract_jq_filter(args: &[String]) -> (Option<String>, Vec<String>) {
  let mut filter = None;
  let mut rest = Vec::with_capacity(args.len());
  let mut i = 0;
  while i < args.len() {
    if args[i] == "--jq" {
      if let Some(value) = args.get(i + 1) {
        filter = Some(value.clone());
        i += 2;
        continue;
      }
    }
    rest.push(args[i].clone());
    i += 1;
  }
  (filter, rest)
}

fn require_jq(command: &str, actual: Option<&str>, expected: &str) -> Result<(), u8> {
  if actual == Some(expected) {
    Ok(())
  } else {
    eprintln!("gh のスタブ: {command} の --jq が期待と違う (got={actual:?}, expected={expected:?})");
    Err(1)
  }
}

fn dispatch(dir: &Path, state: &mut StubState, jq_filter: Option<&str>, args: &[String]) -> u8 {
  let first = args.first().map(String::as_str);
  let second = args.get(1).map(String::as_str);
  match (first, second) {
    | (Some("pr"), Some("view")) => handle_pr_view(state, jq_filter, &args[2..]),
    | (Some("pr"), Some("checks")) => handle_pr_checks(state, jq_filter),
    | (Some("repo"), Some("view")) => handle_repo_view(jq_filter),
    | (Some("workflow"), Some("run")) => handle_workflow_run(dir, state),
    | (Some("run"), Some("view")) => handle_run_view(dir, state, jq_filter, &args[2..]),
    | (Some("api"), _) => handle_api(dir, state, jq_filter, &args[1..]),
    | (Some("pr"), Some("merge")) => handle_pr_merge(dir, state, &args[2..]),
    | _ => {
      eprintln!("gh のスタブが知らない呼び出し: {}", args.join(" "));
      1
    },
  }
}

fn handle_pr_view(state: &StubState, jq_filter: Option<&str>, args: &[String]) -> u8 {
  if let Err(code) = require_jq("pr view", jq_filter, PR_VIEW_JQ) {
    return code;
  }
  let number = match args.first().map(String::as_str) {
    | Some(arg) if !arg.is_empty() && !arg.starts_with("--") => match arg.parse::<u64>() {
      | Ok(n) => n,
      | Err(_) => {
        eprintln!("GraphQL: Could not resolve to a PullRequest with the number of {arg}.");
        return 1;
      },
    },
    | _ => {
      let branch = current_git_branch();
      let Some(&number) = state.branches.get(&branch) else {
        eprintln!("no pull requests found for branch \"{branch}\"");
        return 1;
      };
      number
    },
  };
  let Some(pr) = state.pull_requests.get(&number) else {
    eprintln!("GraphQL: Could not resolve to a PullRequest with the number of {number}.");
    return 1;
  };
  println!("{} {} {}", pr.number, pr.head_ref_oid, pr.state);
  0
}

fn current_git_branch() -> String {
  Command::new("git")
    .args(["branch", "--show-current"])
    .output()
    .ok()
    .filter(|output| output.status.success())
    .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    .unwrap_or_default()
}

fn handle_pr_checks(state: &StubState, jq_filter: Option<&str>) -> u8 {
  if let Err(code) = require_jq("pr checks", jq_filter, PR_CHECKS_JQ) {
    return code;
  }
  let mut has_fail = false;
  let mut has_pending = false;
  for check in &state.checks {
    if check.bucket == "absent" {
      continue;
    }
    if check.bucket == "fail" {
      has_fail = true;
    } else if check.bucket == "pending" {
      has_pending = true;
    }
    println!("{} {}", check.bucket, check.name);
  }
  if has_fail {
    1
  } else if has_pending {
    8
  } else {
    0
  }
}

fn handle_repo_view(jq_filter: Option<&str>) -> u8 {
  if let Err(code) = require_jq("repo view", jq_filter, REPO_VIEW_JQ) {
    return code;
  }
  // Matches real `gh repo view` without arguments: ignores `GH_REPO` and inspects `origin`.
  let output = Command::new("git").args(["remote", "get-url", "origin"]).output();
  let url = match output {
    | Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_owned(),
    | _ => {
      eprintln!("no git remotes found");
      return 1;
    },
  };
  if url.is_empty() {
    eprintln!("no git remotes found");
    return 1;
  }
  let trimmed = url.strip_suffix(".git").unwrap_or(&url);
  let after_host = trimmed
    .split_once("github.com:")
    .or_else(|| trimmed.split_once("github.com/"))
    .map(|(_, rest)| rest)
    .unwrap_or(trimmed);
  let Some((owner, name)) = after_host.split_once('/') else {
    eprintln!("could not parse owner/name from origin URL: {url}");
    return 1;
  };
  println!("{owner} {name}");
  0
}

fn handle_workflow_run(dir: &Path, state: &mut StubState) -> u8 {
  if state.dispatch_fail {
    eprintln!(
      "HTTP 403: Resource not accessible by integration \
       (https://api.github.com/repos/ideo-plus/fraktory/actions/workflows/review-thread-resolution.yml/dispatches)"
    );
    return 1;
  }
  state.dispatch_count += 1;
  let run_id = 100 + state.dispatch_count;
  if let Err(error) = save_state(dir, state) {
    eprintln!("{error}");
    return 1;
  }
  if !state.dispatch_no_url {
    println!("https://github.com/ideo-plus/fraktory/actions/runs/{run_id}");
  }
  0
}

fn handle_run_view(dir: &Path, state: &mut StubState, jq_filter: Option<&str>, args: &[String]) -> u8 {
  if let Err(code) = require_jq("run view", jq_filter, RUN_VIEW_JQ) {
    return code;
  }
  let id_str = args.first().map(String::as_str).unwrap_or("");
  let Ok(id) = id_str.parse::<u64>() else {
    eprintln!("HTTP 404: Not Found (https://api.github.com/repos/ideo-plus/fraktory/actions/runs/{id_str})");
    return 1;
  };
  let Some(run) = state.runs.get_mut(&id) else {
    eprintln!("HTTP 404: Not Found (https://api.github.com/repos/ideo-plus/fraktory/actions/runs/{id})");
    return 1;
  };
  if run.forbidden {
    eprintln!(
      "HTTP 403: Resource not accessible by integration \
       (https://api.github.com/repos/ideo-plus/fraktory/actions/runs/{id})"
    );
    return 1;
  }
  if run.missing_remaining > 0 {
    run.missing_remaining -= 1;
    if let Err(error) = save_state(dir, state) {
      eprintln!("{error}");
      return 1;
    }
    eprintln!(
      "failed to get run: HTTP 404: Not Found \
       (https://api.github.com/repos/ideo-plus/fraktory/actions/runs/{id}?exclude_pull_requests=true)"
    );
    return 1;
  }
  if run.pending_remaining > 0 {
    run.pending_remaining -= 1;
    let created_at = run.created_at.clone();
    let url = run.url.clone();
    if let Err(error) = save_state(dir, state) {
      eprintln!("{error}");
      return 1;
    }
    println!("in_progress {created_at} {url} ");
    return 0;
  }
  println!("{} {} {} {}", run.status, run.created_at, run.url, run.conclusion);
  0
}

#[derive(Default)]
struct ApiArgs {
  endpoint: String,
  hostname: Option<String>,
  owner: Option<String>,
  name: Option<String>,
  number: Option<u64>,
  query: Option<String>,
  pull_request_id: Option<String>,
  expected_head_oid: Option<String>,
}

fn parse_api_args(args: &[String]) -> ApiArgs {
  let mut parsed = ApiArgs::default();
  let mut i = 0;
  while i < args.len() {
    match args[i].as_str() {
      | "-X" | "--method" | "-H" | "--header" => {
        i += 2;
      },
      | "--hostname" => {
        parsed.hostname = args.get(i + 1).cloned();
        i += 2;
      },
      | "-f" | "-F" | "--field" | "--raw-field" => {
        if let Some(pair) = args.get(i + 1) {
          if let Some(value) = pair.strip_prefix("number=") {
            parsed.number = value.parse().ok();
          } else if let Some(value) = pair.strip_prefix("query=") {
            parsed.query = Some(value.to_owned());
          } else if let Some(value) = pair.strip_prefix("pullRequestId=") {
            parsed.pull_request_id = Some(value.to_owned());
          } else if let Some(value) = pair.strip_prefix("expectedHeadOid=") {
            parsed.expected_head_oid = Some(value.to_owned());
          } else if let Some(value) = pair.strip_prefix("owner=") {
            parsed.owner = Some(value.to_owned());
          } else if let Some(value) = pair.strip_prefix("name=") {
            parsed.name = Some(value.to_owned());
          }
        }
        i += 2;
      },
      | "--paginate" => {
        i += 1;
      },
      | flag if flag.starts_with('-') => {
        i += 1;
      },
      | value => {
        if parsed.endpoint.is_empty() {
          parsed.endpoint = value.trim_start_matches('/').to_owned();
        }
        i += 1;
      },
    }
  }
  parsed
}

fn handle_api(dir: &Path, state: &mut StubState, jq_filter: Option<&str>, args: &[String]) -> u8 {
  let api = parse_api_args(args);
  let gh_repo = env::var("GH_REPO").unwrap_or_default();
  let want_hostname = (gh_repo.matches('/').count() >= 2).then_some("github.com");
  if api.hostname.as_deref() != want_hostname {
    eprintln!("gh api の --hostname が「{}」で、GH_REPO（{gh_repo}）と合わない", api.hostname.as_deref().unwrap_or(""));
    return 1;
  }

  if api.endpoint == "graphql" {
    return handle_graphql(dir, state, jq_filter, &api);
  }
  handle_rest_comments(state, jq_filter, &api.endpoint)
}

fn graphql_head(pr: &PullRequestRecord) -> &str {
  pr.graphql_head_ref_oid.as_deref().unwrap_or(&pr.head_ref_oid)
}

fn handle_graphql(dir: &Path, state: &mut StubState, jq_filter: Option<&str>, api: &ApiArgs) -> u8 {
  let query = api.query.as_deref().unwrap_or("");
  let queue_enabled = state.merge_queue && !state.merge_queue_hidden;

  if query.contains("enqueuePullRequest") {
    if let Err(code) = require_jq("api graphql (enqueuePullRequest)", jq_filter, ENQUEUE_JQ) {
      return code;
    }
    let pr_id = api.pull_request_id.as_deref().unwrap_or("");
    let Ok(number) = pr_id.strip_prefix("PR_").unwrap_or("").parse::<u64>() else {
      eprintln!("GraphQL: Could not resolve to a PullRequest with the number of {pr_id}.");
      return 1;
    };
    let Some(pr) = state.pull_requests.get_mut(&number) else {
      eprintln!("GraphQL: Could not resolve to a PullRequest with the number of {number}.");
      return 1;
    };
    if !queue_enabled {
      eprintln!("GraphQL: Merge queue is not enabled for this branch (enqueuePullRequest)");
      return 1;
    }
    if let Some(reason) = &state.enqueue_reject {
      eprintln!("GraphQL: {reason} (enqueuePullRequest)");
      return 1;
    }
    let expected_head = api.expected_head_oid.as_deref().unwrap_or("");
    if expected_head != graphql_head(pr) {
      eprintln!("GraphQL: Head branch was modified. Review and try the merge again. (enqueuePullRequest)");
      return 1;
    }
    if pr.is_in_merge_queue {
      eprintln!("GraphQL: Pull request is already in the merge queue (enqueuePullRequest)");
      return 1;
    }
    pr.is_in_merge_queue = true;
    if let Err(error) = save_state(dir, state) {
      eprintln!("{error}");
      return 1;
    }
    if let Err(error) = append_call(dir, &format!("enqueue {pr_id} {expected_head}")) {
      eprintln!("{error}");
      return 1;
    }
    println!("QUEUED");
    return 0;
  }

  let repo = format!("{}/{}", api.owner.as_deref().unwrap_or(""), api.name.as_deref().unwrap_or(""));
  if let Some(expected) = &state.expected_repository {
    if &repo != expected {
      eprintln!("GraphQL: Could not resolve to a Repository with the name '{repo}'. (repository)");
      return 1;
    }
  }

  if query.contains("reviewThreads") {
    if let Err(code) = require_jq("api graphql (reviewThreads)", jq_filter, THREADS_JQ) {
      return code;
    }
    let total = state.unresolved_threads + 1;
    println!("{total} {}", state.unresolved_threads);
    return 0;
  }

  let Some(number) = api.number else {
    eprintln!("GraphQL: missing pull request number");
    return 1;
  };
  let Some(pr) = state.pull_requests.get(&number) else {
    eprintln!("GraphQL: Could not resolve to a PullRequest with the number of {number}.");
    return 1;
  };

  if query.contains("reviews(") {
    let Some(cutoff) = jq_filter.and_then(extract_reviews_cutoff) else {
      eprintln!("gh のスタブ: api graphql (reviews) の --jq が期待と違う (got={jq_filter:?})");
      return 1;
    };
    let count =
      pr.reviews.iter().filter(|review| review.submitted_at.is_some() && review.updated_at.as_str() >= cutoff).count();
    println!("{count}");
    return 0;
  }

  if query.contains("isMergeQueueEnabled") {
    if let Err(code) = require_jq("api graphql (isMergeQueueEnabled)", jq_filter, MERGE_QUEUE_JQ) {
      return code;
    }
    println!("PR_{} {} {} {}", pr.number, queue_enabled, pr.is_in_merge_queue, graphql_head(pr));
    return 0;
  }

  if query.contains("autoMergeRequest") {
    if let Err(code) = require_jq("api graphql (autoMergeRequest)", jq_filter, AFTER_MERGE_JQ) {
      return code;
    }
    println!("{} {} {} {}", pr.state, pr.is_in_merge_queue, pr.auto_merge_enabled, graphql_head(pr));
    return 0;
  }

  eprintln!("gh のスタブが知らない GraphQL クエリ: {query}");
  1
}

fn extract_reviews_cutoff(filter: &str) -> Option<&str> {
  let cutoff = filter.strip_prefix(REVIEWS_JQ_PREFIX)?.strip_suffix(REVIEWS_JQ_SUFFIX)?;
  (!cutoff.is_empty() && !cutoff.contains('"')).then_some(cutoff)
}

fn handle_rest_comments(state: &StubState, jq_filter: Option<&str>, endpoint: &str) -> u8 {
  if let Err(code) = require_jq("api comments", jq_filter, COMMENTS_JQ) {
    return code;
  }
  let (path, query) = match endpoint.split_once('?') {
    | Some((path, query)) => (path, Some(query)),
    | None => (endpoint, None),
  };
  let since = query.and_then(|q| q.split('&').find_map(|param| param.strip_prefix("since="))).unwrap_or("");
  let segments: Vec<&str> = path.split('/').collect();
  let ["repos", owner, name, kind, pr_str, "comments"] = segments.as_slice() else {
    eprintln!("gh のスタブが知らない呼び出し: api {endpoint}");
    return 1;
  };
  let repo = format!("{owner}/{name}");
  if let Some(expected) = &state.expected_repository {
    if &repo != expected {
      eprintln!("gh: Not Found (HTTP 404)");
      return 1;
    }
  }
  let Ok(number) = pr_str.parse::<u64>() else {
    eprintln!("gh: Not Found (HTTP 404)");
    return 1;
  };
  let Some(pr) = state.pull_requests.get(&number) else {
    eprintln!("gh: Not Found (HTTP 404)");
    return 1;
  };
  let comments = match *kind {
    | "issues" => &pr.issue_comments,
    | "pulls" => &pr.review_comments,
    | _ => {
      eprintln!("gh のスタブが知らない呼び出し: api {endpoint}");
      return 1;
    },
  };
  // GitHub REST `since=` filters by `updated_at` even when `created_at` precedes `since`.
  let count = comments
    .iter()
    .filter(|comment| !comment.created_at.is_empty() && (since.is_empty() || comment.updated_at.as_str() >= since))
    .count();
  println!("{count}");
  0
}

fn handle_pr_merge(dir: &Path, state: &mut StubState, args: &[String]) -> u8 {
  let number_str = args.first().map(String::as_str).unwrap_or("");
  let Ok(number) = number_str.parse::<u64>() else {
    eprintln!("GraphQL: Could not resolve to a PullRequest with the number of {number_str}.");
    return 1;
  };
  let has_auto = args.iter().any(|arg| arg == "--auto");
  let match_head = args.windows(2).find_map(|pair| (pair[0] == "--match-head-commit").then_some(pair[1].as_str()));

  let Some(pr) = state.pull_requests.get_mut(&number) else {
    eprintln!("GraphQL: Could not resolve to a PullRequest with the number of {number}.");
    return 1;
  };

  if state.merge_queue {
    if pr.is_in_merge_queue {
      eprintln!("! Pull request ideo-plus/fraktory#{number} is already queued to merge");
      return 0;
    }
    eprintln!("! The merge strategy for main is set by the merge queue");
    if has_auto && state.auto_rejected {
      eprintln!("GraphQL: Pull request is in clean status (enablePullRequestAutoMerge)");
      return 1;
    }
    if pr.merge_state_status == "CLEAN" {
      pr.is_in_merge_queue = true;
    } else {
      pr.auto_merge_enabled = true;
    }
    if let Err(error) = save_state(dir, state) {
      eprintln!("{error}");
      return 1;
    }
    return 0;
  }

  if has_auto {
    eprintln!("GraphQL: Pull request Auto merge is not allowed for this repository (enablePullRequestAutoMerge)");
    return 1;
  }
  if let Some(expected) = match_head {
    if expected != pr.head_ref_oid {
      eprintln!("GraphQL: Head branch was modified. Review and try the merge again. (mergePullRequest)");
      return 1;
    }
  }
  pr.state = "MERGED".to_owned();
  if let Err(error) = save_state(dir, state) {
    eprintln!("{error}");
    return 1;
  }
  0
}
