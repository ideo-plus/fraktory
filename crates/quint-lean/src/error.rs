//! Why a translation or a trace check could not be made.

use alloc::string::String;
use core::fmt;

/// Why [`crate::Model`] could not read its input or translate it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
  /// The input is not JSON. `what` names the input; `offset` is the byte where reading stopped.
  Json {
    /// The input that is not JSON.
    what: String,
    /// The byte offset where reading stopped.
    offset: usize,
    /// What the reader expected there.
    expected: String,
  },
  /// The JSON is not the IR or the trace the translation expects.
  Shape(String),
  /// The model uses a construct the translation does not handle.
  Unsupported {
    /// The construct.
    construct: String,
    /// Where it is: `file:line:column` and the enclosing definition when known.
    location: String,
  },
}

impl fmt::Display for Error {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | Error::Json { what, offset, expected } => {
        write!(f, "{what} が JSON として読めない（{offset} バイト目、期待したもの: {expected}）")
      },
      | Error::Shape(message) => write!(f, "入力の形が違う: {message}"),
      | Error::Unsupported { construct, location } => write!(f, "{location}: 変換器が対応しない構文: {construct}"),
    }
  }
}
