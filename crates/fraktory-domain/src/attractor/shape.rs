use core::fmt;

use super::{BuiltInHandlerType, ParseShapeError};

/// The shape of a node (specification section 2.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
  /// `Mdiamond`. The start node.
  Mdiamond,
  /// `Msquare`. The exit node.
  Msquare,
  /// `box`.
  Box,
  /// `hexagon`.
  Hexagon,
  /// `diamond`.
  Diamond,
  /// `component`.
  Component,
  /// `tripleoctagon`.
  Tripleoctagon,
  /// `parallelogram`.
  Parallelogram,
  /// `house`.
  House,
}

impl Shape {
  const ALL: [Self; 9] = [
    Self::Mdiamond,
    Self::Msquare,
    Self::Box,
    Self::Hexagon,
    Self::Diamond,
    Self::Component,
    Self::Tripleoctagon,
    Self::Parallelogram,
    Self::House,
  ];

  /// Gets the shape from its spelling in the specification. The match is exact: it rejects a different letter case and
  /// leading or trailing spaces.
  ///
  /// # Errors
  ///
  /// Returns [`ParseShapeError::Empty`] for an empty string, and [`ParseShapeError::UnlistedName`] for a string that is
  /// not in the name table.
  pub fn parse(text: &str) -> Result<Self, ParseShapeError> {
    if text.is_empty() {
      return Err(ParseShapeError::Empty);
    }
    Self::ALL.into_iter().find(|shape| shape.name() == text).ok_or(ParseShapeError::UnlistedName)
  }

  /// The built-in handler that processes a node of this shape (the mapping in specification section 2.8).
  #[must_use]
  pub const fn handler_type(self) -> BuiltInHandlerType {
    match self {
      | Self::Mdiamond => BuiltInHandlerType::Start,
      | Self::Msquare => BuiltInHandlerType::Exit,
      | Self::Box => BuiltInHandlerType::Codergen,
      | Self::Hexagon => BuiltInHandlerType::WaitHuman,
      | Self::Diamond => BuiltInHandlerType::Conditional,
      | Self::Component => BuiltInHandlerType::Parallel,
      | Self::Tripleoctagon => BuiltInHandlerType::ParallelFanIn,
      | Self::Parallelogram => BuiltInHandlerType::Tool,
      | Self::House => BuiltInHandlerType::StackManagerLoop,
    }
  }

  const fn name(self) -> &'static str {
    match self {
      | Self::Mdiamond => "Mdiamond",
      | Self::Msquare => "Msquare",
      | Self::Box => "box",
      | Self::Hexagon => "hexagon",
      | Self::Diamond => "diamond",
      | Self::Component => "component",
      | Self::Tripleoctagon => "tripleoctagon",
      | Self::Parallelogram => "parallelogram",
      | Self::House => "house",
    }
  }
}

impl fmt::Display for Shape {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.name())
  }
}
// [impl->req~attractor-shape-names~1]
// [impl->req~attractor-shape-handler-type~1]
