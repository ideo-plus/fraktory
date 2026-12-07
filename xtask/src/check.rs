//! `cargo xtask check`: runs the pre-PR Rust checks that work inside the `fraktor-rs` Spark image.
//!
//! On a local Mac with `heavy-queue-remote-check` installed, this delegates to
//! `heavy-queue-remote-check`, which sends the committed `HEAD` to Spark (or falls back to the
//! Mac's `heavy-queue` with `HQRC_LOCAL=1`). When running locally on a Mac with `heavy-queue`
//! outside an existing slot (for example when `heavy-queue-remote-check` is absent or `HQRC_LOCAL=1`
//! is set manually), this wraps itself in `heavy-queue run --` so cargo never runs outside the
//! queue. Inside Spark, inside `CI`, or when already holding a `heavy-queue` slot, this runs the
//! checks directly in place and never invokes `heavy-queue-remote-check`.

use std::{
  env,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use crate::{
  quint_lean,
  quint_verify::{absolutize, exit_code, find_heavy_queue, find_on_path, is_ci, is_executable},
  workflow_triggers,
};

const USAGE: &str = "使い方: cargo xtask check [--priority <kind>:#<issue>]";
const REMOTE_CHECK_ENV: &str = "FRAKTORY_REMOTE_CHECK";
const HQRC_LOCAL_ENV: &str = "HQRC_LOCAL";
const CHECK_QUEUED_ENV: &str = "FRAKTORY_CHECK_QUEUED";
const HEAVY_QUEUE_HELD_ENV: &str = "HEAVY_QUEUE_HELD";
const HQRC_JOBS_ENV: &str = "HQRC_JOBS";
const CARGO_BUILD_JOBS_ENV: &str = "CARGO_BUILD_JOBS";

/// Where `cargo xtask check` executes the checks.
#[derive(Debug, PartialEq, Eq)]
enum Mode {
  Remote(PathBuf),
  HeavyQueue(PathBuf),
  Direct,
}

/// Parsed CLI options for `cargo xtask check`.
#[derive(Debug, PartialEq, Eq)]
struct Options<'a> {
  priority: Option<&'a str>,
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
  Step {
    name: "Attractor spec sections",
    program: "bash",
    args: &["scripts/attractor-spec-sections.sh"],
    is_cargo: false,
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
/// `HQRC_LOCAL=1` or `CI` is set, and wrapping local Mac runs in `heavy-queue run --`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let Ok(options) = parse_args(args) else {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  };
  let mode = decide_mode(is_hqrc_local(), is_ci(), is_already_queued(), find_remote_check(), find_heavy_queue());
  match mode {
    | Mode::Remote(bin) => run_remote(&bin, options.priority),
    | Mode::HeavyQueue(hq) => run_in_heavy_queue(&hq, options.priority),
    | Mode::Direct => run_direct(),
  }
}

fn parse_args(args: &[String]) -> Result<Options<'_>, ()> {
  match args {
    | [] => Ok(Options { priority: None }),
    | [flag, value] if flag == "--priority" && !value.is_empty() => Ok(Options { priority: Some(value.as_str()) }),
    | [single] => match single.strip_prefix("--priority=") {
      | Some(value) if !value.is_empty() => Ok(Options { priority: Some(value) }),
      | _ => Err(()),
    },
    | _ => Err(()),
  }
}

fn decide_mode(
  hqrc_local: bool,
  ci: bool,
  already_queued: bool,
  remote_check: Option<PathBuf>,
  heavy_queue: Option<PathBuf>,
) -> Mode {
  if ci || already_queued {
    return Mode::Direct;
  }
  if !hqrc_local {
    if let Some(bin) = remote_check {
      return Mode::Remote(bin);
    }
  }
  match heavy_queue {
    | Some(hq) => Mode::HeavyQueue(hq),
    | None => Mode::Direct,
  }
}

fn is_hqrc_local() -> bool {
  env::var_os(HQRC_LOCAL_ENV).is_some_and(|value| value == "1")
}

fn is_already_queued() -> bool {
  env::var_os(CHECK_QUEUED_ENV).is_some() || env::var_os(HEAVY_QUEUE_HELD_ENV).is_some_and(|value| !value.is_empty())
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

fn run_remote(bin: &Path, priority: Option<&str>) -> ExitCode {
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

fn run_in_heavy_queue(hq: &Path, priority: Option<&str>) -> ExitCode {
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
  cmd.arg("check");
  cmd.env(HQRC_LOCAL_ENV, "1");
  cmd.env(CHECK_QUEUED_ENV, "1");
  match cmd.status() {
    | Ok(status) => exit_code(status),
    | Err(error) => {
      eprintln!("heavy-queue を起動できない（{}）: {error}", hq.display());
      ExitCode::FAILURE
    },
  }
}

fn run_direct() -> ExitCode {
  let root = match quint_lean::repository_root() {
    | Ok(dir) => dir,
    | Err(error) => {
      eprintln!("{error}");
      return ExitCode::FAILURE;
    },
  };
  if let Err(error) = env::set_current_dir(&root) {
    eprintln!("リポジトリのルートへ移動できない（{}）: {error}", root.display());
    return ExitCode::FAILURE;
  }

  let hqrc_jobs = env::var(HQRC_JOBS_ENV).ok();
  let existing_jobs = env::var(CARGO_BUILD_JOBS_ENV).ok();
  let jobs = cargo_jobs_override(hqrc_jobs.as_deref(), existing_jobs.as_deref());

  for step in STEPS {
    eprintln!("==> {}", step.name);
    let mut cmd = Command::new(step.program);
    cmd.args(step.args).current_dir(&root);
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
  fn ci_always_runs_directly() {
    assert_eq!(
      decide_mode(false, true, false, Some(PathBuf::from("/bin/hqrc")), Some(PathBuf::from("/bin/hq"))),
      Mode::Direct
    );
  }

  #[test]
  fn local_with_remote_check_delegates_to_remote() {
    assert_eq!(
      decide_mode(false, false, false, Some(PathBuf::from("/bin/hqrc")), Some(PathBuf::from("/bin/hq"))),
      Mode::Remote(PathBuf::from("/bin/hqrc"))
    );
  }

  #[test]
  fn hqrc_local_on_mac_without_slot_wraps_in_heavy_queue() {
    assert_eq!(
      decide_mode(true, false, false, Some(PathBuf::from("/bin/hqrc")), Some(PathBuf::from("/bin/hq"))),
      Mode::HeavyQueue(PathBuf::from("/bin/hq"))
    );
  }

  #[test]
  fn without_remote_check_on_mac_wraps_in_heavy_queue() {
    assert_eq!(
      decide_mode(false, false, false, None, Some(PathBuf::from("/bin/hq"))),
      Mode::HeavyQueue(PathBuf::from("/bin/hq"))
    );
  }

  #[test]
  fn hqrc_local_inside_heavy_queue_slot_runs_directly() {
    assert_eq!(
      decide_mode(true, false, true, Some(PathBuf::from("/bin/hqrc")), Some(PathBuf::from("/bin/hq"))),
      Mode::Direct
    );
  }

  #[test]
  fn already_queued_without_hqrc_local_runs_directly() {
    assert_eq!(
      decide_mode(false, false, true, Some(PathBuf::from("/bin/hqrc")), Some(PathBuf::from("/bin/hq"))),
      Mode::Direct
    );
  }

  #[test]
  fn hqrc_local_in_spark_without_heavy_queue_runs_directly() {
    assert_eq!(decide_mode(true, false, false, None, None), Mode::Direct);
  }

  #[test]
  fn parse_args_accepts_only_empty_or_priority() {
    assert_eq!(parse_args(&vec_str(&[])), Ok(Options { priority: None }));
    assert_eq!(parse_args(&vec_str(&["--priority", "bug:#1"])), Ok(Options { priority: Some("bug:#1") }));
    assert_eq!(parse_args(&vec_str(&["--priority=bug:#1"])), Ok(Options { priority: Some("bug:#1") }));
    assert_eq!(parse_args(&vec_str(&["--priority"])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--priority", ""])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--priority="])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--unknown"])), Err(()));
    assert_eq!(parse_args(&vec_str(&["--priority", "bug:#1", "--extra"])), Err(()));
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
