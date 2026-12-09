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
  io::{self, Read},
  net::TcpListener,
  path::{Path, PathBuf},
  process::{Command, ExitCode, Stdio},
  sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex,
  },
  thread,
};

use fraktory_tool_decision::local_gate::mode::{decide_apalache_jobs, ParallelismDecision};

use crate::{evidence, quint_lean};

const USAGE: &str = "使い方: cargo xtask quint-verify <quint verify の引数...>";
const HEAVY_QUEUE_ENV: &str = "FRAKTORY_HEAVY_QUEUE";
const QUINT_VERIFY_REMOTE_ENV: &str = "FRAKTORY_QUINT_VERIFY_REMOTE";
const APALACHE_SLOT_ENV: &str = "FRAKTORY_APALACHE_SLOT";
const LEAN_SLOT_ENV: &str = "FRAKTORY_LEAN_SLOT";
const CHECK_QUEUED_ENV: &str = "FRAKTORY_CHECK_QUEUED";
const HEAVY_QUEUE_HELD_ENV: &str = "HEAVY_QUEUE_HELD";
const TIMEOUT_ENV: &str = "QUINT_VERIFY_TIMEOUT_SECS";
const JOBS_ENV: &str = "QUINT_VERIFY_JOBS";
const DEFAULT_TIMEOUT_SECONDS: &str = "300";
const DEFAULT_MAX_STEPS: &str = "5";
const PARALLEL_JVM_HEAP_ARG: &str = "-Xmx2560m";
const MAX_TASK_OUTPUT_BYTES: usize = 2 * 1024 * 1024;
static SCRATCH_SEQ: AtomicUsize = AtomicUsize::new(0);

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

/// Resolves the allowed Apalache parallelism for `verify-model` / `mutate-model` (Fail Closed).
pub(crate) fn resolve_apalache_jobs(subcommand: &str) -> Result<u8, ExitCode> {
  enforce_no_local_bypass(Some(APALACHE_SLOT_ENV))?;
  let requested_jobs = match parse_requested_jobs(env::var_os(JOBS_ENV).as_deref()) {
    | Ok(jobs) => jobs,
    | Err(message) => {
      eprintln!("Fail Closed: {message}");
      return Err(ExitCode::from(2));
    },
  };
  match decide_apalache_jobs(
    is_github_actions(),
    is_ci_env_set(),
    is_guard_env_spoofed(Some(APALACHE_SLOT_ENV)),
    requested_jobs,
  ) {
    | ParallelismDecision::Jobs(jobs) => Ok(jobs),
    | ParallelismDecision::Reject(reason) => {
      eprintln!("Fail Closed: {subcommand} の実行が拒否されました（{reason:?}）。");
      Err(ExitCode::from(2))
    },
  }
}

/// Process-level settings resolved once before dispatching parallel `quint verify` workers.
pub(crate) struct ParallelVerifyEnv {
  pub(crate) jvm_args: String,
  pub(crate) quint_home: Option<PathBuf>,
  pub(crate) apalache_cached: bool,
}

impl ParallelVerifyEnv {
  pub(crate) fn from_process_env() -> Self {
    let jvm_args = jvm_args_with_heap_limit(env::var("JVM_ARGS").ok().as_deref());
    let quint_home = resolved_quint_home(env::var_os("QUINT_HOME").as_deref());
    let apalache_cached =
      has_cached_apalache(quint_home.as_deref().map(Path::as_os_str), env::var_os("HOME").as_deref());
    Self { jvm_args, quint_home, apalache_cached }
  }
}

/// Runs all `verify-model` checks under a single `--kind apalache` ticket (or `heavy-queue-quint-verify`
/// when invoked outside a slot) on local machines, or in parallel (up to 3 workers) on genuine GitHub Actions.
pub(crate) fn run_verify_model() -> ExitCode {
  let decided_jobs = match resolve_apalache_jobs("verify-model") {
    | Ok(jobs) => jobs,
    | Err(code) => return code,
  };
  let github_actions = is_github_actions();
  if let Ok(root) = quint_lean::repository_root() {
    if let Err(message) = evidence::check_reserved_in_dir(&root.join("models")) {
      eprintln!("{message}");
      return ExitCode::from(2);
    }
  }
  let max_steps = env::var("QUINT_VERIFY_MAX_STEPS")
    .ok()
    .filter(|value| !value.is_empty())
    .unwrap_or_else(|| DEFAULT_MAX_STEPS.to_owned());
  let checks: [Vec<String>; 13] = [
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
    // workflow_gate_veil.qnt の手も直前の状態を読まないので、1手で足りる。
    vec![
      "--max-steps".into(),
      "1".into(),
      "--invariant".into(),
      "workflowGateVeilInvariant".into(),
      "models/tooling/workflow_gate_veil.qnt".into(),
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
    // bug_pr_mbt.qnt の手も直前の状態を読まないので、同じく1手で足りる。
    vec![
      "--max-steps".into(),
      "1".into(),
      "--invariant".into(),
      "bugPrMbtInvariant".into(),
      "models/tooling/bug_pr_mbt.qnt".into(),
    ],
    // thread_fix_commits.qnt の手も直前の状態を読まないので、同じく1手で足りる。
    vec![
      "--max-steps".into(),
      "1".into(),
      "--invariant".into(),
      "threadFixCommitsInvariant".into(),
      "models/tooling/thread_fix_commits.qnt".into(),
    ],
    // req_trace.qnt の手も直前の状態を読まないので、同じく1手で足りる。
    vec![
      "--max-steps".into(),
      "1".into(),
      "--invariant".into(),
      "reqTraceInvariant".into(),
      "models/tooling/req_trace.qnt".into(),
    ],
    // quint_lean.qnt の手も直前の状態を読まないので、同じく1手で足りる。
    vec![
      "--max-steps".into(),
      "1".into(),
      "--invariant".into(),
      "quintLeanInvariant".into(),
      "models/tooling/quint_lean.qnt".into(),
    ],
  ];
  if github_actions && decided_jobs > 1 {
    return run_verify_model_parallel(&checks, decided_jobs);
  }
  let use_remote_quint = !github_actions && !is_heavy_queue_held() && find_quint_verify_remote().is_some();
  if !use_remote_quint {
    if let Some(code) = enter_apalache_slot("verify-model", &[]) {
      return code;
    }
  }
  for args in &checks {
    let code = if use_remote_quint { run_with_remote_quint(args) } else { run(args) };
    if code != ExitCode::SUCCESS {
      return code;
    }
  }
  ExitCode::SUCCESS
}

/// Parses `QUINT_VERIFY_JOBS` at the xtask boundary.
///
/// Unset or empty string maps to `0` (use default). Any non-numeric, zero, negative, or malformed
/// string is rejected (Fail Closed, exit code 2). Positive integers larger than `u8::MAX` are
/// saturated to `u8::MAX` and later clamped by `decide_apalache_jobs`.
fn parse_requested_jobs(raw: Option<&OsStr>) -> Result<u8, String> {
  let Some(value) = raw else {
    return Ok(0);
  };
  let Some(text) = value.to_str() else {
    return Err(format!("{JOBS_ENV} に UTF-8 以外の値が指定されています。正の整数を指定してください。"));
  };
  if text.is_empty() {
    return Ok(0);
  }
  if !text.bytes().all(|byte| byte.is_ascii_digit()) {
    return Err(format!("{JOBS_ENV}={text:?} は不正です。正の整数を指定してください。"));
  }
  let parsed: u64 =
    text.parse().map_err(|_| format!("{JOBS_ENV}={text:?} は範囲外です。正の整数を指定してください。"))?;
  if parsed == 0 {
    return Err(format!("{JOBS_ENV}=0 は不正です。1 以上の整数を指定してください。"));
  }
  Ok(u8::try_from(parsed).unwrap_or(u8::MAX))
}

fn resolved_quint_home(raw: Option<&OsStr>) -> Option<PathBuf> {
  let value = raw?;
  if value.is_empty() {
    return None;
  }
  Some(absolutize(PathBuf::from(value)))
}

fn has_cached_apalache(quint_home: Option<&OsStr>, home: Option<&OsStr>) -> bool {
  let quint_dir = match quint_home {
    | Some(dir) if !dir.is_empty() => PathBuf::from(dir),
    | _ => {
      let Some(home) = home else {
        return false;
      };
      if home.is_empty() {
        return false;
      }
      PathBuf::from(home).join(".quint")
    },
  };
  let Ok(entries) = fs::read_dir(&quint_dir) else {
    return false;
  };
  for entry in entries.flatten() {
    let name = entry.file_name();
    let Some(name_str) = name.to_str() else {
      continue;
    };
    if !name_str.starts_with("apalache-dist-") {
      continue;
    }
    if is_executable(&entry.path().join("apalache/bin/apalache-mc")) {
      return true;
    }
  }
  false
}

fn jvm_args_with_heap_limit(existing: Option<&str>) -> String {
  let Some(raw) = existing else {
    return PARALLEL_JVM_HEAP_ARG.to_owned();
  };
  let trimmed = raw.trim();
  if trimmed.is_empty() {
    return PARALLEL_JVM_HEAP_ARG.to_owned();
  }
  let has_heap_limit =
    trimmed.split_whitespace().any(|token| token.starts_with("-Xmx") || token.starts_with("-XX:MaxRAMPercentage"));
  if has_heap_limit {
    trimmed.to_owned()
  } else {
    format!("{trimmed} {PARALLEL_JVM_HEAP_ARG}")
  }
}

fn allocate_distinct_ports(count: usize) -> Result<Vec<u16>, io::Error> {
  let mut listeners = Vec::with_capacity(count);
  let mut ports = Vec::with_capacity(count);
  for _ in 0..count {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    ports.push(listener.local_addr()?.port());
    listeners.push(listener);
  }
  drop(listeners);
  Ok(ports)
}

pub(crate) struct Scratch {
  pub(crate) dir: PathBuf,
  pub(crate) tmp_dir: PathBuf,
}

impl Scratch {
  pub(crate) fn new_with_prefix(prefix: &str) -> Result<Self, io::Error> {
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("{prefix}{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let tmp_dir = dir.join("tmp");
    fs::create_dir_all(&tmp_dir)?;
    #[cfg(unix)]
    {
      fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
      fs::set_permissions(&tmp_dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(Self { dir, tmp_dir })
  }

  fn new() -> Result<Self, io::Error> {
    Self::new_with_prefix("fraktory-quint-verify-")
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

struct ParallelTask {
  label: String,
  abs_args: Vec<String>,
}

struct TaskOutcome {
  label: String,
  succeeded: bool,
  status_code: Option<i32>,
  signal: Option<i32>,
  spawn_error: Option<String>,
  stdout: String,
  stderr: String,
  stdout_truncated: bool,
  stderr_truncated: bool,
}

fn read_bounded_drain<R: Read>(mut reader: R, limit: usize) -> (Vec<u8>, bool) {
  let mut buffer = Vec::new();
  let mut truncated = false;
  let mut chunk = [0u8; 8192];
  loop {
    match reader.read(&mut chunk) {
      | Ok(0) => return (buffer, truncated),
      | Ok(count) => {
        let remaining = limit.saturating_sub(buffer.len());
        if remaining > 0 {
          let take = count.min(remaining);
          buffer.extend_from_slice(&chunk[..take]);
        }
        if count > remaining {
          truncated = true;
        }
      },
      | Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
      | Err(_) => return (buffer, truncated),
    }
  }
}

fn run_parallel_task(task: &ParallelTask, port: u16, jvm_args: &str, quint_home: Option<&Path>) -> TaskOutcome {
  let scratch = match Scratch::new() {
    | Ok(scratch) => scratch,
    | Err(error) => {
      return TaskOutcome {
        label: task.label.clone(),
        succeeded: false,
        status_code: None,
        signal: None,
        spawn_error: Some(format!("一時作業ディレクトリを作成できない: {error}")),
        stdout: String::new(),
        stderr: String::new(),
        stdout_truncated: false,
        stderr_truncated: false,
      };
    },
  };
  let mut cmd = Command::new("quint");
  cmd
    .arg("verify")
    .arg("--server-endpoint")
    .arg(format!("127.0.0.1:{port}"))
    .args(&task.abs_args)
    .current_dir(&scratch.dir)
    .env("TMPDIR", &scratch.tmp_dir)
    .env("JVM_ARGS", jvm_args)
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
  if let Some(quint_home) = quint_home {
    cmd.env("QUINT_HOME", quint_home);
  }

  let mut child = match cmd.spawn() {
    | Ok(child) => child,
    | Err(error) => {
      return TaskOutcome {
        label: task.label.clone(),
        succeeded: false,
        status_code: None,
        signal: None,
        spawn_error: Some(format!("quint verify を起動できない: {error}")),
        stdout: String::new(),
        stderr: String::new(),
        stdout_truncated: false,
        stderr_truncated: false,
      };
    },
  };

  let child_stdout = child.stdout.take();
  let child_stderr = child.stderr.take();
  let ((out_bytes, stdout_truncated), (err_bytes, stderr_truncated)) = thread::scope(|scope| {
    let out_handle = scope.spawn(move || match child_stdout {
      | Some(stream) => read_bounded_drain(stream, MAX_TASK_OUTPUT_BYTES),
      | None => (Vec::new(), false),
    });
    let err_handle = scope.spawn(move || match child_stderr {
      | Some(stream) => read_bounded_drain(stream, MAX_TASK_OUTPUT_BYTES),
      | None => (Vec::new(), false),
    });
    let out = out_handle.join().unwrap_or_else(|_| (Vec::new(), false));
    let err = err_handle.join().unwrap_or_else(|_| (Vec::new(), false));
    (out, err)
  });

  match child.wait() {
    | Ok(status) => {
      #[cfg(unix)]
      let signal = status.signal();
      #[cfg(not(unix))]
      let signal = None;
      TaskOutcome {
        label: task.label.clone(),
        succeeded: status.success(),
        status_code: status.code(),
        signal,
        spawn_error: None,
        stdout: String::from_utf8_lossy(&out_bytes).into_owned(),
        stderr: String::from_utf8_lossy(&err_bytes).into_owned(),
        stdout_truncated,
        stderr_truncated,
      }
    },
    | Err(error) => TaskOutcome {
      label: task.label.clone(),
      succeeded: false,
      status_code: None,
      signal: None,
      spawn_error: Some(format!("quint verify の終了待機に失敗: {error}")),
      stdout: String::from_utf8_lossy(&out_bytes).into_owned(),
      stderr: String::from_utf8_lossy(&err_bytes).into_owned(),
      stdout_truncated,
      stderr_truncated,
    },
  }
}

fn run_verify_model_parallel(checks: &[Vec<String>], jobs: u8) -> ExitCode {
  let base_dir = absolutize(
    quint_lean::repository_root().unwrap_or_else(|_| env::current_dir().unwrap_or_else(|_| PathBuf::from("."))),
  );
  let tasks: Vec<ParallelTask> = checks
    .iter()
    .map(|args| {
      let mut abs_args = args.clone();
      if let Some(last) = abs_args.last_mut() {
        let model_path = Path::new(last.as_str());
        if !model_path.is_absolute() {
          *last = base_dir.join(model_path).to_string_lossy().into_owned();
        }
      }
      ParallelTask { label: args.join(" "), abs_args }
    })
    .collect();

  let verify_env = ParallelVerifyEnv::from_process_env();
  let outcomes: Mutex<Vec<Option<TaskOutcome>>> = Mutex::new((0..tasks.len()).map(|_| None).collect());
  let ports = match allocate_distinct_ports(tasks.len()) {
    | Ok(ports) => ports,
    | Err(error) => {
      eprintln!("Fail Closed: 並列タスク用の専用ポートを確保できない: {error}");
      return ExitCode::from(2);
    },
  };

  let start_index = if !verify_env.apalache_cached && !tasks.is_empty() {
    let first = run_parallel_task(&tasks[0], ports[0], &verify_env.jvm_args, verify_env.quint_home.as_deref());
    if let Ok(mut guard) = outcomes.lock() {
      guard[0] = Some(first);
    }
    1
  } else {
    0
  };

  let remaining = tasks.len().saturating_sub(start_index);
  let mut worker_panics: usize = 0;
  if remaining > 0 {
    let worker_count = usize::from(jobs).min(remaining);
    let next_idx = AtomicUsize::new(start_index);
    let tasks_ref = &tasks;
    let ports_ref = &ports;
    let outcomes_ref = &outcomes;
    let jvm_args_ref = verify_env.jvm_args.as_str();
    let quint_home_ref = verify_env.quint_home.as_deref();
    let next_idx_ref = &next_idx;
    thread::scope(|scope| {
      let mut handles = Vec::with_capacity(worker_count);
      for _ in 0..worker_count {
        handles.push(scope.spawn(move || loop {
          let idx = next_idx_ref.fetch_add(1, Ordering::Relaxed);
          if idx >= tasks_ref.len() {
            break;
          }
          let outcome = run_parallel_task(&tasks_ref[idx], ports_ref[idx], jvm_args_ref, quint_home_ref);
          let mut guard = outcomes_ref.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
          guard[idx] = Some(outcome);
        }));
      }
      for handle in handles {
        if handle.join().is_err() {
          worker_panics += 1;
        }
      }
    });
  }

  let guard = outcomes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
  report_parallel_outcomes(&tasks, &guard, worker_panics)
}

fn report_parallel_outcomes(
  tasks: &[ParallelTask],
  outcomes: &[Option<TaskOutcome>],
  worker_panics: usize,
) -> ExitCode {
  let total = tasks.len();
  let mut failed_code: Option<ExitCode> = None;
  let mut failed_count: usize = 0;

  for (idx, slot) in outcomes.iter().enumerate() {
    let number = idx + 1;
    match slot {
      | Some(outcome) if outcome.succeeded => {
        println!("=== verify-model [{number}/{total}] {} ===", outcome.label);
        if !outcome.stdout.is_empty() {
          print!("{}", outcome.stdout);
        }
        if outcome.stdout_truncated {
          println!("... (stdout truncated at {MAX_TASK_OUTPUT_BYTES} bytes)");
        }
        if !outcome.stderr.is_empty() {
          eprint!("{}", outcome.stderr);
        }
        if outcome.stderr_truncated {
          eprintln!("... (stderr truncated at {MAX_TASK_OUTPUT_BYTES} bytes)");
        }
      },
      | Some(outcome) => {
        failed_count += 1;
        let detail = if let Some(ref err) = outcome.spawn_error {
          err.clone()
        } else if outcome.status_code == Some(TIMEOUT_EXIT_CODE) {
          format!("時間切れ（終了コード {TIMEOUT_EXIT_CODE}）")
        } else if let Some(code) = outcome.status_code {
          format!("終了コード {code}")
        } else if let Some(sig) = outcome.signal {
          format!("シグナル {sig} で終了")
        } else {
          "異常終了".to_owned()
        };
        eprintln!("=== verify-model FAILED [{number}/{total}] {} ({detail}) ===", outcome.label);
        if !outcome.stdout.is_empty() {
          eprint!("{}", outcome.stdout);
        }
        if outcome.stdout_truncated {
          eprintln!("... (stdout truncated at {MAX_TASK_OUTPUT_BYTES} bytes)");
        }
        if !outcome.stderr.is_empty() {
          eprint!("{}", outcome.stderr);
        }
        if outcome.stderr_truncated {
          eprintln!("... (stderr truncated at {MAX_TASK_OUTPUT_BYTES} bytes)");
        }
        if failed_code.is_none() {
          failed_code = Some(outcome_exit_code(outcome));
        }
      },
      | None => {
        failed_count += 1;
        eprintln!("=== verify-model FAILED [{number}/{total}] {} (結果未回収) ===", tasks[idx].label);
        if failed_code.is_none() {
          failed_code = Some(ExitCode::FAILURE);
        }
      },
    }
  }

  if worker_panics > 0 {
    eprintln!("verify-model: 並列ワーカー {worker_panics} 本がパニックしました。");
    return failed_code.unwrap_or(ExitCode::FAILURE);
  }
  if failed_count > 0 {
    eprintln!("verify-model: {failed_count}/{total} 件の検査が失敗しました。");
    return failed_code.unwrap_or(ExitCode::FAILURE);
  }
  ExitCode::SUCCESS
}

fn outcome_exit_code(outcome: &TaskOutcome) -> ExitCode {
  if let Some(code) = outcome.status_code {
    let byte = u8::try_from(code).unwrap_or(1);
    return ExitCode::from(if byte == 0 { 1 } else { byte });
  }
  if let Some(signal) = outcome.signal {
    return ExitCode::from(u8::try_from(128 + signal).unwrap_or(1));
  }
  if outcome.spawn_error.is_some() {
    return ExitCode::from(2);
  }
  ExitCode::FAILURE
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

  #[test]
  fn parse_requested_jobs_handles_defaults_bounds_and_invalid_values() {
    assert_eq!(parse_requested_jobs(None), Ok(0));
    assert_eq!(parse_requested_jobs(Some(OsStr::new(""))), Ok(0));
    assert_eq!(parse_requested_jobs(Some(OsStr::new("1"))), Ok(1));
    assert_eq!(parse_requested_jobs(Some(OsStr::new("3"))), Ok(3));
    assert_eq!(parse_requested_jobs(Some(OsStr::new("999"))), Ok(u8::MAX));

    for bad in ["0", "-1", "+2", "abc", " 2", "2 ", "1.5", "99999999999999999999999999999"] {
      assert!(parse_requested_jobs(Some(OsStr::new(bad))).is_err(), "expected error for {bad:?}");
    }
  }

  #[test]
  fn jvm_args_appends_heap_limit_only_when_missing() {
    assert_eq!(jvm_args_with_heap_limit(None), "-Xmx2560m");
    assert_eq!(jvm_args_with_heap_limit(Some("")), "-Xmx2560m");
    assert_eq!(jvm_args_with_heap_limit(Some("  ")), "-Xmx2560m");
    assert_eq!(jvm_args_with_heap_limit(Some("-XX:+UseG1GC")), "-XX:+UseG1GC -Xmx2560m");
    assert_eq!(jvm_args_with_heap_limit(Some("-Xmx4096m")), "-Xmx4096m");
    assert_eq!(
      jvm_args_with_heap_limit(Some("-XX:+UseG1GC -XX:MaxRAMPercentage=50")),
      "-XX:+UseG1GC -XX:MaxRAMPercentage=50"
    );
  }

  #[test]
  fn allocate_distinct_ports_returns_unique_nonzero_ports() {
    let ports = allocate_distinct_ports(8).expect("binds 8 ephemeral ports");
    assert_eq!(ports.len(), 8);
    assert!(ports.iter().all(|&p| p > 0));
    let unique: std::collections::HashSet<u16> = ports.iter().copied().collect();
    assert_eq!(unique.len(), 8);
  }

  #[test]
  fn has_cached_apalache_prefers_quint_home_and_requires_executable_file() {
    let base = env::temp_dir().join(format!("xtask-quint-home-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let qh = base.join("custom-quint-home");
    let home = base.join("home");
    let bin = qh.join("apalache-dist-0.62.4/apalache/bin/apalache-mc");
    fs::create_dir_all(bin.parent().expect("parent")).expect("create bin parent");
    fs::create_dir_all(&home).expect("create home");
    fs::write(&bin, "#!/bin/sh\n").expect("write bin");
    #[cfg(unix)]
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o644)).expect("set non-exec");
    #[cfg(unix)]
    assert!(!has_cached_apalache(Some(qh.as_os_str()), Some(home.as_os_str())));
    #[cfg(unix)]
    fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).expect("set exec");
    assert!(has_cached_apalache(Some(qh.as_os_str()), Some(home.as_os_str())));
    assert!(!has_cached_apalache(None, Some(home.as_os_str())));
    let _ = fs::remove_dir_all(&base);
  }
}
