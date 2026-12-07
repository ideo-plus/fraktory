//! Integration tests of `xtask check` with `heavy-queue-remote-check` and `heavy-queue` replaced by stubs.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
  process::{Command, Output},
};

const REMOTE_CHECK_STUB: &str = r#"#!/bin/sh
printf 'remote-check:%s\n' "$*" >> "$LOG_FILE"
exit "${STUB_REMOTE_EXIT:-0}"
"#;

const HEAVY_QUEUE_STUB: &str = r#"#!/bin/sh
printf 'heavy-queue:%s\n' "$*" >> "$LOG_FILE"
exit "${STUB_HQ_EXIT:-0}"
"#;

struct Sandbox {
  dir: PathBuf,
  remote_stub: PathBuf,
  hq_stub: PathBuf,
  log: PathBuf,
}

impl Drop for Sandbox {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

impl Sandbox {
  fn new(name: &str) -> Self {
    let dir = env::temp_dir().join(format!("xtask-check-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create sandbox");
    let remote_stub = dir.join("heavy-queue-remote-check");
    fs::write(&remote_stub, REMOTE_CHECK_STUB).expect("write remote stub");
    fs::set_permissions(&remote_stub, fs::Permissions::from_mode(0o755)).expect("chmod remote stub");
    let hq_stub = dir.join("heavy-queue");
    fs::write(&hq_stub, HEAVY_QUEUE_STUB).expect("write hq stub");
    fs::set_permissions(&hq_stub, fs::Permissions::from_mode(0o755)).expect("chmod hq stub");
    let log = dir.join("calls.log");
    Self { dir, remote_stub, hq_stub, log }
  }

  fn cmd(&self, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd.arg("check");
    cmd.args(args);
    cmd.env("FRAKTORY_REMOTE_CHECK", &self.remote_stub);
    cmd.env("FRAKTORY_HEAVY_QUEUE", &self.hq_stub);
    cmd.env("LOG_FILE", &self.log);
    cmd.env_remove("CI");
    cmd.env_remove("HQRC_LOCAL");
    cmd.env_remove("FRAKTORY_CHECK_QUEUED");
    cmd.env_remove("HEAVY_QUEUE_HELD");
    cmd
  }

  fn read_log(&self) -> String {
    fs::read_to_string(&self.log).unwrap_or_default()
  }
}

fn run(mut cmd: Command) -> Output {
  cmd.output().expect("xtask runs")
}

#[test]
fn delegates_to_remote_check_and_forwards_priority_and_exit_code() {
  let box_ = Sandbox::new("delegate");
  let out = run(box_.cmd(&["--priority", "bug:#123"]));
  assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
  assert_eq!(box_.read_log(), "remote-check:--priority bug:#123\n");

  let mut fail = box_.cmd(&[]);
  fail.env("STUB_REMOTE_EXIT", "17");
  let fail_out = run(fail);
  assert_eq!(fail_out.status.code(), Some(17));
}

#[test]
fn rejects_unknown_args_even_in_remote_mode() {
  let box_ = Sandbox::new("unknown-remote");
  let out = run(box_.cmd(&["--unknown"]));
  assert_eq!(out.status.code(), Some(2));
  assert!(box_.read_log().is_empty(), "unknown args must fail before invoking remote-check");
}

#[test]
fn hqrc_local_wraps_in_heavy_queue_when_outside_slot_and_forwards_priority() {
  let box_ = Sandbox::new("hqrc-local-hq");
  let mut cmd = box_.cmd(&["--priority", "bug:#42"]);
  cmd.env("HQRC_LOCAL", "1");
  let out = run(cmd);
  assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
  let log = box_.read_log();
  assert!(log.starts_with("heavy-queue:run --priority bug:#42 -- "), "unexpected log: {log}");
  assert!(log.ends_with(" check\n"), "unexpected log: {log}");
  assert!(!log.contains("remote-check:"), "remote-check must not be called when HQRC_LOCAL=1");
}

#[test]
fn missing_remote_check_wraps_in_heavy_queue() {
  let box_ = Sandbox::new("missing-remote-hq");
  let mut cmd = box_.cmd(&[]);
  cmd.env("FRAKTORY_REMOTE_CHECK", "");
  let out = run(cmd);
  assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
  let log = box_.read_log();
  assert!(log.starts_with("heavy-queue:run -- "), "unexpected log: {log}");
  assert!(log.ends_with(" check\n"), "unexpected log: {log}");
}

#[test]
fn ci_rejects_unknown_args_and_never_invokes_remote_or_heavy_queue() {
  let box_ = Sandbox::new("ci");
  let mut cmd = box_.cmd(&["--unknown"]);
  cmd.env("CI", "true");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(2));
  assert!(box_.read_log().is_empty(), "remote-check and heavy-queue must not be called in CI");
}
