use alloc::string::String;
use core::fmt;

use super::{BuiltInHandlerType, ParseBuiltInHandlerTypeError};

/// 組み込みの名前と重ならない、空でない独自の handler の名前。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomHandlerType(String);

/// `CustomHandlerType::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseCustomHandlerTypeError {
  /// 入力が空文字だった。
  Empty,
  /// 組み込みの handler の名前と同じだった。どの名前と重なったかを持つ。
  BuiltInName(BuiltInHandlerType),
}

impl CustomHandlerType {
  /// 独自の handler の名前を得る。空でないことと組み込みの名前と重ならないこと以外の制限は付けない。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseCustomHandlerTypeError::Empty`]、組み込みの名前と同じなら
  /// [`ParseCustomHandlerTypeError::BuiltInName`] を返す。
  pub fn parse(text: &str) -> Result<Self, ParseCustomHandlerTypeError> {
    match BuiltInHandlerType::parse(text) {
      | Ok(built_in) => Err(ParseCustomHandlerTypeError::BuiltInName(built_in)),
      | Err(ParseBuiltInHandlerTypeError::Empty) => Err(ParseCustomHandlerTypeError::Empty),
      | Err(ParseBuiltInHandlerTypeError::UnlistedName) => Ok(Self(String::from(text))),
    }
  }
}

impl fmt::Display for CustomHandlerType {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}
