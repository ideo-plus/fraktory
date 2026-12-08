//! Integration tests of `xtask merge-pr` (and its `scripts/takt/merge-pr.sh` entrypoint) with `gh` replaced by the
//! Rust `merge-pr-gh-stub` example binary on `PATH`.
//!
//! Every test runs in its own temporary git repository and stub directory (`GH_STUB_DIR`), driven by a deterministic
//! `StubState` table serialized to `state.json`.

#[path = "../examples/merge_pr_gh_stub/state.rs"]
mod stub_state;

use std::{
  collections::BTreeMap,
  env,
  ffi::OsStr,
  fs,
  os::unix::fs::symlink,
  path::{Path, PathBuf},
  process::{Command, Output},
  sync::{
    atomic::{AtomicUsize, Ordering},
    OnceLock,
  },
};

use stub_state::{
  load_state, save_state, CheckRecord, CommentRecord, PullRequestRecord, ReviewRecord, RunRecord, StubState, CALLS_FILE,
};

const OTHER_HEAD: &str = "1111111111111111111111111111111111111111";
const PR24_HEAD: &str = "2424242424242424242424242424242424242424";

const BEFORE_REEVAL: &str = "2026-12-05T05:59:00Z";
const REEVAL_AT: &str = "2026-12-05T06:00:00Z";
const AFTER_REEVAL: &str = "2026-12-05T06:00:05Z";
const NEXT_REEVAL_AT: &str = "2026-12-05T06:01:00Z";

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
static GH_STUB_BIN: OnceLock<PathBuf> = OnceLock::new();

fn gh_stub_bin() -> &'static Path {
  GH_STUB_BIN.get_or_init(|| {
    let xtask_bin = Path::new(env!("CARGO_BIN_EXE_xtask"));
    let profile_dir = xtask_bin.parent().expect("xtask bin parent dir");
    let parent = profile_dir.parent().expect("cargo target dir");
    let target_dir = match env::var_os("CARGO_BUILD_TARGET") {
      | Some(triple) if !triple.is_empty() && parent.file_name() == Some(triple.as_os_str()) => {
        parent.parent().expect("cargo target root")
      },
      | _ => parent,
    };
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root");
    let mut cmd = Command::new(env!("CARGO"));
    cmd.current_dir(repo_root).env("CARGO_TARGET_DIR", target_dir).args([
      "build",
      "--quiet",
      "--locked",
      "-p",
      "xtask",
      "--example",
      "merge-pr-gh-stub",
      "--message-format=json",
    ]);
    if profile_dir.file_name() == Some(OsStr::new("release")) {
      cmd.arg("--release");
    }
    let output = cmd.output().expect("build merge-pr-gh-stub example");
    assert!(
      output.status.success(),
      "failed to build merge-pr-gh-stub example: {}",
      String::from_utf8_lossy(&output.stderr)
    );
    let stub_bin = String::from_utf8_lossy(&output.stdout)
      .lines()
      .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
      .filter(|msg| msg.get("reason").and_then(|v| v.as_str()) == Some("compiler-artifact"))
      .filter(|msg| msg.get("target").and_then(|t| t.get("name")).and_then(|v| v.as_str()) == Some("merge-pr-gh-stub"))
      .filter_map(|msg| msg.get("executable").and_then(|v| v.as_str()).map(PathBuf::from))
      .next_back()
      .expect("cargo build JSON did not report merge-pr-gh-stub executable");
    assert!(stub_bin.exists(), "expected stub binary at {}", stub_bin.display());
    stub_bin
  })
}

/// An isolated temporary git repository and Rust `gh` stub directory.
struct Fixture {
  base: PathBuf,
  bin_dir: PathBuf,
  repo_dir: PathBuf,
  stub_dir: PathBuf,
  feature_head: String,
}

impl Fixture {
  fn new(name: &str) -> Self {
    let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let base = env::temp_dir().join(format!("xtask-merge-pr-{}-{seq}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let bin_dir = base.join("bin");
    let repo_dir = base.join("repo");
    let stub_dir = base.join("stub");
    fs::create_dir_all(&bin_dir).expect("create bin dir");
    fs::create_dir_all(&stub_dir).expect("create stub dir");
    symlink(gh_stub_bin(), bin_dir.join("gh")).expect("symlink gh stub");
    fs::write(stub_dir.join(CALLS_FILE), "").expect("create calls log");

    git_ok(&base, &["-c", "init.defaultBranch=main", "init", repo_dir.to_str().unwrap()]);
    git_ok(&repo_dir, &["remote", "add", "origin", "https://github.com/ideo-plus/fraktory.git"]);
    git_ok(
      &repo_dir,
      &[
        "-c",
        "commit.gpgsign=false",
        "-c",
        "user.email=test@example.com",
        "-c",
        "user.name=test",
        "commit",
        "--allow-empty",
        "-m",
        "main",
      ],
    );
    git_ok(&repo_dir, &["switch", "-c", "feature"]);
    git_ok(
      &repo_dir,
      &[
        "-c",
        "commit.gpgsign=false",
        "-c",
        "user.email=test@example.com",
        "-c",
        "user.name=test",
        "commit",
        "--allow-empty",
        "-m",
        "feature",
      ],
    );
    let feature_head = git_stdout(&repo_dir, &["rev-parse", "HEAD"]);

    let mut branches = BTreeMap::new();
    branches.insert("feature".to_owned(), 30);

    let mut pull_requests = BTreeMap::new();
    pull_requests.insert(30, open_pr(30, &feature_head));
    pull_requests.insert(24, open_pr(24, PR24_HEAD));

    let mut runs = BTreeMap::new();
    runs.insert(101, completed_run(101, "success", REEVAL_AT));

    let state = StubState {
      branches,
      pull_requests,
      checks: default_checks("pass", "pass"),
      unresolved_threads: 0,
      runs,
      dispatch_count: 0,
      dispatch_fail: false,
      dispatch_no_url: false,
      merge_queue: false,
      merge_queue_hidden: false,
      auto_rejected: false,
      enqueue_reject: None,
      expected_repository: Some("ideo-plus/fraktory".to_owned()),
    };
    save_state(&stub_dir, &state).expect("write initial state");

    Self { base, bin_dir, repo_dir, stub_dir, feature_head }
  }

  fn switch_branch(&self, branch: &str) {
    git_ok(&self.repo_dir, &["switch", branch]);
  }

  fn remove_origin(&self) {
    git_ok(&self.repo_dir, &["remote", "remove", "origin"]);
  }

  fn set_origin(&self, url: &str) {
    git_ok(&self.repo_dir, &["remote", "set-url", "origin", url]);
  }

  fn mutate_state(&self, f: impl FnOnce(&mut StubState)) {
    let mut state = load_state(&self.stub_dir).expect("load state");
    f(&mut state);
    save_state(&self.stub_dir, &state).expect("save state");
  }

  fn set_checks(&self, gate: &str, comments: &str) {
    self.mutate_state(|state| {
      state.checks = default_checks(gate, comments);
    });
  }

  fn run(&self, args: &[&str]) -> Output {
    self.run_with_env(None, None, args)
  }

  fn run_with_gh_repo(&self, gh_repo: Option<&str>, args: &[&str]) -> Output {
    self.run_with_env(gh_repo, None, args)
  }

  fn run_with_env(&self, gh_repo: Option<&str>, timeout_seconds: Option<&str>, args: &[&str]) -> Output {
    let path = format!("{}:{}", self.bin_dir.display(), env::var("PATH").unwrap_or_default());
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    match gh_repo {
      | Some(value) => command.env("GH_REPO", value),
      | None => command.env_remove("GH_REPO"),
    };
    if let Some(timeout) = timeout_seconds {
      command.env("MERGE_PR_REEVAL_TIMEOUT_SECONDS", timeout);
    } else {
      command.env_remove("MERGE_PR_REEVAL_TIMEOUT_SECONDS");
    }
    command
      .current_dir(&self.repo_dir)
      .arg("merge-pr")
      .args(args)
      .env("PATH", path)
      .env("GH_STUB_DIR", &self.stub_dir)
      .env("MERGE_PR_REEVAL_POLL_SECONDS", "0")
      .output()
      .expect("run xtask merge-pr")
  }

  fn run_shell_entrypoint(&self, args: &[&str]) -> Output {
    let path = format!("{}:{}", self.bin_dir.display(), env::var("PATH").unwrap_or_default());
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root");
    let script = repo_root.join("scripts/takt/merge-pr.sh");
    Command::new("bash")
      .current_dir(&self.repo_dir)
      .arg(script)
      .args(args)
      .env("PATH", path)
      .env("GH_STUB_DIR", &self.stub_dir)
      .env("MERGE_PR_REEVAL_POLL_SECONDS", "0")
      .env_remove("GH_REPO")
      .output()
      .expect("run scripts/takt/merge-pr.sh")
  }

  fn calls(&self) -> Vec<String> {
    fs::read_to_string(self.stub_dir.join(CALLS_FILE)).expect("read calls").lines().map(str::to_owned).collect()
  }

  fn merge_and_enqueue_calls(&self) -> Vec<String> {
    self.calls().into_iter().filter(|call| call.starts_with("pr merge ") || call.starts_with("enqueue ")).collect()
  }

  fn assert_dispatch(&self, want_pr: u64) {
    let dispatches: Vec<String> = self.calls().into_iter().filter(|call| call.starts_with("workflow run ")).collect();
    assert_eq!(dispatches.len(), 1, "expected 1 workflow run call, got: {dispatches:?}");
    let words: Vec<&str> = dispatches[0].split_whitespace().collect();
    assert_eq!(words.get(2).copied(), Some("review-thread-resolution.yml"), "{dispatches:?}");
    let mut ref_name = None;
    let mut pr_number = None;
    let mut wait = None;
    let mut i = 3;
    while i < words.len() {
      match words[i] {
        | "--ref" | "-r" => {
          ref_name = words.get(i + 1).copied();
          i += 2;
        },
        | arg if arg.starts_with("--ref=") => {
          ref_name = arg.strip_prefix("--ref=");
          i += 1;
        },
        | "-f" | "-F" | "--field" | "--raw-field" => {
          if let Some(pair) = words.get(i + 1).copied() {
            if let Some(value) = pair.strip_prefix("pr_number=") {
              pr_number = Some(value);
            } else if let Some(value) = pair.strip_prefix("wait_for_other_checks=") {
              wait = Some(value);
            }
          }
          i += 2;
        },
        | _ => i += 1,
      }
    }
    assert_eq!(ref_name, Some("main"), "{dispatches:?}");
    assert_eq!(pr_number, Some(want_pr.to_string()).as_deref(), "{dispatches:?}");
    assert_eq!(wait, Some("false"), "{dispatches:?}");
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.base);
  }
}

fn open_pr(number: u64, head: &str) -> PullRequestRecord {
  PullRequestRecord {
    number,
    head_ref_oid: head.to_owned(),
    graphql_head_ref_oid: None,
    state: "OPEN".to_owned(),
    merge_state_status: "CLEAN".to_owned(),
    is_in_merge_queue: false,
    auto_merge_enabled: false,
    issue_comments: Vec::new(),
    review_comments: Vec::new(),
    reviews: Vec::new(),
  }
}

fn completed_run(id: u64, conclusion: &str, created_at: &str) -> RunRecord {
  RunRecord {
    status: "completed".to_owned(),
    conclusion: conclusion.to_owned(),
    created_at: created_at.to_owned(),
    url: format!("https://github.com/ideo-plus/fraktory/actions/runs/{id}"),
    missing_remaining: 0,
    pending_remaining: 0,
    forbidden: false,
  }
}

fn default_checks(gate: &str, comments: &str) -> Vec<CheckRecord> {
  [
    ("refresh / Refresh review-thread state", "pass"),
    ("Fraktory CI Gate", gate),
    (
      "(github.event.action != 'edited' || github.event.changes.base) && 'Fraktory CI Gate' || 'Fraktory CI skipped for text edit'",
      "skipping",
    ),
    ("Run CI", "skipping"),
    ("Run CI / Rust and Quint", "pass"),
    ("CodeRabbit", "pass"),
    ("Check unresolved comments", comments),
  ]
  .into_iter()
  .filter(|(_, bucket)| *bucket != "absent")
  .map(|(name, bucket)| CheckRecord { name: name.to_owned(), bucket: bucket.to_owned() })
  .collect()
}

fn plain_merge_calls(number: u64, head: &str) -> Vec<String> {
  vec![
    format!("pr merge {number} --auto --squash --match-head-commit {head}"),
    format!("pr merge {number} --squash --match-head-commit {head}"),
  ]
}

fn git_ok(dir: &Path, args: &[&str]) {
  let output = Command::new("git").current_dir(dir).args(args).output().expect("run git");
  assert!(output.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&output.stderr));
}

fn git_stdout(dir: &Path, args: &[&str]) -> String {
  let output = Command::new("git").current_dir(dir).args(args).output().expect("run git");
  assert!(output.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&output.stderr));
  String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn assert_outcome(output: &Output, expected: &str) {
  assert!(
    output.status.success(),
    "expected exit 0, got {:?}, stderr: {}",
    output.status.code(),
    String::from_utf8_lossy(&output.stderr)
  );
  assert_eq!(String::from_utf8_lossy(&output.stdout), expected, "stderr: {}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn no_arg_merges_current_branch_pr_at_local_head_and_dispatches_reevaluation() {
  let fx = Fixture::new("no-arg");
  let output = fx.run(&[]);
  assert_outcome(&output, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(30, &fx.feature_head));
  fx.assert_dispatch(30);
}

#[test]
fn no_arg_dry_run_checks_without_merging() {
  let fx = Fixture::new("no-arg-dry");
  let output = fx.run(&["--dry-run"]);
  assert_outcome(&output, "SUCCESS");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn no_arg_fails_when_pr_head_differs_from_local_head() {
  let fx = Fixture::new("no-arg-head");
  fx.mutate_state(|state| {
    state.pull_requests.get_mut(&30).unwrap().head_ref_oid = OTHER_HEAD.to_owned();
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn no_arg_fails_when_current_branch_has_no_pr() {
  let fx = Fixture::new("no-arg-no-pr");
  fx.switch_branch("main");
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn merges_pinned_to_the_head_of_the_pull_request_from_another_branch() {
  let fx = Fixture::new("number-other-branch");
  fx.switch_branch("main");
  let output = fx.run(&["24"]);
  assert_outcome(&output, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(24, PR24_HEAD));
  fx.assert_dispatch(24);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(stderr.contains(&format!("merge: PR #24 を HEAD {PR24_HEAD} に固定してマージした")), "{stderr}");
}

#[test]
fn dry_run_with_number_does_not_merge() {
  let fx = Fixture::new("number-dry");
  fx.switch_branch("main");
  let output = fx.run(&["--dry-run", "24"]);
  assert_outcome(&output, "SUCCESS");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn number_merges_specified_pr_even_when_branch_has_another_pr() {
  let fx = Fixture::new("number-on-other-pr");
  let output = fx.run(&["24"]);
  assert_outcome(&output, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(24, PR24_HEAD));
}

#[test]
fn an_unreadable_pull_request_fails() {
  let fx = Fixture::new("number-missing");
  fx.switch_branch("main");
  let output = fx.run(&["99"]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
  assert!(String::from_utf8_lossy(&output.stderr).contains("merge: PR #99 を読めない"));
}

#[test]
fn comments_check_failure_fails() {
  let fx = Fixture::new("comments-failure");
  fx.set_checks("pass", "fail");
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn comments_check_failure_with_number_fails() {
  let fx = Fixture::new("comments-failure-number");
  fx.switch_branch("main");
  fx.set_checks("pass", "fail");
  let output = fx.run(&["24"]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn comments_check_pending_retries() {
  let fx = Fixture::new("comments-pending");
  fx.set_checks("pass", "pending");
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn comments_check_absent_retries() {
  let fx = Fixture::new("comments-absent");
  fx.set_checks("pass", "absent");
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn ci_gate_pending_retries() {
  let fx = Fixture::new("gate-pending");
  fx.set_checks("pending", "pass");
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn ci_gate_failure_fails() {
  let fx = Fixture::new("gate-failure");
  fx.set_checks("fail", "pass");
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn unresolved_review_threads_fails() {
  let fx = Fixture::new("threads");
  fx.mutate_state(|state| {
    state.unresolved_threads = 2;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn reevaluation_failure_fails_even_when_status_is_pass() {
  let fx = Fixture::new("reeval-failure");
  fx.mutate_state(|state| {
    state.runs.insert(101, completed_run(101, "failure", REEVAL_AT));
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn reevaluation_failure_with_number_fails() {
  let fx = Fixture::new("reeval-failure-number");
  fx.switch_branch("main");
  fx.mutate_state(|state| {
    state.runs.insert(101, completed_run(101, "failure", REEVAL_AT));
  });
  let output = fx.run(&["24"]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn reevaluation_failure_in_dry_run_fails() {
  let fx = Fixture::new("reeval-failure-dry");
  fx.mutate_state(|state| {
    state.runs.insert(101, completed_run(101, "failure", REEVAL_AT));
  });
  let output = fx.run(&["--dry-run"]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn reevaluation_waits_for_in_progress_run_then_merges() {
  let fx = Fixture::new("reeval-wait");
  fx.mutate_state(|state| {
    state.runs.get_mut(&101).unwrap().pending_remaining = 2;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(30, &fx.feature_head));
}

#[test]
fn reevaluation_cancelled_retries() {
  let fx = Fixture::new("reeval-cancelled");
  fx.mutate_state(|state| {
    state.runs.insert(101, completed_run(101, "cancelled", REEVAL_AT));
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn reevaluation_timeout_retries_without_merging() {
  let fx = Fixture::new("reeval-timeout");
  fx.mutate_state(|state| {
    state.runs.get_mut(&101).unwrap().pending_remaining = 1_000_000;
  });
  let output = fx.run_with_env(None, Some("2"), &[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn dispatch_failure_fails() {
  let fx = Fixture::new("dispatch-fail");
  fx.mutate_state(|state| {
    state.dispatch_fail = true;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn dispatch_without_run_url_fails() {
  let fx = Fixture::new("dispatch-no-url");
  fx.mutate_state(|state| {
    state.dispatch_no_url = true;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn issue_comment_after_reevaluation_retries() {
  let fx = Fixture::new("issue-comment-after");
  fx.mutate_state(|state| {
    state
      .pull_requests
      .get_mut(&30)
      .unwrap()
      .issue_comments
      .push(CommentRecord { created_at: AFTER_REEVAL.to_owned(), updated_at: AFTER_REEVAL.to_owned() });
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn issue_comment_edited_after_reevaluation_retries() {
  let fx = Fixture::new("issue-comment-edited");
  fx.mutate_state(|state| {
    state
      .pull_requests
      .get_mut(&30)
      .unwrap()
      .issue_comments
      .push(CommentRecord { created_at: BEFORE_REEVAL.to_owned(), updated_at: AFTER_REEVAL.to_owned() });
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn review_comment_after_reevaluation_retries() {
  let fx = Fixture::new("review-comment-after");
  fx.mutate_state(|state| {
    state
      .pull_requests
      .get_mut(&30)
      .unwrap()
      .review_comments
      .push(CommentRecord { created_at: AFTER_REEVAL.to_owned(), updated_at: AFTER_REEVAL.to_owned() });
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn review_submitted_after_reevaluation_retries() {
  let fx = Fixture::new("review-after");
  fx.mutate_state(|state| {
    state
      .pull_requests
      .get_mut(&30)
      .unwrap()
      .reviews
      .push(ReviewRecord { submitted_at: Some(AFTER_REEVAL.to_owned()), updated_at: AFTER_REEVAL.to_owned() });
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn review_edited_after_reevaluation_retries() {
  let fx = Fixture::new("review-edited");
  fx.mutate_state(|state| {
    state
      .pull_requests
      .get_mut(&30)
      .unwrap()
      .reviews
      .push(ReviewRecord { submitted_at: Some(BEFORE_REEVAL.to_owned()), updated_at: AFTER_REEVAL.to_owned() });
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn comments_and_reviews_before_reevaluation_merge() {
  let fx = Fixture::new("comments-before");
  fx.mutate_state(|state| {
    let pr = state.pull_requests.get_mut(&30).unwrap();
    pr.issue_comments
      .push(CommentRecord { created_at: BEFORE_REEVAL.to_owned(), updated_at: BEFORE_REEVAL.to_owned() });
    pr.review_comments
      .push(CommentRecord { created_at: BEFORE_REEVAL.to_owned(), updated_at: BEFORE_REEVAL.to_owned() });
    pr.reviews
      .push(ReviewRecord { submitted_at: Some(BEFORE_REEVAL.to_owned()), updated_at: BEFORE_REEVAL.to_owned() });
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(30, &fx.feature_head));
}

#[test]
fn retry_then_merge_succeeds_after_newer_reevaluation() {
  let fx = Fixture::new("retry-then-merge");
  fx.mutate_state(|state| {
    state
      .pull_requests
      .get_mut(&30)
      .unwrap()
      .issue_comments
      .push(CommentRecord { created_at: AFTER_REEVAL.to_owned(), updated_at: AFTER_REEVAL.to_owned() });
    state.runs.insert(102, completed_run(102, "success", NEXT_REEVAL_AT));
  });
  let first = fx.run(&[]);
  assert_outcome(&first, "RETRY");
  assert!(fx.merge_and_enqueue_calls().is_empty());

  let second = fx.run(&[]);
  assert_outcome(&second, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(30, &fx.feature_head));
}

#[test]
fn merge_queue_enqueues_clean_pr_pinned_to_head() {
  let fx = Fixture::new("queue-clean");
  fx.mutate_state(|state| {
    state.merge_queue = true;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "PARTIAL_SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), [format!("enqueue PR_30 {}", fx.feature_head)]);
}

#[test]
fn merge_queue_enqueues_even_when_auto_merge_is_rejected() {
  let fx = Fixture::new("queue-auto-rejected");
  fx.mutate_state(|state| {
    state.merge_queue = true;
    state.auto_rejected = true;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "PARTIAL_SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), [format!("enqueue PR_30 {}", fx.feature_head)]);
}

#[test]
fn enqueues_pinned_to_the_head_on_a_base_with_a_merge_queue() {
  let fx = Fixture::new("queue-number");
  fx.switch_branch("main");
  fx.mutate_state(|state| {
    state.merge_queue = true;
  });
  let output = fx.run(&["24"]);
  assert_outcome(&output, "PARTIAL_SUCCESS");
  let calls = fx.calls();
  assert!(!calls.iter().any(|call| call.starts_with("pr merge ")), "{calls:?}");
  let enqueues: Vec<&String> = calls.iter().filter(|call| call.contains("pullRequestId=")).collect();
  assert_eq!(enqueues.len(), 1, "{calls:?}");
  assert!(enqueues[0].contains(&format!("-f pullRequestId=PR_24 -f expectedHeadOid={PR24_HEAD} ")), "{}", enqueues[0]);
  assert_eq!(fx.merge_and_enqueue_calls(), [format!("enqueue PR_24 {PR24_HEAD}")]);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(stderr.contains(&format!("merge: PR #24 をマージキューに入れた（HEAD {PR24_HEAD}）")), "{stderr}");
}

#[test]
fn merge_queue_enqueue_rejection_fails_with_github_reason() {
  let fx = Fixture::new("queue-rejected");
  fx.mutate_state(|state| {
    state.merge_queue = true;
    state.enqueue_reject = Some(r#"Pull request Required status check "Fraktory CI Gate" is expected."#.to_owned());
    state.pull_requests.get_mut(&30).unwrap().merge_state_status = "BLOCKED".to_owned();
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(stderr.contains(r#"Fraktory CI Gate" is expected"#), "{stderr}");
}

#[test]
fn merge_queue_already_queued_returns_partial_success_without_reenqueue() {
  let fx = Fixture::new("queue-already");
  fx.mutate_state(|state| {
    state.merge_queue = true;
    state.pull_requests.get_mut(&30).unwrap().is_in_merge_queue = true;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "PARTIAL_SUCCESS");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn merge_queue_dry_run_does_not_enqueue() {
  let fx = Fixture::new("queue-dry");
  fx.mutate_state(|state| {
    state.merge_queue = true;
  });
  let output = fx.run(&["--dry-run"]);
  assert_outcome(&output, "SUCCESS");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn merge_queue_hidden_falls_back_to_plain_merge_and_returns_partial_success() {
  let fx = Fixture::new("queue-hidden");
  fx.mutate_state(|state| {
    state.merge_queue = true;
    state.merge_queue_hidden = true;
    state.auto_rejected = true;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "PARTIAL_SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(30, &fx.feature_head));
}

#[test]
fn a_queue_entry_at_another_head_is_not_reported_as_queued() {
  let fx = Fixture::new("queue-moved");
  fx.mutate_state(|state| {
    state.merge_queue = true;
    let pr = state.pull_requests.get_mut(&24).unwrap();
    pr.is_in_merge_queue = true;
    pr.graphql_head_ref_oid = Some(OTHER_HEAD.to_owned());
  });
  let output = fx.run(&["24"]);
  assert_outcome(&output, "FAIL");
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(stderr.contains("merge: PR #24 をマージキューに入れられない: GraphQL: Head branch was modified"), "{stderr}");
}

#[test]
fn a_run_not_returned_yet_is_read_again() {
  let fx = Fixture::new("reeval-404");
  fx.mutate_state(|state| {
    state.runs.get_mut(&101).unwrap().missing_remaining = 2;
  });
  let output = fx.run(&[]);
  assert_outcome(&output, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(30, &fx.feature_head));
  assert_eq!(fx.calls().iter().filter(|call| call.starts_with("run view ")).count(), 3);
}

#[test]
fn reevaluation_404_forever_fails_after_multiple_reads() {
  let fx = Fixture::new("reeval-404-forever");
  fx.mutate_state(|state| {
    state.runs.remove(&101);
  });
  let output = fx.run_with_env(None, Some("2"), &[]);
  assert_outcome(&output, "FAIL");
  assert!(fx.merge_and_enqueue_calls().is_empty());
  let reads = fx.calls().iter().filter(|call| call.starts_with("run view ")).count();
  assert!(reads >= 2, "expected at least 2 run view calls, got {reads}");
}

#[test]
fn a_run_that_cannot_be_read_for_another_reason_fails_at_once() {
  let fx = Fixture::new("run-403");
  fx.mutate_state(|state| {
    state.runs.get_mut(&101).unwrap().forbidden = true;
  });
  let output = fx.run(&["--dry-run", "24"]);
  assert_outcome(&output, "FAIL");
  assert_eq!(fx.calls().iter().filter(|call| call.starts_with("run view ")).count(), 1);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(
    stderr.contains("merge: PR #24 の再評価の実行 101 を読めない: HTTP 403: Resource not accessible"),
    "{stderr}"
  );
}

#[test]
fn gh_repo_owner_repo_works_without_git_remote() {
  let fx = Fixture::new("gh-repo-no-remote");
  fx.remove_origin();
  let output = fx.run_with_gh_repo(Some("ideo-plus/fraktory"), &["--dry-run"]);
  assert_outcome(&output, "SUCCESS");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn gh_repo_host_owner_repo_works_without_git_remote() {
  let fx = Fixture::new("gh-repo-host-no-remote");
  fx.remove_origin();
  let output = fx.run_with_gh_repo(Some("j5ik2o.github.com/ideo-plus/fraktory"), &[]);
  assert_outcome(&output, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(30, &fx.feature_head));
}

#[test]
fn gh_repo_overrides_different_git_remote() {
  let fx = Fixture::new("gh-repo-over-remote");
  fx.set_origin("https://github.com/someone/fraktory-fork.git");
  fx.switch_branch("main");
  let output = fx.run_with_gh_repo(Some("ideo-plus/fraktory"), &["24"]);
  assert_outcome(&output, "SUCCESS");
  assert_eq!(fx.merge_and_enqueue_calls(), plain_merge_calls(24, PR24_HEAD));
}

#[test]
fn gh_repo_names_the_repository_of_every_query() {
  let fx = Fixture::new("gh-repo");
  fx.mutate_state(|state| {
    state.expected_repository = Some("someone/elsewhere".to_owned());
  });
  let output = fx.run_with_gh_repo(Some("j5ik2o.github.com/someone/elsewhere"), &["--dry-run", "24"]);
  assert_outcome(&output, "SUCCESS");
  let calls = fx.calls();
  assert!(!calls.iter().any(|call| call.starts_with("repo view")), "{calls:?}");
  let api: Vec<&String> = calls.iter().filter(|call| call.starts_with("api ")).collect();
  assert!(!api.is_empty());
  for call in &api {
    assert!(call.contains("-f owner=someone -f name=elsewhere") || call.contains("repos/someone/elsewhere/"), "{call}");
  }
  let pinned = calls.iter().filter(|call| call.ends_with(" --hostname github.com")).count();
  assert_eq!(pinned, api.len(), "{calls:?}");
}

#[test]
fn gh_repo_without_a_host_leaves_the_host_of_gh_api_to_gh() {
  let fx = Fixture::new("gh-repo-no-host");
  fx.mutate_state(|state| {
    state.expected_repository = Some("someone/elsewhere".to_owned());
  });
  let output = fx.run_with_gh_repo(Some("someone/elsewhere"), &["--dry-run", "24"]);
  assert_outcome(&output, "SUCCESS");
  let calls = fx.calls();
  assert!(calls.iter().any(|call| call.contains("-f owner=someone -f name=elsewhere")), "{calls:?}");
  assert!(!calls.iter().any(|call| call.contains("--hostname")), "{calls:?}");
}

#[test]
fn a_malformed_gh_repo_fails_without_calling_gh() {
  for gh_repo in [
    "https://github.com/ideo-plus/fraktory",
    "ideo-plus",
    "ideo-plus/fraktory/",
    "ideo-plus//fraktory",
    "github.com/ideo-plus/fraktory/x",
    "ideo-plus/frak tory",
    "ideo-plus/..",
    "ghe.example.com/ideo-plus/fraktory",
  ] {
    let fx = Fixture::new("gh-repo-malformed");
    fx.switch_branch("main");
    let output = fx.run_with_gh_repo(Some(gh_repo), &["24"]);
    assert_outcome(&output, "FAIL");
    assert!(fx.calls().is_empty(), "{gh_repo}: {:?}", fx.calls());
    assert!(
      String::from_utf8_lossy(&output.stderr).contains(&format!("merge: GH_REPO（{gh_repo}）")),
      "{gh_repo}: {}",
      String::from_utf8_lossy(&output.stderr)
    );
  }
}

#[test]
fn gh_repo_empty_falls_back_to_git_remote() {
  let fx = Fixture::new("gh-repo-empty");
  let output = fx.run_with_gh_repo(Some(""), &["--dry-run"]);
  assert_outcome(&output, "SUCCESS");
  assert!(fx.merge_and_enqueue_calls().is_empty());
}

#[test]
fn a_bad_argument_is_a_usage_error_without_calling_gh() {
  for args in [&["24x"][..], &[""], &["1", "2"]] {
    let fx = Fixture::new("usage");
    let output = fx.run(args);
    assert_eq!(output.status.code(), Some(2), "{args:?}");
    assert!(output.stdout.is_empty(), "{args:?}");
    assert!(fx.calls().is_empty(), "{args:?}");
  }
}

#[test]
fn a_bad_argument_comes_before_a_malformed_gh_repo() {
  let fx = Fixture::new("usage-gh-repo");
  let output = fx.run_with_gh_repo(Some("ideo-plus"), &["24x"]);
  assert_eq!(output.status.code(), Some(2));
  assert!(output.stdout.is_empty());
}

#[test]
fn shell_entrypoint_forwards_to_xtask_merge_pr() {
  let fx = Fixture::new("shell-entrypoint");
  let output = fx.run_shell_entrypoint(&["--dry-run"]);
  assert_outcome(&output, "SUCCESS");
  assert!(fx.merge_and_enqueue_calls().is_empty());
  fx.assert_dispatch(30);
}

#[test]
fn stub_rejects_unexpected_jq_filter() {
  let fx = Fixture::new("bad-jq");
  let output = Command::new(gh_stub_bin())
    .current_dir(&fx.repo_dir)
    .args(["pr", "view", "24", "--json", "number,headRefOid,state", "--jq", ".number"])
    .env("GH_STUB_DIR", &fx.stub_dir)
    .output()
    .expect("run gh stub");
  assert!(!output.status.success());
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(stderr.contains("pr view の --jq が期待と違う"), "{stderr}");
}
