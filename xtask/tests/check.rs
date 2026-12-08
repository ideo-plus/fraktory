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
    cmd.env_remove("GITHUB_ACTIONS");
    cmd.env_remove("HQRC_LOCAL");
    cmd.env_remove("FRAKTORY_CHECK_QUEUED");
    cmd.env_remove("FRAKTORY_APALACHE_SLOT");
    cmd.env_remove("FRAKTORY_LEAN_SLOT");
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
fn delegates_phase1_to_remote_check_and_forwards_priority_and_exit_code() {
  let box_ = Sandbox::new("delegate");
  let repo = box_.dir.join("repo");
  fs::create_dir_all(repo.join("xtask")).expect("mkdir xtask");
  fs::write(repo.join("xtask/Cargo.toml"), "[package]\nname = \"xtask\"\n").expect("write xtask/Cargo.toml");
  assert!(Command::new("git")
    .args(["init", "-q", "-b", "main"])
    .current_dir(&repo)
    .status()
    .expect("git init")
    .success());
  assert!(Command::new("git")
    .args(["config", "user.email", "test@example.com"])
    .current_dir(&repo)
    .status()
    .expect("git config email")
    .success());
  assert!(Command::new("git")
    .args(["config", "user.name", "test"])
    .current_dir(&repo)
    .status()
    .expect("git config name")
    .success());
  assert!(Command::new("git")
    .args(["add", "xtask/Cargo.toml"])
    .current_dir(&repo)
    .status()
    .expect("git add")
    .success());
  assert!(Command::new("git")
    .args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", "init"])
    .current_dir(&repo)
    .status()
    .expect("git commit")
    .success());
  let hook = repo.join(".git/hooks/pre-push");
  fs::write(&hook, "#!/bin/sh\n# FRAKTORY_ALLOW_PUSH_TO_MAIN\n# cargo xtask check --pre-push\nexit 0\n")
    .expect("write hook");
  fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).expect("chmod hook");

  let mut cmd = box_.cmd(&["--priority", "bug:#123", "--base", "HEAD"]);
  cmd.current_dir(&repo).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_CONFIG_NOSYSTEM", "1");
  cmd.env("STUB_REMOTE_EXIT", "17");
  let fail_out = run(cmd);
  assert_eq!(fail_out.status.code(), Some(17), "stderr: {}", String::from_utf8_lossy(&fail_out.stderr));
  assert_eq!(box_.read_log(), "remote-check:--priority bug:#123\n");
}

#[test]
fn rejects_unknown_args_even_in_remote_mode() {
  let box_ = Sandbox::new("unknown-remote");
  let out = run(box_.cmd(&["--unknown"]));
  assert_eq!(out.status.code(), Some(2));
  assert!(box_.read_log().is_empty(), "unknown args must fail before invoking remote-check");
}

#[test]
fn hqrc_local_wraps_phase1_in_heavy_queue_and_forwards_priority() {
  let box_ = Sandbox::new("hqrc-local-hq");
  let mut cmd = box_.cmd(&["--priority", "bug:#42", "--phase1"]);
  cmd.env("HQRC_LOCAL", "1");
  let out = run(cmd);
  assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
  let log = box_.read_log();
  assert!(log.starts_with("heavy-queue:run --priority bug:#42 -- "), "unexpected log: {log}");
  assert!(log.ends_with(" check --phase1\n"), "unexpected log: {log}");
  assert!(!log.contains("remote-check:"), "remote-check must not be called when HQRC_LOCAL=1");
}

#[test]
fn missing_remote_check_wraps_phase1_in_heavy_queue() {
  let box_ = Sandbox::new("missing-remote-hq");
  let mut cmd = box_.cmd(&["--phase1"]);
  cmd.env("FRAKTORY_REMOTE_CHECK", "");
  let out = run(cmd);
  assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
  let log = box_.read_log();
  assert!(log.starts_with("heavy-queue:run -- "), "unexpected log: {log}");
  assert!(log.ends_with(" check --phase1\n"), "unexpected log: {log}");
}

#[test]
fn genuine_github_actions_rejects_unknown_args_and_never_invokes_remote_or_heavy_queue() {
  let box_ = Sandbox::new("ci");
  let mut cmd = box_.cmd(&["--unknown"]);
  cmd.env("CI", "true");
  cmd.env("GITHUB_ACTIONS", "true");
  let out = run(cmd);
  assert_eq!(out.status.code(), Some(2));
  assert!(box_.read_log().is_empty(), "remote-check and heavy-queue must not be called in CI");
}
