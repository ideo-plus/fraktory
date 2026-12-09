//! Acceptance and rejection, and the properties of `parse` and `Display` for `CustomHandlerType`.

use crate::name_mutation::mutated_name;
use fraktory_domain::attractor::{BuiltInHandlerType, CustomHandlerType, ParseCustomHandlerTypeError};
use proptest::prelude::*;

const BUILT_IN_NAMES: [&str; 9] = [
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

const BUILT_INS_BY_NAME: [(&str, BuiltInHandlerType); 9] = [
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

/// A non-empty string that equals no built-in name. Inputs close to the built-in names are mixed in.
fn custom_name() -> impl Strategy<Value = String> {
  prop_oneof![any::<String>(), mutated_name(&BUILT_IN_NAMES)].prop_filter("空文字か組み込みの名前", |text| {
    !text.is_empty() && !BUILT_IN_NAMES.contains(&text.as_str())
  })
}

// [utest->req~attractor-custom-handler-type~2]
#[test]
fn built_in_names_are_rejected_with_the_overlapping_handler() {
  for (name, built_in) in BUILT_INS_BY_NAME {
    assert_eq!(CustomHandlerType::parse(name), Err(ParseCustomHandlerTypeError::BuiltInName(built_in)), "{name}");
    assert_eq!(
      CustomHandlerType::check_bytes(name.as_bytes()),
      Err(ParseCustomHandlerTypeError::BuiltInName(built_in)),
      "{name}"
    );
  }
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(CustomHandlerType::parse(""), Err(ParseCustomHandlerTypeError::Empty));
  assert_eq!(CustomHandlerType::check_bytes(b""), Err(ParseCustomHandlerTypeError::Empty));
}

#[test]
fn custom_name_is_accepted_and_written_back_unchanged() {
  assert_eq!(CustomHandlerType::check_bytes(b"my.handler"), Ok(()));
  let custom = CustomHandlerType::parse("my.handler").expect("独自の名前は受理される");
  assert_eq!(custom.as_str(), "my.handler");
  assert_eq!(custom.as_bytes(), b"my.handler");
  assert_eq!(custom.to_string(), "my.handler");
}

#[test]
fn whitespace_only_names_are_accepted_as_custom() {
  for text in [" ", "\t", "\n"] {
    assert_eq!(CustomHandlerType::check_bytes(text.as_bytes()), Ok(()));
    let custom = CustomHandlerType::parse(text).expect("空白だけの名前は空でも組み込みでもない");
    assert_eq!(custom.as_str(), text);
    assert_eq!(custom.as_bytes(), text.as_bytes());
    assert_eq!(custom.to_string(), text);
  }
}

proptest! {
  #[test]
  fn display_round_trips_through_parse(text in custom_name()) {
    let custom = CustomHandlerType::parse(&text).expect("生成した名前は独自の名前として正しい");
    prop_assert_eq!(CustomHandlerType::parse(&custom.to_string()), Ok(custom));
  }

  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = CustomHandlerType::parse(&text);
  }

  // [utest->req~attractor-custom-handler-type~2]
  #[test]
  fn non_empty_non_built_in_name_is_accepted_unchanged(text in custom_name()) {
    prop_assert_eq!(CustomHandlerType::check_bytes(text.as_bytes()), Ok(()));
    let custom = CustomHandlerType::parse(&text).expect("生成した名前は独自の名前として正しい");
    prop_assert_eq!(custom.as_str(), text.as_str());
    prop_assert_eq!(custom.as_bytes(), text.as_bytes());
    prop_assert_eq!(custom.to_string(), text);
  }

  // [utest->req~attractor-custom-handler-type~2]
  #[test]
  fn built_in_name_is_rejected_with_the_overlapping_handler(built_in in any_built_in_handler_type()) {
    prop_assert_eq!(
      CustomHandlerType::parse(&built_in.to_string()),
      Err(ParseCustomHandlerTypeError::BuiltInName(built_in))
    );
    prop_assert_eq!(
      CustomHandlerType::check_bytes(built_in.as_bytes()),
      Err(ParseCustomHandlerTypeError::BuiltInName(built_in))
    );
  }
}
