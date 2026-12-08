//! `cargo xtask quint-verify <quint verify の引数...>` and `cargo xtask verify-model`:
//! runs `quint verify`, wrapping it in `heavy-queue run --kind apalache -- timeout <secs>` (or
//! `heavy-queue-quint-verify` when outside a slot) on local machines.
//!
//! Fail Closed:
//! - Only genuine GitHub Actions (`GITHUB_ACTIONS=true`) runs directly without `heavy-queue`.
//! - Spoofed `CI=1` without `GITHUB_ACTIONS=true`, empty `FRAKTORY_HEAVY_QUEUE=""`, or manual
//!   slot guard env vars without `HEAVY_QUEUE_HELD` are rejected with exit code 2.
//! - Missing `heavy-queue` on a non-CI local machine exits with code 2 (no direct fallback).

#[cfg(unix)]
use std::os::unix::{fs::PermissionsExt, process::ExitStatusExt};
use std::{
  env,
  ffi::{OsStr, OsString},
  fs,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use crate::{evidence, quint_lean};

const USAGE: &str = "使い方: cargo xtask quint-verify <quint verify の引数...>";
const HEAVY_QUEUE_ENV: &str = "FRAKTORY_HEAVY_QUEUE";
const QUINT_VERIFY_REMOTE_ENV: &str = "FRAKTORY_QUINT_VERIFY_REMOTE";
const APALACHE_SLOT_ENV: &str = "FRAKTORY_APALACHE_SLOT";
const LEAN_SLOT_ENV: &str = "FRAKTORY_LEAN_SLOT";
const CHECK_QUEUED_ENV: &str = "FRAKTORY_CHECK_QUEUED";
const HEAVY_QUEUE_HELD_ENV: &str = "HEAVY_QUEUE_HELD";
const TIMEOUT_ENV: &str = "QUINT_VERIFY_TIMEOUT_SECS";
const DEFAULT_TIMEOUT_SECONDS: &str = "300";
const DEFAULT_MAX_STEPS: &str = "5";

/// Exit code GNU/coreutils `timeout` returns when the command exceeds its limit.
pub(crate) const TIMEOUT_EXIT_CODE: i32 = 124;

/// How `quint verify` is invoked.
#[derive(Debug, PartialEq, Eq)]
enum Plan {
  Run(Invocation),
  Reject(&'static str),
}

/// Concrete command to run for `quint verify`.
#[derive(Debug, PartialEq, Eq)]
struct Invocation {
  program: OsString,
  args: Vec<OsString>,
  used_timeout: bool,
}

/// Timeout in seconds for a single local `quint verify` invocation.
pub(crate) fn timeout_seconds() -> String {
  env::var(TIMEOUT_ENV)
    .ok()
    .map(|value| value.trim().to_owned())
    .filter(|value| !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()))
    .unwrap_or_else(|| DEFAULT_TIMEOUT_SECONDS.to_owned())
}

/// Genuine GitHub Actions environment check (`GITHUB_ACTIONS=true`).
pub(crate) fn is_github_actions() -> bool {
  env::var_os("GITHUB_ACTIONS").is_some_and(|value| value == "true")
}

/// Whether `CI` environment variable is set to a truthy value.
pub(crate) fn is_ci_env_set() -> bool {
  env::var_os("CI").is_some_and(|value| !value.is_empty() && value != "false" && value != "0")
}

/// Whether `HEAVY_QUEUE_HELD` is set to a non-empty value.
pub(crate) fn is_heavy_queue_held() -> bool {
  env::var_os(HEAVY_QUEUE_HELD_ENV).is_some_and(|value| !value.is_empty())
}

/// Whether `FRAKTORY_HEAVY_QUEUE` was explicitly set to an empty string to bypass `heavy-queue`.
pub(crate) fn is_heavy_queue_disabled_by_env() -> bool {
  env::var_os(HEAVY_QUEUE_ENV).is_some_and(|value| value.is_empty())
}

/// Whether an internal guard/bypass environment variable was spoofed on a non-CI host.
pub(crate) fn is_guard_env_spoofed(allowed_slot_env: Option<&str>) -> bool {
  if is_github_actions() {
    return false;
  }
  if is_heavy_queue_disabled_by_env() {
    return true;
  }
  let held = is_heavy_queue_held();
  for var in [CHECK_QUEUED_ENV, APALACHE_SLOT_ENV, LEAN_SLOT_ENV] {
    if env::var_os(var).is_some() {
      let permitted = held && allowed_slot_env == Some(var);
      if !permitted {
        return true;
      }
    }
  }
  false
}

/// Rejects spoofed `CI` or internal guard env vars on non-CI machines with exit code 2.
pub(crate) fn enforce_no_local_bypass(allowed_slot_env: Option<&str>) -> Result<(), ExitCode> {
  if is_github_actions() {
    return Ok(());
  }
  if is_ci_env_set() {
    eprintln!(
      "Fail Closed: GITHUB_ACTIONS=true が未設定のまま CI 環境変数が指定されています。ローカルで CI 迂回はできません。"
    );
    return Err(ExitCode::from(2));
  }
  if is_guard_env_spoofed(allowed_slot_env) {
    eprintln!(
      "Fail Closed: 内部ガード環境変数（FRAKTORY_CHECK_QUEUED / FRAKTORY_APALACHE_SLOT / FRAKTORY_LEAN_SLOT / 空の FRAKTORY_HEAVY_QUEUE）によるローカル迂回は禁止されています。"
    );
    return Err(ExitCode::from(2));
  }
  Ok(())
}

/// Ensures an `xtask` subcommand that runs multiple `quint verify` calls acquires a single
/// `--kind apalache` ticket up front on local machines (Fail Closed if `heavy-queue` is missing).
pub(crate) fn enter_apalache_slot(subcommand: &str, args: &[String]) -> Option<ExitCode> {
  enter_kind_slot("apalache", APALACHE_SLOT_ENV, subcommand, args)
}

/// Ensures an `xtask` subcommand that runs Lean acquires a single `--kind lean` ticket up front on
/// local machines (Fail Closed if `heavy-queue` is missing).
pub(crate) fn enter_lean_slot(subcommand: &str, args: &[String]) -> Option<ExitCode> {
  enter_kind_slot("lean", LEAN_SLOT_ENV, subcommand, args)
}

fn enter_kind_slot(kind: &str, guard_env: &str, subcommand: &str, args: &[String]) -> Option<ExitCode> {
  if let Err(code) = enforce_no_local_bypass(Some(guard_env)) {
    return Some(code);
  }
  if is_github_actions() {
    return None;
  }
  if env::var_os(guard_env).is_some() && is_heavy_queue_held() {
    return None;
  }
  let Some(hq) = find_heavy_queue() else {
    eprintln!("Fail Closed: heavy-queue が見つかりません。ローカル実行では heavy-queue --kind {kind} が必須です。");
    return Some(ExitCode::from(2));
  };
  let exe = match env::current_exe() {
    | Ok(path) => path,
    | Err(error) => {
      eprintln!("xtask の実行ファイルパスを取得できない: {error}");
      return Some(ExitCode::FAILURE);
    },
  };
  let mut cmd = Command::new(&hq);
  cmd.args(["run", "--kind", kind, "--"]);
  cmd.arg(&exe);
  cmd.arg(subcommand);
  cmd.args(args);
  cmd.env(guard_env, "1");
  match cmd.status() {
    | Ok(status) => Some(exit_code(status)),
    | Err(error) => {
      eprintln!("heavy-queue を起動できない（{}）: {error}", hq.display());
      Some(ExitCode::FAILURE)
    },
  }
}

/// Runs all `verify-model` checks under a single `--kind apalache` ticket (or `heavy-queue-quint-verify`
/// when invoked outside a slot) on local machines.
pub(crate) fn run_verify_model() -> ExitCode {
  if let Err(code) = enforce_no_local_bypass(Some(APALACHE_SLOT_ENV)) {
    return code;
  }
  if let Ok(root) = quint_lean::repository_root() {
    if let Err(message) = evidence::check_reserved_in_dir(&root.join("models")) {
      eprintln!("{message}");
      return ExitCode::from(2);
    }
  }
  let use_remote_quint = !is_github_actions() && !is_heavy_queue_held() && find_quint_verify_remote().is_some();
  if !use_remote_quint {
    if let Some(code) = enter_apalache_slot("verify-model", &[]) {
      return code;
    }
  }
  let max_steps = env::var("QUINT_VERIFY_MAX_STEPS")
    .ok()
    .filter(|value| !value.is_empty())
    .unwrap_or_else(|| DEFAULT_MAX_STEPS.to_owned());
  let checks: [Vec<String>; 8] = [
    vec![
      "--max-steps".into(),
      max_steps.clone(),
      "--invariant".into(),
      "valueRulesInvariant".into(),
      "models/attractor/value_rules.qnt".into(),
    ],
    vec![
      "--max-steps".into(),
      max_steps.clone(),
      "--invariant".into(),
      "gateInvariant".into(),
      "models/tooling/gate.qnt".into(),
    ],
    vec!["--inductive-invariant".into(), "gateInductive".into(), "models/tooling/gate.qnt".into()],
    vec!["--inductive-invariant".into(), "mutateModelInductive".into(), "models/tooling/mutate_model.qnt".into()],
    vec![
      "--max-steps".into(),
      max_steps,
      "--invariant".into(),
      "mergePrInvariant".into(),
      "models/tooling/merge_pr.qnt".into(),
    ],
    // workflow.qnt の手はどれも直前の状態を読まないので、1手で到達できる状態を全部確かめれば足りる（docs/testing.md）。
    vec![
      "--max-steps".into(),
      "1".into(),
      "--invariant".into(),
      "workflowInvariant".into(),
      "models/tooling/workflow.qnt".into(),
    ],
    // security_weekly.qnt の手も直前の状態を読まないので、同じく1手で足りる（docs/testing.md）。
    vec![
      "--max-steps".into(),
      "1".into(),
      "--invariant".into(),
      "securityWeeklyInvariant".into(),
      "models/tooling/security_weekly.qnt".into(),
    ],
    // local_gate.qnt の手も直前の状態を読まないので、同じく1手で足りる。
    vec![
      "--max-steps".into(),
      "1".into(),
      "--invariant".into(),
      "localGateInvariant".into(),
      "models/tooling/local_gate.qnt".into(),
    ],
  ];
  for args in &checks {
    let code = if use_remote_quint { run_with_remote_quint(args) } else { run(args) };
    if code != ExitCode::SUCCESS {
      return code;
    }
  }
  ExitCode::SUCCESS
}

fn run_with_remote_quint(args: &[String]) -> ExitCode {
  let Some(bin) = find_quint_verify_remote() else {
    return run(args);
  };
  let mut cmd = Command::new(&bin);
  cmd.arg("--");
  cmd.args(args);
  match cmd.status() {
    | Ok(status) => exit_code(status),
    | Err(error) => {
      eprintln!("heavy-queue-quint-verify を起動できない（{}）: {error}", bin.display());
      ExitCode::from(2)
    },
  }
}

/// Runs `quint verify` with the given arguments, forwarding its exit code (Fail Closed on missing `heavy-queue`).
pub(crate) fn run(args: &[String]) -> ExitCode {
  if args.is_empty() {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  }
  if let Err(code) = enforce_no_local_bypass(Some(APALACHE_SLOT_ENV)) {
    return code;
  }
  let owned: Vec<OsString> = args.iter().map(OsString::from).collect();
  let timeout_secs = timeout_seconds();
  let invocation = match plan(&owned, is_github_actions(), find_heavy_queue(), find_on_path("timeout"), &timeout_secs) {
    | Plan::Run(inv) => inv,
    | Plan::Reject(reason) => {
      eprintln!("Fail Closed: {reason}");
      return ExitCode::from(2);
    },
  };
  let mut cmd = Command::new(&invocation.program);
  cmd.args(&invocation.args);
  match cmd.status() {
    | Ok(status) => {
      if invocation.used_timeout && status.code() == Some(TIMEOUT_EXIT_CODE) {
        eprintln!(
          "quint verify が {timeout_secs} 秒の上限で時間切れになりました（終了コード {TIMEOUT_EXIT_CODE}）。\
           上限を変えるには {TIMEOUT_ENV} を指定してください"
        );
      }
      exit_code(status)
    },
    | Err(error) => {
      eprintln!("quint verify を起動できない: {error}");
      ExitCode::from(2)
    },
  }
}

/// Builds a `Command` that runs `quint verify` with `args`, wrapped in `heavy-queue run --kind apalache`
/// when running outside GitHub Actions.
pub(crate) fn command<I, S>(args: I) -> Command
where
  I: IntoIterator<Item = S>,
  S: AsRef<OsStr>,
{
  let owned: Vec<OsString> = args.into_iter().map(|arg| arg.as_ref().to_os_string()).collect();
  let timeout_secs = timeout_seconds();
  match plan(&owned, is_github_actions(), find_heavy_queue(), find_on_path("timeout"), &timeout_secs) {
    | Plan::Run(invocation) => {
      let mut cmd = Command::new(&invocation.program);
      cmd.args(&invocation.args);
      cmd
    },
    | Plan::Reject(reason) => {
      let mut cmd = Command::new("sh");
      cmd.args(["-c", "printf 'Fail Closed: %s\\n' \"$1\" >&2; exit 2", "_", reason]);
      cmd
    },
  }
}

fn plan(
  args: &[OsString],
  github_actions: bool,
  heavy_queue: Option<PathBuf>,
  timeout: Option<PathBuf>,
  timeout_secs: &str,
) -> Plan {
  if github_actions {
    return Plan::Run(direct(args));
  }
  let Some(hq) = heavy_queue else {
    return Plan::Reject("heavy-queue が見つかりません。ローカル実行では heavy-queue --kind apalache が必須です。");
  };
  let mut wrapped = Vec::with_capacity(args.len() + 8);
  wrapped.push(OsString::from("run"));
  wrapped.push(OsString::from("--kind"));
  wrapped.push(OsString::from("apalache"));
  wrapped.push(OsString::from("--"));
  let used_timeout = if let Some(timeout_bin) = timeout {
    wrapped.push(timeout_bin.into_os_string());
    wrapped.push(OsString::from(timeout_secs));
    true
  } else {
    false
  };
  wrapped.push(OsString::from("quint"));
  wrapped.push(OsString::from("verify"));
  wrapped.extend(args.iter().cloned());
  Plan::Run(Invocation { program: hq.into_os_string(), args: wrapped, used_timeout })
}

fn direct(args: &[OsString]) -> Invocation {
  let mut direct_args = Vec::with_capacity(args.len() + 1);
  direct_args.push(OsString::from("verify"));
  direct_args.extend(args.iter().cloned());
  Invocation { program: OsString::from("quint"), args: direct_args, used_timeout: false }
}

pub(crate) fn absolutize(path: PathBuf) -> PathBuf {
  if path.is_absolute() {
    return path;
  }
  env::current_dir().map(|cwd| cwd.join(&path)).unwrap_or(path)
}

pub(crate) fn find_heavy_queue() -> Option<PathBuf> {
  if let Some(explicit) = env::var_os(HEAVY_QUEUE_ENV) {
    if explicit.is_empty() {
      return None;
    }
    let path = absolutize(PathBuf::from(explicit));
    return is_executable(&path).then_some(path);
  }
  if let Some(home) = env::var_os("HOME") {
    let local = absolutize(PathBuf::from(home).join(".local/bin/heavy-queue"));
    if is_executable(&local) {
      return Some(local);
    }
  }
  find_on_path("heavy-queue")
}

pub(crate) fn find_quint_verify_remote() -> Option<PathBuf> {
  if let Some(explicit) = env::var_os(QUINT_VERIFY_REMOTE_ENV) {
    if explicit.is_empty() {
      return None;
    }
    let path = absolutize(PathBuf::from(explicit));
    return is_executable(&path).then_some(path);
  }
  if let Some(home) = env::var_os("HOME") {
    let local = absolutize(PathBuf::from(home).join(".local/bin/heavy-queue-quint-verify"));
    if is_executable(&local) {
      return Some(local);
    }
  }
  find_on_path("heavy-queue-quint-verify")
}

pub(crate) fn find_on_path(name: &str) -> Option<PathBuf> {
  let path = env::var_os("PATH")?;
  env::split_paths(&path).map(|dir| absolutize(dir.join(name))).find(|candidate| is_executable(candidate))
}

pub(crate) fn is_executable(path: &Path) -> bool {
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

pub(crate) fn exit_code(status: std::process::ExitStatus) -> ExitCode {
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
  fn github_actions_runs_quint_verify_directly() {
    let args = os(&["--max-steps", "5", "m.qnt"]);
    let got = plan(&args, true, Some(PathBuf::from("/hq")), Some(PathBuf::from("/bin/timeout")), "300");
    assert_eq!(
      got,
      Plan::Run(Invocation {
        program: OsString::from("quint"),
        args: os(&["verify", "--max-steps", "5", "m.qnt"]),
        used_timeout: false,
      })
    );
  }

  #[test]
  fn local_with_heavy_queue_and_timeout_wraps_with_kind_apalache() {
    let args = os(&["--invariant", "inv", "m.qnt"]);
    let got = plan(&args, false, Some(PathBuf::from("/hq")), Some(PathBuf::from("/bin/timeout")), "300");
    assert_eq!(
      got,
      Plan::Run(Invocation {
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
          "m.qnt",
        ]),
        used_timeout: true,
      })
    );
  }

  #[test]
  fn local_with_heavy_queue_without_timeout_still_wraps_with_kind_apalache() {
    let args = os(&["--inductive-invariant", "inv", "m.qnt"]);
    let got = plan(&args, false, Some(PathBuf::from("/hq")), None, "300");
    assert_eq!(
      got,
      Plan::Run(Invocation {
        program: OsString::from("/hq"),
        args: os(&["run", "--kind", "apalache", "--", "quint", "verify", "--inductive-invariant", "inv", "m.qnt"]),
        used_timeout: false,
      })
    );
  }

  #[test]
  fn local_without_heavy_queue_fails_closed() {
    let args = os(&["m.qnt"]);
    let got = plan(&args, false, None, Some(PathBuf::from("/bin/timeout")), "300");
    assert!(matches!(got, Plan::Reject(_)));
  }
}
