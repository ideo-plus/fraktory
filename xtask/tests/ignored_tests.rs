//! Integration tests and negative controls for `cargo xtask check-ignored-tests`.
//!
//! Uses a temporary repository fixture and a `gh` stub to verify:
//! - Positive case: `OPEN` issue references (deduplicated) + matching allowlist entries + comments/string literals
//!   containing fake `#[ignore]` pass with exit 0.
//! - Negative control 1: reasonless `#[ignore]` fails with non-zero exit and diagnostic.
//! - Negative control 2: `CLOSED` issue reference fails with non-zero exit and diagnostic.
//! - Negative control 3: unlisted free-form reason fails with non-zero exit and diagnostic.
//! - Negative control 4: GitHub API failure (HTTP 500 / malformed JSON) fails closed with non-zero exit.
//! - Negative control 5: stale allowlist entry (deleted test or removed `#[ignore]`) fails with non-zero exit.

use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
  process::{Command, Output},
  sync::atomic::{AtomicUsize, Ordering},
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
  root: PathBuf,
  bin: PathBuf,
}

impl Fixture {
  fn new(name: &str, gh_script: &str) -> Self {
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let base = std::env::temp_dir().join(format!("xtask-ignored-tests-{}-{seq}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let root = base.join("repo");
    let bin = base.join("bin");
    fs::create_dir_all(&root).expect("create repo dir");
    fs::create_dir_all(&bin).expect("create bin dir");

    let gh = bin.join("gh");
    fs::write(&gh, gh_script).expect("write gh stub");
    let mut perms = fs::metadata(&gh).expect("stat gh").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&gh, perms).expect("chmod gh");

    Self { root, bin }
  }

  fn write_file(&self, rel: &str, content: &str) {
    let path = self.root.join(rel);
    if let Some(parent) = path.parent() {
      fs::create_dir_all(parent).expect("create parent dirs");
    }
    fs::write(&path, content).expect("write fixture file");
  }

  fn run(&self, extra_args: &[&str]) -> Output {
    let path_env = format!("{}:{}", self.bin.display(), std::env::var("PATH").unwrap_or_default());
    let log = self.bin.parent().unwrap().join("gh.log");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd
      .arg("check-ignored-tests")
      .arg("--root")
      .arg(&self.root)
      .arg("--repo")
      .arg("ideo-plus/fraktory")
      .args(extra_args)
      .env("PATH", path_env)
      .env("GH_LOG", &log)
      .env_remove("GITHUB_STEP_SUMMARY")
      .env_remove("GITHUB_REPOSITORY");
    cmd.output().expect("run xtask check-ignored-tests")
  }

  fn gh_calls(&self) -> Vec<String> {
    let log = self.bin.parent().unwrap().join("gh.log");
    fs::read_to_string(log).unwrap_or_default().lines().map(str::to_owned).collect()
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    if let Some(parent) = self.root.parent() {
      let _ = fs::remove_dir_all(parent);
    }
  }
}

const OPEN_AND_CLOSED_GH_STUB: &str = r#"#!/bin/sh
printf '%s\n' "$*" >> "$GH_LOG"
case "$2" in
  repos/ideo-plus/fraktory/issues/42)
    echo '{"number":42,"state":"open"}'
    ;;
  repos/ideo-plus/fraktory/issues/123)
    echo '{"number":123,"state":"closed"}'
    ;;
  *)
    echo "gh: Not Found (HTTP 404)" >&2
    exit 1
    ;;
esac
"#;

#[test]
fn open_issue_and_matching_allowlist_pass_and_ignore_comments_and_strings() {
  let fx = Fixture::new("positive", OPEN_AND_CLOSED_GH_STUB);
  fx.write_file(
    "docs/ignored-tests-allowlist.tsv",
    "# allowlist\ncrates/demo/tests/env.rs\tneeds_mise\trequires mise\n",
  );
  fx.write_file(
    "crates/demo/tests/env.rs",
    r###"
// #[ignore] inside line comment must be ignored
/* #[ignore = "inside block comment"] */
const FAKE: &str = "#[ignore]\nfn fake() {}";
const RAW_FAKE: &str = r##"#[ignore = "raw"]"##;

#[test]
#[ignore = "requires mise"]
fn needs_mise() {}

#[test]
#[ignore = "tracked by #42"]
fn waits_for_issue_first() {}

#[test]
#[ignore = "also tracked by #42"]
fn waits_for_issue_second() {}
"###,
  );

  let output = fx.run(&[]);
  let stdout = String::from_utf8_lossy(&output.stdout);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert!(output.status.success(), "expected exit 0, stdout={stdout:?}, stderr={stderr:?}");
  assert!(stdout.contains("検出 3 件"), "unexpected stdout: {stdout:?}");
  assert!(stdout.contains("OPEN issue 2 件"), "unexpected stdout: {stdout:?}");
  assert!(stdout.contains("allowlist 一致 1 / 1 件"), "unexpected stdout: {stdout:?}");
  // Issue #42 is referenced twice, but queried only once (deduplicated).
  assert_eq!(fx.gh_calls(), vec!["api repos/ideo-plus/fraktory/issues/42"]);
}

/// Negative control 1: reasonless `#[ignore]` must be rejected.
#[test]
fn negative_control_1_reasonless_ignore_fails() {
  let fx = Fixture::new("reasonless", OPEN_AND_CLOSED_GH_STUB);
  fx.write_file("docs/ignored-tests-allowlist.tsv", "# empty\n");
  fx.write_file("crates/demo/tests/missing.rs", "#[test]\n#[ignore]\nfn missing_reason_test() {}\n");

  let output = fx.run(&[]);
  let stdout = String::from_utf8_lossy(&output.stdout);
  assert!(!output.status.success(), "expected non-zero exit, stdout={stdout:?}");
  assert!(stdout.contains("理由の無い #[ignore]"), "missing diagnostic in stdout: {stdout:?}");
  assert!(stdout.contains("missing_reason_test"), "missing test name in stdout: {stdout:?}");
}

/// Negative control 2: `CLOSED` issue reference must be rejected.
#[test]
fn negative_control_2_closed_issue_fails() {
  let fx = Fixture::new("closed-issue", OPEN_AND_CLOSED_GH_STUB);
  fx.write_file("docs/ignored-tests-allowlist.tsv", "# empty\n");
  fx.write_file("crates/demo/tests/closed.rs", "#[test]\n#[ignore = \"waiting on #123\"]\nfn closed_issue_test() {}\n");

  let output = fx.run(&[]);
  let stdout = String::from_utf8_lossy(&output.stdout);
  assert!(!output.status.success(), "expected non-zero exit, stdout={stdout:?}");
  assert!(stdout.contains("#123"), "missing issue number in stdout: {stdout:?}");
  assert!(stdout.contains("CLOSED"), "missing CLOSED diagnostic in stdout: {stdout:?}");
}

/// Negative control 3: unlisted free-form reason must be rejected.
#[test]
fn negative_control_3_unlisted_freeform_reason_fails() {
  let fx = Fixture::new("unlisted", OPEN_AND_CLOSED_GH_STUB);
  fx.write_file("docs/ignored-tests-allowlist.tsv", "# empty\n");
  fx.write_file("crates/demo/tests/unlisted.rs", "#[test]\n#[ignore = \"temporary\"]\nfn temporary_skip() {}\n");

  let output = fx.run(&[]);
  let stdout = String::from_utf8_lossy(&output.stdout);
  assert!(!output.status.success(), "expected non-zero exit, stdout={stdout:?}");
  assert!(stdout.contains("未登録"), "missing unlisted diagnostic in stdout: {stdout:?}");
  assert!(stdout.contains("temporary"), "missing reason in stdout: {stdout:?}");
}

/// Negative control 4: GitHub API failure (HTTP 500 and malformed JSON) must fail closed.
#[test]
fn negative_control_4_github_api_failure_fails_closed() {
  let stub_500 = r#"#!/bin/sh
echo "gh: Internal Server Error (HTTP 500)" >&2
exit 1
"#;
  let fx_500 = Fixture::new("api-500", stub_500);
  fx_500.write_file("docs/ignored-tests-allowlist.tsv", "# empty\n");
  fx_500
    .write_file("crates/demo/tests/api_err.rs", "#[test]\n#[ignore = \"blocked by #42\"]\nfn api_error_test() {}\n");
  let out_500 = fx_500.run(&[]);
  let stdout_500 = String::from_utf8_lossy(&out_500.stdout);
  assert!(!out_500.status.success(), "expected non-zero exit on HTTP 500, stdout={stdout_500:?}");
  assert!(stdout_500.contains("Fail Closed"), "missing Fail Closed diagnostic on HTTP 500: {stdout_500:?}");

  let stub_bad_json = r#"#!/bin/sh
echo "not-json{{"
"#;
  let fx_json = Fixture::new("api-bad-json", stub_bad_json);
  fx_json.write_file("docs/ignored-tests-allowlist.tsv", "# empty\n");
  fx_json
    .write_file("crates/demo/tests/api_json.rs", "#[test]\n#[ignore = \"blocked by #42\"]\nfn api_json_test() {}\n");
  let out_json = fx_json.run(&[]);
  let stdout_json = String::from_utf8_lossy(&out_json.stdout);
  assert!(!out_json.status.success(), "expected non-zero exit on bad JSON, stdout={stdout_json:?}");
  assert!(stdout_json.contains("Fail Closed"), "missing Fail Closed diagnostic on bad JSON: {stdout_json:?}");
}

/// Negative control 5: stale allowlist entry (deleted test or removed `#[ignore]`) must fail with actual path & line.
#[test]
fn negative_control_5_stale_allowlist_entry_fails() {
  let fx = Fixture::new("stale", OPEN_AND_CLOSED_GH_STUB);
  fx.write_file(
    "docs/custom-allowlist.tsv",
    "# header comment\n\
     crates/demo/tests/stale.rs\tremoved_ignore_test\trequires mise\n\
     # second comment\n\
     crates/demo/tests/deleted.rs\tdeleted_test\trequires syn-check\n",
  );
  // Test still exists, but `#[ignore]` was removed!
  fx.write_file("crates/demo/tests/stale.rs", "#[test]\nfn removed_ignore_test() {}\n");

  let allowlist_path = fx.root.join("docs/custom-allowlist.tsv");
  let output = fx.run(&["--allowlist", allowlist_path.to_str().unwrap()]);
  let stdout = String::from_utf8_lossy(&output.stdout);
  assert!(!output.status.success(), "expected non-zero exit for stale allowlist, stdout={stdout:?}");
  assert!(stdout.contains("docs/custom-allowlist.tsv:2:"), "missing actual path and line 2 in stdout: {stdout:?}");
  assert!(stdout.contains("docs/custom-allowlist.tsv:4:"), "missing actual path and line 4 in stdout: {stdout:?}");
  assert!(stdout.contains("陳腐化した allowlist エントリ"), "missing stale diagnostic: {stdout:?}");
  assert!(stdout.contains("removed_ignore_test"), "missing removed_ignore_test in stdout: {stdout:?}");
  assert!(stdout.contains("deleted_test"), "missing deleted_test in stdout: {stdout:?}");
  assert!(stdout.contains("陳腐化 allowlist 2 件"), "missing stale count in stdout: {stdout:?}");
}

/// Fail Closed on GitHub Actions when neither `--repo` nor `GITHUB_REPOSITORY` is provided.
#[test]
fn github_actions_without_repo_fails_closed() {
  let fx = Fixture::new("gha-no-repo", OPEN_AND_CLOSED_GH_STUB);
  fx.write_file("docs/ignored-tests-allowlist.tsv", "# empty\n");

  let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
    .arg("check-ignored-tests")
    .arg("--root")
    .arg(&fx.root)
    .env("GITHUB_ACTIONS", "true")
    .env_remove("GITHUB_REPOSITORY")
    .env_remove("GITHUB_STEP_SUMMARY")
    .output()
    .expect("run xtask check-ignored-tests");
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert_eq!(output.status.code(), Some(2), "expected exit 2 on missing repo in GHA, stderr={stderr:?}");
  assert!(stderr.contains("Fail Closed"), "missing Fail Closed diagnostic in stderr: {stderr:?}");
}

/// Nested `target/` module/test directories (e.g. `crates/demo/tests/target/main.rs`) must be scanned, while root
/// `target/` build artifacts are skipped.
#[test]
fn scans_nested_target_test_dir_and_skips_root_target_dir() {
  let fx = Fixture::new("nested-target", OPEN_AND_CLOSED_GH_STUB);
  fx.write_file("docs/ignored-tests-allowlist.tsv", "# empty\n");
  fx.write_file("target/generated.rs", "#[test]\n#[ignore]\nfn root_target_ignored() {}\n");
  fx.write_file("crates/demo/tests/target/main.rs", "#[test]\n#[ignore]\nfn nested_target_ignored() {}\n");

  let output = fx.run(&[]);
  let stdout = String::from_utf8_lossy(&output.stdout);
  assert!(!output.status.success(), "expected non-zero exit for nested target ignore, stdout={stdout:?}");
  assert!(stdout.contains("crates/demo/tests/target/main.rs"), "missing nested target path in stdout: {stdout:?}");
  assert!(stdout.contains("nested_target_ignored"), "missing nested test name in stdout: {stdout:?}");
  assert!(!stdout.contains("root_target_ignored"), "root target artifact should have been skipped: {stdout:?}");
}

/// Attributes with comments or whitespace between `#` and `[` (e.g. `# /* comment */ [ignore]`) must still be caught
/// and attributed to the following `fn`.
#[test]
fn detects_ignore_with_comment_between_hash_and_bracket() {
  let fx = Fixture::new("comment-hash-bracket", OPEN_AND_CLOSED_GH_STUB);
  fx.write_file("docs/ignored-tests-allowlist.tsv", "# empty\n");
  fx.write_file(
    "crates/demo/tests/spaced_attr.rs",
    "#[test]\n# /* comment */ [ignore]\nfn skipped_first() {}\n\n\
     # /* comment */ [ignore]\n# /* another */ [test]\nfn skipped_second() {}\n",
  );

  let output = fx.run(&[]);
  let stdout = String::from_utf8_lossy(&output.stdout);
  assert!(!output.status.success(), "expected non-zero exit for spaced # [ignore], stdout={stdout:?}");
  assert!(stdout.contains("skipped_first"), "missing skipped_first in stdout: {stdout:?}");
  assert!(stdout.contains("skipped_second"), "missing skipped_second in stdout: {stdout:?}");
  assert!(stdout.contains("違反 2 件"), "expected 2 violations in stdout: {stdout:?}");
}
