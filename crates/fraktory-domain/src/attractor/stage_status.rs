use core::fmt;

/// stage の実行結果の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageStatus {
  /// `success`。
  Success,
  /// `partial_success`。
  PartialSuccess,
  /// `retry`。
  Retry,
  /// `fail`。
  Fail,
  /// `skipped`。
  Skipped,
}

/// `StageStatus::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseStageStatusError {
  /// 入力が空文字だった。
  Empty,
  /// 入力が StageStatus の名前の表にない。
  UnlistedName,
}

impl StageStatus {
  const ALL: [Self; 5] = [Self::Success, Self::PartialSuccess, Self::Retry, Self::Fail, Self::Skipped];

  /// 仕様の綴りから stage の状態を得る。比較は完全一致。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseStageStatusError::Empty`]、名前の表にない文字列なら [`ParseStageStatusError::UnlistedName`]
  /// を返す。
  pub fn parse(text: &str) -> Result<Self, ParseStageStatusError> {
    if text.is_empty() {
      return Err(ParseStageStatusError::Empty);
    }
    Self::ALL.into_iter().find(|status| status.name() == text).ok_or(ParseStageStatusError::UnlistedName)
  }

  const fn name(self) -> &'static str {
    match self {
      | Self::Success => "success",
      | Self::PartialSuccess => "partial_success",
      | Self::Retry => "retry",
      | Self::Fail => "fail",
      | Self::Skipped => "skipped",
    }
  }
}

impl fmt::Display for StageStatus {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.name())
  }
}
