//! Integration tests of `xtask merge-pr` with `gh` replaced by a stub on `PATH`.
//!
//! The stub prints what the `--jq` filters of `xtask` would produce and logs every call. The full matrix of pull
//! request states runs through `scripts/takt/test-merge-pr.sh`; these tests pin the hand-over of the head that
//! `decide` asks to merge to `gh pr merge --match-head-commit` and to `enqueuePullRequest`'s `expectedHeadOid`.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
  process::{Command, Output},
};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

const STUB: &str = r#"#!/bin/sh
printf '%s\n' "$*" >>"$GH_STUB_LOG"
# moved-head があれば、gh pr view で読んだ後に PR へ新しいコミットが来たものとして、GraphQL は別の HEAD を返す。
stub_head() { if [ -f "$GH_STUB_DIR/moved-head" ]; then cat "$GH_STUB_DIR/moved-head"; else echo "$GH_STUB_HEAD"; fi; }
case "$1 $2" in
  'pr view')
    [ -f "$GH_STUB_DIR/pr-missing" ] && { echo 'no pull request' >&2; exit 1; }
    case "$*" in
      *headRefOid*) echo "24 $GH_STUB_HEAD OPEN" ;;
      *) echo MERGED ;;
    esac ;;
  'pr checks') printf 'pass Fraktory CI Gate\npass Check unresolved comments\n' ;;
  'repo view') echo 'ideo-plus fraktory' ;;
  'workflow run') echo 'https://github.com/ideo-plus/fraktory/actions/runs/101' ;;
  'run view')
    if [ -f "$GH_STUB_DIR/run-forbidden" ]; then
      echo 'HTTP 403: Resource not accessible by integration (https://api.github.com/repos/ideo-plus/fraktory/actions/runs/101)' >&2
      exit 1
    fi
    missing=$(cat "$GH_STUB_DIR/run-missing" 2>/dev/null || echo 0)
    if [ "$missing" -gt 0 ]; then
      echo $((missing - 1)) >"$GH_STUB_DIR/run-missing"
      echo 'failed to get run: HTTP 404: Not Found (https://api.github.com/repos/ideo-plus/fraktory/actions/runs/101)' >&2
      exit 1
    fi
    echo 'completed 2026-12-05T06:00:00Z https://github.com/ideo-plus/fraktory/actions/runs/101 success' ;;
  'api graphql')
    case "$*" in
      *enqueuePullRequest*)
        case "$*" in
          *"expectedHeadOid=$(stub_head) "*) : >"$GH_STUB_DIR/queued"; echo QUEUED ;;
          *) echo 'GraphQL: Head branch was modified. Review and try the merge again. (enqueuePullRequest)' >&2; exit 1 ;;
        esac ;;
      *reviewThreads*) echo '1 0' ;;
      *isMergeQueueEnabled*)
        if [ -f "$GH_STUB_DIR/merge-queue" ]; then enabled=true; else enabled=false; fi
        if [ -f "$GH_STUB_DIR/queued" ]; then queued=true; else queued=false; fi
        echo "PR_24 $enabled $queued $(stub_head)" ;;
      *autoMergeRequest*)
        if [ -f "$GH_STUB_DIR/queued" ]; then echo "OPEN true false $(stub_head)"; else echo "MERGED false false $(stub_head)"; fi ;;
      *) echo 0 ;;
    esac ;;
  'api '*) echo 0 ;;
  'pr merge')
    case "$*" in
      *--auto*) echo 'GraphQL: Pull request Auto merge is not allowed for this repository' >&2; exit 1 ;;
    esac ;;
  *) echo "unknown gh call: $*" >&2; exit 1 ;;
esac
"#;

/// A directory with the `gh` stub and its call log.
struct Stub {
  dir: PathBuf,
}

impl Stub {
  fn new(name: &str) -> Self {
    let dir = env::temp_dir().join(format!("xtask-merge-pr-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let gh = dir.join("gh");
    fs::write(&gh, STUB).unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(dir.join("calls"), "").unwrap();
    Self { dir }
  }

  fn run(&self, args: &[&str]) -> Output {
    self.run_with_gh_repo(None, args)
  }

  fn run_with_gh_repo(&self, gh_repo: Option<&str>, args: &[&str]) -> Output {
    let path = format!("{}:{}", self.dir.display(), env::var("PATH").unwrap_or_default());
    let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
    match gh_repo {
      | Some(gh_repo) => command.env("GH_REPO", gh_repo),
      | None => command.env_remove("GH_REPO"),
    };
    command
      .arg("merge-pr")
      .args(args)
      .env("PATH", path)
      .env("GH_STUB_DIR", &self.dir)
      .env("GH_STUB_LOG", self.dir.join("calls"))
      .env("GH_STUB_HEAD", HEAD)
      .env("MERGE_PR_REEVAL_POLL_SECONDS", "0")
      .output()
      .unwrap()
  }

  fn calls(&self) -> Vec<String> {
    fs::read_to_string(self.dir.join("calls")).unwrap().lines().map(str::to_owned).collect()
  }
}

impl Drop for Stub {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

#[test]
fn merges_pinned_to_the_head_of_the_pull_request() {
  let stub = Stub::new("pinned");
  let output = stub.run(&["24"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "SUCCESS");
  assert!(output.status.success());
  let merges: Vec<String> = stub.calls().into_iter().filter(|call| call.starts_with("pr merge ")).collect();
  assert_eq!(
    merges,
    [
      format!("pr merge 24 --auto --squash --match-head-commit {HEAD}"),
      format!("pr merge 24 --squash --match-head-commit {HEAD}"),
    ]
  );
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(stderr.contains(&format!("merge: PR #24 を HEAD {HEAD} に固定してマージした")), "{stderr}");
}

#[test]
fn enqueues_pinned_to_the_head_on_a_base_with_a_merge_queue() {
  let stub = Stub::new("queue");
  fs::write(stub.dir.join("merge-queue"), "").unwrap();
  let output = stub.run(&["24"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "PARTIAL_SUCCESS");
  assert!(output.status.success());
  let calls = stub.calls();
  assert!(!calls.iter().any(|call| call.starts_with("pr merge ")), "{calls:?}");
  let enqueues: Vec<&String> = calls.iter().filter(|call| call.contains("pullRequestId=")).collect();
  assert_eq!(enqueues.len(), 1, "{calls:?}");
  assert!(enqueues[0].contains(&format!("-f pullRequestId=PR_24 -f expectedHeadOid={HEAD} ")), "{}", enqueues[0]);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(stderr.contains(&format!("merge: PR #24 をマージキューに入れた（HEAD {HEAD}）")), "{stderr}");
}

#[test]
fn a_queue_entry_at_another_head_is_not_reported_as_queued() {
  let stub = Stub::new("queue-moved");
  fs::write(stub.dir.join("merge-queue"), "").unwrap();
  fs::write(stub.dir.join("queued"), "").unwrap();
  fs::write(stub.dir.join("moved-head"), "1111111111111111111111111111111111111111").unwrap();
  let output = stub.run(&["24"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "FAIL");
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(stderr.contains("merge: PR #24 をマージキューに入れられない: GraphQL: Head branch was modified"), "{stderr}");
}

#[test]
fn a_run_not_returned_yet_is_read_again() {
  let stub = Stub::new("run-404");
  fs::write(stub.dir.join("run-missing"), "2").unwrap();
  let output = stub.run(&["--dry-run", "24"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "SUCCESS");
  assert_eq!(stub.calls().iter().filter(|call| call.starts_with("run view ")).count(), 3);
}

#[test]
fn a_run_that_cannot_be_read_for_another_reason_fails_at_once() {
  let stub = Stub::new("run-403");
  fs::write(stub.dir.join("run-forbidden"), "").unwrap();
  let output = stub.run(&["--dry-run", "24"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "FAIL");
  assert_eq!(stub.calls().iter().filter(|call| call.starts_with("run view ")).count(), 1);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(
    stderr.contains("merge: PR #24 の再評価の実行 101 を読めない: HTTP 403: Resource not accessible"),
    "{stderr}"
  );
}

#[test]
fn dry_run_does_not_merge() {
  let stub = Stub::new("dry-run");
  let output = stub.run(&["--dry-run", "24"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "SUCCESS");
  assert!(!stub.calls().iter().any(|call| call.starts_with("pr merge ")));
}

#[test]
fn an_unreadable_pull_request_fails() {
  let stub = Stub::new("missing");
  fs::write(stub.dir.join("pr-missing"), "").unwrap();
  let output = stub.run(&["99"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "FAIL");
  assert!(output.status.success());
  assert!(String::from_utf8_lossy(&output.stderr).contains("merge: PR #99 を読めない"));
}

#[test]
fn a_bad_argument_is_a_usage_error_without_calling_gh() {
  for args in [&["24x"][..], &[""], &["1", "2"]] {
    let stub = Stub::new("usage");
    let output = stub.run(args);
    assert_eq!(output.status.code(), Some(2), "{args:?}");
    assert!(output.stdout.is_empty(), "{args:?}");
    assert!(stub.calls().is_empty(), "{args:?}");
  }
}

#[test]
fn gh_repo_names_the_repository_of_every_query() {
  let stub = Stub::new("gh-repo");
  let output = stub.run_with_gh_repo(Some("j5ik2o.github.com/someone/elsewhere"), &["--dry-run", "24"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "SUCCESS");
  let calls = stub.calls();
  assert!(!calls.iter().any(|call| call.starts_with("repo view")), "{calls:?}");
  let api: Vec<&String> = calls.iter().filter(|call| call.starts_with("api ")).collect();
  assert!(!api.is_empty());
  for call in api {
    assert!(call.contains("-f owner=someone -f name=elsewhere") || call.contains("repos/someone/elsewhere/"), "{call}");
  }
  let api_calls = calls.iter().filter(|call| call.starts_with("api ")).count();
  let pinned = calls.iter().filter(|call| call.ends_with(" --hostname github.com")).count();
  assert_eq!(pinned, api_calls, "{calls:?}");
}

#[test]
fn gh_repo_without_a_host_leaves_the_host_of_gh_api_to_gh() {
  let stub = Stub::new("gh-repo-no-host");
  let output = stub.run_with_gh_repo(Some("someone/elsewhere"), &["--dry-run", "24"]);
  assert_eq!(String::from_utf8_lossy(&output.stdout), "SUCCESS");
  let calls = stub.calls();
  assert!(calls.iter().any(|call| call.contains("-f owner=someone -f name=elsewhere")), "{calls:?}");
  assert!(!calls.iter().any(|call| call.contains("--hostname")), "{calls:?}");
}

#[test]
fn a_malformed_gh_repo_fails_without_calling_gh() {
  for gh_repo in
    ["https://github.com/ideo-plus/fraktory", "ideo-plus", "ideo-plus//fraktory", "ideo-plus/..", "ghe.example.com/o/n"]
  {
    let stub = Stub::new("gh-repo-malformed");
    let output = stub.run_with_gh_repo(Some(gh_repo), &["24"]);
    assert_eq!(String::from_utf8_lossy(&output.stdout), "FAIL", "{gh_repo}");
    assert!(output.status.success(), "{gh_repo}");
    assert!(stub.calls().is_empty(), "{gh_repo}");
    assert!(String::from_utf8_lossy(&output.stderr).contains(&format!("merge: GH_REPO（{gh_repo}）")), "{gh_repo}");
  }
}

#[test]
fn a_bad_argument_comes_before_a_malformed_gh_repo() {
  let stub = Stub::new("usage-gh-repo");
  let output = stub.run_with_gh_repo(Some("ideo-plus"), &["24x"]);
  assert_eq!(output.status.code(), Some(2));
  assert!(output.stdout.is_empty());
}
