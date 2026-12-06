//! Acceptance and rejection, the total number of attempts, and the properties of `parse` and `Display` for
//! `MaxRetries`.

use fraktory_domain::attractor::{MaxRetries, ParseMaxRetriesError};
use proptest::prelude::*;
use proptest::sample::Index;

/// The u32 value `value`, written with leading zeros.
fn valid_spelling() -> impl Strategy<Value = (u32, String)> {
  (any::<u32>(), 0_usize..=20).prop_map(|(value, zeros)| (value, format!("{}{value}", "0".repeat(zeros))))
}

#[derive(Debug, Clone)]
enum Breakage {
  Sign(char),
  Insert(char),
  Prefix(char),
  Suffix(char),
  InsertDot,
}

fn non_digit_char() -> impl Strategy<Value = char> {
  prop_oneof![
    any::<char>().prop_filter("ASCII の数字", |c| !c.is_ascii_digit()),
    proptest::char::range(' ', '/'),
    proptest::char::range(':', '~'),
    Just('１'),
    Just('٣'),
  ]
}

fn whitespace() -> impl Strategy<Value = char> {
  prop_oneof![Just(' '), Just('\t'), Just('\n')]
}

fn breakage() -> impl Strategy<Value = Breakage> {
  prop_oneof![
    prop_oneof![Just('+'), Just('-')].prop_map(Breakage::Sign),
    non_digit_char().prop_map(Breakage::Insert),
    whitespace().prop_map(Breakage::Prefix),
    whitespace().prop_map(Breakage::Suffix),
    Just(Breakage::InsertDot),
  ]
}

fn apply(text: &str, breakage: &Breakage, index: &Index) -> String {
  let mut chars: Vec<char> = text.chars().collect();
  match breakage {
    | Breakage::Sign(c) | Breakage::Prefix(c) => chars.insert(0, *c),
    | Breakage::Insert(c) => chars.insert(index.index(chars.len() + 1), *c),
    | Breakage::Suffix(c) => chars.push(*c),
    | Breakage::InsertDot => chars.insert(index.index(chars.len() + 1), '.'),
  }
  chars.into_iter().collect()
}

/// A valid string broken at exactly one place. Every way of breaking it adds a non-digit character, so the result is
/// never empty or valid.
fn broken_spelling() -> impl Strategy<Value = String> {
  (valid_spelling(), breakage(), any::<Index>())
    .prop_map(|((_, text), breakage, index)| apply(&text, &breakage, &index))
}

/// The decimal notation of a value above the u32 maximum, and runs of 21 to 40 digits whose first digit is 1 to 9.
fn beyond_u32() -> impl Strategy<Value = String> {
  prop_oneof![((u64::from(u32::MAX) + 1)..=u64::MAX).prop_map(|value| value.to_string()), "[1-9][0-9]{20,39}",]
}

// [utest->req~attractor-max-retries-syntax~1]
#[test]
fn accepted_spellings_are_written_back_without_leading_zeros() {
  for (text, written) in [("0", "0"), ("3", "3"), ("007", "7"), ("4294967295", "4294967295")] {
    let retries = MaxRetries::parse(text).expect("数字だけの u32 は受理される");
    assert_eq!(retries.to_string(), written, "{text:?}");
  }
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(MaxRetries::parse(""), Err(ParseMaxRetriesError::Empty));
}

// [utest->req~attractor-max-retries-syntax~1]
#[test]
fn signs_spaces_and_fractions_are_rejected_as_not_decimal() {
  for text in ["-1", "+1", " 1", "1 ", "1.0", "1e3", "１", "99999999999999999999999x"] {
    assert_eq!(MaxRetries::parse(text), Err(ParseMaxRetriesError::NotDecimal), "{text:?}");
  }
}

// [utest->req~attractor-max-retries-syntax~1]
#[test]
fn values_beyond_u32_are_rejected_as_overflow() {
  for text in ["4294967296", "99999999999999999999999"] {
    assert_eq!(MaxRetries::parse(text), Err(ParseMaxRetriesError::Overflow), "{text:?}");
  }
}

// [utest->req~attractor-max-retries-total-attempts~1]
#[test]
fn total_attempts_include_the_first_run_without_overflow() {
  assert_eq!(MaxRetries::new(0).total_attempts(), 1);
  assert_eq!(MaxRetries::new(3).total_attempts(), 4);
  assert_eq!(MaxRetries::new(u32::MAX).total_attempts(), 4_294_967_296);
}

proptest! {
  /// M1
  #[test]
  fn display_round_trips_through_parse(value in any::<u32>()) {
    let retries = MaxRetries::new(value);
    prop_assert_eq!(MaxRetries::parse(&retries.to_string()), Ok(retries));
  }

  // [utest->req~attractor-max-retries-syntax~1]
  /// M2
  #[test]
  fn digits_with_leading_zeros_are_accepted((value, text) in valid_spelling()) {
    prop_assert_eq!(MaxRetries::parse(&text), Ok(MaxRetries::new(value)));
  }

  // [utest->req~attractor-max-retries-syntax~1]
  /// M3
  #[test]
  fn display_has_no_leading_zero((_, text) in valid_spelling()) {
    let written = MaxRetries::parse(&text).map(|retries| retries.to_string());
    prop_assert!(
      written.as_deref().is_ok_and(|written| written == "0" || !written.starts_with('0')),
      "{:?} -> {:?}", text, written
    );
  }

  /// M4
  #[test]
  fn broken_spelling_is_rejected_as_not_decimal(text in broken_spelling()) {
    prop_assert_eq!(MaxRetries::parse(&text), Err(ParseMaxRetriesError::NotDecimal), "{:?}", text);
  }

  // [utest->req~attractor-max-retries-syntax~1]
  /// M5
  #[test]
  fn values_beyond_u32_are_rejected(text in beyond_u32()) {
    prop_assert_eq!(MaxRetries::parse(&text), Err(ParseMaxRetriesError::Overflow), "{:?}", text);
  }

  // [utest->req~attractor-max-retries-total-attempts~1]
  /// M6
  #[test]
  fn total_attempts_is_one_more_than_retries(value in any::<u32>()) {
    prop_assert_eq!(MaxRetries::new(value).total_attempts(), u64::from(value) + 1);
  }

  /// M7
  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = MaxRetries::parse(&text);
  }
}
