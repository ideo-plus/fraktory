//! Negative control tests for `cargo xtask lean-audit`.
//!
//! Uses a stub `lake` binary on `PATH` so tests run deterministically both locally and in CI jobs without Lean
//! installed. Real `lake env lean` negative controls are additionally verified by `cargo xtask lean-audit --controls`.

use std::{
  env, fs,
  io::{BufRead, BufReader},
  os::unix::fs::PermissionsExt,
  path::PathBuf,
  process::{Command, Output, Stdio},
  sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc,
  },
  thread,
  time::Duration,
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempAuditRepo {
  dir: PathBuf,
}

impl Drop for TempAuditRepo {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

impl TempAuditRepo {
  fn new(name: &str, lake_stdout: &str) -> Self {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("xtask-lean-audit-{}-{id}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("xtask")).expect("mkdir xtask");
    fs::create_dir_all(dir.join("verification/lean")).expect("mkdir verification/lean");
    fs::create_dir_all(dir.join("bin")).expect("mkdir bin");
    fs::write(dir.join("xtask/Cargo.toml"), "[package]\nname = \"xtask\"\n").expect("write xtask/Cargo.toml");

    let out_file = dir.join("lake_out.txt");
    fs::write(&out_file, lake_stdout).expect("write lake_out.txt");
    let lake_stub = dir.join("bin/lake");
    fs::write(&lake_stub, format!("#!/bin/sh\ncat >/dev/null\ncat '{}'\n", out_file.display()))
      .expect("write lake stub");
    fs::set_permissions(&lake_stub, fs::Permissions::from_mode(0o755)).expect("chmod lake");
    Self { dir }
  }

  fn run_ci(&self, args: &[&str]) -> Output {
    let path = format!("{}:{}", self.dir.join("bin").display(), env::var("PATH").unwrap_or_default());
    Command::new(env!("CARGO_BIN_EXE_xtask"))
      .args(args)
      .current_dir(&self.dir)
      .env("PATH", path)
      .env("GITHUB_ACTIONS", "true")
      .output()
      .expect("xtask lean-audit runs")
  }
}

fn combined(output: &Output) -> String {
  format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

#[test]
fn lean_audit_passes_for_standard_and_allowlisted_node_id_axioms() {
  let stdout = "\
THEOREM\tFraktoryVerification.Tooling.Workflow\tgatePassesOnlyWhenAllSucceed\tpropext,Classical.choice,Quot.sound\n\
THEOREM\tFraktoryVerification.Attractor.NodeId\tNodeId.parse_spec\tpropext,fraktory_domain.core.str.Str.as_bytes,fraktory_domain.alloc.string.String.Insts.CoreConvertFromShared0Str.from\n\
AUDIT_END\t2\n";
  let repo = TempAuditRepo::new("clean", stdout);
  let out = repo.run_ci(&["lean-audit"]);
  assert!(out.status.success(), "expected pass:\n{}", combined(&out));
  assert!(combined(&out).contains("2 定理を監査"));
}

#[test]
fn negative_control_lean_audit_rejects_sorry_ax() {
  let stdout = "\
THEOREM\tFraktoryVerification.Tooling.Workflow\tbad_thm\tpropext,sorryAx\n\
AUDIT_END\t1\n";
  let repo = TempAuditRepo::new("sorry", stdout);
  let out = repo.run_ci(&["lean-audit"]);
  assert_eq!(out.status.code(), Some(2), "sorryAx must fail with exit 2:\n{}", combined(&out));
  assert!(combined(&out).contains("sorryAx"), "expected sorryAx diagnostic:\n{}", combined(&out));
}

#[test]
fn negative_control_lean_audit_rejects_hand_written_and_custom_axioms() {
  // 1. Hand-written axiom declaration in a proof module.
  let declared = "\
DECLARED_AXIOM\tFraktoryVerification.Tooling.Workflow\tmyFakeAxiom\n\
THEOREM\tFraktoryVerification.Tooling.Workflow\tuses_fake\tmyFakeAxiom\n\
AUDIT_END\t1\n";
  let repo_decl = TempAuditRepo::new("declared-axiom", declared);
  let out_decl = repo_decl.run_ci(&["lean-audit"]);
  assert_eq!(out_decl.status.code(), Some(2), "declared axiom must fail:\n{}", combined(&out_decl));
  assert!(combined(&out_decl).contains("手書き axiom 宣言"), "stderr:\n{}", combined(&out_decl));

  // 2. Allowlisted NodeId axiom used in a DIFFERENT module must still be rejected.
  let wrong_mod = "\
THEOREM\tFraktoryVerification.Tooling.Workflow\tleaked\tfraktory_domain.core.str.Str.as_bytes\n\
AUDIT_END\t1\n";
  let repo_wrong = TempAuditRepo::new("wrong-module-axiom", wrong_mod);
  let out_wrong = repo_wrong.run_ci(&["lean-audit"]);
  assert_eq!(out_wrong.status.code(), Some(2), "module-mismatched axiom must fail:\n{}", combined(&out_wrong));
  assert!(combined(&out_wrong).contains("ホワイトリスト外の公理"), "stderr:\n{}", combined(&out_wrong));

  // 3. Compiler-trust axioms (Lean.ofReduceBool / Lean.trustCompiler) must be rejected.
  let compiler = "\
THEOREM\tFraktoryVerification.Tooling.Workflow\tnative_dec\tLean.ofReduceBool\n\
AUDIT_END\t1\n";
  let repo_comp = TempAuditRepo::new("compiler-trust", compiler);
  let out_comp = repo_comp.run_ci(&["lean-audit"]);
  assert_eq!(out_comp.status.code(), Some(2), "Lean.ofReduceBool must fail:\n{}", combined(&out_comp));
  assert!(combined(&out_comp).contains("コンパイラ信頼公理"), "stderr:\n{}", combined(&out_comp));

  // 4. Hand-written axiom in root module `FraktoryVerification` or any future non-generated submodule must fail.
  let root_axiom = "\
DECLARED_AXIOM\tFraktoryVerification\trootFakeAxiom\n\
THEOREM\tFraktoryVerification\trootThm\trootFakeAxiom\n\
AUDIT_END\t1\n";
  let repo_root = TempAuditRepo::new("root-module-axiom", root_axiom);
  let out_root = repo_root.run_ci(&["lean-audit"]);
  assert_eq!(out_root.status.code(), Some(2), "root module axiom must fail:\n{}", combined(&out_root));
  assert!(combined(&out_root).contains("FraktoryVerification :: rootFakeAxiom"), "stderr:\n{}", combined(&out_root));

  let new_prefix = "\
DECLARED_AXIOM\tFraktoryVerification.Future.Sub\tfutureAxiom\n\
THEOREM\tFraktoryVerification.Future.Sub\tfutureThm\tfutureAxiom\n\
AUDIT_END\t1\n";
  let repo_future = TempAuditRepo::new("future-module-axiom", new_prefix);
  let out_future = repo_future.run_ci(&["lean-audit"]);
  assert_eq!(
    out_future.status.code(),
    Some(2),
    "future non-generated module axiom must fail:\n{}",
    combined(&out_future)
  );
  assert!(
    combined(&out_future).contains("FraktoryVerification.Future.Sub :: futureAxiom"),
    "stderr:\n{}",
    combined(&out_future)
  );
}

#[test]
fn negative_control_lean_audit_fails_closed_on_zero_theorems_or_truncated_output() {
  let zero = "AUDIT_END\t0\n";
  let repo_zero = TempAuditRepo::new("zero", zero);
  let out_zero = repo_zero.run_ci(&["lean-audit"]);
  assert_eq!(out_zero.status.code(), Some(2), "0 theorems must fail closed:\n{}", combined(&out_zero));

  let truncated = "THEOREM\tFraktoryVerification.Tooling.Workflow\tok\tpropext\n";
  let repo_trunc = TempAuditRepo::new("truncated", truncated);
  let out_trunc = repo_trunc.run_ci(&["lean-audit"]);
  assert_eq!(out_trunc.status.code(), Some(2), "missing AUDIT_END must fail closed:\n{}", combined(&out_trunc));
}

#[test]
fn lean_audit_waits_for_the_lean_lock_locally() {
  let stdout = "THEOREM\tFraktoryVerification.Tooling.Workflow\tok\tpropext\nAUDIT_END\t1\n";
  let repo = TempAuditRepo::new("lean-lock", stdout);
  let lock_path = repo.dir.join("locks/lean.lock");
  fs::create_dir_all(lock_path.parent().expect("lock dir")).expect("create lock dir");
  let holder = fs::File::create(&lock_path).expect("create lock file");
  holder.lock().expect("hold the Lean lock");

  let path = format!("{}:{}", repo.dir.join("bin").display(), env::var("PATH").unwrap_or_default());
  let mut child = Command::new(env!("CARGO_BIN_EXE_xtask"))
    .args(["lean-audit"])
    .current_dir(&repo.dir)
    .env("PATH", path)
    .env("FRAKTORY_LEAN_LOCK_FILE", &lock_path)
    .env_remove("CI")
    .env_remove("GITHUB_ACTIONS")
    .env_remove("FRAKTORY_LEAN_LOCK_HELD")
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .expect("xtask lean-audit starts");
  let stderr = child.stderr.take().expect("stderr is piped");
  let (sender, receiver) = mpsc::channel();
  let reader = thread::spawn(move || {
    let mut seen = String::new();
    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
      seen.push_str(&line);
      seen.push('\n');
      let _ = sender.send(line);
    }
    seen
  });
  while !receiver
    .recv_timeout(Duration::from_secs(30))
    .expect("lean-audit reports that it waits for the lock")
    .contains("Lean のロック")
  {}
  assert!(child.try_wait().expect("poll lean-audit").is_none(), "lean-audit must wait while the lock is held");

  drop(holder);
  let status = child.wait().expect("lean-audit finishes");
  let stderr = reader.join().expect("stderr is read");
  assert!(status.success(), "expected pass after the lock is released:\n{stderr}");
}
