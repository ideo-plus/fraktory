//! Which changed paths the Lean checks depend on.

use crate::mutate_model::changes::{path_end, under};

/// Whether `path[start..end]` is a path the Lean checks depend on: the verified code and its manifests, the Lean
/// project, the translation from Quint and its models, the tools, and the workflows that run them. A path is relevant
/// when it is one of these or lies under one, as a git pathspec matches.
#[must_use]
pub const fn relevant(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  // 定数の配列を添字で読むと Aeneas が止まるので、並べて書く（docs/lean-verification.md の「適用範囲の制約」）。
  under(path, start, end, b"crates/fraktory-domain/src")
    || under(path, start, end, b"crates/fraktory-domain/Cargo.toml")
    || under(path, start, end, b"crates/fraktory-tool-decision/src")
    || under(path, start, end, b"crates/fraktory-tool-decision/Cargo.toml")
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
