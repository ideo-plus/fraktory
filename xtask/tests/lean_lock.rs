//! Integration tests of `xtask lean-lock`, the `flock(2)` lock that keeps Lean extraction and builds to one at a time.

use std::{
  env, fs,
  io::{BufRead, BufReader},
  path::{Path, PathBuf},
  process::{Child, Command, Output, Stdio},
  sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc,
  },
  thread,
  time::Duration,
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Sandbox {
  dir: PathBuf,
}

impl Drop for Sandbox {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

impl Sandbox {
  fn new(name: &str) -> Self {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("xtask-lean-lock-{}-{id}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create sandbox");
    Self { dir }
  }

  fn cmd(&self, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd
      .arg("lean-lock")
      .args(args)
      .current_dir(&self.dir)
      .env("HOME", self.dir.join("home"))
      .env_remove("FRAKTORY_LEAN_LOCK_FILE")
      .env_remove("FRAKTORY_LEAN_LOCK_HELD")
      .env_remove("GITHUB_ACTIONS")
      .stdout(Stdio::piped())
      .stderr(Stdio::piped());
    cmd
  }
}

const REPORT_HELD: &str = "printf '%s' \"$FRAKTORY_LEAN_LOCK_HELD\" > held.txt; exit 7";

fn combined(output: &Output) -> String {
  format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

/// Waits until the child reports on stderr that it is waiting for the lock, so the test releases the lock only after
/// the child has met it.
fn wait_until_blocked(child: &mut Child) {
  let stderr = child.stderr.take().expect("stderr is piped");
  let (sender, receiver) = mpsc::channel();
  thread::spawn(move || {
    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
      let _ = sender.send(line);
    }
  });
  loop {
    let line = receiver.recv_timeout(Duration::from_secs(30)).expect("the child reports that it waits for the lock");
    if line.contains("Lean のロック") {
      return;
    }
  }
}

fn hold(path: &Path) -> fs::File {
  fs::create_dir_all(path.parent().expect("lock dir")).expect("create lock dir");
  let file = fs::File::create(path).expect("create lock file");
  file.lock().expect("hold the lock");
  file
}

#[test]
fn runs_the_command_under_the_default_lock_and_forwards_its_exit_code() {
  let sandbox = Sandbox::new("default");
  let out = sandbox.cmd(&["sh", "-c", REPORT_HELD]).output().expect("xtask runs");
  assert_eq!(out.status.code(), Some(7), "{}", combined(&out));
  assert!(sandbox.dir.join("home/.cache/lean/lean.lock").is_file(), "the default lock file is created");
  assert_eq!(fs::read_to_string(sandbox.dir.join("held.txt")).expect("held.txt"), "1");
}

#[test]
fn the_lock_file_can_be_moved_and_its_directories_are_created() {
  let sandbox = Sandbox::new("override");
  let lock = sandbox.dir.join("a/b/custom.lock");
  let mut cmd = sandbox.cmd(&["sh", "-c", "exit 0"]);
  cmd.env("FRAKTORY_LEAN_LOCK_FILE", &lock);
  let out = cmd.output().expect("xtask runs");
  assert!(out.status.success(), "{}", combined(&out));
  assert!(lock.is_file(), "the lock file is created at FRAKTORY_LEAN_LOCK_FILE");
  assert!(!sandbox.dir.join("home/.cache/lean/lean.lock").exists(), "the default path is not used");
}

#[test]
fn waits_while_another_process_holds_the_lock() {
  let sandbox = Sandbox::new("wait");
  let lock = sandbox.dir.join("lean.lock");
  let holder = hold(&lock);
  let mut cmd = sandbox.cmd(&["sh", "-c", "touch ran.txt"]);
  cmd.env("FRAKTORY_LEAN_LOCK_FILE", &lock);
  let mut child = cmd.spawn().expect("xtask starts");
  wait_until_blocked(&mut child);
  assert!(child.try_wait().expect("poll").is_none(), "lean-lock must wait while the lock is held");
  assert!(!sandbox.dir.join("ran.txt").exists(), "the command must not run before the lock is free");

  drop(holder);
  let status = child.wait().expect("xtask finishes");
  assert!(status.success(), "lean-lock must succeed once the lock is free");
  assert!(sandbox.dir.join("ran.txt").exists(), "the command runs once the lock is free");
}

#[test]
fn a_child_of_the_holder_and_github_actions_do_not_take_the_lock() {
  let sandbox = Sandbox::new("skip");
  let lock = sandbox.dir.join("lean.lock");
  let _holder = hold(&lock);
  for (name, value) in [("FRAKTORY_LEAN_LOCK_HELD", "1"), ("GITHUB_ACTIONS", "true")] {
    let mut cmd = sandbox.cmd(&["sh", "-c", "exit 0"]);
    cmd.env("FRAKTORY_LEAN_LOCK_FILE", &lock).env(name, value);
    let out = cmd.output().expect("xtask runs");
    assert!(out.status.success(), "{name}={value}: {}", combined(&out));
  }
}

#[test]
fn rejects_a_missing_command() {
  let sandbox = Sandbox::new("usage");
  let out = sandbox.cmd(&[]).output().expect("xtask runs");
  assert_eq!(out.status.code(), Some(2), "{}", combined(&out));
}
