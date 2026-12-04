use core::fmt;

/// 仕様が定める組み込みの handler の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltInHandlerType {
  /// `start`。
  Start,
  /// `exit`。
  Exit,
  /// `codergen`。
  Codergen,
  /// `wait.human`。
  WaitHuman,
  /// `conditional`。
  Conditional,
  /// `parallel`。
  Parallel,
  /// `parallel.fan_in`。
  ParallelFanIn,
  /// `tool`。
  Tool,
  /// `stack.manager_loop`。
  StackManagerLoop,
}

/// `BuiltInHandlerType::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseBuiltInHandlerTypeError {
  /// 入力が空文字だった。
  Empty,
  /// 入力が組み込みの handler の名前の表にない。
  UnlistedName,
}

impl BuiltInHandlerType {
  const ALL: [Self; 9] = [
    Self::Start,
    Self::Exit,
    Self::Codergen,
    Self::WaitHuman,
    Self::Conditional,
    Self::Parallel,
    Self::ParallelFanIn,
    Self::Tool,
    Self::StackManagerLoop,
  ];

  /// 仕様の綴りから組み込みの handler の種類を得る。比較は完全一致。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseBuiltInHandlerTypeError::Empty`]、名前の表にない文字列なら
  /// [`ParseBuiltInHandlerTypeError::UnlistedName`] を返す。
  pub fn parse(text: &str) -> Result<Self, ParseBuiltInHandlerTypeError> {
    if text.is_empty() {
      return Err(ParseBuiltInHandlerTypeError::Empty);
    }
    Self::ALL.into_iter().find(|handler| handler.name() == text).ok_or(ParseBuiltInHandlerTypeError::UnlistedName)
  }

  const fn name(self) -> &'static str {
    match self {
      | Self::Start => "start",
      | Self::Exit => "exit",
      | Self::Codergen => "codergen",
      | Self::WaitHuman => "wait.human",
      | Self::Conditional => "conditional",
      | Self::Parallel => "parallel",
      | Self::ParallelFanIn => "parallel.fan_in",
      | Self::Tool => "tool",
      | Self::StackManagerLoop => "stack.manager_loop",
    }
  }
}

impl fmt::Display for BuiltInHandlerType {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.name())
  }
}
