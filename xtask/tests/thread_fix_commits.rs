//! Negative-control and integration tests for Wave 5a (`review-thread-resolution.yml` hardening):
//! 1. Static checks on `.github/workflows/review-thread-resolution.yml`: `on:` unchanged, `permissions: {}`,
//!    caller-job permissions alignment with `j5ik2o/ci@v2`, `publish_status: "false"`,
//!    `skip_status_for_dependabot: "false"`, and `concurrency` group isolation (`pull_request` / `workflow_dispatch` /
//!    `merge_group` / `schedule` / `run_attempt`, `cancel-in-progress: false`).
//! 2. `REQUIRE_SHA_SINCE` cutoff before vs at/after enforcement.
//! 3. `fix-commits` rejection of missing SHA, malformed SHA, unpushed SHA, and unread replies, plus
//!    acceptance of valid pushed SHAs, force-push chains, same-thread follow-up rescue, identifier boundaries,
//!    duplicate SHA deduplication, non-local compare fallback, explanations, bot replies, and unresolved threads.
//! 4. API failure Fail Closed (exit 2) for head/threads/pushes/commits/compare and missing `totalCount`.
//! 5. `merge-group-status` Fail Closed publication when `fix-commits` fails, is skipped, or is cancelled.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

const WORKFLOW_PATH: &str = ".github/workflows/review-thread-resolution.yml";
const SINCE: &str = "2026-12-09T02:00:00Z";

const GH_STUB: &str = r#"#!/bin/sh
if [ "$1" = "api" ] && [ "$2" = "graphql" ]; then
  case "$*" in
    *reviewThreads*)
      if [ -n "${STUB_THREADS_FAIL:-}" ]; then
        echo "stub graphql threads failure" >&2
        exit 1
      fi
      cat "$STUB_THREADS_JSON"
      exit 0
      ;;
    *HEAD_REF_FORCE_PUSHED_EVENT*)
      if [ -n "${STUB_PUSHES_FAIL:-}" ]; then
        echo "stub graphql pushes failure" >&2
        exit 1
      fi
      cat "$STUB_PUSHES_JSON"
      exit 0
      ;;
  esac
fi
if [ "$1" = "pr" ] && [ "$2" = "view" ]; then
  if [ -n "${STUB_HEAD_FAIL:-}" ]; then
    echo "stub pr view failure" >&2
    exit 1
  fi
  printf '%s\n' "$STUB_HEAD_SHA"
  exit 0
fi
if [ "$1" = "api" ] && [ "$2" = "--method" ] && [ "$3" = "POST" ]; then
  printf '%s\n' "$@" >> "$GH_LOG"
  exit 0
fi
if [ "$1" = "api" ]; then
  case "$2" in
    repos/*/commits/*)
      if [ -n "${STUB_COMMIT_API_FAIL:-}" ]; then
        echo "gh: Internal Server Error (HTTP 500)" >&2
        exit 1
      fi
      rev="${2##*/}"
      if [ -n "${STUB_REMOTE_COMMIT:-}" ] && [ "$rev" = "$STUB_REMOTE_COMMIT" ]; then
        printf '%s\n' "$rev"
        exit 0
      fi
      echo "gh: No commit found for SHA: ${rev} (HTTP 422)" >&2
      exit 1
      ;;
    repos/*/compare/*)
      if [ -n "${STUB_COMPARE_FAIL:-}" ]; then
        echo "gh: Bad Gateway (HTTP 502)" >&2
        exit 1
      fi
      if [ -n "${STUB_COMPARE_STATUS:-}" ]; then
        printf '%s\n' "$STUB_COMPARE_STATUS"
        exit 0
      fi
      echo "gh: Not Found (HTTP 404)" >&2
      exit 1
      ;;
  esac
  echo "gh: Not Found (HTTP 404)" >&2
  exit 1
fi
echo "unexpected gh invocation: $*" >&2
exit 1
"#;

struct Fixture {
  dir: PathBuf,
  work: PathBuf,
  base: String,
  old_head: String,
  fix_head: String,
  rebased_head: String,
  side_commit: String,
}

impl Fixture {
  fn new(name: &str) -> Self {
    let dir = env::temp_dir().join(format!("xtask-thread-fix-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let work = dir.join("work");
    fs::create_dir_all(&bin).expect("bin dir");
    fs::create_dir_all(&work).expect("work dir");
    let gh_path = bin.join("gh");
    fs::write(&gh_path, GH_STUB).expect("gh stub");
    fs::set_permissions(&gh_path, fs::Permissions::from_mode(0o755)).expect("gh executable");

    git(&work, &["init", "-q", "-b", "main"]);
    git(&work, &["config", "user.email", "t@example.com"]);
    git(&work, &["config", "user.name", "t"]);
    git(&work, &["config", "commit.gpgsign", "false"]);
    let base = commit(&work, "a.txt", "base\n", "base");
    git(&work, &["switch", "-q", "-c", "pr"]);
    let old_head = commit(&work, "b.txt", "old\n", "change");
    let fix_head = commit(&work, "c.txt", "fix\n", "fix");
    git(&work, &["switch", "-q", "-c", "side", "main"]);
    let side_commit = commit(&work, "side.txt", "side\n", "side");
    git(&work, &["switch", "-q", "-c", "rebased", "main"]);
    commit(&work, "d.txt", "main moved\n", "main moved");
    git(&work, &["cherry-pick", &old_head, &fix_head]);
    let rebased_head = git(&work, &["rev-parse", "HEAD"]);

    Self { dir, work, base, old_head, fix_head, rebased_head, side_commit }
  }

  fn run_check_env(
    &self,
    threads_json: &str,
    pushes_json: &str,
    head: Option<&str>,
    extra_args: &[&str],
    extra_env: &[(&str, &str)],
  ) -> Output {
    let threads_file = self.dir.join("threads.json");
    let pushes_file = self.dir.join("pushes.json");
    fs::write(&threads_file, threads_json).expect("write threads json");
    fs::write(&pushes_file, pushes_json).expect("write pushes json");

    let path = format!("{}:{}", self.dir.join("bin").display(), env::var("PATH").unwrap_or_default());
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd
      .current_dir(&self.work)
      .env("PATH", path)
      .env("STUB_THREADS_JSON", &threads_file)
      .env("STUB_PUSHES_JSON", &pushes_file)
      .env("STUB_HEAD_SHA", head.unwrap_or(&self.fix_head))
      .args(["check-thread-fix-commits", "--repo", "ideo-plus/fraktory", "--pr", "143"]);
    if let Some(h) = head {
      cmd.args(["--head", h]);
    }
    cmd.args(["--require-sha-since", SINCE]).args(extra_args);
    for (k, v) in extra_env {
      cmd.env(k, v);
    }
    cmd.output().expect("xtask runs")
  }

  fn run_check(&self, threads_json: &str, pushes_json: &str, head: &str, extra_args: &[&str]) -> Output {
    self.run_check_env(threads_json, pushes_json, Some(head), extra_args, &[])
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

fn git(work: &Path, args: &[&str]) -> String {
  let out = Command::new("git").args(args).current_dir(work).output().expect("git runs");
  assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
  String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn commit(work: &Path, file: &str, content: &str, msg: &str) -> String {
  fs::write(work.join(file), content).expect("write file");
  git(work, &["add", file]);
  git(work, &["commit", "-q", "-m", msg]);
  git(work, &["rev-parse", "HEAD"])
}

fn empty_pushes() -> &'static str {
  r#"{"data":{"repository":{"pullRequest":{"items":{"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[]}}}}}"#
}

fn force_push_json(before: &str, after: &str) -> String {
  format!(
    r#"{{"data":{{"repository":{{"pullRequest":{{"items":{{"pageInfo":{{"hasNextPage":false,"endCursor":null}},"nodes":[{{"beforeCommit":{{"oid":"{before}"}},"afterCommit":{{"oid":"{after}"}}}}]}}}}}}}}}}"#
  )
}

fn escape_json(text: &str) -> String {
  text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

fn thread_json(is_resolved: bool, author_type: &str, body: &str, created_at: &str, total_count: usize) -> String {
  let escaped = escape_json(body);
  format!(
    r#"{{"data":{{"repository":{{"pullRequest":{{"items":{{"pageInfo":{{"hasNextPage":false,"endCursor":null}},"nodes":[{{"isResolved":{is_resolved},"comments":{{"totalCount":{total_count},"nodes":[{{"author":{{"__typename":"Bot"}},"body":"指摘の本文","url":"https://example.test/c0","createdAt":"{created_at}"}},{{"author":{{"__typename":"{author_type}"}},"body":"{escaped}","url":"https://example.test/c1","createdAt":"{created_at}"}}]}}}}]}}}}}}}}}}"#
  )
}

fn thread_with_replies_json(replies: &[(&str, &str, &str)]) -> String {
  let mut nodes = vec![
    r#"{"author":{"__typename":"Bot"},"body":"指摘の本文","url":"https://example.test/c0","createdAt":"2026-12-09T03:00:00Z"}"#
      .to_owned(),
  ];
  for (i, (author, body, created)) in replies.iter().enumerate() {
    let escaped = escape_json(body);
    nodes.push(format!(
      r#"{{"author":{{"__typename":"{author}"}},"body":"{escaped}","url":"https://example.test/c{}","createdAt":"{created}"}}"#,
      i + 1
    ));
  }
  let total = nodes.len();
  format!(
    r#"{{"data":{{"repository":{{"pullRequest":{{"items":{{"pageInfo":{{"hasNextPage":false,"endCursor":null}},"nodes":[{{"isResolved":true,"comments":{{"totalCount":{total},"nodes":[{}]}}}}]}}}}}}}}}}"#,
    nodes.join(",")
  )
}

fn repo_root() -> PathBuf {
  PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().expect("repo root").to_path_buf()
}

// ---------- 1. Workflow static negative-control tests ----------

#[test]
fn workflow_keeps_on_triggers_unchanged_and_hardens_permissions_and_concurrency() {
  let text = fs::read_to_string(repo_root().join(WORKFLOW_PATH)).expect("read workflow");

  // `on:` section must remain untouched (no check_run, no extra cron, exact pull_request/pull_request_review/merge_group).
  assert!(text.contains("  pull_request:\n    branches: [main]\n    types: [opened, synchronize, reopened, edited]\n"));
  assert!(text.contains("  pull_request_review:\n    types: [submitted, edited, dismissed]\n"));
  assert!(text.contains("  merge_group:\n    types: [checks_requested]\n"));
  assert!(text.contains("  schedule:\n    - cron: \"17 18 * * *\"\n"));
  assert!(!text.contains("check_run:"), "Wave 5a must not add check_run trigger");

  // Top-level permissions minimized to `{}`.
  assert!(text.contains("\npermissions: {}\n"), "top-level permissions must be minimized to {{}}");

  // Workflow-level concurrency with cancel-in-progress: false and separation across events + run_attempt.
  let concurrency_start = text.find("\nconcurrency:\n").expect("workflow-level concurrency must exist");
  let jobs_start = text.find("\njobs:\n").expect("jobs section must exist");
  let concurrency_block = &text[concurrency_start..jobs_start];
  assert!(concurrency_block.contains("cancel-in-progress: false"), "concurrency must disable cancel-in-progress");
  assert!(concurrency_block.contains("github.event_name == 'merge_group'"), "concurrency must isolate merge_group");
  assert!(
    concurrency_block.contains("github.event_name == 'workflow_dispatch'"),
    "concurrency must isolate workflow_dispatch"
  );
  assert!(concurrency_block.contains("github.event_name == 'schedule'"), "concurrency must isolate schedule");
  assert!(concurrency_block.contains("github.run_attempt"), "concurrency must isolate run_attempt");
  assert!(
    concurrency_block.contains("github.event.pull_request.number"),
    "concurrency must key PR events by PR number"
  );

  // Caller jobs for j5ik2o/ci@v2 must declare all 4 required permissions and string flags.
  assert!(text.contains("permissions: &review_permissions\n      contents: read\n      statuses: write\n      issues: read\n      pull-requests: read\n"));
  assert!(
    text.contains("publish_status: \"false\""),
    "merge-group-review must pass publish_status as string \"false\""
  );
  assert_eq!(
    text.matches("skip_status_for_dependabot: \"false\"").count(),
    2,
    "both refresh and merge-group-review must explicitly pass skip_status_for_dependabot: \"false\""
  );

  // Fast Rust execution without mise-action, persist-credentials: false, Fail Closed merge-group-status.
  assert!(!text.contains("mise-action"), "review-thread-resolution.yml must not install full mise toolchain");
  assert!(!text.contains("persist-credentials: true"), "all checkout steps must keep persist-credentials: false");
  assert!(!text.contains("python3"), "Python must not be introduced");
  assert!(text.contains("needs: [merge-group-pr, merge-group-review, fix-commits]"));
  assert!(text.contains("if: ${{ always() && github.event_name == 'merge_group' }}"));
  assert!(
    text.contains("steps.cache.outcome != 'success'"),
    "fallback description must distinguish rust-cache failure"
  );
  assert!(text.contains("REQUIRE_SHA_SINCE: \"2026-12-09T02:00:00Z\""));
}

// ---------- 2. REQUIRE_SHA_SINCE cutoff tests ----------

#[test]
fn cutoff_grandfathers_missing_sha_before_since_and_rejects_at_or_after_since() {
  let fx = Fixture::new("cutoff");

  let before = thread_json(true, "User", "対応済み：SHA なしで修正した。", "2026-12-09T01:59:59Z", 2);
  let out_before = fx.run_check(&before, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_before.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out_before.stderr));

  let at_cutoff = thread_json(true, "User", "対応済み：SHA なしで修正した。", "2026-12-09T02:00:00Z", 2);
  let out_at = fx.run_check(&at_cutoff, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_at.status.code(), Some(1), "at cutoff must fail");
  let stderr = String::from_utf8_lossy(&out_at.stderr);
  assert!(stderr.contains("SHA を書いていない"));
  assert!(stderr.contains("該当返信を編集して"), "error message must explain edit/append recovery");

  let after = thread_json(true, "User", "修正しました：SHA なし。", "2026-12-09T02:00:01Z", 2);
  let out_after = fx.run_check(&after, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_after.status.code(), Some(1), "after cutoff must fail");
}

// ---------- 3. fix-commits negative controls & valid cases ----------

#[test]
fn fix_commits_rejects_unpushed_malformed_and_missing_sha_and_accepts_valid_and_rebased() {
  let fx = Fixture::new("commits");
  let fix_short = &fx.fix_head[..9];

  // Valid pushed SHA passes.
  let valid = thread_json(true, "User", &format!("対応済み：修正しました（{fix_short}）。"), "2026-12-09T03:00:00Z", 2);
  let out_valid = fx.run_check(&valid, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_valid.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out_valid.stderr));

  // Unpushed SHA (head is old_head, fix_head is not ancestor) fails.
  let out_old = fx.run_check(&valid, empty_pushes(), &fx.old_head, &[]);
  assert_eq!(out_old.status.code(), Some(1), "old head missing fix must fail");
  assert!(String::from_utf8_lossy(&out_old.stderr).contains(fix_short));

  // Non-existent SHA in first sentence fails even before cutoff (including with leading newline).
  let nonexistent = thread_json(true, "User", "修正しました（abcdef123）。", "2026-12-08T00:00:00Z", 2);
  let out_nonexistent = fx.run_check(&nonexistent, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_nonexistent.status.code(), Some(1), "non-existent SHA must fail even before cutoff");

  let leading_nl = thread_json(true, "User", "\n修正しました（abcdef123）。", "2026-12-08T00:00:00Z", 2);
  let out_leading_nl = fx.run_check(&leading_nl, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(
    out_leading_nl.status.code(),
    Some(1),
    "leading newline before fix word must not bypass first-sentence SHA check"
  );

  // Malformed SHA (6 chars / uppercase / non-hex) after cutoff fails as missing SHA.
  for bad_body in ["対応済み（abcdef）", "対応済み（ABCDEF123）", "対応済み（zzzzzzz）"] {
    let bad = thread_json(true, "User", bad_body, "2026-12-09T03:00:00Z", 2);
    let out_bad = fx.run_check(&bad, empty_pushes(), &fx.fix_head, &[]);
    assert_eq!(out_bad.status.code(), Some(1), "malformed SHA {bad_body:?} must fail");
  }

  // Force-push rebase passes when recorded in timeline, fails when absent.
  let out_rebased_no_fp = fx.run_check(&valid, empty_pushes(), &fx.rebased_head, &[]);
  assert_eq!(out_rebased_no_fp.status.code(), Some(1), "rebased head without force-push event must fail");

  let fp = force_push_json(&fx.fix_head, &fx.rebased_head);
  let out_rebased_fp = fx.run_check(&valid, &fp, &fx.rebased_head, &[]);
  assert_eq!(out_rebased_fp.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out_rebased_fp.stderr));

  // Unread replies (>100 totalCount) fails closed.
  let unread = thread_json(true, "User", "確認しました（直さない）：理由。", "2026-12-09T03:00:00Z", 101);
  let out_unread = fx.run_check(&unread, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_unread.status.code(), Some(1), "unread replies must fail closed");

  // Explanation reply, bot reply, and unresolved thread pass.
  let explain = thread_json(true, "User", "確認しました（直さない）：理由。", "2026-12-09T03:00:00Z", 2);
  assert_eq!(fx.run_check(&explain, empty_pushes(), &fx.fix_head, &[]).status.code(), Some(0));

  let bot = thread_json(true, "Bot", "対応済み：SHA なし。", "2026-12-09T03:00:00Z", 2);
  assert_eq!(fx.run_check(&bot, empty_pushes(), &fx.fix_head, &[]).status.code(), Some(0));

  let unresolved = thread_json(false, "User", "対応済み：SHA なし。", "2026-12-09T03:00:00Z", 2);
  assert_eq!(fx.run_check(&unresolved, empty_pushes(), &fx.fix_head, &[]).status.code(), Some(0));

  let _ = &fx.base;
}

// ---------- 4. Review-finding regressions: rescue, identifier boundary, deduplication, API Fail Closed ----------

#[test]
fn same_thread_followup_reply_rescues_missing_or_amended_sha_only_forward() {
  let fx = Fixture::new("rescue");
  let fix_short = &fx.fix_head[..9];

  // Missing SHA in reply 1, rescued by valid pushed SHA in reply 2.
  let rescued_missing = thread_with_replies_json(&[
    ("User", "対応済み：修正しました。", "2026-12-09T03:00:00Z"),
    ("User", &format!("追記: {fix_short}"), "2026-12-09T03:01:00Z"),
  ]);
  let out1 = fx.run_check(&rescued_missing, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out1.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out1.stderr));

  // Pre-amend SHA in reply 1, rescued by valid pushed SHA in reply 2.
  let rescued_amended = thread_with_replies_json(&[
    ("User", "対応済み（abcdef123）。", "2026-12-09T03:00:00Z"),
    ("User", &format!("対応済み（{fix_short}）。"), "2026-12-09T03:01:00Z"),
  ]);
  let out2 = fx.run_check(&rescued_amended, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out2.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out2.stderr));

  // Reverse order: earlier valid SHA must NOT rescue a later fix claim without SHA.
  let later_unverified = thread_with_replies_json(&[
    ("User", &format!("対応済み（{fix_short}）。"), "2026-12-09T03:00:00Z"),
    ("User", "対応済み：追加指摘も直した。", "2026-12-09T03:05:00Z"),
  ]);
  let out3 = fx.run_check(&later_unverified, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out3.status.code(), Some(1), "later fix claim without SHA must still fail");
}

#[test]
fn hex_identifiers_and_test_literals_with_valid_sha_do_not_false_reject_and_duplicates_dedup() {
  let fx = Fixture::new("ident");
  let fix_short = &fx.fix_head[..9];
  let side_short = &fx.side_commit[..9];

  // `_` / `-` identifier parts and backticked test hex literals alongside a valid pushed SHA pass.
  let with_ident = thread_json(
    true,
    "User",
    &format!("修正しました: `test_deadbeef` と `foo-cafebabe` と `deadbeef` のテストを修正（{fix_short}）。"),
    "2026-12-09T03:00:00Z",
    2,
  );
  let out_ident = fx.run_check(&with_ident, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_ident.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out_ident.stderr));

  // Identifier-only reply without a real SHA after cutoff fails as missing SHA.
  let ident_only = thread_json(true, "User", "修正しました: test_deadbeef を修正。", "2026-12-09T03:00:00Z", 2);
  let out_only = fx.run_check(&ident_only, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_only.status.code(), Some(1));
  assert!(String::from_utf8_lossy(&out_only.stderr).contains("SHA を書いていない"));

  // Real unpushed commit from another branch alongside a valid pushed SHA still fails.
  let mixed_real_unpushed =
    thread_json(true, "User", &format!("修正しました（{fix_short}, {side_short}）。"), "2026-12-09T03:00:00Z", 2);
  let out_mixed = fx.run_check(&mixed_real_unpushed, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_mixed.status.code(), Some(1), "real unpushed commit must still be rejected");
  assert!(String::from_utf8_lossy(&out_mixed.stderr).contains(side_short));

  // Duplicate SHA in the same reply is deduplicated to 1 violation.
  let dup = thread_json(true, "User", "対応済み（abcdef123、再掲 abcdef123）。", "2026-12-09T03:00:00Z", 2);
  let out_dup = fx.run_check(&dup, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_dup.status.code(), Some(1));
  assert!(String::from_utf8_lossy(&out_dup.stdout).contains("violations 1"));
}

#[test]
fn api_failures_missing_total_count_and_non_local_compare_fallback_behave_fail_closed() {
  let fx = Fixture::new("api-fail");
  let fix_short = &fx.fix_head[..9];
  let valid = thread_json(true, "User", &format!("対応済み（{fix_short}）。"), "2026-12-09T03:00:00Z", 2);

  // STUB_HEAD_FAIL (no --head) -> exit 2
  let out_head = fx.run_check_env(&valid, empty_pushes(), None, &[], &[("STUB_HEAD_FAIL", "1")]);
  assert_eq!(out_head.status.code(), Some(2), "STUB_HEAD_FAIL must exit 2");

  // STUB_THREADS_FAIL -> exit 2
  let out_threads = fx.run_check_env(&valid, empty_pushes(), Some(&fx.fix_head), &[], &[("STUB_THREADS_FAIL", "1")]);
  assert_eq!(out_threads.status.code(), Some(2), "STUB_THREADS_FAIL must exit 2");

  // STUB_PUSHES_FAIL -> exit 2
  let out_pushes = fx.run_check_env(&valid, empty_pushes(), Some(&fx.fix_head), &[], &[("STUB_PUSHES_FAIL", "1")]);
  assert_eq!(out_pushes.status.code(), Some(2), "STUB_PUSHES_FAIL must exit 2");

  // Missing totalCount -> exit 2 (Fail Closed)
  let missing_total = r#"{"data":{"repository":{"pullRequest":{"items":{"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[{"isResolved":true,"comments":{"nodes":[{"author":{"__typename":"Bot"},"body":"q","url":"u0","createdAt":"2026-12-09T03:00:00Z"}]}}]}}}}}"#;
  let out_missing = fx.run_check(missing_total, empty_pushes(), &fx.fix_head, &[]);
  assert_eq!(out_missing.status.code(), Some(2), "missing totalCount must exit 2");

  // Transient HTTP 500 on commits API -> exit 2 (NOT exit 1 or pass)
  let remote_sha = "abcdef1234567890abcdef1234567890abcdef12";
  let remote_reply = thread_json(true, "User", &format!("対応済み（{remote_sha}）。"), "2026-12-08T00:00:00Z", 2);
  let out_500 =
    fx.run_check_env(&remote_reply, empty_pushes(), Some(&fx.fix_head), &[], &[("STUB_COMMIT_API_FAIL", "1")]);
  assert_eq!(out_500.status.code(), Some(2), "HTTP 500 on commits API must exit 2");

  // Explanation-only thread with no human fix claim must skip citation lookups completely (no API call even if commits API fails).
  let explain_with_hex = thread_json(
    true,
    "User",
    &format!("確認しました（直さない）：{remote_sha} は別件です。\n詳細にも {remote_sha} があります。"),
    "2026-12-09T03:00:00Z",
    2,
  );
  let out_explain_skip =
    fx.run_check_env(&explain_with_hex, empty_pushes(), Some(&fx.fix_head), &[], &[("STUB_COMMIT_API_FAIL", "1")]);
  assert_eq!(
    out_explain_skip.status.code(),
    Some(0),
    "thread with no human fix claim must skip citation lookups: {}",
    String::from_utf8_lossy(&out_explain_skip.stderr)
  );

  // Non-local commit confirmed by commits API + compare API fallback:
  // ahead -> pass (0), diverged -> reject (1), HTTP 502 -> Fail Closed (2).
  let out_ahead = fx.run_check_env(
    &remote_reply,
    empty_pushes(),
    Some(&fx.fix_head),
    &[],
    &[("STUB_REMOTE_COMMIT", remote_sha), ("STUB_COMPARE_STATUS", "ahead")],
  );
  assert_eq!(
    out_ahead.status.code(),
    Some(0),
    "non-local compare=ahead must pass: {}",
    String::from_utf8_lossy(&out_ahead.stderr)
  );

  let out_diverged = fx.run_check_env(
    &remote_reply,
    empty_pushes(),
    Some(&fx.fix_head),
    &[],
    &[("STUB_REMOTE_COMMIT", remote_sha), ("STUB_COMPARE_STATUS", "diverged")],
  );
  assert_eq!(out_diverged.status.code(), Some(1), "non-local compare=diverged must reject");

  let out_cmp_fail = fx.run_check_env(
    &remote_reply,
    empty_pushes(),
    Some(&fx.fix_head),
    &[],
    &[("STUB_REMOTE_COMMIT", remote_sha), ("STUB_COMPARE_FAIL", "1")],
  );
  assert_eq!(out_cmp_fail.status.code(), Some(2), "compare API failure must exit 2");
}

// ---------- 5. merge-group-status Fail Closed on fix-commits failure/skip/cancel ----------

#[test]
fn merge_group_status_publishes_failure_when_fix_commits_fails_skips_or_cancels() {
  let fx = Fixture::new("mg-status");
  let path = format!("{}:{}", fx.dir.join("bin").display(), env::var("PATH").unwrap_or_default());

  for bad_fix in ["failure", "skipped", "cancelled", ""] {
    let gh_log = fx.dir.join(format!("gh-{bad_fix}.log"));
    let gh_out = fx.dir.join(format!("gh-{bad_fix}.out"));
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
      .env("PATH", &path)
      .env("GITHUB_REPOSITORY", "ideo-plus/fraktory")
      .env("GITHUB_OUTPUT", &gh_out)
      .env("GH_LOG", &gh_log)
      .args([
        "merge-group-status",
        "success",
        "success",
        bad_fix,
        "143",
        "deadbeef1234",
        "https://github.com/ideo-plus/fraktory/actions/runs/999",
      ])
      .output()
      .expect("xtask runs");
    assert_eq!(
      out.status.code(),
      Some(0),
      "publishing failure status must succeed: {}",
      String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(fs::read_to_string(&gh_out).expect("github output"), "published=true\n");
    let log = fs::read_to_string(&gh_log).expect("gh log");
    assert!(log.contains("state=failure"), "fix-commits={bad_fix:?} must publish state=failure:\n{log}");
    assert!(log.contains("context=Check unresolved comments"), "must publish Check unresolved comments:\n{log}");
    assert!(log.contains("resolved threads cite fixes not pushed before the head"), "must include reason:\n{log}");
  }
}
