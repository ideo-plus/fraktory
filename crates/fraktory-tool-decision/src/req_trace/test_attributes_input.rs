//! Input facts for determining whether a Rust test item runs unconditionally.

/// Pure observations of outer attributes and enclosing conditional context on a Rust function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestAttributesInput {
  /// Whether the item is inside a conditional compilation (`cfg` or `cfg_attr`) block.
  pub is_conditional_context: bool,
  /// Whether the outer attributes contain the required test attribute (`test` or `quint_run`).
  pub has_test_attr: bool,
  /// Whether the outer attributes contain an `ignore` attribute.
  pub has_ignore: bool,
  /// Whether the outer attributes contain a `cfg` attribute.
  pub has_cfg: bool,
  /// Whether the outer attributes contain a `cfg_attr` attribute.
  pub has_cfg_attr: bool,
}

impl TestAttributesInput {
  /// Constructs a `TestAttributesInput`.
  #[must_use]
  pub const fn new(
    is_conditional_context: bool,
    has_test_attr: bool,
    has_ignore: bool,
    has_cfg: bool,
    has_cfg_attr: bool,
  ) -> Self {
    Self { is_conditional_context, has_test_attr, has_ignore, has_cfg, has_cfg_attr }
  }
}
