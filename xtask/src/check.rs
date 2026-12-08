//! `cargo xtask check`: host-orchestrated, Fail-Closed pre-PR and pre-push verification gate.
//!
//! Pure phase selection and Fail-Closed execution mode decisions live in
//! `fraktory_tool_decision::local_gate::{plan, mode}`.
//!
//! Host orchestration (outside any `heavy-queue` slot):
//! - Checks `.githooks/pre-push` installation on non-CI local Macs.
//! - Phase 1 (`rust_fast`): delegates to `heavy-queue-remote-check` (Spark) or Mac `heavy-queue run --`
//!   with `--phase1`.
//! - Phase 2 (`quint_check` / `mbt` / `quint_verify`): `val invariant` reserved check, `check-model`,
//!   MBT (`*_mbt`), and Apalache `verify-model` (`heavy-queue-quint-verify` or `--kind apalache`).
//! - Phase 3 (`lean_check_generated` / `lean_build`): `quint-lean check`, `verify-lean check-generated`,
//!   `lean-build`, and `quint-lean itf` under `--kind lean`.
//! - Phase 4 (`veil`): `veil-check` under `--kind lean` with resolved `elan` bin directory.
//! - Formal evidence (`formal_evidence`): strict 4-category `Lean 対象外` + `docs/lean-allowlist.tsv`.

use std::{
  env, fs,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use fraktory_tool_decision::local_gate::{
  mode::{self, ExecutionMode, ModeInput, RejectReason},
  plan::{self, Plan},
};

use crate::{
  evidence, quint_lean,
  quint_verify::{
    absolutize, exit_code, find_heavy_queue, find_on_path, is_ci_env_set, is_executable, is_github_actions,
    is_guard_env_spoofed, is_heavy_queue_held,
  },
  weekly, workflow_triggers,
};

const USAGE: &str =
  "使い方: cargo xtask check [--priority <kind>:#<issue>] [--pre-push | --phase1 | --all] [--base <ref>]";
const REMOTE_CHECK_ENV: &str = "FRAKTORY_REMOTE_CHECK";
const HQRC_LOCAL_ENV: &str = "HQRC_LOCAL";
const HQRC_JOBS_ENV: &str = "HQRC_JOBS";
const CARGO_BUILD_JOBS_ENV: &str = "CARGO_BUILD_JOBS";

/// Parsed CLI options for `cargo xtask check`.
#[derive(Debug, PartialEq, Eq)]
struct Options<'a> {
  priority: Option<&'a str>,
  phase1: bool,
  pre_push: bool,
  all: bool,
  base: Option<&'a str>,
}

/// One Phase 1 fast Rust/script check command.
struct Step {
  name: &'static str,
  program: &'static str,
  args: &'static [&'static str],
  is_cargo: bool,
}

const STEPS: &[Step] = &[
  Step { name: "Rust formatting", program: "cargo", args: &["fmt", "--all", "--check"], is_cargo: false },
  Step {
    name: "Clippy",
    program: "cargo",
    args: &["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
    is_cargo: true,
  },
  Step {
    name: "Workspace tests (non-Quint)",
    program: "cargo",
    args: &["test", "--workspace", "--locked", "--", "--skip", "_match_model", "--skip", "_matches_model"],
    is_cargo: true,
  },
  Step { name: "Requirement trace", program: "bash", args: &["scripts/trace-requirements.sh"], is_cargo: true },
  Step {
    name: "Requirement trace negative controls",
    program: "bash",
    args: &["scripts/test-trace-requirements.sh"],
    is_cargo: true,
  },
  Step {
    name: "Attractor spec sections",
    program: "bash",
    args: &["scripts/attractor-spec-sections.sh"],
    is_cargo: false,
  },
  Step {
    name: "TAKT generated files",
    program: "node",
    args: &["scripts/takt-generate.mjs", "--check"],
    is_cargo: false,
  },
  Step { name: "TAKT merge-pr", program: "bash", args: &["scripts/takt/test-merge-pr.sh"], is_cargo: true },
  Step {
    name: "Quint model mutation change detection",
    program: "bash",
    args: &["scripts/test-mutate-model-changes.sh"],
    is_cargo: true,
  },
];

/// Runs `cargo xtask check`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let Ok(options) = parse_args(args) else {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  };

  let root = match quint_lean::repository_root() {
    | Ok(dir) => dir,
    | Err(error) => {
      eprintln!("{error}");
      return ExitCode::from(2);
    },
  };

  let changed_files = if options.phase1 {
    Vec::new()
  } else {
    match evidence::collect_changed_files(&root, options.base) {
      | Ok(files) => files,
      | Err(error) => {
        eprintln!("変更ファイル一覧を取得できない: {error}");
        return ExitCode::from(2);
      },
    }
  };
  let listing: Vec<u8> = changed_files.iter().flat_map(|p| p.bytes().chain([0])).collect();
  let planned = plan::decide(&listing, options.all, options.pre_push);

  let remote_check = find_remote_check();
  let heavy_queue = find_heavy_queue();
  let github_actions = is_github_actions();
  let needs_formal_tools = !options.phase1 && planned.needs_formal_tools();
  let missing_tools = if needs_formal_tools { find_missing_formal_tools(&planned) } else { Vec::new() };

  let mode_input = ModeInput {
    github_actions,
    ci_env_set: is_ci_env_set(),
    guard_env_spoofed: is_guard_env_spoofed(None),
    hqrc_local: is_hqrc_local(),
    phase1_only: options.phase1,
    heavy_queue_held: is_heavy_queue_held(),
    has_remote_check: remote_check.is_some(),
    has_heavy_queue: heavy_queue.is_some(),
    needs_formal_tools,
    has_required_tools: missing_tools.is_empty(),
  };

  match mode::decide(&mode_input) {
    | ExecutionMode::Reject(reason) => {
      report_rejection(reason, &missing_tools);
      ExitCode::from(2)
    },
    | ExecutionMode::Phase1Direct => run_phase1_direct(&root),
    | ExecutionMode::Phase1HeavyQueue => {
      let Some(hq) = heavy_queue.as_deref() else {
        report_rejection(RejectReason::MissingHeavyQueue, &[]);
        return ExitCode::from(2);
      };
      run_phase1_in_heavy_queue(hq, options.priority)
    },
    | ExecutionMode::DirectCi => {
      if options.phase1 {
        return run_phase1_direct(&root);
      }
      run_orchestrated(&root, &planned, &changed_files, &options, None, None, true)
    },
    | ExecutionMode::HostOrchestrateSpark => {
      if let Err(code) = check_pre_push_hook_installed(&root) {
        return code;
      }
      run_orchestrated(
        &root,
        &planned,
        &changed_files,
        &options,
        remote_check.as_deref(),
        heavy_queue.as_deref(),
        false,
      )
    },
    | ExecutionMode::HostOrchestrateLocal => {
      if let Err(code) = check_pre_push_hook_installed(&root) {
        return code;
      }
      run_orchestrated(&root, &planned, &changed_files, &options, None, heavy_queue.as_deref(), false)
    },
  }
}

fn parse_args(args: &[String]) -> Result<Options<'_>, ()> {
  let mut options = Options { priority: None, phase1: false, pre_push: false, all: false, base: None };
  let mut i = 0;
  while i < args.len() {
    match args[i].as_str() {
      | "--priority" => {
        if options.priority.is_some() || i + 1 >= args.len() || args[i + 1].is_empty() {
          return Err(());
        }
        options.priority = Some(args[i + 1].as_str());
        i += 2;
      },
      | "--base" => {
        if options.base.is_some() || i + 1 >= args.len() || args[i + 1].is_empty() {
          return Err(());
        }
        options.base = Some(args[i + 1].as_str());
        i += 2;
      },
      | "--phase1" => {
        options.phase1 = true;
        i += 1;
      },
      | "--pre-push" => {
        options.pre_push = true;
        i += 1;
      },
      | "--all" => {
        options.all = true;
        i += 1;
      },
      | other => {
        if let Some(value) = other.strip_prefix("--priority=") {
          if options.priority.is_some() || value.is_empty() {
            return Err(());
          }
          options.priority = Some(value);
          i += 1;
        } else if let Some(value) = other.strip_prefix("--base=") {
          if options.base.is_some() || value.is_empty() {
            return Err(());
          }
          options.base = Some(value);
          i += 1;
        } else {
          return Err(());
        }
      },
    }
  }
  if options.phase1 && (options.pre_push || options.all) {
    return Err(());
  }
  Ok(options)
}

fn report_rejection(reason: RejectReason, missing_tools: &[&'static str]) {
  match reason {
    | RejectReason::SpoofedCi => {
      eprintln!(
        "Fail Closed: GITHUB_ACTIONS=true が未設定のまま CI 環境変数が指定されています。ローカルで CI 迂回はできません。"
      );
    },
    | RejectReason::SpoofedGuardEnv => {
      eprintln!(
        "Fail Closed: 内部ガード環境変数（FRAKTORY_CHECK_QUEUED / FRAKTORY_APALACHE_SLOT / FRAKTORY_LEAN_SLOT / 空の FRAKTORY_HEAVY_QUEUE）の手打ち迂回は禁止されています。"
      );
    },
    | RejectReason::NestedHeavyQueue => {
      eprintln!(
        "Fail Closed: heavy-queue の札の内側から `cargo xtask check` 全体を起動すると `--kind apalache` / `--kind lean` が入れ子禁止で失敗します。札の外から実行してください。"
      );
    },
    | RejectReason::MissingHeavyQueue => {
      eprintln!(
        "Fail Closed: heavy-queue が見つかりません。ローカル実行では heavy-queue が必須です（フォールバック実行は禁止）。"
      );
    },
    | RejectReason::MissingFormalTools => {
      eprintln!(
        "Fail Closed: 変更差分に対応する形式検証の道具が見つかりません（スキップせず停止します）: {}",
        missing_tools.join(", ")
      );
    },
  }
}

fn check_pre_push_hook_installed(root: &Path) -> Result<(), ExitCode> {
  // Check core.hooksPath first if configured.
  let hooks_path_out = Command::new("git").args(["config", "--get", "core.hooksPath"]).current_dir(root).output().ok();
  if let Some(out) = hooks_path_out {
    if out.status.success() {
      let raw = String::from_utf8_lossy(&out.stdout).trim().to_owned();
      if !raw.is_empty() {
        let hook = if Path::new(&raw).is_absolute() {
          PathBuf::from(&raw).join("pre-push")
        } else {
          root.join(&raw).join("pre-push")
        };
        if is_valid_pre_push_hook(&hook) {
          return Ok(());
        }
        eprintln!(
          "Fail Closed: core.hooksPath={} に有効な pre-push フックがありません。`git config --unset core.hooksPath && mise run install-hooks` で導入してください。",
          raw
        );
        return Err(ExitCode::from(2));
      }
    }
  }

  let common_dir_out =
    Command::new("git").args(["rev-parse", "--path-format=absolute", "--git-common-dir"]).current_dir(root).output();
  let Ok(out) = common_dir_out else {
    eprintln!("Fail Closed: git common-dir を取得できません。");
    return Err(ExitCode::from(2));
  };
  if !out.status.success() {
    eprintln!("Fail Closed: git リポジトリの hooks ディレクトリを確認できません。");
    return Err(ExitCode::from(2));
  }
  let hook = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("hooks/pre-push");
  if is_valid_pre_push_hook(&hook) {
    return Ok(());
  }
  eprintln!(
    "Fail Closed: `.githooks/pre-push` が導入されていません（{}）。\n\
     導入コマンド: `mise run install-hooks`（または `scripts/install-hooks.sh`）",
    hook.display()
  );
  Err(ExitCode::from(2))
}

fn is_valid_pre_push_hook(path: &Path) -> bool {
  if !is_executable(path) {
    return false;
  }
  fs::read_to_string(path).is_ok_and(|content| {
    content.contains("FRAKTORY_ALLOW_PUSH_TO_MAIN") && content.contains("cargo xtask check --pre-push")
  })
}

fn find_missing_formal_tools(planned: &Plan) -> Vec<&'static str> {
  let mut missing = Vec::new();
  if (planned.quint_check || planned.mbt || planned.quint_verify || planned.lean_check_generated || planned.lean_build)
    && !has_quint()
  {
    missing.push("quint");
  }
  if (planned.lean_check_generated || planned.lean_build) && !has_lake() {
    missing.push("lake");
  }
  if planned.lean_check_generated {
    if !has_aeneas_tool("aeneas") {
      missing.push("aeneas");
    }
    if !has_aeneas_tool("charon") {
      missing.push("charon");
    }
  }
  if planned.veil && weekly::resolve_elan_bin_dir().is_none() {
    missing.push("elan");
  }
  missing
}

fn has_aeneas_tool(name: &str) -> bool {
  if find_on_path(name).is_some() {
    return true;
  }
  if find_on_path("mise").is_some() {
    if let Some(home) = env::var_os("HOME") {
      let aeneas_root = PathBuf::from(home).join(".local/share/mise/installs/github-aeneas-verif-aeneas");
      if let Ok(entries) = fs::read_dir(aeneas_root) {
        for entry in entries.flatten() {
          let base = entry.path();
          if is_executable(&base.join(name)) || is_executable(&base.join("bin").join(name)) {
            return true;
          }
        }
      }
    }
  }
  false
}

fn has_quint() -> bool {
  if find_on_path("quint").is_some() {
    return true;
  }
  if find_on_path("mise").is_some() {
    return Command::new("mise").args(["which", "quint"]).output().is_ok_and(|out| out.status.success());
  }
  false
}

fn has_lake() -> bool {
  if find_on_path("lake").is_some() {
    return true;
  }
  if find_on_path("mise").is_some() {
    if let Some(home) = env::var_os("HOME") {
      let mise_lean_root = PathBuf::from(home).join(".local/share/mise/installs/github-leanprover-lean4");
      if let Ok(entries) = fs::read_dir(mise_lean_root) {
        for entry in entries.flatten() {
          if is_executable(&entry.path().join("bin/lake")) {
            return true;
          }
        }
      }
    }
  }
  false
}

fn is_hqrc_local() -> bool {
  env::var_os(HQRC_LOCAL_ENV).is_some_and(|value| value == "1")
}

fn find_remote_check() -> Option<PathBuf> {
  if let Some(explicit) = env::var_os(REMOTE_CHECK_ENV) {
    if explicit.is_empty() {
      return None;
    }
    let path = absolutize(PathBuf::from(explicit));
    return is_executable(&path).then_some(path);
  }
  if let Some(home) = env::var_os("HOME") {
    let local = absolutize(PathBuf::from(home).join(".local/bin/heavy-queue-remote-check"));
    if is_executable(&local) {
      return Some(local);
    }
  }
  find_on_path("heavy-queue-remote-check")
}

fn cargo_jobs_override(hqrc_jobs: Option<&str>, existing_cargo_jobs: Option<&str>) -> Option<String> {
  if existing_cargo_jobs.is_some_and(|value| !value.trim().is_empty()) {
    return None;
  }
  let value = hqrc_jobs?.trim();
  if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) && value != "0" {
    Some(value.to_owned())
  } else {
    None
  }
}

fn run_remote_phase1(bin: &Path, priority: Option<&str>) -> ExitCode {
  let mut cmd = Command::new(bin);
  if let Some(value) = priority {
    cmd.args(["--priority", value]);
  }
  match cmd.status() {
    | Ok(status) => exit_code(status),
    | Err(error) => {
      eprintln!("heavy-queue-remote-check を起動できない（{}）: {error}", bin.display());
      ExitCode::FAILURE
    },
  }
}

fn run_phase1_in_heavy_queue(hq: &Path, priority: Option<&str>) -> ExitCode {
  let exe = match env::current_exe() {
    | Ok(path) => path,
    | Err(error) => {
      eprintln!("xtask の実行ファイルパスを取得できない: {error}");
      return ExitCode::FAILURE;
    },
  };
  let mut cmd = Command::new(hq);
  cmd.arg("run");
  if let Some(value) = priority {
    cmd.args(["--priority", value]);
  }
  cmd.arg("--");
  cmd.arg(&exe);
  cmd.args(["check", "--phase1"]);
  cmd.env(HQRC_LOCAL_ENV, "1");
  match cmd.status() {
    | Ok(status) => exit_code(status),
    | Err(error) => {
      eprintln!("heavy-queue を起動できない（{}）: {error}", hq.display());
      ExitCode::FAILURE
    },
  }
}

fn run_orchestrated(
  root: &Path,
  planned: &Plan,
  changed_files: &[String],
  options: &Options<'_>,
  remote_check: Option<&Path>,
  heavy_queue: Option<&Path>,
  direct_ci: bool,
) -> ExitCode {
  if let Err(error) = env::set_current_dir(root) {
    eprintln!("リポジトリのルートへ移動できない（{}）: {error}", root.display());
    return ExitCode::from(2);
  }

  if planned.rust_fast {
    eprintln!("==> Phase 1: Rust / fast checks");
    let phase1_code = if direct_ci {
      run_phase1_direct(root)
    } else if let Some(bin) = remote_check {
      run_remote_phase1(bin, options.priority)
    } else if let Some(hq) = heavy_queue {
      run_phase1_in_heavy_queue(hq, options.priority)
    } else {
      report_rejection(RejectReason::MissingHeavyQueue, &[]);
      return ExitCode::from(2);
    };
    if phase1_code != ExitCode::SUCCESS {
      return phase1_code;
    }
  }

  if planned.quint_check {
    eprintln!("==> Phase 2a: Quint reserved keyword & typecheck");
    if let Err(message) = evidence::check_reserved_in_dir(&root.join("models")) {
      eprintln!("{message}");
      return ExitCode::from(2);
    }
    let code = run_queued(root, heavy_queue, None, direct_ci, "mise", &["run", "check-model"]);
    if code != ExitCode::SUCCESS {
      return code;
    }
  }

  if planned.mbt {
    eprintln!("==> Phase 2b: Model-Based Tests (MBT)");
    let code = run_queued(root, heavy_queue, None, direct_ci, "mise", &["run", "test-model"]);
    if code != ExitCode::SUCCESS {
      return code;
    }
  }

  if planned.quint_verify {
    eprintln!("==> Phase 2c: Quint model verification (Apalache)");
    let code = crate::quint_verify::run_verify_model();
    if code != ExitCode::SUCCESS {
      return code;
    }
  }

  if planned.lean_check_generated {
    eprintln!("==> Phase 3a: Lean generated sync (quint-lean check & verify-lean check-generated)");
    let code = run_queued(root, heavy_queue, Some("lean"), direct_ci, "mise", &["run", "quint-lean", "check"]);
    if code != ExitCode::SUCCESS {
      return code;
    }
    let code =
      run_queued(root, heavy_queue, Some("lean"), direct_ci, "mise", &["run", "verify-lean", "check-generated"]);
    if code != ExitCode::SUCCESS {
      return code;
    }
  }

  if planned.lean_build {
    eprintln!("==> Phase 3b: Lean proof build & quint-lean ITF verification");
    let code = run_queued(root, heavy_queue, Some("lean"), direct_ci, "mise", &["run", "lean-build"]);
    if code != ExitCode::SUCCESS {
      return code;
    }
    let code = run_queued(root, heavy_queue, Some("lean"), direct_ci, "mise", &["run", "quint-lean", "itf"]);
    if code != ExitCode::SUCCESS {
      return code;
    }
  }

  if planned.veil {
    eprintln!("==> Phase 4: Veil full-state check (value_rules.qnt)");
    let veil_args = vec!["models/attractor/value_rules.qnt".to_owned(), "valueRulesInvariant".to_owned()];
    let code = weekly::run_veil(&veil_args);
    if code != ExitCode::SUCCESS {
      return code;
    }
  }

  if planned.formal_evidence {
    eprintln!("==> Formal verification evidence check");
    let pr_body = env::var_os("PR_BODY_FILE").filter(|v| !v.is_empty()).map(PathBuf::from);
    let code = evidence::check_evidence_for_files(root, changed_files, pr_body.as_deref(), options.base);
    if code != ExitCode::SUCCESS {
      return code;
    }
  }

  ExitCode::SUCCESS
}

fn run_queued(
  root: &Path,
  heavy_queue: Option<&Path>,
  kind: Option<&str>,
  direct_ci: bool,
  program: &str,
  args: &[&str],
) -> ExitCode {
  let mut cmd = if direct_ci {
    let mut c = Command::new(program);
    c.args(args);
    c
  } else {
    let Some(hq) = heavy_queue else {
      report_rejection(RejectReason::MissingHeavyQueue, &[]);
      return ExitCode::from(2);
    };
    let mut c = Command::new(hq);
    c.arg("run");
    if let Some(k) = kind {
      c.args(["--kind", k]);
    }
    c.arg("--");
    c.arg(program);
    c.args(args);
    c
  };
  cmd.current_dir(root);
  match cmd.status() {
    | Ok(status) => exit_code(status),
    | Err(error) => {
      eprintln!("{program} を起動できない: {error}");
      ExitCode::from(2)
    },
  }
}

fn run_phase1_direct(root: &Path) -> ExitCode {
  if let Err(error) = env::set_current_dir(root) {
    eprintln!("リポジトリのルートへ移動できない（{}）: {error}", root.display());
    return ExitCode::FAILURE;
  }

  let hqrc_jobs = env::var(HQRC_JOBS_ENV).ok();
  let existing_jobs = env::var(CARGO_BUILD_JOBS_ENV).ok();
  let jobs = cargo_jobs_override(hqrc_jobs.as_deref(), existing_jobs.as_deref());

  for step in STEPS {
    eprintln!("==> {}", step.name);
    let mut cmd = Command::new(step.program);
    cmd.args(step.args).current_dir(root);
    if step.is_cargo {
      if let Some(ref value) = jobs {
        cmd.env(CARGO_BUILD_JOBS_ENV, value);
      }
    }
    match cmd.status() {
      | Ok(status) if status.success() => {},
      | Ok(status) => {
        eprintln!("検査が失敗した（{}）", step.name);
        return exit_code(status);
      },
      | Err(error) => {
        eprintln!("{} を起動できない（{}）: {error}", step.program, step.name);
        return ExitCode::FAILURE;
      },
    }
  }

  eprintln!("==> Review Thread Resolution triggers");
  workflow_triggers::run(&[])
}

#[cfg(test)]
mod tests {
  use super::*;

  fn vec_str(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
  }

  #[test]
  fn parse_args_accepts_priority_and_mode_flags() {
    assert_eq!(
      parse_args(&vec_str(&[])),
      Ok(Options { priority: None, phase1: false, pre_push: false, all: false, base: None })
    );
    assert_eq!(
      parse_args(&vec_str(&["--priority", "bug:#1"])),
      Ok(Options { priority: Some("bug:#1"), phase1: false, pre_push: false, all: false, base: None })
    );
    assert_eq!(
      parse_args(&vec_str(&["--priority=bug:#1", "--all"])),
      Ok(Options { priority: Some("bug:#1"), phase1: false, pre_push: false, all: true, base: None })
    );
    assert_eq!(
      parse_args(&vec_str(&["--pre-push"])),
      Ok(Options { priority: None, phase1: false, pre_push: true, all: false, base: None })
    );
    assert_eq!(
      parse_args(&vec_str(&["--phase1"])),
      Ok(Options { priority: None, phase1: true, pre_push: false, all: false, base: None })
    );
    assert_eq!(parse_args(&vec_str(&["--phase1", "--pre-push"])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--phase1", "--all"])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--priority"])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--priority", ""])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--priority="])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--unknown"])), Err(()));
  }

  #[test]
  fn cargo_jobs_uses_hqrc_jobs_when_unset() {
    assert_eq!(cargo_jobs_override(Some("4"), None), Some("4".to_owned()));
    assert_eq!(cargo_jobs_override(Some("4"), Some("2")), None);
    assert_eq!(cargo_jobs_override(Some("0"), None), None);
    assert_eq!(cargo_jobs_override(Some("abc"), None), None);
    assert_eq!(cargo_jobs_override(None, None), None);
  }
}
