use core::fmt;

use super::ParseBuiltInHandlerTypeError;

/// A built-in handler type that the specification defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltInHandlerType {
  /// `start`.
  Start,
  /// `exit`.
  Exit,
  /// `codergen`.
  Codergen,
  /// `wait.human`.
  WaitHuman,
  /// `conditional`.
  Conditional,
  /// `parallel`.
  Parallel,
  /// `parallel.fan_in`.
  ParallelFanIn,
  /// `tool`.
  Tool,
  /// `stack.manager_loop`.
  StackManagerLoop,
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

  /// Gets the built-in handler type from its spelling in the specification. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseBuiltInHandlerTypeError::Empty`] for an empty string, and
  /// [`ParseBuiltInHandlerTypeError::UnlistedName`] for a string that is not in the name table.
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
// [impl->req~attractor-built-in-handler-type-names~1]
