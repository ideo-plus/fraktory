//! `NodeId` の受理と拒否、`parse` と `Display` の性質。
//!
//! テストの側の規則の判定は、本番がバイトで検査することと独立にするため、`char` 単位で書く。

use fraktory_domain::attractor::{NodeId, ParseNodeIdError};
use proptest::prelude::*;

/// 識別子の先頭に置ける文字か（`[A-Za-z_]`、ASCII だけ）。
fn is_start(c: char) -> bool {
  c.is_ascii_alphabetic() || c == '_'
}

/// 識別子の2文字目以降に置ける文字か（`[A-Za-z0-9_]`、ASCII だけ）。
fn is_continue(c: char) -> bool {
  c.is_ascii_alphanumeric() || c == '_'
}

/// 規則から見た `parse` の期待する結果。`Ok(())` は受理を表す。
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

/// 範囲のすぐ外の ASCII、ほかの ASCII の記号と制御文字、ASCII でない文字。規則に合うかは使う側で除く。
fn suspicious_char() -> impl Strategy<Value = char> {
  prop_oneof![
    proptest::sample::select(vec![
      '/', ':', '@', '[', '`', '{', ' ', '\t', '\n', '-', '.', '\0', '\u{7f}', 'é', 'Ａ', '０', '日', '\u{80}',
    ]),
    any::<char>(),
  ]
}

/// 先頭に置けない文字。数字も混ぜる。
fn invalid_start_char() -> impl Strategy<Value = char> {
  prop_oneof![suspicious_char(), proptest::char::range('0', '9')]
    .prop_filter("先頭に置ける文字", |c| !is_start(*c))
}

/// 2文字目以降に置けない文字。
fn invalid_continue_char() -> impl Strategy<Value = char> {
  suspicious_char().prop_filter("2文字目以降に置ける文字", |c| !is_continue(*c))
}

/// 規則に合う文字列。先頭1文字と、後ろ `rest_len` の範囲の文字数。
fn identifier(rest_len: core::ops::RangeInclusive<usize>) -> impl Strategy<Value = String> {
  (start_char(), proptest::collection::vec(continue_char(), rest_len)).prop_map(|(first, rest)| {
    let mut text = String::new();
    text.push(first);
    text.extend(rest);
    text
  })
}

/// 規則に合う文字列を1か所だけ壊したもの（挿入、置き換え、前後への空白の付加）。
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

#[test]
fn invalid_first_characters_are_rejected_as_invalid_start() {
  for text in ["0", "9a", "1_", "@a", "[a", "`a", "{a", "/a", ":a", " a", "-a", "é", "日本", "Ａ", "\u{80}"] {
    assert_eq!(NodeId::parse(text), Err(ParseNodeIdError::InvalidStart), "{text:?}");
  }
}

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
  /// N1 受理と往復。
  #[test]
  fn valid_identifier_is_accepted_and_round_trips(text in identifier(0..=63)) {
    let node_id = NodeId::parse(&text).expect("規則に合う文字列は受理される");
    prop_assert_eq!(node_id.to_string(), text.clone());
    prop_assert_eq!(NodeId::parse(&node_id.to_string()), Ok(node_id));
  }

  /// N2 先頭の拒否。
  #[test]
  fn invalid_first_character_is_rejected_as_invalid_start(first in invalid_start_char(), rest in any::<String>()) {
    let mut text = String::new();
    text.push(first);
    text.push_str(&rest);
    prop_assert_eq!(NodeId::parse(&text), Err(ParseNodeIdError::InvalidStart));
  }

  /// N3 途中の拒否と位置。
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

  /// N4 任意の文字列で、結果が規則から見た期待と一致する。
  #[test]
  fn parse_agrees_with_the_rule_on_any_text(text in prop_oneof![any::<String>(), broken_identifier()]) {
    match (NodeId::parse(&text), expected(&text)) {
      | (Ok(node_id), Ok(())) => prop_assert_eq!(node_id.to_string(), text),
      | (actual, expected) => prop_assert_eq!(actual.map(|_| ()), expected),
    }
  }
}
