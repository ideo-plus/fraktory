//! Integration tests of `xtask quint-verify` with `heavy-queue`, `timeout`, and `quint` replaced by stubs.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
  process::{Command, Output},
};

const HEAVY_QUEUE_STUB: &str = r#"#!/bin/sh
printf 'heavy-queue:%s\n' "$*" > "$LOG_FILE"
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
      .env_remove("HEAVY_QUEUE_HELD");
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
      "heavy-queue:run --kind apalache -- {} 300 quint verify --max-steps 5 --invariant inv m.qnt\n\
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
  cmd.env("CI", "true").env("FRAKTORY_HEAVY_QUEUE", box_.heavy_queue());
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
  quint_fail.env("FRAKTORY_HEAVY_QUEUE", "").env("STUB_QUINT_EXIT", "1");
  assert_eq!(run(quint_fail).status.code(), Some(1));
}

#[test]
fn empty_args_returns_usage_exit_code_2() {
  let box_ = Sandbox::new("usage");
  let out = run(box_.cmd(&["quint-verify"]));
  assert_eq!(out.status.code(), Some(2));
}
