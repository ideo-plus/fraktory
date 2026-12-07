//! Integration tests of `xtask check` with `heavy-queue-remote-check` replaced by a stub.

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

struct Sandbox {
  dir: PathBuf,
  stub: PathBuf,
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
    let stub = dir.join("heavy-queue-remote-check");
    fs::write(&stub, REMOTE_CHECK_STUB).expect("write stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod stub");
    let log = dir.join("calls.log");
    Self { dir, stub, log }
  }

  fn cmd(&self, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd.arg("check");
    cmd.args(args);
    cmd.env("FRAKTORY_REMOTE_CHECK", &self.stub);
    cmd.env("LOG_FILE", &self.log);
    cmd.env_remove("CI");
    cmd.env_remove("HQRC_LOCAL");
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
fn delegates_to_remote_check_and_forwards_args_and_exit_code() {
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
fn hqrc_local_never_invokes_remote_check() {
  let box_ = Sandbox::new("hqrc-local");
  let mut cmd = box_.cmd(&["--unknown"]);
  cmd.env("HQRC_LOCAL", "1");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(2));
  assert!(box_.read_log().is_empty(), "remote-check must not be called when HQRC_LOCAL=1");
}

#[test]
fn ci_never_invokes_remote_check() {
  let box_ = Sandbox::new("ci");
  let mut cmd = box_.cmd(&["--unknown"]);
  cmd.env("CI", "true");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(2));
  assert!(box_.read_log().is_empty(), "remote-check must not be called in CI");
}
