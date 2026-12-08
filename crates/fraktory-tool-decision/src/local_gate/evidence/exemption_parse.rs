//! Result of parsing one line for a Lean exemption declaration.

use super::ExemptionRecord;

/// Result of parsing a single line for a Lean exemption declaration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExemptionParse {
  /// Line does not start with the Lean exemption prefix.
  NotDeclaration,
  /// Line is a valid declaration in one of the strict 4 categories.
  Valid(ExemptionRecord),
  /// Line attempted to self-declare `aeneas-unsupported`, which is forbidden outside the allowlist.
  RejectedAeneasUnsupported,
  /// Category is missing or not one of the strict 4 categories.
  InvalidCategory,
  /// `<file:line>` field is missing or malformed.
  InvalidLocation,
  /// Reason field is empty or a placeholder (`-`, `N/A`, `none`, etc.).
  EmptyReason,
  /// Alternative verification field is missing or invalid.
  InvalidAltVerification,
}
