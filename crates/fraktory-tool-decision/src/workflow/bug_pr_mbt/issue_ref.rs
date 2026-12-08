//! Pure `#![no_std]` closing issue reference extractor for PR bodies and titles.
//!
//! Recognises GitHub closing keywords (`close`, `closes`, `closed`, `fix`, `fixes`, `fixed`, `resolve`, `resolves`,
//! `resolved`) followed by same-repository `#N`, `owner/repo#N`, or `https://github.com/owner/repo/issues/N`
//! references, while ignoring fenced code blocks, inline backtick code spans, HTML comments, and other-repository URLs.

use super::IssueRefMatch;

const KW_RESOLVES: &[u8] = b"resolves";
const KW_RESOLVED: &[u8] = b"resolved";
const KW_RESOLVE: &[u8] = b"resolve";
const KW_CLOSES: &[u8] = b"closes";
const KW_CLOSED: &[u8] = b"closed";
const KW_CLOSE: &[u8] = b"close";
const KW_FIXES: &[u8] = b"fixes";
const KW_FIXED: &[u8] = b"fixed";
const KW_FIX: &[u8] = b"fix";
const HTTPS_GITHUB: &[u8] = b"https://github.com/";
const HTTP_GITHUB: &[u8] = b"http://github.com/";
const ISSUES_SEGMENT: &[u8] = b"/issues/";

const fn ascii_lower(b: u8) -> u8 {
  if b >= b'A' && b <= b'Z' {
    b + 32
  } else {
    b
  }
}

const fn is_ascii_digit(b: u8) -> bool {
  b >= b'0' && b <= b'9'
}

const fn is_word_byte(b: u8) -> bool {
  (b >= b'a' && b <= b'z') || (b >= b'A' && b <= b'Z') || is_ascii_digit(b) || b == b'_'
}

const fn starts_with_ignore_ascii_case(bytes: &[u8], pos: usize, pattern: &[u8]) -> bool {
  if pos + pattern.len() > bytes.len() {
    return false;
  }
  let mut i = 0;
  while i < pattern.len() {
    if ascii_lower(bytes[pos + i]) != ascii_lower(pattern[i]) {
      return false;
    }
    i += 1;
  }
  true
}

const fn is_html_comment_open(bytes: &[u8], pos: usize) -> bool {
  pos + 4 <= bytes.len()
    && bytes[pos] == b'<'
    && bytes[pos + 1] == b'!'
    && bytes[pos + 2] == b'-'
    && bytes[pos + 3] == b'-'
}

const fn is_html_comment_close(bytes: &[u8], pos: usize) -> bool {
  pos + 3 <= bytes.len() && bytes[pos] == b'-' && bytes[pos + 1] == b'-' && bytes[pos + 2] == b'>'
}

const fn skip_html_comment(bytes: &[u8], start: usize) -> usize {
  let mut i = start + 4;
  while i + 3 <= bytes.len() {
    if is_html_comment_close(bytes, i) {
      return i + 3;
    }
    i += 1;
  }
  bytes.len()
}

const fn line_end(bytes: &[u8], start: usize) -> usize {
  let mut i = start;
  while i < bytes.len() && bytes[i] != b'\n' {
    i += 1;
  }
  i
}

const fn skip_quote_prefixes(bytes: &[u8], line_start: usize, end: usize) -> (usize, usize) {
  let mut i = line_start;
  let mut depth = 0usize;
  loop {
    let mut scan = i;
    let mut spaces = 0usize;
    while scan < end && bytes[scan] == b' ' && spaces < 3 {
      scan += 1;
      spaces += 1;
    }
    if scan < end && bytes[scan] == b'>' {
      scan += 1;
      if scan < end && bytes[scan] == b' ' {
        scan += 1;
      }
      i = scan;
      depth += 1;
    } else {
      return (i, depth);
    }
  }
}

/// Checks whether a line starting at `line_start` opens a CommonMark fenced code block
/// (including inside block quotes such as `> ``` ` or `> ~~~`).
/// Returns `(fence_char, fence_len, quote_depth)` when it does.
const fn opening_fence(bytes: &[u8], line_start: usize) -> Option<(u8, usize, usize)> {
  let end = line_end(bytes, line_start);
  let (mut i, quote_depth) = skip_quote_prefixes(bytes, line_start, end);
  let mut spaces = 0usize;
  while i < end && bytes[i] == b' ' && spaces < 3 {
    i += 1;
    spaces += 1;
  }
  if i >= end {
    return None;
  }
  let ch = bytes[i];
  if ch != b'`' && ch != b'~' {
    return None;
  }
  let mut count = 0usize;
  while i < end && bytes[i] == ch {
    i += 1;
    count += 1;
  }
  if count < 3 {
    return None;
  }
  // CommonMark: backtick info strings cannot contain backticks.
  if ch == b'`' {
    let mut rest = i;
    while rest < end {
      if bytes[rest] == b'`' {
        return None;
      }
      rest += 1;
    }
  }
  Some((ch, count, quote_depth))
}

/// Checks whether a line starting at `line_start` closes a fenced code block of `(fence_ch, min_len, quote_depth)`.
const fn is_closing_fence(bytes: &[u8], line_start: usize, fence_ch: u8, min_len: usize, quote_depth: usize) -> bool {
  let end = line_end(bytes, line_start);
  let (mut i, line_depth) = skip_quote_prefixes(bytes, line_start, end);
  if line_depth != quote_depth {
    return false;
  }
  let mut spaces = 0usize;
  while i < end && bytes[i] == b' ' && spaces < 3 {
    i += 1;
    spaces += 1;
  }
  let mut count = 0usize;
  while i < end && bytes[i] == fence_ch {
    i += 1;
    count += 1;
  }
  if count < min_len {
    return false;
  }
  while i < end {
    let b = bytes[i];
    if b != b' ' && b != b'\t' && b != b'\r' {
      return false;
    }
    i += 1;
  }
  true
}

/// Skips an entire fenced code block starting at `line_start`, returning the byte offset after the closing line.
const fn skip_fenced_block(
  bytes: &[u8],
  line_start: usize,
  fence_ch: u8,
  fence_len: usize,
  quote_depth: usize,
) -> usize {
  let mut pos = line_end(bytes, line_start);
  if pos < bytes.len() {
    pos += 1;
  }
  while pos < bytes.len() {
    let next_eol = line_end(bytes, pos);
    let after_line = if next_eol < bytes.len() { next_eol + 1 } else { next_eol };
    let (_, line_depth) = skip_quote_prefixes(bytes, pos, next_eol);
    if line_depth < quote_depth {
      return pos;
    }
    if is_closing_fence(bytes, pos, fence_ch, fence_len, quote_depth) {
      return after_line;
    }
    pos = after_line;
  }
  bytes.len()
}

/// Skips an inline backtick code span starting at `start` (where `bytes[start] == b'`'`).
/// Matches only within the same paragraph (stops at a blank line so a stray backtick cannot span across blocks).
/// If a matching run of the exact same number of backticks exists, returns the offset immediately after it;
/// otherwise returns the offset immediately after the opening run.
const fn skip_inline_code_span(bytes: &[u8], start: usize) -> usize {
  let mut tick_count = 0usize;
  let mut i = start;
  while i < bytes.len() && bytes[i] == b'`' {
    tick_count += 1;
    i += 1;
  }
  let after_open = i;
  while i < bytes.len() {
    if bytes[i] == b'\n' {
      let mut next = i + 1;
      while next < bytes.len() && (bytes[next] == b' ' || bytes[next] == b'\t' || bytes[next] == b'\r') {
        next += 1;
      }
      if next < bytes.len() && bytes[next] == b'\n' {
        return after_open;
      }
      if next < bytes.len() && opening_fence(bytes, i + 1).is_some() {
        return after_open;
      }
      i += 1;
    } else if bytes[i] == b'`' {
      let mut close_count = 0usize;
      while i < bytes.len() && bytes[i] == b'`' {
        close_count += 1;
        i += 1;
      }
      if close_count == tick_count {
        return i;
      }
    } else {
      i += 1;
    }
  }
  after_open
}

const fn parse_u64_digits(bytes: &[u8], start: usize) -> Option<(u64, usize)> {
  let mut i = start;
  let mut value = 0u64;
  let mut digits = 0usize;
  while i < bytes.len() && is_ascii_digit(bytes[i]) {
    let d = (bytes[i] - b'0') as u64;
    if value > (u64::MAX - d) / 10 {
      return None;
    }
    value = value * 10 + d;
    digits += 1;
    i += 1;
  }
  if digits == 0 || value == 0 {
    return None;
  }
  if i < bytes.len() && is_word_byte(bytes[i]) {
    return None;
  }
  Some((value, i))
}

const fn match_one_keyword(bytes: &[u8], pos: usize, kw: &[u8]) -> Option<usize> {
  if !starts_with_ignore_ascii_case(bytes, pos, kw) {
    return None;
  }
  let after = pos + kw.len();
  if after < bytes.len() && is_word_byte(bytes[after]) {
    return None;
  }
  Some(after)
}

const fn match_keyword(bytes: &[u8], pos: usize) -> Option<usize> {
  if pos > 0 && is_word_byte(bytes[pos - 1]) {
    return None;
  }
  if let Some(after) = match_one_keyword(bytes, pos, KW_RESOLVES) {
    return Some(after);
  }
  if let Some(after) = match_one_keyword(bytes, pos, KW_RESOLVED) {
    return Some(after);
  }
  if let Some(after) = match_one_keyword(bytes, pos, KW_RESOLVE) {
    return Some(after);
  }
  if let Some(after) = match_one_keyword(bytes, pos, KW_CLOSES) {
    return Some(after);
  }
  if let Some(after) = match_one_keyword(bytes, pos, KW_CLOSED) {
    return Some(after);
  }
  if let Some(after) = match_one_keyword(bytes, pos, KW_CLOSE) {
    return Some(after);
  }
  if let Some(after) = match_one_keyword(bytes, pos, KW_FIXES) {
    return Some(after);
  }
  if let Some(after) = match_one_keyword(bytes, pos, KW_FIXED) {
    return Some(after);
  }
  match_one_keyword(bytes, pos, KW_FIX)
}

const fn match_url_prefix(bytes: &[u8], cur: usize) -> usize {
  if starts_with_ignore_ascii_case(bytes, cur, HTTPS_GITHUB) {
    return 19;
  }
  if starts_with_ignore_ascii_case(bytes, cur, HTTP_GITHUB) {
    return 18;
  }
  0
}

const fn parse_closing_ref_at(bytes: &[u8], pos: usize, repo: &[u8]) -> Option<IssueRefMatch> {
  let Some(mut cur) = match_keyword(bytes, pos) else {
    return None;
  };
  let mut saw_separator = false;
  if cur < bytes.len() && bytes[cur] == b':' {
    saw_separator = true;
    cur += 1;
  }
  while cur < bytes.len() && (bytes[cur] == b' ' || bytes[cur] == b'\t') {
    saw_separator = true;
    cur += 1;
  }
  if !saw_separator || cur >= bytes.len() {
    return None;
  }

  // Form 1: `#<digits>`
  if bytes[cur] == b'#' {
    let Some((issue_number, next_pos)) = parse_u64_digits(bytes, cur + 1) else {
      return None;
    };
    return Some(IssueRefMatch::new(issue_number, next_pos));
  }

  // Form 2: `https://github.com/<owner>/<repo>/issues/<digits>` (or `http://`)
  let url_prefix_len = match_url_prefix(bytes, cur);
  if url_prefix_len > 0 {
    if repo.is_empty() {
      return None;
    }
    let repo_pos = cur + url_prefix_len;
    if !starts_with_ignore_ascii_case(bytes, repo_pos, repo) {
      return None;
    }
    let issues_pos = repo_pos + repo.len();
    if !starts_with_ignore_ascii_case(bytes, issues_pos, ISSUES_SEGMENT) {
      return None;
    }
    let digits_pos = issues_pos + 8;
    let Some((issue_number, next_pos)) = parse_u64_digits(bytes, digits_pos) else {
      return None;
    };
    return Some(IssueRefMatch::new(issue_number, next_pos));
  }

  // Form 3: `<owner>/<repo>#<digits>`
  if !repo.is_empty() && starts_with_ignore_ascii_case(bytes, cur, repo) {
    let hash_pos = cur + repo.len();
    if hash_pos < bytes.len() && bytes[hash_pos] == b'#' {
      let Some((issue_number, next_pos)) = parse_u64_digits(bytes, hash_pos + 1) else {
        return None;
      };
      return Some(IssueRefMatch::new(issue_number, next_pos));
    }
  }

  None
}

/// Finds the next same-repository closing issue reference in `body` whose starting byte offset is at least `start`.
///
/// Ignores matches inside CommonMark fenced code blocks (` ``` ` / `~~~`), inline backtick code spans (`` `...` ``),
/// HTML comments (`<!-- ... -->`), and references targeting a repository other than `repo`.
#[must_use]
pub const fn next_closing_issue_ref(body: &[u8], repo: &[u8], start: usize) -> Option<IssueRefMatch> {
  let mut i = 0usize;
  let mut at_line_start = true;
  while i < body.len() {
    if at_line_start {
      if let Some((fence_ch, fence_len, quote_depth)) = opening_fence(body, i) {
        i = skip_fenced_block(body, i, fence_ch, fence_len, quote_depth);
        at_line_start = true;
        continue;
      }
    }
    if is_html_comment_open(body, i) {
      i = skip_html_comment(body, i);
      at_line_start = i == 0 || body[i - 1] == b'\n';
      continue;
    }
    if body[i] == b'`' {
      i = skip_inline_code_span(body, i);
      at_line_start = i > 0 && body[i - 1] == b'\n';
      continue;
    }
    if i >= start {
      if let Some(found) = parse_closing_ref_at(body, i, repo) {
        return Some(found);
      }
    }
    at_line_start = body[i] == b'\n';
    i += 1;
  }
  None
}
