//! `cargo xtask check`: runs the pre-PR Rust checks that work inside the `fraktor-rs` Spark image.
//!
//! On a local Mac with `heavy-queue-remote-check` installed, this delegates to
//! `heavy-queue-remote-check`, which sends the committed `HEAD` to Spark (or falls back to the
//! Mac's `heavy-queue` with `HQRC_LOCAL=1`). When `HQRC_LOCAL=1`, inside `CI`, or when
//! `heavy-queue-remote-check` is absent, this runs the checks directly in place and never invokes
//! `heavy-queue-remote-check`.

use std::{
  env,
  path::PathBuf,
  process::{Command, ExitCode},
};

use crate::{
  quint_verify::{absolutize, exit_code, find_on_path, is_ci, is_executable},
  workflow_triggers,
};

const USAGE: &str = "使い方: cargo xtask check [--priority <kind>:#<issue>]";
const REMOTE_CHECK_ENV: &str = "FRAKTORY_REMOTE_CHECK";
const HQRC_LOCAL_ENV: &str = "HQRC_LOCAL";
const HQRC_JOBS_ENV: &str = "HQRC_JOBS";
const CARGO_BUILD_JOBS_ENV: &str = "CARGO_BUILD_JOBS";

/// Where `cargo xtask check` executes the checks.
#[derive(Debug, PartialEq, Eq)]
enum Mode {
  Remote(PathBuf),
  Local,
}

/// One local check command run by `cargo xtask check`.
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
  Step { name: "Pre-push hook", program: "bash", args: &["scripts/test-pre-push.sh"], is_cargo: false },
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

/// Runs `cargo xtask check`, forwarding to `heavy-queue-remote-check` on local Macs unless
/// `HQRC_LOCAL=1` or `CI` is set.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let mode = decide_mode(is_hqrc_local(), is_ci(), find_remote_check());
  match mode {
    | Mode::Remote(bin) => run_remote(&bin, args),
    | Mode::Local => run_local(args),
  }
}

fn decide_mode(hqrc_local: bool, ci: bool, remote_check: Option<PathBuf>) -> Mode {
  if hqrc_local || ci {
    return Mode::Local;
  }
  match remote_check {
    | Some(bin) => Mode::Remote(bin),
    | None => Mode::Local,
  }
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

fn run_remote(bin: &PathBuf, args: &[String]) -> ExitCode {
  let mut cmd = Command::new(bin);
  cmd.args(args);
  match cmd.status() {
    | Ok(status) => exit_code(status),
    | Err(error) => {
      eprintln!("heavy-queue-remote-check を起動できない（{}）: {error}", bin.display());
      ExitCode::FAILURE
    },
  }
}

fn run_local(args: &[String]) -> ExitCode {
  if !args.is_empty() {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  }
  let hqrc_jobs = env::var(HQRC_JOBS_ENV).ok();
  let existing_jobs = env::var(CARGO_BUILD_JOBS_ENV).ok();
  let jobs = cargo_jobs_override(hqrc_jobs.as_deref(), existing_jobs.as_deref());

  for step in STEPS {
    eprintln!("==> {}", step.name);
    let mut cmd = Command::new(step.program);
    cmd.args(step.args);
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

  #[test]
  fn hqrc_local_always_runs_locally() {
    assert_eq!(decide_mode(true, false, Some(PathBuf::from("/bin/hqrc"))), Mode::Local);
  }

  #[test]
  fn ci_always_runs_locally() {
    assert_eq!(decide_mode(false, true, Some(PathBuf::from("/bin/hqrc"))), Mode::Local);
  }

  #[test]
  fn local_with_remote_check_delegates_to_remote() {
    assert_eq!(decide_mode(false, false, Some(PathBuf::from("/bin/hqrc"))), Mode::Remote(PathBuf::from("/bin/hqrc")));
  }

  #[test]
  fn local_without_remote_check_runs_locally() {
    assert_eq!(decide_mode(false, false, None), Mode::Local);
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
