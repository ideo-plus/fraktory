use core::fmt;

/// 文脈を次の stage へ渡すときの忠実度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FidelityMode {
  /// `full`。
  Full,
  /// `truncate`。
  Truncate,
  /// `compact`。
  Compact,
  /// `summary:low`。
  SummaryLow,
  /// `summary:medium`。
  SummaryMedium,
  /// `summary:high`。
  SummaryHigh,
}

/// `FidelityMode::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseFidelityModeError {
  /// 入力が空文字だった。
  Empty,
  /// 入力が FidelityMode の名前の表にない。
  UnlistedName,
}

impl FidelityMode {
  const ALL: [Self; 6] =
    [Self::Full, Self::Truncate, Self::Compact, Self::SummaryLow, Self::SummaryMedium, Self::SummaryHigh];

  /// 仕様の綴りから忠実度を得る。比較は完全一致。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseFidelityModeError::Empty`]、名前の表にない文字列なら [`ParseFidelityModeError::UnlistedName`]
  /// を返す。
  pub fn parse(text: &str) -> Result<Self, ParseFidelityModeError> {
    if text.is_empty() {
      return Err(ParseFidelityModeError::Empty);
    }
    Self::ALL.into_iter().find(|mode| mode.name() == text).ok_or(ParseFidelityModeError::UnlistedName)
  }

  const fn name(self) -> &'static str {
    match self {
      | Self::Full => "full",
      | Self::Truncate => "truncate",
      | Self::Compact => "compact",
      | Self::SummaryLow => "summary:low",
      | Self::SummaryMedium => "summary:medium",
      | Self::SummaryHigh => "summary:high",
    }
  }
}

impl fmt::Display for FidelityMode {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.name())
  }
}
