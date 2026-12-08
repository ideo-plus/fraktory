//! `cargo xtask check-ignored-tests`: audits every `#[ignore]` test attribute in the repository against issue state
//! and `docs/ignored-tests-allowlist.tsv`, and rejects stale allowlist entries (`.github/workflows/ignored-tests.yml`).
//!
//! All policy decisions live in `fraktory_tool_decision::workflow::ignored_tests`. This module is the thin I/O shell:
//! it scans Rust sources (ignoring comments and string literals), loads the allowlist TSV, queries GitHub via
//! `gh api repos/{repo}/issues/{N}` for deduplicated `#<N>` references, and reports violations in Japanese.

use std::{
  collections::{BTreeMap, BTreeSet},
  env, fs,
  path::{Path, PathBuf},
  process::ExitCode,
};

use fraktory_tool_decision::workflow::ignored_tests::{
  decide_audit, decide_entry, AuditVerdict, EntryInput, EntryVerdict, IssueState,
};
use quint_lean::Json;

use crate::{ci::step_summary, command, quint_lean::repository_root};

const USAGE: &str =
  "使い方: cargo xtask check-ignored-tests [--root <ディレクトリ>] [--repo <owner/name>] [--allowlist <TSV>] [--annotate]";
const DEFAULT_REPOSITORY: &str = "ideo-plus/fraktory";
const DEFAULT_ALLOWLIST_REL: &str = "docs/ignored-tests-allowlist.tsv";
const ROOT_SKIP_DIRS: &[&str] =
  &[".git", ".lake", ".takt", "_apalache-out", "node_modules", "target", "third_party", "verification"];
const NESTED_SKIP_DIRS: &[&str] = &[".git", ".lake"];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct AllowlistKey {
  path: String,
  test_name: String,
  reason: String,
}

#[derive(Debug, Clone)]
struct AllowlistEntry {
  key: AllowlistKey,
  line: usize,
}

#[derive(Debug, Clone)]
struct ScannedIgnore {
  path: String,
  line: usize,
  test_name: String,
  reason: Option<String>,
  issues: Vec<u64>,
}

struct Options {
  root: PathBuf,
  repo: String,
  allowlist: PathBuf,
  annotate: bool,
}

/// Runs `cargo xtask check-ignored-tests`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let options = match parse_args(args) {
    | Ok(options) => options,
    | Err(message) => {
      eprintln!("{message}");
      eprintln!("{USAGE}");
      return ExitCode::from(2);
    },
  };

  let allowlist = match load_allowlist(&options.allowlist) {
    | Ok(entries) => entries,
    | Err(message) => {
      eprintln!("allowlist を読み込めない（Fail Closed）: {message}");
      return ExitCode::from(2);
    },
  };

  let scanned = match scan_repository(&options.root, &options.repo) {
    | Ok(items) => items,
    | Err(message) => {
      eprintln!("ソースの走査に失敗した（Fail Closed）: {message}");
      return ExitCode::from(2);
    },
  };

  let mut unique_issues = BTreeSet::new();
  for item in &scanned {
    for &issue in &item.issues {
      unique_issues.insert(issue);
    }
  }

  let mut issue_states = BTreeMap::new();
  let mut api_errors = Vec::new();
  for issue in unique_issues {
    match fetch_issue_state(&options.repo, issue) {
      | Ok(state) => {
        issue_states.insert(issue, state);
      },
      | Err(error) => {
        issue_states.insert(issue, IssueState::Unknown);
        api_errors.push(format!("#{issue}: {error}"));
      },
    }
  }

  let allowlist_set: BTreeSet<AllowlistKey> = allowlist.iter().map(|entry| entry.key.clone()).collect();
  let mut matched_allowlist = BTreeSet::new();
  let mut violations = Vec::new();
  let mut open_issue_count = 0usize;
  let mut allowlist_matched_count = 0usize;

  for item in &scanned {
    let reason_text = item.reason.as_deref().unwrap_or("");
    let has_reason = !reason_text.trim().is_empty();
    let has_issue_ref = !item.issues.is_empty();
    let issue_state = if has_issue_ref {
      item.issues.iter().fold(IssueState::Open, |acc, issue| {
        let state = issue_states.get(issue).copied().unwrap_or(IssueState::Unknown);
        acc.combine(state)
      })
    } else {
      IssueState::Unknown
    };
    let key =
      AllowlistKey { path: item.path.clone(), test_name: item.test_name.clone(), reason: reason_text.to_owned() };
    let allowlisted = !has_issue_ref && allowlist_set.contains(&key);
    if allowlisted {
      matched_allowlist.insert(key);
    }

    let verdict = decide_entry(EntryInput { has_reason, has_issue_ref, issue_state, allowlisted });
    match verdict {
      | EntryVerdict::AllowOpenIssue => open_issue_count += 1,
      | EntryVerdict::AllowAllowlisted => allowlist_matched_count += 1,
      | EntryVerdict::RejectMissingReason => {
        let message =
          format!("{} に理由の無い #[ignore] がある。#[ignore = \"<外す理由。issue なら #N>\"] と書く", item.test_name);
        violations.push(format_violation(&item.path, item.line, &message, options.annotate));
      },
      | EntryVerdict::RejectClosedIssue => {
        let refs = format_issue_list(&item.issues);
        let message = format!(
          "{} が参照する issue（{refs}）は閉じている（CLOSED）。テストが通るなら #[ignore] を外す",
          item.test_name
        );
        violations.push(format_violation(&item.path, item.line, &message, options.annotate));
      },
      | EntryVerdict::RejectUnknownIssue => {
        let refs = format_issue_list(&item.issues);
        let message =
          format!("{} が参照する issue（{refs}）の状態を GitHub API で確認できない（Fail Closed）", item.test_name);
        violations.push(format_violation(&item.path, item.line, &message, options.annotate));
      },
      | EntryVerdict::RejectUnlistedReason => {
        let message = format!(
          "{} の自由記述理由 {:?} は docs/ignored-tests-allowlist.tsv に未登録（issue 番号 #<N> を付けるか allowlist へ登録する）",
          item.test_name, reason_text
        );
        violations.push(format_violation(&item.path, item.line, &message, options.annotate));
      },
    }
  }

  let allowlist_display = display_allowlist_path(&options.root, &options.allowlist);
  let mut stale_diagnostics = Vec::new();
  for entry in &allowlist {
    if !matched_allowlist.contains(&entry.key) {
      let message = format!(
        "陳腐化した allowlist エントリ: {} :: {}（理由 {:?} に一致する #[ignore] が存在しない。allowlist から削除する）",
        entry.key.path, entry.key.test_name, entry.key.reason
      );
      stale_diagnostics.push(format_violation(&allowlist_display, entry.line, &message, options.annotate));
    }
  }

  let rejected_entries = u64::try_from(violations.len()).unwrap_or(u64::MAX);
  let stale_allowlist = u64::try_from(stale_diagnostics.len()).unwrap_or(u64::MAX);
  let api_failed = !api_errors.is_empty();
  let audit_verdict = decide_audit(rejected_entries, stale_allowlist, api_failed);

  let mut report = String::new();
  for error in &api_errors {
    report.push_str(&format!("GitHub API エラー（Fail Closed）: {error}\n"));
  }
  for line in &violations {
    report.push_str(line);
    report.push('\n');
  }
  for line in &stale_diagnostics {
    report.push_str(line);
    report.push('\n');
  }
  report.push_str(&format!(
    "ignored tests: 検出 {} 件（OPEN issue {} 件、allowlist 一致 {} / {} 件）、違反 {} 件、陳腐化 allowlist {} 件、API エラー {} 件\n",
    scanned.len(),
    open_issue_count,
    allowlist_matched_count,
    allowlist.len(),
    violations.len(),
    stale_diagnostics.len(),
    api_errors.len(),
  ));

  print!("{report}");
  if env::var_os("GITHUB_STEP_SUMMARY").is_some() {
    if let Err(error) = step_summary(&report) {
      eprintln!("{error}");
    }
  }

  match audit_verdict {
    | AuditVerdict::Pass => ExitCode::SUCCESS,
    | AuditVerdict::FailApiError => ExitCode::from(2),
    | AuditVerdict::FailRejectedEntries | AuditVerdict::FailStaleAllowlist | AuditVerdict::FailRejectedAndStale => {
      ExitCode::FAILURE
    },
  }
}

fn parse_args(args: &[String]) -> Result<Options, String> {
  let mut root: Option<PathBuf> = None;
  let mut repo: Option<String> = None;
  let mut allowlist: Option<PathBuf> = None;
  let mut annotate = false;

  let mut index = 0usize;
  while index < args.len() {
    match args[index].as_str() {
      | "--root" => {
        index += 1;
        let value = args.get(index).ok_or_else(|| "--root にパスが必要".to_owned())?;
        root = Some(PathBuf::from(value));
      },
      | "--repo" => {
        index += 1;
        let value = args.get(index).ok_or_else(|| "--repo に owner/name が必要".to_owned())?;
        if value.is_empty() {
          return Err("--repo が空".to_owned());
        }
        repo = Some(value.clone());
      },
      | "--allowlist" => {
        index += 1;
        let value = args.get(index).ok_or_else(|| "--allowlist にパスが必要".to_owned())?;
        allowlist = Some(PathBuf::from(value));
      },
      | "--annotate" => {
        annotate = true;
      },
      | other => return Err(format!("不明な引数: {other}")),
    }
    index += 1;
  }

  let root = match root {
    | Some(path) => path,
    | None => repository_root()?,
  };
  let repo = match repo.or_else(|| env::var("GITHUB_REPOSITORY").ok().filter(|value| !value.is_empty())) {
    | Some(value) => value,
    | None if env::var_os("GITHUB_ACTIONS").is_some_and(|value| value == "true") => {
      return Err(
        "GITHUB_ACTIONS=true 環境では --repo または GITHUB_REPOSITORY の指定が必須（Fail Closed）".to_owned(),
      );
    },
    | None => DEFAULT_REPOSITORY.to_owned(),
  };
  let allowlist = allowlist.unwrap_or_else(|| root.join(DEFAULT_ALLOWLIST_REL));
  Ok(Options { root, repo, allowlist, annotate })
}

fn format_violation(path: &str, line: usize, message: &str, annotate: bool) -> String {
  if annotate {
    format!("::error file={path},line={line}::{message}")
  } else {
    format!("{path}:{line}: {message}")
  }
}

fn format_issue_list(issues: &[u64]) -> String {
  issues.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ")
}

fn display_allowlist_path(root: &Path, allowlist: &Path) -> String {
  allowlist
    .strip_prefix(root)
    .map_or_else(|_| allowlist.to_string_lossy().replace('\\', "/"), |rel| rel.to_string_lossy().replace('\\', "/"))
}

fn load_allowlist(path: &Path) -> Result<Vec<AllowlistEntry>, String> {
  let content = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
  let mut entries = Vec::new();
  let mut seen = BTreeSet::new();
  for (idx, raw_line) in content.lines().enumerate() {
    let line_no = idx + 1;
    let line = raw_line.trim_end_matches('\r');
    if line.trim().is_empty() || line.starts_with('#') {
      continue;
    }
    let columns: Vec<&str> = line.split('\t').collect();
    if columns.len() != 3 {
      return Err(format!("{}:{line_no}: タブ区切り 3 列（path, test_name, reason）でない", path.display()));
    }
    let key =
      AllowlistKey { path: columns[0].to_owned(), test_name: columns[1].to_owned(), reason: columns[2].to_owned() };
    if key.path.is_empty() || key.test_name.is_empty() || key.reason.is_empty() {
      return Err(format!("{}:{line_no}: 空の列がある", path.display()));
    }
    if !seen.insert(key.clone()) {
      return Err(format!(
        "{}:{line_no}: 重複した allowlist エントリ（{} :: {}）",
        path.display(),
        key.path,
        key.test_name
      ));
    }
    entries.push(AllowlistEntry { key, line: line_no });
  }
  Ok(entries)
}

fn fetch_issue_state(repo: &str, issue: u64) -> Result<IssueState, String> {
  let endpoint = format!("repos/{repo}/issues/{issue}");
  let output = command::separate("gh", &["api", &endpoint]);
  if !output.success {
    let detail = first_nonempty(&output.error, &output.text);
    return Err(format!("gh api {endpoint}: {detail}"));
  }
  let json = Json::read(&endpoint, &output.text).map_err(|error| format!("{endpoint}: {error}"))?;
  let state =
    json.get("state").and_then(Json::as_str).ok_or_else(|| format!("{endpoint}: 応答 JSON に state 文字列が無い"))?;
  if state.eq_ignore_ascii_case("open") {
    Ok(IssueState::Open)
  } else if state.eq_ignore_ascii_case("closed") {
    Ok(IssueState::Closed)
  } else {
    Err(format!("{endpoint}: 未知の state: {state:?}"))
  }
}

fn first_nonempty<'a>(primary: &'a str, fallback: &'a str) -> &'a str {
  let p = primary.trim();
  if !p.is_empty() {
    p
  } else {
    fallback.trim()
  }
}

fn scan_repository(root: &Path, repo: &str) -> Result<Vec<ScannedIgnore>, String> {
  let mut files = Vec::new();
  collect_rs_files(root, root, &mut files)?;
  files.sort();
  let mut found = Vec::new();
  for rel in files {
    let full = root.join(&rel);
    let text = fs::read_to_string(&full).map_err(|error| format!("{}: {error}", full.display()))?;
    found.extend(scan_text(&rel, &text, repo));
  }
  Ok(found)
}

fn collect_rs_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
  let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
  for entry in entries {
    let entry = entry.map_err(|error| format!("{}: {error}", dir.display()))?;
    let path = entry.path();
    let file_type = entry.file_type().map_err(|error| format!("{}: {error}", path.display()))?;
    if file_type.is_symlink() {
      continue;
    }
    if file_type.is_dir() {
      let name = entry.file_name();
      let skip_at_root = dir == root && name.to_str().is_some_and(|s| ROOT_SKIP_DIRS.contains(&s));
      let skip_nested = name.to_str().is_some_and(|s| NESTED_SKIP_DIRS.contains(&s));
      if skip_at_root || skip_nested {
        continue;
      }
      collect_rs_files(root, &path, out)?;
    } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
      let rel = path.strip_prefix(root).map_err(|error| format!("{}: {error}", path.display()))?;
      out.push(rel.to_string_lossy().replace('\\', "/"));
    }
  }
  Ok(())
}

/// Scans a single Rust source file for `#[ignore]`, `#[ignore = "..."]`, and `#[cfg_attr(..., ignore...)]`.
fn scan_text(path: &str, text: &str, repo: &str) -> Vec<ScannedIgnore> {
  let masked = mask_rust(text, true);
  let bare = mask_rust(text, false);
  let bytes = masked.as_bytes();
  let mut found = Vec::new();
  let mut index = 0usize;

  while index < bytes.len() {
    let Some(open_bracket) = match_outer_attr_open(bytes, index) else {
      index += 1;
      continue;
    };
    let attr_start = index;
    let Some(attr_end) = find_matching_bracket(bytes, open_bracket) else {
      index = open_bracket + 1;
      continue;
    };
    let line = count_lines_before(text, attr_start);
    let cursor = skip_ws(bytes, open_bracket + 1);
    if let Some((ident, ident_end)) = read_ident(bytes, cursor) {
      if ident == "ignore" {
        let reason = parse_reason(text, bare.as_bytes(), ident_end, attr_end);
        let test_name = find_following_fn_name(bytes, attr_end + 1).unwrap_or_else(|| "<unknown>".to_owned());
        let issues = reason.as_deref().map_or_else(Vec::new, |r| extract_issues(r, repo));
        found.push(ScannedIgnore { path: path.to_owned(), line, test_name, reason, issues });
      } else if ident == "cfg_attr" {
        scan_cfg_attr_ignores(path, text, bytes, bare.as_bytes(), ident_end, attr_end, line, repo, &mut found);
      }
    }
    index = attr_end + 1;
  }

  found
}

#[allow(clippy::too_many_arguments)]
fn scan_cfg_attr_ignores(
  path: &str,
  text: &str,
  masked: &[u8],
  bare: &[u8],
  ident_end: usize,
  attr_end: usize,
  line: usize,
  repo: &str,
  found: &mut Vec<ScannedIgnore>,
) {
  let open_paren = skip_ws(masked, ident_end);
  if masked.get(open_paren) != Some(&b'(') {
    return;
  }
  let Some(close_paren) = find_matching_paren(masked, open_paren) else {
    return;
  };
  let reasons = extract_cfg_attr_ignore_reasons(text, masked, bare, open_paren, close_paren);
  if reasons.is_empty() {
    return;
  }
  let test_name = find_following_fn_name(masked, attr_end + 1).unwrap_or_else(|| "<unknown>".to_owned());
  for reason in reasons {
    let issues = reason.as_deref().map_or_else(Vec::new, |r| extract_issues(r, repo));
    found.push(ScannedIgnore { path: path.to_owned(), line, test_name: test_name.clone(), reason, issues });
  }
}

/// Blanks out comments, and (when `mask_strings` is true) string and char literals, preserving byte offsets and `\n`.
fn mask_rust(text: &str, mask_strings: bool) -> String {
  let src = text.as_bytes();
  let mut out = src.to_vec();
  let len = src.len();
  let mut i = 0usize;

  while i < len {
    if src[i] == b'/' && i + 1 < len && src[i + 1] == b'/' {
      let start = i;
      i += 2;
      while i < len && src[i] != b'\n' {
        i += 1;
      }
      blank_non_newline(&mut out, start, i);
    } else if src[i] == b'/' && i + 1 < len && src[i + 1] == b'*' {
      let start = i;
      let mut depth = 0usize;
      while i < len {
        if src[i] == b'/' && i + 1 < len && src[i + 1] == b'*' {
          depth += 1;
          i += 2;
        } else if src[i] == b'*' && i + 1 < len && src[i + 1] == b'/' {
          depth -= 1;
          i += 2;
          if depth == 0 {
            break;
          }
        } else {
          i += 1;
        }
      }
      blank_non_newline(&mut out, start, i);
    } else if let Some((raw_start, hashes, quote_pos)) = match_raw_string_start(src, i) {
      let mut end = quote_pos + 1;
      while end < len {
        if src[end] == b'"' && has_hashes(src, end + 1, hashes) {
          end += 1 + hashes;
          break;
        }
        end += 1;
      }
      if mask_strings {
        blank_non_newline(&mut out, raw_start, end);
      }
      i = end;
    } else if src[i] == b'"' {
      let start = i;
      i += 1;
      while i < len && src[i] != b'"' {
        if src[i] == b'\\' && i + 1 < len {
          i += 2;
        } else {
          i += 1;
        }
      }
      if i < len {
        i += 1;
      }
      if mask_strings {
        blank_non_newline(&mut out, start, i);
      }
    } else if src[i] == b'\'' {
      if let Some(end) = match_char_literal(src, i) {
        if mask_strings {
          blank_non_newline(&mut out, i, end);
        }
        i = end;
      } else {
        i += 1;
      }
    } else {
      i += 1;
    }
  }

  // Only ASCII bytes are replaced with ASCII space, preserving UTF-8 validity.
  String::from_utf8(out).expect("masked source stays valid UTF-8")
}

fn blank_non_newline(buf: &mut [u8], start: usize, end: usize) {
  for byte in &mut buf[start..end] {
    if *byte != b'\n' {
      *byte = b' ';
    }
  }
}

fn match_raw_string_start(src: &[u8], i: usize) -> Option<(usize, usize, usize)> {
  if i > 0 && is_ident_continue(src[i - 1]) {
    return None;
  }
  let mut cursor = i;
  if (src[cursor] == b'b' || src[cursor] == b'c') && src.get(cursor + 1) == Some(&b'r') {
    cursor += 1;
  }
  if src[cursor] != b'r' {
    return None;
  }
  cursor += 1;
  let hash_start = cursor;
  while cursor < src.len() && src[cursor] == b'#' {
    cursor += 1;
  }
  if src.get(cursor) == Some(&b'"') {
    Some((i, cursor - hash_start, cursor))
  } else {
    None
  }
}

fn has_hashes(src: &[u8], start: usize, count: usize) -> bool {
  start + count <= src.len() && src[start..start + count].iter().all(|&b| b == b'#')
}

fn match_char_literal(src: &[u8], i: usize) -> Option<usize> {
  if i + 2 >= src.len() || src[i] != b'\'' {
    return None;
  }
  if src[i + 1] == b'\\' {
    let mut cursor = i + 2;
    if cursor >= src.len() {
      return None;
    }
    if src[cursor] == b'x' {
      cursor += 3;
    } else if src[cursor] == b'u' && src.get(cursor + 1) == Some(&b'{') {
      cursor += 2;
      while cursor < src.len() && src[cursor] != b'}' && src[cursor] != b'\n' {
        cursor += 1;
      }
      if src.get(cursor) != Some(&b'}') {
        return None;
      }
      cursor += 1;
    } else {
      cursor += 1;
    }
    if src.get(cursor) == Some(&b'\'') {
      Some(cursor + 1)
    } else {
      None
    }
  } else if src[i + 1] != b'\'' && src[i + 1] != b'\n' {
    let text = std::str::from_utf8(&src[i + 1..]).ok()?;
    let ch = text.chars().next()?;
    let end = i + 1 + ch.len_utf8();
    if src.get(end) == Some(&b'\'') {
      Some(end + 1)
    } else {
      None
    }
  } else {
    None
  }
}

fn count_lines_before(text: &str, byte_offset: usize) -> usize {
  text.as_bytes()[..byte_offset].iter().filter(|&&b| b == b'\n').count() + 1
}

fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
  while i < bytes.len() && bytes[i].is_ascii_whitespace() {
    i += 1;
  }
  i
}

fn is_ident_start(b: u8) -> bool {
  b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
  b.is_ascii_alphanumeric() || b == b'_'
}

fn read_ident(bytes: &[u8], start: usize) -> Option<(&str, usize)> {
  let mut cursor = start;
  if bytes.get(cursor..cursor + 2) == Some(b"r#") {
    cursor += 2;
  }
  let name_start = cursor;
  if cursor >= bytes.len() || !is_ident_start(bytes[cursor]) {
    return None;
  }
  cursor += 1;
  while cursor < bytes.len() && is_ident_continue(bytes[cursor]) {
    cursor += 1;
  }
  let ident = std::str::from_utf8(&bytes[name_start..cursor]).ok()?;
  Some((ident, cursor))
}

fn match_outer_attr_open(bytes: &[u8], hash_pos: usize) -> Option<usize> {
  if bytes.get(hash_pos) != Some(&b'#') {
    return None;
  }
  let bracket_pos = skip_ws(bytes, hash_pos + 1);
  if bytes.get(bracket_pos) == Some(&b'[') {
    Some(bracket_pos)
  } else {
    None
  }
}

fn find_matching_bracket(bytes: &[u8], open: usize) -> Option<usize> {
  let mut depth = 0usize;
  for (idx, &b) in bytes.iter().enumerate().skip(open) {
    if b == b'[' {
      depth += 1;
    } else if b == b']' {
      depth -= 1;
      if depth == 0 {
        return Some(idx);
      }
    }
  }
  None
}

fn find_matching_paren(bytes: &[u8], open: usize) -> Option<usize> {
  let mut depth = 0usize;
  for (idx, &b) in bytes.iter().enumerate().skip(open) {
    if b == b'(' {
      depth += 1;
    } else if b == b')' {
      depth -= 1;
      if depth == 0 {
        return Some(idx);
      }
    }
  }
  None
}

fn parse_reason(text: &str, bare: &[u8], pos: usize, limit: usize) -> Option<String> {
  let mut cursor = skip_ws(bare, pos);
  if cursor >= limit || bare[cursor] != b'=' {
    return None;
  }
  cursor = skip_ws(bare, cursor + 1);
  if cursor >= limit {
    return None;
  }
  parse_rust_string_literal(text, cursor, limit)
}

fn parse_rust_string_literal(text: &str, start: usize, limit: usize) -> Option<String> {
  let bytes = text.as_bytes();
  if let Some((_, hashes, quote_pos)) = match_raw_string_start(bytes, start) {
    let content_start = quote_pos + 1;
    let mut end = content_start;
    while end < limit {
      if bytes[end] == b'"' && has_hashes(bytes, end + 1, hashes) {
        return Some(text[content_start..end].to_owned());
      }
      end += 1;
    }
    return None;
  }
  if bytes.get(start) != Some(&b'"') {
    return None;
  }
  let mut out = String::new();
  let mut chars = text[start + 1..limit].chars().peekable();
  while let Some(ch) = chars.next() {
    if ch == '"' {
      return Some(out);
    }
    if ch != '\\' {
      out.push(ch);
      continue;
    }
    match chars.next()? {
      | 'n' => out.push('\n'),
      | 't' => out.push('\t'),
      | 'r' => out.push('\r'),
      | '0' => out.push('\0'),
      | '\\' => out.push('\\'),
      | '\'' => out.push('\''),
      | '"' => out.push('"'),
      | '\n' => {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
          chars.next();
        }
      },
      | 'x' => {
        let h1 = chars.next()?;
        let h2 = chars.next()?;
        let hex: String = [h1, h2].into_iter().collect();
        let code = u8::from_str_radix(&hex, 16).ok()?;
        out.push(char::from(code));
      },
      | 'u' => {
        if chars.next()? != '{' {
          return None;
        }
        let mut hex = String::new();
        for c in chars.by_ref() {
          if c == '}' {
            break;
          }
          if c != '_' {
            hex.push(c);
          }
        }
        let code = u32::from_str_radix(&hex, 16).ok()?;
        out.push(char::from_u32(code)?);
      },
      | other => {
        out.push('\\');
        out.push(other);
      },
    }
  }
  None
}

fn split_comma_items(bytes: &[u8], start: usize, end: usize) -> Vec<usize> {
  let mut starts = vec![start];
  let mut depth = 0usize;
  for (idx, &b) in bytes.iter().enumerate().take(end).skip(start) {
    match b {
      | b'(' | b'[' | b'{' => depth += 1,
      | b')' | b']' | b'}' => depth = depth.saturating_sub(1),
      | b',' if depth == 0 => starts.push(idx + 1),
      | _ => {},
    }
  }
  starts
}

fn extract_cfg_attr_ignore_reasons(
  text: &str,
  masked: &[u8],
  bare: &[u8],
  open_paren: usize,
  close_paren: usize,
) -> Vec<Option<String>> {
  let mut reasons = Vec::new();
  let items = split_comma_items(masked, open_paren + 1, close_paren);
  for &item_start in items.iter().skip(1) {
    let cursor = skip_ws(masked, item_start);
    let Some((ident, ident_end)) = read_ident(masked, cursor) else {
      continue;
    };
    if ident == "ignore" {
      reasons.push(parse_reason(text, bare, ident_end, close_paren));
    } else if ident == "cfg_attr" {
      let inner = skip_ws(masked, ident_end);
      if masked.get(inner) == Some(&b'(') {
        if let Some(inner_close) = find_matching_paren(masked, inner) {
          reasons.extend(extract_cfg_attr_ignore_reasons(text, masked, bare, inner, inner_close));
        }
      }
    }
  }
  reasons
}

/// Finds the `fn <name>` immediately following an attribute list (skipping further attributes and qualifiers).
fn find_following_fn_name(masked: &[u8], mut cursor: usize) -> Option<String> {
  loop {
    cursor = skip_ws(masked, cursor);
    if cursor >= masked.len() {
      return None;
    }
    if let Some(open_bracket) = match_outer_attr_open(masked, cursor) {
      let end = find_matching_bracket(masked, open_bracket)?;
      cursor = end + 1;
      continue;
    }
    let (ident, ident_end) = read_ident(masked, cursor)?;
    match ident {
      | "fn" => {
        let name_pos = skip_ws(masked, ident_end);
        let (name, _) = read_ident(masked, name_pos)?;
        return Some(name.to_owned());
      },
      | "pub" => {
        cursor = skip_ws(masked, ident_end);
        if masked.get(cursor) == Some(&b'(') {
          cursor = find_matching_paren(masked, cursor)? + 1;
        }
      },
      | "async" | "unsafe" | "const" | "extern" => {
        cursor = ident_end;
      },
      | _ => return None,
    }
  }
}

/// Extracts `#<N>` and `github.com/<repo>/(issues|pull)/<N>` issue numbers from a reason string.
fn extract_issues(reason: &str, repo: &str) -> Vec<u64> {
  let mut found = BTreeSet::new();
  let bytes = reason.as_bytes();
  let mut i = 0usize;
  while i < bytes.len() {
    if bytes[i] == b'#' {
      let prev_ok = i == 0 || {
        let prev = bytes[i - 1];
        !prev.is_ascii_alphanumeric() && prev != b'_' && prev != b'/' && prev != b'&'
      };
      if prev_ok {
        let digit_start = i + 1;
        let mut end = digit_start;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
          end += 1;
        }
        let next_ok = end == bytes.len() || (!bytes[end].is_ascii_alphanumeric() && bytes[end] != b'_');
        if end > digit_start && next_ok {
          if let Ok(number) = reason[digit_start..end].parse::<u64>() {
            if number > 0 {
              found.insert(number);
            }
          }
          i = end;
          continue;
        }
      }
    }
    i += 1;
  }

  let lower = reason.to_ascii_lowercase();
  let repo_lower = repo.to_ascii_lowercase();
  for kind in ["issues/", "pull/"] {
    let needle = format!("github.com/{repo_lower}/{kind}");
    let mut offset = 0usize;
    while let Some(pos) = lower[offset..].find(&needle) {
      let start = offset + pos + needle.len();
      let mut end = start;
      while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
      }
      if end > start {
        if let Ok(number) = reason[start..end].parse::<u64>() {
          if number > 0 {
            found.insert(number);
          }
        }
      }
      offset = start;
    }
  }

  found.into_iter().collect()
}
