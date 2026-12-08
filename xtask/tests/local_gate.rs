//! Negative control tests for the local formal verification gate (6+ required cases).
//!
//! 1. Broken `.qnt` fails Phase 2 through `xtask check` and outputs a counterexample.
//! 2. `sorry` in `.lean` fails Phase 3b (`lean-build` under `--kind lean`) through full `xtask check`.
//! 3. Missing tools (`heavy-queue`, `quint`, `lake`, `aeneas`, `charon`, `elan`) or outdated pre-push hook stop with exit 2.
//! 4. Spoofed `CI=1` (without `GITHUB_ACTIONS=true`) or manual internal guard env vars are rejected with exit code 2.
//! 5. `Lean 対象外` invalid category, self-declared `aeneas-unsupported`, nonexistent `file:line`, empty reason,
//!    unverified sibling files under a verified module directory, and invalid `docs/lean-allowlist.tsv` entries are
//!    rejected; strict 4 categories + existing paths OR valid allowlist items pass.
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

    fs::create_dir_all(dir.join("models/tooling")).expect("mkdir models");
    fs::create_dir_all(dir.join("docs")).expect("mkdir docs");
    fs::create_dir_all(dir.join("scripts")).expect("mkdir scripts");
    fs::create_dir_all(dir.join("crates/fraktory-demo/src/sub")).expect("mkdir crate src");
    fs::create_dir_all(dir.join("crates/fraktory-demo/tests")).expect("mkdir crate tests");
    fs::create_dir_all(dir.join("xtask")).expect("mkdir xtask");
    fs::write(dir.join("Cargo.toml"), "[workspace]\n").expect("write Cargo.toml");
    fs::write(dir.join("xtask/Cargo.toml"), "[package]\nname = \"xtask\"\n").expect("write xtask/Cargo.toml");
    fs::write(
      dir.join("scripts/verify-lean.sh"),
      "#!/usr/bin/env bash\ndomain_start_from=(\n  \"fraktory_demo::sub::verified::check\"\n)\n",
    )
    .expect("write verify-lean.sh");
    fs::write(dir.join("crates/fraktory-demo/src/lib.rs"), "pub fn base() -> u32 { 1 }\n").expect("write lib.rs");
    fs::write(dir.join("crates/fraktory-demo/src/sub/verified.rs"), "pub fn check() -> u32 { 1 }\n")
      .expect("write verified.rs");
    fs::write(dir.join("crates/fraktory-demo/src/allowed.rs"), "pub fn allowed() -> u32 { 1 }\n")
      .expect("write allowed.rs");
    fs::write(dir.join("crates/fraktory-demo/tests/demo_mbt.rs"), "// alt test\n").expect("write demo_mbt.rs");
    fs::write(
      dir.join("docs/lean-allowlist.tsv"),
      "path\tissue\talt_verification\treason\ncrates/fraktory-demo/src/allowed.rs\t#107\tcrates/fraktory-demo/tests/demo_mbt.rs\tTracked toolchain limit\n",
    )
    .expect("write allowlist");
    fs::write(
      dir.join("models/tooling/ok.qnt"),
      "module ok {\n  var x: int\n  action init = { x' = 0 }\n  action step = { x' = 0 }\n  val okInvariant = x == 0\n}\n",
    )
    .expect("write ok.qnt");

    let hook_path = dir.join(".git/hooks/pre-push");
    fs::write(&hook_path, "#!/bin/sh\n# FRAKTORY_ALLOW_PUSH_TO_MAIN\n# cargo xtask check --pre-push\nexit 0\n")
      .expect("write hook");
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
    cmd.env("GIT_CONFIG_GLOBAL", "/dev/null");
    cmd.env("GIT_CONFIG_NOSYSTEM", "1");
    cmd.env_remove("GIT_DIR");
    cmd.env_remove("GIT_WORK_TREE");
    cmd.env_remove("GIT_INDEX_FILE");
    cmd.env_remove("GIT_COMMON_DIR");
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

const PASSTHROUGH_HQ: &str = r#"#!/bin/sh
printf 'hq:%s\n' "$*" >> "$HQ_LOG"
export HEAVY_QUEUE_HELD="stub-ticket"
while [ $# -gt 0 ]; do
  if [ "$1" = "--" ]; then shift; break; fi
  shift
done
exec "$@"
"#;

/// Negative Control 1: Broken `.qnt` fails Phase 2 through `xtask check --pre-push` and outputs a counterexample.
#[test]
fn neg1_broken_qnt_fails_phase2_with_counterexample() {
  let repo = TempRepo::new("broken-qnt");
  let broken_qnt = repo.dir.join("models/tooling/broken.qnt");
  fs::write(
    &broken_qnt,
    "module broken {\n  var x: int\n  action init = { x' = 0 }\n  action step = { x' = 1 }\n  val brokenInvariant = x == 0\n}\n",
  )
  .expect("write broken.qnt");

  let bin_dir = repo.dir.join("bin");
  fs::create_dir_all(&bin_dir).expect("mkdir bin");
  let hq_stub = bin_dir.join("heavy-queue");
  let hq_log = repo.dir.join("hq.log");
  write_executable(&hq_stub, PASSTHROUGH_HQ);

  let quint_path = Command::new("which")
    .arg("quint")
    .output()
    .ok()
    .filter(|o| o.status.success())
    .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    .filter(|s| !s.is_empty());

  if let Some(real_quint) = quint_path {
    write_executable(&bin_dir.join("quint"), "#!/bin/sh\nexit 0\n");
    write_executable(&bin_dir.join("lake"), "#!/bin/sh\nexit 0\n");
    write_executable(&bin_dir.join("aeneas"), "#!/bin/sh\nexit 0\n");
    write_executable(&bin_dir.join("charon"), "#!/bin/sh\nexit 0\n");
    write_executable(
      &bin_dir.join("mise"),
      &format!(
        "#!/bin/sh\nif [ \"$1\" = run ] && [ \"$2\" = check-model ]; then\n  exec '{}' run --invariant=brokenInvariant --max-steps=2 models/tooling/broken.qnt\nfi\nexit 0\n",
        real_quint
      ),
    );
    let path_env = format!("{}:{}", bin_dir.display(), env::var("PATH").unwrap_or_default());
    let mut cmd = repo.xtask_cmd(&["check", "--pre-push", "--base", "main"]);
    cmd.env("FRAKTORY_HEAVY_QUEUE", &hq_stub).env("HQ_LOG", &hq_log).env("PATH", path_env);
    let out = cmd.output().expect("xtask check --pre-push");
    let combined = combined_output(&out);
    assert!(!out.status.success(), "expected xtask check Phase 2 to fail on broken.qnt:\n{combined}");
    assert!(
      combined.contains("violation") || combined.contains("Violation") || combined.contains("State 1"),
      "expected counterexample output:\n{combined}"
    );
    let logged = fs::read_to_string(&hq_log).unwrap_or_default();
    assert!(logged.contains("mise run check-model"), "expected Phase 2a check-model invocation:\n{logged}");
  } else {
    let mut cmd = repo.xtask_cmd(&["check", "--pre-push", "--base", "main"]);
    cmd.env("FRAKTORY_HEAVY_QUEUE", &hq_stub).env("HQ_LOG", &hq_log);
    let out = cmd.output().expect("xtask check");
    assert_eq!(out.status.code(), Some(2), "stderr: {}", combined_output(&out));
  }
}

/// Negative Control 2: `sorry` in `.lean` fails Phase 3b (`lean-build` under `--kind lean`) through full `xtask check`.
#[test]
fn neg2_sorry_or_mismatched_lean_fails_phase3() {
  let repo = TempRepo::new("broken-lean");
  repo.write_file("verification/lean/FraktoryVerification/Tooling/Bad.lean", "theorem bad : True := by sorry\n");

  let bin_dir = repo.dir.join("bin");
  fs::create_dir_all(&bin_dir).expect("mkdir bin");
  let hq_log = repo.dir.join("phase3.log");
  let hq_stub = bin_dir.join("heavy-queue");
  write_executable(&hq_stub, PASSTHROUGH_HQ);
  let remote_stub = bin_dir.join("heavy-queue-remote-check");
  write_executable(&remote_stub, "#!/bin/sh\nexit 0\n");

  write_executable(&bin_dir.join("quint"), "#!/bin/sh\nexit 0\n");
  write_executable(&bin_dir.join("lake"), "#!/bin/sh\nexit 0\n");
  write_executable(&bin_dir.join("aeneas"), "#!/bin/sh\nexit 0\n");
  write_executable(&bin_dir.join("charon"), "#!/bin/sh\nexit 0\n");
  write_executable(
    &bin_dir.join("mise"),
    &format!(
      "#!/bin/sh\n\
       printf 'mise:%s\\n' \"$*\" >> '{}'\n\
       if [ \"$1\" = run ] && [ \"$2\" = lean-build ]; then\n\
         if grep -rn 'sorry' verification/lean >/dev/null 2>&1; then\n\
           printf 'error: declaration uses sorry (--wfail)\\n' >&2\n\
           exit 1\n\
         fi\n\
       fi\n\
       exit 0\n",
      hq_log.display()
    ),
  );

  let path_env = format!("{}:{}", bin_dir.display(), env::var("PATH").unwrap_or_default());
  let mut cmd = repo.xtask_cmd(&["check", "--base", "main"]);
  cmd
    .env("FRAKTORY_REMOTE_CHECK", &remote_stub)
    .env("FRAKTORY_HEAVY_QUEUE", &hq_stub)
    .env("HQ_LOG", &hq_log)
    .env("PATH", path_env);
  let out = cmd.output().expect("xtask check full");
  let combined = combined_output(&out);
  assert!(!out.status.success(), "expected full xtask check Phase 3b to fail on sorry:\n{combined}");
  assert!(combined.contains("sorry"), "expected sorry error in output:\n{combined}");
  let logged = fs::read_to_string(&hq_log).unwrap_or_default();
  assert!(logged.contains("hq:run --kind lean -- mise run lean-build"), "expected Phase 3b lean-build:\n{logged}");
}

/// Negative Control 3: Relevant diff + missing tools (`heavy-queue` / `quint` / `lake` / `aeneas` / `elan`) or outdated hook stops with exit 2.
#[test]
fn neg3_missing_tools_and_outdated_hook_stop_with_exit_2() {
  let repo = TempRepo::new("missing-tools");
  repo.write_file("models/tooling/changed.qnt", "module changed {\n  val okInv = true\n}\n");

  let empty_home = repo.dir.join("empty-home");
  fs::create_dir_all(&empty_home).expect("mkdir empty-home");

  let git_bin = Command::new("which").arg("git").output().expect("which git");
  let git_path = PathBuf::from(String::from_utf8_lossy(&git_bin.stdout).trim());
  let minimal_bin = repo.dir.join("minimal-bin");
  fs::create_dir_all(&minimal_bin).expect("mkdir minimal-bin");
  std::os::unix::fs::symlink(&git_path, minimal_bin.join("git")).expect("symlink git");

  let mut cmd_hq = repo.xtask_cmd(&["check", "--pre-push", "--base", "main"]);
  cmd_hq.env("HOME", &empty_home).env("PATH", &minimal_bin);
  let out_hq = cmd_hq.output().expect("run xtask check without heavy-queue");
  assert_eq!(out_hq.status.code(), Some(2), "missing heavy-queue must exit 2:\n{}", combined_output(&out_hq));

  let hq_stub = minimal_bin.join("heavy-queue");
  write_executable(&hq_stub, "#!/bin/sh\nexit 0\n");
  let mut cmd_tools = repo.xtask_cmd(&["check", "--base", "main"]);
  cmd_tools.env("HOME", &empty_home).env("PATH", &minimal_bin).env("FRAKTORY_HEAVY_QUEUE", &hq_stub);
  let out_tools = cmd_tools.output().expect("run xtask check without formal tools");
  let combined_tools = combined_output(&out_tools);
  assert_eq!(out_tools.status.code(), Some(2), "missing formal tools must exit 2:\n{combined_tools}");
  assert!(combined_tools.contains("quint"), "expected missing quint reported:\n{combined_tools}");
  assert!(combined_tools.contains("aeneas"), "expected missing aeneas reported:\n{combined_tools}");

  let mut cmd_veil = repo.xtask_cmd(&["veil-check", "models/tooling/ok.qnt", "okInvariant"]);
  cmd_veil
    .env("HOME", &empty_home)
    .env("PATH", &minimal_bin)
    .env("FRAKTORY_HEAVY_QUEUE", &hq_stub)
    .env("GITHUB_ACTIONS", "true");
  let out_veil = cmd_veil.output().expect("run veil-check without elan");
  assert_eq!(out_veil.status.code(), Some(2), "missing elan must exit 2:\n{}", combined_output(&out_veil));

  // Outdated pre-push hook (without `cargo xtask check --pre-push`) must be rejected with exit 2.
  let repo_old_hook = TempRepo::new("old-hook");
  let hook_path = repo_old_hook.dir.join(".git/hooks/pre-push");
  write_executable(&hook_path, "#!/bin/sh\n# FRAKTORY_ALLOW_PUSH_TO_MAIN\nexit 0\n");
  let mut cmd_old_hook = repo_old_hook.xtask_cmd(&["check", "--base", "main"]);
  cmd_old_hook.env("FRAKTORY_HEAVY_QUEUE", &hq_stub);
  let out_old_hook = cmd_old_hook.output().expect("run xtask check with old hook");
  assert_eq!(
    out_old_hook.status.code(),
    Some(2),
    "outdated pre-push hook without --pre-push gate must exit 2:\n{}",
    combined_output(&out_old_hook)
  );
}

/// Negative Control 4: Spoofed `CI=1` or manual guard env vars without `GITHUB_ACTIONS=true` are rejected with exit 2.
#[test]
fn neg4_spoofed_ci_and_guard_env_bypass_rejected_with_exit_2() {
  let repo = TempRepo::new("spoofed-env");
  let bin_dir = repo.dir.join("bin");
  fs::create_dir_all(&bin_dir).expect("mkdir bin");
  let hq_log = repo.dir.join("spoofed-hq.log");
  let hq_stub = bin_dir.join("heavy-queue");
  write_executable(&hq_stub, PASSTHROUGH_HQ);

  for (env_key, env_val, expected_msg) in [
    ("CI", "1", "GITHUB_ACTIONS=true"),
    ("CI", "true", "GITHUB_ACTIONS=true"),
    ("FRAKTORY_CHECK_QUEUED", "1", "内部ガード環境変数"),
    ("FRAKTORY_APALACHE_SLOT", "1", "内部ガード環境変数"),
    ("FRAKTORY_LEAN_SLOT", "1", "内部ガード環境変数"),
    ("FRAKTORY_HEAVY_QUEUE", "", "内部ガード環境変数"),
  ] {
    let mut cmd = repo.xtask_cmd(&["check", "--base", "main"]);
    if env_key != "FRAKTORY_HEAVY_QUEUE" {
      cmd.env("FRAKTORY_HEAVY_QUEUE", &hq_stub);
    }
    cmd.env("HQ_LOG", &hq_log).env(env_key, env_val);
    let out = cmd.output().expect("xtask check with spoofed env");
    let combined = combined_output(&out);
    assert_eq!(out.status.code(), Some(2), "{env_key}={env_val} must exit 2:\n{combined}");
    assert!(combined.contains(expected_msg), "{env_key}={env_val} expected {expected_msg} in:\n{combined}");
    assert!(fs::read_to_string(&hq_log).unwrap_or_default().is_empty(), "heavy-queue stub must not be invoked");
  }

  let mut vm_ci = repo.xtask_cmd(&["verify-model"]);
  vm_ci.env("FRAKTORY_HEAVY_QUEUE", &hq_stub).env("HQ_LOG", &hq_log).env("CI", "1");
  let out_vm_ci = vm_ci.output().expect("verify-model with spoofed CI");
  let combined_vm_ci = combined_output(&out_vm_ci);
  assert_eq!(out_vm_ci.status.code(), Some(2), "verify-model CI=1 must exit 2:\n{combined_vm_ci}");
  assert!(combined_vm_ci.contains("GITHUB_ACTIONS=true"), "expected spoofed CI diagnostic:\n{combined_vm_ci}");

  let mut vm_slot = repo.xtask_cmd(&["verify-model"]);
  vm_slot.env("FRAKTORY_HEAVY_QUEUE", &hq_stub).env("HQ_LOG", &hq_log).env("FRAKTORY_APALACHE_SLOT", "1");
  let out_vm_slot = vm_slot.output().expect("verify-model with spoofed slot");
  let combined_vm_slot = combined_output(&out_vm_slot);
  assert_eq!(out_vm_slot.status.code(), Some(2), "verify-model slot bypass must exit 2:\n{combined_vm_slot}");
  assert!(combined_vm_slot.contains("内部ガード環境変数"), "expected guard diagnostic:\n{combined_vm_slot}");
  assert!(fs::read_to_string(&hq_log).unwrap_or_default().is_empty(), "heavy-queue stub must not be invoked");
}

/// Negative Control 5: Strict 4-category `Lean 対象外` validation + sibling file non-leakage + allowlist validation.
#[test]
fn neg5_formal_evidence_strict_four_categories_and_allowlist() {
  let repo = TempRepo::new("evidence");
  repo.write_file("crates/fraktory-demo/src/new_logic.rs", "pub fn logic() -> u32 { 2 }\n");
  let pr_body = repo.dir.join("pr_body.md");

  // Unverified sibling file in the same directory as `sub/verified.rs` must NOT slip through!
  let repo_sibling = TempRepo::new("evidence-sibling");
  repo_sibling.write_file("crates/fraktory-demo/src/sub/unverified.rs", "pub fn unverified() -> u32 { 9 }\n");
  let sibling_body = repo_sibling.dir.join("empty.md");
  fs::write(&sibling_body, "no declaration\n").expect("write empty body");
  let out_sibling = repo_sibling
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", sibling_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(
    out_sibling.status.code(),
    Some(2),
    "unverified sibling file under verified module dir must be rejected:\n{}",
    combined_output(&out_sibling)
  );

  // Uncovered prod Rust without declaration -> exit 2.
  fs::write(&pr_body, "PR body without declaration\n").expect("write pr body");
  let out_uncovered = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", pr_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(out_uncovered.status.code(), Some(2), "uncovered must exit 2:\n{}", combined_output(&out_uncovered));

  // Self-declared `aeneas-unsupported` -> exit 2.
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

  // Invalid category -> exit 2.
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

  // Nonexistent file:line -> exit 2.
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

  // Empty / placeholder reason -> exit 2.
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

  // Valid strict 4-category declaration with existing paths -> exit 0.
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

  // Item registered in `docs/lean-allowlist.tsv` passes without self-declaration.
  let repo_allow = TempRepo::new("evidence-allowlist");
  repo_allow.write_file("crates/fraktory-demo/src/allowed.rs", "pub fn allowed() -> u32 { 3 }\n");
  let empty_body = repo_allow.dir.join("empty.md");
  fs::write(&empty_body, "allowlist-covered change\n").expect("write empty body");
  let out_allow = repo_allow
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", empty_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert!(out_allow.status.success(), "allowlist-registered file must pass:\n{}", combined_output(&out_allow));

  // Overly broad allowlist prefix (`crates/`) and invalid issue (`invalid`) must be rejected with exit 2.
  let repo_bad_allow = TempRepo::new("evidence-bad-allowlist");
  repo_bad_allow.write_file(
    "docs/lean-allowlist.tsv",
    "path\tissue\talt_verification\treason\ncrates/\t#107\tcrates/fraktory-demo/tests/demo_mbt.rs\ttoo broad\n",
  );
  let bad_body = repo_bad_allow.dir.join("empty.md");
  fs::write(&bad_body, "").expect("write empty body");
  let out_broad = repo_bad_allow
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", bad_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(
    out_broad.status.code(),
    Some(2),
    "overly broad allowlist path must exit 2:\n{}",
    combined_output(&out_broad)
  );

  repo_bad_allow.write_file(
    "docs/lean-allowlist.tsv",
    "path\tissue\talt_verification\treason\ncrates/fraktory-demo/src/allowed.rs\tnot-an-issue\tcrates/fraktory-demo/tests/demo_mbt.rs\tbad issue\n",
  );
  let out_bad_issue = repo_bad_allow
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", bad_body.to_str().unwrap()])
    .output()
    .unwrap();
  assert_eq!(
    out_bad_issue.status.code(),
    Some(2),
    "invalid allowlist issue format must exit 2:\n{}",
    combined_output(&out_bad_issue)
  );
}

/// Negative Control 6: `.qnt` containing `val invariant` reserved keyword is mechanically rejected.
#[test]
fn neg6_reserved_val_invariant_in_qnt_is_rejected() {
  let repo = TempRepo::new("reserved-val-invariant");
  let bad_dir = repo.dir.join("bad_models");
  fs::create_dir_all(&bad_dir).expect("mkdir bad_models");
  fs::write(bad_dir.join("collide.qnt"), "module collide {\n  val\n  invariant = true\n}\n")
    .expect("write collide.qnt");

  let out_bad =
    repo.xtask_cmd(&["check-qnt-reserved", bad_dir.to_str().unwrap()]).output().expect("check-qnt-reserved");
  assert_eq!(out_bad.status.code(), Some(2), "val invariant must be rejected:\n{}", combined_output(&out_bad));

  let out_ok = repo
    .xtask_cmd(&["check-qnt-reserved", repo.dir.join("models").to_str().unwrap()])
    .output()
    .expect("check-qnt-reserved");
  assert!(out_ok.status.success(), "valid model names must pass:\n{}", combined_output(&out_ok));
}

#[test]
fn evidence_fails_closed_when_default_base_cannot_be_resolved() {
  let repo = TempRepo::new("missing-base");
  run_ok(git_cmd().args(["branch", "-m", "main", "feature"]).current_dir(&repo.dir), "rename branch");
  let out = repo.xtask_cmd(&["formal-evidence"]).output().expect("formal-evidence");
  assert_eq!(out.status.code(), Some(2), "missing default base must fail closed:\n{}", combined_output(&out));
}

#[test]
fn evidence_excludes_deleted_prod_rust_files_while_checking_existing_ones() {
  let repo = TempRepo::new("deleted-prod-rust");
  let empty_body = repo.dir.join("empty.md");
  fs::write(&empty_body, "cleanup\n").expect("write empty body");

  // Commit a truly uncovered production Rust file onto `main` first.
  repo.write_file("crates/fraktory-demo/src/uncovered.rs", "pub fn old() -> u32 { 1 }\n");
  run_ok(git_cmd().args(["add", "crates/fraktory-demo/src/uncovered.rs"]).current_dir(&repo.dir), "git add uncovered");
  run_ok(
    git_cmd()
      .args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", "add uncovered on main"])
      .current_dir(&repo.dir),
    "commit uncovered on main",
  );

  // 1. Committed deletion of an uncovered production Rust file passes formal-evidence.
  run_ok(git_cmd().args(["checkout", "-q", "-b", "feat-delete"]).current_dir(&repo.dir), "checkout feat-delete");
  fs::remove_file(repo.dir.join("crates/fraktory-demo/src/uncovered.rs")).expect("remove uncovered.rs");
  run_ok(git_cmd().args(["add", "-A", "crates/fraktory-demo/src/uncovered.rs"]).current_dir(&repo.dir), "stage delete");
  run_ok(
    git_cmd().args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", "delete uncovered"]).current_dir(&repo.dir),
    "commit delete",
  );
  let out_del_only = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", empty_body.to_str().unwrap()])
    .output()
    .expect("formal-evidence deleted only");
  assert!(
    out_del_only.status.success(),
    "committed deletion of uncovered prod rust file must pass:\n{}",
    combined_output(&out_del_only)
  );

  // 2. Adding an uncovered production Rust file alongside the deletion still fails.
  repo.write_file("crates/fraktory-demo/src/added_uncovered.rs", "pub fn added() -> u32 { 1 }\n");
  let out_del_and_add = repo
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", empty_body.to_str().unwrap()])
    .output()
    .expect("formal-evidence deleted and added");
  assert_eq!(
    out_del_and_add.status.code(),
    Some(2),
    "added uncovered prod rust file must still fail:\n{}",
    combined_output(&out_del_and_add)
  );

  // 3. Committing a new uncovered file and then deleting it only in the working tree (uncommitted)
  //    must NOT bypass evidence checks because HEAD still contains the uncovered file.
  let repo_bypass = TempRepo::new("bypass-worktree-delete");
  let bypass_body = repo_bypass.dir.join("empty.md");
  fs::write(&bypass_body, "bypass attempt\n").expect("write empty body");
  run_ok(git_cmd().args(["checkout", "-q", "-b", "feat-bypass"]).current_dir(&repo_bypass.dir), "checkout feat-bypass");
  repo_bypass.write_file("crates/fraktory-demo/src/uncovered.rs", "pub fn sneaky() -> u32 { 1 }\n");
  run_ok(
    git_cmd().args(["add", "crates/fraktory-demo/src/uncovered.rs"]).current_dir(&repo_bypass.dir),
    "git add sneaky",
  );
  run_ok(
    git_cmd()
      .args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", "commit uncovered"])
      .current_dir(&repo_bypass.dir),
    "commit sneaky",
  );
  fs::remove_file(repo_bypass.dir.join("crates/fraktory-demo/src/uncovered.rs")).expect("remove sneaky in worktree");
  let out_bypass = repo_bypass
    .xtask_cmd(&["formal-evidence", "--base", "main", "--pr-body-file", bypass_body.to_str().unwrap()])
    .output()
    .expect("formal-evidence worktree delete bypass");
  assert_eq!(
    out_bypass.status.code(),
    Some(2),
    "uncommitted worktree deletion must not bypass HEAD evidence check:\n{}",
    combined_output(&out_bypass)
  );
}

#[test]
fn negative_control_since_grandfathering_and_strict_enforcement() {
  let repo = TempRepo::new("since-cutoff");
  run_ok(git_cmd().args(["checkout", "-q", "-b", "feat-since"]).current_dir(&repo.dir), "checkout feat-since");
  repo.write_file("crates/fraktory-demo/src/uncovered.rs", "pub fn uncovered() -> u32 { 1 }\n");
  let empty_body = repo.dir.join("empty.md");
  fs::write(&empty_body, "no declaration\n").expect("write empty body");

  // 1. Created strictly before --since is grandfathered (exit 0).
  let out_before = repo
    .xtask_cmd(&[
      "formal-evidence",
      "--base",
      "main",
      "--since",
      "2026-12-08T07:00:00Z",
      "--created-at",
      "2026-12-08T06:59:59Z",
      "--pr-body-file",
      empty_body.to_str().unwrap(),
    ])
    .output()
    .expect("formal-evidence before since");
  assert!(
    out_before.status.success(),
    "PR created before --since must be grandfathered:\n{}",
    combined_output(&out_before)
  );
  assert!(
    combined_output(&out_before).contains("経過措置"),
    "expected grandfathering notice:\n{}",
    combined_output(&out_before)
  );

  // 2. Created at or after --since is strictly enforced (exit 2).
  for created_at in ["2026-12-08T07:00:00Z", "2026-12-08T07:00:01Z"] {
    let out_enforced = repo
      .xtask_cmd(&[
        "formal-evidence",
        "--base",
        "main",
        "--since",
        "2026-12-08T07:00:00Z",
        "--created-at",
        created_at,
        "--pr-body-file",
        empty_body.to_str().unwrap(),
      ])
      .output()
      .expect("formal-evidence enforced");
    assert_eq!(
      out_enforced.status.code(),
      Some(2),
      "PR created at {created_at} must be rejected:\n{}",
      combined_output(&out_enforced)
    );
  }

  // 3. Malformed timestamp, non-existent calendar dates, or missing --created-at fails closed with exit 2.
  for bad_ts in ["not-a-timestamp", "2026-11-31T00:00:00Z", "2026-02-29T00:00:00Z"] {
    let out_bad_ts = repo
      .xtask_cmd(&[
        "formal-evidence",
        "--base",
        "main",
        "--since",
        "2026-12-08T07:00:00Z",
        "--created-at",
        bad_ts,
        "--pr-body-file",
        empty_body.to_str().unwrap(),
      ])
      .output()
      .expect("formal-evidence bad timestamp");
    assert_eq!(out_bad_ts.status.code(), Some(2), "invalid timestamp {bad_ts} must fail closed");
  }

  let out_missing_created = repo
    .xtask_cmd(&[
      "formal-evidence",
      "--base",
      "main",
      "--since",
      "2026-12-08T07:00:00Z",
      "--pr-body-file",
      empty_body.to_str().unwrap(),
    ])
    .output()
    .expect("formal-evidence missing created-at");
  assert_eq!(out_missing_created.status.code(), Some(2), "--since without --created-at must fail closed");
}

#[test]
fn negative_control_merge_group_formal_evidence_fail_closed() {
  let repo = TempRepo::new("merge-group-evidence");
  let base_sha =
    String::from_utf8(git_cmd().args(["rev-parse", "HEAD"]).current_dir(&repo.dir).output().expect("rev-parse").stdout)
      .expect("utf8")
      .trim()
      .to_owned();

  run_ok(git_cmd().args(["checkout", "-q", "-b", "merge-group-head"]).current_dir(&repo.dir), "checkout mg");
  repo.write_file("crates/fraktory-demo/src/uncovered.rs", "pub fn mg() -> u32 { 42 }\n");
  run_ok(git_cmd().args(["add", "-A"]).current_dir(&repo.dir), "git add");
  run_ok(
    git_cmd().args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", "add uncovered"]).current_dir(&repo.dir),
    "commit mg",
  );

  let bin_dir = repo.dir.join("bin");
  fs::create_dir_all(&bin_dir).expect("mkdir bin");
  let gh_stub = bin_dir.join("gh");
  write_executable(
    &gh_stub,
    r#"#!/bin/sh
if [ -n "$GH_STUB_FAIL" ]; then
  echo "HTTP 403 Resource not accessible by integration" >&2
  exit 1
fi
printf '%s' "$GH_STUB_BODY"
"#,
  );
  let path_env = format!("{}:{}", bin_dir.display(), env::var("PATH").unwrap_or_default());

  // 1. GitHub API failure must fail closed with exit 2.
  let out_api_fail = repo
    .xtask_cmd(&["formal-evidence", "--merge-group-base", &base_sha])
    .env("PATH", &path_env)
    .env("GITHUB_REPOSITORY", "ideo-plus/fraktory")
    .env("GH_STUB_FAIL", "1")
    .output()
    .expect("merge-group api fail");
  assert_eq!(
    out_api_fail.status.code(),
    Some(2),
    "gh api error must fail closed with exit 2:\n{}",
    combined_output(&out_api_fail)
  );
  assert!(
    combined_output(&out_api_fail).contains("Fail Closed"),
    "expected Fail Closed message:\n{}",
    combined_output(&out_api_fail)
  );

  // 2. 0 PRs returned while prod Rust changed must fail closed with exit 2.
  let out_zero_prs = repo
    .xtask_cmd(&["formal-evidence", "--merge-group-base", &base_sha])
    .env("PATH", &path_env)
    .env("GITHUB_REPOSITORY", "ideo-plus/fraktory")
    .env("GH_STUB_BODY", "[]")
    .output()
    .expect("merge-group zero prs");
  assert_eq!(
    out_zero_prs.status.code(),
    Some(2),
    "0 PRs with prod Rust change must fail closed with exit 2:\n{}",
    combined_output(&out_zero_prs)
  );
  assert!(
    combined_output(&out_zero_prs).contains("0 件"),
    "expected 0 PRs reason:\n{}",
    combined_output(&out_zero_prs)
  );

  // 3. Malformed JSON response must fail closed with exit 2.
  let out_bad_json = repo
    .xtask_cmd(&["formal-evidence", "--merge-group-base", &base_sha])
    .env("PATH", &path_env)
    .env("GITHUB_REPOSITORY", "ideo-plus/fraktory")
    .env("GH_STUB_BODY", "{not-an-array}")
    .output()
    .expect("merge-group bad json");
  assert_eq!(out_bad_json.status.code(), Some(2), "non-array JSON must fail closed");

  // 4. Missing GITHUB_REPOSITORY must fail closed with exit 2.
  let out_no_repo = repo
    .xtask_cmd(&["formal-evidence", "--merge-group-base", &base_sha])
    .env("PATH", &path_env)
    .env_remove("GITHUB_REPOSITORY")
    .env("GH_STUB_BODY", "[]")
    .output()
    .expect("merge-group no repo");
  assert_eq!(out_no_repo.status.code(), Some(2), "missing GITHUB_REPOSITORY must fail closed");

  // 5. PR returned with valid strict 4-category declaration passes (exit 0).
  let valid_json = r#"[{"number": 113, "body": "Lean 対象外: thin-delegation-only | `crates/fraktory-demo/src/uncovered.rs:1` | thin wrapper only | 代替検証: `crates/fraktory-demo/tests/demo_mbt.rs`"}]"#;
  let out_valid = repo
    .xtask_cmd(&["formal-evidence", "--merge-group-base", &base_sha])
    .env("PATH", &path_env)
    .env("GITHUB_REPOSITORY", "ideo-plus/fraktory")
    .env("GH_STUB_BODY", valid_json)
    .output()
    .expect("merge-group valid pr");
  assert!(out_valid.status.success(), "valid merge_group PR declaration must pass:\n{}", combined_output(&out_valid));
}

#[test]
fn merge_group_formal_evidence_falls_back_to_commit_subject_pr_and_fails_closed_when_unavailable() {
  let repo = TempRepo::new("merge-group-fallback");
  let base_sha =
    String::from_utf8(git_cmd().args(["rev-parse", "HEAD"]).current_dir(&repo.dir).output().expect("rev-parse").stdout)
      .expect("utf8")
      .trim()
      .to_owned();

  run_ok(git_cmd().args(["checkout", "-q", "-b", "merge-group-squash"]).current_dir(&repo.dir), "checkout squash");
  repo.write_file("crates/fraktory-demo/src/uncovered.rs", "pub fn mg_sq() -> u32 { 7 }\n");
  run_ok(git_cmd().args(["add", "-A"]).current_dir(&repo.dir), "git add");
  run_ok(
    git_cmd()
      .args(["-c", "commit.gpgsign=false", "commit", "-q", "-m", "feat(demo): squash commit (#114)"])
      .current_dir(&repo.dir),
    "commit squash",
  );

  let bin_dir = repo.dir.join("bin");
  fs::create_dir_all(&bin_dir).expect("mkdir bin");
  let gh_stub = bin_dir.join("gh");
  write_executable(
    &gh_stub,
    r#"#!/bin/sh
endpoint=$2
case "$endpoint" in
  */commits/*/pulls)
    printf '[]'
    ;;
  */pulls/114)
    if [ -n "$GH_PR_FAIL" ]; then
      echo "HTTP 500 Internal Server Error" >&2
      exit 1
    fi
    printf '%s' "$GH_PR_BODY"
    ;;
  *)
    echo "unexpected endpoint: $endpoint" >&2
    exit 1
    ;;
esac
"#,
  );
  let path_env = format!("{}:{}", bin_dir.display(), env::var("PATH").unwrap_or_default());

  // 1. commits/{sha}/pulls returns [] -> falls back to subject (#114) -> pulls/114 succeeds and passes.
  let valid_pr = r#"{"number": 114, "body": "Lean 対象外: thin-delegation-only | `crates/fraktory-demo/src/uncovered.rs:1` | thin wrapper only | 代替検証: `crates/fraktory-demo/tests/demo_mbt.rs`"}"#;
  let out_ok = repo
    .xtask_cmd(&["formal-evidence", "--merge-group-base", &base_sha])
    .env("PATH", &path_env)
    .env("GITHUB_REPOSITORY", "ideo-plus/fraktory")
    .env("GH_PR_BODY", valid_pr)
    .env_remove("MERGE_GROUP_HEAD_REF")
    .output()
    .expect("merge-group fallback ok");
  assert!(out_ok.status.success(), "subject fallback to pulls/114 must pass:\n{}", combined_output(&out_ok));

  // 2. Fallback pulls/114 API failure still fails closed with exit 2.
  let out_api_fail = repo
    .xtask_cmd(&["formal-evidence", "--merge-group-base", &base_sha])
    .env("PATH", &path_env)
    .env("GITHUB_REPOSITORY", "ideo-plus/fraktory")
    .env("GH_PR_FAIL", "1")
    .env_remove("MERGE_GROUP_HEAD_REF")
    .output()
    .expect("merge-group fallback api fail");
  assert_eq!(out_api_fail.status.code(), Some(2), "fallback API error must fail closed with exit 2");
}
