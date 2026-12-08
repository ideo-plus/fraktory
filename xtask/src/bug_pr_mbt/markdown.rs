//! Markdown parsing and shift-left section validation helpers for `cargo xtask bug-pr-mbt`.

use std::collections::{BTreeMap, BTreeSet};

use fraktory_tool_decision::workflow::bug_pr_mbt::{
  decide_shift_left, next_closing_issue_ref, ShiftLeftInput, ShiftLeftStage, ShiftLeftVerdict,
};

pub(super) const SHIFT_LEFT_HEADING: &str = "未然に防げなかった理由（シフトレフト）";

pub(super) struct ParsedShiftLeft {
  pub(super) has_heading: bool,
  pub(super) stages: BTreeMap<u64, Vec<String>>,
  pub(super) checks: BTreeMap<u64, Vec<String>>,
  pub(super) reasons: BTreeMap<u64, Vec<String>>,
}

pub(super) fn extract_closing_issue_refs(text: &str, repo: &str) -> BTreeSet<u64> {
  let bytes = text.as_bytes();
  let repo_bytes = repo.as_bytes();
  let mut refs = BTreeSet::new();
  let mut start = 0usize;
  while let Some(found) = next_closing_issue_ref(bytes, repo_bytes, start) {
    refs.insert(found.issue_number);
    start = found.next_pos;
  }
  refs
}

fn match_opening_fence(line: &str) -> Option<(char, usize)> {
  let trimmed_start = line.trim_start_matches(' ');
  if line.len() - trimmed_start.len() > 3 {
    return None;
  }
  let first = trimmed_start.chars().next()?;
  if first != '`' && first != '~' {
    return None;
  }
  let count = trimmed_start.chars().take_while(|&c| c == first).count();
  let rest = &trimmed_start[count..];
  if count >= 3 && (first != '`' || !rest.contains('`')) {
    Some((first, count))
  } else {
    None
  }
}

fn is_closing_fence_line(line: &str, fence_ch: char, fence_len: usize) -> bool {
  let trimmed_start = line.trim_start_matches(' ');
  if line.len() - trimmed_start.len() > 3 {
    return false;
  }
  let count = trimmed_start.chars().take_while(|&c| c == fence_ch).count();
  let rest = &trimmed_start[count..];
  count >= fence_len && rest.chars().all(|c| c == ' ' || c == '\t' || c == '\r')
}

/// Finds the end byte offset (exclusive) of an inline backtick code span starting at `bytes[start] == b'`'`,
/// returning `None` if no matching run of the exact same backtick length exists on the rest of the line.
fn inline_code_span_end(line: &str, start: usize) -> Option<usize> {
  let bytes = line.as_bytes();
  let mut open_len = 0usize;
  let mut i = start;
  while i < bytes.len() && bytes[i] == b'`' {
    open_len += 1;
    i += 1;
  }
  while i < bytes.len() {
    if bytes[i] == b'`' {
      let mut close_len = 0usize;
      while i < bytes.len() && bytes[i] == b'`' {
        close_len += 1;
        i += 1;
      }
      if close_len == open_len {
        return Some(i);
      }
    } else {
      i += 1;
    }
  }
  None
}

/// Strips fenced code blocks and HTML comments in a single pass, matching `issue_ref.rs`:
/// fenced code blocks are detected first at line start and skipped verbatim, and inline backtick code spans
/// are preserved verbatim before HTML comment scanning so an unclosed `<!--` inside a code block or inline
/// code span never hides subsequent Markdown sections.
fn strip_html_comments_and_fences(body: &str) -> Vec<String> {
  let mut lines = Vec::new();
  let mut fence: Option<(char, usize)> = None;
  let mut in_comment = false;

  for raw_line in body.lines() {
    if let Some((fch, flen)) = fence {
      if is_closing_fence_line(raw_line, fch, flen) {
        fence = None;
      }
      continue;
    }
    if !in_comment {
      if let Some(opened) = match_opening_fence(raw_line) {
        fence = Some(opened);
        continue;
      }
    }

    let mut out = String::with_capacity(raw_line.len());
    let mut pos = 0usize;
    let bytes = raw_line.as_bytes();
    while pos < bytes.len() {
      if in_comment {
        if let Some(rel_end) = raw_line[pos..].find("-->") {
          pos += rel_end + 3;
          in_comment = false;
        } else {
          break;
        }
      } else if bytes[pos] == b'\\' && bytes.get(pos + 1).is_some_and(u8::is_ascii_punctuation) {
        out.push_str(&raw_line[pos..pos + 2]);
        pos += 2;
      } else if bytes[pos] == b'`' {
        if let Some(span_end) = inline_code_span_end(raw_line, pos) {
          out.push_str(&raw_line[pos..span_end]);
          pos = span_end;
        } else {
          let tick_start = pos;
          while pos < bytes.len() && bytes[pos] == b'`' {
            pos += 1;
          }
          out.push_str(&raw_line[tick_start..pos]);
        }
      } else if raw_line[pos..].starts_with("<!--") {
        pos += 4;
        in_comment = true;
      } else {
        let ch = raw_line[pos..].chars().next().unwrap_or('\0');
        out.push(ch);
        pos += ch.len_utf8();
      }
    }
    if !out.is_empty() || !in_comment {
      lines.push(out);
    }
  }
  lines
}

pub(super) fn body_has_mbt_or_shift_left_declaration(body: &str) -> bool {
  for line in strip_html_comments_and_fences(body) {
    let trimmed = strip_list_marker(&line);
    if heading_text(&line) == Some(SHIFT_LEFT_HEADING) {
      return true;
    }
    if trimmed.starts_with("MBT #") || trimmed.starts_with("MBT 対象外") {
      return true;
    }
  }
  false
}

fn heading_level_and_text(line: &str) -> Option<(usize, &str)> {
  let trimmed_start = line.trim_start_matches(' ');
  if line.len() - trimmed_start.len() > 3 {
    return None;
  }
  let hashes = trimmed_start.bytes().take_while(|&b| b == b'#').count();
  if hashes == 0 || hashes > 6 {
    return None;
  }
  let rest = &trimmed_start[hashes..];
  if !rest.starts_with(' ') && !rest.starts_with('\t') {
    return None;
  }
  let text = rest.trim().trim_end_matches('#').trim();
  Some((hashes, text))
}

fn heading_text(line: &str) -> Option<&str> {
  heading_level_and_text(line).map(|(_, text)| text)
}

fn strip_list_marker(line: &str) -> &str {
  let trimmed = line.trim_start_matches(' ');
  if let Some(rest) =
    trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")).or_else(|| trimmed.strip_prefix("+ "))
  {
    return rest.trim_start();
  }
  let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
  if digits > 0 && trimmed[digits..].starts_with(". ") {
    return trimmed[digits + 2..].trim_start();
  }
  trimmed
}

fn parse_entry_line(line: &str) -> Option<(&'static str, u64, String)> {
  let stripped = strip_list_marker(line);
  let (kind, rest) = if let Some(r) = stripped.strip_prefix("段") {
    ("段", r)
  } else if let Some(r) = stripped.strip_prefix("足す検査") {
    ("足す検査", r)
  } else {
    let r = stripped.strip_prefix("足さない理由")?;
    ("足さない理由", r)
  };
  let rest = rest.trim_start();
  let rest = rest.strip_prefix('#')?;
  let digit_len = rest.bytes().take_while(u8::is_ascii_digit).count();
  if digit_len == 0 {
    return None;
  }
  let issue: u64 = rest[..digit_len].parse().ok()?;
  let after_num = &rest[digit_len..];
  let after_num = after_num.trim_start();
  let value =
    after_num.strip_prefix(':').or_else(|| after_num.strip_prefix('：')).unwrap_or(after_num).trim().to_owned();
  Some((kind, issue, value))
}

pub(super) fn parse_shift_left_section(body: &str) -> ParsedShiftLeft {
  let mut has_heading = false;
  let mut section_level: Option<usize> = None;
  let mut stages: BTreeMap<u64, Vec<String>> = BTreeMap::new();
  let mut checks: BTreeMap<u64, Vec<String>> = BTreeMap::new();
  let mut reasons: BTreeMap<u64, Vec<String>> = BTreeMap::new();

  for line in strip_html_comments_and_fences(body) {
    if let Some((level, text)) = heading_level_and_text(&line) {
      if let Some(active) = section_level {
        if level <= active {
          break;
        }
      } else if text == SHIFT_LEFT_HEADING {
        has_heading = true;
        section_level = Some(level);
        continue;
      }
    }
    if section_level.is_some() {
      if let Some((kind, issue, value)) = parse_entry_line(&line) {
        match kind {
          | "段" => stages.entry(issue).or_default().push(value),
          | "足す検査" => checks.entry(issue).or_default().push(value),
          | "足さない理由" => reasons.entry(issue).or_default().push(value),
          | _ => {},
        }
      }
    }
  }

  ParsedShiftLeft { has_heading, stages, checks, reasons }
}

fn is_nothing_text(text: &str) -> bool {
  let trimmed =
    text.trim().trim_matches(|c| matches!(c, '（' | '）' | '(' | ')' | '「' | '」' | '。' | '.' | ' ' | '\t'));
  if trimmed.is_empty() {
    return true;
  }
  let stripped = trimmed.strip_prefix("特に").unwrap_or(trimmed);
  if matches!(stripped, "なし" | "無し" | "ない") {
    return true;
  }
  let lower = stripped.to_ascii_lowercase();
  matches!(lower.as_str(), "n/a" | "na" | "none") || stripped.chars().all(|c| c == '-')
}

/// Extracts CommonMark inline code spans matching exact opening/closing backtick run lengths
/// (supporting single backticks `` `path` `` as well as multi-backtick spans like `` ``path`` ``).
fn extract_backtick_spans(text: &str) -> Vec<String> {
  let bytes = text.as_bytes();
  let mut spans = Vec::new();
  let mut i = 0usize;
  while i < bytes.len() {
    if bytes[i] == b'\\' && bytes.get(i + 1).is_some_and(u8::is_ascii_punctuation) {
      i += 2;
      continue;
    }
    if bytes[i] != b'`' {
      i += 1;
      continue;
    }
    let mut open_len = 0usize;
    while i < bytes.len() && bytes[i] == b'`' {
      open_len += 1;
      i += 1;
    }
    let content_start = i;
    let mut scan = i;
    let mut matched_end: Option<(usize, usize)> = None;
    while scan < bytes.len() {
      if bytes[scan] == b'`' {
        let close_start = scan;
        let mut close_len = 0usize;
        while scan < bytes.len() && bytes[scan] == b'`' {
          close_len += 1;
          scan += 1;
        }
        if close_len == open_len {
          matched_end = Some((close_start, scan));
          break;
        }
      } else {
        scan += 1;
      }
    }
    if let Some((close_start, after_close)) = matched_end {
      let trimmed = text[content_start..close_start].trim();
      if !trimmed.is_empty() {
        spans.push(trimmed.to_owned());
      }
      i = after_close;
    }
  }
  spans
}

fn extract_other_issue_refs(text: &str, own_issue: u64) -> Vec<u64> {
  let bytes = text.as_bytes();
  let mut found = BTreeSet::new();
  let mut i = 0usize;
  while i < bytes.len() {
    if bytes[i] == b'#' {
      let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_' || bytes[i - 1] == b'/');
      if prev_ok {
        let mut j = i + 1;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
          j += 1;
        }
        if j > i + 1 && (j == bytes.len() || !(bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_')) {
          if let Ok(num) = text[i + 1..j].parse::<u64>() {
            if num > 0 && num != own_issue {
              found.insert(num);
            }
          }
        }
        i = j;
        continue;
      }
    }
    i += 1;
  }
  found.into_iter().collect()
}

fn check_entry_has_evidence(issue: u64, text: &str, changed_files: &BTreeSet<String>) -> bool {
  if is_nothing_text(text) {
    return false;
  }
  if !extract_other_issue_refs(text, issue).is_empty() {
    return true;
  }
  extract_backtick_spans(text).iter().any(|span| changed_files.contains(span))
}

pub(super) fn evaluate_issue_shift_left(
  issue: u64,
  parsed: &ParsedShiftLeft,
  changed_files: &BTreeSet<String>,
) -> (ShiftLeftVerdict, String) {
  let stages = parsed.stages.get(&issue).map(Vec::as_slice).unwrap_or(&[]);
  let checks = parsed.checks.get(&issue).map(Vec::as_slice).unwrap_or(&[]);
  let reasons = parsed.reasons.get(&issue).map(Vec::as_slice).unwrap_or(&[]);

  let stage_count = u32::try_from(stages.len()).unwrap_or(u32::MAX);
  let stage_valid = !stages.is_empty() && stages.iter().all(|s| ShiftLeftStage::parse(s.trim().as_bytes()).is_some());
  let has_check_entry = !checks.is_empty();
  let check_has_evidence = has_check_entry && checks.iter().all(|c| check_entry_has_evidence(issue, c, changed_files));
  let has_reason_entry = !reasons.is_empty();
  let reason_valid = has_reason_entry && reasons.iter().all(|r| !is_nothing_text(r));

  let verdict = decide_shift_left(ShiftLeftInput::new(
    parsed.has_heading,
    stage_count,
    stage_valid,
    has_check_entry,
    check_has_evidence,
    has_reason_entry,
    reason_valid,
  ));

  let detail = match verdict {
    | ShiftLeftVerdict::PassWithCheck => format!("段: {} / 足す検査あり", stages.join("・")),
    | ShiftLeftVerdict::PassWithReason => format!("段: {} / 足さない理由あり（人手確認対象）", stages.join("・")),
    | ShiftLeftVerdict::FailMissingHeading => format!("見出し `{SHIFT_LEFT_HEADING}` がありません"),
    | ShiftLeftVerdict::FailMissingStage => format!("`段 #{issue}:` がありません"),
    | ShiftLeftVerdict::FailDuplicateStage => format!("`段 #{issue}:` が複数行あります（1 つだけ記載してください）"),
    | ShiftLeftVerdict::FailInvalidStage => {
      format!(
        "段 `{}` は許可された 7 段階（設計・Spec・Quint・静的検査・試験の強さ・レビュー・CI・運用）外です",
        stages.join("・")
      )
    },
    | ShiftLeftVerdict::FailConflictingCheckAndReason => {
      "`足す検査` と `足さない理由` の両方が記載されています".to_owned()
    },
    | ShiftLeftVerdict::FailMissingCheckAndReason => {
      format!("`足す検査 #{issue}:` も `足さない理由 #{issue}:` もありません")
    },
    | ShiftLeftVerdict::FailInvalidCheckEvidence => {
      format!(
        "`足す検査 #{issue}:` にこの PR の差分ファイルパス（バッククォート囲み）または別 issue 番号（#{issue} 以外）がありません"
      )
    },
    | ShiftLeftVerdict::FailInvalidReason => format!("`足さない理由 #{issue}:` が空または「なし」のみです"),
  };

  (verdict, detail)
}
