//! A JSON reader for the Quint IR and the ITF traces.
//!
//! Numbers keep their text, because Quint integers are unbounded and must not pass through `f64` or `i64`.

use alloc::{
  string::{String, ToString},
  vec::Vec,
};

use crate::error::Error;

/// A JSON value. Objects keep their members in the order of the text, and numbers keep their text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Json {
  /// `null`.
  Null,
  /// `true` or `false`.
  Bool(bool),
  /// A number, as written.
  Number(String),
  /// A string.
  String(String),
  /// An array.
  Array(Vec<Json>),
  /// An object, with its members in the order of the text.
  Object(Vec<(String, Json)>),
}

/// Why a text is not JSON, with the byte offset where reading stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct JsonError {
  pub(crate) offset: usize,
  pub(crate) expected: &'static str,
}

impl Json {
  /// Reads a whole text as one JSON value. `what` names the text in the error.
  ///
  /// # Errors
  ///
  /// Returns [`Error::Json`] when the text is not JSON.
  pub fn read(what: &str, text: &str) -> Result<Json, Error> {
    Json::parse(text).map_err(|JsonError { offset, expected }| Error::Json {
      what: what.to_string(),
      offset,
      expected: expected.to_string(),
    })
  }

  /// Reads a whole text as one JSON value.
  pub(crate) fn parse(text: &str) -> Result<Json, JsonError> {
    let mut reader = Reader { bytes: text.as_bytes(), at: 0, depth: 0 };
    let value = reader.value()?;
    reader.skip_space();
    if reader.at != reader.bytes.len() {
      return Err(reader.error("the end of the text"));
    }
    Ok(value)
  }

  /// The member `key` of an object.
  #[must_use]
  pub fn get(&self, key: &str) -> Option<&Json> {
    match self {
      | Json::Object(members) => members.iter().find(|(name, _)| name == key).map(|(_, value)| value),
      | _ => None,
    }
  }

  /// The text of a string.
  #[must_use]
  pub fn as_str(&self) -> Option<&str> {
    match self {
      | Json::String(text) => Some(text),
      | _ => None,
    }
  }

  /// The items of an array.
  #[must_use]
  pub fn as_array(&self) -> Option<&[Json]> {
    match self {
      | Json::Array(items) => Some(items),
      | _ => None,
    }
  }

  /// The members of an object.
  #[must_use]
  pub fn as_object(&self) -> Option<&[(String, Json)]> {
    match self {
      | Json::Object(members) => Some(members),
      | _ => None,
    }
  }
}

// 入れ子の深さの上限。壊れた入力で再帰が尽きないようにする。
const MAX_DEPTH: usize = 512;

struct Reader<'a> {
  bytes: &'a [u8],
  at: usize,
  depth: usize,
}

impl Reader<'_> {
  const fn error(&self, expected: &'static str) -> JsonError {
    JsonError { offset: self.at, expected }
  }

  fn skip_space(&mut self) {
    while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.bytes.get(self.at) {
      self.at += 1;
    }
  }

  fn eat(&mut self, byte: u8) -> bool {
    if self.bytes.get(self.at) == Some(&byte) {
      self.at += 1;
      true
    } else {
      false
    }
  }

  fn literal(&mut self, word: &str, value: Json) -> Result<Json, JsonError> {
    if self.bytes[self.at..].starts_with(word.as_bytes()) {
      self.at += word.len();
      Ok(value)
    } else {
      Err(self.error("a JSON value"))
    }
  }

  fn value(&mut self) -> Result<Json, JsonError> {
    self.skip_space();
    match self.bytes.get(self.at) {
      | Some(b'n') => self.literal("null", Json::Null),
      | Some(b't') => self.literal("true", Json::Bool(true)),
      | Some(b'f') => self.literal("false", Json::Bool(false)),
      | Some(b'"') => self.string().map(Json::String),
      | Some(b'[') => self.nested(Reader::array),
      | Some(b'{') => self.nested(Reader::object),
      | Some(b'-' | b'0'..=b'9') => self.number(),
      | _ => Err(self.error("a JSON value")),
    }
  }

  fn nested(&mut self, read: fn(&mut Self) -> Result<Json, JsonError>) -> Result<Json, JsonError> {
    if self.depth == MAX_DEPTH {
      return Err(self.error("less nesting"));
    }
    self.depth += 1;
    let value = read(self);
    self.depth -= 1;
    value
  }

  fn array(&mut self) -> Result<Json, JsonError> {
    self.at += 1;
    let mut items = Vec::new();
    self.skip_space();
    if self.eat(b']') {
      return Ok(Json::Array(items));
    }
    loop {
      items.push(self.value()?);
      self.skip_space();
      if self.eat(b']') {
        return Ok(Json::Array(items));
      }
      if !self.eat(b',') {
        return Err(self.error("`,` or `]`"));
      }
    }
  }

  fn object(&mut self) -> Result<Json, JsonError> {
    self.at += 1;
    let mut members = Vec::new();
    self.skip_space();
    if self.eat(b'}') {
      return Ok(Json::Object(members));
    }
    loop {
      self.skip_space();
      if self.bytes.get(self.at) != Some(&b'"') {
        return Err(self.error("a member name"));
      }
      let name = self.string()?;
      self.skip_space();
      if !self.eat(b':') {
        return Err(self.error("`:`"));
      }
      let value = self.value()?;
      members.push((name, value));
      self.skip_space();
      if self.eat(b'}') {
        return Ok(Json::Object(members));
      }
      if !self.eat(b',') {
        return Err(self.error("`,` or `}`"));
      }
    }
  }

  fn digits(&mut self) -> usize {
    let start = self.at;
    while let Some(b'0'..=b'9') = self.bytes.get(self.at) {
      self.at += 1;
    }
    self.at - start
  }

  fn number(&mut self) -> Result<Json, JsonError> {
    let start = self.at;
    self.eat(b'-');
    if self.digits() == 0 {
      return Err(self.error("a digit"));
    }
    if self.eat(b'.') && self.digits() == 0 {
      return Err(self.error("a digit"));
    }
    if self.eat(b'e') || self.eat(b'E') {
      if !self.eat(b'+') {
        self.eat(b'-');
      }
      if self.digits() == 0 {
        return Err(self.error("a digit"));
      }
    }
    let text = core::str::from_utf8(&self.bytes[start..self.at]).map_err(|_| self.error("a number"))?;
    Ok(Json::Number(String::from(text)))
  }

  fn hex4(&mut self) -> Result<u32, JsonError> {
    let mut code = 0;
    for _ in 0..4 {
      let digit = match self.bytes.get(self.at) {
        | Some(byte @ b'0'..=b'9') => byte - b'0',
        | Some(byte @ b'a'..=b'f') => byte - b'a' + 10,
        | Some(byte @ b'A'..=b'F') => byte - b'A' + 10,
        | _ => return Err(self.error("a hexadecimal digit")),
      };
      code = code * 16 + u32::from(digit);
      self.at += 1;
    }
    Ok(code)
  }

  fn escape(&mut self, out: &mut String) -> Result<(), JsonError> {
    let byte = *self.bytes.get(self.at).ok_or_else(|| self.error("an escape"))?;
    self.at += 1;
    let simple = match byte {
      | b'"' => '"',
      | b'\\' => '\\',
      | b'/' => '/',
      | b'b' => '\u{8}',
      | b'f' => '\u{c}',
      | b'n' => '\n',
      | b'r' => '\r',
      | b't' => '\t',
      | b'u' => {
        let mut code = self.hex4()?;
        if (0xD800..0xDC00).contains(&code) {
          if !(self.eat(b'\\') && self.eat(b'u')) {
            return Err(self.error("a low surrogate"));
          }
          let low = self.hex4()?;
          if !(0xDC00..0xE000).contains(&low) {
            return Err(self.error("a low surrogate"));
          }
          code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
        }
        char::from_u32(code).ok_or_else(|| self.error("a Unicode scalar value"))?
      },
      | _ => return Err(self.error("an escape")),
    };
    out.push(simple);
    Ok(())
  }

  fn string(&mut self) -> Result<String, JsonError> {
    self.at += 1;
    let mut out = String::new();
    loop {
      let start = self.at;
      while let Some(&byte) = self.bytes.get(self.at) {
        if byte == b'"' || byte == b'\\' || byte < 0x20 {
          break;
        }
        self.at += 1;
      }
      out.push_str(core::str::from_utf8(&self.bytes[start..self.at]).map_err(|_| self.error("UTF-8 text"))?);
      match self.bytes.get(self.at) {
        | Some(b'"') => {
          self.at += 1;
          return Ok(out);
        },
        | Some(b'\\') => {
          self.at += 1;
          self.escape(&mut out)?;
        },
        | _ => return Err(self.error("the end of the string")),
      }
    }
  }
}
