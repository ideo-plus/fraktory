//! A value of an expression.

/// A value of an `if:` expression, as `scripts/test-workflow-triggers.mjs` held it in JavaScript.
///
/// Strings and objects are numbered by the caller. Two strings get the same number exactly when they are equal
/// ignoring the case of ASCII letters, and the empty string gets 0. Two objects get the same number exactly when they
/// are the same object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value {
  /// A property that the event does not have (`undefined`).
  Undefined,
  /// `null`, or a property read through something that is not an object.
  Null,
  /// `true` or `false`.
  Bool(bool),
  /// A number.
  Number(u64),
  /// A string, by its number. 0 is the empty string.
  Text(u32),
  /// An object, by its number.
  Object(u32),
}

impl Value {
  /// Whether the value counts as true: everything but `undefined`, `null`, `false`, `0`, and the empty string.
  #[must_use]
  pub const fn truthy(self) -> bool {
    !matches!(self, Self::Undefined | Self::Null | Self::Bool(false) | Self::Number(0) | Self::Text(0))
  }

  /// Whether `==` holds: two strings equal ignoring case, or two values of the same kind with the same content. A
  /// value never equals a value of another kind (`undefined` is not `null`).
  #[must_use]
  pub const fn same(self, other: Self) -> bool {
    match (self, other) {
      | (Self::Undefined, Self::Undefined) | (Self::Null, Self::Null) => true,
      | (Self::Bool(left), Self::Bool(right)) => left == right,
      | (Self::Number(left), Self::Number(right)) => left == right,
      | (Self::Text(left), Self::Text(right)) | (Self::Object(left), Self::Object(right)) => left == right,
      | _ => false,
    }
  }
}
