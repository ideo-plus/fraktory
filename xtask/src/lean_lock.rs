//! One `flock(2)` lock file shared by every repository on the machine, so that only one Lean extraction or build
//! (Charon, Aeneas, `lake`) runs at a time. Lean builds take most of the machine's memory, and two at once can bring
//! it down.
//!
//! The lock is taken by the outermost process only and is never passed to children: `File` opens with close-on-exec,
//! and children see `FRAKTORY_LEAN_LOCK_HELD` instead, so nested entry points do not wait on their own parent.
//! GitHub Actions gives each job its own runner, so the lock is not taken there.

use std::{
  env,
  fs::{self, File, OpenOptions, TryLockError},
  path::PathBuf,
  process::{Command, ExitCode},
};

use crate::quint_verify::{exit_code, is_github_actions};

const LOCK_FILE_ENV: &str = "FRAKTORY_LEAN_LOCK_FILE";
const HELD_ENV: &str = "FRAKTORY_LEAN_LOCK_HELD";
const DEFAULT_LOCK_FILE: &str = ".cache/lean/lean.lock";
const USAGE: &str = "使い方: cargo xtask lean-lock <コマンド> [<引数>...]";

/// The held lock. Dropping it closes the file, which releases the lock.
pub(crate) struct LeanLock {
  _file: Option<File>,
}

/// Takes the Lean lock for the rest of this process, waiting while another process holds it, and marks child
/// processes as running under it.
pub(crate) fn acquire() -> Result<LeanLock, ExitCode> {
  if is_github_actions() || env::var_os(HELD_ENV).is_some_and(|value| !value.is_empty()) {
    return Ok(LeanLock { _file: None });
  }
  let file = lock_file()?;
  env::set_var(HELD_ENV, "1");
  Ok(LeanLock { _file: Some(file) })
}

/// `lean-lock <command>...`: runs one command while holding the Lean lock, for the shell entry points.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let Some((program, rest)) = args.split_first() else {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  };
  let _lock = match acquire() {
    | Ok(lock) => lock,
    | Err(code) => return code,
  };
  match Command::new(program).args(rest).status() {
    | Ok(status) => exit_code(status),
    | Err(error) => {
      eprintln!("{program} を起動できない: {error}");
      ExitCode::from(2)
    },
  }
}

fn lock_path() -> Option<PathBuf> {
  if let Some(explicit) = env::var_os(LOCK_FILE_ENV).filter(|value| !value.is_empty()) {
    return Some(PathBuf::from(explicit));
  }
  env::var_os("HOME").filter(|value| !value.is_empty()).map(|home| PathBuf::from(home).join(DEFAULT_LOCK_FILE))
}

fn lock_file() -> Result<File, ExitCode> {
  let Some(path) = lock_path() else {
    eprintln!("Lean のロックの置き場が決まらない（{LOCK_FILE_ENV} も HOME も無い）");
    return Err(ExitCode::from(2));
  };
  if let Some(dir) = path.parent() {
    if let Err(error) = fs::create_dir_all(dir) {
      eprintln!("Lean のロックのディレクトリを作れない（{}）: {error}", dir.display());
      return Err(ExitCode::from(2));
    }
  }
  let file = match OpenOptions::new().create(true).truncate(false).write(true).open(&path) {
    | Ok(file) => file,
    | Err(error) => {
      eprintln!("Lean のロックを開けない（{}）: {error}", path.display());
      return Err(ExitCode::from(2));
    },
  };
  match file.try_lock() {
    | Ok(()) => return Ok(file),
    | Err(TryLockError::WouldBlock) => eprintln!("Lean のロック（{}）が空くのを待っています", path.display()),
    | Err(TryLockError::Error(error)) => {
      eprintln!("Lean のロックを取れない（{}）: {error}", path.display());
      return Err(ExitCode::from(2));
    },
  }
  match file.lock() {
    | Ok(()) => Ok(file),
    | Err(error) => {
      eprintln!("Lean のロックを取れない（{}）: {error}", path.display());
      Err(ExitCode::from(2))
    },
  }
}
