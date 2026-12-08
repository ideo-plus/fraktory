//! Integration tests and 6 negative controls for `cargo xtask requirements-trace-daily`.
//!
//! Uses a temporary repository fixture with stub `mise` and `gh` binaries to verify:
//! 1. Healthy run without managed open issue -> exit 0, zero issue mutations, Japanese Markdown summary written.
//! 2. Failure without managed open issue -> exit 1, `gh issue create` called once with Japanese body, `--label bug`,
//!    `--label severity:major`, and unique marker `<!-- fraktory:requirements-trace-daily -->`.
//! 3. Failure with existing managed open issue -> exit 1, zero `gh issue create`, single `gh issue comment` on the
//!    oldest managed issue (prevents duplicate issues).
//! 4. Recovery with existing managed open issue -> exit 0, `gh issue close` with recovery comment on managed issue(s).
//! 5. Non-interference with unrelated open issues (even with `bug` label and similar title, without marker):
//!    (a) on failure, opens a new managed issue instead of commenting on the unrelated issue;
//!    (b) on recovery, never closes the unrelated issue.
//! 6. Fail Closed (exit 2) on `gh` command failure, malformed JSON response, and `GITHUB_ACTIONS=true` without repo.

use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
  process::{Command, Output},
  sync::atomic::{AtomicUsize, Ordering},
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

const MARKER: &str = "<!-- fraktory:requirements-trace-daily -->";

struct Fixture {
  base: PathBuf,
  root: PathBuf,
  bin: PathBuf,
  gh_log: PathBuf,
  gh_body_log: PathBuf,
  mise_log: PathBuf,
  summary: PathBuf,
}

impl Fixture {
  fn new(name: &str, mise_script: &str, gh_script: &str) -> Self {
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let base = std::env::temp_dir().join(format!("xtask-req-trace-daily-{}-{seq}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let root = base.join("repo");
    let bin = base.join("bin");
    fs::create_dir_all(&root).expect("create repo dir");
    fs::create_dir_all(&bin).expect("create bin dir");

    write_executable(&bin.join("mise"), mise_script);
    write_executable(&bin.join("gh"), gh_script);

    Self {
      gh_log: base.join("gh.log"),
      gh_body_log: base.join("gh-body.log"),
      mise_log: base.join("mise.log"),
      summary: base.join("step-summary.md"),
      base,
      root,
      bin,
    }
  }

  fn run(&self, extra_args: &[&str]) -> Output {
    let path_env = format!("{}:{}", self.bin.display(), std::env::var("PATH").unwrap_or_default());
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd
      .arg("requirements-trace-daily")
      .arg("--root")
      .arg(&self.root)
      .arg("--repo")
      .arg("ideo-plus/fraktory")
      .arg("--run-url")
      .arg("https://github.com/ideo-plus/fraktory/actions/runs/999")
      .args(extra_args)
      .env("PATH", path_env)
      .env("GH_LOG", &self.gh_log)
      .env("GH_BODY_LOG", &self.gh_body_log)
      .env("MISE_LOG", &self.mise_log)
      .env("GITHUB_STEP_SUMMARY", &self.summary)
      .env_remove("GITHUB_ACTIONS")
      .env_remove("GITHUB_REPOSITORY")
      .env_remove("RUN_URL");
    cmd.output().expect("run xtask requirements-trace-daily")
  }

  fn gh_calls(&self) -> Vec<String> {
    fs::read_to_string(&self.gh_log).unwrap_or_default().lines().map(str::to_owned).collect()
  }

  fn gh_body(&self) -> String {
    fs::read_to_string(&self.gh_body_log).unwrap_or_default()
  }

  fn mise_calls(&self) -> Vec<String> {
    fs::read_to_string(&self.mise_log).unwrap_or_default().lines().map(str::to_owned).collect()
  }

  fn summary_text(&self) -> String {
    fs::read_to_string(&self.summary).unwrap_or_default()
  }
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.base);
  }
}

fn write_executable(path: &PathBuf, script: &str) {
  fs::write(path, script).expect("write stub script");
  let mut perms = fs::metadata(path).expect("stat stub").permissions();
  perms.set_mode(0o755);
  fs::set_permissions(path, perms).expect("chmod stub");
}

const MISE_ALL_PASS: &str = r#"#!/bin/sh
printf '%s\n' "$*" >> "$MISE_LOG"
echo "OK: $*"
exit 0
"#;

const MISE_TRACE_FAIL: &str = r#"#!/bin/sh
printf '%s\n' "$*" >> "$MISE_LOG"
if [ "$2" = "trace-requirements" ]; then
  echo "missing requirement tag REQ-999" >&2
  exit 1
fi
echo "OK: spec sections matched"
exit 0
"#;

fn make_gh_stub(api_json: &str) -> String {
  format!(
    r#"#!/bin/sh
if [ "$1" = "api" ]; then
  printf 'api %s\n' "$*" >> "$GH_LOG"
  cat <<'EOF'
{api_json}
EOF
  exit 0
fi
if [ "$1" = "issue" ]; then
  sub="$2"
  shift 2
  printf 'issue %s' "$sub" >> "$GH_LOG"
  while [ "$#" -gt 0 ]; do
    case "$1" in
      --body|--comment)
        printf ' %s' "$1" >> "$GH_LOG"
        printf '%s\n---END---\n' "$2" >> "$GH_BODY_LOG"
        shift 2
        ;;
      *)
        printf ' %s' "$1" >> "$GH_LOG"
        shift
        ;;
    esac
  done
  printf '\n' >> "$GH_LOG"
  if [ "$sub" = "create" ]; then
    echo "https://github.com/ideo-plus/fraktory/issues/777"
  fi
  exit 0
fi
echo "unexpected gh invocation: $*" >&2
exit 1
"#
  )
}

#[test]
fn healthy_run_without_open_issue_creates_nothing_and_writes_summary() {
  let fx = Fixture::new("healthy-noop", MISE_ALL_PASS, &make_gh_stub("[[]]"));
  let output = fx.run(&[]);
  assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));

  assert_eq!(
    fx.mise_calls(),
    vec!["run trace-requirements".to_owned(), "run check-attractor-spec-sections".to_owned()]
  );
  let calls = fx.gh_calls();
  assert_eq!(calls.len(), 1, "only gh api list should be called, got: {calls:?}");
  assert!(
    calls[0].contains("repos/ideo-plus/fraktory/issues?state=open&per_page=100"),
    "expected open issues query without labels=bug filter, got: {:?}",
    calls[0]
  );
  assert!(!calls[0].contains("labels=bug"), "must not filter by labels=bug: {:?}", calls[0]);
  assert!(!calls.iter().any(|c| c.starts_with("issue ")), "must not mutate issues when healthy: {calls:?}");

  let summary = fx.summary_text();
  assert!(summary.contains("`trace-requirements` | PASS"), "summary: {summary}");
  assert!(summary.contains("`check-attractor-spec-sections` | PASS"), "summary: {summary}");
  assert!(summary.contains("`NoOp`"), "summary: {summary}");
}

#[test]
fn failure_without_managed_open_issue_creates_japanese_labeled_issue_with_marker() {
  let fx = Fixture::new("fail-open", MISE_TRACE_FAIL, &make_gh_stub("[[]]"));
  let output = fx.run(&[]);
  assert_eq!(
    output.status.code(),
    Some(1),
    "failure should exit 1, stderr: {}",
    String::from_utf8_lossy(&output.stderr)
  );

  // 1 つ目が落ちても 2 つ目まで必ず実行する。
  assert_eq!(
    fx.mise_calls(),
    vec!["run trace-requirements".to_owned(), "run check-attractor-spec-sections".to_owned()]
  );

  let calls = fx.gh_calls();
  let creates: Vec<&String> = calls.iter().filter(|c| c.starts_with("issue create ")).collect();
  assert_eq!(creates.len(), 1, "expected 1 gh issue create, got: {calls:?}");
  assert!(creates[0].contains("--label bug"), "missing bug label: {}", creates[0]);
  assert!(creates[0].contains("--label severity:major"), "missing severity:major label: {}", creates[0]);

  let body = fx.gh_body();
  assert!(body.contains(MARKER), "issue body must contain unique marker: {body}");
  assert!(body.contains("日次の要求トレーサビリティ検査"), "issue body must be in Japanese: {body}");
  assert!(body.contains("missing requirement tag REQ-999"), "issue body must include failure excerpt: {body}");
  assert!(
    body.contains("https://github.com/ideo-plus/fraktory/actions/runs/999"),
    "issue body must include run URL: {body}"
  );

  let summary = fx.summary_text();
  assert!(summary.contains("`trace-requirements` | FAIL"), "summary: {summary}");
  assert!(summary.contains("`check-attractor-spec-sections` | PASS"), "summary: {summary}");
  assert!(summary.contains("`OpenIssue`"), "summary: {summary}");
}

#[test]
fn failure_with_existing_managed_open_issue_comments_instead_of_opening_duplicate() {
  // トリアージで bug ラベルが外された管理対象 issue（labels: []）でも重複起票せず更新すること。
  let api_json = r#"[[
    {"number": 55, "state": "open", "title": "older managed without bug label", "labels": [], "body": "詳細\n<!-- fraktory:requirements-trace-daily -->"},
    {"number": 88, "state": "open", "title": "newer managed", "labels": [{"name": "bug"}], "body": "<!-- fraktory:requirements-trace-daily -->"}
  ]]"#;
  let fx = Fixture::new("fail-update", MISE_TRACE_FAIL, &make_gh_stub(api_json));
  let output = fx.run(&[]);
  assert_eq!(output.status.code(), Some(1), "stderr: {}", String::from_utf8_lossy(&output.stderr));

  let calls = fx.gh_calls();
  assert!(!calls.iter().any(|c| c.starts_with("issue create ")), "must not open duplicate issue: {calls:?}");
  let comments: Vec<&String> = calls.iter().filter(|c| c.starts_with("issue comment ")).collect();
  assert_eq!(comments.len(), 1, "expected 1 comment update, got: {calls:?}");
  assert!(comments[0].starts_with("issue comment 55 "), "must update oldest issue #55: {}", comments[0]);

  let body = fx.gh_body();
  assert!(body.contains("破綻が継続しています"), "comment must be in Japanese: {body}");
  assert!(body.contains("missing requirement tag REQ-999"), "comment must include failure excerpt: {body}");
}

#[test]
fn recovery_with_existing_managed_open_issue_closes_it_with_recovery_comment() {
  // bug ラベルが外された管理対象 issue でも回復時に取りこぼさずクローズすること。
  let api_json = r#"[[
    {"number": 61, "state": "open", "title": "managed without bug label", "labels": [], "body": "<!-- fraktory:requirements-trace-daily -->\nold"}
  ]]"#;
  let fx = Fixture::new("recovery-close", MISE_ALL_PASS, &make_gh_stub(api_json));
  let output = fx.run(&[]);
  assert_eq!(
    output.status.code(),
    Some(0),
    "recovery must exit 0, stderr: {}",
    String::from_utf8_lossy(&output.stderr)
  );

  let calls = fx.gh_calls();
  assert!(!calls.iter().any(|c| c.starts_with("issue create ")), "must not create issue on recovery: {calls:?}");
  let closes: Vec<&String> = calls.iter().filter(|c| c.starts_with("issue close ")).collect();
  assert_eq!(closes.len(), 1, "expected 1 close, got: {calls:?}");
  assert!(closes[0].starts_with("issue close 61 "), "must close #61: {}", closes[0]);

  let comment = fx.gh_body();
  assert!(comment.contains("自動クローズします"), "recovery comment must be in Japanese: {comment}");
  assert!(
    comment.contains("https://github.com/ideo-plus/fraktory/actions/runs/999"),
    "must include run URL: {comment}"
  );
}

#[test]
fn unrelated_open_issues_without_marker_are_never_updated_or_closed() {
  // 似たタイトル・bug ラベル付き・PR も混ざるが、固有マーカーを持たない。
  let api_json = r#"[[
    {"number": 10, "state": "open", "title": "日次の要求トレーサビリティ検査が破綻しています（requirements-trace-daily）", "body": "手動で起票した無関係なバグ報告"},
    {"number": 11, "state": "open", "title": "PR with marker", "body": "<!-- fraktory:requirements-trace-daily -->", "pull_request": {"url": "https://example.invalid/pr/11"}}
  ]]"#;

  // (a) 破綻時: 無関係 issue #10 を更新せず、新規起票する。
  let fx_fail = Fixture::new("unrelated-fail", MISE_TRACE_FAIL, &make_gh_stub(api_json));
  let out_fail = fx_fail.run(&[]);
  assert_eq!(out_fail.status.code(), Some(1), "stderr: {}", String::from_utf8_lossy(&out_fail.stderr));
  let fail_calls = fx_fail.gh_calls();
  assert!(
    !fail_calls.iter().any(|c| c.starts_with("issue comment ")),
    "must never comment on unrelated issue: {fail_calls:?}"
  );
  assert_eq!(
    fail_calls.iter().filter(|c| c.starts_with("issue create ")).count(),
    1,
    "must open a new managed issue: {fail_calls:?}"
  );

  // (b) 回復時（正常時）: 無関係 issue #10 を絶対にクローズしない。
  let fx_ok = Fixture::new("unrelated-ok", MISE_ALL_PASS, &make_gh_stub(api_json));
  let out_ok = fx_ok.run(&[]);
  assert_eq!(out_ok.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out_ok.stderr));
  let ok_calls = fx_ok.gh_calls();
  assert!(!ok_calls.iter().any(|c| c.starts_with("issue ")), "must never close or touch unrelated issue: {ok_calls:?}");
}

#[test]
fn fail_closed_on_gh_error_malformed_json_and_missing_repo_in_gha() {
  // (1) gh api 失敗 -> exit 2
  let gh_fail = "#!/bin/sh\necho 'gh: HTTP 500 Internal Server Error' >&2\nexit 1\n";
  let fx_api = Fixture::new("fail-gh-error", MISE_ALL_PASS, gh_fail);
  let out_api = fx_api.run(&[]);
  assert_eq!(out_api.status.code(), Some(2), "gh API error must exit 2");

  // (2) 不正 JSON 応答 -> exit 2
  let fx_json = Fixture::new("fail-bad-json", MISE_ALL_PASS, &make_gh_stub("{not-valid-json"));
  let out_json = fx_json.run(&[]);
  assert_eq!(out_json.status.code(), Some(2), "malformed JSON must exit 2");

  // (3) GITHUB_ACTIONS=true で --repo も GITHUB_REPOSITORY も未指定 -> exit 2
  let fx_repo = Fixture::new("fail-gha-no-repo", MISE_ALL_PASS, &make_gh_stub("[[]]"));
  let path_env = format!("{}:{}", fx_repo.bin.display(), std::env::var("PATH").unwrap_or_default());
  let out_repo = Command::new(env!("CARGO_BIN_EXE_xtask"))
    .arg("requirements-trace-daily")
    .arg("--root")
    .arg(&fx_repo.root)
    .env("PATH", path_env)
    .env("GITHUB_ACTIONS", "true")
    .env_remove("GITHUB_REPOSITORY")
    .env_remove("GITHUB_STEP_SUMMARY")
    .output()
    .expect("run xtask without repo in GHA");
  assert_eq!(
    out_repo.status.code(),
    Some(2),
    "missing repo in GITHUB_ACTIONS=true must exit 2, stderr: {}",
    String::from_utf8_lossy(&out_repo.stderr)
  );
}
