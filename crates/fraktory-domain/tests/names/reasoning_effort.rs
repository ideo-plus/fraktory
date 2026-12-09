//! Acceptance and rejection, and the properties of `parse` and `Display` for `ReasoningEffort`.

use crate::byte_inputs::{any_byte_input, invalid_utf8_bytes};
use crate::name_mutation::mutated_name;
use fraktory_domain::attractor::{ParseReasoningEffortError, ReasoningEffort};
use proptest::prelude::*;

const NAMES: [&str; 3] = ["low", "medium", "high"];

const EFFORTS_BY_NAME: [(&str, ReasoningEffort); 3] =
  [("low", ReasoningEffort::Low), ("medium", ReasoningEffort::Medium), ("high", ReasoningEffort::High)];

fn any_reasoning_effort() -> impl Strategy<Value = ReasoningEffort> {
  prop_oneof![Just(ReasoningEffort::Low), Just(ReasoningEffort::Medium), Just(ReasoningEffort::High)]
}

// [utest->req~attractor-reasoning-effort-names~2]
#[test]
fn each_spec_name_parses_to_its_effort() {
  for (name, effort) in EFFORTS_BY_NAME {
    assert_eq!(ReasoningEffort::parse(name), Ok(effort), "{name}");
  }
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(ReasoningEffort::parse(""), Err(ParseReasoningEffortError::Empty));
}

// [utest->req~attractor-reasoning-effort-names~2]
#[test]
fn variations_of_names_are_rejected_as_unlisted() {
  for text in ["Low", "med"] {
    assert_eq!(ReasoningEffort::parse(text), Err(ParseReasoningEffortError::UnlistedName), "{text:?}");
  }
}

proptest! {
  #[test]
  fn display_round_trips_through_parse(effort in any_reasoning_effort()) {
    prop_assert_eq!(ReasoningEffort::parse(&effort.to_string()), Ok(effort));
  }

  // [utest->req~attractor-reasoning-effort-names~2]
  #[test]
  fn only_names_in_the_table_are_accepted(
    text in prop_oneof![any::<String>(), proptest::sample::select(NAMES.to_vec()).prop_map(String::from), mutated_name(&NAMES)],
  ) {
    match ReasoningEffort::parse(&text) {
      | Ok(effort) => prop_assert_eq!(effort.to_string(), text),
      | Err(_) => prop_assert!(!NAMES.contains(&text.as_str()), "表の名前 {:?} が拒否された", text),
    }
  }

  #[test]
  fn name_broken_in_one_place_is_rejected_as_unlisted(text in mutated_name(&NAMES)) {
    prop_assert_eq!(ReasoningEffort::parse(&text), Err(ParseReasoningEffortError::UnlistedName));
  }

  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = ReasoningEffort::parse(&text);
  }

  // [utest->req~attractor-reasoning-effort-names~2]
  #[test]
  fn parse_bytes_matches_parse_on_any_utf8_text(
    text in prop_oneof![
      Just(String::new()),
      any::<String>(),
      proptest::sample::select(NAMES.to_vec()).prop_map(String::from),
      mutated_name(&NAMES),
    ],
  ) {
    prop_assert_eq!(ReasoningEffort::parse_bytes(text.as_bytes()), ReasoningEffort::parse(&text));
  }

  // [utest->req~attractor-reasoning-effort-names~2]
  #[test]
  fn parse_bytes_does_not_panic_on_any_bytes(bytes in any_byte_input(&NAMES)) {
    let parsed = ReasoningEffort::parse_bytes(&bytes);
    if bytes.is_empty() {
      prop_assert_eq!(parsed, Err(ParseReasoningEffortError::Empty));
    } else if let Ok(effort) = parsed {
      prop_assert_eq!(effort.as_bytes(), bytes.as_slice());
    }
  }

  // [utest->req~attractor-reasoning-effort-names~2]
  #[test]
  fn parse_bytes_rejects_non_utf8_bytes(bytes in invalid_utf8_bytes(&NAMES)) {
    prop_assert_eq!(ReasoningEffort::parse_bytes(&bytes), Err(ParseReasoningEffortError::UnlistedName));
  }

  // [utest->req~attractor-reasoning-effort-names~2]
  #[test]
  fn as_bytes_as_str_and_display_round_trip(effort in any_reasoning_effort()) {
    prop_assert_eq!(effort.as_bytes(), effort.as_str().as_bytes());
    prop_assert_eq!(effort.to_string(), effort.as_str());
    prop_assert_eq!(ReasoningEffort::parse_bytes(effort.as_bytes()), Ok(effort));
    prop_assert_eq!(ReasoningEffort::parse_bytes(effort.as_str().as_bytes()), Ok(effort));
    prop_assert_eq!(ReasoningEffort::parse_bytes(effort.to_string().as_bytes()), Ok(effort));
    prop_assert_eq!(ReasoningEffort::parse(effort.as_str()), Ok(effort));
  }
}

// [utest->req~attractor-reasoning-effort-names~2]
#[test]
fn parse_bytes_and_as_bytes_and_as_str_match_spec_table() {
  for (name, effort) in EFFORTS_BY_NAME {
    assert_eq!(effort.as_str(), name);
    assert_eq!(effort.as_bytes(), name.as_bytes());
    assert_eq!(ReasoningEffort::parse_bytes(effort.as_bytes()), Ok(effort));
  }
  assert_eq!(ReasoningEffort::parse_bytes(b""), Err(ParseReasoningEffortError::Empty));
  assert_eq!(ReasoningEffort::parse_bytes(b"Low"), Err(ParseReasoningEffortError::UnlistedName));
  assert_eq!(ReasoningEffort::parse_bytes(&[0xff, 0xfe]), Err(ParseReasoningEffortError::UnlistedName));
}
