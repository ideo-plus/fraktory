//! Strict 4 self-declarable categories for Lean exemptions.

/// Allowed self-declared categories for Lean exemptions in PR bodies or commit messages.
///
/// `aeneas-unsupported` is intentionally excluded: true toolchain limitations must be tracked in
/// `docs/lean-allowlist.tsv` with an issue and alternative verification, never self-declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExemptionKind {
  /// Concurrency, async runtime, channels, or host execution boundary.
  ConcurrencyAsync,
  /// FFI, `unsafe`, OS/I/O, or external adapter code.
  FfiUnsafeIo,
  /// CI, documentation, or non-decider code.
  CiDocsNonDecider,
  /// Thin delegation layer calling an already-verified decider.
  ThinDelegationOnly,
}
