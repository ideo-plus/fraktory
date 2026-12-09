//! Unit tests for `fraktory_tool_decision::quint_lean`.

use fraktory_tool_decision::quint_lean::{
  decide_action_call, decide_definition_mode, decide_itf_invariant, decide_let_binding, decide_record_match,
  decide_state_arg, decide_tuple_arity, decide_var_access, is_atomic_term, is_generated_name, is_invariant_definition,
  is_lean_keyword, is_plain_ascii_ident, is_valid_tuple_item_index, needs_lean_quoting, ActionCallVerdict,
  ItfInvariantVerdict, LetBindingVerdict, ModeVerdict, OpcodeCategory, QualifierKind, RecordMatchVerdict,
  StateArgVerdict, TranslationMode, TupleSupportVerdict,
};

#[test]
fn qualifier_parsing_covers_all_variants() {
  assert_eq!(QualifierKind::parse_bytes(b"pureval"), QualifierKind::PureVal);
  assert_eq!(QualifierKind::parse_bytes(b"puredef"), QualifierKind::PureDef);
  assert_eq!(QualifierKind::parse_bytes(b"val"), QualifierKind::Val);
  assert_eq!(QualifierKind::parse_bytes(b"def"), QualifierKind::Def);
  assert_eq!(QualifierKind::parse_bytes(b"action"), QualifierKind::Action);
  assert_eq!(QualifierKind::parse_bytes(b"nondet"), QualifierKind::Nondet);
  assert_eq!(QualifierKind::parse_bytes(b"temporal"), QualifierKind::Temporal);
  assert_eq!(QualifierKind::parse_bytes(b"run"), QualifierKind::Run);
  assert_eq!(QualifierKind::parse_bytes(b"other"), QualifierKind::Unknown);
}

#[test]
fn definition_mode_and_invariant_selection() {
  assert_eq!(
    decide_definition_mode(QualifierKind::PureVal, false, false),
    ModeVerdict::Accepted(TranslationMode::Pure)
  );
  assert_eq!(decide_definition_mode(QualifierKind::Def, false, false), ModeVerdict::Accepted(TranslationMode::Read));
  assert_eq!(decide_definition_mode(QualifierKind::Action, true, false), ModeVerdict::Accepted(TranslationMode::Init));
  assert_eq!(decide_definition_mode(QualifierKind::Action, false, true), ModeVerdict::Accepted(TranslationMode::Step));
  assert_eq!(decide_definition_mode(QualifierKind::Action, true, true), ModeVerdict::UnsupportedSharedAction);
  assert_eq!(decide_definition_mode(QualifierKind::Action, false, false), ModeVerdict::UnsupportedSharedAction);
  assert_eq!(decide_definition_mode(QualifierKind::Temporal, false, false), ModeVerdict::UnsupportedTemporal);
  assert_eq!(decide_definition_mode(QualifierKind::Run, false, false), ModeVerdict::UnsupportedRun);
  assert_eq!(decide_definition_mode(QualifierKind::Nondet, false, false), ModeVerdict::UnsupportedQualifier);

  assert!(is_invariant_definition(true, QualifierKind::Val, true));
  assert!(!is_invariant_definition(false, QualifierKind::Val, true));
  assert!(!is_invariant_definition(true, QualifierKind::PureVal, true));
  assert!(!is_invariant_definition(true, QualifierKind::Val, false));
}

#[test]
fn let_binding_and_state_and_action_calls() {
  assert_eq!(decide_let_binding(QualifierKind::Val, false), LetBindingVerdict::BindVal);
  assert_eq!(decide_let_binding(QualifierKind::PureVal, true), LetBindingVerdict::BindVal);
  assert_eq!(decide_let_binding(QualifierKind::Nondet, true), LetBindingVerdict::BindNondet);
  assert_eq!(decide_let_binding(QualifierKind::Nondet, false), LetBindingVerdict::UnsupportedNondetOutsideAction);
  assert_eq!(decide_let_binding(QualifierKind::Def, true), LetBindingVerdict::UnsupportedLetOperator);

  assert_eq!(decide_var_access(TranslationMode::Read), StateArgVerdict::PassCurrentState);
  assert_eq!(decide_var_access(TranslationMode::Step), StateArgVerdict::PassCurrentState);
  assert_eq!(decide_var_access(TranslationMode::Pure), StateArgVerdict::ForbiddenReadInPure);
  assert_eq!(decide_var_access(TranslationMode::Init), StateArgVerdict::ForbiddenReadInInit);

  assert_eq!(decide_state_arg(TranslationMode::Pure, TranslationMode::Init), StateArgVerdict::NoState);
  assert_eq!(decide_state_arg(TranslationMode::Read, TranslationMode::Step), StateArgVerdict::PassCurrentState);
  assert_eq!(decide_state_arg(TranslationMode::Read, TranslationMode::Init), StateArgVerdict::ForbiddenReadInInit);
  assert_eq!(decide_state_arg(TranslationMode::Step, TranslationMode::Step), StateArgVerdict::ForbiddenActionAsExpr);

  assert_eq!(decide_action_call(TranslationMode::Step, TranslationMode::Step), ActionCallVerdict::PassCurrentAndNext);
  assert_eq!(decide_action_call(TranslationMode::Init, TranslationMode::Init), ActionCallVerdict::PassNextOnly);
  assert_eq!(decide_action_call(TranslationMode::Init, TranslationMode::Step), ActionCallVerdict::ForbiddenMixedAction);
}

#[test]
fn tuple_record_and_itf_decisions() {
  assert_eq!(decide_tuple_arity(0), TupleSupportVerdict::Unit);
  assert_eq!(decide_tuple_arity(1), TupleSupportVerdict::UnsupportedSingleton);
  assert_eq!(decide_tuple_arity(2), TupleSupportVerdict::Product);
  assert!(!is_valid_tuple_item_index(0, 2));
  assert!(is_valid_tuple_item_index(1, 2));
  assert!(is_valid_tuple_item_index(2, 2));
  assert!(!is_valid_tuple_item_index(3, 2));

  assert_eq!(decide_record_match(0), RecordMatchVerdict::Undeclared);
  assert_eq!(decide_record_match(1), RecordMatchVerdict::Unique);
  assert_eq!(decide_record_match(2), RecordMatchVerdict::Ambiguous);

  assert_eq!(decide_itf_invariant(true, true, true, false), ItfInvariantVerdict::ExpectTrue);
  assert_eq!(decide_itf_invariant(true, true, false, true), ItfInvariantVerdict::ExpectFalse);
  assert_eq!(decide_itf_invariant(true, false, true, true), ItfInvariantVerdict::MissingRecorder);
  assert_eq!(decide_itf_invariant(false, false, false, true), ItfInvariantVerdict::ExpectTrue);
  assert_eq!(decide_itf_invariant(false, false, false, false), ItfInvariantVerdict::SkipLastState);
}

#[test]
fn opcode_classification_and_lean_identifiers() {
  assert_eq!(OpcodeCategory::classify_bytes(b"iadd"), OpcodeCategory::Arithmetic);
  assert_eq!(OpcodeCategory::classify_bytes(b"idiv"), OpcodeCategory::PartialArithmetic);
  assert_eq!(OpcodeCategory::classify_bytes(b"eq"), OpcodeCategory::Comparison);
  assert_eq!(OpcodeCategory::classify_bytes(b"and"), OpcodeCategory::Logic);
  assert_eq!(OpcodeCategory::classify_bytes(b"ite"), OpcodeCategory::Conditional);
  assert_eq!(OpcodeCategory::classify_bytes(b"foldl"), OpcodeCategory::Collection);
  assert_eq!(OpcodeCategory::classify_bytes(b"matchVariant"), OpcodeCategory::MatchVariant);
  assert_eq!(OpcodeCategory::classify_bytes(b"with"), OpcodeCategory::UnsupportedRecordOp);
  assert_eq!(OpcodeCategory::classify_bytes(b"foldr"), OpcodeCategory::UnsupportedListOp);
  assert_eq!(OpcodeCategory::classify_bytes(b"variant"), OpcodeCategory::UnsupportedVariant);
  assert_eq!(OpcodeCategory::classify_bytes(b"oneOf"), OpcodeCategory::UnsupportedOneOf);
  assert_eq!(OpcodeCategory::classify_bytes(b"fold"), OpcodeCategory::UnsupportedSetFold);
  assert_eq!(OpcodeCategory::classify_bytes(b"then"), OpcodeCategory::UnsupportedActionOp);
  assert_eq!(OpcodeCategory::classify_bytes(b"myDef"), OpcodeCategory::UserDefined);

  assert!(is_plain_ascii_ident(b"foo_1"));
  assert!(!is_plain_ascii_ident(b"1foo"));
  assert!(!is_plain_ascii_ident(b""));
  assert!(is_lean_keyword(b"match"));
  assert!(is_lean_keyword(b"True"));
  assert!(!is_lean_keyword(b"foo"));
  assert!(needs_lean_quoting(b"match"));
  assert!(needs_lean_quoting(b"a-b"));
  assert!(!needs_lean_quoting(b"step_1"));

  assert!(is_generated_name(b"State"));
  assert!(is_generated_name(b"Init_exists_stmt"));
  assert!(!is_generated_name(b"init"));

  assert!(is_atomic_term(b"x"));
  assert!(is_atomic_term(b"(a + b)"));
  assert!(is_atomic_term("⟨a, b⟩".as_bytes()));
  assert!(is_atomic_term(b"\"hello world\""));
  assert!(!is_atomic_term(b""));
  assert!(!is_atomic_term(b"-x"));
  assert!(!is_atomic_term("¬p".as_bytes()));
  assert!(!is_atomic_term(b"f x"));
}
