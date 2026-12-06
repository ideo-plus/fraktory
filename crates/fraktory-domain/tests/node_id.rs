//! Acceptance and rejection, and the properties of `parse` and `Display` for `NodeId`.
//!
//! The test-side rule works on `char`s to stay independent of the production check, which works on bytes.

use fraktory_domain::attractor::{NodeId, ParseNodeIdError};
use proptest::prelude::*;

/// Whether the character is allowed at the start of an identifier (`[A-Za-z_]`, ASCII only).
fn is_start(c: char) -> bool {
  c.is_ascii_alphabetic() || c == '_'
}

/// Whether the character is allowed after the start of an identifier (`[A-Za-z0-9_]`, ASCII only).
fn is_continue(c: char) -> bool {
  c.is_ascii_alphanumeric() || c == '_'
}

/// The result the rule expects from `parse`. `Ok(())` means accepted.
fn expected(text: &str) -> Result<(), ParseNodeIdError> {
  let mut chars = text.chars();
  match chars.next() {
    | None => return Err(ParseNodeIdError::Empty),
    | Some(first) if !is_start(first) => return Err(ParseNodeIdError::InvalidStart),
    | Some(_) => {},
  }
  match chars.position(|c| !is_continue(c)) {
    | Some(offset) => Err(ParseNodeIdError::InvalidCharacter { index: offset + 1 }),
    | None => Ok(()),
  }
}

fn start_char() -> impl Strategy<Value = char> {
  prop_oneof![
    proptest::char::range('A', 'Z'),
    proptest::char::range('a', 'z'),
    Just('A'),
    Just('Z'),
    Just('a'),
    Just('z'),
    Just('_'),
  ]
}

fn continue_char() -> impl Strategy<Value = char> {
  prop_oneof![start_char(), proptest::char::range('0', '9'), Just('0'), Just('9'),]
}

/// ASCII just outside the ranges, other ASCII symbols and control characters, and non-ASCII characters. The caller
/// filters out the ones that match the rule.
fn suspicious_char() -> impl Strategy<Value = char> {
  prop_oneof![
    proptest::sample::select(vec![
      '/', ':', '@', '[', '`', '{', ' ', '\t', '\n', '-', '.', '\0', '\u{7f}', 'é', 'Ａ', '０', '日', '\u{80}',
    ]),
    any::<char>(),
  ]
}

/// Characters not allowed at the start. Digits are mixed in.
fn invalid_start_char() -> impl Strategy<Value = char> {
  prop_oneof![suspicious_char(), proptest::char::range('0', '9')]
    .prop_filter("先頭に置ける文字", |c| !is_start(*c))
}

/// Characters not allowed after the start.
fn invalid_continue_char() -> impl Strategy<Value = char> {
  suspicious_char().prop_filter("2文字目以降に置ける文字", |c| !is_continue(*c))
}

/// A string that matches the rule: one leading character followed by a number of characters in `rest_len`.
fn identifier(rest_len: core::ops::RangeInclusive<usize>) -> impl Strategy<Value = String> {
  (start_char(), proptest::collection::vec(continue_char(), rest_len)).prop_map(|(first, rest)| {
    let mut text = String::new();
    text.push(first);
    text.extend(rest);
    text
  })
}

/// A matching string broken at exactly one place (an insertion, a replacement, or a leading or trailing space).
fn broken_identifier() -> impl Strategy<Value = String> {
  (identifier(0..=63), invalid_start_char(), any::<proptest::sample::Index>(), 0..4_u8).prop_map(
    |(text, bad, at, operation)| {
      let mut chars: Vec<char> = text.chars().collect();
      match operation {
        | 0 => {
          let position = at.index(chars.len() + 1);
          chars.insert(position, bad);
        },
        | 1 => {
          let position = at.index(chars.len());
          chars[position] = bad;
        },
        | 2 => chars.insert(0, ' '),
        | _ => chars.push(' '),
      }
      chars.into_iter().collect()
    },
  )
}

// [utest->req~attractor-node-id~1]
#[test]
fn valid_identifiers_are_accepted_and_displayed_unchanged() {
  for text in ["a", "_", "A", "Z", "z", "__", "_1", "start", "node_1", "a0", "a9", "aZ", "az", "MyNode_42"] {
    let node_id = NodeId::parse(text).expect("規則に合う文字列は受理される");
    assert_eq!(node_id.to_string(), text, "{text:?}");
  }
}

#[test]
fn very_long_identifier_is_accepted() {
  let text = format!("a{}", "_".repeat(100_000));
  let node_id = NodeId::parse(&text).expect("長い識別子が拒否された");
  assert_eq!(node_id.to_string(), text);
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(NodeId::parse(""), Err(ParseNodeIdError::Empty));
}

// [utest->req~attractor-node-id~1]
#[test]
fn invalid_first_characters_are_rejected_as_invalid_start() {
  for text in ["0", "9a", "1_", "@a", "[a", "`a", "{a", "/a", ":a", " a", "-a", "é", "日本", "Ａ", "\u{80}"] {
    assert_eq!(NodeId::parse(text), Err(ParseNodeIdError::InvalidStart), "{text:?}");
  }
}

// [utest->req~attractor-node-id~1]
#[test]
fn invalid_later_characters_are_rejected_with_their_char_index() {
  let cases = [
    ("a@", 1),
    ("a[", 1),
    ("a`", 1),
    ("a{", 1),
    ("a/", 1),
    ("a:", 1),
    ("a ", 1),
    ("a\n", 1),
    ("a\t", 1),
    ("a-b", 1),
    ("a.b", 1),
    ("a-b-c", 1),
    ("aé", 1),
    ("a０", 1),
    ("a\0", 1),
    ("a\u{7f}", 1),
    ("ab日", 2),
    ("abc ", 3),
    ("node_1!", 6),
  ];
  for (text, index) in cases {
    assert_eq!(NodeId::parse(text), Err(ParseNodeIdError::InvalidCharacter { index }), "{text:?}");
  }
}

#[test]
fn equality_is_by_value_and_case_sensitive() {
  assert_eq!(NodeId::parse("a"), NodeId::parse("a"));
  assert_ne!(NodeId::parse("a"), NodeId::parse("A"));
}

proptest! {
  // [utest->req~attractor-node-id~1]
  /// N1 Acceptance and round trip.
  #[test]
  fn valid_identifier_is_accepted_and_round_trips(text in identifier(0..=63)) {
    let node_id = NodeId::parse(&text).expect("規則に合う文字列は受理される");
    prop_assert_eq!(node_id.to_string(), text.clone());
    prop_assert_eq!(NodeId::parse(&node_id.to_string()), Ok(node_id));
  }

  /// N2 Rejection at the start.
  #[test]
  fn invalid_first_character_is_rejected_as_invalid_start(first in invalid_start_char(), rest in any::<String>()) {
    let mut text = String::new();
    text.push(first);
    text.push_str(&rest);
    prop_assert_eq!(NodeId::parse(&text), Err(ParseNodeIdError::InvalidStart));
  }

  /// N3 Rejection after the start, and its position.
  #[test]
  fn invalid_later_character_is_rejected_at_its_char_index(
    prefix in identifier(0..=31),
    bad in invalid_continue_char(),
    rest in any::<String>(),
  ) {
    let index = prefix.chars().count();
    let mut text = prefix;
    text.push(bad);
    text.push_str(&rest);
    prop_assert_eq!(NodeId::parse(&text), Err(ParseNodeIdError::InvalidCharacter { index }));
  }

  // [utest->req~attractor-node-id~1]
  /// N4 For any string, the result equals what the rule expects.
  #[test]
  fn parse_agrees_with_the_rule_on_any_text(text in prop_oneof![any::<String>(), broken_identifier()]) {
    match (NodeId::parse(&text), expected(&text)) {
      | (Ok(node_id), Ok(())) => prop_assert_eq!(node_id.to_string(), text),
      | (actual, expected) => prop_assert_eq!(actual.map(|_| ()), expected),
    }
  }
}
