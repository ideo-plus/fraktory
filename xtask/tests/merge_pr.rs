//! Integration tests of `xtask merge-pr` with `gh` replaced by a stub on `PATH`.
//!
//! The stub prints what the `--jq` filters of `xtask` would produce and logs every call. The full matrix of pull
//! request states runs through `scripts/takt/test-merge-pr.sh`; these tests pin the hand-over of the head that
//! `decide` asks to merge to `gh pr merge --match-head-commit`.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
  process::{Command, Output},
};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

const STUB: &str = r#"#!/bin/sh
printf '%s\n' "$*" >>"$GH_STUB_LOG"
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
  'run view') echo 'completed 2026-12-05T06:00:00Z https://github.com/ideo-plus/fraktory/actions/runs/101 success' ;;
  'api graphql')
    case "$*" in
      *reviewThreads*) echo '1 0' ;;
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
    let path = format!("{}:{}", self.dir.display(), env::var("PATH").unwrap_or_default());
    Command::new(env!("CARGO_BIN_EXE_xtask"))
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
