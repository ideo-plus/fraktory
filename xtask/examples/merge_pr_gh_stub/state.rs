//! Persistent state table for the Rust `gh` test stub (`merge-pr-gh-stub`).
//!
//! Shared by the stub example binary (`examples/merge_pr_gh_stub/main.rs`) and the integration test suite
//! (`tests/merge_pr.rs`) so both read and write the exact same typed schema without shell or `jq` glue.

use std::{collections::BTreeMap, fs, path::Path};

use serde::{Deserialize, Serialize};

/// Name of the JSON state file stored inside `GH_STUB_DIR`.
pub const STATE_FILE: &str = "state.json";

/// Name of the newline-delimited invocation log stored inside `GH_STUB_DIR`.
pub const CALLS_FILE: &str = "calls";

/// Full deterministic state of the stubbed GitHub repository.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StubState {
  /// Mapping from git branch name to its open pull request number.
  pub branches: BTreeMap<String, u64>,
  /// Pull request records keyed by PR number.
  pub pull_requests: BTreeMap<u64, PullRequestRecord>,
  /// Checks reported by `gh pr checks`.
  pub checks: Vec<CheckRecord>,
  /// Count of unresolved review threads reported by GraphQL `reviewThreads`.
  pub unresolved_threads: u64,
  /// Workflow runs keyed by run ID (`101`, `102`, ...).
  pub runs: BTreeMap<u64, RunRecord>,
  /// Number of `gh workflow run` dispatches recorded so far.
  pub dispatch_count: u64,
  /// When true, `gh workflow run` fails with HTTP 403.
  pub dispatch_fail: bool,
  /// When true, `gh workflow run` succeeds without printing a run URL.
  pub dispatch_no_url: bool,
  /// Whether the base branch has a merge queue enabled.
  pub merge_queue: bool,
  /// When true, GraphQL reports `isMergeQueueEnabled = false` even while `merge_queue` is true.
  pub merge_queue_hidden: bool,
  /// When true, `gh pr merge --auto` fails on a merge-queue base (`Pull request is in clean status`).
  pub auto_rejected: bool,
  /// Optional GraphQL error message returned by `enqueuePullRequest`.
  pub enqueue_reject: Option<String>,
  /// Optional `owner/name` repository enforced on `gh api` calls.
  pub expected_repository: Option<String>,
}

/// State of a single pull request in the stub table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullRequestRecord {
  pub number: u64,
  pub head_ref_oid: String,
  /// Optional head SHA returned by GraphQL after `gh pr view` (simulates a concurrent push).
  pub graphql_head_ref_oid: Option<String>,
  pub state: String,
  pub merge_state_status: String,
  pub is_in_merge_queue: bool,
  pub auto_merge_enabled: bool,
  pub issue_comments: Vec<CommentRecord>,
  pub review_comments: Vec<CommentRecord>,
  pub reviews: Vec<ReviewRecord>,
}

/// A single check entry returned by `gh pr checks`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckRecord {
  pub name: String,
  pub bucket: String,
}

/// A single workflow run entry returned by `gh run view`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
  pub status: String,
  pub conclusion: String,
  pub created_at: String,
  pub url: String,
  /// Number of times `gh run view` returns HTTP 404 before returning the run.
  pub missing_remaining: u64,
  /// Number of times `gh run view` returns `in_progress` before returning `status`.
  pub pending_remaining: u64,
  /// When true, `gh run view` fails immediately with HTTP 403.
  pub forbidden: bool,
}

/// An issue or review comment timestamp entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommentRecord {
  pub created_at: String,
  pub updated_at: String,
}

/// A GraphQL pull request review timestamp entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReviewRecord {
  pub submitted_at: Option<String>,
  pub updated_at: String,
}

/// Loads `StubState` from `dir/state.json`.
pub fn load_state(dir: &Path) -> Result<StubState, String> {
  let path = dir.join(STATE_FILE);
  let text = fs::read_to_string(&path).map_err(|error| format!("failed to read {}: {error}", path.display()))?;
  serde_json::from_str(&text).map_err(|error| format!("failed to parse {}: {error}", path.display()))
}

/// Writes `StubState` atomically to `dir/state.json`.
pub fn save_state(dir: &Path, state: &StubState) -> Result<(), String> {
  let path = dir.join(STATE_FILE);
  let tmp = dir.join(format!("{STATE_FILE}.tmp.{}", std::process::id()));
  let text = serde_json::to_string_pretty(state).map_err(|error| format!("failed to serialize state: {error}"))?;
  fs::write(&tmp, text).map_err(|error| format!("failed to write {}: {error}", tmp.display()))?;
  fs::rename(&tmp, &path).map_err(|error| format!("failed to replace {}: {error}", path.display()))
}
