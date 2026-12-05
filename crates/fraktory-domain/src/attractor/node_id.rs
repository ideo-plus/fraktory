//! node の識別子 `NodeId`。
//!
//! Aeneas が変換できる形にするため、検査はバイト列を添字の `while` ループで見る。
//! 標準の `is_ascii_*` は Aeneas で中身のない宣言（axiom）になるので、範囲のパターンで判定する。

use alloc::string::String;
use core::fmt;

/// `[A-Za-z_][A-Za-z0-9_]*`（ASCII）に合う、node の識別子。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeId(String);

/// `NodeId::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseNodeIdError {
  /// 入力が空文字だった。未設定は `Option<NodeId>` で表し、空文字を `None` にするのは外の層の仕事。
  Empty,
  /// 先頭の文字が ASCII の英字か `_` ではない（数字、記号、空白、ASCII でない文字）。
  InvalidStart,
  /// 先頭より後ろの文字が ASCII の英数字か `_` ではない。
  InvalidCharacter {
    /// 0 から数えた、最初に規則に合わない文字の位置（1 以上）。
    index: usize,
  },
}

impl NodeId {
  /// 識別子の文字列から作る。
  ///
  /// # Errors
  ///
  /// 空文字なら [`ParseNodeIdError::Empty`]、先頭の文字が規則に合わなければ [`ParseNodeIdError::InvalidStart`]、
  /// 2文字目以降に規則に合わない文字があれば、最初のものの位置を持つ [`ParseNodeIdError::InvalidCharacter`] を返す。
  pub fn parse(text: &str) -> Result<Self, ParseNodeIdError> {
    match check_identifier(text.as_bytes()) {
      | Ok(()) => Ok(Self(String::from(text))),
      | Err(error) => Err(error),
    }
  }
}

impl fmt::Display for NodeId {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

/// 識別子の先頭に置ける ASCII の文字（英字と `_`）のバイトか。
const fn is_identifier_start(byte: u8) -> bool {
  matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'_')
}

/// 識別子の2文字目以降に置ける ASCII の文字（英数字と `_`）のバイトか。
const fn is_identifier_continue(byte: u8) -> bool {
  matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_')
}

/// バイト列が `[A-Za-z_][A-Za-z0-9_]*` に合うか。合わなければ、最初に合わない理由と位置を返す。
///
/// 規則に合う文字はすべて1バイトの ASCII なので、最初に合わないバイトの位置は文字の位置と一致する。
const fn check_identifier(bytes: &[u8]) -> Result<(), ParseNodeIdError> {
  if bytes.is_empty() {
    return Err(ParseNodeIdError::Empty);
  }
  if !is_identifier_start(bytes[0]) {
    return Err(ParseNodeIdError::InvalidStart);
  }
  let mut index = 1;
  while index < bytes.len() {
    if !is_identifier_continue(bytes[index]) {
      return Err(ParseNodeIdError::InvalidCharacter { index });
    }
    index += 1;
  }
  Ok(())
}
