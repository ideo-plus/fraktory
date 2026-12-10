//! Integration tests of `xtask quint-verify` and `xtask verify-model` with `heavy-queue`, `timeout`, and `quint`
//! replaced by stubs.

use std::{
  collections::HashSet,
  env, fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

const HEAVY_QUEUE_STUB: &str = r#"#!/bin/sh
if [ -n "${HEAVY_QUEUE_HELD:-}" ]; then
  printf 'heavy-queue(held):%s\n' "$*" >> "$LOG_FILE"
else
  printf 'heavy-queue(new):%s\n' "$*" >> "$LOG_FILE"
  export HEAVY_QUEUE_HELD="stub-apalache-ticket"
fi
if [ "${STUB_HQ_EXIT:-}" != "" ]; then
  exit "$STUB_HQ_EXIT"
fi
while [ $# -gt 0 ]; do
  if [ "$1" = "--" ]; then
    shift
    break
  fi
  shift
done
exec "$@"
"#;

const TIMEOUT_STUB: &str = r#"#!/bin/sh
printf 'timeout:%s\n' "$*" >> "$LOG_FILE"
if [ "${STUB_TIMEOUT_EXIT:-}" != "" ]; then
  exit "$STUB_TIMEOUT_EXIT"
fi
shift
exec "$@"
"#;

const QUINT_STUB: &str = r#"#!/bin/sh
printf 'quint:%s\n' "$*" >> "$LOG_FILE"
exit "${STUB_QUINT_EXIT:-0}"
"#;

struct Sandbox {
  dir: PathBuf,
}

impl Sandbox {
  fn new(name: &str) -> Self {
    let dir = env::temp_dir().join(format!("xtask-quint-verify-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).expect("bin dir is created");
    for (file, body) in [("heavy-queue", HEAVY_QUEUE_STUB), ("timeout", TIMEOUT_STUB), ("quint", QUINT_STUB)] {
      let path = bin.join(file);
      fs::write(&path, body).expect("stub is written");
      fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("stub is executable");
    }
    Self { dir }
  }

  fn log_file(&self) -> PathBuf {
    self.dir.join("calls.log")
  }

  fn heavy_queue(&self) -> PathBuf {
    self.dir.join("bin/heavy-queue")
  }

  fn cmd(&self, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd
      .args(args)
      .current_dir(&self.dir)
      .env("PATH", self.dir.join("bin"))
      .env("LOG_FILE", self.log_file())
      .env_remove("CI")
      .env_remove("GITHUB_ACTIONS")
      .env_remove("HEAVY_QUEUE_HELD")
      .env_remove("FRAKTORY_APALACHE_SLOT")
      .env_remove("QUINT_VERIFY_TIMEOUT_SECS")
      .env_remove("QUINT_VERIFY_MAX_STEPS")
      .env_remove("QUINT_VERIFY_JOBS")
      .env_remove("QUINT_HOME")
      .env_remove("JVM_ARGS");
    cmd
  }

  fn write_quint_stub(&self, body: &str) {
    let path = self.dir.join("bin/quint");
    fs::write(&path, body).expect("custom quint stub is written");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("custom quint stub is executable");
  }

  fn create_cached_home(&self) -> PathBuf {
    let home = self.dir.join("cached-home");
    let apalache_bin = home.join(".quint/apalache-dist-test/apalache/bin/apalache-mc");
    fs::create_dir_all(apalache_bin.parent().expect("parent")).expect("apalache dir created");
    fs::write(&apalache_bin, "#!/bin/sh\nexit 0\n").expect("apalache-mc created");
    fs::set_permissions(&apalache_bin, fs::Permissions::from_mode(0o755)).expect("apalache-mc executable");
    home
  }

  fn read_log(&self) -> String {
    fs::read_to_string(self.log_file()).unwrap_or_default()
  }
}

impl Drop for Sandbox {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

fn run(mut cmd: Command) -> Output {
  cmd.output().expect("xtask runs")
}

#[test]
fn local_run_wraps_with_heavy_queue_kind_apalache_and_timeout() {
  let box_ = Sandbox::new("local");
  let mut cmd = box_.cmd(&["quint-verify", "--max-steps", "5", "--invariant", "inv", "m.qnt"]);
  cmd.env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue());
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(0));
  let log = box_.read_log();
  let timeout_path = box_.dir.join("bin/timeout");
  assert_eq!(
    log,
    format!(
      "heavy-queue(new):run --kind apalache -- {} 300 quint verify --max-steps 5 --invariant inv m.qnt\n\
       timeout:300 quint verify --max-steps 5 --invariant inv m.qnt\n\
       quint:verify --max-steps 5 --invariant inv m.qnt\n",
      timeout_path.display()
    )
  );
}

#[test]
fn ci_skips_heavy_queue_and_runs_quint_directly() {
  let box_ = Sandbox::new("ci");
  let mut cmd = box_.cmd(&["quint-verify", "--inductive-invariant", "inv", "m.qnt"]);
  cmd.env("CI", "true").env("GITHUB_ACTIONS", "true").env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue());
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(0));
  assert_eq!(box_.read_log(), "quint:verify --inductive-invariant inv m.qnt\n");
}

#[test]
fn forwards_exit_codes_from_heavy_queue_and_quint() {
  let box_ = Sandbox::new("exit");
  let mut hq_fail = box_.cmd(&["quint-verify", "m.qnt"]);
  hq_fail.env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue()).env("STUB_HQ_EXIT", "2");
  assert_eq!(run(hq_fail).status.code(), Some(2));

  let mut quint_fail = box_.cmd(&["quint-verify", "m.qnt"]);
  quint_fail.env("GITHUB_ACTIONS", "true").env("STUB_QUINT_EXIT", "1");
  assert_eq!(run(quint_fail).status.code(), Some(1));
}

#[test]
fn timeout_exit_code_124_prints_reason_to_stderr() {
  let box_ = Sandbox::new("timeout");
  let mut cmd = box_.cmd(&["quint-verify", "m.qnt"]);
  cmd.env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue()).env("STUB_TIMEOUT_EXIT", "124");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(124));
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("300 秒の上限で時間切れになりました（終了コード 124）"), "stderr: {stderr}");
}

#[test]
fn verify_model_acquires_a_single_apalache_ticket_for_all_eight_checks() {
  let box_ = Sandbox::new("verify-model");
  let mut cmd = box_.cmd(&["verify-model"]);
  cmd.env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue()).env("FRAKTORY_QUINT_VERIFY_REMOTE", "");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
  let log = box_.read_log();
  let new_tickets = log.lines().filter(|line| line.starts_with("heavy-queue(new):")).count();
  let held_tickets = log.lines().filter(|line| line.starts_with("heavy-queue(held):")).count();
  let quint_calls = log.lines().filter(|line| line.starts_with("quint:verify ")).count();
  assert_eq!(new_tickets, 1, "expected 1 outer ticket:\n{log}");
  assert_eq!(held_tickets, 15, "expected 15 nested in-slot calls:\n{log}");
  assert_eq!(quint_calls, 15, "expected 15 quint verify calls:\n{log}");
  assert!(
    log.contains("--max-steps 1 --invariant workflowInvariant models/tooling/workflow.qnt"),
    "expected the check of workflow.qnt:\n{log}"
  );
  assert!(
    log.contains("--max-steps 1 --invariant workflowOpsInvariant models/tooling/workflow_ops.qnt"),
    "expected the check of workflow_ops.qnt:\n{log}"
  );
  assert!(
    log.contains("--max-steps 1 --invariant workflowCiInvariant models/tooling/workflow_ci.qnt"),
    "expected the check of workflow_ci.qnt:\n{log}"
  );
  assert!(
    log.contains("--max-steps 1 --invariant workflowGateVeilInvariant models/tooling/workflow_gate_veil.qnt"),
    "expected the check of workflow_gate_veil.qnt:\n{log}"
  );
  assert!(
    log.contains("--max-steps 1 --invariant securityWeeklyInvariant models/tooling/security_weekly.qnt"),
    "expected the check of security_weekly.qnt:\n{log}"
  );
  assert!(
    log.contains("--max-steps 1 --invariant localGateInvariant models/tooling/local_gate.qnt"),
    "expected the check of local_gate.qnt:\n{log}"
  );
}

#[test]
fn relative_path_and_heavy_queue_override_resolve_to_absolute_paths() {
  let box_ = Sandbox::new("relative");
  let mut cmd = box_.cmd(&["quint-verify", "m.qnt"]);
  cmd.env("PATH", "bin").env("FRAKTORY_HEAVY_QUEUE", "bin/heavy-queue");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stderr));
  let log = box_.read_log();
  let abs_timeout = box_.dir.join("bin/timeout");
  assert!(log.contains(&abs_timeout.display().to_string()), "expected absolute timeout path in:\n{log}");
}

#[test]
fn empty_args_returns_usage_exit_code_2() {
  let box_ = Sandbox::new("usage");
  let out = run(box_.cmd(&["quint-verify"]));
  assert_eq!(out.status.code(), Some(2));
}

#[test]
fn quint_lean_itf_acquires_lean_slot_when_local_and_skips_in_ci() {
  let box_ = Sandbox::new("quint-lean-slot");
  fs::create_dir_all(box_.dir.join("xtask")).expect("xtask marker dir");
  fs::write(box_.dir.join("xtask/Cargo.toml"), "").expect("xtask marker");

  // Local run: enters `--kind lean` before running `itf`.
  let mut local = box_.cmd(&["quint-lean", "itf"]);
  local.env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue()).env("STUB_HQ_EXIT", "42").env_remove("FRAKTORY_LEAN_SLOT");
  let out = run(local);
  assert_eq!(out.status.code(), Some(42));
  let log = box_.read_log();
  assert!(log.starts_with("heavy-queue(new):run --kind lean -- "), "expected --kind lean:\n{log}");
  assert!(log.contains(" quint-lean itf\n"), "expected quint-lean itf:\n{log}");

  // CI run: skips heavy-queue completely (does not hit STUB_HQ_EXIT=42).
  let _ = fs::remove_file(box_.log_file());
  let mut ci = box_.cmd(&["quint-lean", "itf"]);
  ci.env("CI", "true")
    .env("GITHUB_ACTIONS", "true")
    .env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue())
    .env("STUB_HQ_EXIT", "42")
    .env_remove("FRAKTORY_LEAN_SLOT");
  let out_ci = run(ci);
  assert_ne!(out_ci.status.code(), Some(42));
  let ci_log = box_.read_log();
  assert!(!ci_log.contains("heavy-queue"), "CI should skip heavy-queue:\n{ci_log}");
  assert!(ci_log.contains("quint:--version\n"), "CI should proceed directly to quint:\n{ci_log}");
}

#[test]
fn local_spoofed_ci_with_jobs_is_rejected_with_exit_code_2() {
  let box_ = Sandbox::new("spoofed-ci-jobs");
  let mut cmd = box_.cmd(&["verify-model"]);
  cmd
    .env("CI", "1")
    .env("QUINT_VERIFY_JOBS", "3")
    .env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue())
    .env("FRAKTORY_QUINT_VERIFY_REMOTE", "");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(2), "stderr: {}", String::from_utf8_lossy(&out.stderr));
  assert!(box_.read_log().is_empty(), "spoofed CI must not invoke heavy-queue or quint");
}

#[test]
fn local_with_heavy_queue_and_jobs_3_stays_serial_under_single_apalache_slot() {
  let box_ = Sandbox::new("local-jobs-3-serial");
  let mut cmd = box_.cmd(&["verify-model"]);
  cmd
    .env("QUINT_VERIFY_JOBS", "3")
    .env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue())
    .env("FRAKTORY_QUINT_VERIFY_REMOTE", "");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));
  let log = box_.read_log();
  let new_tickets = log.lines().filter(|line| line.starts_with("heavy-queue(new):")).count();
  let held_tickets = log.lines().filter(|line| line.starts_with("heavy-queue(held):")).count();
  let quint_calls = log.lines().filter(|line| line.starts_with("quint:verify ")).count();
  assert_eq!(new_tickets, 1, "expected 1 outer ticket:\n{log}");
  assert_eq!(held_tickets, 15, "expected 15 nested in-slot calls:\n{log}");
  assert_eq!(quint_calls, 15, "expected 15 serial quint calls:\n{log}");
  assert!(!log.contains("--server-endpoint"), "local serial path must not run parallel worker endpoints:\n{log}");
}

#[test]
fn invalid_quint_verify_jobs_fails_closed_with_exit_code_2() {
  for bad in ["abc", "0", "-1", "99999999999999999999999999999"] {
    let box_ = Sandbox::new(&format!("bad-jobs-local-{bad}"));
    let mut local_cmd = box_.cmd(&["verify-model"]);
    local_cmd
      .env("QUINT_VERIFY_JOBS", bad)
      .env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue())
      .env("FRAKTORY_QUINT_VERIFY_REMOTE", "");
    let local_out = run(local_cmd);
    assert_eq!(
      local_out.status.code(),
      Some(2),
      "local bad QUINT_VERIFY_JOBS={bad}: {}",
      String::from_utf8_lossy(&local_out.stderr)
    );

    let mut ci_cmd = box_.cmd(&["verify-model"]);
    ci_cmd.env("GITHUB_ACTIONS", "true").env("QUINT_VERIFY_JOBS", bad);
    let ci_out = run(ci_cmd);
    assert_eq!(
      ci_out.status.code(),
      Some(2),
      "CI bad QUINT_VERIFY_JOBS={bad}: {}",
      String::from_utf8_lossy(&ci_out.stderr)
    );
  }
}

#[test]
fn github_actions_parallel_isolates_pwd_tmpdir_ports_jvm_args_and_cleans_up() {
  let box_ = Sandbox::new("ci-parallel-isolation");
  let home = box_.create_cached_home();
  let records_dir = box_.dir.join("records");
  fs::create_dir_all(&records_dir).expect("records dir");

  box_.write_quint_stub(
    r#"#!/bin/sh
set -eu
PATH="/bin:/usr/bin:$PATH"
endpoint=""
model=""
prev=""
for arg in "$@"; do
  if [ "$prev" = "--server-endpoint" ]; then
    endpoint="$arg"
  fi
  prev="$arg"
  model="$arg"
done
mkdir -p _apalache-out
printf 'artifact' > _apalache-out/run.txt
printf 'tmp' > "$TMPDIR/run.txt"
dir_name="${PWD##*/}"
rec="$RECORDS_DIR/${dir_name}.record"
printf 'PWD=%s\nTMPDIR=%s\nENDPOINT=%s\nJVM_ARGS=%s\nMODEL=%s\n' \
  "$PWD" "$TMPDIR" "$endpoint" "${JVM_ARGS:-}" "$model" > "$rec"
"#,
  );

  let mut cmd = box_.cmd(&["verify-model"]);
  cmd.env("GITHUB_ACTIONS", "true").env("HOME", &home).env("RECORDS_DIR", &records_dir);
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));

  let mut pwds = HashSet::new();
  let mut tmpdirs = HashSet::new();
  let mut endpoints = HashSet::new();
  let mut count = 0usize;

  for entry in fs::read_dir(&records_dir).expect("read records") {
    let content = fs::read_to_string(entry.expect("entry").path()).expect("read record");
    count += 1;
    let mut pwd = String::new();
    let mut tmpdir = String::new();
    let mut endpoint = String::new();
    let mut jvm_args = String::new();
    let mut model = String::new();
    for line in content.lines() {
      if let Some(v) = line.strip_prefix("PWD=") {
        pwd = v.to_owned();
      } else if let Some(v) = line.strip_prefix("TMPDIR=") {
        tmpdir = v.to_owned();
      } else if let Some(v) = line.strip_prefix("ENDPOINT=") {
        endpoint = v.to_owned();
      } else if let Some(v) = line.strip_prefix("JVM_ARGS=") {
        jvm_args = v.to_owned();
      } else if let Some(v) = line.strip_prefix("MODEL=") {
        model = v.to_owned();
      }
    }
    assert!(!pwd.is_empty() && Path::new(&pwd) != box_.dir, "PWD must be isolated scratch: {pwd}");
    assert!(!Path::new(&pwd).exists(), "scratch dir must be removed after exit: {pwd}");
    let norm_pwd = pwd.strip_prefix("/private").unwrap_or(&pwd);
    let norm_tmpdir = tmpdir.strip_prefix("/private").unwrap_or(&tmpdir);
    assert_eq!(Path::new(norm_tmpdir), Path::new(norm_pwd).join("tmp"), "TMPDIR must be <scratch>/tmp");
    assert!(endpoint.starts_with("127.0.0.1:"), "expected 127.0.0.1:<port>, got {endpoint}");
    assert!(jvm_args.contains("-Xmx2560m"), "expected -Xmx2560m in JVM_ARGS, got {jvm_args:?}");
    assert!(Path::new(&model).is_absolute(), "expected absolute .qnt path, got {model}");
    pwds.insert(pwd);
    tmpdirs.insert(tmpdir);
    endpoints.insert(endpoint);
  }

  assert_eq!(count, 15, "expected 15 tasks");
  assert_eq!(pwds.len(), 15, "all 15 tasks must have distinct PWDs");
  assert_eq!(tmpdirs.len(), 15, "all 15 tasks must have distinct TMPDIRs");
  assert_eq!(endpoints.len(), 15, "all 15 tasks must have distinct --server-endpoint ports, got {endpoints:?}");
  assert!(!box_.dir.join("_apalache-out").exists(), "repo root must not contain _apalache-out");
  assert!(!box_.dir.join("tmp").exists(), "repo root must not contain tmp");
}

#[test]
fn github_actions_parallel_propagates_single_and_multi_failures() {
  let cases: &[(&str, &str, i32, &[&str])] = &[
    ("first-fail", "value_rules.qnt", 1, &["models/attractor/value_rules.qnt"]),
    ("middle-timeout", "mutate_model.qnt", 124, &["models/tooling/mutate_model.qnt"]),
    ("last-fail", "local_gate.qnt", 1, &["models/tooling/local_gate.qnt"]),
    (
      "two-fail",
      "value_rules.qnt|local_gate.qnt",
      1,
      &["models/attractor/value_rules.qnt", "models/tooling/local_gate.qnt"],
    ),
  ];

  for &(name, pattern, exit_code, expected_models) in cases {
    let box_ = Sandbox::new(&format!("ci-fail-{name}"));
    let home = box_.create_cached_home();
    box_.write_quint_stub(
      r#"#!/bin/sh
model=""
for arg in "$@"; do
  model="$arg"
done
case "$model" in
  *"$FAIL_A"*)
    printf 'stub-error-for:%s\n' "$model" >&2
    exit "$FAIL_CODE"
    ;;
esac
if [ -n "${FAIL_B:-}" ]; then
  case "$model" in
    *"$FAIL_B"*)
      printf 'stub-error-for:%s\n' "$model" >&2
      exit "$FAIL_CODE"
      ;;
  esac
fi
printf 'ok:%s\n' "$model"
exit 0
"#,
    );

    let mut parts = pattern.split('|');
    let fail_a = parts.next().unwrap_or("");
    let fail_b = parts.next().unwrap_or("");
    let mut cmd = box_.cmd(&["verify-model"]);
    cmd
      .env("GITHUB_ACTIONS", "true")
      .env("HOME", &home)
      .env("FAIL_A", fail_a)
      .env("FAIL_B", fail_b)
      .env("FAIL_CODE", exit_code.to_string());
    let out = run(cmd);
    assert_eq!(
      out.status.code(),
      Some(exit_code),
      "case {name} expected exit {exit_code}, stderr: {}",
      String::from_utf8_lossy(&out.stderr)
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    for expected in expected_models {
      assert!(stderr.contains(expected), "case {name} stderr missing {expected}:\n{stderr}");
      assert!(stderr.contains("stub-error-for:"), "case {name} stderr missing stub error output:\n{stderr}");
    }
  }
}

#[test]
fn github_actions_cache_miss_warms_up_serially_and_cache_hit_parallelizes_immediately() {
  // 1. Cache miss: empty HOME -> task 0 (value_rules.qnt) must finish before any other task starts.
  let miss_box = Sandbox::new("ci-cache-miss-warmup");
  let empty_home = miss_box.dir.join("empty-home");
  fs::create_dir_all(&empty_home).expect("empty home");
  let timeline = miss_box.dir.join("timeline.log");

  miss_box.write_quint_stub(
    r#"#!/bin/sh
PATH="/bin:/usr/bin:$PATH"
model=""
for arg in "$@"; do
  model="$arg"
done
base="${model##*/}"
printf 'START:%s\n' "$base" >> "$TIMELINE"
if [ "$base" = "value_rules.qnt" ]; then
  sleep 0.2
fi
printf 'END:%s\n' "$base" >> "$TIMELINE"
"#,
  );

  let mut miss_cmd = miss_box.cmd(&["verify-model"]);
  miss_cmd.env("GITHUB_ACTIONS", "true").env("HOME", &empty_home).env("TIMELINE", &timeline);
  let miss_out = run(miss_cmd);
  assert_eq!(miss_out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&miss_out.stderr));
  let log = fs::read_to_string(&timeline).expect("read timeline");
  let lines: Vec<&str> = log.lines().collect();
  assert_eq!(lines.first().copied(), Some("START:value_rules.qnt"), "timeline:\n{log}");
  assert_eq!(lines.get(1).copied(), Some("END:value_rules.qnt"), "task 0 must finish before others start:\n{log}");

  // 2. Cache hit: apalache-mc exists -> tasks run concurrently without waiting for task 0.
  let hit_box = Sandbox::new("ci-cache-hit-parallel");
  let cached_home = hit_box.create_cached_home();
  let active_dir = hit_box.dir.join("active");
  let max_file = hit_box.dir.join("max-active.log");
  fs::create_dir_all(&active_dir).expect("active dir");

  hit_box.write_quint_stub(
    r#"#!/bin/sh
PATH="/bin:/usr/bin:$PATH"
slot="$ACTIVE_DIR/$$"
mkdir "$slot"
count=$(ls -1 "$ACTIVE_DIR" | wc -l | tr -d ' ')
printf '%s\n' "$count" >> "$MAX_FILE"
sleep 0.2
rmdir "$slot"
"#,
  );

  let mut hit_cmd = hit_box.cmd(&["verify-model"]);
  hit_cmd
    .env("GITHUB_ACTIONS", "true")
    .env("HOME", &cached_home)
    .env("ACTIVE_DIR", &active_dir)
    .env("MAX_FILE", &max_file);
  let hit_out = run(hit_cmd);
  assert_eq!(hit_out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&hit_out.stderr));
  let max_log = fs::read_to_string(&max_file).expect("read max-active");
  let max_concurrent = max_log.lines().filter_map(|line| line.trim().parse::<usize>().ok()).max().unwrap_or(0);
  assert!(
    max_concurrent >= 2,
    "expected concurrent execution (>=2) on cache hit, observed max={max_concurrent}\n{max_log}"
  );
}

#[test]
fn github_actions_cache_miss_warmup_first_task_failure_is_not_swallowed() {
  let box_ = Sandbox::new("ci-cache-miss-first-fail");
  let empty_home = box_.dir.join("empty-home");
  fs::create_dir_all(&empty_home).expect("empty home");

  box_.write_quint_stub(
    r#"#!/bin/sh
model=""
for arg in "$@"; do
  model="$arg"
done
case "$model" in
  *value_rules.qnt)
    printf 'warmup-first-task-failed:%s\n' "$model" >&2
    exit 1
    ;;
esac
printf 'ok:%s\n' "$model"
exit 0
"#,
  );

  let mut cmd = box_.cmd(&["verify-model"]);
  cmd.env("GITHUB_ACTIONS", "true").env("HOME", &empty_home);
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(1), "stderr: {}", String::from_utf8_lossy(&out.stderr));
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(stderr.contains("models/attractor/value_rules.qnt"), "stderr missing failed model:\n{stderr}");
  assert!(stderr.contains("warmup-first-task-failed:"), "stderr missing warmup error output:\n{stderr}");
}

#[test]
fn github_actions_relative_quint_home_resolves_to_absolute_for_cache_and_children() {
  let box_ = Sandbox::new("ci-relative-quint-home");
  let empty_home = box_.dir.join("empty-home");
  fs::create_dir_all(&empty_home).expect("empty home");
  let rel_cache = ".quint-cache";
  let apalache_bin = box_.dir.join(rel_cache).join("apalache-dist-test/apalache/bin/apalache-mc");
  fs::create_dir_all(apalache_bin.parent().expect("parent")).expect("apalache dir");
  fs::write(&apalache_bin, "#!/bin/sh\nexit 0\n").expect("apalache-mc");
  fs::set_permissions(&apalache_bin, fs::Permissions::from_mode(0o755)).expect("apalache-mc exec");

  let active_dir = box_.dir.join("active");
  let max_file = box_.dir.join("max-active.log");
  let qh_log = box_.dir.join("quint-home.log");
  fs::create_dir_all(&active_dir).expect("active dir");

  box_.write_quint_stub(
    r#"#!/bin/sh
PATH="/bin:/usr/bin:$PATH"
slot="$ACTIVE_DIR/$$"
mkdir "$slot"
count=$(ls -1 "$ACTIVE_DIR" | wc -l | tr -d ' ')
printf '%s\n' "$count" >> "$MAX_FILE"
printf '%s\n' "${QUINT_HOME:-}" >> "$QH_LOG"
sleep 0.2
rmdir "$slot"
"#,
  );

  let mut cmd = box_.cmd(&["verify-model"]);
  cmd
    .env("GITHUB_ACTIONS", "true")
    .env("HOME", &empty_home)
    .env("QUINT_HOME", rel_cache)
    .env("ACTIVE_DIR", &active_dir)
    .env("MAX_FILE", &max_file)
    .env("QH_LOG", &qh_log);
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&out.stderr));

  let expected_abs = box_.dir.join(rel_cache);
  let expected_norm = expected_abs.to_string_lossy();
  let expected_norm = expected_norm.strip_prefix("/private").unwrap_or(&expected_norm);
  let recorded: Vec<String> = fs::read_to_string(&qh_log).expect("read qh log").lines().map(str::to_owned).collect();
  assert_eq!(recorded.len(), 15, "expected 15 child QUINT_HOME entries");
  for value in &recorded {
    assert!(Path::new(value).is_absolute(), "child QUINT_HOME must be absolute, got {value}");
    let norm = value.strip_prefix("/private").unwrap_or(value);
    assert_eq!(norm, expected_norm, "child QUINT_HOME must match launch-cwd absolute path");
  }

  let max_log = fs::read_to_string(&max_file).expect("read max-active");
  let max_concurrent = max_log.lines().filter_map(|line| line.trim().parse::<usize>().ok()).max().unwrap_or(0);
  assert!(
    max_concurrent >= 2,
    "relative QUINT_HOME cache hit must launch concurrently (>=2), observed max={max_concurrent}\n{max_log}"
  );
}
