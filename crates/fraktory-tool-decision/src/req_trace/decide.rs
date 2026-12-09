//! Pure decision functions for `req-trace` (requirement form, section coverage, tag placement/matching, and test site).

use super::{
  bytes::{ends_with_range, is_ascii_digit, is_ascii_uppercase, matches_at},
  ArtifactKind, EarsReport, EarsType, RequirementCoverageVerdict, RequirementStatus, SectionCoverageVerdict,
  SectionHandling, TagSiteInput, TagSiteVerdict, TagTargetInput, TagTargetVerdict, TestAttributesInput,
};

// 。
const FULL_STOP: &[u8] = &[0xE3, 0x80, 0x82];
// なければならない。
const SHALL_SUFFIX: &[u8] = &[
  0xE3, 0x81, 0xAA, 0xE3, 0x81, 0x91, 0xE3, 0x82, 0x8C, 0xE3, 0x81, 0xB0, 0xE3, 0x81, 0xAA, 0xE3, 0x82, 0x89, 0xE3,
  0x81, 0xAA, 0xE3, 0x81, 0x84, 0xE3, 0x80, 0x82,
];
// は、
const SYSTEM_END: &[u8] = &[0xE3, 0x81, 0xAF, 0xE3, 0x80, 0x81];
// とき、
const OPENING_EVENT: &[u8] = &[0xE3, 0x81, 0xA8, 0xE3, 0x81, 0x8D, 0xE3, 0x80, 0x81];
// の間、
const OPENING_STATE: &[u8] = &[0xE3, 0x81, 0xAE, 0xE9, 0x96, 0x93, 0xE3, 0x80, 0x81];
// を持つ場合、
const OPENING_OPTIONAL: &[u8] =
  &[0xE3, 0x82, 0x92, 0xE6, 0x8C, 0x81, 0xE3, 0x81, 0xA4, 0xE5, 0xA0, 0xB4, 0xE5, 0x90, 0x88, 0xE3, 0x80, 0x81];
// ならば、
const OPENING_UNWANTED: &[u8] = &[0xE3, 0x81, 0xAA, 0xE3, 0x82, 0x89, 0xE3, 0x81, 0xB0, 0xE3, 0x80, 0x81];

/// Validates the syntactic site and file placement of a coverage tag.
#[must_use]
pub const fn decide_tag_site(input: TagSiteInput) -> TagSiteVerdict {
  let Some(artifact) = input.artifact else {
    return TagSiteVerdict::UnknownType;
  };
  if !input.path_admitted {
    return TagSiteVerdict::Misplaced;
  }
  if !input.in_comment {
    return TagSiteVerdict::NotInComment;
  }
  if matches!(artifact, ArtifactKind::Utest) {
    if !input.on_running_test {
      return TagSiteVerdict::NotOnRunningTest;
    }
    if !input.compiled_by_test_target {
      return TagSiteVerdict::NotCompiledByTestTarget;
    }
  }
  TagSiteVerdict::Valid
}

/// Matches a site-valid coverage tag against the requirement table with deterministic defect precedence.
#[must_use]
pub const fn decide_tag_target(input: TagTargetInput) -> TagTargetVerdict {
  if !input.requirement_found {
    return TagTargetVerdict::OrphanedMissing;
  }
  if input.requirement_revision != input.tag_revision {
    return TagTargetVerdict::OrphanedRevisionMismatch;
  }
  if !input.requirement_needs_type {
    return TagTargetVerdict::Unwanted;
  }
  if matches!(input.requirement_status, RequirementStatus::Draft) {
    return TagTargetVerdict::DraftTarget;
  }
  TagTargetVerdict::Covers
}

/// Decides whether one `(requirement, artifact_type)` obligation is covered, skipped as draft, or uncovered.
#[must_use]
pub const fn decide_requirement_coverage(
  status: RequirementStatus,
  needed: bool,
  covered: bool,
) -> RequirementCoverageVerdict {
  if matches!(status, RequirementStatus::Draft) {
    return RequirementCoverageVerdict::DraftSkipped;
  }
  if needed && !covered {
    return RequirementCoverageVerdict::Uncovered;
  }
  RequirementCoverageVerdict::Covered
}

/// Decides whether a specification section row satisfies its coverage/handling rule.
#[must_use]
pub const fn decide_section_coverage(handling: SectionHandling, is_cited: bool) -> SectionCoverageVerdict {
  match handling {
    | SectionHandling::Required => {
      if is_cited {
        SectionCoverageVerdict::Ok
      } else {
        SectionCoverageVerdict::UncitedRequired
      }
    },
    | SectionHandling::Excluded => SectionCoverageVerdict::Ok,
    | SectionHandling::Pending => SectionCoverageVerdict::Pending,
  }
}

/// Whether a section TSV row's reason column satisfies the requirement for `handling`.
#[must_use]
pub const fn decide_section_row_reason_ok(handling: SectionHandling, reason_empty: bool) -> bool {
  !(handling.requires_reason() && reason_empty)
}

/// Whether a Rust test function runs unconditionally (not inside conditional compilation and without skip attributes).
#[must_use]
pub const fn is_running_test(input: TestAttributesInput) -> bool {
  !input.is_conditional_context && input.has_test_attr && !input.has_ignore && !input.has_cfg && !input.has_cfg_attr
}

/// Whether `bytes` is a valid canonical specification section identifier (section sign + dotted digits, or appendix + uppercase letter).
#[must_use]
pub const fn is_valid_section_id(bytes: &[u8]) -> bool {
  // § (0xC2 0xA7) followed by ASCII digits/dots, starting with a digit and not ending with a dot.
  if bytes.len() >= 3 && bytes[0] == 0xC2 && bytes[1] == 0xA7 {
    if !is_ascii_digit(bytes[2]) || bytes[bytes.len() - 1] == b'.' {
      return false;
    }
    let mut i = 2;
    while i < bytes.len() {
      let b = bytes[i];
      if !(is_ascii_digit(b) || b == b'.') {
        return false;
      }
      i += 1;
    }
    return true;
  }
  // 付録 (0xE4 0xBB 0x98 0xE9 0x8C 0xB2 0x20) followed by one ASCII uppercase letter.
  bytes.len() == 8
    && bytes[0] == 0xE4
    && bytes[1] == 0xBB
    && bytes[2] == 0x98
    && bytes[3] == 0xE9
    && bytes[4] == 0x8C
    && bytes[5] == 0xB2
    && bytes[6] == 0x20
    && is_ascii_uppercase(bytes[7])
}

/// Finds the end of the current prose segment (the next backtick or `limit`).
const fn next_backtick_or_end(bytes: &[u8], start: usize, limit: usize) -> usize {
  let mut i = start;
  while i < limit {
    if bytes[i] == b'`' {
      return i;
    }
    i += 1;
  }
  limit
}

/// Counts non-overlapping occurrences of Japanese full stop (0xE3 0x80 0x82) within `bytes[start..end]`.
const fn count_full_stops_in_range(bytes: &[u8], start: usize, end: usize) -> usize {
  if start >= end || end > bytes.len() {
    return 0;
  }
  let mut count = 0;
  let mut i = start;
  while i < end && end - i >= 3 {
    if bytes[i] == 0xE3 && bytes[i + 1] == 0x80 && bytes[i + 2] == 0x82 {
      count += 1;
      i += 3;
    } else {
      i += 1;
    }
  }
  count
}

/// Finds the first occurrence of `needle` completely inside `bytes[start..end]`.
const fn find_in_range(bytes: &[u8], start: usize, end: usize, needle: &[u8]) -> Option<usize> {
  if needle.is_empty() || start >= end || end > bytes.len() {
    return None;
  }
  let mut i = start;
  while i < end && end - i >= needle.len() {
    if matches_at(bytes, i, needle) {
      return Some(i);
    }
    i += 1;
  }
  None
}

/// Whether any parenthesis (`(`, `)`, or fullwidth parens 0xEF 0xBC 0x88/0x89) appears in `bytes[start..end]`.
const fn has_paren_in_range(bytes: &[u8], start: usize, end: usize) -> bool {
  let mut i = start;
  while i < end {
    let b = bytes[i];
    if b == b'(' || b == b')' {
      return true;
    }
    if end - i >= 3 && b == 0xEF && bytes[i + 1] == 0xBC && (bytes[i + 2] == 0x88 || bytes[i + 2] == 0x89) {
      return true;
    }
    i += 1;
  }
  false
}

/// Whether `needle` occurs inside any even-indexed (non-code) segment strictly before `limit`.
const fn contains_outside_code_before(bytes: &[u8], limit: usize, needle: &[u8]) -> bool {
  let mut pos = 0;
  let mut in_code = false;
  while pos < limit {
    let seg_end = next_backtick_or_end(bytes, pos, limit);
    if !in_code && find_in_range(bytes, pos, seg_end, needle).is_some() {
      return true;
    }
    if seg_end == limit {
      break;
    }
    in_code = !in_code;
    pos = seg_end + 1;
  }
  false
}

/// Finds the byte offset of the first occurrence of `needle` outside inline code spans.
const fn find_outside_code(bytes: &[u8], needle: &[u8]) -> Option<usize> {
  let mut pos = 0;
  let mut in_code = false;
  while pos < bytes.len() {
    let seg_end = next_backtick_or_end(bytes, pos, bytes.len());
    if !in_code {
      if let Some(found) = find_in_range(bytes, pos, seg_end, needle) {
        return Some(found);
      }
    }
    if seg_end == bytes.len() {
      break;
    }
    in_code = !in_code;
    pos = seg_end + 1;
  }
  None
}

/// Checks whether the text before the first topic marker outside inline code matches `ears` and no other template.
#[must_use]
pub const fn opens_as_ears(bytes: &[u8], ears: EarsType) -> bool {
  let Some(system_end) = find_outside_code(bytes, SYSTEM_END) else {
    return false;
  };
  let has_event = contains_outside_code_before(bytes, system_end, OPENING_EVENT);
  let has_state = contains_outside_code_before(bytes, system_end, OPENING_STATE);
  let has_optional = contains_outside_code_before(bytes, system_end, OPENING_OPTIONAL);
  let has_unwanted = contains_outside_code_before(bytes, system_end, OPENING_UNWANTED);
  match ears {
    | EarsType::Ubiquitous => !has_event && !has_state && !has_optional && !has_unwanted,
    | EarsType::EventDriven => has_event && !has_state && !has_optional && !has_unwanted,
    | EarsType::StateDriven => !has_event && has_state && !has_optional && !has_unwanted,
    | EarsType::Optional => !has_event && !has_state && has_optional && !has_unwanted,
    | EarsType::Unwanted => !has_event && !has_state && !has_optional && has_unwanted,
  }
}

/// Scans prose segments outside inline code spans, returning
/// `(full_stops, parenthetical, last_prose_start, ends_in_prose)`.
const fn scan_prose(bytes: &[u8]) -> (usize, bool, usize, bool) {
  let mut full_stops: usize = 0;
  let mut parenthetical = false;
  let mut pos: usize = 0;
  let mut in_code = false;
  let mut last_prose_start: usize = 0;

  while pos < bytes.len() {
    let seg_end = next_backtick_or_end(bytes, pos, bytes.len());
    if !in_code {
      full_stops = full_stops.saturating_add(count_full_stops_in_range(bytes, pos, seg_end));
      if has_paren_in_range(bytes, pos, seg_end) {
        parenthetical = true;
      }
      last_prose_start = pos;
    }
    if seg_end == bytes.len() {
      break;
    }
    in_code = !in_code;
    pos = seg_end + 1;
    if !in_code {
      last_prose_start = pos;
    }
  }
  (full_stops, parenthetical, last_prose_start, !in_code)
}

/// Checks a UTF-8 requirement statement against the EARS form rules without allocating.
#[must_use]
pub const fn check_ears_statement(bytes: &[u8], ears: Option<EarsType>) -> EarsReport {
  let (full_stops, parenthetical, last_prose_start, ends_in_prose) = scan_prose(bytes);
  let tail_full_stop = ends_with_range(bytes, last_prose_start, bytes.len(), FULL_STOP);
  let tail_shall = ends_with_range(bytes, last_prose_start, bytes.len(), SHALL_SUFFIX);
  let ends_with_full_stop = ends_in_prose && tail_full_stop;
  let ends_with_shall = ends_in_prose && tail_shall;
  let not_one_sentence = full_stops != 1 || !ends_with_full_stop;
  let not_shall = !ends_with_shall;
  let opening_mismatch = match ears {
    | Some(ears_type) => !opens_as_ears(bytes, ears_type),
    | None => false,
  };

  EarsReport { full_stops, not_one_sentence, not_shall, parenthetical, opening_mismatch }
}
