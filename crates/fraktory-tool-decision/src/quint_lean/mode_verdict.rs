//! Verdict for assigning a translation mode to a top-level Quint definition.

use super::TranslationMode;

/// Outcome of classifying a top-level definition's translation mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeVerdict {
  /// Accepted with the resolved translation mode.
  Accepted(TranslationMode),
  /// An `action` used by both `init` and `step` (or by neither).
  UnsupportedSharedAction,
  /// A `temporal` property, which cannot be translated as a state predicate.
  UnsupportedTemporal,
  /// A `run` test definition, which is not a transition relation.
  UnsupportedRun,
  /// Any other unsupported qualifier.
  UnsupportedQualifier,
}

impl ModeVerdict {
  /// Whether the definition is accepted for translation.
  #[must_use]
  pub const fn is_accepted(self) -> bool {
    matches!(self, Self::Accepted(_))
  }
}
