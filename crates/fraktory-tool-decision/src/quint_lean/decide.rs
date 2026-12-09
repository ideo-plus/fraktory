//! Pure decision functions for Quint-to-Lean translation (`crates/quint-lean`).

use super::{
  bytes::{equal, is_ascii_alphabetic, is_ascii_alphanumeric},
  ActionCallVerdict, ItfInvariantVerdict, LetBindingVerdict, ModeVerdict, QualifierKind, RecordMatchVerdict,
  StateArgVerdict, TranslationMode, TupleSupportVerdict,
};

/// Decides the Lean translation mode for a top-level Quint definition.
#[must_use]
pub const fn decide_definition_mode(qualifier: QualifierKind, in_init: bool, in_step: bool) -> ModeVerdict {
  match qualifier {
    | QualifierKind::PureVal | QualifierKind::PureDef => ModeVerdict::Accepted(TranslationMode::Pure),
    | QualifierKind::Val | QualifierKind::Def => ModeVerdict::Accepted(TranslationMode::Read),
    | QualifierKind::Action => match (in_init, in_step) {
      | (true, false) => ModeVerdict::Accepted(TranslationMode::Init),
      | (false, true) => ModeVerdict::Accepted(TranslationMode::Step),
      | _ => ModeVerdict::UnsupportedSharedAction,
    },
    | QualifierKind::Temporal => ModeVerdict::UnsupportedTemporal,
    | QualifierKind::Run => ModeVerdict::UnsupportedRun,
    | QualifierKind::Nondet | QualifierKind::Unknown => ModeVerdict::UnsupportedQualifier,
  }
}

/// Whether a declaration is a main-module Boolean `val` invariant.
#[must_use]
pub const fn is_invariant_definition(in_main_module: bool, qualifier: QualifierKind, is_bool_type: bool) -> bool {
  in_main_module && matches!(qualifier, QualifierKind::Val) && is_bool_type
}

/// Decides how a local `let` binding is handled in an expression or action context.
#[must_use]
pub const fn decide_let_binding(qualifier: QualifierKind, in_action: bool) -> LetBindingVerdict {
  match qualifier {
    | QualifierKind::Val | QualifierKind::PureVal => LetBindingVerdict::BindVal,
    | QualifierKind::Nondet => {
      if in_action {
        LetBindingVerdict::BindNondet
      } else {
        LetBindingVerdict::UnsupportedNondetOutsideAction
      }
    },
    | _ => LetBindingVerdict::UnsupportedLetOperator,
  }
}

/// Decides whether reading a state variable is allowed in `caller` mode.
#[must_use]
pub const fn decide_var_access(caller: TranslationMode) -> StateArgVerdict {
  match caller {
    | TranslationMode::Read | TranslationMode::Step => StateArgVerdict::PassCurrentState,
    | TranslationMode::Pure => StateArgVerdict::ForbiddenReadInPure,
    | TranslationMode::Init => StateArgVerdict::ForbiddenReadInInit,
  }
}

/// Decides what state argument to pass when a `caller` calls a non-action `callee`.
#[must_use]
pub const fn decide_state_arg(callee: TranslationMode, caller: TranslationMode) -> StateArgVerdict {
  match callee {
    | TranslationMode::Pure => StateArgVerdict::NoState,
    | TranslationMode::Read => decide_var_access(caller),
    | TranslationMode::Step | TranslationMode::Init => StateArgVerdict::ForbiddenActionAsExpr,
  }
}

/// Decides what state arguments to pass when one action invokes another action.
#[must_use]
pub const fn decide_action_call(callee: TranslationMode, caller: TranslationMode) -> ActionCallVerdict {
  match (callee, caller) {
    | (TranslationMode::Step, TranslationMode::Step) => ActionCallVerdict::PassCurrentAndNext,
    | (TranslationMode::Init, TranslationMode::Init) => ActionCallVerdict::PassNextOnly,
    | _ => ActionCallVerdict::ForbiddenMixedAction,
  }
}

/// Decides whether a Quint tuple of length `len` maps to `Unit`, `Prod`, or is unsupported.
#[must_use]
pub const fn decide_tuple_arity(len: usize) -> TupleSupportVerdict {
  if len == 0 {
    TupleSupportVerdict::Unit
  } else if len == 1 {
    TupleSupportVerdict::UnsupportedSingleton
  } else {
    TupleSupportVerdict::Product
  }
}

/// Whether 1-based tuple projection `index` is within bounds for `member_count` elements.
#[must_use]
pub const fn is_valid_tuple_item_index(index: usize, member_count: usize) -> bool {
  index >= 1 && index <= member_count
}

/// Decides whether structural record matching succeeded uniquely, missed, or was ambiguous.
#[must_use]
pub const fn decide_record_match(match_count: usize) -> RecordMatchVerdict {
  if match_count == 0 {
    RecordMatchVerdict::Undeclared
  } else if match_count == 1 {
    RecordMatchVerdict::Unique
  } else {
    RecordMatchVerdict::Ambiguous
  }
}

/// Decides the expected invariant check on one state of an ITF simulation trace.
#[must_use]
pub const fn decide_itf_invariant(
  has_next_state: bool,
  recorder_present: bool,
  recorder_value: bool,
  invariants_hold_at_end: bool,
) -> ItfInvariantVerdict {
  if has_next_state {
    if !recorder_present {
      ItfInvariantVerdict::MissingRecorder
    } else if recorder_value {
      ItfInvariantVerdict::ExpectTrue
    } else {
      ItfInvariantVerdict::ExpectFalse
    }
  } else if invariants_hold_at_end {
    ItfInvariantVerdict::ExpectTrue
  } else {
    ItfInvariantVerdict::SkipLastState
  }
}

/// Whether `bytes` is a non-empty plain ASCII identifier (`[A-Za-z_][A-Za-z0-9_]*`).
#[must_use]
pub const fn is_plain_ascii_ident(bytes: &[u8]) -> bool {
  if bytes.is_empty() {
    return false;
  }
  let first = bytes[0];
  if !(is_ascii_alphabetic(first) || first == b'_') {
    return false;
  }
  let mut i = 1;
  while i < bytes.len() {
    let b = bytes[i];
    if !(is_ascii_alphanumeric(b) || b == b'_') {
      return false;
    }
    i += 1;
  }
  true
}

const fn is_lean_keyword_a_to_f(bytes: &[u8]) -> bool {
  match bytes[0] {
    | b'a' => {
      if equal(bytes, b"abbrev") {
        return true;
      }
      if equal(bytes, b"assert") {
        return true;
      }
      if equal(bytes, b"at") {
        return true;
      }
      if equal(bytes, b"attribute") {
        return true;
      }
      equal(bytes, b"axiom")
    },
    | b'b' => {
      if equal(bytes, b"break") {
        return true;
      }
      equal(bytes, b"by")
    },
    | b'c' => {
      if equal(bytes, b"calc") {
        return true;
      }
      if equal(bytes, b"catch") {
        return true;
      }
      if equal(bytes, b"class") {
        return true;
      }
      if equal(bytes, b"coinductive") {
        return true;
      }
      equal(bytes, b"continue")
    },
    | b'd' => {
      if equal(bytes, b"decreasing_by") {
        return true;
      }
      if equal(bytes, b"def") {
        return true;
      }
      if equal(bytes, b"deriving") {
        return true;
      }
      equal(bytes, b"do")
    },
    | b'e' => {
      if equal(bytes, b"elab") {
        return true;
      }
      if equal(bytes, b"else") {
        return true;
      }
      if equal(bytes, b"end") {
        return true;
      }
      if equal(bytes, b"example") {
        return true;
      }
      if equal(bytes, b"exists") {
        return true;
      }
      if equal(bytes, b"export") {
        return true;
      }
      equal(bytes, b"extends")
    },
    | b'f' => {
      if equal(bytes, b"finally") {
        return true;
      }
      if equal(bytes, b"for") {
        return true;
      }
      if equal(bytes, b"forall") {
        return true;
      }
      if equal(bytes, b"from") {
        return true;
      }
      equal(bytes, b"fun")
    },
    | _ => false,
  }
}

const fn is_lean_keyword_h_to_o(bytes: &[u8]) -> bool {
  match bytes[0] {
    | b'h' => equal(bytes, b"have"),
    | b'i' => {
      if equal(bytes, b"if") {
        return true;
      }
      if equal(bytes, b"import") {
        return true;
      }
      if equal(bytes, b"in") {
        return true;
      }
      if equal(bytes, b"include") {
        return true;
      }
      if equal(bytes, b"inductive") {
        return true;
      }
      if equal(bytes, b"infix") {
        return true;
      }
      if equal(bytes, b"infixl") {
        return true;
      }
      if equal(bytes, b"infixr") {
        return true;
      }
      if equal(bytes, b"initialize") {
        return true;
      }
      equal(bytes, b"instance")
    },
    | b'l' => {
      if equal(bytes, b"lemma") {
        return true;
      }
      if equal(bytes, b"let") {
        return true;
      }
      equal(bytes, b"local")
    },
    | b'm' => {
      if equal(bytes, b"macro") {
        return true;
      }
      if equal(bytes, b"macro_rules") {
        return true;
      }
      if equal(bytes, b"match") {
        return true;
      }
      if equal(bytes, b"meta") {
        return true;
      }
      if equal(bytes, b"module") {
        return true;
      }
      if equal(bytes, b"mut") {
        return true;
      }
      equal(bytes, b"mutual")
    },
    | b'n' => {
      if equal(bytes, b"namespace") {
        return true;
      }
      if equal(bytes, b"nofun") {
        return true;
      }
      if equal(bytes, b"nomatch") {
        return true;
      }
      if equal(bytes, b"noncomputable") {
        return true;
      }
      if equal(bytes, b"nonrec") {
        return true;
      }
      equal(bytes, b"notation")
    },
    | b'o' => {
      if equal(bytes, b"omit") {
        return true;
      }
      if equal(bytes, b"opaque") {
        return true;
      }
      equal(bytes, b"open")
    },
    | _ => false,
  }
}

const fn is_lean_keyword_p_to_w(bytes: &[u8]) -> bool {
  match bytes[0] {
    | b'p' => {
      if equal(bytes, b"partial") {
        return true;
      }
      if equal(bytes, b"postfix") {
        return true;
      }
      if equal(bytes, b"prefix") {
        return true;
      }
      if equal(bytes, b"private") {
        return true;
      }
      if equal(bytes, b"protected") {
        return true;
      }
      equal(bytes, b"public")
    },
    | b'r' => {
      if equal(bytes, b"rec") {
        return true;
      }
      equal(bytes, b"return")
    },
    | b's' => {
      if equal(bytes, b"scoped") {
        return true;
      }
      if equal(bytes, b"section") {
        return true;
      }
      if equal(bytes, b"set_option") {
        return true;
      }
      if equal(bytes, b"show") {
        return true;
      }
      if equal(bytes, b"sorry") {
        return true;
      }
      if equal(bytes, b"structure") {
        return true;
      }
      if equal(bytes, b"suffices") {
        return true;
      }
      equal(bytes, b"syntax")
    },
    | b't' => {
      if equal(bytes, b"termination_by") {
        return true;
      }
      if equal(bytes, b"then") {
        return true;
      }
      if equal(bytes, b"theorem") {
        return true;
      }
      equal(bytes, b"try")
    },
    | b'u' => {
      if equal(bytes, b"universe") {
        return true;
      }
      if equal(bytes, b"unless") {
        return true;
      }
      if equal(bytes, b"unsafe") {
        return true;
      }
      equal(bytes, b"using")
    },
    | b'v' => equal(bytes, b"variable"),
    | b'w' => {
      if equal(bytes, b"where") {
        return true;
      }
      equal(bytes, b"with")
    },
    | _ => false,
  }
}

/// Whether `bytes` is a Lean 4 reserved keyword that must be guillemet-quoted.
#[must_use]
pub const fn is_lean_keyword(bytes: &[u8]) -> bool {
  if bytes.is_empty() {
    return false;
  }
  match bytes[0] {
    | b'F' => equal(bytes, b"False"),
    | b'P' => equal(bytes, b"Prop"),
    | b'S' => equal(bytes, b"Sort"),
    | b'T' => {
      if equal(bytes, b"True") {
        return true;
      }
      equal(bytes, b"Type")
    },
    | b'a'..=b'f' => is_lean_keyword_a_to_f(bytes),
    | b'h'..=b'o' => is_lean_keyword_h_to_o(bytes),
    | b'p'..=b'w' => is_lean_keyword_p_to_w(bytes),
    | _ => false,
  }
}

/// Whether `bytes` must be wrapped in `«...»` when emitted as a Lean identifier.
#[must_use]
pub const fn needs_lean_quoting(bytes: &[u8]) -> bool {
  if !is_plain_ascii_ident(bytes) {
    return true;
  }
  is_lean_keyword(bytes)
}

/// Whether `bytes` collides with a name declared by the generated Lean file itself.
#[must_use]
pub const fn is_generated_name(bytes: &[u8]) -> bool {
  if equal(bytes, b"State") {
    return true;
  }
  if equal(bytes, b"Init") {
    return true;
  }
  if equal(bytes, b"Next") {
    return true;
  }
  if equal(bytes, b"Reachable") {
    return true;
  }
  if equal(bytes, b"QMap") {
    return true;
  }
  if equal(bytes, b"QList") {
    return true;
  }
  if equal(bytes, b"QInt") {
    return true;
  }
  equal(bytes, b"Init_exists_stmt")
}

const fn is_left_angle(bytes: &[u8], i: usize) -> bool {
  if bytes.len() - i < 3 {
    return false;
  }
  bytes[i] == 0xE2 && bytes[i + 1] == 0x9F && bytes[i + 2] == 0xA8
}

const fn is_right_angle(bytes: &[u8], i: usize) -> bool {
  if bytes.len() - i < 3 {
    return false;
  }
  bytes[i] == 0xE2 && bytes[i + 1] == 0x9F && bytes[i + 2] == 0xA9
}

const fn step_atomic(bytes: &[u8], i: usize, depth: usize, mode: u8) -> (usize, usize, u8, bool) {
  let b = bytes[i];
  if mode == 2 {
    return (i + 1, depth, 1, true);
  }
  if mode == 1 {
    if b == b'\\' {
      return (i + 1, depth, 2, true);
    }
    if b == b'"' {
      return (i + 1, depth, 0, true);
    }
    return (i + 1, depth, 1, true);
  }
  if b == b'"' {
    return (i + 1, depth, 1, true);
  }
  if b == b'(' || b == b'[' || b == b'{' {
    return (i + 1, depth + 1, 0, true);
  }
  if b == b')' || b == b']' || b == b'}' {
    let next_depth = if depth > 0 { depth - 1 } else { 0 };
    return (i + 1, next_depth, 0, true);
  }
  if is_left_angle(bytes, i) {
    return (i + 3, depth + 1, 0, true);
  }
  if is_right_angle(bytes, i) {
    let next_depth = if depth > 0 { depth - 1 } else { 0 };
    return (i + 3, next_depth, 0, true);
  }
  if b == b' ' && depth == 0 {
    return (i + 1, depth, 0, false);
  }
  (i + 1, depth, 0, true)
}

/// Whether a UTF-8 Lean term can stand without surrounding parentheses.
///
/// A term is atomic when it is non-empty, does not start with prefix `¬` or `-`, and contains no
/// space at bracket depth 0 outside string literals.
#[must_use]
pub const fn is_atomic_term(bytes: &[u8]) -> bool {
  if bytes.is_empty() {
    return false;
  }
  if bytes[0] == b'-' {
    return false;
  }
  // UTF-8 for '¬' is [0xC2, 0xAC].
  if bytes.len() >= 2 && bytes[0] == 0xC2 && bytes[1] == 0xAC {
    return false;
  }
  let mut i: usize = 0;
  let mut depth: usize = 0;
  let mut mode: u8 = 0;
  while i < bytes.len() {
    let (next_i, next_depth, next_mode, ok) = step_atomic(bytes, i, depth, mode);
    if !ok {
      return false;
    }
    i = next_i;
    depth = next_depth;
    mode = next_mode;
  }
  true
}
