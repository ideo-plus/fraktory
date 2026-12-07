//! `cargo xtask quint-verify <quint verify の引数...>`: runs `quint verify`, wrapping it in
//! `heavy-queue run --kind apalache -- timeout 300` on local machines that have `heavy-queue`.
//!
//! GitHub Actions (`CI`) and machines without `heavy-queue` invoke `quint verify` directly. When
//! `HEAVY_QUEUE_HELD` is already set, `heavy-queue` itself decides nesting: it runs immediately
//! inside `--kind apalache` or `--exclusive`, and exits with code 2 inside a plain or other-kind
//! ticket so Apalache never runs outside the one-at-a-time limit.

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
use std::{
  env,
  ffi::{OsStr, OsString},
  fs,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

const USAGE: &str = "使い方: cargo xtask quint-verify <quint verify の引数...>";
const HEAVY_QUEUE_ENV: &str = "FRAKTORY_HEAVY_QUEUE";
const TIMEOUT_SECONDS: &str = "300";

/// How `quint verify` is invoked.
#[derive(Debug, PartialEq, Eq)]
struct Invocation {
  program: OsString,
  args: Vec<OsString>,
}

/// Runs `quint verify` with the given arguments, forwarding its exit code.
pub(crate) fn run(args: &[String]) -> ExitCode {
  if args.is_empty() {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  }
  let mut cmd = command(args.iter().map(String::as_str));
  match cmd.status() {
    | Ok(status) => exit_code(status),
    | Err(error) => {
      eprintln!("quint verify を起動できない: {error}");
      ExitCode::FAILURE
    },
  }
}

/// Builds a `Command` that runs `quint verify` with `args`, wrapped in `heavy-queue run --kind apalache`
/// when running outside CI on a machine with `heavy-queue`.
pub(crate) fn command<I, S>(args: I) -> Command
where
  I: IntoIterator<Item = S>,
  S: AsRef<OsStr>,
{
  let owned: Vec<OsString> = args.into_iter().map(|arg| arg.as_ref().to_os_string()).collect();
  let invocation = plan(&owned, is_ci(), find_heavy_queue(), find_on_path("timeout"));
  let mut cmd = Command::new(&invocation.program);
  cmd.args(&invocation.args);
  cmd
}

fn plan(args: &[OsString], ci: bool, heavy_queue: Option<PathBuf>, timeout: Option<PathBuf>) -> Invocation {
  if ci {
    return direct(args);
  }
  let Some(hq) = heavy_queue else {
    return direct(args);
  };
  let mut wrapped = Vec::with_capacity(args.len() + 8);
  wrapped.push(OsString::from("run"));
  wrapped.push(OsString::from("--kind"));
  wrapped.push(OsString::from("apalache"));
  wrapped.push(OsString::from("--"));
  if let Some(timeout_bin) = timeout {
    wrapped.push(timeout_bin.into_os_string());
    wrapped.push(OsString::from(TIMEOUT_SECONDS));
  }
  wrapped.push(OsString::from("quint"));
  wrapped.push(OsString::from("verify"));
  wrapped.extend(args.iter().cloned());
  Invocation { program: hq.into_os_string(), args: wrapped }
}

fn direct(args: &[OsString]) -> Invocation {
  let mut direct_args = Vec::with_capacity(args.len() + 1);
  direct_args.push(OsString::from("verify"));
  direct_args.extend(args.iter().cloned());
  Invocation { program: OsString::from("quint"), args: direct_args }
}

fn is_ci() -> bool {
  env::var_os("CI").is_some_and(|value| !value.is_empty() && value != "false" && value != "0")
}

fn find_heavy_queue() -> Option<PathBuf> {
  if let Some(explicit) = env::var_os(HEAVY_QUEUE_ENV) {
    if explicit.is_empty() {
      return None;
    }
    let path = PathBuf::from(explicit);
    return is_executable(&path).then_some(path);
  }
  if let Some(home) = env::var_os("HOME") {
    let local = PathBuf::from(home).join(".local/bin/heavy-queue");
    if is_executable(&local) {
      return Some(local);
    }
  }
  find_on_path("heavy-queue")
}

fn find_on_path(name: &str) -> Option<PathBuf> {
  let path = env::var_os("PATH")?;
  env::split_paths(&path).map(|dir| dir.join(name)).find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
  if !path.is_file() {
    return false;
  }
  #[cfg(unix)]
  {
    fs::metadata(path).is_ok_and(|meta| meta.permissions().mode() & 0o111 != 0)
  }
  #[cfg(not(unix))]
  {
    true
  }
}

fn exit_code(status: std::process::ExitStatus) -> ExitCode {
  if let Some(code) = status.code() {
    return ExitCode::from(u8::try_from(code).unwrap_or(1));
  }
  #[cfg(unix)]
  if let Some(signal) = status.signal() {
    return ExitCode::from(u8::try_from(128 + signal).unwrap_or(1));
  }
  ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
  use super::*;

  fn os(items: &[&str]) -> Vec<OsString> {
    items.iter().map(OsString::from).collect()
  }

  #[test]
  fn ci_runs_quint_verify_directly() {
    let args = os(&["--max-steps", "5", "m.qnt"]);
    let got = plan(&args, true, Some(PathBuf::from("/hq")), Some(PathBuf::from("/bin/timeout")));
    assert_eq!(
      got,
      Invocation { program: OsString::from("quint"), args: os(&["verify", "--max-steps", "5", "m.qnt"]) }
    );
  }

  #[test]
  fn local_with_heavy_queue_and_timeout_wraps_with_kind_apalache() {
    let args = os(&["--invariant", "inv", "m.qnt"]);
    let got = plan(&args, false, Some(PathBuf::from("/hq")), Some(PathBuf::from("/bin/timeout")));
    assert_eq!(
      got,
      Invocation {
        program: OsString::from("/hq"),
        args: os(&[
          "run",
          "--kind",
          "apalache",
          "--",
          "/bin/timeout",
          "300",
          "quint",
          "verify",
          "--invariant",
          "inv",
          "m.qnt"
        ]),
      }
    );
  }

  #[test]
  fn local_with_heavy_queue_without_timeout_still_wraps_with_kind_apalache() {
    let args = os(&["--inductive-invariant", "inv", "m.qnt"]);
    let got = plan(&args, false, Some(PathBuf::from("/hq")), None);
    assert_eq!(
      got,
      Invocation {
        program: OsString::from("/hq"),
        args: os(&["run", "--kind", "apalache", "--", "quint", "verify", "--inductive-invariant", "inv", "m.qnt"]),
      }
    );
  }

  #[test]
  fn local_without_heavy_queue_runs_quint_verify_directly() {
    let args = os(&["m.qnt"]);
    let got = plan(&args, false, None, Some(PathBuf::from("/bin/timeout")));
    assert_eq!(got, Invocation { program: OsString::from("quint"), args: os(&["verify", "m.qnt"]) });
  }
}
