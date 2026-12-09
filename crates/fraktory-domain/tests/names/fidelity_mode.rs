//! Acceptance and rejection, and the properties of `parse` and `Display` for `FidelityMode`.

use crate::byte_inputs::{any_byte_input, invalid_utf8_bytes};
use crate::name_mutation::mutated_name;
use fraktory_domain::attractor::{FidelityMode, ParseFidelityModeError};
use proptest::prelude::*;

const NAMES: [&str; 6] = ["full", "truncate", "compact", "summary:low", "summary:medium", "summary:high"];

const MODES_BY_NAME: [(&str, FidelityMode); 6] = [
  ("full", FidelityMode::Full),
  ("truncate", FidelityMode::Truncate),
  ("compact", FidelityMode::Compact),
  ("summary:low", FidelityMode::SummaryLow),
  ("summary:medium", FidelityMode::SummaryMedium),
  ("summary:high", FidelityMode::SummaryHigh),
];

fn any_fidelity_mode() -> impl Strategy<Value = FidelityMode> {
  prop_oneof![
    Just(FidelityMode::Full),
    Just(FidelityMode::Truncate),
    Just(FidelityMode::Compact),
    Just(FidelityMode::SummaryLow),
    Just(FidelityMode::SummaryMedium),
    Just(FidelityMode::SummaryHigh),
  ]
}

// [utest->req~attractor-fidelity-mode-names~2]
#[test]
fn each_spec_name_parses_to_its_mode() {
  for (name, mode) in MODES_BY_NAME {
    assert_eq!(FidelityMode::parse(name), Ok(mode), "{name}");
  }
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(FidelityMode::parse(""), Err(ParseFidelityModeError::Empty));
}

// [utest->req~attractor-fidelity-mode-names~2]
#[test]
fn variations_of_names_are_rejected_as_unlisted() {
  for text in ["summary", "summary:", "summary_low", "summary:lowest"] {
    assert_eq!(FidelityMode::parse(text), Err(ParseFidelityModeError::UnlistedName), "{text:?}");
  }
}

proptest! {
  #[test]
  fn display_round_trips_through_parse(mode in any_fidelity_mode()) {
    prop_assert_eq!(FidelityMode::parse(&mode.to_string()), Ok(mode));
  }

  // [utest->req~attractor-fidelity-mode-names~2]
  #[test]
  fn only_names_in_the_table_are_accepted(
    text in prop_oneof![any::<String>(), proptest::sample::select(NAMES.to_vec()).prop_map(String::from), mutated_name(&NAMES)],
  ) {
    match FidelityMode::parse(&text) {
      | Ok(mode) => prop_assert_eq!(mode.to_string(), text),
      | Err(_) => prop_assert!(!NAMES.contains(&text.as_str()), "表の名前 {:?} が拒否された", text),
    }
  }

  #[test]
  fn name_broken_in_one_place_is_rejected_as_unlisted(text in mutated_name(&NAMES)) {
    prop_assert_eq!(FidelityMode::parse(&text), Err(ParseFidelityModeError::UnlistedName));
  }

  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = FidelityMode::parse(&text);
  }

  // [utest->req~attractor-fidelity-mode-names~2]
  #[test]
  fn parse_bytes_matches_parse_on_any_utf8_text(
    text in prop_oneof![
      Just(String::new()),
      any::<String>(),
      proptest::sample::select(NAMES.to_vec()).prop_map(String::from),
      mutated_name(&NAMES),
    ],
  ) {
    prop_assert_eq!(FidelityMode::parse_bytes(text.as_bytes()), FidelityMode::parse(&text));
  }

  // [utest->req~attractor-fidelity-mode-names~2]
  #[test]
  fn parse_bytes_does_not_panic_on_any_bytes(bytes in any_byte_input(&NAMES)) {
    let parsed = FidelityMode::parse_bytes(&bytes);
    if bytes.is_empty() {
      prop_assert_eq!(parsed, Err(ParseFidelityModeError::Empty));
    } else if let Ok(mode) = parsed {
      prop_assert_eq!(mode.as_bytes(), bytes.as_slice());
    }
  }

  // [utest->req~attractor-fidelity-mode-names~2]
  #[test]
  fn parse_bytes_rejects_non_utf8_bytes(bytes in invalid_utf8_bytes(&NAMES)) {
    prop_assert_eq!(FidelityMode::parse_bytes(&bytes), Err(ParseFidelityModeError::UnlistedName));
  }

  // [utest->req~attractor-fidelity-mode-names~2]
  #[test]
  fn as_bytes_as_str_and_display_round_trip(mode in any_fidelity_mode()) {
    prop_assert_eq!(mode.as_bytes(), mode.as_str().as_bytes());
    prop_assert_eq!(mode.to_string(), mode.as_str());
    prop_assert_eq!(FidelityMode::parse_bytes(mode.as_bytes()), Ok(mode));
    prop_assert_eq!(FidelityMode::parse_bytes(mode.as_str().as_bytes()), Ok(mode));
    prop_assert_eq!(FidelityMode::parse_bytes(mode.to_string().as_bytes()), Ok(mode));
    prop_assert_eq!(FidelityMode::parse(mode.as_str()), Ok(mode));
  }
}

// [utest->req~attractor-fidelity-mode-names~2]
#[test]
fn parse_bytes_and_as_bytes_and_as_str_match_spec_table() {
  for (name, mode) in MODES_BY_NAME {
    assert_eq!(mode.as_str(), name);
    assert_eq!(mode.as_bytes(), name.as_bytes());
    assert_eq!(FidelityMode::parse_bytes(mode.as_bytes()), Ok(mode));
  }
  assert_eq!(FidelityMode::parse_bytes(b""), Err(ParseFidelityModeError::Empty));
  assert_eq!(FidelityMode::parse_bytes(b"summary"), Err(ParseFidelityModeError::UnlistedName));
  assert_eq!(FidelityMode::parse_bytes(&[0xff, 0xfe]), Err(ParseFidelityModeError::UnlistedName));
}
