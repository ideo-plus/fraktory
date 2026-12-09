//! The built-in and custom classification, and the properties of `parse` and `Display` for `HandlerType`.

use crate::byte_inputs::{any_byte_input, invalid_utf8_bytes};
use crate::name_mutation::mutated_name;
use fraktory_domain::attractor::{BuiltInHandlerType, CustomHandlerType, HandlerType, ParseHandlerTypeError};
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

fn any_handler_type() -> impl Strategy<Value = HandlerType> {
  prop_oneof![
    any_built_in_handler_type().prop_map(HandlerType::BuiltIn),
    custom_name().prop_map(|text| {
      HandlerType::Custom(CustomHandlerType::parse(&text).expect("生成した名前は独自の名前として正しい"))
    }),
  ]
}

// [utest->req~attractor-handler-type-classification~2]
#[test]
fn built_in_names_are_classified_as_built_in() {
  for (name, built_in) in BUILT_INS_BY_NAME {
    assert_eq!(HandlerType::parse(name), Ok(HandlerType::BuiltIn(built_in)), "{name}");
  }
}

// [utest->req~attractor-handler-type-classification~2]
#[test]
fn variations_of_built_in_names_are_classified_as_custom() {
  for text in ["Tool", "tool "] {
    match HandlerType::parse(text) {
      | Ok(HandlerType::Custom(custom)) => assert_eq!(custom.to_string(), text),
      | other => panic!("{text:?} は Custom になるはずが {other:?} だった"),
    }
  }
}

#[test]
fn whitespace_only_names_are_classified_as_custom() {
  for text in [" ", "\t", "\n"] {
    match HandlerType::parse(text) {
      | Ok(HandlerType::Custom(custom)) => assert_eq!(custom.to_string(), text),
      | other => panic!("{text:?} は Custom になるはずが {other:?} だった"),
    }
  }
}

#[test]
fn empty_text_is_rejected_as_empty() {
  assert_eq!(HandlerType::parse(""), Err(ParseHandlerTypeError::Empty));
}

proptest! {
  #[test]
  fn display_round_trips_through_parse(handler in any_handler_type()) {
    prop_assert_eq!(HandlerType::parse(&handler.to_string()), Ok(handler));
  }

  #[test]
  fn parse_does_not_panic_on_any_text(text in any::<String>()) {
    let _ = HandlerType::parse(&text);
  }

  // [utest->req~attractor-handler-type-classification~2]
  #[test]
  fn built_in_name_is_classified_as_built_in(built_in in any_built_in_handler_type()) {
    prop_assert_eq!(HandlerType::parse(&built_in.to_string()), Ok(HandlerType::BuiltIn(built_in)));
  }

  // [utest->req~attractor-handler-type-classification~2]
  #[test]
  fn non_empty_non_built_in_name_is_classified_as_custom(text in custom_name()) {
    match HandlerType::parse(&text) {
      | Ok(HandlerType::Custom(custom)) => prop_assert_eq!(custom.to_string(), text),
      | other => prop_assert!(false, "{:?} は Custom になるはずが {:?} だった", text, other),
    }
  }

  // [utest->req~attractor-handler-type-classification~2]
  #[test]
  fn classify_bytes_matches_parse_on_any_utf8_text(
    text in prop_oneof![
      Just(String::new()),
      any::<String>(),
      proptest::sample::select(BUILT_IN_NAMES.to_vec()).prop_map(String::from),
      mutated_name(&BUILT_IN_NAMES),
    ],
  ) {
    let expected = match HandlerType::parse(&text) {
      | Ok(HandlerType::BuiltIn(built_in)) => Ok(Some(built_in)),
      | Ok(HandlerType::Custom(_)) => Ok(None),
      | Err(error) => Err(error),
    };
    prop_assert_eq!(HandlerType::classify_bytes(text.as_bytes()), expected);
  }

  // [utest->req~attractor-handler-type-classification~2]
  #[test]
  fn classify_bytes_does_not_panic_on_any_bytes(bytes in any_byte_input(&BUILT_IN_NAMES)) {
    let classified = HandlerType::classify_bytes(&bytes);
    if bytes.is_empty() {
      prop_assert_eq!(classified, Err(ParseHandlerTypeError::Empty));
    } else if let Ok(Some(built_in)) = classified {
      prop_assert_eq!(built_in.as_bytes(), bytes.as_slice());
    } else {
      prop_assert_eq!(classified, Ok(None));
      prop_assert!(BuiltInHandlerType::parse_bytes(&bytes).is_err());
    }
  }

  // [utest->req~attractor-handler-type-classification~2]
  #[test]
  fn classify_bytes_treats_non_utf8_bytes_as_non_built_in(bytes in invalid_utf8_bytes(&BUILT_IN_NAMES)) {
    prop_assert_eq!(HandlerType::classify_bytes(&bytes), Ok(None));
  }

  // [utest->req~attractor-handler-type-classification~2]
  #[test]
  fn display_round_trips_through_classify_bytes_and_parse(handler in any_handler_type()) {
    let written = handler.to_string();
    prop_assert_eq!(HandlerType::parse(&written), Ok(handler.clone()));
    match handler {
      | HandlerType::BuiltIn(built_in) => {
        prop_assert_eq!(HandlerType::classify_bytes(written.as_bytes()), Ok(Some(built_in)));
        prop_assert_eq!(HandlerType::classify_bytes(built_in.as_bytes()), Ok(Some(built_in)));
      },
      | HandlerType::Custom(custom) => {
        prop_assert_eq!(HandlerType::classify_bytes(written.as_bytes()), Ok(None));
        prop_assert_eq!(HandlerType::classify_bytes(custom.as_bytes()), Ok(None));
      },
    }
  }
}

// [utest->req~attractor-handler-type-classification~2]
#[test]
fn classify_bytes_matches_built_in_custom_and_empty() {
  for (name, built_in) in BUILT_INS_BY_NAME {
    assert_eq!(HandlerType::classify_bytes(name.as_bytes()), Ok(Some(built_in)), "{name}");
    assert_eq!(HandlerType::classify_bytes(built_in.as_bytes()), Ok(Some(built_in)), "{name}");
  }
  assert_eq!(HandlerType::classify_bytes(b""), Err(ParseHandlerTypeError::Empty));
  for bytes in [b"Tool".as_slice(), b"tool ", b" ", b"custom.handler", &[0xff, 0xfe]] {
    assert_eq!(HandlerType::classify_bytes(bytes), Ok(None), "{bytes:?}");
  }
}
