/// Why `Shape::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseShapeError {
  /// The input was empty. An unset value is `Option<Shape>`; turning an empty string into `None` is the job of an outer
  /// layer.
  Empty,
  /// The input is not in the table of Shape names.
  UnlistedName,
}
