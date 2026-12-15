//! `cargo xtask check`: the light checks to run locally before opening a pull request.
//!
//! Heavy checks (workspace tests, Quint verification, mutation tests, Lean) run only in pull request CI, so this gate
//! stays fast enough to run on every machine without a shared queue.

use std::{
  fs,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use crate::{
  quint_lean,
  quint_verify::{exit_code, is_executable},
};

const USAGE: &str = "使い方: cargo xtask check";
const PRE_PUSH_SOURCE: &str = ".githooks/pre-push";

/// One light check command.
struct Step {
  name: &'static str,
  program: &'static str,
  args: &'static [&'static str],
}

const STEPS: &[Step] = &[
  Step { name: "Rust formatting", program: "cargo", args: &["fmt", "--all", "--check"] },
  Step {
    name: "Clippy",
    program: "cargo",
    args: &["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
  },
  Step { name: "Attractor spec sections", program: "bash", args: &["scripts/attractor-spec-sections.sh"] },
  Step { name: "TAKT generated files", program: "node", args: &["scripts/takt-generate.mjs", "--check"] },
];

/// Runs `cargo xtask check`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  if !args.is_empty() {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  }

  let root = match quint_lean::repository_root() {
    | Ok(dir) => dir,
    | Err(error) => {
      eprintln!("{error}");
      return ExitCode::from(2);
    },
  };

  if let Err(code) = check_pre_push_hook_installed(&root) {
    return code;
  }

  for step in STEPS {
    eprintln!("==> {}", step.name);
    match Command::new(step.program).args(step.args).current_dir(&root).status() {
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
  ExitCode::SUCCESS
}

fn check_pre_push_hook_installed(root: &Path) -> Result<(), ExitCode> {
  let Ok(expected) = fs::read(root.join(PRE_PUSH_SOURCE)) else {
    eprintln!("{PRE_PUSH_SOURCE} を読めません。");
    return Err(ExitCode::from(2));
  };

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
        if is_current_pre_push_hook(&hook, &expected) {
          return Ok(());
        }
        eprintln!(
          "core.hooksPath={raw} の pre-push フックが {PRE_PUSH_SOURCE} と違います。`git config --unset core.hooksPath && mise run install-hooks` で入れ直してください。"
        );
        return Err(ExitCode::from(2));
      }
    }
  }

  let common_dir_out =
    Command::new("git").args(["rev-parse", "--path-format=absolute", "--git-common-dir"]).current_dir(root).output();
  let Ok(out) = common_dir_out else {
    eprintln!("git common-dir を取得できません。");
    return Err(ExitCode::from(2));
  };
  if !out.status.success() {
    eprintln!("git リポジトリの hooks ディレクトリを確認できません。");
    return Err(ExitCode::from(2));
  }
  let hook = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()).join("hooks/pre-push");
  if is_current_pre_push_hook(&hook, &expected) {
    return Ok(());
  }
  eprintln!(
    "pre-push フック（{}）が入っていないか、{PRE_PUSH_SOURCE} と違います。`mise run install-hooks` で入れ直してください。",
    hook.display()
  );
  Err(ExitCode::from(2))
}

fn is_current_pre_push_hook(path: &Path, expected: &[u8]) -> bool {
  is_executable(path) && fs::read(path).is_ok_and(|content| content == expected)
}
