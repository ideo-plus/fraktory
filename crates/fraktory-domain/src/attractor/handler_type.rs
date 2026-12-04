use core::fmt;

use super::{BuiltInHandlerType, CustomHandlerType, ParseCustomHandlerTypeError};

/// Node の handler の種類。組み込みか独自か。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerType {
  /// 仕様が定める組み込みの handler。
  BuiltIn(BuiltInHandlerType),
  /// 組み込みの名前と重ならない独自の handler。
  Custom(CustomHandlerType),
}

/// `HandlerType::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseHandlerTypeError {
  /// 入力が空文字だった。
  Empty,
}

impl HandlerType {
  /// handler の名前を、組み込みの名前なら `BuiltIn`、それ以外なら `Custom` に分ける。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseHandlerTypeError::Empty`] を返す。
  pub fn parse(text: &str) -> Result<Self, ParseHandlerTypeError> {
    match CustomHandlerType::parse(text) {
      | Ok(custom) => Ok(Self::Custom(custom)),
      | Err(ParseCustomHandlerTypeError::BuiltInName(built_in)) => Ok(Self::BuiltIn(built_in)),
      | Err(ParseCustomHandlerTypeError::Empty) => Err(ParseHandlerTypeError::Empty),
    }
  }
}

impl fmt::Display for HandlerType {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | Self::BuiltIn(built_in) => built_in.fmt(f),
      | Self::Custom(custom) => custom.fmt(f),
    }
  }
}
