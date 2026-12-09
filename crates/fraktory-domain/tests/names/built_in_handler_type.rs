//! Acceptance and rejection, and the properties of `parse` and `Display` for `BuiltInHandlerType`.

use crate::byte_inputs::{any_byte_input, invalid_utf8_bytes};
use crate::name_mutation::mutated_name;
use fraktory_domain::attractor::{BuiltInHandlerType, ParseBuiltInHandlerTypeError};
use proptest::prelude::*;

const NAMES: [&str; 9] = [
  "start",
  "exit",
  "codergen",
  "wait.human",
  "conditional",
  "parallel",
  "parallel.fan_in",
  "tool",
  "stack.manager_loop",
];

const HANDLERS_BY_NAME: [(&str, BuiltInHandlerType); 9] = [
  ("start", BuiltInHandlerType::Start),
  ("exit", BuiltInHandlerType::Exit),
  ("codergen", BuiltInHandlerType::Codergen),
  ("wait.human", BuiltInHandlerType::WaitHuman),
  ("conditional", BuiltInHandlerType::Conditional),
  ("parallel", BuiltInHandlerType::Parallel),
  ("parallel.fan_in", BuiltInHandlerType::ParallelFanIn),
  ("tool", BuiltInHandlerType::Tool),
  ("stack.manager_loop", BuiltInHandlerType::StackManagerLoop),
];

fn any_built_in_handler_type() -> impl Strategy<Value = BuiltInHandlerType> {
  prop_oneof![
    Just(BuiltInHandlerType::Start),
    Just(BuiltInHandlerType::Exit),
    Just(BuiltInHandlerType::Codergen),
    Just(BuiltInHandlerType::WaitHuman),
    Just(BuiltInHandlerType::Conditional),
    Just(BuiltInHandlerType::Parallel),
    Just(BuiltInHandlerType::ParallelFanIn),
    Just(BuiltInHandlerType::Tool),
    Just(BuiltInHandlerType::StackManagerLoop),
  ]
}

// [utest->req~attractor-built-in-handler-type-names~2]
#[test]
fn each_spec_name_parses_to_its_handler_type() {
  for (name, handler) in HANDLERS_BY_NAME {
    assert_eq!(BuiltInHandlerType::parse(name), Ok(handler), "{name}");
  }
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(BuiltInHandlerType::parse(""), Err(ParseBuiltInHandlerTypeError::Empty));
}

// [utest->req~attractor-built-in-handler-type-names~2]
#[test]
fn variations_of_names_are_rejected_as_unlisted() {
  for text in ["wait_human", "Tool", "tool ", "parallel.fan"] {
    assert_eq!(BuiltInHandlerType::parse(text), Err(ParseBuiltInHandlerTypeError::UnlistedName), "{text:?}");
  }
}

proptest! {
  #[test]
  fn display_round_trips_through_parse(handler in any_built_in_handler_type()) {
    prop_assert_eq!(BuiltInHandlerType::parse(&handler.to_string()), Ok(handler));
  }

  // [utest->req~attractor-built-in-handler-type-names~2]
  #[test]
  fn only_names_in_the_table_are_accepted(
    text in prop_oneof![any::<String>(), proptest::sample::select(NAMES.to_vec()).prop_map(String::from), mutated_name(&NAMES)],
  ) {
    match BuiltInHandlerType::parse(&text) {
      | Ok(handler) => prop_assert_eq!(handler.to_string(), text),
      | Err(_) => prop_assert!(!NAMES.contains(&text.as_str()), "表の名前 {:?} が拒否された", text),
    }
  }

  #[test]
  fn name_broken_in_one_place_is_rejected_as_unlisted(text in mutated_name(&NAMES)) {
    prop_assert_eq!(BuiltInHandlerType::parse(&text), Err(ParseBuiltInHandlerTypeError::UnlistedName));
  }

  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = BuiltInHandlerType::parse(&text);
  }

  // [utest->req~attractor-built-in-handler-type-names~2]
  #[test]
  fn parse_bytes_matches_parse_on_any_utf8_text(
    text in prop_oneof![
      Just(String::new()),
      any::<String>(),
      proptest::sample::select(NAMES.to_vec()).prop_map(String::from),
      mutated_name(&NAMES),
    ],
  ) {
    prop_assert_eq!(BuiltInHandlerType::parse_bytes(text.as_bytes()), BuiltInHandlerType::parse(&text));
  }

  // [utest->req~attractor-built-in-handler-type-names~2]
  #[test]
  fn parse_bytes_does_not_panic_on_any_bytes(bytes in any_byte_input(&NAMES)) {
    let parsed = BuiltInHandlerType::parse_bytes(&bytes);
    if bytes.is_empty() {
      prop_assert_eq!(parsed, Err(ParseBuiltInHandlerTypeError::Empty));
    } else if let Ok(handler) = parsed {
      prop_assert_eq!(handler.as_bytes(), bytes.as_slice());
    }
  }

  // [utest->req~attractor-built-in-handler-type-names~2]
  #[test]
  fn parse_bytes_rejects_non_utf8_bytes(bytes in invalid_utf8_bytes(&NAMES)) {
    prop_assert_eq!(BuiltInHandlerType::parse_bytes(&bytes), Err(ParseBuiltInHandlerTypeError::UnlistedName));
  }

  // [utest->req~attractor-built-in-handler-type-names~2]
  #[test]
  fn as_bytes_as_str_and_display_round_trip(handler in any_built_in_handler_type()) {
    prop_assert_eq!(handler.as_bytes(), handler.as_str().as_bytes());
    prop_assert_eq!(handler.to_string(), handler.as_str());
    prop_assert_eq!(BuiltInHandlerType::parse_bytes(handler.as_bytes()), Ok(handler));
    prop_assert_eq!(BuiltInHandlerType::parse_bytes(handler.as_str().as_bytes()), Ok(handler));
    prop_assert_eq!(BuiltInHandlerType::parse_bytes(handler.to_string().as_bytes()), Ok(handler));
    prop_assert_eq!(BuiltInHandlerType::parse(handler.as_str()), Ok(handler));
  }
}

// [utest->req~attractor-built-in-handler-type-names~2]
#[test]
fn parse_bytes_and_as_bytes_and_as_str_match_spec_table() {
  for (name, handler) in HANDLERS_BY_NAME {
    assert_eq!(handler.as_str(), name);
    assert_eq!(handler.as_bytes(), name.as_bytes());
    assert_eq!(BuiltInHandlerType::parse_bytes(handler.as_bytes()), Ok(handler));
  }
  assert_eq!(BuiltInHandlerType::parse_bytes(b""), Err(ParseBuiltInHandlerTypeError::Empty));
  assert_eq!(BuiltInHandlerType::parse_bytes(b"wait_human"), Err(ParseBuiltInHandlerTypeError::UnlistedName));
  assert_eq!(BuiltInHandlerType::parse_bytes(&[0xff, 0xfe]), Err(ParseBuiltInHandlerTypeError::UnlistedName));
}
