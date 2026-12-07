//! Which changed files a gate checks.

use super::{
  bytes::{find_byte, holds_at, holds_range_at, line_end, line_ends_with},
  TranslateDir,
};

const RS: &[u8] = b".rs";
const QNT: &[u8] = b".qnt";
const LEAN_PROOFS: &[u8] = b"verification/lean/";
const CRATES: &[u8] = b"crates/";
const SRC: &[u8] = b"/src/";

/// Which changed files a gate checks. Each rule is one of the extended regular expressions that `gate.sh` gave to
/// `grep -E`, matched against one line of the changed files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetRule {
  /// `\.(rs|qnt)$`: Rust and Quint files.
  RustOrQuint,
  /// `\.qnt$`: Quint files.
  Qnt,
  /// `^(<dir>|verification/lean)/`, with one `<dir>` for each crate that `scripts/verify-lean.sh` translates.
  VerifiedByLean,
  /// `^crates/[^/]+/src/.*\.rs$`: the Rust sources of the crates.
  ProductionRust,
}

impl TargetRule {
  /// Whether the line `changed[start..end]` is a file this rule picks. `verify_lean` is the text of
  /// `scripts/verify-lean.sh`, read only by [`TargetRule::VerifiedByLean`].
  #[must_use]
  pub const fn matches(self, changed: &[u8], start: usize, end: usize, verify_lean: &[u8]) -> bool {
    match self {
      | Self::RustOrQuint => line_ends_with(changed, start, end, RS) || line_ends_with(changed, start, end, QNT),
      | Self::Qnt => line_ends_with(changed, start, end, QNT),
      | Self::VerifiedByLean => {
        proofs_prefix(changed, start, end) || under_translated_crate(changed, start, end, verify_lean)
      },
      | Self::ProductionRust => production_rust(changed, start, end),
    }
  }

  /// Whether any line of `changed` (the paths that `git diff --name-only` and `git ls-files --others` print, one per
  /// line) is a file this rule picks.
  #[must_use]
  pub const fn any(self, changed: &[u8], verify_lean: &[u8]) -> bool {
    let mut start = 0;
    while start < changed.len() {
      let end = line_end(changed, start);
      if self.matches(changed, start, end, verify_lean) {
        return true;
      }
      if end >= changed.len() {
        return false;
      }
      start = end + 1;
    }
    false
  }
}

/// Whether the line `changed[start..end]` starts with `verification/lean/`.
const fn proofs_prefix(changed: &[u8], start: usize, end: usize) -> bool {
  holds_at(changed, start, LEAN_PROOFS) && start + LEAN_PROOFS.len() <= end
}

/// Whether the line `changed[start..end]` starts with `<dir>/` for a crate directory that `verify_lean` translates.
const fn under_translated_crate(changed: &[u8], start: usize, end: usize, verify_lean: &[u8]) -> bool {
  let mut from = 0;
  while from < verify_lean.len() {
    match TranslateDir::find(verify_lean, from) {
      | None => return false,
      | Some(dir) => {
        if holds_range_at(changed, start, verify_lean, dir.start, dir.end)
          && start <= end
          && end <= changed.len()
          && dir.end - dir.start < end - start
          && changed[start + (dir.end - dir.start)] == b'/'
        {
          return true;
        }
        from = dir.next;
      },
    }
  }
  false
}

/// `^crates/[^/]+/src/.*\.rs$` on the line `changed[start..end]`. The crate name is the bytes up to the next `/`;
/// `/src/` must follow it, and `.rs` must end the line after that.
const fn production_rust(changed: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > changed.len() || !holds_at(changed, start, CRATES) {
    return false;
  }
  let name_start = start + CRATES.len();
  let name_end = find_byte(changed, name_start, end, b'/');
  if name_end == name_start || name_end >= end || !holds_at(changed, name_end, SRC) {
    return false;
  }
  let rest = name_end + SRC.len();
  rest <= end && end - rest >= RS.len() && holds_at(changed, end - RS.len(), RS)
}
