//! Integration tests for `cargo xtask merge-group-sweep` using a `gh` stub.
//!
//! Verifies all mandatory safety properties and negative controls:
//! (a) Live `merge_group` branches (in the initial ref list or on re-check) are never cancelled.
//! (b) The current run itself, sibling runs on the current branch, newer runs, non-`merge_group` runs, completed
//!     runs, and non-`gh-readonly-queue/` branches are never cancelled.
//! (c) Only older unfinished `merge_group` runs on `gh-readonly-queue/` branches confirmed 404 on re-check are
//!     cancelled.
//! (d) GitHub API failures (HTTP 500, empty ref list missing own branch, re-check 500) produce 0 cancellations and
//!     exit 0.

use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

struct TempDir(PathBuf);

impl TempDir {
  fn new(name: &str) -> Self {
    let dir = std::env::temp_dir().join(format!("xtask-sweep-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    Self(dir)
  }

  fn path(&self) -> &Path {
    &self.0
  }
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

/// Installs an executable `gh` stub script into `dir/bin/gh`.
fn install_gh_stub(dir: &Path, script: &str) -> PathBuf {
  let bin = dir.join("bin");
  fs::create_dir_all(&bin).expect("create bin dir");
  let gh = bin.join("gh");
  fs::write(&gh, script).expect("write gh stub");
  let mut perms = fs::metadata(&gh).expect("stat gh").permissions();
  perms.set_mode(0o755);
  fs::set_permissions(&gh, perms).expect("chmod gh");
  bin
}

fn run_sweep(dir: &Path, bin: &Path, envs: &[(&str, &str)]) -> Output {
  let path_env = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
  let summary = dir.join("summary.md");
  let log = dir.join("gh.log");
  let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
  cmd
    .arg("merge-group-sweep")
    .env("PATH", path_env)
    .env("GH_LOG", &log)
    .env("GITHUB_STEP_SUMMARY", &summary)
    .env_remove("GITHUB_REPOSITORY")
    .env_remove("GITHUB_RUN_ID")
    .env_remove("DEFAULT_BRANCH")
    .env_remove("MERGE_GROUP_HEAD_REF");
  for (key, value) in envs {
    cmd.env(key, value);
  }
  cmd.output().expect("run xtask merge-group-sweep")
}

fn cancelled_runs(dir: &Path) -> Vec<String> {
  let log = fs::read_to_string(dir.join("gh.log")).unwrap_or_default();
  log.lines().filter(|line| line.contains("/cancel")).map(str::to_owned).collect()
}

/// (a) Valid running `merge_group` branches (present in ref listing or present on re-check) are NEVER cancelled.
#[test]
fn live_merge_group_branch_is_never_cancelled() {
  let dir = TempDir::new("live-branch");
  let stub = r#"#!/bin/sh
printf '%s\n' "$*" >> "$GH_LOG"
case "$2" in
  repos/ideo-plus/fraktory/actions/runs/500)
    cat <<'EOF'
{"id":500,"name":"Merge Group Sweep","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-117-aaaa","head_sha":"1111","created_at":"2026-12-08T10:10:00Z"}
EOF
    ;;
  repos/ideo-plus/fraktory/git/matching-refs/heads/gh-readonly-queue/)
    cat <<'EOF'
[[{"ref":"refs/heads/gh-readonly-queue/main/pr-117-aaaa"},{"ref":"refs/heads/gh-readonly-queue/main/pr-116-bbbb"}]]
EOF
    ;;
  "repos/ideo-plus/fraktory/actions/runs?event=merge_group&status=in_progress&per_page=100")
    cat <<'EOF'
[{"workflow_runs":[
  {"id":401,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-116-bbbb","head_sha":"2222","created_at":"2026-12-08T10:05:00Z"},
  {"id":402,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-115-cccc","head_sha":"3333","created_at":"2026-12-08T10:04:00Z"}
]}]
EOF
    ;;
  repos/ideo-plus/fraktory/actions/runs?event=merge_group*)
    echo '[{"workflow_runs":[]}]'
    ;;
  repos/ideo-plus/fraktory/git/ref/heads/gh-readonly-queue/main/pr-115-cccc)
    # Re-check shows the branch actually still exists!
    echo '{"ref":"refs/heads/gh-readonly-queue/main/pr-115-cccc"}'
    ;;
  *)
    echo "unexpected gh call: $*" >&2
    exit 1
    ;;
esac
"#;
  let bin = install_gh_stub(dir.path(), stub);
  let output = run_sweep(
    dir.path(),
    &bin,
    &[
      ("GITHUB_REPOSITORY", "ideo-plus/fraktory"),
      ("GITHUB_RUN_ID", "500"),
      ("DEFAULT_BRANCH", "main"),
      ("MERGE_GROUP_HEAD_REF", "refs/heads/gh-readonly-queue/main/pr-117-aaaa"),
    ],
  );
  assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
  assert!(cancelled_runs(dir.path()).is_empty(), "live branches must never be cancelled");
  let summary = fs::read_to_string(dir.path().join("summary.md")).expect("summary");
  assert!(summary.contains("ref を取り直すとあった"), "summary should note re-check found branch: {summary}");
}

/// (b) Current run itself, sibling runs on own branch, newer runs, non-`merge_group`, completed runs, and
/// non-`gh-readonly-queue/` branches are NEVER cancelled even if their branch would 404.
#[test]
fn own_run_and_non_merge_group_or_non_queue_branches_are_never_cancelled() {
  let dir = TempDir::new("protected-runs");
  let stub = r#"#!/bin/sh
printf '%s\n' "$*" >> "$GH_LOG"
case "$2" in
  repos/ideo-plus/fraktory/actions/runs/500)
    cat <<'EOF'
{"id":500,"name":"Merge Group Sweep","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-117-aaaa","head_sha":"1111","created_at":"2026-12-08T10:10:00Z"}
EOF
    ;;
  repos/ideo-plus/fraktory/git/matching-refs/heads/gh-readonly-queue/)
    echo '[[{"ref":"refs/heads/gh-readonly-queue/main/pr-117-aaaa"}]]'
    ;;
  "repos/ideo-plus/fraktory/actions/runs?event=merge_group&status=in_progress&per_page=100")
    cat <<'EOF'
[{"workflow_runs":[
  {"id":500,"name":"Merge Group Sweep","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-117-aaaa","head_sha":"1111","created_at":"2026-12-08T10:10:00Z"},
  {"id":499,"name":"Main PR CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-117-aaaa","head_sha":"1111","created_at":"2026-12-08T10:09:59Z"},
  {"id":501,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-118-dddd","head_sha":"4444","created_at":"2026-12-08T10:10:00Z"},
  {"id":502,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-119-eeee","head_sha":"5555","created_at":"2026-12-08T10:10:05Z"},
  {"id":410,"name":"CI","event":"pull_request","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-100-ffff","head_sha":"6666","created_at":"2026-12-08T10:00:00Z"},
  {"id":411,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"main","head_sha":"7777","created_at":"2026-12-08T10:00:00Z"},
  {"id":412,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"feat/117-merge-group-sweep","head_sha":"8888","created_at":"2026-12-08T10:00:00Z"},
  {"id":413,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/","head_sha":"9999","created_at":"2026-12-08T10:00:00Z"},
  {"id":414,"name":"CI","event":"merge_group","status":"completed","head_branch":"gh-readonly-queue/main/pr-101-0000","head_sha":"0000","created_at":"2026-12-08T10:00:00Z"}
]}]
EOF
    ;;
  repos/ideo-plus/fraktory/actions/runs?event=merge_group*)
    echo '[{"workflow_runs":[]}]'
    ;;
  *)
    echo "unexpected gh call: $*" >&2
    exit 1
    ;;
esac
"#;
  let bin = install_gh_stub(dir.path(), stub);
  let output = run_sweep(
    dir.path(),
    &bin,
    &[
      ("GITHUB_REPOSITORY", "ideo-plus/fraktory"),
      ("GITHUB_RUN_ID", "500"),
      ("DEFAULT_BRANCH", "main"),
      ("MERGE_GROUP_HEAD_REF", "refs/heads/gh-readonly-queue/main/pr-117-aaaa"),
    ],
  );
  assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
  assert!(cancelled_runs(dir.path()).is_empty(), "none of the protected runs may be cancelled");
}

/// (c) Only older unfinished `merge_group` runs whose `gh-readonly-queue/` branch returns 404 are cancelled.
#[test]
fn only_stale_404_merge_group_runs_are_cancelled() {
  let dir = TempDir::new("stale-404");
  let stub = r#"#!/bin/sh
printf '%s\n' "$*" >> "$GH_LOG"
case "$2" in
  repos/ideo-plus/fraktory/actions/runs/500)
    cat <<'EOF'
{"id":500,"name":"Merge Group Sweep","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-117-aaaa","head_sha":"1111","created_at":"2026-12-08T10:10:00Z"}
EOF
    ;;
  repos/ideo-plus/fraktory/git/matching-refs/heads/gh-readonly-queue/)
    cat <<'EOF'
[[{"ref":"refs/heads/gh-readonly-queue/main/pr-117-aaaa"},{"ref":"refs/heads/gh-readonly-queue/main/pr-116-live"}]]
EOF
    ;;
  "repos/ideo-plus/fraktory/actions/runs?event=merge_group&status=in_progress&per_page=100")
    cat <<'EOF'
[{"workflow_runs":[
  {"id":401,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-116-live","head_sha":"2222","created_at":"2026-12-08T10:05:00Z"},
  {"id":301,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-110-merged","head_sha":"aaaa","created_at":"2026-12-08T10:01:00Z"}
]}]
EOF
    ;;
  "repos/ideo-plus/fraktory/actions/runs?event=merge_group&status=queued&per_page=100")
    cat <<'EOF'
[{"workflow_runs":[
  {"id":302,"name":"Review Thread Resolution","event":"merge_group","status":"queued","head_branch":"gh-readonly-queue/main/pr-111-dropped","head_sha":"bbbb","created_at":"2026-12-08T10:02:00Z"}
]}]
EOF
    ;;
  repos/ideo-plus/fraktory/actions/runs?event=merge_group*)
    echo '[{"workflow_runs":[]}]'
    ;;
  repos/ideo-plus/fraktory/git/ref/heads/gh-readonly-queue/main/pr-110-merged|\
  repos/ideo-plus/fraktory/git/ref/heads/gh-readonly-queue/main/pr-111-dropped)
    echo 'gh: Not Found (HTTP 404)' >&2
    exit 1
    ;;
  repos/ideo-plus/fraktory/compare/aaaa...main)
    echo '{"status":"ahead"}'
    ;;
  repos/ideo-plus/fraktory/compare/bbbb...main)
    echo '{"status":"diverged"}'
    ;;
  repos/ideo-plus/fraktory/actions/runs/301/cancel|\
  repos/ideo-plus/fraktory/actions/runs/302/cancel)
    echo '{}'
    ;;
  *)
    echo "unexpected gh call: $*" >&2
    exit 1
    ;;
esac
"#;
  let bin = install_gh_stub(dir.path(), stub);
  let output = run_sweep(
    dir.path(),
    &bin,
    &[
      ("GITHUB_REPOSITORY", "ideo-plus/fraktory"),
      ("GITHUB_RUN_ID", "500"),
      ("DEFAULT_BRANCH", "main"),
      ("MERGE_GROUP_HEAD_REF", "refs/heads/gh-readonly-queue/main/pr-117-aaaa"),
    ],
  );
  assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
  let cancelled = cancelled_runs(dir.path());
  assert_eq!(
    cancelled,
    vec![
      "api repos/ideo-plus/fraktory/actions/runs/301/cancel -X POST",
      "api repos/ideo-plus/fraktory/actions/runs/302/cancel -X POST",
    ]
  );
  let summary = fs::read_to_string(dir.path().join("summary.md")).expect("summary");
  assert!(summary.contains("| 301 | CI | `gh-readonly-queue/main/pr-110-merged` | マージ済みのグループ | 止めた |"));
  assert!(summary.contains(
    "| 302 | Review Thread Resolution | `gh-readonly-queue/main/pr-111-dropped` | 消えたグループ | 止めた |"
  ));
}

/// (d) GitHub API 500 errors (on initial fetch, empty ref list, or re-check) cancel 0 runs and exit 0.
#[test]
fn github_api_errors_cancel_nothing_and_exit_zero() {
  // (d1) Initial API 500
  let dir1 = TempDir::new("api-500");
  let stub1 =
    "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$GH_LOG\"\necho 'gh: Internal Server Error (HTTP 500)' >&2\nexit 1\n";
  let bin1 = install_gh_stub(dir1.path(), stub1);
  let out1 = run_sweep(
    dir1.path(),
    &bin1,
    &[("GITHUB_REPOSITORY", "ideo-plus/fraktory"), ("GITHUB_RUN_ID", "500"), ("DEFAULT_BRANCH", "main")],
  );
  assert!(out1.status.success(), "must exit 0 on API 500");
  assert!(cancelled_runs(dir1.path()).is_empty(), "must cancel 0 runs on API 500");

  // (d2) Empty ref list missing own branch
  let dir2 = TempDir::new("empty-refs");
  let stub2 = r#"#!/bin/sh
printf '%s\n' "$*" >> "$GH_LOG"
case "$2" in
  repos/ideo-plus/fraktory/actions/runs/500)
    echo '{"id":500,"name":"Merge Group Sweep","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-117-aaaa","head_sha":"1111","created_at":"2026-12-08T10:10:00Z"}'
    ;;
  repos/ideo-plus/fraktory/git/matching-refs/heads/gh-readonly-queue/)
    echo '[[]]'
    ;;
  "repos/ideo-plus/fraktory/actions/runs?event=merge_group&status=in_progress&per_page=100")
    echo '[{"workflow_runs":[{"id":301,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-110-old","head_sha":"aaaa","created_at":"2026-12-08T10:01:00Z"}]}]'
    ;;
  repos/ideo-plus/fraktory/actions/runs?event=merge_group*)
    echo '[{"workflow_runs":[]}]'
    ;;
  *)
    exit 1
    ;;
esac
"#;
  let bin2 = install_gh_stub(dir2.path(), stub2);
  let out2 = run_sweep(
    dir2.path(),
    &bin2,
    &[("GITHUB_REPOSITORY", "ideo-plus/fraktory"), ("GITHUB_RUN_ID", "500"), ("DEFAULT_BRANCH", "main")],
  );
  assert!(out2.status.success(), "must exit 0 when own branch is missing from refs");
  assert!(cancelled_runs(dir2.path()).is_empty(), "must cancel 0 runs when own branch is missing from refs");

  // (d3) Re-check API 500 (not 404) must NOT cancel
  let dir3 = TempDir::new("recheck-500");
  let stub3 = r#"#!/bin/sh
printf '%s\n' "$*" >> "$GH_LOG"
case "$2" in
  repos/ideo-plus/fraktory/actions/runs/500)
    echo '{"id":500,"name":"Merge Group Sweep","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-117-aaaa","head_sha":"1111","created_at":"2026-12-08T10:10:00Z"}'
    ;;
  repos/ideo-plus/fraktory/git/matching-refs/heads/gh-readonly-queue/)
    echo '[[{"ref":"refs/heads/gh-readonly-queue/main/pr-117-aaaa"}]]'
    ;;
  "repos/ideo-plus/fraktory/actions/runs?event=merge_group&status=in_progress&per_page=100")
    echo '[{"workflow_runs":[{"id":301,"name":"CI","event":"merge_group","status":"in_progress","head_branch":"gh-readonly-queue/main/pr-110-old","head_sha":"aaaa","created_at":"2026-12-08T10:01:00Z"}]}]'
    ;;
  repos/ideo-plus/fraktory/actions/runs?event=merge_group*)
    echo '[{"workflow_runs":[]}]'
    ;;
  repos/ideo-plus/fraktory/git/ref/heads/gh-readonly-queue/main/pr-110-old)
    echo 'gh: Internal Server Error (HTTP 500)' >&2
    exit 1
    ;;
  *)
    exit 1
    ;;
esac
"#;
  let bin3 = install_gh_stub(dir3.path(), stub3);
  let out3 = run_sweep(
    dir3.path(),
    &bin3,
    &[("GITHUB_REPOSITORY", "ideo-plus/fraktory"), ("GITHUB_RUN_ID", "500"), ("DEFAULT_BRANCH", "main")],
  );
  assert!(out3.status.success(), "must exit 0 on re-check 500");
  assert!(cancelled_runs(dir3.path()).is_empty(), "must cancel 0 runs on re-check 500");
  let summary3 = fs::read_to_string(dir3.path().join("summary.md")).expect("summary");
  assert!(summary3.contains("ref を取り直せなかった"), "summary should note re-check failure: {summary3}");
}
