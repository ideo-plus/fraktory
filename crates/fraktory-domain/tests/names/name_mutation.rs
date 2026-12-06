//! A generator of strings made by breaking a valid name at exactly one place.
//!
//! Arbitrary strings alone almost never come near the name table, so this module builds inputs near the boundary.

use proptest::prelude::*;
use proptest::sample::{select, Index};

#[derive(Debug, Clone)]
enum Mutation {
  Insert(char),
  Delete,
  Replace(char),
  FlipCase,
  Prefix(char),
  Suffix(char),
}

fn edit_char() -> impl Strategy<Value = char> {
  prop_oneof![
    any::<char>(),
    proptest::char::range('a', 'z'),
    proptest::char::range('A', 'Z'),
    Just('_'),
    Just('.'),
    Just(':'),
    Just('-'),
  ]
}

fn whitespace() -> impl Strategy<Value = char> {
  prop_oneof![Just(' '), Just('\t'), Just('\n')]
}

fn mutation() -> impl Strategy<Value = Mutation> {
  prop_oneof![
    edit_char().prop_map(Mutation::Insert),
    Just(Mutation::Delete),
    edit_char().prop_map(Mutation::Replace),
    Just(Mutation::FlipCase),
    whitespace().prop_map(Mutation::Prefix),
    whitespace().prop_map(Mutation::Suffix),
  ]
}

fn apply(name: &str, mutation: &Mutation, index: &Index) -> String {
  let mut chars: Vec<char> = name.chars().collect();
  match mutation {
    | Mutation::Insert(c) => chars.insert(index.index(chars.len() + 1), *c),
    | Mutation::Delete => {
      chars.remove(index.index(chars.len()));
    },
    | Mutation::Replace(c) => {
      let at = index.index(chars.len());
      chars[at] = *c;
    },
    | Mutation::FlipCase => {
      let letters: Vec<usize> =
        chars.iter().enumerate().filter(|(_, c)| c.is_ascii_alphabetic()).map(|(i, _)| i).collect();
      let at = letters[index.index(letters.len())];
      let c = chars[at];
      chars[at] = if c.is_ascii_lowercase() { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() };
    },
    | Mutation::Prefix(c) => chars.insert(0, *c),
    | Mutation::Suffix(c) => chars.push(*c),
  }
  chars.into_iter().collect()
}

/// A string made by breaking one of `names` at exactly one place. Excludes results that are empty or equal one of
/// `names`.
pub fn mutated_name(names: &'static [&'static str]) -> impl Strategy<Value = String> {
  (select(names), mutation(), any::<Index>())
    .prop_map(|(name, mutation, index)| apply(name, &mutation, &index))
    .prop_filter("壊した結果が空文字か、別の正しい名前になった", move |text| {
      !text.is_empty() && !names.contains(&text.as_str())
    })
}
