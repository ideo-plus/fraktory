//! Lean terms as the translation builds them: the value, the condition under which Quint evaluates it without a
//! runtime error, and whether the value is a proposition or data.

use alloc::{
  format,
  string::{String, ToString},
  vec::Vec,
};

/// Whether a translated Quint Boolean is a Lean `Prop` or data.
///
/// Quint has one `bool`. A Boolean in a logical position (an operand of `and`, a condition, an invariant, an action)
/// becomes a `Prop`; a Boolean stored as data (a state variable, a tuple member, an argument) becomes a `Bool`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
  Prop,
  Value,
}

/// A translated expression.
#[derive(Clone, Debug)]
pub(crate) struct Term {
  pub(crate) text: String,
  /// Conjuncts that hold exactly when Quint evaluates the expression without a runtime error (a missing map key, a
  /// division by zero). Empty when it never fails.
  pub(crate) defined: Vec<String>,
  pub(crate) kind: Kind,
}

impl Term {
  pub(crate) const fn value(text: String) -> Term {
    Term { text, defined: Vec::new(), kind: Kind::Value }
  }

  pub(crate) const fn prop(text: String) -> Term {
    Term { text, defined: Vec::new(), kind: Kind::Prop }
  }

  pub(crate) fn with_defined(mut self, defined: Vec<String>) -> Term {
    self.defined = dedup(defined);
    self
  }

  /// The term as a proposition: a `Bool` value `b` becomes `b = true`.
  pub(crate) fn into_prop(self) -> Term {
    match self.kind {
      | Kind::Prop => self,
      | Kind::Value => Term { text: format!("{} = true", wrap(&self.text)), defined: self.defined, kind: Kind::Prop },
    }
  }

  /// The term as data: a proposition `p` becomes `decide p`.
  pub(crate) fn into_value(self) -> Term {
    match self.kind {
      | Kind::Value => self,
      | Kind::Prop => Term { text: format!("decide {}", wrap(&self.text)), defined: self.defined, kind: Kind::Value },
    }
  }

  /// The proposition that Quint evaluates the term without an error and gets `true`.
  pub(crate) fn holds(self) -> String {
    let term = self.into_prop();
    let mut parts = term.defined;
    parts.push(term.text);
    conjunction(&parts)
  }
}

/// The conjuncts without repeats, in the order of their first appearance.
pub(crate) fn dedup(parts: Vec<String>) -> Vec<String> {
  let mut out: Vec<String> = Vec::new();
  for part in parts {
    if !out.contains(&part) {
      out.push(part);
    }
  }
  out
}

/// `a ∧ b ∧ c`, or `True` for no conjuncts.
pub(crate) fn conjunction(parts: &[String]) -> String {
  let parts = dedup(parts.to_vec());
  match parts.as_slice() {
    | [] => "True".to_string(),
    | [only] => only.clone(),
    | _ => parts.iter().map(|part| wrap(part)).collect::<Vec<_>>().join(" ∧ "),
  }
}

/// `a ∨ b ∨ c`, or `False` for no disjuncts.
pub(crate) fn disjunction(parts: &[String]) -> String {
  match parts {
    | [] => "False".to_string(),
    | [only] => only.clone(),
    | _ => parts.iter().map(|part| wrap(part)).collect::<Vec<_>>().join(" ∨ "),
  }
}

/// Puts parentheses around a term unless it is already one token or one bracketed group.
pub(crate) fn wrap(text: &str) -> String {
  if is_atomic(text) {
    text.to_string()
  } else {
    format!("({text})")
  }
}

// 深さ0に空白がなく、前置の演算子（¬、-）で始まらなければ1つの項。`f -x` が引き算に読まれるのを防ぐ。
fn is_atomic(text: &str) -> bool {
  if text.is_empty() || text.starts_with(['¬', '-']) {
    return false;
  }
  let mut depth = 0usize;
  let mut in_string = false;
  let mut escaped = false;
  for ch in text.chars() {
    if in_string {
      match ch {
        | _ if escaped => escaped = false,
        | '\\' => escaped = true,
        | '"' => in_string = false,
        | _ => {},
      }
      continue;
    }
    match ch {
      | '"' => in_string = true,
      | '(' | '[' | '{' | '⟨' => depth += 1,
      | ')' | ']' | '}' | '⟩' => depth = depth.saturating_sub(1),
      | ' ' if depth == 0 => return false,
      | _ => {},
    }
  }
  true
}

/// A Lean string literal.
pub(crate) fn string_literal(text: &str) -> String {
  let mut out = String::from("\"");
  for ch in text.chars() {
    match ch {
      | '"' => out.push_str("\\\""),
      | '\\' => out.push_str("\\\\"),
      | '\n' => out.push_str("\\n"),
      | '\t' => out.push_str("\\t"),
      | '\r' => out.push_str("\\r"),
      | ch if (ch as u32) < 0x20 || ch == '\u{7f}' => out.push_str(&format!("\\x{:02x}", ch as u32)),
      | ch => out.push(ch),
    }
  }
  out.push('"');
  out
}

/// A Lean integer literal of type `Int`.
pub(crate) fn int_literal(digits: &str) -> String {
  format!("({digits} : Int)")
}

// Lean の予約語。Quint の名前がこれに当たれば «» で囲む。
const KEYWORDS: &[&str] = &[
  "False",
  "Prop",
  "Sort",
  "True",
  "Type",
  "abbrev",
  "assert",
  "at",
  "attribute",
  "axiom",
  "break",
  "by",
  "calc",
  "catch",
  "class",
  "coinductive",
  "continue",
  "decreasing_by",
  "def",
  "deriving",
  "do",
  "elab",
  "else",
  "end",
  "example",
  "exists",
  "export",
  "extends",
  "finally",
  "for",
  "forall",
  "from",
  "fun",
  "have",
  "if",
  "import",
  "in",
  "include",
  "inductive",
  "infix",
  "infixl",
  "infixr",
  "initialize",
  "instance",
  "lemma",
  "let",
  "local",
  "macro",
  "macro_rules",
  "match",
  "meta",
  "module",
  "mut",
  "mutual",
  "namespace",
  "nofun",
  "nomatch",
  "noncomputable",
  "nonrec",
  "notation",
  "omit",
  "opaque",
  "open",
  "partial",
  "postfix",
  "prefix",
  "private",
  "protected",
  "public",
  "rec",
  "return",
  "scoped",
  "section",
  "set_option",
  "show",
  "sorry",
  "structure",
  "suffices",
  "syntax",
  "termination_by",
  "then",
  "theorem",
  "try",
  "universe",
  "unless",
  "unsafe",
  "using",
  "variable",
  "where",
  "with",
];

/// A Quint name as a Lean identifier.
pub(crate) fn ident(name: &str) -> String {
  let plain = name.chars().next().is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
    && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
  if plain && !KEYWORDS.contains(&name) {
    name.to_string()
  } else {
    format!("«{name}»")
  }
}
