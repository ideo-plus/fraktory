//! The node identifier `NodeId`.
//!
//! The check walks the bytes with an indexed `while` loop so that Aeneas can translate it.
//! The standard `is_ascii_*` functions become bodiless declarations (axioms) in Aeneas, so the check uses range
//! patterns.

use alloc::string::String;
use core::fmt;

use super::ParseNodeIdError;

/// A node identifier that matches `[A-Za-z_][A-Za-z0-9_]*` (ASCII).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeId(String);

impl NodeId {
  /// Parses an identifier string.
  ///
  /// # Errors
  ///
  /// Returns [`ParseNodeIdError::Empty`] for an empty string, [`ParseNodeIdError::InvalidStart`] when the first
  /// character breaks the rule, and [`ParseNodeIdError::InvalidCharacter`] with the position of the first offending
  /// character when a later character breaks the rule.
  pub fn parse(text: &str) -> Result<Self, ParseNodeIdError> {
    match check_identifier(text.as_bytes()) {
      | Ok(()) => Ok(Self(String::from(text))),
      | Err(error) => Err(error),
    }
  }
}

impl fmt::Display for NodeId {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

/// Whether the byte is an ASCII character allowed at the start of an identifier (a letter or `_`).
const fn is_identifier_start(byte: u8) -> bool {
  matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'_')
}

/// Whether the byte is an ASCII character allowed after the start of an identifier (a letter, a digit, or `_`).
const fn is_identifier_continue(byte: u8) -> bool {
  matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_')
}

/// Checks that the bytes match `[A-Za-z_][A-Za-z0-9_]*`. Otherwise returns the reason and position of the first
/// mismatch.
///
/// Every allowed character is a one-byte ASCII character, so the position of the first mismatching byte equals the
/// position of the character.
const fn check_identifier(bytes: &[u8]) -> Result<(), ParseNodeIdError> {
  if bytes.is_empty() {
    return Err(ParseNodeIdError::Empty);
  }
  if !is_identifier_start(bytes[0]) {
    return Err(ParseNodeIdError::InvalidStart);
  }
  let mut index = 1;
  while index < bytes.len() {
    if !is_identifier_continue(bytes[index]) {
      return Err(ParseNodeIdError::InvalidCharacter { index });
    }
    index += 1;
  }
  Ok(())
}
// [impl->req~attractor-node-id~1]
