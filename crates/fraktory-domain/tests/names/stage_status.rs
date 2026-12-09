//! Acceptance and rejection, and the properties of `parse` and `Display` for `StageStatus`.

use crate::byte_inputs::{any_byte_input, invalid_utf8_bytes};
use crate::name_mutation::mutated_name;
use fraktory_domain::attractor::{ParseStageStatusError, StageStatus};
use proptest::prelude::*;

const NAMES: [&str; 5] = ["success", "partial_success", "retry", "fail", "skipped"];

const STATUSES_BY_NAME: [(&str, StageStatus); 5] = [
  ("success", StageStatus::Success),
  ("partial_success", StageStatus::PartialSuccess),
  ("retry", StageStatus::Retry),
  ("fail", StageStatus::Fail),
  ("skipped", StageStatus::Skipped),
];

fn any_stage_status() -> impl Strategy<Value = StageStatus> {
  prop_oneof![
    Just(StageStatus::Success),
    Just(StageStatus::PartialSuccess),
    Just(StageStatus::Retry),
    Just(StageStatus::Fail),
    Just(StageStatus::Skipped),
  ]
}

// [utest->req~attractor-stage-status-names~2]
#[test]
fn each_spec_name_parses_to_its_status() {
  for (name, status) in STATUSES_BY_NAME {
    assert_eq!(StageStatus::parse(name), Ok(status), "{name}");
  }
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(StageStatus::parse(""), Err(ParseStageStatusError::Empty));
}

// [utest->req~attractor-stage-status-names~2]
#[test]
fn variations_of_names_are_rejected_as_unlisted() {
  for text in ["SUCCESS", "partial-success"] {
    assert_eq!(StageStatus::parse(text), Err(ParseStageStatusError::UnlistedName), "{text:?}");
  }
}

proptest! {
  #[test]
  fn display_round_trips_through_parse(status in any_stage_status()) {
    prop_assert_eq!(StageStatus::parse(&status.to_string()), Ok(status));
  }

  // [utest->req~attractor-stage-status-names~2]
  #[test]
  fn only_names_in_the_table_are_accepted(
    text in prop_oneof![any::<String>(), proptest::sample::select(NAMES.to_vec()).prop_map(String::from), mutated_name(&NAMES)],
  ) {
    match StageStatus::parse(&text) {
      | Ok(status) => prop_assert_eq!(status.to_string(), text),
      | Err(_) => prop_assert!(!NAMES.contains(&text.as_str()), "表の名前 {:?} が拒否された", text),
    }
  }

  #[test]
  fn name_broken_in_one_place_is_rejected_as_unlisted(text in mutated_name(&NAMES)) {
    prop_assert_eq!(StageStatus::parse(&text), Err(ParseStageStatusError::UnlistedName));
  }

  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = StageStatus::parse(&text);
  }

  // [utest->req~attractor-stage-status-names~2]
  #[test]
  fn parse_bytes_matches_parse_on_any_utf8_text(
    text in prop_oneof![
      Just(String::new()),
      any::<String>(),
      proptest::sample::select(NAMES.to_vec()).prop_map(String::from),
      mutated_name(&NAMES),
    ],
  ) {
    prop_assert_eq!(StageStatus::parse_bytes(text.as_bytes()), StageStatus::parse(&text));
  }

  // [utest->req~attractor-stage-status-names~2]
  #[test]
  fn parse_bytes_does_not_panic_on_any_bytes(bytes in any_byte_input(&NAMES)) {
    let parsed = StageStatus::parse_bytes(&bytes);
    if bytes.is_empty() {
      prop_assert_eq!(parsed, Err(ParseStageStatusError::Empty));
    } else if let Ok(status) = parsed {
      prop_assert_eq!(status.as_bytes(), bytes.as_slice());
    }
  }

  // [utest->req~attractor-stage-status-names~2]
  #[test]
  fn parse_bytes_rejects_non_utf8_bytes(bytes in invalid_utf8_bytes(&NAMES)) {
    prop_assert_eq!(StageStatus::parse_bytes(&bytes), Err(ParseStageStatusError::UnlistedName));
  }

  // [utest->req~attractor-stage-status-names~2]
  #[test]
  fn as_bytes_as_str_and_display_round_trip(status in any_stage_status()) {
    prop_assert_eq!(status.as_bytes(), status.as_str().as_bytes());
    prop_assert_eq!(status.to_string(), status.as_str());
    prop_assert_eq!(StageStatus::parse_bytes(status.as_bytes()), Ok(status));
    prop_assert_eq!(StageStatus::parse_bytes(status.as_str().as_bytes()), Ok(status));
    prop_assert_eq!(StageStatus::parse_bytes(status.to_string().as_bytes()), Ok(status));
    prop_assert_eq!(StageStatus::parse(status.as_str()), Ok(status));
  }
}

// [utest->req~attractor-stage-status-names~2]
#[test]
fn parse_bytes_and_as_bytes_and_as_str_match_spec_table() {
  for (name, status) in STATUSES_BY_NAME {
    assert_eq!(status.as_str(), name);
    assert_eq!(status.as_bytes(), name.as_bytes());
    assert_eq!(StageStatus::parse_bytes(status.as_bytes()), Ok(status));
  }
  assert_eq!(StageStatus::parse_bytes(b""), Err(ParseStageStatusError::Empty));
  assert_eq!(StageStatus::parse_bytes(b"SUCCESS"), Err(ParseStageStatusError::UnlistedName));
  assert_eq!(StageStatus::parse_bytes(&[0xff, 0xfe]), Err(ParseStageStatusError::UnlistedName));
}
