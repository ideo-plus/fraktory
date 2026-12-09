//! Acceptance and rejection, amount times unit in milliseconds, writing back in the largest unit, and the properties
//! of `parse` and `Display` for `Timeout`.

use core::num::NonZeroU64;

use fraktory_domain::attractor::{ParseTimeoutError, Timeout};
use proptest::prelude::*;
use proptest::sample::Index;

/// The unit table of the specification (spelling and milliseconds per unit), smallest unit first. Written here
/// directly instead of referring to the production table.
const UNITS: [(&str, u64); 5] = [("ms", 1), ("s", 1_000), ("m", 60_000), ("h", 3_600_000), ("d", 86_400_000)];

fn unit_index() -> impl Strategy<Value = usize> {
  0..UNITS.len()
}

fn millis_of(text: &str) -> Result<u64, ParseTimeoutError> {
  Timeout::parse(text).map(|timeout| timeout.millis().get())
}

/// The parts of a valid "amount + unit" string. The amount is written with 0 to 5 leading zeros.
#[derive(Debug, Clone)]
struct Spelling {
  unit: usize,
  amount: u64,
  amount_text: String,
}

impl Spelling {
  fn text(&self) -> String {
    format!("{}{}", self.amount_text, UNITS[self.unit].0)
  }
}

fn valid_spelling() -> impl Strategy<Value = Spelling> {
  unit_index().prop_flat_map(|unit| {
    (1..=u64::MAX / UNITS[unit].1, 0_usize..=5).prop_map(move |(amount, zeros)| Spelling {
      unit,
      amount,
      amount_text: format!("{}{amount}", "0".repeat(zeros)),
    })
  })
}

fn non_zero_millis() -> impl Strategy<Value = NonZeroU64> {
  (1..=u64::MAX).prop_filter_map("0", NonZeroU64::new)
}

/// Arbitrary milliseconds mixed with multiples of each unit. Arbitrary values alone are almost always written in ms
/// and do not reach the other units.
fn millis_with_every_unit() -> impl Strategy<Value = NonZeroU64> {
  let multiple_of = |unit: u64| (1..=u64::MAX / unit).prop_filter_map("0", move |k| NonZeroU64::new(k * unit));
  prop_oneof![
    non_zero_millis(),
    multiple_of(UNITS[1].1),
    multiple_of(UNITS[2].1),
    multiple_of(UNITS[3].1),
    multiple_of(UNITS[4].1),
  ]
}

#[derive(Debug, Clone)]
enum Breakage {
  Prefix(char),
  RemoveUnit,
  UppercaseUnit,
  SuffixWhitespace(char),
  AppendAfterUnit(char),
  DotInAmount,
}

fn non_digit_char() -> impl Strategy<Value = char> {
  prop_oneof![
    any::<char>().prop_filter("ASCII の数字", |c| !c.is_ascii_digit()),
    Just('+'),
    Just('-'),
    Just(' '),
    Just('\t'),
    proptest::char::range('a', 'z'),
    proptest::char::range('A', 'Z'),
  ]
}

fn breakage() -> impl Strategy<Value = Breakage> {
  prop_oneof![
    non_digit_char().prop_map(Breakage::Prefix),
    Just(Breakage::RemoveUnit),
    Just(Breakage::UppercaseUnit),
    prop_oneof![Just(' '), Just('\t'), Just('\n')].prop_map(Breakage::SuffixWhitespace),
    prop_oneof![any::<char>(), proptest::char::range('a', 'z'), proptest::char::range('0', '9')]
      .prop_map(Breakage::AppendAfterUnit),
    Just(Breakage::DotInAmount),
  ]
}

/// A valid string broken at exactly one place, and the rejection reason that the way of breaking decides. Excludes
/// results that are valid.
fn broken_spelling() -> impl Strategy<Value = (String, ParseTimeoutError)> {
  (valid_spelling(), breakage(), any::<Index>())
    .prop_map(|(spelling, breakage, index)| {
      let unit = UNITS[spelling.unit].0;
      let amount = &spelling.amount_text;
      match breakage {
        | Breakage::Prefix(c) => (format!("{c}{amount}{unit}"), ParseTimeoutError::NotDecimal),
        | Breakage::RemoveUnit => (amount.clone(), ParseTimeoutError::MissingUnit),
        | Breakage::UppercaseUnit => (format!("{amount}{}", unit.to_ascii_uppercase()), ParseTimeoutError::UnknownUnit),
        | Breakage::SuffixWhitespace(c) => (format!("{amount}{unit}{c}"), ParseTimeoutError::UnknownUnit),
        | Breakage::AppendAfterUnit(c) => (format!("{amount}{unit}{c}"), ParseTimeoutError::UnknownUnit),
        | Breakage::DotInAmount => {
          // 先頭に `.` を入れると量がなくなる（NotDecimal）ので、量の1文字目より後ろに入れる。
          let at = 1 + index.index(amount.len());
          (format!("{}.{}{unit}", &amount[..at], &amount[at..]), ParseTimeoutError::UnknownUnit)
        },
      }
    })
    .prop_filter("壊した結果が正しい文字列になった", |(text, _)| !is_valid_spelling(text))
}

/// Whether one or more ASCII digits are followed by exactly one unit from the table. The test-side definition of the
/// syntax.
fn is_valid_spelling(text: &str) -> bool {
  let unit = text.trim_start_matches(|c: char| c.is_ascii_digit());
  unit.len() < text.len() && UNITS.iter().any(|(name, _)| *name == unit)
}

fn invalid_utf8_fragment() -> impl Strategy<Value = Vec<u8>> {
  prop_oneof![
    Just(vec![0xff]),
    Just(vec![0xfe]),
    Just(vec![0xc0, 0xaf]),
    Just(vec![0xc1, 0xbf]),
    Just(vec![0xf5, 0x80, 0x80, 0x80]),
    Just(vec![0xed, 0xa0, 0x80]),
    Just(vec![0x80]),
    Just(vec![0xc2]),
    Just(vec![0xe0, 0xa0]),
    Just(vec![0xf0, 0x90, 0x80]),
  ]
}

fn control_or_whitespace_byte() -> impl Strategy<Value = u8> {
  prop_oneof![Just(0x00), Just(0x01), Just(b'\t'), Just(b'\n'), Just(b'\r'), Just(b' '), Just(0x7f),]
}

/// Raw byte sequences that fail `core::str::from_utf8`, including valid timeout spellings corrupted with non-UTF-8
/// bytes and long inputs.
fn invalid_utf8_bytes() -> impl Strategy<Value = Vec<u8>> {
  let surrounding_random = (
    proptest::collection::vec(any::<u8>(), 0..=32),
    invalid_utf8_fragment(),
    proptest::collection::vec(any::<u8>(), 0..=32),
  )
    .prop_map(|(mut prefix, fragment, suffix)| {
      prefix.extend_from_slice(&fragment);
      prefix.extend_from_slice(&suffix);
      prefix
    });

  let corrupted_spelling =
    (valid_spelling(), invalid_utf8_fragment(), any::<Index>()).prop_map(|(spelling, fragment, index)| {
      let mut bytes = spelling.text().into_bytes();
      let at = index.index(bytes.len() + 1);
      bytes.splice(at..at, fragment);
      bytes
    });

  let long_invalid =
    (proptest::collection::vec(any::<u8>(), 128..=1024), invalid_utf8_fragment()).prop_map(|(mut prefix, fragment)| {
      prefix.extend_from_slice(&fragment);
      prefix
    });

  prop_oneof![surrounding_random, corrupted_spelling, long_invalid]
    .prop_filter("偶然に有効な UTF-8 になった", |bytes| core::str::from_utf8(bytes).is_err())
}

/// Arbitrary byte sequences mixed with valid/broken timeout spellings, NUL/control/whitespace-padded spellings, long
/// inputs, and invalid UTF-8 sequences.
fn any_byte_input() -> impl Strategy<Value = Vec<u8>> {
  let padded_spelling =
    (valid_spelling(), control_or_whitespace_byte(), any::<bool>()).prop_map(|(spelling, byte, at_start)| {
      let mut bytes = spelling.text().into_bytes();
      if at_start {
        bytes.insert(0, byte);
      } else {
        bytes.push(byte);
      }
      bytes
    });

  let long_zero_prefixed = (unit_index(), 128_usize..=1024).prop_map(|(unit, zeros)| {
    let mut bytes = vec![b'0'; zeros];
    bytes.push(b'1');
    bytes.extend_from_slice(UNITS[unit].0.as_bytes());
    bytes
  });

  prop_oneof![
    Just(Vec::new()),
    proptest::collection::vec(any::<u8>(), 0..=64),
    proptest::collection::vec(any::<u8>(), 128..=1024),
    valid_spelling().prop_map(|spelling| spelling.text().into_bytes()),
    broken_spelling().prop_map(|(text, _)| text.into_bytes()),
    padded_spelling,
    long_zero_prefixed,
    invalid_utf8_bytes(),
  ]
}

// [utest->req~attractor-timeout-millis~1]
#[test]
fn accepted_spellings_hold_their_millis() {
  for (text, millis) in [("250ms", 250), ("900s", 900_000), ("2h", 7_200_000), ("1d", 86_400_000), ("0005s", 5_000)] {
    assert_eq!(millis_of(text), Ok(millis), "{text:?}");
  }
}

// [utest->req~attractor-timeout-display~2]
#[test]
fn display_uses_the_largest_unit_that_divides_the_millis() {
  for (text, written) in
    [("250ms", "250ms"), ("900s", "15m"), ("2h", "2h"), ("1d", "1d"), ("1000ms", "1s"), ("24h", "1d")]
  {
    let timeout = Timeout::parse(text).expect("正しい量と単位は受理される");
    assert_eq!(timeout.to_string(), written, "{text:?}");
  }
}

// [utest->req~attractor-timeout-overflow~1]
#[test]
fn each_unit_accepts_its_upper_bound_and_overflows_just_above_it() {
  let bounds = [
    ("18446744073709551615ms", "18446744073709551616ms"),
    ("18446744073709551s", "18446744073709552s"),
    ("307445734561825m", "307445734561826m"),
    ("5124095576030h", "5124095576031h"),
    ("213503982334d", "213503982335d"),
  ];
  for ((upper, above), (_, unit_millis)) in bounds.into_iter().zip(UNITS) {
    let amount: u64 = upper.trim_end_matches(char::is_alphabetic).parse().expect("上限の量は u64 に収まる");
    assert_eq!(millis_of(upper), Ok(amount * unit_millis), "{upper:?}");
    assert_eq!(millis_of(above), Err(ParseTimeoutError::Overflow), "{above:?}");
  }
}

// [utest->req~attractor-timeout-display~2]
#[test]
fn maximum_millis_is_written_in_milliseconds() {
  assert_eq!(Timeout::new(NonZeroU64::MAX).to_string(), "18446744073709551615ms");
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(Timeout::parse(""), Err(ParseTimeoutError::Empty));
}

// [utest->req~attractor-timeout-syntax~2]
#[test]
fn rejections_report_the_first_failed_check() {
  let cases = [
    ("s", ParseTimeoutError::NotDecimal),
    ("ms", ParseTimeoutError::NotDecimal),
    ("-5s", ParseTimeoutError::NotDecimal),
    ("+5s", ParseTimeoutError::NotDecimal),
    (" 5s", ParseTimeoutError::NotDecimal),
    ("5", ParseTimeoutError::MissingUnit),
    ("0", ParseTimeoutError::MissingUnit),
    ("5S", ParseTimeoutError::UnknownUnit),
    ("5MS", ParseTimeoutError::UnknownUnit),
    ("5sec", ParseTimeoutError::UnknownUnit),
    ("5us", ParseTimeoutError::UnknownUnit),
    ("5w", ParseTimeoutError::UnknownUnit),
    ("5mss", ParseTimeoutError::UnknownUnit),
    ("5 s", ParseTimeoutError::UnknownUnit),
    ("5s ", ParseTimeoutError::UnknownUnit),
    ("1.5s", ParseTimeoutError::UnknownUnit),
    ("0x10s", ParseTimeoutError::UnknownUnit),
    ("1e3ms", ParseTimeoutError::UnknownUnit),
    ("5ms5", ParseTimeoutError::UnknownUnit),
    ("99999999999999999999999x", ParseTimeoutError::UnknownUnit),
    ("0ms", ParseTimeoutError::ZeroAmount),
    ("000d", ParseTimeoutError::ZeroAmount),
    ("99999999999999999999999ms", ParseTimeoutError::Overflow),
  ];
  for (text, error) in cases {
    assert_eq!(Timeout::parse(text), Err(error), "{text:?}");
  }
}

// [utest->req~attractor-timeout-syntax~2]
// [utest->req~attractor-timeout-millis~1]
// [utest->req~attractor-timeout-overflow~1]
#[test]
fn parse_millis_bytes_and_parse_bytes_handle_boundaries_and_non_utf8() {
  for (bytes, expected) in [
    (&b"1ms"[..], Ok(1_u64)),
    (&b"0001ms"[..], Ok(1_u64)),
    (&b"1s"[..], Ok(1_000_u64)),
    (&b"1m"[..], Ok(60_000_u64)),
    (&b"1h"[..], Ok(3_600_000_u64)),
    (&b"1d"[..], Ok(86_400_000_u64)),
    (&b"18446744073709551615ms"[..], Ok(u64::MAX)),
    (&b"18446744073709551s"[..], Ok(18_446_744_073_709_551_000_u64)),
    (&b"307445734561825m"[..], Ok(18_446_744_073_709_500_000_u64)),
    (&b"5124095576030h"[..], Ok(18_446_744_073_708_000_000_u64)),
    (&b"213503982334d"[..], Ok(18_446_744_073_657_600_000_u64)),
  ] {
    assert_eq!(Timeout::parse_millis_bytes(bytes), expected, "{bytes:?}");
    let expected_timeout = expected.map(|ms| Timeout::new(NonZeroU64::new(ms).expect("positive millis")));
    assert_eq!(Timeout::parse_bytes(bytes), expected_timeout, "{bytes:?}");
  }

  let error_cases: &[(&[u8], ParseTimeoutError)] = &[
    (b"", ParseTimeoutError::Empty),
    (b" ", ParseTimeoutError::NotDecimal),
    (b"\t5s", ParseTimeoutError::NotDecimal),
    (b"\xff5s", ParseTimeoutError::NotDecimal),
    (b"0", ParseTimeoutError::MissingUnit),
    (b"42", ParseTimeoutError::MissingUnit),
    (b"5\xff", ParseTimeoutError::UnknownUnit),
    (b"5s\xff", ParseTimeoutError::UnknownUnit),
    (b"5ms ", ParseTimeoutError::UnknownUnit),
    (b"5MS", ParseTimeoutError::UnknownUnit),
    (b"0ms", ParseTimeoutError::ZeroAmount),
    (b"000s", ParseTimeoutError::ZeroAmount),
    (b"0m", ParseTimeoutError::ZeroAmount),
    (b"0h", ParseTimeoutError::ZeroAmount),
    (b"0d", ParseTimeoutError::ZeroAmount),
    (b"18446744073709551616ms", ParseTimeoutError::Overflow),
    (b"18446744073709552s", ParseTimeoutError::Overflow),
    (b"307445734561826m", ParseTimeoutError::Overflow),
    (b"5124095576031h", ParseTimeoutError::Overflow),
    (b"213503982335d", ParseTimeoutError::Overflow),
    (b"99999999999999999999999ms", ParseTimeoutError::Overflow),
    (b"99999999999999999999999\xff", ParseTimeoutError::UnknownUnit),
  ];
  for &(bytes, error) in error_cases {
    assert_eq!(Timeout::parse_millis_bytes(bytes), Err(error), "{bytes:?}");
    assert_eq!(Timeout::parse_bytes(bytes), Err(error), "{bytes:?}");
  }
}

proptest! {
  // [utest->req~attractor-timeout-display~2]
  /// T1
  #[test]
  fn display_round_trips_the_value(millis in millis_with_every_unit()) {
    let timeout = Timeout::new(millis);
    prop_assert_eq!(Timeout::parse(&timeout.to_string()), Ok(timeout));
  }

  // [utest->req~attractor-timeout-millis~1]
  /// T2
  #[test]
  fn amount_times_unit_is_the_millis(spelling in valid_spelling()) {
    let text = spelling.text();
    prop_assert_eq!(millis_of(&text), Ok(spelling.amount * UNITS[spelling.unit].1), "{:?}", text);
  }

  // [utest->req~attractor-timeout-display~2]
  /// T3
  #[test]
  fn display_uses_the_largest_dividing_unit(millis in millis_with_every_unit()) {
    let written = Timeout::new(millis).to_string();
    let unit_start = written.find(|c: char| !c.is_ascii_digit()).unwrap_or(written.len());
    let (amount_text, unit_name) = written.split_at(unit_start);
    let Some(unit) = UNITS.iter().position(|(name, _)| *name == unit_name) else {
      return Err(TestCaseError::fail(format!("{written:?} の単位が表にない")));
    };
    let amount: Result<u64, _> = amount_text.parse();
    prop_assert!(!amount_text.starts_with('0'), "{:?} の量が0で始まる", written);
    prop_assert_eq!(amount.ok().and_then(|amount| amount.checked_mul(UNITS[unit].1)), Some(millis.get()), "{:?}", written);
    if let Some((_, larger)) = UNITS.get(unit + 1) {
      prop_assert_ne!(millis.get() % larger, 0, "{:?} はもっと大きい単位で書ける", written);
    }
  }

  // [utest->req~attractor-timeout-syntax~2]
  /// T4
  #[test]
  fn broken_spelling_is_rejected_with_its_reason((text, error) in broken_spelling()) {
    prop_assert_eq!(Timeout::parse(&text), Err(error), "{:?}", text);
  }

  // [utest->req~attractor-timeout-syntax~2]
  /// T5 (the amount is 0)
  #[test]
  fn zero_amount_is_rejected(unit in unit_index(), zeros in 1_usize..=5) {
    let text = format!("{}{}", "0".repeat(zeros), UNITS[unit].0);
    prop_assert_eq!(Timeout::parse(&text), Err(ParseTimeoutError::ZeroAmount), "{:?}", text);
  }

  // [utest->req~attractor-timeout-overflow~1]
  /// T5 (amount times unit exceeds u64)
  #[test]
  fn amount_times_unit_beyond_u64_is_rejected(
    (unit, amount) in (1..UNITS.len()).prop_flat_map(|unit| (Just(unit), (u64::MAX / UNITS[unit].1 + 1)..=u64::MAX))
  ) {
    let text = format!("{amount}{}", UNITS[unit].0);
    prop_assert_eq!(Timeout::parse(&text), Err(ParseTimeoutError::Overflow), "{:?}", text);
  }

  // [utest->req~attractor-timeout-overflow~1]
  /// T5 (the amount itself exceeds u64)
  #[test]
  fn amount_beyond_u64_is_rejected(unit in unit_index(), digits in "[1-9][0-9]{20,39}") {
    let text = format!("{digits}{}", UNITS[unit].0);
    prop_assert_eq!(Timeout::parse(&text), Err(ParseTimeoutError::Overflow), "{:?}", text);
  }

  /// T6
  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = Timeout::parse(&text);
  }

  // [utest->req~attractor-timeout-syntax~2]
  // [utest->req~attractor-timeout-millis~1]
  // [utest->req~attractor-timeout-overflow~1]
  /// T7
  #[test]
  fn parse_bytes_and_parse_millis_bytes_match_parse_on_any_utf8_text(
    text in prop_oneof![
      Just(String::new()),
      any::<String>(),
      valid_spelling().prop_map(|spelling| spelling.text()),
      broken_spelling().prop_map(|(text, _)| text),
    ],
  ) {
    let parsed = Timeout::parse(&text);
    prop_assert_eq!(Timeout::parse_bytes(text.as_bytes()), parsed);
    prop_assert_eq!(Timeout::parse_millis_bytes(text.as_bytes()), parsed.map(|timeout| timeout.millis().get()));
  }

  // [utest->req~attractor-timeout-syntax~2]
  /// T8
  #[test]
  fn parse_bytes_does_not_panic_on_any_bytes(bytes in any_byte_input()) {
    let parsed = Timeout::parse_bytes(&bytes);
    let millis = Timeout::parse_millis_bytes(&bytes);
    prop_assert_eq!(parsed.map(|timeout| timeout.millis().get()), millis);
    if bytes.is_empty() {
      prop_assert_eq!(parsed, Err(ParseTimeoutError::Empty));
    }
  }

  // [utest->req~attractor-timeout-syntax~2]
  /// T9
  #[test]
  fn parse_bytes_rejects_non_utf8_bytes(bytes in invalid_utf8_bytes()) {
    prop_assert!(Timeout::parse_bytes(&bytes).is_err());
    prop_assert!(Timeout::parse_millis_bytes(&bytes).is_err());
  }

  // [utest->req~attractor-timeout-display~2]
  /// T10
  #[test]
  fn display_round_trips_through_parse_bytes_and_parse_millis_bytes(millis in millis_with_every_unit()) {
    let timeout = Timeout::new(millis);
    let written = timeout.to_string();
    prop_assert_eq!(Timeout::parse_bytes(written.as_bytes()), Ok(timeout));
    prop_assert_eq!(Timeout::parse_millis_bytes(written.as_bytes()), Ok(millis.get()));
  }
}
