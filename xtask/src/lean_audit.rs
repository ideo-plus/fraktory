//! `cargo xtask lean-audit`: audits axioms used across Lean proof modules.
//!
//! All classification and verdict decisions live in `fraktory_tool_decision::local_gate::lean_audit`.
//! This module invokes `env -u CI lake env lean --stdin` (protected by `heavy-queue --kind lean` locally),
//! parses the structured axiom report, and fails closed on `sorryAx`, compiler-trust axioms, hand-written
//! `axiom` declarations, unlisted custom axioms, zero checked theorems, or malformed output.

use std::{
  fs,
  io::Write,
  path::{Path, PathBuf},
  process::{Command, ExitCode, Stdio},
};

use fraktory_tool_decision::local_gate::lean_audit::{
  classify_axiom, decide, is_axiom_allowed, AxiomKind, LeanAuditInput, LeanAuditOutcome,
};

use crate::{quint_lean::repository_root, quint_verify};

const USAGE: &str = "使い方: cargo xtask lean-audit [--file <path> | --controls]";
const LEAN_DIR: &str = "verification/lean";

/// Minimal module-scoped allowlist for Aeneas-generated external FFI boundary declarations.
/// Hand-written `axiom` declarations inside proof modules are NEVER allowlisted.
const ALLOWLISTED_BOUNDARY_AXIOMS: &[(&str, &str)] = &[
  // verification/lean/FraktoryVerification/Attractor/NodeId.lean:
  // Aeneas external declarations for `core::str::as_bytes` and `String::from(&str)`,
  // explicitly parameterized as hypotheses `hb` / `hfrom` in `NodeId.parse_spec` / `NodeId.parse_err`.
  ("FraktoryVerification.Attractor.NodeId", "fraktory_domain.core.str.Str.as_bytes"),
  ("FraktoryVerification.Attractor.NodeId", "fraktory_domain.alloc.string.String.Insts.CoreConvertFromShared0Str.from"),
];

const PROJECT_AUDIT_SCRIPT: &str = r#"import FraktoryVerification
import Lean

open Lean

#eval show CoreM Unit from do
  let env ← getEnv
  let mut checked : Nat := 0
  for idx in [:env.header.moduleNames.size] do
    let modName := env.header.moduleNames[idx]!
    let modStr := modName.toString
    if modStr.startsWith "FraktoryVerification.Attractor."
        || modStr.startsWith "FraktoryVerification.Tooling."
        || modStr.startsWith "FraktoryVerification.Quint." then
      let modData := env.header.moduleData[idx]!
      for cinfo in modData.constants do
        match cinfo with
        | .axiomInfo _ =>
          IO.println s!"DECLARED_AXIOM\t{modStr}\t{cinfo.name}"
        | .thmInfo _ =>
          checked := checked + 1
          let axioms ← collectAxioms cinfo.name
          let axList := String.intercalate "," (axioms.toList.map Name.toString)
          IO.println s!"THEOREM\t{modStr}\t{cinfo.name}\t{axList}"
        | _ => pure ()
  IO.println s!"AUDIT_END\t{checked}"
"#;

const FILE_AUDIT_FOOTER: &str = r#"
section FraktoryLeanAuditInternal
open Lean in
#eval show CoreM Unit from do
  let env ← getEnv
  let mut checked : Nat := 0
  for (name, cinfo) in env.constants.map₂.toList do
    match cinfo with
    | .axiomInfo _ =>
      IO.println s!"DECLARED_AXIOM\t<file>\t{name}"
    | .thmInfo _ =>
      checked := checked + 1
      let axioms ← collectAxioms name
      let axList := String.intercalate "," (axioms.toList.map Name.toString)
      IO.println s!"THEOREM\t<file>\t{name}\t{axList}"
    | _ => pure ()
  IO.println s!"AUDIT_END\t{checked}"
end FraktoryLeanAuditInternal
"#;

/// Runs `cargo xtask lean-audit`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  enum Mode {
    Project,
    File(PathBuf),
    Controls,
  }
  let mode = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
    | [] => Mode::Project,
    | ["--file", path] if !path.is_empty() => Mode::File(PathBuf::from(path)),
    | ["--controls"] => Mode::Controls,
    | _ => {
      eprintln!("{USAGE}");
      return ExitCode::from(2);
    },
  };
  if let Some(code) = quint_verify::enter_lean_slot("lean-audit", args) {
    return code;
  }
  let root = match repository_root() {
    | Ok(dir) => dir,
    | Err(error) => {
      eprintln!("{error}");
      return ExitCode::from(2);
    },
  };
  let lean_dir = root.join(LEAN_DIR);
  match mode {
    | Mode::Project => audit_script(&lean_dir, PROJECT_AUDIT_SCRIPT, "FraktoryVerification"),
    | Mode::File(path) => match fs::read_to_string(&path) {
      | Ok(content) => {
        let script = format!("import Lean\n{content}\n{FILE_AUDIT_FOOTER}");
        audit_script(&lean_dir, &script, &path.display().to_string())
      },
      | Err(error) => {
        eprintln!("lean-audit: {} を読めない: {error}", path.display());
        ExitCode::from(2)
      },
    },
    | Mode::Controls => run_controls(&lean_dir),
  }
}

struct AuditReport {
  input: LeanAuditInput,
  violations: Vec<String>,
}

fn is_allowlisted(module: &str, axiom: &str) -> bool {
  ALLOWLISTED_BOUNDARY_AXIOMS.iter().any(|&(m, a)| m == module && a == axiom)
}

fn record_theorem_axioms(
  module: &str,
  theorem: &str,
  axioms_csv: &str,
  sorry_count: &mut u32,
  compiler_trust_count: &mut u32,
  disallowed_custom_count: &mut u32,
  violations: &mut Vec<String>,
) {
  if axioms_csv.is_empty() {
    return;
  }
  for axiom in axioms_csv.split(',') {
    let kind = classify_axiom(axiom.as_bytes());
    if is_axiom_allowed(kind, is_allowlisted(module, axiom)) {
      continue;
    }
    match kind {
      | AxiomKind::Sorry => {
        *sorry_count = sorry_count.saturating_add(1);
        violations.push(format!("sorryAx を検知: {module} :: {theorem}"));
      },
      | AxiomKind::CompilerTrust => {
        *compiler_trust_count = compiler_trust_count.saturating_add(1);
        violations.push(format!("コンパイラ信頼公理を検知: {module} :: {theorem} -> {axiom}"));
      },
      | AxiomKind::Custom => {
        *disallowed_custom_count = disallowed_custom_count.saturating_add(1);
        violations.push(format!("ホワイトリスト外の公理を検知: {module} :: {theorem} -> {axiom}"));
      },
      | AxiomKind::Standard => {},
    }
  }
}

fn parse_audit_output(stdout: &str) -> AuditReport {
  let mut checked_theorems: u32 = 0;
  let mut sorry_count: u32 = 0;
  let mut compiler_trust_count: u32 = 0;
  let mut disallowed_custom_count: u32 = 0;
  let mut parse_error = false;
  let mut saw_end = false;
  let mut violations = Vec::new();

  for line in stdout.lines() {
    if let Some(rest) = line.strip_prefix("DECLARED_AXIOM\t") {
      let mut parts = rest.splitn(2, '\t');
      match (parts.next(), parts.next()) {
        | (Some(module), Some(axiom)) if !module.is_empty() && !axiom.is_empty() => {
          disallowed_custom_count = disallowed_custom_count.saturating_add(1);
          violations.push(format!("手書き axiom 宣言を検知: {module} :: {axiom}"));
        },
        | _ => parse_error = true,
      }
    } else if let Some(rest) = line.strip_prefix("THEOREM\t") {
      let mut parts = rest.splitn(3, '\t');
      match (parts.next(), parts.next(), parts.next()) {
        | (Some(module), Some(theorem), Some(axioms_csv)) if !module.is_empty() && !theorem.is_empty() => {
          checked_theorems = checked_theorems.saturating_add(1);
          record_theorem_axioms(
            module,
            theorem,
            axioms_csv,
            &mut sorry_count,
            &mut compiler_trust_count,
            &mut disallowed_custom_count,
            &mut violations,
          );
        },
        | _ => parse_error = true,
      }
    } else if let Some(rest) = line.strip_prefix("AUDIT_END\t") {
      match rest.trim().parse::<u32>() {
        | Ok(expected) if expected == checked_theorems => saw_end = true,
        | _ => parse_error = true,
      }
    }
  }

  if !saw_end {
    parse_error = true;
  }

  AuditReport {
    input: LeanAuditInput { checked_theorems, sorry_count, compiler_trust_count, disallowed_custom_count, parse_error },
    violations,
  }
}

fn run_lean_stdin(lean_dir: &Path, script: &str) -> Result<String, String> {
  let mut child = Command::new("lake")
    .args(["env", "lean", "--stdin"])
    .current_dir(lean_dir)
    .env_remove("CI")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .map_err(|e| format!("lake env lean を起動できない: {e}"))?;
  if let Some(mut stdin) = child.stdin.take() {
    stdin.write_all(script.as_bytes()).map_err(|e| format!("lake env lean への書き込みに失敗: {e}"))?;
  }
  let output = child.wait_with_output().map_err(|e| format!("lake env lean の待機に失敗: {e}"))?;
  let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
  let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
  if !output.status.success() {
    return Err(format!("lake env lean が失敗しました (exit={:?}):\n{stdout}{stderr}", output.status.code()));
  }
  Ok(stdout)
}

fn evaluate_script(lean_dir: &Path, script: &str) -> Result<(LeanAuditOutcome, AuditReport), String> {
  let stdout = run_lean_stdin(lean_dir, script)?;
  let report = parse_audit_output(&stdout);
  let outcome = decide(&report.input);
  Ok((outcome, report))
}

fn audit_script(lean_dir: &Path, script: &str, label: &str) -> ExitCode {
  let (outcome, report) = match evaluate_script(lean_dir, script) {
    | Ok(res) => res,
    | Err(error) => {
      eprintln!("lean-audit ({label}): {error}");
      return ExitCode::from(2);
    },
  };
  match outcome {
    | LeanAuditOutcome::Passed => {
      println!(
        "lean-audit OK ({label}): {} 定理を監査し、sorryAx・コンパイラ信頼公理・未登録公理は 0 件でした。",
        report.input.checked_theorems
      );
      ExitCode::SUCCESS
    },
    | LeanAuditOutcome::RejectedParseError => {
      eprintln!("lean-audit ({label}): Lean 監査出力を解析できませんでした（Fail Closed）。");
      ExitCode::from(2)
    },
    | LeanAuditOutcome::RejectedNoTheorems => {
      eprintln!("lean-audit ({label}): 監査対象の定理が 0 件でした（Fail Closed）。");
      ExitCode::from(2)
    },
    | LeanAuditOutcome::RejectedSorry
    | LeanAuditOutcome::RejectedCompilerTrust
    | LeanAuditOutcome::RejectedCustomAxiom => {
      eprintln!("lean-audit ({label}): 禁止された公理または手書き axiom を検知しました（{outcome:?}）:");
      for violation in &report.violations {
        eprintln!("  - {violation}");
      }
      ExitCode::from(2)
    },
  }
}

fn run_controls(lean_dir: &Path) -> ExitCode {
  let cases: &[(&str, &str, LeanAuditOutcome)] = &[
    ("clean", "import Lean\ntheorem control_clean : True := trivial\n", LeanAuditOutcome::Passed),
    ("sorry", "import Lean\ntheorem control_sorry : True := by sorry\n", LeanAuditOutcome::RejectedSorry),
    (
      "custom_axiom",
      "import Lean\naxiom control_fake_axiom : True\ntheorem control_uses_axiom : True := control_fake_axiom\n",
      LeanAuditOutcome::RejectedCustomAxiom,
    ),
  ];
  for &(name, body, expected) in cases {
    let script = format!("{body}\n{FILE_AUDIT_FOOTER}");
    match evaluate_script(lean_dir, &script) {
      | Ok((actual, _)) if actual == expected => {
        println!("lean-audit control OK ({name}): {actual:?}");
      },
      | Ok((actual, report)) => {
        eprintln!(
          "lean-audit control FAILED ({name}): 期待={expected:?}、実際={actual:?}、違反={:?}",
          report.violations
        );
        return ExitCode::from(2);
      },
      | Err(error) => {
        eprintln!("lean-audit control ERROR ({name}): {error}");
        return ExitCode::from(2);
      },
    }
  }
  ExitCode::SUCCESS
}
