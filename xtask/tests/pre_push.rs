//! Integration tests for `.githooks/pre-push` installed via `scripts/install-hooks.sh`.

use std::{
  env, fs,
  path::{Path, PathBuf},
  process::{Command, Output},
  sync::atomic::{AtomicUsize, Ordering},
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct Fixture {
  dir: PathBuf,
  remote: PathBuf,
  clone: PathBuf,
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

fn repo_root() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root").to_path_buf()
}

fn git_cmd() -> Command {
  let mut cmd = Command::new("git");
  cmd
    .env("GIT_CONFIG_GLOBAL", "/dev/null")
    .env("GIT_CONFIG_NOSYSTEM", "1")
    .env_remove("GIT_DIR")
    .env_remove("GIT_WORK_TREE")
    .env_remove("GIT_INDEX_FILE")
    .env_remove("GIT_COMMON_DIR");
  cmd
}

fn combined_output(output: &Output) -> String {
  format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

fn run_ok(cmd: &mut Command, context: &str) {
  let output = cmd.output().unwrap_or_else(|err| panic!("{context}: failed to spawn: {err}"));
  assert!(output.status.success(), "{context}: exit={:?}\n{}", output.status.code(), combined_output(&output));
}

impl Fixture {
  fn new(name: &str) -> Self {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("xtask-pre-push-{}-{id}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");

    let fixture = Self { remote: dir.join("remote.git"), clone: dir.join("clone"), dir };

    run_ok(git_cmd().args(["init", "-q", "--bare", "-b", "main"]).arg(&fixture.remote), "git init --bare");
    run_ok(git_cmd().args(["clone", "-q"]).arg(&fixture.remote).arg(&fixture.clone), "git clone");
    run_ok(
      git_cmd().args(["config", "user.email", "test@example.com"]).current_dir(&fixture.clone),
      "git config user.email",
    );
    run_ok(git_cmd().args(["config", "user.name", "test"]).current_dir(&fixture.clone), "git config user.name");
    run_ok(
      git_cmd()
        .args(["-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", "base"])
        .current_dir(&fixture.clone),
      "initial commit",
    );
    run_ok(git_cmd().args(["push", "-q", "origin", "main"]).current_dir(&fixture.clone), "initial push");

    let mut install = Command::new(repo_root().join("scripts/install-hooks.sh"));
    install
      .current_dir(&fixture.clone)
      .env("GIT_CONFIG_GLOBAL", "/dev/null")
      .env("GIT_CONFIG_NOSYSTEM", "1")
      .env_remove("GIT_DIR")
      .env_remove("GIT_WORK_TREE")
      .env_remove("GIT_INDEX_FILE")
      .env_remove("GIT_COMMON_DIR");
    run_ok(&mut install, "install-hooks.sh");

    fixture
  }

  fn remote_main(&self) -> Option<String> {
    let output = git_cmd()
      .arg("--git-dir")
      .arg(&self.remote)
      .args(["rev-parse", "--verify", "-q", "refs/heads/main"])
      .output()
      .expect("git rev-parse remote main");
    if output.status.success() {
      Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    } else {
      None
    }
  }

  fn commit_empty(&self, dir: &Path, message: &str) {
    run_ok(
      git_cmd().args(["-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", message]).current_dir(dir),
      message,
    );
  }

  fn push_in(&self, dir: &Path, args: &[&str], allow_main: bool) -> Output {
    let mut cmd = git_cmd();
    cmd.arg("push").args(args).current_dir(dir);
    if allow_main {
      cmd.env("FRAKTORY_ALLOW_PUSH_TO_MAIN", "1");
    } else {
      cmd.env_remove("FRAKTORY_ALLOW_PUSH_TO_MAIN");
    }
    cmd.output().expect("git push runs")
  }

  fn assert_blocked(&self, dir: &Path, label: &str, args: &[&str]) {
    self.commit_empty(dir, label);
    let before = self.remote_main().expect("remote refs/heads/main exists before push");
    let output = self.push_in(dir, args, false);
    let combined = combined_output(&output);
    assert!(!output.status.success(), "{label}: expected non-zero exit, got 0\n{combined}");
    assert!(combined.contains("pre-push:"), "{label}: expected output to contain `pre-push:`\n{combined}");
    assert_eq!(
      self.remote_main().as_deref(),
      Some(before.as_str()),
      "{label}: remote refs/heads/main changed despite block"
    );
  }

  fn assert_allowed(&self, dir: &Path, label: &str, args: &[&str], allow_main: bool) {
    self.commit_empty(dir, label);
    let output = self.push_in(dir, args, allow_main);
    assert!(
      output.status.success(),
      "{label}: expected exit 0, got {:?}\n{}",
      output.status.code(),
      combined_output(&output)
    );
  }
}

#[test]
fn blocks_push_origin_main() {
  let fx = Fixture::new("push-origin-main");
  fx.assert_blocked(&fx.clone, "git push origin main", &["origin", "main"]);
}

#[test]
fn blocks_push_origin_head_to_main() {
  let fx = Fixture::new("push-head-main");
  fx.assert_blocked(&fx.clone, "git push origin HEAD:main", &["origin", "HEAD:main"]);
}

#[test]
fn blocks_force_push_origin_main() {
  let fx = Fixture::new("force-push-main");
  fx.assert_blocked(&fx.clone, "git push --force origin main", &["--force", "origin", "main"]);
}

#[test]
fn blocks_plus_refspec_push_to_main() {
  let fx = Fixture::new("plus-head-main");
  fx.assert_blocked(&fx.clone, "git push origin +HEAD:main", &["origin", "+HEAD:main"]);
}

#[test]
fn blocks_deleting_remote_main() {
  let fx = Fixture::new("delete-main");
  fx.assert_blocked(&fx.clone, "git push origin :main", &["origin", ":main"]);
}

#[test]
fn blocks_push_all_origin() {
  let fx = Fixture::new("push-all");
  fx.assert_blocked(&fx.clone, "git push --all origin", &["--all", "origin"]);
}

#[test]
fn blocks_push_when_upstream_is_main() {
  let fx = Fixture::new("push-upstream-main");
  fx.assert_blocked(&fx.clone, "git push (upstream is main)", &[]);
}

#[test]
fn blocks_dry_run_push_to_main() {
  let fx = Fixture::new("push-dry-run");
  fx.assert_blocked(&fx.clone, "git push --dry-run origin main", &["--dry-run", "origin", "main"]);
}

#[test]
fn allows_push_to_work_branch() {
  let fx = Fixture::new("allow-work");
  fx.assert_allowed(&fx.clone, "git push origin HEAD:work", &["origin", "HEAD:work"], false);
}

#[test]
fn allows_push_to_main_prefix_branch() {
  let fx = Fixture::new("allow-main-foo");
  fx.assert_allowed(&fx.clone, "git push origin HEAD:main-foo", &["origin", "HEAD:main-foo"], false);
}

#[test]
fn allows_push_to_nested_main_branch() {
  let fx = Fixture::new("allow-feature-main");
  fx.assert_allowed(&fx.clone, "git push origin HEAD:feature/main", &["origin", "HEAD:feature/main"], false);
}

#[test]
fn allows_push_tag() {
  let fx = Fixture::new("allow-tag");
  run_ok(git_cmd().args(["tag", "v0"]).current_dir(&fx.clone), "git tag v0");
  fx.assert_allowed(&fx.clone, "git push origin v0", &["origin", "v0"], false);
}

#[test]
fn allows_deleting_non_main_branch() {
  let fx = Fixture::new("allow-delete-work");
  fx.assert_allowed(&fx.clone, "setup HEAD:work", &["origin", "HEAD:work"], false);
  fx.assert_allowed(&fx.clone, "git push origin :work", &["origin", ":work"], false);
}

#[test]
fn blocks_push_to_main_from_worktree_without_githooks() {
  let fx = Fixture::new("worktree-no-githooks");
  let other = fx.dir.join("other");
  run_ok(
    git_cmd().args(["worktree", "add", "-q"]).arg(&other).args(["-b", "other", "HEAD"]).current_dir(&fx.clone),
    "git worktree add",
  );
  fx.assert_blocked(&other, "worktree without .githooks: git push origin HEAD:main", &["origin", "HEAD:main"]);
}

#[test]
fn allows_push_to_main_with_override_env() {
  let fx = Fixture::new("allow-override");
  fx.assert_allowed(&fx.clone, "FRAKTORY_ALLOW_PUSH_TO_MAIN=1 git push origin main", &["origin", "main"], true);
}
