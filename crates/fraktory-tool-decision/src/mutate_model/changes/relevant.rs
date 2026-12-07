//! Which changed paths the mutation testing depends on.

use crate::gate::holds_at;

/// The end of the definitions of mutants (the pathspec `:(glob)**/*.mutants.json`).
const MUTANTS_JSON: &[u8] = b".mutants.json";

/// Whether `path[start..end]` is a path the mutation testing depends on: the models, the definitions of mutants, the
/// thin entry of this decision, the drivers of the model-based tests and the code they check, the decisions and the
/// command of the mutation testing, the workflow, the setup of the Quint evaluator, or the tool versions. A path is
/// relevant when it is one of these or lies under one, as a git pathspec matches.
#[must_use]
pub const fn relevant(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  // 定数の配列を添字で読むと Aeneas が止まるので、並べて書く（docs/lean-verification.md の「適用範囲の制約」）。
  under(path, start, end, b"models")
    || mutants_json(path, start, end)
    || under(path, start, end, b"scripts/mutate-model-changes.sh")
    || under(path, start, end, b"crates/fraktory-domain/tests/value_rules_mbt.rs")
    || under(path, start, end, b"crates/fraktory-domain/src/attractor.rs")
    || under(path, start, end, b"crates/fraktory-domain/src/attractor")
    || under(path, start, end, b"crates/fraktory-tool-decision/tests/gate_mbt.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/gate.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/gate")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/mutate_model.rs")
    || under(path, start, end, b"crates/fraktory-tool-decision/src/mutate_model")
    || under(path, start, end, b"xtask/src/mutate_model.rs")
    || under(path, start, end, b"xtask/src/mutate_model")
    || under(path, start, end, b"xtask/src/quint_lean.rs")
    || under(path, start, end, b"xtask/src/main.rs")
    || under(path, start, end, b"crates/quint-lean/src/json.rs")
    || under(path, start, end, b".github/workflows/ci.yml")
    || under(path, start, end, b".github/actions/quint-evaluator")
    || under(path, start, end, b"mise.toml")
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

/// The end of the path that starts at `start`: the index of the next NUL byte, or the length of `changed`.
pub(crate) const fn path_end(changed: &[u8], start: usize) -> usize {
  let mut index = start;
  while index < changed.len() {
    if changed[index] == 0 {
      return index;
    }
    index += 1;
  }
  changed.len()
}

/// Whether `path[start..end]` is `prefix` or lies under it.
pub(crate) const fn under(path: &[u8], start: usize, end: usize, prefix: &[u8]) -> bool {
  if start > end || end - start < prefix.len() || !holds_at(path, start, prefix) {
    return false;
  }
  end - start == prefix.len() || (start + prefix.len() < path.len() && path[start + prefix.len()] == b'/')
}

/// Whether the last part of `path[start..end]` matches `*.mutants.json`.
const fn mutants_json(path: &[u8], start: usize, end: usize) -> bool {
  start <= end && end - start >= MUTANTS_JSON.len() && holds_at(path, end - MUTANTS_JSON.len(), MUTANTS_JSON)
}
