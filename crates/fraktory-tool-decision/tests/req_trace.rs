//! Unit and property tests for `fraktory_tool_decision::req_trace`.

use fraktory_tool_decision::req_trace::{
  check_ears_statement, decide_requirement_coverage, decide_section_coverage, decide_section_row_reason_ok,
  decide_tag_site, decide_tag_target, is_running_test, is_valid_section_id, opens_as_ears, ArtifactKind, EarsType,
  RequirementCoverageVerdict, RequirementIdSpan, RequirementStatus, SectionCoverageVerdict, SectionHandling,
  TagSiteInput, TagSiteVerdict, TagSpan, TagTargetInput, TagTargetVerdict, TestAttributesInput,
};
use proptest::prelude::*;

#[test]
fn artifact_kind_parsing_and_placement() {
  assert_eq!(ArtifactKind::parse_bytes(b"impl"), Some(ArtifactKind::Impl));
  assert_eq!(ArtifactKind::parse_bytes(b"utest"), Some(ArtifactKind::Utest));
  assert_eq!(ArtifactKind::parse_bytes(b"qnt"), Some(ArtifactKind::Qnt));
  assert_eq!(ArtifactKind::parse_bytes(b"lean"), Some(ArtifactKind::Lean));
  assert_eq!(ArtifactKind::parse_bytes(b"itest"), None);
  assert_eq!(ArtifactKind::parse_bytes(b""), None);

  assert!(ArtifactKind::is_syntax_valid(b"impl"));
  assert!(ArtifactKind::is_syntax_valid(b"utest2"));
  assert!(!ArtifactKind::is_syntax_valid(b"Impl"));
  assert!(!ArtifactKind::is_syntax_valid(b"1test"));
  assert!(!ArtifactKind::is_syntax_valid(b"a-b"));
  assert!(!ArtifactKind::is_syntax_valid(b""));

  assert!(ArtifactKind::Impl.admits_path(b"rs", true, false));
  assert!(!ArtifactKind::Impl.admits_path(b"rs", false, true));
  assert!(!ArtifactKind::Impl.admits_path(b"qnt", true, false));
  assert!(ArtifactKind::Utest.admits_path(b"rs", false, true));
  assert!(!ArtifactKind::Utest.admits_path(b"rs", true, false));
  assert!(ArtifactKind::Qnt.admits_path(b"qnt", false, false));
  assert!(!ArtifactKind::Qnt.admits_path(b"rs", false, false));
  assert!(ArtifactKind::Lean.admits_path(b"lean", false, false));
  assert!(!ArtifactKind::Lean.admits_path(b"qnt", false, false));
}

#[test]
fn requirement_id_and_tag_span_parsing() {
  let marker_str = ["re", "q~"].concat();
  let valid_id = format!("{marker_str}total-attempts~1");
  let id = RequirementIdSpan::parse(valid_id.as_bytes()).expect("valid id");
  assert_eq!(&valid_id.as_bytes()[id.name_start..id.name_end], b"total-attempts");
  assert_eq!(id.revision, 1);

  for bad in [
    format!("{marker_str}total-attempts"),
    format!("{marker_str}Total~1"),
    format!("{marker_str}1abc~1"),
    format!("{marker_str}a~"),
    format!("{marker_str}a~99999999999999"),
    format!("{marker_str}a~1~2"),
  ] {
    assert_eq!(RequirementIdSpan::parse(bad.as_bytes()), None, "bad={bad}");
  }

  let line_str = format!("// [impl->{marker_str}total-attempts~42] trailing");
  let line = line_str.as_bytes();
  let marker = line.windows(4).position(|w| w == marker_str.as_bytes()).expect("marker");
  let tag = TagSpan::parse(line, marker).expect("valid tag");
  assert_eq!(&line[tag.artifact_start..tag.artifact_end], b"impl");
  assert_eq!(&line[tag.name_start..tag.name_end], b"total-attempts");
  assert_eq!(tag.revision, 42);

  for broken in [
    format!("// [impl->{marker_str}total-attempts]"),
    format!("// [impl-{marker_str}total-attempts~1]"),
    format!("// [Impl->{marker_str}total-attempts~1]"),
    format!("// {marker_str}"),
  ] {
    let bytes = broken.as_bytes();
    let m = bytes.windows(4).position(|w| w == marker_str.as_bytes()).expect("marker");
    assert_eq!(TagSpan::parse(bytes, m), None, "broken={broken}");
  }
}

#[test]
fn tag_site_and_target_precedence() {
  assert_eq!(decide_tag_site(TagSiteInput::new(None, true, true, true, true)), TagSiteVerdict::UnknownType);
  assert_eq!(
    decide_tag_site(TagSiteInput::new(Some(ArtifactKind::Impl), false, false, false, false)),
    TagSiteVerdict::Misplaced
  );
  assert_eq!(
    decide_tag_site(TagSiteInput::new(Some(ArtifactKind::Impl), true, false, false, false)),
    TagSiteVerdict::NotInComment
  );
  assert_eq!(
    decide_tag_site(TagSiteInput::new(Some(ArtifactKind::Impl), true, true, false, false)),
    TagSiteVerdict::Valid
  );
  assert_eq!(
    decide_tag_site(TagSiteInput::new(Some(ArtifactKind::Utest), true, true, false, false)),
    TagSiteVerdict::NotOnRunningTest
  );
  assert_eq!(
    decide_tag_site(TagSiteInput::new(Some(ArtifactKind::Utest), true, true, true, false)),
    TagSiteVerdict::NotCompiledByTestTarget
  );
  assert_eq!(
    decide_tag_site(TagSiteInput::new(Some(ArtifactKind::Utest), true, true, true, true)),
    TagSiteVerdict::Valid
  );

  // Target precedence: OrphanedMissing > OrphanedRevisionMismatch > Unwanted > DraftTarget > Covers.
  assert_eq!(
    decide_tag_target(TagTargetInput::new(false, 1, 2, false, RequirementStatus::Draft)),
    TagTargetVerdict::OrphanedMissing
  );
  assert_eq!(
    decide_tag_target(TagTargetInput::new(true, 1, 2, false, RequirementStatus::Draft)),
    TagTargetVerdict::OrphanedRevisionMismatch
  );
  assert_eq!(
    decide_tag_target(TagTargetInput::new(true, 1, 1, false, RequirementStatus::Draft)),
    TagTargetVerdict::Unwanted
  );
  assert_eq!(
    decide_tag_target(TagTargetInput::new(true, 1, 1, true, RequirementStatus::Draft)),
    TagTargetVerdict::DraftTarget
  );
  assert_eq!(
    decide_tag_target(TagTargetInput::new(true, 1, 1, true, RequirementStatus::Approved)),
    TagTargetVerdict::Covers
  );
}

#[test]
fn coverage_section_and_test_attributes_decisions() {
  assert_eq!(
    decide_requirement_coverage(RequirementStatus::Draft, true, false),
    RequirementCoverageVerdict::DraftSkipped
  );
  assert_eq!(
    decide_requirement_coverage(RequirementStatus::Approved, true, false),
    RequirementCoverageVerdict::Uncovered
  );
  assert_eq!(decide_requirement_coverage(RequirementStatus::Approved, true, true), RequirementCoverageVerdict::Covered);
  assert_eq!(
    decide_requirement_coverage(RequirementStatus::Approved, false, false),
    RequirementCoverageVerdict::Covered
  );

  assert_eq!(SectionHandling::parse_bytes("要求".as_bytes()), Some(SectionHandling::Required));
  assert_eq!(SectionHandling::parse_bytes("対象外".as_bytes()), Some(SectionHandling::Excluded));
  assert_eq!(SectionHandling::parse_bytes("未着手".as_bytes()), Some(SectionHandling::Pending));
  assert_eq!(SectionHandling::parse_bytes("あとで".as_bytes()), None);

  assert!(decide_section_row_reason_ok(SectionHandling::Required, true));
  assert!(!decide_section_row_reason_ok(SectionHandling::Excluded, true));
  assert!(decide_section_row_reason_ok(SectionHandling::Excluded, false));
  assert!(!decide_section_row_reason_ok(SectionHandling::Pending, true));
  assert!(decide_section_row_reason_ok(SectionHandling::Pending, false));

  assert_eq!(decide_section_coverage(SectionHandling::Required, true), SectionCoverageVerdict::Ok);
  assert_eq!(decide_section_coverage(SectionHandling::Required, false), SectionCoverageVerdict::UncitedRequired);
  assert_eq!(decide_section_coverage(SectionHandling::Excluded, false), SectionCoverageVerdict::Ok);
  assert_eq!(decide_section_coverage(SectionHandling::Pending, true), SectionCoverageVerdict::Pending);

  assert!(is_running_test(TestAttributesInput::new(false, true, false, false, false)));
  assert!(!is_running_test(TestAttributesInput::new(true, true, false, false, false)));
  assert!(!is_running_test(TestAttributesInput::new(false, false, false, false, false)));
  assert!(!is_running_test(TestAttributesInput::new(false, true, true, false, false)));
  assert!(!is_running_test(TestAttributesInput::new(false, true, false, true, false)));
  assert!(!is_running_test(TestAttributesInput::new(false, true, false, false, true)));

  assert!(is_valid_section_id("§2.6".as_bytes()));
  assert!(is_valid_section_id("§2".as_bytes()));
  assert!(is_valid_section_id("付録 C".as_bytes()));
  assert!(!is_valid_section_id("2.6".as_bytes()));
  assert!(!is_valid_section_id("§2.".as_bytes()));
  assert!(!is_valid_section_id("§".as_bytes()));
  assert!(!is_valid_section_id("付録 c".as_bytes()));
  assert!(!is_valid_section_id("付録 CD".as_bytes()));
}

#[test]
fn ears_templates_and_form_checks() {
  for (name, expected, statement) in [
    ("常時", EarsType::Ubiquitous, "Fraktory は、値を返さなければならない。"),
    ("事象", EarsType::EventDriven, "キーが `a`、`b` のどれでもないとき、Fraktory は、空を返さなければならない。"),
    ("状態", EarsType::StateDriven, "読み込みの間、Fraktory は、待たなければならない。"),
    ("任意の機能", EarsType::Optional, "フックを持つ場合、Fraktory は、フックを呼ばなければならない。"),
    ("望まない振る舞い", EarsType::Unwanted, "値が壊れているならば、Fraktory は、拒否しなければならない。"),
    ("常時", EarsType::Ubiquitous, "Fraktory は、`f(x)。` を返さなければならない。"),
  ] {
    assert_eq!(EarsType::parse_bytes(name.as_bytes()), Some(expected));
    assert!(opens_as_ears(statement.as_bytes(), expected));
    let report = check_ears_statement(statement.as_bytes(), Some(expected));
    assert!(report.is_valid(), "{name}: {statement}: {report:?}");
  }
}

/// Reference string-allocating implementation matching the legacy `tools/req-trace/src/ears.rs`.
fn ref_without_inline_code(text: &str) -> String {
  text.split('`').enumerate().map(|(index, part)| if index % 2 == 0 { part } else { "X" }).collect()
}

fn ref_opens_as(prose: &str, ears: EarsType) -> bool {
  let Some(system_end) = prose.find("は、") else {
    return false;
  };
  let head = &prose[..system_end];
  [
    (EarsType::EventDriven, "とき、"),
    (EarsType::StateDriven, "の間、"),
    (EarsType::Optional, "を持つ場合、"),
    (EarsType::Unwanted, "ならば、"),
  ]
  .into_iter()
  .all(|(other, words)| head.contains(words) == (other == ears))
}

fn ears_fragment() -> impl Strategy<Value = &'static str> {
  prop_oneof![
    Just("`"),
    Just("。"),
    Just("なければならない。"),
    Just("は、"),
    Just("とき、"),
    Just("の間、"),
    Just("を持つ場合、"),
    Just("ならば、"),
    Just("（"),
    Just("）"),
    Just("("),
    Just(")"),
    Just("Fraktory "),
    Just("値"),
    Just("a"),
  ]
}

fn any_ears_type() -> impl Strategy<Value = Option<EarsType>> {
  prop_oneof![
    Just(None),
    Just(Some(EarsType::Ubiquitous)),
    Just(Some(EarsType::EventDriven)),
    Just(Some(EarsType::StateDriven)),
    Just(Some(EarsType::Optional)),
    Just(Some(EarsType::Unwanted)),
  ]
}

proptest! {
  #[test]
  fn check_ears_statement_matches_reference_implementation(
    parts in prop::collection::vec(ears_fragment(), 0..16),
    ears in any_ears_type(),
  ) {
    let statement: String = parts.concat();
    let got = check_ears_statement(statement.as_bytes(), ears);

    let prose = ref_without_inline_code(&statement);
    let expected_full_stops = prose.matches('。').count();
    let expected_not_one_sentence = expected_full_stops != 1 || !prose.ends_with('。');
    let expected_not_shall = !prose.ends_with("なければならない。");
    let expected_parenthetical = prose.contains(['（', '）', '(', ')']);
    let expected_opening_mismatch = ears.is_some_and(|e| !ref_opens_as(&prose, e));

    prop_assert_eq!(got.full_stops, expected_full_stops, "statement={:?}", statement);
    prop_assert_eq!(got.not_one_sentence, expected_not_one_sentence, "statement={:?}", statement);
    prop_assert_eq!(got.not_shall, expected_not_shall, "statement={:?}", statement);
    prop_assert_eq!(got.parenthetical, expected_parenthetical, "statement={:?}", statement);
    prop_assert_eq!(got.opening_mismatch, expected_opening_mismatch, "statement={:?}", statement);
  }

  #[test]
  fn parsers_never_panic_on_arbitrary_bytes(bytes in prop::collection::vec(any::<u8>(), 0..64), marker in 0usize..64) {
    let _ = ArtifactKind::parse_bytes(&bytes);
    let _ = ArtifactKind::is_syntax_valid(&bytes);
    let _ = RequirementStatus::is_draft_value(&bytes);
    let _ = RequirementIdSpan::parse(&bytes);
    let _ = TagSpan::parse(&bytes, marker);
    let _ = EarsType::parse_bytes(&bytes);
    let _ = SectionHandling::parse_bytes(&bytes);
    let _ = is_valid_section_id(&bytes);
    let _ = check_ears_statement(&bytes, Some(EarsType::EventDriven));
  }
}
