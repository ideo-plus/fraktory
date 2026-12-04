use core::fmt;

/// LLM に求める推論の度合い。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasoningEffort {
  /// `low`。
  Low,
  /// `medium`。
  Medium,
  /// `high`。
  High,
}

/// `ReasoningEffort::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseReasoningEffortError {
  /// 入力が空文字だった。
  Empty,
  /// 入力が ReasoningEffort の名前の表にない。
  UnlistedName,
}

impl ReasoningEffort {
  const ALL: [Self; 3] = [Self::Low, Self::Medium, Self::High];

  /// 仕様の綴りから推論の度合いを得る。比較は完全一致。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseReasoningEffortError::Empty`]、名前の表にない文字列なら
  /// [`ParseReasoningEffortError::UnlistedName`] を返す。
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
