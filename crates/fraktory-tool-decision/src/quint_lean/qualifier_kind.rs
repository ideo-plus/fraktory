//! Quint definition qualifier classification.

use super::bytes::equal;

/// Qualifier of a Quint operator definition in the compiled IR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QualifierKind {
  /// `pure val` (`pureval`).
  PureVal,
  /// `pure def` (`puredef`).
  PureDef,
  /// `val`.
  Val,
  /// `def`.
  Def,
  /// `action`.
  Action,
  /// `nondet`.
  Nondet,
  /// `temporal`.
  Temporal,
  /// `run`.
  Run,
  /// Any other unrecognized qualifier.
  Unknown,
}

impl QualifierKind {
  /// Parses a Quint IR qualifier string from UTF-8 bytes.
  #[must_use]
  pub const fn parse_bytes(bytes: &[u8]) -> Self {
    if equal(bytes, b"pureval") {
      Self::PureVal
    } else if equal(bytes, b"puredef") {
      Self::PureDef
    } else if equal(bytes, b"val") {
      Self::Val
    } else if equal(bytes, b"def") {
      Self::Def
    } else if equal(bytes, b"action") {
      Self::Action
    } else if equal(bytes, b"nondet") {
      Self::Nondet
    } else if equal(bytes, b"temporal") {
      Self::Temporal
    } else if equal(bytes, b"run") {
      Self::Run
    } else {
      Self::Unknown
    }
  }
}
