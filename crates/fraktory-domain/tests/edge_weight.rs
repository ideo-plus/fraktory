//! Acceptance and rejection, ordering, and the properties of `parse` and `Display` for `EdgeWeight`.

use fraktory_domain::attractor::{EdgeWeight, ParseEdgeWeightError};
use proptest::prelude::*;
use proptest::sample::Index;

/// Whether the text is an optional sign (at most one) and one or more ASCII digits. The test-side definition of the
/// syntax.
fn is_signed_decimal(text: &str) -> bool {
  let magnitude = text.strip_prefix(['+', '-']).unwrap_or(text);
  !magnitude.is_empty() && magnitude.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether the text matches `-?(0|[1-9][0-9]*)` and is not `-0`.
fn is_canonical(text: &str) -> bool {
  let magnitude = text.strip_prefix('-').unwrap_or(text);
  let digits_only = !magnitude.is_empty() && magnitude.bytes().all(|byte| byte.is_ascii_digit());
  let no_leading_zero = magnitude == "0" || !magnitude.starts_with('0');
  digits_only && no_leading_zero && text != "-0"
}

/// The value `value`, written with varied leading zeros and sign.
fn spelling_of(value: i64) -> impl Strategy<Value = String> {
  let signs: Vec<&'static str> = match value.signum() {
    | 1 => vec!["", "+"],
    | -1 => vec!["-"],
    | _ => vec!["", "+", "-"],
  };
  (proptest::sample::select(signs), 0_usize..=20)
    .prop_map(move |(sign, zeros)| format!("{sign}{}{}", "0".repeat(zeros), value.unsigned_abs()))
}

fn valid_spelling() -> impl Strategy<Value = (i64, String)> {
  any::<i64>().prop_flat_map(|value| spelling_of(value).prop_map(move |text| (value, text)))
}

#[derive(Debug, Clone)]
enum Breakage {
  Insert(char),
  Prefix(char),
  Suffix(char),
  InsertDot,
  DoubleSign(char),
  RemoveDigits,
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
    non_digit_char().prop_map(Breakage::Insert),
    whitespace().prop_map(Breakage::Prefix),
    whitespace().prop_map(Breakage::Suffix),
    Just(Breakage::InsertDot),
    prop_oneof![Just('+'), Just('-')].prop_map(Breakage::DoubleSign),
    Just(Breakage::RemoveDigits),
  ]
}

fn apply(text: &str, breakage: &Breakage, index: &Index) -> String {
  let mut chars: Vec<char> = text.chars().collect();
  match breakage {
    | Breakage::Insert(c) => chars.insert(index.index(chars.len() + 1), *c),
    | Breakage::Prefix(c) => chars.insert(0, *c),
    | Breakage::Suffix(c) => chars.push(*c),
    | Breakage::InsertDot => chars.insert(index.index(chars.len() + 1), '.'),
    | Breakage::DoubleSign(c) => {
      // 符号のない文字列には2つ付け、符号のある文字列には1つ足して、どちらも符号を重ねる。
      if !matches!(chars.first(), Some('+' | '-')) {
        chars.insert(0, *c);
      }
      chars.insert(0, *c);
    },
    | Breakage::RemoveDigits => chars.retain(|c| !c.is_ascii_digit()),
  }
  chars.into_iter().collect()
}

/// A valid string broken at exactly one place. Excludes results that are valid or empty.
fn broken_spelling() -> impl Strategy<Value = String> {
  (valid_spelling(), breakage(), any::<Index>())
    .prop_map(|((_, text), breakage, index)| apply(&text, &breakage, &index))
    .prop_filter("まだ正しい文字列か空文字", |text| !text.is_empty() && !is_signed_decimal(text))
}

/// The decimal notation of an integer outside the i64 range.
fn out_of_range_integer() -> impl Strategy<Value = String> {
  let above = (i128::from(i64::MAX) + 1)..=i128::MAX;
  let below = i128::MIN..=(i128::from(i64::MIN) - 1);
  prop_oneof![above, below].prop_map(|value| value.to_string())
}

/// A run of 21 to 40 digits whose first digit is 1 to 9, with or without a sign.
fn long_digits() -> impl Strategy<Value = String> {
  (proptest::sample::select(vec!["", "+", "-"]), "[1-9][0-9]{20,39}")
    .prop_map(|(sign, digits)| format!("{sign}{digits}"))
}

// [utest->req~attractor-edge-weight-syntax~1]
#[test]
fn accepted_spellings_are_written_back_in_canonical_form() {
  for (text, written) in [("42", "42"), ("-1", "-1"), ("0", "0"), ("+7", "7"), ("-0", "0"), ("007", "7")] {
    let weight = EdgeWeight::parse(text).expect("正しい10進整数は受理される");
    assert_eq!(weight.to_string(), written, "{text:?}");
  }
}

// [utest->req~attractor-edge-weight-syntax~1]
#[test]
fn i64_bounds_are_accepted_and_beyond_them_is_out_of_range() {
  assert_eq!(EdgeWeight::parse("9223372036854775807"), Ok(EdgeWeight::new(i64::MAX)));
  assert_eq!(EdgeWeight::parse("-9223372036854775808"), Ok(EdgeWeight::new(i64::MIN)));
  assert_eq!(EdgeWeight::parse("9223372036854775808"), Err(ParseEdgeWeightError::OutOfRange));
  assert_eq!(EdgeWeight::parse("-9223372036854775809"), Err(ParseEdgeWeightError::OutOfRange));
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(EdgeWeight::parse(""), Err(ParseEdgeWeightError::Empty));
}

// [utest->req~attractor-edge-weight-syntax~1]
#[test]
fn malformed_texts_are_rejected_as_not_decimal() {
  for text in ["-", "+", "--1", "+-1", "1-", " 1", "1 ", "1.0", "1e3", "0x10", "１", "٣"] {
    assert_eq!(EdgeWeight::parse(text), Err(ParseEdgeWeightError::NotDecimal), "{text:?}");
  }
}

#[test]
fn too_many_digits_are_out_of_range_but_a_trailing_letter_is_not_decimal() {
  assert_eq!(EdgeWeight::parse("99999999999999999999999"), Err(ParseEdgeWeightError::OutOfRange));
  assert_eq!(EdgeWeight::parse("99999999999999999999999x"), Err(ParseEdgeWeightError::NotDecimal));
}

// [utest->req~attractor-edge-weight-order~1]
#[test]
fn weights_compare_by_their_value() {
  let minus_one = EdgeWeight::parse("-1").expect("-1 は受理される");
  let zero = EdgeWeight::parse("0").expect("0 は受理される");
  assert!(minus_one < zero);
  assert_eq!(EdgeWeight::parse("42"), Ok(EdgeWeight::new(42)));
  assert_eq!(core::cmp::max(minus_one, zero), zero);
  assert_eq!(core::cmp::max(zero, minus_one), zero);
}

proptest! {
  /// E1
  #[test]
  fn display_round_trips_through_parse(value in any::<i64>()) {
    let weight = EdgeWeight::new(value);
    prop_assert_eq!(EdgeWeight::parse(&weight.to_string()), Ok(weight));
  }

  // [utest->req~attractor-edge-weight-syntax~1]
  /// E2
  #[test]
  fn signed_decimal_with_leading_zeros_is_accepted((value, text) in valid_spelling()) {
    prop_assert_eq!(EdgeWeight::parse(&text), Ok(EdgeWeight::new(value)));
  }

  // [utest->req~attractor-edge-weight-syntax~1]
  /// E3
  #[test]
  fn display_is_canonical((_, text) in valid_spelling()) {
    let written = EdgeWeight::parse(&text).map(|weight| weight.to_string());
    prop_assert!(written.as_deref().is_ok_and(is_canonical), "{:?} -> {:?}", text, written);
  }

  /// E4
  #[test]
  fn broken_spelling_is_rejected_as_not_decimal(text in broken_spelling()) {
    prop_assert_eq!(EdgeWeight::parse(&text), Err(ParseEdgeWeightError::NotDecimal), "{:?}", text);
  }

  // [utest->req~attractor-edge-weight-syntax~1]
  /// E5
  #[test]
  fn integers_outside_i64_are_rejected_as_out_of_range(text in prop_oneof![out_of_range_integer(), long_digits()]) {
    prop_assert_eq!(EdgeWeight::parse(&text), Err(ParseEdgeWeightError::OutOfRange), "{:?}", text);
  }

  // [utest->req~attractor-edge-weight-order~1]
  /// E6
  #[test]
  fn order_follows_the_i64_order(left in any::<i64>(), right in any::<i64>()) {
    prop_assert_eq!(EdgeWeight::new(left).cmp(&EdgeWeight::new(right)), left.cmp(&right));
  }

  /// E7
  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = EdgeWeight::parse(&text);
  }
}
