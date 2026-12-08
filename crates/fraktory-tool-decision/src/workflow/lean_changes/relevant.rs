//! Which changed paths the Lean checks depend on.

use crate::mutate_model::changes::{path_end, under};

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

const fn is_crate_or_tool_source_or_manifest(path: &[u8], start: usize, end: usize) -> bool {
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
  under(path, after_pkg, end, b"src") || under(path, after_pkg, end, b"Cargo.toml")
}

/// Whether `path[start..end]` is a path the Lean checks depend on: production Rust sources and manifests under
/// `crates/` and `tools/`, root workspace manifests and toolchain pins, the Lean project and allowlist, the
/// translation from Quint and its models, the tools, and the workflows that run them.
#[must_use]
pub const fn relevant(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  // 定数の配列を添字で読むと Aeneas が止まるので、並べて書く（docs/lean-verification.md の「適用範囲の制約」）。
  is_crate_or_tool_source_or_manifest(path, start, end)
    || under(path, start, end, b"Cargo.toml")
    || under(path, start, end, b"Cargo.lock")
    || under(path, start, end, b"rust-toolchain.toml")
    || under(path, start, end, b"docs/lean-allowlist.tsv")
    || under(path, start, end, b"verification/lean")
    || under(path, start, end, b"mise.toml")
    || under(path, start, end, b"scripts/verify-lean.sh")
    || under(path, start, end, b"models")
    || under(path, start, end, b"crates/quint-lean")
    || under(path, start, end, b"xtask")
    || under(path, start, end, b".github/actions/quint-evaluator")
    || under(path, start, end, b".github/workflows/ci.yml")
    || under(path, start, end, b".github/workflows/main-pr-ci.yml")
}

/// Whether any path of `changed` is relevant. `changed` holds the paths that `git diff --name-only -z` prints, each
/// ended by a NUL byte.
#[must_use]
pub const fn any_relevant(changed: &[u8]) -> bool {
  let mut start = 0;
  while start < changed.len() {
    let end = path_end(changed, start);
    if relevant(changed, start, end) {
      return true;
    }
    if end >= changed.len() {
      return false;
    }
    start = end + 1;
  }
  false
}
