//! Negative control tests for the local formal verification gate (6 required cases).
//!
//! 1. Broken `.qnt` fails Phase 2 and outputs a counterexample.
//! 2. `sorry` or mismatched `.lean` fails Phase 3.
//! 3. Missing tools (`heavy-queue`, `quint`, `lake`, `elan`) with a relevant diff stop with exit code 2 (never skip).
//! 4. Spoofed `CI=1` (without `GITHUB_ACTIONS=true`) or manual internal guard env vars are rejected with exit code 2.
//! 5. `Lean 対象外` invalid category, self-declared `aeneas-unsupported`, nonexistent `file:line`, and empty reason are
//!    rejected; strict 4 categories + existing paths OR `docs/lean-allowlist.tsv` registered items pass.
//! 6. `.qnt` containing the Veil-colliding reserved keyword `val invariant` is rejected with exit code 2.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
  sync::atomic::{AtomicUsize, Ordering},
};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempRepo {
  dir: PathBuf,
}

impl Drop for TempRepo {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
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
  let output = cmd.output().unwrap_or_else(|e| panic!("{context}: failed to spawn: {e}"));
  assert!(output.status.success(), "{context}: exit={:?}\n{}", output.status.code(), combined_output(&output));
}

impl TempRepo {
  fn new(name: &str) -> Self {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("xtask-local-gate-{}-{id}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp repo");

    run_ok(git_cmd().args(["init", "-q", "-b", "main"]).current_dir(&dir), "git init");
    run_ok(git_cmd().args(["config", "user.email", "test@example.com"]).current_dir(&dir), "git config email");
    run_ok(git_cmd().args(["config", "user.name", "test"]).current_dir(&dir), "git config name");

    // Minimal repo structure with pre-push hook installed.
    fs::create_dir_all(dir.join("models/tooling")).expect("mkdir models");
    fs::create_dir_all(dir.join("docs")).expect("mkdir docs");
    fs::create_dir_all(dir.join("scripts")).expect("mkdir scripts");
    fs::create_dir_all(dir.join("crates/fraktory-demo/src")).expect("mkdir crate src");
    fs::create_dir_all(dir.join("crates/fraktory-demo/tests")).expect("mkdir crate tests");
    fs::create_dir_all(dir.join("xtask")).expect("mkdir xtask");
    fs::write(dir.join("Cargo.toml"), "[workspace]\n").expect("write Cargo.toml");
    fs::write(dir.join("xtask/Cargo.toml"), "[package]\nname = \"xtask\"\n").expect("write xtask/Cargo.toml");
    fs::write(dir.join("scripts/verify-lean.sh"), "#!/usr/bin/env bash\n").expect("write verify-lean.sh");
    fs::write(dir.join("crates/fraktory-demo/src/lib.rs"), "pub fn base() -> u32 { 1 }\n").expect("write lib.rs");
    fs::write(dir.join("crates/fraktory-demo/tests/demo_mbt.rs"), "// alt test\n").expect("write demo_mbt.rs");
    fs::write(
      dir.join("docs/lean-allowlist.tsv"),
      "path\tissue\talt_verification\treason\ncrates/fraktory-demo/src/allowed.rs\t#107\tcrates/fraktory-demo/tests/demo_mbt.rs\tTracked toolchain limit\n",
    )
    .expect("write allowlist");
    fs::write(dir.join("models/tooling/ok.qnt"), "module ok {\n  var x: int\n  action init = { x' = 0 }\n  action step = { x' = 0 }\n  val okInvariant = x == 0\n}\n")
      .expect("write ok.qnt");

    let hook_path = dir.join(".git/hooks/pre-push");
    fs::write(&hook_path, "#!/bin/sh\n# FRAKTORY_ALLOW_PUSH_TO_MAIN\nexit 0\n").expect("write hook");
    fs::set_permissions(&hook_path, fs::Permissions::from_mode(0o755)).expect("chmod hook");

    run_ok(git_cmd().args(["add", "-A"]).current_dir(&dir), "git add");
    run_ok(
      git_cmd().args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", "initial"]).current_dir(&dir),
      "initial commit",
    );
    Self { dir }
  }

  fn write_file(&self, rel: &str, content: &str) {
    let path = self.dir.join(rel);
    if let Some(parent) = path.parent() {
      fs::create_dir_all(parent).expect("mkdir parent");
    }
    fs::write(path, content).expect("write file");
  }

  fn xtask_cmd(&self, args: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd.args(args).current_dir(&self.dir);
    cmd.env_remove("CI");
    cmd.env_remove("GITHUB_ACTIONS");
    cmd.env_remove("HQRC_LOCAL");
    cmd.env_remove("FRAKTORY_CHECK_QUEUED");
    cmd.env_remove("FRAKTORY_APALACHE_SLOT");
    cmd.env_remove("FRAKTORY_LEAN_SLOT");
    cmd.env_remove("FRAKTORY_HEAVY_QUEUE");
    cmd.env_remove("FRAKTORY_REMOTE_CHECK");
    cmd.env_remove("HEAVY_QUEUE_HELD");
    cmd.env_remove("PR_BODY_FILE");
    cmd
  }
}

fn write_executable(path: &Path, body: &str) {
  fs::write(path, body).expect("write executable");
  fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod executable");
}

/// Negative Control 1: Broken `.qnt` fails Phase 2 and outputs a counterexample.
#[test]
fn neg1_broken_qnt_fails_phase2_with_counterexample() {
  let repo = TempRepo::new("broken-qnt");
  let broken_qnt = repo.dir.join("models/tooling/broken.qnt");
  fs::write(
    &broken_qnt,
    "module broken {\n  var x: int\n  action init = { x' = 0 }\n  action step = { x' = 1 }\n  val brokenInvariant = x == 0\n}\n",
  )
  .expect("write broken.qnt");

  // Run real `quint run` when `quint` is installed in the environment (local Mac & GitHub Actions CI).
  let quint_check = Command::new("quint").arg("--version").output();
  if quint_check.is_ok_and(|o| o.status.success()) {
    let out = Command::new("quint")
      .args(["run", "--invariant=brokenInvariant", "--max-steps=2", broken_qnt.to_str().expect("utf8")])
      .output()
      .expect("run quint");
    let combined = combined_output(&out);
    assert!(!out.status.success(), "expected broken.qnt to fail:\n{combined}");
    assert!(
      combined.contains("violation") || combined.contains("Violation") || combined.contains("State 1"),
      "expected counterexample output:\n{combined}"
    );
  } else {
    // Inside Spark container where `quint` is absent, Phase 2 must Fail Closed with exit code 2.
    let bin_dir = repo.dir.join("bin");
    fs::create_dir_all(&bin_dir).expect("mkdir bin");
    let hq_stub = bin_dir.join("heavy-queue");
    write_executable(&hq_stub, "#!/bin/sh\nexit 0\n");
    let mut cmd = repo.xtask_cmd(&["check", "--pre-push", "--base", "main"]);
    cmd.env("FRAKTORY_HEAVY_QUEUE", &hq_stub);
    let out = cmd.output().expect("xtask check");
    assert_eq!(out.status.code(), Some(2), "stderr: {}", combined_output(&out));
  }
}

/// Negative Control 2: `sorry` or mismatched `.lean` fails Phase 3.
#[test]
fn neg2_sorry_or_mismatched_lean_fails_phase3() {
  let repo = TempRepo::new("broken-lean");
  repo.write_file("verification/lean/FraktoryVerification/Tooling/Bad.lean", "theorem bad : True := by sorry\n");

  let bin_dir = repo.dir.join("bin");
  fs::create_dir_all(&bin_dir).expect("mkdir bin");
  let log = repo.dir.join("phase3.log");
  let hq_stub = bin_dir.join("heavy-queue");
  // Stub heavy-queue that rejects any `--kind lean` build when a `.lean` file contains `sorry`.
  write_executable(
    &hq_stub,
    &format!(
      "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nif grep -rn 'sorry' '{}'/verification/lean >/dev/null 2>&1; then\n  printf 'error: declaration uses sorry\\n' >&2\n  exit 1\nfi\nexit 0\n",
      log.display(),
      repo.dir.display()
    ),
  );
  // Provide dummy lake on PATH so tool availability check passes and Phase 3 runs.
  write_executable(&bin_dir.join("lake"), "#!/bin/sh\nexit 0\n");

  let path_env = format!("{}:{}", bin_dir.display(), env::var("PATH").unwrap_or_default());
  let mut cmd = repo.xtask_cmd(&["check", "--pre-push", "--base", "main"]);
  cmd.env("FRAKTORY_HEAVY_QUEUE", &hq_stub);
  cmd.env("PATH", path_env);
  let out = cmd.output().expect("xtask check");
  let combined = combined_output(&out);
  assert!(!out.status.success(), "expected Phase 3 to fail on sorry:\n{combined}");
  assert!(combined.contains("sorry"), "expected sorry error in output:\n{combined}");
  let logged = fs::read_to_string(&log).unwrap_or_default();
  assert!(logged.contains("--kind lean"), "expected Phase 3 to invoke --kind lean:\n{logged}");
}

/// Negative Control 3: Relevant diff + missing tools (`heavy-queue` / `quint` / `lake` / `elan`) stops with exit 2.
#[test]
fn neg3_missing_tools_with_relevant_diff_stops_with_exit_2() {
  let repo = TempRepo::new("missing-tools");
  repo.write_file("models/tooling/changed.qnt", "module changed {\n  val okInv = true\n}\n");

  let empty_home = repo.dir.join("empty-home");
  fs::create_dir_all(&empty_home).expect("mkdir empty-home");

  // Locate git directory so `git diff` still works while `heavy-queue`, `quint`, `lake`, `elan`, `mise` are absent.
  let git_bin = Command::new("which").arg("git").output().expect("which git");
  let git_path = PathBuf::from(String::from_utf8_lossy(&git_bin.stdout).trim());
  let minimal_bin = repo.dir.join("minimal-bin");
  fs::create_dir_all(&minimal_bin).expect("mkdir minimal-bin");
  std::os::unix::fs::symlink(&git_path, minimal_bin.join("git")).expect("symlink git");

  // 3a: Missing heavy-queue -> exit 2.
  let mut cmd_hq = repo.xtask_cmd(&["check", "--pre-push", "--base", "main"]);
  cmd_hq.env("HOME", &empty_home).env("PATH", &minimal_bin);
  let out_hq = cmd_hq.output().expect("run xtask check without heavy-queue");
  assert_eq!(out_hq.status.code(), Some(2), "missing heavy-queue must exit 2:\n{}", combined_output(&out_hq));

  // 3b: heavy-queue present, but quint / lake / elan absent -> exit 2 (never skip).
  let hq_stub = minimal_bin.join("heavy-queue");
  write_executable(&hq_stub, "#!/bin/sh\nexit 0\n");
  let mut cmd_tools = repo.xtask_cmd(&["check", "--base", "main"]);
  cmd_tools.env("HOME", &empty_home).env("PATH", &minimal_bin).env("FRAKTORY_HEAVY_QUEUE", &hq_stub);
  let out_tools = cmd_tools.output().expect("run xtask check without formal tools");
  let combined_tools = combined_output(&out_tools);
  assert_eq!(out_tools.status.code(), Some(2), "missing formal tools must exit 2:\n{combined_tools}");
  assert!(combined_tools.contains("quint"), "expected missing quint reported:\n{combined_tools}");

  // 3c: veil-check without elan -> exit 2.
  let mut cmd_veil = repo.xtask_cmd(&["veil-check", "models/tooling/ok.qnt", "okInvariant"]);
  cmd_veil
    .env("HOME", &empty_home)
    .env("PATH", &minimal_bin)
    .env("FRAKTORY_HEAVY_QUEUE", &hq_stub)
    .env("GITHUB_ACTIONS", "true");
  let out_veil = cmd_veil.output().expect("run veil-check without elan");
  assert_eq!(out_veil.status.code(), Some(2), "missing elan must exit 2:\n{}", combined_output(&out_veil));
}

/// Negative Control 4: Spoofed `CI=1` or manual guard env vars without `GITHUB_ACTIONS=true` are rejected with exit 2.
#[test]
fn neg4_spoofed_ci_and_guard_env_bypass_rejected_with_exit_2() {
  let repo = TempRepo::new("spoofed-env");

  for (env_key, env_val) in [
    ("CI", "1"),
    ("CI", "true"),
    ("FRAKTORY_CHECK_QUEUED", "1"),
    ("FRAKTORY_APALACHE_SLOT", "1"),
    ("FRAKTORY_LEAN_SLOT", "1"),
    ("FRAKTORY_HEAVY_QUEUE", ""),
  ] {
    let mut cmd = repo.xtask_cmd(&["check", "--base", "main"]);
    cmd.env(env_key, env_val);
    let out = cmd.output().expect("xtask check with spoofed env");
    assert_eq!(
      out.status.code(),
      Some(2),
      "{env_key}={env_val} without GITHUB_ACTIONS=true must exit 2:\n{}",
      combined_output(&out)
    );
  }

  // Also test `verify-model` directly with spoofed CI=1 and FRAKTORY_APALACHE_SLOT=1.
  let mut vm_ci = repo.xtask_cmd(&["verify-model"]);
  vm_ci.env("CI", "1");
  let out_vm_ci = vm_ci.output().expect("verify-model with spoofed CI");
  assert_eq!(out_vm_ci.status.code(), Some(2), "verify-model CI=1 must exit 2:\n{}", combined_output(&out_vm_ci));

  let mut vm_slot = repo.xtask_cmd(&["verify-model"]);
  vm_slot.env("FRAKTORY_APALACHE_SLOT", "1");
  let out_vm_slot = vm_slot.output().expect("verify-model with spoofed slot");
  assert_eq!(
    out_vm_slot.status.code(),
    Some(2),
    "verify-model FRAKTORY_APALACHE_SLOT=1 without HEAVY_QUEUE_HELD must exit 2:\n{}",
    combined_output(&out_vm_slot)
  );
}

/// Negative Control 5: Strict 4-category `Lean 対象外` validation + `aeneas-unsupported` rejection + allowlist pass.
#[test]
fn neg5_formal_evidence_strict_four_categories_and_allowlist() {
  let repo = TempRepo::new("evidence");
  repo.write_file("crates/fraktory-demo/src/new_logic.rs", "pub fn logic() -> u32 { 2 }\n");
  let pr_body = repo.dir.join("pr_body.md");

  // 5a: Uncovered prod Rust without declaration -> exit 2.
  fs::write(&pr_body, "PR body without declaration\n").expect("write pr body");
  let out_uncovered = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", pr_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(out_uncovered.status.code(), Some(2), "uncovered must exit 2:\n{}", combined_output(&out_uncovered));

  // 5b: Self-declared `aeneas-unsupported` -> exit 2!
  fs::write(
    &pr_body,
    "Lean 対象外: aeneas-unsupported | `crates/fraktory-demo/src/new_logic.rs:1` | NonZeroU64 | 代替検証: `crates/fraktory-demo/tests/demo_mbt.rs`\n",
  )
  .expect("write pr body");
  let out_aeneas = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", pr_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(
    out_aeneas.status.code(),
    Some(2),
    "self-declared aeneas-unsupported must be rejected:\n{}",
    combined_output(&out_aeneas)
  );

  // 5c: Invalid category -> exit 2.
  fs::write(
    &pr_body,
    "Lean 対象外: refactor-no-logic-change | `crates/fraktory-demo/src/new_logic.rs:1` | rename | 代替検証: `crates/fraktory-demo/tests/demo_mbt.rs`\n",
  )
  .expect("write pr body");
  let out_bad_cat = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", pr_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(out_bad_cat.status.code(), Some(2), "invalid category must exit 2:\n{}", combined_output(&out_bad_cat));

  // 5d: Nonexistent file:line -> exit 2.
  fs::write(
    &pr_body,
    "Lean 対象外: ffi-unsafe-io | `crates/fraktory-demo/src/does_not_exist.rs:1` | OS I/O | 代替検証: `crates/fraktory-demo/tests/demo_mbt.rs`\n",
  )
  .expect("write pr body");
  let out_missing_file = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", pr_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(
    out_missing_file.status.code(),
    Some(2),
    "nonexistent file:line must exit 2:\n{}",
    combined_output(&out_missing_file)
  );

  // 5e: Empty / placeholder reason -> exit 2.
  fs::write(
    &pr_body,
    "Lean 対象外: ffi-unsafe-io | `crates/fraktory-demo/src/new_logic.rs:1` | なし | 代替検証: `crates/fraktory-demo/tests/demo_mbt.rs`\n",
  )
  .expect("write pr body");
  let out_empty_reason = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", pr_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(
    out_empty_reason.status.code(),
    Some(2),
    "empty reason must exit 2:\n{}",
    combined_output(&out_empty_reason)
  );

  // 5f: Valid strict 4-category declaration with existing paths -> exit 0!
  fs::write(
    &pr_body,
    "Lean 対象外: ffi-unsafe-io | `crates/fraktory-demo/src/new_logic.rs:1` | OS I/O boundary | 代替検証: `crates/fraktory-demo/tests/demo_mbt.rs`\n",
  )
  .expect("write pr body");
  let out_valid = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", pr_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert!(out_valid.status.success(), "valid strict-4 declaration must pass:\n{}", combined_output(&out_valid));

  // 5g: Item registered in `docs/lean-allowlist.tsv` passes without self-declaration!
  let repo_allow = TempRepo::new("evidence-allowlist");
  repo_allow.write_file("crates/fraktory-demo/src/allowed.rs", "pub fn allowed() -> u32 { 3 }\n");
  let empty_body = repo_allow.dir.join("empty.md");
  fs::write(&empty_body, "allowlist-covered change\n").expect("write empty body");
  let out_allow = repo_allow
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", empty_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert!(out_allow.status.success(), "allowlist-registered file must pass:\n{}", combined_output(&out_allow));
}

/// Negative Control 6: `.qnt` containing `val invariant` reserved keyword is mechanically rejected.
#[test]
fn neg6_reserved_val_invariant_in_qnt_is_rejected() {
  let repo = TempRepo::new("reserved-val-invariant");
  let bad_dir = repo.dir.join("bad_models");
  fs::create_dir_all(&bad_dir).expect("mkdir bad_models");
  fs::write(bad_dir.join("collide.qnt"), "module collide {\n  val invariant = true\n}\n").expect("write collide.qnt");

  let out_bad =
    repo.xtask_cmd(&["check-qnt-reserved", bad_dir.to_str().unwrap()]).output().expect("check-qnt-reserved");
  assert_eq!(out_bad.status.code(), Some(2), "val invariant must be rejected:\n{}", combined_output(&out_bad));

  let out_ok = repo
    .xtask_cmd(&["check-qnt-reserved", repo.dir.join("models").to_str().unwrap()])
    .output()
    .expect("check-qnt-reserved");
  assert!(out_ok.status.success(), "valid model names must pass:\n{}", combined_output(&out_ok));
}
