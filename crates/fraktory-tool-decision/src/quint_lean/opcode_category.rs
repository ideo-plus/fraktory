//! Classification of Quint IR expression and action opcodes for Lean translation.

use super::bytes::equal;

/// High-level translation category for a Quint IR `App` opcode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpcodeCategory {
  /// Total integer arithmetic (`iadd`, `isub`, `imul`, `iuminus`).
  Arithmetic,
  /// Partial integer arithmetic requiring non-zero divisor guard (`idiv`, `imod`).
  PartialArithmetic,
  /// Order and equality comparisons (`ilt`, `ilte`, `igt`, `igte`, `eq`, `neq`).
  Comparison,
  /// Logical connectives (`and`, `or`, `implies`, `iff`, `not`).
  Logic,
  /// Conditional expression (`ite`).
  Conditional,
  /// Supported set, list, tuple, map, and record operations.
  Collection,
  /// Sum-type pattern match (`matchVariant`).
  MatchVariant,
  /// Unsupported record update or reflection (`with`, `fieldNames`).
  UnsupportedRecordOp,
  /// Unsupported list operations (`range`, `append`, `head`, `tail`, `slice`, `replaceAt`, `select`, `foldr`).
  UnsupportedListOp,
  /// Stray `variant` outside a sum type declaration.
  UnsupportedVariant,
  /// `oneOf` used outside a `nondet` action binding.
  UnsupportedOneOf,
  /// Unsupported set `fold`.
  UnsupportedSetFold,
  /// Unsupported test/temporal action operators (`then`, `reps`, `expect`, `fail`, `assert`, `next`).
  UnsupportedActionOp,
  /// User-defined constructor or operator call.
  UserDefined,
}

impl OpcodeCategory {
  /// Whether this opcode category is supported in expression translation.
  #[must_use]
  pub const fn is_supported(self) -> bool {
    matches!(
      self,
      Self::Arithmetic
        | Self::PartialArithmetic
        | Self::Comparison
        | Self::Logic
        | Self::Conditional
        | Self::Collection
        | Self::MatchVariant
        | Self::UserDefined
    )
  }

  /// Classifies a Quint IR opcode byte slice.
  #[must_use]
  pub const fn classify_bytes(bytes: &[u8]) -> Self {
    if is_arithmetic_opcode(bytes) {
      return Self::Arithmetic;
    }
    if equal(bytes, b"idiv") {
      return Self::PartialArithmetic;
    }
    if equal(bytes, b"imod") {
      return Self::PartialArithmetic;
    }
    if is_comparison_opcode(bytes) {
      return Self::Comparison;
    }
    if is_logic_opcode(bytes) {
      return Self::Logic;
    }
    if equal(bytes, b"ite") {
      return Self::Conditional;
    }
    if is_collection_opcode(bytes) {
      return Self::Collection;
    }
    if equal(bytes, b"matchVariant") {
      return Self::MatchVariant;
    }
    if equal(bytes, b"with") {
      return Self::UnsupportedRecordOp;
    }
    if equal(bytes, b"fieldNames") {
      return Self::UnsupportedRecordOp;
    }
    if is_unsupported_list_opcode(bytes) {
      return Self::UnsupportedListOp;
    }
    if equal(bytes, b"variant") {
      return Self::UnsupportedVariant;
    }
    if equal(bytes, b"oneOf") {
      return Self::UnsupportedOneOf;
    }
    if equal(bytes, b"fold") {
      return Self::UnsupportedSetFold;
    }
    if is_unsupported_action_opcode(bytes) {
      return Self::UnsupportedActionOp;
    }
    Self::UserDefined
  }
}

const fn is_arithmetic_opcode(bytes: &[u8]) -> bool {
  if equal(bytes, b"iadd") {
    return true;
  }
  if equal(bytes, b"isub") {
    return true;
  }
  if equal(bytes, b"imul") {
    return true;
  }
  equal(bytes, b"iuminus")
}

const fn is_comparison_opcode(bytes: &[u8]) -> bool {
  if equal(bytes, b"ilt") {
    return true;
  }
  if equal(bytes, b"ilte") {
    return true;
  }
  if equal(bytes, b"igt") {
    return true;
  }
  if equal(bytes, b"igte") {
    return true;
  }
  if equal(bytes, b"eq") {
    return true;
  }
  equal(bytes, b"neq")
}

const fn is_logic_opcode(bytes: &[u8]) -> bool {
  if equal(bytes, b"and") {
    return true;
  }
  if equal(bytes, b"or") {
    return true;
  }
  if equal(bytes, b"implies") {
    return true;
  }
  if equal(bytes, b"iff") {
    return true;
  }
  equal(bytes, b"not")
}

const fn is_set_or_tuple_opcode(bytes: &[u8]) -> bool {
  if equal(bytes, b"Set") {
    return true;
  }
  if equal(bytes, b"contains") {
    return true;
  }
  if equal(bytes, b"in") {
    return true;
  }
  if equal(bytes, b"subseteq") {
    return true;
  }
  if equal(bytes, b"union") {
    return true;
  }
  if equal(bytes, b"intersect") {
    return true;
  }
  if equal(bytes, b"exclude") {
    return true;
  }
  if equal(bytes, b"size") {
    return true;
  }
  if equal(bytes, b"map") {
    return true;
  }
  if equal(bytes, b"filter") {
    return true;
  }
  if equal(bytes, b"forall") {
    return true;
  }
  if equal(bytes, b"exists") {
    return true;
  }
  if equal(bytes, b"to") {
    return true;
  }
  if equal(bytes, b"Tup") {
    return true;
  }
  equal(bytes, b"item")
}

const fn is_map_list_record_opcode(bytes: &[u8]) -> bool {
  if equal(bytes, b"Map") {
    return true;
  }
  if equal(bytes, b"keys") {
    return true;
  }
  if equal(bytes, b"get") {
    return true;
  }
  if equal(bytes, b"set") {
    return true;
  }
  if equal(bytes, b"put") {
    return true;
  }
  if equal(bytes, b"List") {
    return true;
  }
  if equal(bytes, b"length") {
    return true;
  }
  if equal(bytes, b"concat") {
    return true;
  }
  if equal(bytes, b"nth") {
    return true;
  }
  if equal(bytes, b"indices") {
    return true;
  }
  if equal(bytes, b"foldl") {
    return true;
  }
  if equal(bytes, b"Rec") {
    return true;
  }
  equal(bytes, b"field")
}

const fn is_collection_opcode(bytes: &[u8]) -> bool {
  if is_set_or_tuple_opcode(bytes) {
    return true;
  }
  is_map_list_record_opcode(bytes)
}

const fn is_unsupported_list_opcode(bytes: &[u8]) -> bool {
  if equal(bytes, b"range") {
    return true;
  }
  if equal(bytes, b"append") {
    return true;
  }
  if equal(bytes, b"head") {
    return true;
  }
  if equal(bytes, b"tail") {
    return true;
  }
  if equal(bytes, b"slice") {
    return true;
  }
  if equal(bytes, b"replaceAt") {
    return true;
  }
  if equal(bytes, b"select") {
    return true;
  }
  equal(bytes, b"foldr")
}

const fn is_unsupported_action_opcode(bytes: &[u8]) -> bool {
  if equal(bytes, b"then") {
    return true;
  }
  if equal(bytes, b"reps") {
    return true;
  }
  if equal(bytes, b"expect") {
    return true;
  }
  if equal(bytes, b"fail") {
    return true;
  }
  if equal(bytes, b"assert") {
    return true;
  }
  equal(bytes, b"next")
}
