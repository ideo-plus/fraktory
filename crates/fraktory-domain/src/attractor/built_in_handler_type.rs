use core::fmt;

use super::{bytes::equal, ParseBuiltInHandlerTypeError};

const START: &[u8] = b"start";
const EXIT: &[u8] = b"exit";
const CODERGEN: &[u8] = b"codergen";
const WAIT_HUMAN: &[u8] = b"wait.human";
const CONDITIONAL: &[u8] = b"conditional";
const PARALLEL: &[u8] = b"parallel";
const PARALLEL_FAN_IN: &[u8] = b"parallel.fan_in";
const TOOL: &[u8] = b"tool";
const STACK_MANAGER_LOOP: &[u8] = b"stack.manager_loop";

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
  /// Gets the built-in handler type from its spelling in the specification. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseBuiltInHandlerTypeError::Empty`] for an empty string, and
  /// [`ParseBuiltInHandlerTypeError::UnlistedName`] for a string that is not in the name table.
  pub const fn parse(text: &str) -> Result<Self, ParseBuiltInHandlerTypeError> {
    Self::parse_bytes(text.as_bytes())
  }

  /// Parses the specification spelling from raw bytes. The match is exact.
  ///
  /// # Errors
  ///
  /// Returns [`ParseBuiltInHandlerTypeError::Empty`] for an empty slice, and
  /// [`ParseBuiltInHandlerTypeError::UnlistedName`] for bytes that are not in the name table.
  pub const fn parse_bytes(bytes: &[u8]) -> Result<Self, ParseBuiltInHandlerTypeError> {
    if bytes.is_empty() {
      return Err(ParseBuiltInHandlerTypeError::Empty);
    }
    if equal(bytes, START) {
      Ok(Self::Start)
    } else if equal(bytes, EXIT) {
      Ok(Self::Exit)
    } else if equal(bytes, CODERGEN) {
      Ok(Self::Codergen)
    } else if equal(bytes, WAIT_HUMAN) {
      Ok(Self::WaitHuman)
    } else if equal(bytes, CONDITIONAL) {
      Ok(Self::Conditional)
    } else if equal(bytes, PARALLEL) {
      Ok(Self::Parallel)
    } else if equal(bytes, PARALLEL_FAN_IN) {
      Ok(Self::ParallelFanIn)
    } else if equal(bytes, TOOL) {
      Ok(Self::Tool)
    } else if equal(bytes, STACK_MANAGER_LOOP) {
      Ok(Self::StackManagerLoop)
    } else {
      Err(ParseBuiltInHandlerTypeError::UnlistedName)
    }
  }

  /// Returns the canonical specification spelling as a byte slice.
  #[must_use]
  pub const fn as_bytes(self) -> &'static [u8] {
    match self {
      | Self::Start => START,
      | Self::Exit => EXIT,
      | Self::Codergen => CODERGEN,
      | Self::WaitHuman => WAIT_HUMAN,
      | Self::Conditional => CONDITIONAL,
      | Self::Parallel => PARALLEL,
      | Self::ParallelFanIn => PARALLEL_FAN_IN,
      | Self::Tool => TOOL,
      | Self::StackManagerLoop => STACK_MANAGER_LOOP,
    }
  }

  /// Returns the canonical specification spelling as a string slice.
  #[must_use]
  pub const fn as_str(self) -> &'static str {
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
    f.write_str(self.as_str())
  }
}
// [impl->req~attractor-built-in-handler-type-names~2]
