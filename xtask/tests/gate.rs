//! Integration tests of `xtask gate` with `mise` and `cargo` replaced by stubs on `PATH`.
//!
//! Each test makes a git repository whose `main` is the base, changes files in it, and runs the gate there. The stubs
//! exit with the code in `exit-<check>` of the stub directory (0 when the file is absent) and print `out-<check>`.
//! `scripts/takt/test-gate-base.sh` covers how the gate picks the base in the clones that TAKT makes.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
  process::{Command, Output},
};

use fraktory_tool_decision::gate::STDERR_LIMIT;

const MISE: &str = r#"#!/bin/sh
d=$GATE_STUB_DIR
printf 'mise %s\n' "$*" >>"$d/calls"
answer() {
  [ -f "$d/out-$1" ] && cat "$d/out-$1"
  [ -f "$d/exit-$1" ] && exit "$(cat "$d/exit-$1")"
  exit 0
}
case "$1" in
  trust) exit 0 ;;
  exec) shift 2; exec "$@" ;;
  tasks) cat "$d/tasks" 2>/dev/null; exit 0 ;;
  run)
    task=$2
    if [ "$task" = mutants-diff ]; then
      mkdir -p "$4/mutants.out"
      [ -f "$d/missed" ] && cp "$d/missed" "$4/mutants.out/missed.txt"
      cp "$6" "$d/in-diff.patch"
    fi
    answer "$task" ;;
  *) echo "unknown mise call: $*" >&2; exit 1 ;;
esac
"#;

const CARGO: &str = r#"#!/bin/sh
d=$GATE_STUB_DIR
printf 'cargo %s\n' "$*" >>"$d/calls"
[ -f "$d/out-$1" ] && cat "$d/out-$1"
[ -f "$d/exit-$1" ] && exit "$(cat "$d/exit-$1")"
exit 0
"#;

/// A git repository to run the gate in, and the directory of the stubs.
struct Repo {
  base: PathBuf,
  dir: PathBuf,
  stubs: PathBuf,
}

impl Drop for Repo {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.base);
  }
}

impl Repo {
  fn new(name: &str) -> Self {
    let base = env::temp_dir().join(format!("xtask-gate-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let dir = base.join("repo");
    let stubs = base.join("stubs");
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(&stubs).unwrap();
    for (name, body) in [("mise", MISE), ("cargo", CARGO)] {
      let path = stubs.join(name);
      fs::write(&path, body).unwrap();
      fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let repo = Self { base, dir, stubs };
    repo.git(&["-c", "init.defaultBranch=main", "init", "-q"]);
    repo.write(".gitignore", ".takt/\n");
    repo.write("mise.toml", "");
    repo.write("README.md", "base\n");
    repo.git(&["add", "-A"]);
    repo.git(&["-c", "user.email=t@example.com", "-c", "user.name=t", "commit", "-qm", "base"]);
    repo
  }

  fn git(&self, args: &[&str]) {
    let status = Command::new("git").args(args).current_dir(&self.dir).status().unwrap();
    assert!(status.success(), "git {args:?}");
  }

  fn write(&self, path: &str, text: &str) {
    let path = self.dir.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
  }

  /// Makes the stub of the check exit with the code and print the text.
  fn answer(&self, check: &str, code: i32, out: &str) {
    fs::write(self.stubs.join(format!("exit-{check}")), code.to_string()).unwrap();
    fs::write(self.stubs.join(format!("out-{check}")), out).unwrap();
  }

  fn stub_file(&self, name: &str, text: &str) {
    fs::write(self.stubs.join(name), text).unwrap();
  }

  fn gate(&self, args: &[&str]) -> Output {
    let path = format!("{}:{}", self.stubs.display(), env::var("PATH").unwrap());
    Command::new(env!("CARGO_BIN_EXE_xtask"))
      .arg("gate")
      .args(args)
      .current_dir(&self.dir)
      .env("PATH", path)
      .env("GATE_STUB_DIR", &self.stubs)
      .output()
      .unwrap()
  }

  fn log(&self, gate: &str) -> String {
    fs::read_to_string(self.dir.join(format!(".takt/gate-logs/{gate}.log"))).unwrap()
  }

  fn last_failure(&self) -> Option<String> {
    fs::read_to_string(self.dir.join(".takt/gate-logs/last-failure.txt")).ok()
  }

  fn calls(&self) -> String {
    fs::read_to_string(self.stubs.join("calls")).unwrap_or_default()
  }
}

fn stdout(output: &Output) -> &str {
  assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
  std::str::from_utf8(&output.stdout).unwrap()
}

fn stderr(output: &Output) -> String {
  String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn an_unknown_gate_is_a_usage_error_without_an_outcome() {
  let repo = Repo::new("usage");
  for args in [&[][..], &["green"][..]] {
    let output = repo.gate(args);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
  }
  assert!(!repo.dir.join(".takt/gate-logs").exists());
}

#[test]
fn rust_stops_at_the_first_failed_check_and_records_it() {
  let repo = Repo::new("rust-fail");
  repo.answer("clippy", 101, "warning: unused\n");
  let output = repo.gate(&["rust"]);
  assert_eq!(stdout(&output), "FAIL");
  assert!(stderr(&output).starts_with("rust: clippy の指摘がある\n"));
  let log = repo.log("rust");
  assert!(log.contains("$ cargo fmt --all --check\n$ cargo clippy --workspace --all-targets --locked -- -D warnings\n"));
  assert!(log.contains("warning: unused"));
  assert!(!repo.calls().contains("cargo test"));
  let failure = repo.last_failure().unwrap();
  let lines: Vec<&str> = failure.lines().collect();
  assert_eq!(lines[0], "rust");
  assert!(lines[1].ends_with(".takt/gate-logs/rust.log"));
  assert_eq!(lines[2], "clippy の指摘がある");
}

#[test]
fn rust_succeeds_when_every_check_passes() {
  let repo = Repo::new("rust-pass");
  let output = repo.gate(&["rust"]);
  assert_eq!(stdout(&output), "SUCCESS");
  assert!(repo.calls().contains("cargo test --workspace --locked"));
  assert_eq!(repo.last_failure(), None);
}

#[test]
fn quint_is_skipped_without_rust_or_quint_changes() {
  let repo = Repo::new("quint-skip");
  repo.write("docs/a.md", "x\n");
  assert_eq!(stdout(&repo.gate(&["quint"])), "SKIPPED");
  assert!(!repo.calls().contains("verify-model"));
}

#[test]
fn quint_checks_an_untracked_rust_file() {
  let repo = Repo::new("quint-run");
  repo.write("crates/x/src/lib.rs", "\n");
  repo.answer("test-model", 1, "");
  assert_eq!(stdout(&repo.gate(&["quint"])), "FAIL");
  assert!(repo.calls().contains("mise run verify-model\nmise run test-model\n"));
}

#[test]
fn qnt_mutants_needs_the_mutate_model_task() {
  let repo = Repo::new("qnt-mutants");
  repo.write("models/a.qnt", "module a {}\n");
  assert_eq!(stdout(&repo.gate(&["qnt-mutants"])), "FAIL");
  repo.stub_file("tasks", "mutate-model  .qnt の変異\n");
  assert_eq!(stdout(&repo.gate(&["qnt-mutants"])), "SUCCESS");
}

#[test]
fn lean_reads_the_translated_crates_from_verify_lean() {
  let repo = Repo::new("lean");
  repo.write("crates/x/src/lib.rs", "\n");
  let output = repo.gate(&["lean"]);
  assert_eq!(output.status.code(), Some(1));
  assert!(output.stdout.is_empty());
  repo.write("scripts/verify-lean.sh", "  translate crates/y y \"$@\"\n  translate crates/z z \"$@\"\n");
  let output = repo.gate(&["lean"]);
  assert_eq!(stdout(&output), "SKIPPED");
  assert!(stderr(&output).starts_with("lean: Lean の検証対象（crates/y、crates/z と verification/lean）の変更がない\n"));
  repo.write("crates/z/Cargo.toml", "\n");
  assert_eq!(stdout(&repo.gate(&["lean"])), "SUCCESS");
  assert!(repo.calls().contains("mise run verify-lean"));
}

#[test]
fn mutants_counts_a_timeout_with_missed_mutants_as_missed() {
  let repo = Repo::new("mutants");
  repo.write("crates/x/src/lib.rs", "pub fn f() {}\n");
  repo.answer("mutants-diff", 3, "");
  assert_eq!(stdout(&repo.gate(&["mutants"])), "PARTIAL_SUCCESS");
  let patch = fs::read_to_string(repo.stubs.join("in-diff.patch")).unwrap();
  assert!(patch.contains("+pub fn f() {}"));
  repo.stub_file("missed", "crates/x/src/lib.rs:1: replace f\n");
  let output = repo.gate(&["mutants"]);
  assert_eq!(stdout(&output), "FAIL");
  assert!(stderr(&output).contains("テストが見分けられない変異がある"));
  repo.answer("mutants-diff", 7, "");
  assert!(stderr(&repo.gate(&["mutants"])).starts_with("mutants: cargo-mutants が終了コード 7 で終わった\n"));
}

#[test]
fn red_succeeds_only_when_a_failure_points_at_the_change() {
  let repo = Repo::new("red");
  assert_eq!(stdout(&repo.gate(&["red"])), "RETRY");
  repo.write("crates/x/tests/a.rs", "#[test] fn a() { panic!() }\n");
  assert_eq!(stdout(&repo.gate(&["red"])), "RETRY");
  repo.answer("test", 101, "thread 'a' panicked at crates/y/tests/b.rs:1:1:\n");
  assert_eq!(stdout(&repo.gate(&["red"])), "RETRY");
  repo.answer("test", 101, "thread 'a' panicked at crates/x/tests/a.rs:1:18:\n");
  assert_eq!(stdout(&repo.gate(&["red"])), "SUCCESS");
  assert!(repo.calls().contains("cargo test --workspace --locked --no-fail-fast"));
}

#[test]
fn stderr_stays_within_the_limit_for_a_long_log() {
  let repo = Repo::new("long-log");
  let line = "y".repeat(1000);
  let out: String = (0..2000).map(|n| format!("{n} {line}\n")).collect();
  repo.answer("fmt", 1, &out);
  let output = repo.gate(&["rust"]);
  assert_eq!(stdout(&output), "FAIL");
  assert!(output.stderr.len() <= STDERR_LIMIT);
  let shown = stderr(&output);
  let lines: Vec<&str> = shown.lines().collect();
  assert_eq!(lines.len(), 41);
  assert!(lines[1].starts_with("1960 "));
  assert_eq!(lines[40].len(), 300);
}

#[test]
fn the_base_is_the_merge_base_with_main() {
  let repo = Repo::new("base");
  repo.write("models/a.qnt", "module a {}\n");
  repo.git(&["add", "-A"]);
  repo.git(&["-c", "user.email=t@example.com", "-c", "user.name=t", "commit", "-qm", "on main"]);
  repo.git(&["switch", "-qc", "task"]);
  assert_eq!(stdout(&repo.gate(&["qnt-mutants"])), "SKIPPED");
}

#[test]
fn a_fail_whose_marker_cannot_be_written_stops_without_an_outcome() {
  let repo = Repo::new("marker");
  repo.answer("fmt", 1, "");
  fs::create_dir_all(repo.dir.join(".takt/gate-logs/last-failure.txt")).unwrap();
  let output = repo.gate(&["rust"]);
  assert_eq!(output.status.code(), Some(1));
  assert!(output.stdout.is_empty());
}

#[test]
fn a_failing_git_stops_without_an_outcome() {
  let repo = Repo::new("git-fails");
  repo.write("crates/x/src/lib.rs", "\n");
  let real = String::from_utf8(Command::new("sh").args(["-c", "command -v git"]).output().unwrap().stdout).unwrap();
  let git = repo.stubs.join("git");
  let stub = format!(
    "#!/bin/sh\ncase \"$1\" in diff|ls-files) echo 'fatal: simulated' >&2; exit 128 ;; esac\nexec {} \"$@\"\n",
    real.trim()
  );
  fs::write(&git, stub).unwrap();
  fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
  for gate in ["quint", "qnt-mutants", "mutants"] {
    let output = repo.gate(&[gate]);
    assert_eq!(output.status.code(), Some(1), "{gate}: {}", stderr(&output));
    assert!(output.stdout.is_empty(), "{gate}");
  }
}
