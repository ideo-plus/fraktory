//! Known coverage artifact kinds and their placement rules.

use super::bytes::{equal, is_ascii_digit, is_ascii_lowercase};

/// Artifact kind named in `Needs:` lines and coverage tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactKind {
  /// Production Rust source under `src/`.
  Impl,
  /// Rust test code under `tests/`.
  Utest,
  /// Quint specification `.qnt`.
  Qnt,
  /// Lean 4 proof `.lean`.
  Lean,
}

impl ArtifactKind {
  /// Parses a known artifact type name from UTF-8 bytes.
  #[must_use]
  pub const fn parse_bytes(bytes: &[u8]) -> Option<Self> {
    if equal(bytes, b"impl") {
      Some(Self::Impl)
    } else if equal(bytes, b"utest") {
      Some(Self::Utest)
    } else if equal(bytes, b"qnt") {
      Some(Self::Qnt)
    } else if equal(bytes, b"lean") {
      Some(Self::Lean)
    } else {
      None
    }
  }

  /// Whether `bytes` has the syntax of an artifact type (`[a-z][a-z0-9]*`).
  #[must_use]
  pub const fn is_syntax_valid(bytes: &[u8]) -> bool {
    if bytes.is_empty() {
      return false;
    }
    if !is_ascii_lowercase(bytes[0]) {
      return false;
    }
    let mut i = 1;
    while i < bytes.len() {
      let b = bytes[i];
      if !(is_ascii_lowercase(b) || is_ascii_digit(b)) {
        return false;
      }
      i += 1;
    }
    true
  }

  /// Whether a file with `extension` and directory presence flags is allowed to carry this artifact kind.
  #[must_use]
  pub const fn admits_path(self, extension: &[u8], has_src_dir: bool, has_tests_dir: bool) -> bool {
    match self {
      | Self::Impl => equal(extension, b"rs") && has_src_dir,
      | Self::Utest => equal(extension, b"rs") && has_tests_dir,
      | Self::Qnt => equal(extension, b"qnt"),
      | Self::Lean => equal(extension, b"lean"),
    }
  }

  /// Canonical ASCII name of this artifact kind.
  #[must_use]
  pub const fn as_str(self) -> &'static str {
    match self {
      | Self::Impl => "impl",
      | Self::Utest => "utest",
      | Self::Qnt => "qnt",
      | Self::Lean => "lean",
    }
  }
}
