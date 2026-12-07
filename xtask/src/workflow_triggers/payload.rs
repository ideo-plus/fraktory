//! The payloads of the events, as the JavaScript objects that `scripts/test-workflow-triggers.mjs` built.

use std::collections::HashMap;

use fraktory_tool_decision::workflow::trigger::Value;

/// A JavaScript value of a payload. A missing property is `undefined`, so an object does not hold it.
#[derive(Clone, Debug)]
pub(crate) enum Js {
  Null,
  Number(u64),
  Text(String),
  Object(Vec<(String, Js)>),
}

impl Js {
  pub(crate) fn object(entries: &[(&str, Js)]) -> Self {
    Self::Object(entries.iter().map(|(key, value)| ((*key).to_owned(), value.clone())).collect())
  }

  pub(crate) fn text(text: &str) -> Self {
    Self::Text(text.to_owned())
  }

  /// The own property `key`, as `object[key]` reads it. `None` is `undefined`.
  pub(crate) fn get(&self, key: &str) -> Option<&Js> {
    match self {
      | Self::Object(entries) => entries.iter().rev().find(|(name, _)| name == key).map(|(_, value)| value),
      | _ => None,
    }
  }
}

/// What a property chain reads: a value of the payload, `undefined`, or the `null` that a read through a value that is
/// not an object gives.
#[derive(Clone, Copy)]
pub(crate) enum Read<'a> {
  Undefined,
  Null,
  Found(&'a Js),
}

impl<'a> Read<'a> {
  /// `result !== null && typeof result === 'object' ? result[key] : null`.
  pub(crate) fn key(self, key: &str) -> Self {
    match self {
      | Self::Found(value @ Js::Object(_)) => value.get(key).map_or(Self::Undefined, Self::Found),
      | _ => Self::Null,
    }
  }
}

/// Numbers strings and objects for [`Value`]: strings that are equal ignoring case get one number, the empty string
/// gets 0, and each object gets its own number.
#[derive(Default)]
pub(crate) struct Numbering {
  texts: HashMap<String, u32>,
  objects: HashMap<usize, u32>,
}

impl Numbering {
  pub(crate) fn text(&mut self, text: &str) -> Value {
    let folded = text.to_lowercase();
    if folded.is_empty() {
      return Value::Text(0);
    }
    let next = u32::try_from(self.texts.len() + 1).expect("fewer than 2^32 strings");
    Value::Text(*self.texts.entry(folded).or_insert(next))
  }

  /// The string that got the number, in lowercase.
  pub(crate) fn folded(&self, id: u32) -> &str {
    self.texts.iter().find(|(_, known)| **known == id).map_or("", |(text, _)| text.as_str())
  }

  pub(crate) fn value(&mut self, read: Read<'_>) -> Value {
    match read {
      | Read::Undefined => Value::Undefined,
      | Read::Null | Read::Found(Js::Null) => Value::Null,
      | Read::Found(Js::Number(value)) => Value::Number(*value),
      | Read::Found(Js::Text(text)) => self.text(text),
      | Read::Found(object @ Js::Object(_)) => {
        let next = u32::try_from(self.objects.len() + 1).expect("fewer than 2^32 objects");
        Value::Object(*self.objects.entry(std::ptr::from_ref(object) as usize).or_insert(next))
      },
    }
  }
}
