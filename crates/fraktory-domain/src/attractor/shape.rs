use core::fmt;

use super::BuiltInHandlerType;

/// Node の形（仕様 §2.8）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
  /// `Mdiamond`。開始の Node。
  Mdiamond,
  /// `Msquare`。終了の Node。
  Msquare,
  /// `box`。
  Box,
  /// `hexagon`。
  Hexagon,
  /// `diamond`。
  Diamond,
  /// `component`。
  Component,
  /// `tripleoctagon`。
  Tripleoctagon,
  /// `parallelogram`。
  Parallelogram,
  /// `house`。
  House,
}

/// `Shape::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseShapeError {
  /// 入力が空文字だった。未設定は `Option<Shape>` で表し、空文字を `None` にするのは外の層の仕事。
  Empty,
  /// 入力が Shape の名前の表にない。
  UnlistedName,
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

  /// 仕様の綴りから Shape を得る。比較は完全一致で、大文字小文字の揺れや前後の空白を受け付けない。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseShapeError::Empty`]、名前の表にない文字列なら [`ParseShapeError::UnlistedName`] を返す。
  pub fn parse(text: &str) -> Result<Self, ParseShapeError> {
    if text.is_empty() {
      return Err(ParseShapeError::Empty);
    }
    Self::ALL.into_iter().find(|shape| shape.name() == text).ok_or(ParseShapeError::UnlistedName)
  }

  /// この形の Node を処理する組み込みの handler（仕様 §2.8 の対応）。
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
