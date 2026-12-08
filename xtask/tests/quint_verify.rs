//! Integration tests of `xtask quint-verify` and `xtask verify-model` with `heavy-queue`, `timeout`, and `quint`
//! replaced by stubs.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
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
      .env_remove("QUINT_VERIFY_MAX_STEPS");
    cmd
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
  assert_eq!(held_tickets, 8, "expected 8 nested in-slot calls:\n{log}");
  assert_eq!(quint_calls, 8, "expected 8 quint verify calls:\n{log}");
  assert!(
    log.contains("--max-steps 1 --invariant workflowInvariant models/tooling/workflow.qnt"),
    "expected the check of workflow.qnt:\n{log}"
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
