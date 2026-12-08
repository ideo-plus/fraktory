//! Integration tests for `scripts/mutate-model-changes.sh`.
//!
//! Each test creates an isolated temporary git repository with a base commit, applies one change
//! (a file edit, an empty commit, or a `git mv`), runs `scripts/mutate-model-changes.sh`, and
//! verifies exit code 0 and the exact `true` or `false` decision on stdout.

use std::{
  env,
  fs::{self, OpenOptions},
  io::Write,
  path::{Path, PathBuf},
  process::{Command, Output},
  sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex, PoisonError,
  },
};

static NEXT_REPO_ID: AtomicUsize = AtomicUsize::new(0);
// `scripts/mutate-model-changes.sh` rebuilds and execs `$repo_root/target/debug/xtask`,
// so concurrent invocations can race on binary replacement (`ENOENT`).
static SCRIPT_LOCK: Mutex<()> = Mutex::new(());

const BASE_FILES: &[&str] = &[
  "docs/testing.md",
  "README.md",
  "models/attractor/value_rules.qnt",
  "models/attractor/value_rules.mutants.json",
  "scripts/mutate-model-changes.sh",
  "scripts/verify-lean.sh",
  "crates/fraktory-domain/tests/value_rules_mbt.rs",
  "crates/fraktory-domain/tests/shape.rs",
  "crates/fraktory-domain/src/attractor.rs",
  "crates/fraktory-domain/src/attractor/timeout.rs",
  "crates/fraktory-domain/src/lib.rs",
  "crates/fraktory-tool-decision/tests/gate_mbt.rs",
  "crates/fraktory-tool-decision/src/gate.rs",
  "crates/fraktory-tool-decision/src/gate/decide.rs",
  "crates/fraktory-tool-decision/src/merge_pr.rs",
  "crates/fraktory-tool-decision/src/mutate_model.rs",
  "crates/fraktory-tool-decision/src/mutate_model/judge.rs",
  "crates/fraktory-tool-decision/src/mutate_model/changes/decide.rs",
  "crates/fraktory-tool-decision/tests/mutate_model_mbt.rs",
  "crates/quint-lean/src/json.rs",
  "xtask/src/mutate_model.rs",
  "xtask/src/mutate_model/changes.rs",
  "xtask/src/quint_lean.rs",
  "xtask/src/main.rs",
  "xtask/src/merge_pr.rs",
  ".github/workflows/ci.yml",
  ".github/workflows/main-pr-ci.yml",
  ".github/actions/quint-evaluator/action.yml",
  "mise.toml",
];

fn repo_root() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root").to_path_buf()
}

struct TempDir {
  path: PathBuf,
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.path);
  }
}

impl TempDir {
  fn new() -> Self {
    let id = NEXT_REPO_ID.fetch_add(1, Ordering::Relaxed);
    let path = env::temp_dir().join(format!("xtask-mutate-model-changes-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("create temporary repository directory");
    Self { path }
  }
}

struct TempRepo {
  dir: TempDir,
  base: String,
}

impl TempRepo {
  fn new() -> Self {
    let dir = TempDir::new();
    git(&dir.path, &["init", "-q", "-b", "main"]);
    git(&dir.path, &["config", "user.email", "test@example.com"]);
    git(&dir.path, &["config", "user.name", "test"]);
    for rel in BASE_FILES {
      let file = dir.path.join(rel);
      if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).expect("create parent directory");
      }
      fs::write(&file, "base\n").expect("write base file");
    }
    git(&dir.path, &["add", "-A"]);
    git(&dir.path, &["-c", "commit.gpgsign=false", "commit", "-q", "-m", "base"]);
    let base = git_stdout(&dir.path, &["rev-parse", "HEAD"]);
    Self { dir, base }
  }

  fn commit_changes(&self, message: &str, files: &[&str]) {
    for rel in files {
      let file = self.dir.path.join(rel);
      if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).expect("create parent directory");
      }
      let mut handle = OpenOptions::new().create(true).append(true).open(&file).expect("open target file");
      handle.write_all(b"changed\n").expect("append change");
    }
    git(&self.dir.path, &["add", "-A"]);
    git(&self.dir.path, &["-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", message]);
  }

  fn git_mv_and_commit(&self, from: &str, to: &str, message: &str) {
    git(&self.dir.path, &["mv", from, to]);
    git(&self.dir.path, &["-c", "commit.gpgsign=false", "commit", "-q", "-m", message]);
  }

  fn run_script(&self, event: &str, base: &str) -> Output {
    let _guard = SCRIPT_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    Command::new("bash")
      .arg(repo_root().join("scripts/mutate-model-changes.sh"))
      .args([event, base])
      .current_dir(&self.dir.path)
      .output()
      .expect("run scripts/mutate-model-changes.sh")
  }

  fn assert_decision(&self, want: bool, event: &str, base: &str) {
    let output = self.run_script(event, base);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
      output.status.code(),
      Some(0),
      "expected exit code 0 for event={event} base={base}\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
    let expected = format!("{want}\n");
    assert_eq!(
      stdout.as_ref(),
      expected,
      "unexpected decision for event={event} base={base}\nstdout:\n{stdout}\nstderr:\n{stderr}"
    );
  }
}

fn git(dir: &Path, args: &[&str]) {
  let output = Command::new("git").args(args).current_dir(dir).output().expect("run git");
  assert!(
    output.status.success(),
    "git {:?} failed (status {:?})\nstdout:\n{}\nstderr:\n{}",
    args,
    output.status.code(),
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  );
}

fn git_stdout(dir: &Path, args: &[&str]) -> String {
  let output = Command::new("git").args(args).current_dir(dir).output().expect("run git");
  assert!(
    output.status.success(),
    "git {:?} failed (status {:?})\nstderr:\n{}",
    args,
    output.status.code(),
    String::from_utf8_lossy(&output.stderr)
  );
  String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn assert_case(want: bool, event: &str, label: &str, files: &[&str]) {
  let repo = TempRepo::new();
  repo.commit_changes(label, files);
  repo.assert_decision(want, event, &repo.base);
}

#[test]
fn pull_request_docs_only_skips() {
  assert_case(false, "pull_request", "docs only", &["docs/testing.md", "README.md"]);
}

#[test]
fn pull_request_unrelated_rust_and_lean_tools_skips() {
  assert_case(
    false,
    "pull_request",
    "unrelated rust and lean tools",
    &[
      "crates/fraktory-domain/src/lib.rs",
      "crates/fraktory-domain/tests/shape.rs",
      "scripts/verify-lean.sh",
      ".github/workflows/main-pr-ci.yml",
      "crates/fraktory-tool-decision/src/merge_pr.rs",
      "xtask/src/merge_pr.rs",
      "crates/fraktory-tool-decision/tests/mutate_model_mbt.rs",
    ],
  );
}

#[test]
fn pull_request_no_changes_skips() {
  assert_case(false, "pull_request", "no changes", &[]);
}

#[test]
fn pull_request_models_qnt_runs() {
  assert_case(true, "pull_request", "models qnt edit", &["models/attractor/value_rules.qnt"]);
}

#[test]
fn pull_request_new_qnt_runs() {
  assert_case(true, "pull_request", "new qnt", &["models/attractor/new_rules.qnt"]);
}

#[test]
fn pull_request_mutant_definition_runs() {
  assert_case(true, "pull_request", "mutant definition", &["models/attractor/value_rules.mutants.json"]);
}

#[test]
fn pull_request_mutant_definition_outside_models_runs() {
  assert_case(true, "pull_request", "mutant definition outside models", &["other/extra.mutants.json"]);
}

#[test]
fn pull_request_mutate_model_decision_module_runs() {
  assert_case(
    true,
    "pull_request",
    "mutate model decision module",
    &["crates/fraktory-tool-decision/src/mutate_model.rs"],
  );
}

#[test]
fn pull_request_mutate_model_judge_runs() {
  assert_case(true, "pull_request", "mutate model judge", &["crates/fraktory-tool-decision/src/mutate_model/judge.rs"]);
}

#[test]
fn pull_request_mutate_model_changes_decide_runs() {
  assert_case(
    true,
    "pull_request",
    "mutate model changes decide",
    &["crates/fraktory-tool-decision/src/mutate_model/changes/decide.rs"],
  );
}

#[test]
fn pull_request_xtask_mutate_model_runs() {
  assert_case(true, "pull_request", "xtask mutate model", &["xtask/src/mutate_model.rs"]);
}

#[test]
fn pull_request_xtask_mutate_model_changes_runs() {
  assert_case(true, "pull_request", "xtask mutate model changes", &["xtask/src/mutate_model/changes.rs"]);
}

#[test]
fn pull_request_xtask_quint_lean_root_resolution_runs() {
  assert_case(true, "pull_request", "xtask quint lean", &["xtask/src/quint_lean.rs"]);
}

#[test]
fn pull_request_xtask_main_dispatch_runs() {
  assert_case(true, "pull_request", "xtask main", &["xtask/src/main.rs"]);
}

#[test]
fn pull_request_quint_lean_json_runs() {
  assert_case(true, "pull_request", "quint lean json", &["crates/quint-lean/src/json.rs"]);
}

#[test]
fn pull_request_mutate_model_changes_script_runs() {
  assert_case(true, "pull_request", "mutate model changes script", &["scripts/mutate-model-changes.sh"]);
}

#[test]
fn pull_request_value_rules_mbt_driver_runs() {
  assert_case(true, "pull_request", "value rules mbt driver", &["crates/fraktory-domain/tests/value_rules_mbt.rs"]);
}

#[test]
fn pull_request_attractor_module_runs() {
  assert_case(true, "pull_request", "attractor module", &["crates/fraktory-domain/src/attractor.rs"]);
}

#[test]
fn pull_request_attractor_value_object_runs() {
  assert_case(true, "pull_request", "attractor value object", &["crates/fraktory-domain/src/attractor/timeout.rs"]);
}

#[test]
fn pull_request_gate_mbt_driver_runs() {
  assert_case(true, "pull_request", "gate mbt driver", &["crates/fraktory-tool-decision/tests/gate_mbt.rs"]);
}

#[test]
fn pull_request_gate_module_runs() {
  assert_case(true, "pull_request", "gate module", &["crates/fraktory-tool-decision/src/gate.rs"]);
}

#[test]
fn pull_request_gate_decide_runs() {
  assert_case(true, "pull_request", "gate decide", &["crates/fraktory-tool-decision/src/gate/decide.rs"]);
}

#[test]
fn pull_request_ci_workflow_runs() {
  assert_case(true, "pull_request", "ci.yml", &[".github/workflows/ci.yml"]);
}

#[test]
fn pull_request_quint_evaluator_action_runs() {
  assert_case(true, "pull_request", "quint evaluator action", &[".github/actions/quint-evaluator/action.yml"]);
}

#[test]
fn pull_request_mise_toml_runs() {
  assert_case(true, "pull_request", "mise.toml", &["mise.toml"]);
}

#[test]
fn merge_group_models_runs() {
  assert_case(true, "merge_group", "merge_group models", &["models/attractor/value_rules.qnt"]);
}

#[test]
fn merge_group_docs_only_skips() {
  assert_case(false, "merge_group", "merge_group docs only", &["docs/testing.md"]);
}

#[test]
fn push_docs_only_runs() {
  assert_case(true, "push", "push docs only", &["docs/testing.md"]);
}

#[test]
fn workflow_dispatch_docs_only_runs() {
  assert_case(true, "workflow_dispatch", "workflow_dispatch docs only", &["docs/testing.md"]);
}

#[test]
fn schedule_docs_only_runs() {
  assert_case(true, "schedule", "schedule docs only", &["docs/testing.md"]);
}

#[test]
fn pull_request_git_mv_out_of_models_runs() {
  let repo = TempRepo::new();
  repo.git_mv_and_commit("models/attractor/value_rules.qnt", "docs/value_rules.qnt", "move out of models");
  repo.assert_decision(true, "pull_request", &repo.base);
}

#[test]
fn pull_request_empty_base_runs() {
  let repo = TempRepo::new();
  repo.commit_changes("pull_request without base", &["docs/testing.md"]);
  repo.assert_decision(true, "pull_request", "");
}

#[test]
fn pull_request_zero_base_runs() {
  let repo = TempRepo::new();
  repo.commit_changes("pull_request with zero base", &["docs/testing.md"]);
  repo.assert_decision(true, "pull_request", "0000000000000000000000000000000000000000");
}
