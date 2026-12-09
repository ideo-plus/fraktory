//! Which changed paths the Veil full-state check depends on.

use crate::mutate_model::changes::{path_end, under};

/// Whether `path[start..end]` is a path that affects the Veil full-state check (`models/attractor/value_rules.qnt`,
/// `models/attractor/types.qnt`, toolchain pins, workspace manifests, `xtask`, workflow decision logic and its direct
/// helper modules, and CI workflows).
#[must_use]
pub const fn relevant(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  // 定数の配列を添字で読むと Aeneas が止まるので、並べて書く（docs/lean-verification.md の「適用範囲の制約」）。
  under(path, start, end, b"models/attractor/value_rules.qnt")
    || under(path, start, end, b"models/attractor/types.qnt")
    || under(path, start, end, b"mise.toml")
    || under(path, start, end, b"Cargo.toml")
    || under(path, start, end, b"Cargo.lock")
    || under(path, start, end, b".cargo")
    || under(path, start, end, b"rust-toolchain.toml")
    || under(path, start, end, b"xtask")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/lib.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/workflow.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/workflow")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/mutate_model.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/mutate_model/changes.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/mutate_model/changes")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/gate.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/gate/bytes.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/Cargo.toml")
    || under(path, start, end, b".github/workflows/ci.yml")
    || under(path, start, end, b".github/workflows/main-pr-ci.yml")
}

/// Whether any path of `changed` is relevant to the Veil full-state check. `changed` holds the paths that
/// `git diff --name-only -z` prints, each ended by a NUL byte.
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
