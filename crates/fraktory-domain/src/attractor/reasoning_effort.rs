use core::fmt;

use super::ParseReasoningEffortError;

/// How much reasoning to ask of the LLM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasoningEffort {
  /// `low`.
  Low,
  /// `medium`.
  Medium,
  /// `high`.
  High,
}

impl ReasoningEffort {
  const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

  /// Gets the reasoning effort from its spelling in the specification. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseReasoningEffortError::Empty`] for an empty string, and
  /// [`ParseReasoningEffortError::UnlistedName`] for a string that is not in the name table.
  pub fn parse(text: &str) -> Result<Self, ParseReasoningEffortError> {
    if text.is_empty() {
      return Err(ParseReasoningEffortError::Empty);
    }
    Self::ALL.into_iter().find(|effort| effort.name() == text).ok_or(ParseReasoningEffortError::UnlistedName)
  }

  const fn name(self) -> &'static str {
    match self {
      | Self::Low => "low",
      | Self::Medium => "medium",
      | Self::High => "high",
    }
  }
}

impl fmt::Display for ReasoningEffort {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.name())
  }
}
// [impl->req~attractor-reasoning-effort-names~1]
