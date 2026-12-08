//! Integration tests verifying how `scripts/takt/gate.sh` selects the base ref across TAKT clone shapes.
//!
//! Each test builds a temporary git repository and clones it the same way TAKT does, then runs `gate.sh qnt-mutants`.
//! A `.qnt` committed before the chosen base stays outside the diff (`SKIPPED`), whereas a `.qnt` added in the task
//! enters the diff and fails because the temporary repository defines no `mutate-model` task (`FAIL`).
//!
//! All tests are marked `#[ignore = "requires mise"]` because `gate.sh` invokes `mise`, which is not installed in the
//! Spark check container. Run them via `scripts/takt/test-gate-base.sh` (`cargo test -p xtask --test gate_base -- --ignored`).

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
  sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex,
  },
};

const GOAL_BRANCH: &str = "takt/20261204T1119-goal-766770eb";
// Task branch names can also contain `-goal-`; ensure they are not mistaken for goal branches.
const TASK_BRANCH: &str = "takt/20261204T1120-track-goal-progress";
const GATE_SCRIPT_ENV: &str = "FRAKTORY_GATE_SCRIPT";

static COUNTER: AtomicUsize = AtomicUsize::new(0);
// `gate.sh` builds and execs the shared `xtask` binary and calls `mise trust` against shared mise state.
static GATE_LOCK: Mutex<()> = Mutex::new(());

struct Fixture {
  repo_root: PathBuf,
  work: PathBuf,
  src: PathBuf,
}

impl Drop for Fixture {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.work);
  }
}

impl Fixture {
  fn new(name: &str) -> Self {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let work = env::temp_dir().join(format!("xtask-gate-base-{}-{seq}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    let src = work.join("src");
    fs::create_dir_all(&src).unwrap();

    let gate_script = resolve_gate_script(&repo_root);
    let fixture = Self { repo_root, work, src };

    git(&fixture.work, &["init", fixture.src.to_str().unwrap()]);
    write_file(&fixture.src, "mise.toml", "[tasks.noop]\nrun = \"true\"\n");
    write_file(&fixture.src, ".gitignore", ".takt/\n");
    write_file(&fixture.src, "models/main.qnt", "module m {}\n");

    let dest_gate = fixture.src.join("scripts/takt/gate.sh");
    fs::create_dir_all(dest_gate.parent().unwrap()).unwrap();
    fs::copy(&gate_script, &dest_gate).unwrap();
    fs::set_permissions(&dest_gate, fs::Permissions::from_mode(0o755)).unwrap();

    git(&fixture.src, &["add", "-A"]);
    git_commit(&fixture.src, "main");
    git(&fixture.src, &["switch", "-c", GOAL_BRANCH]);
    write_file(&fixture.src, "models/goal.qnt", "module g {}\n");
    git(&fixture.src, &["add", "-A"]);
    git_commit(&fixture.src, "goal");
    git(&fixture.src, &["switch", "main"]);

    fixture
  }

  /// Clones `src` with `--branch` and removes `origin`, matching TAKT's `src/infra/task/clone.ts`.
  fn clone_from_branch(&self, name: &str, branch: &str) -> PathBuf {
    let dir = self.work.join(name);
    git(&self.work, &["clone", "--no-local", "--branch", branch, self.src.to_str().unwrap(), dir.to_str().unwrap()]);
    git(&dir, &["remote", "remove", "origin"]);
    git(&dir, &["checkout", "-b", TASK_BRANCH]);
    dir
  }

  /// Clones `src`, fetches `branch` into `refs/takt/base/<branch>`, resets to it, and removes `origin`.
  fn clone_with_fetched_base(&self, name: &str, branch: &str) -> PathBuf {
    let dir = self.work.join(name);
    let refspec = format!("refs/heads/{branch}:refs/takt/base/{branch}");
    let base_ref = format!("refs/takt/base/{branch}");
    git(&self.work, &["clone", "--no-local", self.src.to_str().unwrap(), dir.to_str().unwrap()]);
    git(&dir, &["fetch", "--force", "--no-write-fetch-head", self.src.to_str().unwrap(), &refspec]);
    git(&dir, &["reset", "--hard", &base_ref]);
    git(&dir, &["remote", "remove", "origin"]);
    git(&dir, &["checkout", "-b", TASK_BRANCH]);
    dir
  }

  fn run_qnt_mutants(&self, clone_dir: &Path) -> Output {
    let _guard = GATE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    Command::new(clone_dir.join("scripts/takt/gate.sh"))
      .arg("qnt-mutants")
      .current_dir(&self.work)
      .env("FRAKTORY_TOOLS_WORKSPACE", &self.repo_root)
      .output()
      .unwrap()
  }
}

fn resolve_gate_script(repo_root: &Path) -> PathBuf {
  match env::var_os(GATE_SCRIPT_ENV) {
    | Some(value) if !value.is_empty() => {
      let path = PathBuf::from(value);
      if path.is_absolute() {
        path
      } else {
        repo_root.join(path)
      }
    },
    | _ => repo_root.join("scripts/takt/gate.sh"),
  }
}

fn git(dir: &Path, args: &[&str]) {
  let output = Command::new("git")
    .args(["-c", "init.defaultBranch=main", "-c", "advice.detachedHead=false"])
    .args(args)
    .current_dir(dir)
    .output()
    .unwrap();
  assert!(
    output.status.success(),
    "git {args:?} failed in {}\nstdout: {}\nstderr: {}",
    dir.display(),
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  );
}

fn git_commit(dir: &Path, message: &str) {
  git(
    dir,
    &[
      "-c",
      "commit.gpgsign=false",
      "-c",
      "user.email=test@example.com",
      "-c",
      "user.name=test",
      "commit",
      "-m",
      message,
    ],
  );
}

fn write_file(dir: &Path, rel: &str, content: &str) {
  let path = dir.join(rel);
  fs::create_dir_all(path.parent().unwrap()).unwrap();
  fs::write(path, content).unwrap();
}

fn add_task_qnt(dir: &Path) {
  write_file(dir, "models/task.qnt", "module t {}\n");
}

fn assert_outcome(output: &Output, expected: &str) {
  let stdout = String::from_utf8_lossy(&output.stdout);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert_eq!(
    output.status.code(),
    Some(0),
    "expected rc=0 (status={}), stdout={stdout:?}, stderr={stderr:?}",
    output.status
  );
  assert_eq!(stdout, expected, "unexpected outcome, stderr={stderr:?}");
}

#[test]
#[ignore = "requires mise"]
fn goal_branch_without_changes_is_skipped() {
  let fixture = Fixture::new("goal-skipped");
  let dir = fixture.clone_from_branch("goal", GOAL_BRANCH);
  assert_outcome(&fixture.run_qnt_mutants(&dir), "SKIPPED");
}

#[test]
#[ignore = "requires mise"]
fn goal_branch_with_added_qnt_fails() {
  let fixture = Fixture::new("goal-fail");
  let dir = fixture.clone_from_branch("goal", GOAL_BRANCH);
  add_task_qnt(&dir);
  assert_outcome(&fixture.run_qnt_mutants(&dir), "FAIL");
}

#[test]
#[ignore = "requires mise"]
fn fetched_base_without_changes_is_skipped() {
  let fixture = Fixture::new("fetched-skipped");
  let dir = fixture.clone_with_fetched_base("goal-fetched", GOAL_BRANCH);
  assert_outcome(&fixture.run_qnt_mutants(&dir), "SKIPPED");
}

#[test]
#[ignore = "requires mise"]
fn fetched_base_with_added_qnt_fails() {
  let fixture = Fixture::new("fetched-fail");
  let dir = fixture.clone_with_fetched_base("goal-fetched", GOAL_BRANCH);
  add_task_qnt(&dir);
  assert_outcome(&fixture.run_qnt_mutants(&dir), "FAIL");
}

#[test]
#[ignore = "requires mise"]
fn main_base_without_changes_is_skipped() {
  let fixture = Fixture::new("main-skipped");
  let dir = fixture.clone_from_branch("main", "main");
  assert_outcome(&fixture.run_qnt_mutants(&dir), "SKIPPED");
}

#[test]
#[ignore = "requires mise"]
fn main_base_with_added_qnt_fails() {
  let fixture = Fixture::new("main-fail");
  let dir = fixture.clone_from_branch("main", "main");
  add_task_qnt(&dir);
  assert_outcome(&fixture.run_qnt_mutants(&dir), "FAIL");
}

#[test]
#[ignore = "requires mise"]
fn origin_main_prefix_ref_is_not_mistaken_for_origin_main() {
  let fixture = Fixture::new("main-prefix");
  let dir = fixture.clone_from_branch("main-prefix", GOAL_BRANCH);
  add_task_qnt(&dir);
  git(&dir, &["add", "-A"]);
  git_commit(&dir, "task");
  git(&dir, &["update-ref", "refs/remotes/origin/main/topic", "HEAD"]);
  assert_outcome(&fixture.run_qnt_mutants(&dir), "FAIL");
}

#[test]
#[ignore = "requires mise"]
fn two_goal_branches_stop_as_ambiguous() {
  let fixture = Fixture::new("two-goals");
  let dir = fixture.clone_from_branch("two-goals", GOAL_BRANCH);
  git(&dir, &["branch", "takt/20261204T1200-goal-00000000", "HEAD"]);
  let output = fixture.run_qnt_mutants(&dir);
  let stdout = String::from_utf8_lossy(&output.stdout);
  let stderr = String::from_utf8_lossy(&output.stderr);
  assert_eq!(output.status.code(), Some(1), "expected rc=1, stdout={stdout:?}, stderr={stderr:?}");
  assert!(stdout.is_empty(), "expected empty stdout, got {stdout:?}");
  assert!(stderr.contains("候補が複数"), "expected ambiguous base error in stderr, got {stderr:?}");
}
