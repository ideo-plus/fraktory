//! Pure phase selection from NUL-separated changed paths.

use super::Plan;
use crate::mutate_model::changes::{path_end, under};

/// Whether `path[start..end]` starts with `prefix`.
const fn starts_with(path: &[u8], start: usize, end: usize, prefix: &[u8]) -> bool {
  if start > end || end > path.len() || end - start < prefix.len() {
    return false;
  }
  let mut i = 0;
  while i < prefix.len() {
    if path[start + i] != prefix[i] {
      return false;
    }
    i += 1;
  }
  true
}

/// Whether `path[start..end]` is a production Rust path under `crates/<name>/src` or `tools/<name>/src`.
#[must_use]
pub const fn is_prod_rust(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  let after_root = if starts_with(path, start, end, b"crates/") {
    start + 7
  } else if starts_with(path, start, end, b"tools/") {
    start + 6
  } else {
    return false;
  };
  let mut slash = after_root;
  while slash < end && path[slash] != b'/' {
    slash += 1;
  }
  if slash == after_root || slash >= end {
    return false;
  }
  let after_pkg = slash + 1;
  under(path, after_pkg, end, b"src")
}

/// Whether `path[start..end]` affects Quint models or MBT tests.
#[must_use]
pub const fn is_quint_relevant(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  under(path, start, end, b"models")
    || is_prod_rust(path, start, end)
    || under(path, start, end, b"crates/fraktory-domain/tests")
    || under(path, start, end, b"crates/fraktory-tool-decision/tests")
    || under(path, start, end, b"mise.toml")
}

/// Whether `path[start..end]` affects Lean proofs or generated Lean files.
#[must_use]
pub const fn is_lean_relevant(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  is_prod_rust(path, start, end)
    || under(path, start, end, b"crates/fraktory-domain/Cargo.toml")
    || under(path, start, end, b"crates/fraktory-tool-decision/Cargo.toml")
    || under(path, start, end, b"verification/lean")
    || under(path, start, end, b"models")
    || under(path, start, end, b"crates/quint-lean")
    || under(path, start, end, b"xtask")
    || under(path, start, end, b"scripts/verify-lean.sh")
    || under(path, start, end, b"mise.toml")
}

/// Whether `path[start..end]` affects Veil verification.
#[must_use]
pub const fn is_veil_relevant(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  under(path, start, end, b"models")
    || under(path, start, end, b"verification/lean-veil")
    || under(path, start, end, b"mise.toml")
}

/// Computes the execution plan from NUL-separated changed paths and mode flags.
#[must_use]
pub const fn decide(changed: &[u8], run_all: bool, pre_push: bool) -> Plan {
  let mut quint_rel = false;
  let mut lean_rel = false;
  let mut veil_rel = false;
  let mut prod_rust = false;

  let mut start = 0;
  while start < changed.len() {
    let end = path_end(changed, start);
    if is_quint_relevant(changed, start, end) {
      quint_rel = true;
    }
    if is_lean_relevant(changed, start, end) {
      lean_rel = true;
    }
    if is_veil_relevant(changed, start, end) {
      veil_rel = true;
    }
    if is_prod_rust(changed, start, end) {
      prod_rust = true;
    }
    if end >= changed.len() {
      break;
    }
    start = end + 1;
  }

  Plan {
    rust_fast: !pre_push,
    quint_check: run_all || quint_rel,
    mbt: run_all || quint_rel,
    quint_verify: !pre_push && (run_all || quint_rel),
    lean_check_generated: run_all || lean_rel,
    lean_build: !pre_push && (run_all || lean_rel),
    veil: !pre_push && (run_all || veil_rel),
    formal_evidence: run_all || prod_rust,
  }
}
