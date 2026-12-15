//! Integration tests of `xtask check` with `cargo`, `bash`, and `node` replaced by stubs on `PATH`.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

const HOOK: &str = "#!/bin/sh\n# FRAKTORY_ALLOW_PUSH_TO_MAIN\nexit 0\n";

const STUB: &str = r#"#!/bin/sh
name=$(basename "$0")
printf '%s %s\n' "$name" "$*" >> "$LOG_FILE"
if [ "$name $1" = "$FAIL_STEP" ]; then
  exit 17
fi
exit 0
"#;

struct Sandbox {
  dir: PathBuf,
  repo: PathBuf,
  bin: PathBuf,
  log: PathBuf,
}

impl Drop for Sandbox {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

fn write_executable(path: &Path, body: &str) {
  fs::write(path, body).expect("write executable");
  fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod executable");
}

fn git(repo: &Path, args: &[&str]) {
  let status = Command::new("git")
    .args(args)
    .current_dir(repo)
    .env("GIT_CONFIG_GLOBAL", "/dev/null")
    .env("GIT_CONFIG_NOSYSTEM", "1")
    .status()
    .expect("git runs");
  assert!(status.success(), "git {args:?} failed");
}

impl Sandbox {
  fn new(name: &str) -> Self {
    let dir = env::temp_dir().join(format!("xtask-check-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let repo = dir.join("repo");
    let bin = dir.join("bin");
    fs::create_dir_all(repo.join("xtask")).expect("mkdir xtask");
    fs::create_dir_all(repo.join(".githooks")).expect("mkdir .githooks");
    fs::create_dir_all(&bin).expect("mkdir bin");
    fs::write(repo.join("xtask/Cargo.toml"), "[package]\nname = \"xtask\"\n").expect("write xtask/Cargo.toml");
    write_executable(&repo.join(".githooks/pre-push"), HOOK);
    git(&repo, &["init", "-q", "-b", "main"]);
    for stub in ["cargo", "bash", "node"] {
      write_executable(&bin.join(stub), STUB);
    }
    let log = dir.join("calls.log");
    Self { dir, repo, bin, log }
  }

  fn install_hook(&self, body: &str) {
    write_executable(&self.repo.join(".git/hooks/pre-push"), body);
  }

  fn run(&self, args: &[&str], fail_step: &str) -> Output {
    let path = format!("{}:{}", self.bin.display(), env::var("PATH").unwrap_or_default());
    Command::new(env!("CARGO_BIN_EXE_xtask"))
      .arg("check")
      .args(args)
      .current_dir(&self.repo)
      .env("PATH", path)
      .env("LOG_FILE", &self.log)
      .env("FAIL_STEP", fail_step)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .output()
      .expect("xtask runs")
  }

  fn calls(&self) -> String {
    fs::read_to_string(&self.log).unwrap_or_default()
  }
}

fn stderr(output: &Output) -> String {
  String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn runs_the_light_checks_directly_in_order() {
  let sandbox = Sandbox::new("order");
  sandbox.install_hook(HOOK);
  let out = sandbox.run(&[], "");
  assert!(out.status.success(), "stderr: {}", stderr(&out));
  assert_eq!(
    sandbox.calls(),
    "cargo fmt --all --check\n\
     cargo clippy --workspace --all-targets --locked -- -D warnings\n\
     bash scripts/attractor-spec-sections.sh\n\
     node scripts/takt-generate.mjs --check\n"
  );
}

#[test]
fn stops_at_the_first_failing_check_and_forwards_its_exit_code() {
  let sandbox = Sandbox::new("fail");
  sandbox.install_hook(HOOK);
  let out = sandbox.run(&[], "cargo clippy");
  assert_eq!(out.status.code(), Some(17), "stderr: {}", stderr(&out));
  assert!(stderr(&out).contains("検査が失敗した（Clippy）"), "stderr: {}", stderr(&out));
  assert_eq!(
    sandbox.calls(),
    "cargo fmt --all --check\ncargo clippy --workspace --all-targets --locked -- -D warnings\n"
  );
}

#[test]
fn rejects_any_argument_before_running_checks() {
  let sandbox = Sandbox::new("args");
  sandbox.install_hook(HOOK);
  for args in [&["--pre-push"][..], &["--phase1"], &["--all"], &["--base", "main"], &["--priority", "bug:#1"]] {
    let out = sandbox.run(args, "");
    assert_eq!(out.status.code(), Some(2), "{args:?} stderr: {}", stderr(&out));
  }
  assert!(sandbox.calls().is_empty(), "no check may run with rejected arguments");
}

#[test]
fn rejects_a_missing_or_outdated_pre_push_hook() {
  let sandbox = Sandbox::new("hook");
  let missing = sandbox.run(&[], "");
  assert_eq!(missing.status.code(), Some(2), "stderr: {}", stderr(&missing));
  assert!(stderr(&missing).contains("mise run install-hooks"), "stderr: {}", stderr(&missing));

  sandbox.install_hook("#!/bin/sh\n# FRAKTORY_ALLOW_PUSH_TO_MAIN\ncargo xtask check --pre-push\n");
  let outdated = sandbox.run(&[], "");
  assert_eq!(outdated.status.code(), Some(2), "stderr: {}", stderr(&outdated));
  assert!(stderr(&outdated).contains("mise run install-hooks"), "stderr: {}", stderr(&outdated));
  assert!(sandbox.calls().is_empty(), "no check may run without the current hook");
}
