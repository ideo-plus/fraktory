//! Formal verification evidence checks (`formal-evidence`) and Quint reserved-keyword checks (`check-qnt-reserved`).
//!
//! All pure decisions live in `fraktory_tool_decision::local_gate::evidence` and `local_gate::plan`.
//! This module reads files, git diffs, `docs/lean-allowlist.tsv`, `scripts/verify-lean.sh`, and PR/commit text.

use std::{
  collections::BTreeSet,
  env, fs,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use ::quint_lean::Json;
use fraktory_tool_decision::{
  local_gate::{
    evidence::{
      self, check_since, has_reserved_val_invariant, parse_exemption_line, EvidenceInput, EvidenceOutcome,
      ExemptionParse, ExemptionRecord, SinceVerdict,
    },
    plan::is_prod_rust,
  },
  workflow::queue_pr_number,
};

use crate::quint_lean;

const EVIDENCE_USAGE: &str = "使い方: cargo xtask formal-evidence [--base <ref>] [--pr-body-file <path>] [--since <RFC3339-UTC> --created-at <RFC3339-UTC>] | --merge-group-base <sha>";
const RESERVED_USAGE: &str = "使い方: cargo xtask check-qnt-reserved [<ディレクトリ>]";
const ALLOWLIST_REL: &str = "docs/lean-allowlist.tsv";
const VERIFY_LEAN_REL: &str = "scripts/verify-lean.sh";

struct AllowlistEntry {
  path: String,
  alt_verification: String,
}

/// Runs `cargo xtask formal-evidence`.
pub(crate) fn run_evidence(args: &[String]) -> ExitCode {
  let mut base: Option<String> = None;
  let mut pr_body_file: Option<PathBuf> = env::var_os("PR_BODY_FILE").filter(|v| !v.is_empty()).map(PathBuf::from);
  let mut pr_body_explicit = false;
  let mut since: Option<String> = None;
  let mut created_at: Option<String> = None;
  let mut merge_group_base: Option<String> = None;
  let mut i = 0;
  while i < args.len() {
    match args[i].as_str() {
      | "--base" => {
        if i + 1 >= args.len() || args[i + 1].is_empty() {
          eprintln!("{EVIDENCE_USAGE}");
          return ExitCode::from(2);
        }
        base = Some(args[i + 1].clone());
        i += 2;
      },
      | "--pr-body-file" => {
        if i + 1 >= args.len() || args[i + 1].is_empty() {
          eprintln!("{EVIDENCE_USAGE}");
          return ExitCode::from(2);
        }
        pr_body_file = Some(PathBuf::from(&args[i + 1]));
        pr_body_explicit = true;
        i += 2;
      },
      | "--since" => {
        if i + 1 >= args.len() || args[i + 1].is_empty() {
          eprintln!("{EVIDENCE_USAGE}");
          return ExitCode::from(2);
        }
        since = Some(args[i + 1].clone());
        i += 2;
      },
      | "--created-at" => {
        if i + 1 >= args.len() || args[i + 1].is_empty() {
          eprintln!("{EVIDENCE_USAGE}");
          return ExitCode::from(2);
        }
        created_at = Some(args[i + 1].clone());
        i += 2;
      },
      | "--merge-group-base" => {
        if i + 1 >= args.len() || args[i + 1].is_empty() {
          eprintln!("{EVIDENCE_USAGE}");
          return ExitCode::from(2);
        }
        merge_group_base = Some(args[i + 1].clone());
        i += 2;
      },
      | _ => {
        eprintln!("{EVIDENCE_USAGE}");
        return ExitCode::from(2);
      },
    }
  }
  if merge_group_base.is_some() && (base.is_some() || pr_body_explicit || since.is_some() || created_at.is_some()) {
    eprintln!("{EVIDENCE_USAGE}");
    return ExitCode::from(2);
  }
  match (since.as_deref(), created_at.as_deref()) {
    | (Some(since_ts), Some(created_ts)) => match check_since(created_ts.as_bytes(), since_ts.as_bytes()) {
      | SinceVerdict::Grandfathered => {
        println!(
          "formal-evidence: PR 作成日時 {created_ts} が基準日時 {since_ts} より前のため経過措置でスキップします。"
        );
        return ExitCode::SUCCESS;
      },
      | SinceVerdict::Enforce => {},
      | SinceVerdict::InvalidTimestamp => {
        eprintln!(
          "formal-evidence: --since ({since_ts}) または --created-at ({created_ts}) が不正な UTC 日時形式（YYYY-MM-DDTHH:MM:SSZ）です。"
        );
        return ExitCode::from(2);
      },
    },
    | (Some(_), None) | (None, Some(_)) => {
      eprintln!("formal-evidence: --since と --created-at は両方同時に指定してください。");
      return ExitCode::from(2);
    },
    | (None, None) => {},
  }
  let root = match quint_lean::repository_root() {
    | Ok(dir) => dir,
    | Err(error) => {
      eprintln!("{error}");
      return ExitCode::from(2);
    },
  };
  if let Some(mg_base) = merge_group_base.as_deref() {
    let changed = match collect_changed_files(&root, Some(mg_base)) {
      | Ok(files) => files,
      | Err(error) => {
        eprintln!("formal-evidence: 変更ファイル一覧を取得できない: {error}");
        return ExitCode::from(2);
      },
    };
    let non_deleted = match collect_non_deleted_changed_files(&root, Some(mg_base)) {
      | Ok(files) => files,
      | Err(error) => {
        eprintln!("formal-evidence: 変更ファイル一覧を取得できない: {error}");
        return ExitCode::from(2);
      },
    };
    let (pr_count, declaration_text) = match fetch_merge_group_pr_bodies(&root, mg_base) {
      | Ok(result) => result,
      | Err(error) => {
        eprintln!("formal-evidence: merge_group の PR 本文取得に失敗しました（Fail Closed）: {error}");
        return ExitCode::from(2);
      },
    };
    let prod_rust_changed =
      changed.iter().any(|p| is_prod_rust(p.as_bytes(), 0, p.len()) && non_deleted.binary_search(p).is_ok());
    if pr_count == 0 && prod_rust_changed {
      eprintln!(
        "formal-evidence: merge_group ({mg_base}..HEAD) のコミット群から該当 PR を取得できませんでした（0 件、本番 Rust 変更あり・Fail Closed）。"
      );
      return ExitCode::from(2);
    }
    return check_evidence_with_text(&root, &changed, &non_deleted, &declaration_text);
  }
  let changed = match collect_changed_files(&root, base.as_deref()) {
    | Ok(files) => files,
    | Err(error) => {
      eprintln!("formal-evidence: 変更ファイル一覧を取得できない: {error}");
      return ExitCode::from(2);
    },
  };
  check_evidence_for_files(&root, &changed, pr_body_file.as_deref(), base.as_deref())
}

/// Runs `cargo xtask check-qnt-reserved`.
pub(crate) fn run_check_reserved(args: &[String]) -> ExitCode {
  let target = match args {
    | [] => match quint_lean::repository_root() {
      | Ok(root) => root.join("models"),
      | Err(error) => {
        eprintln!("{error}");
        return ExitCode::from(2);
      },
    },
    | [dir] => PathBuf::from(dir),
    | _ => {
      eprintln!("{RESERVED_USAGE}");
      return ExitCode::from(2);
    },
  };
  match check_reserved_in_dir(&target) {
    | Ok(()) => ExitCode::SUCCESS,
    | Err(message) => {
      eprintln!("{message}");
      ExitCode::from(2)
    },
  }
}

/// Checks all `.qnt` files under `dir` for the Veil-colliding `val invariant` declaration.
pub(crate) fn check_reserved_in_dir(dir: &Path) -> Result<(), String> {
  if !dir.exists() {
    return Err(format!("check-qnt-reserved: ディレクトリが存在しません: {}", dir.display()));
  }
  let mut qnt_files = Vec::new();
  collect_qnt_files(dir, &mut qnt_files)?;
  let mut violations = Vec::new();
  for file in qnt_files {
    let bytes = fs::read(&file).map_err(|e| format!("{} を読めない: {e}", file.display()))?;
    if has_reserved_val_invariant(&bytes) {
      violations.push(file.display().to_string());
    }
  }
  if !violations.is_empty() {
    return Err(format!(
      "Quint 0.35.0 Veil `--proofs` 予約語衝突を検知しました（`val invariant` は禁止です。モデル固有の不変条件名を使ってください）:\n  - {}",
      violations.join("\n  - ")
    ));
  }
  Ok(())
}

fn collect_qnt_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
  if dir.is_file() {
    if dir.extension().is_some_and(|ext| ext == "qnt") {
      out.push(dir.to_path_buf());
    }
    return Ok(());
  }
  let entries = fs::read_dir(dir).map_err(|e| format!("{} を読めない: {e}", dir.display()))?;
  for entry in entries {
    let entry = entry.map_err(|e| format!("ディレクトリ項目を読めない: {e}"))?;
    let path = entry.path();
    if path.is_dir() {
      collect_qnt_files(&path, out)?;
    } else if path.extension().is_some_and(|ext| ext == "qnt") {
      out.push(path);
    }
  }
  Ok(())
}

/// Collects changed files from `base...HEAD` plus staged, unstaged, and untracked files.
pub(crate) fn collect_changed_files(root: &Path, base: Option<&str>) -> Result<Vec<String>, String> {
  collect_git_changed_files(root, base, false)
}

fn collect_non_deleted_changed_files(root: &Path, base: Option<&str>) -> Result<Vec<String>, String> {
  collect_git_changed_files(root, base, true)
}

fn collect_git_changed_files(root: &Path, base: Option<&str>, exclude_deleted: bool) -> Result<Vec<String>, String> {
  let mut files = Vec::new();
  let base_ref = match base {
    | Some(explicit) => explicit.to_owned(),
    | None => resolve_default_base(root)
      .ok_or_else(|| "比較基準（origin/main または main）を解決できない（--base で指定してください）".to_owned())?,
  };

  let range = format!("{base_ref}...HEAD");
  let mut base_args = vec!["diff", "--name-only", "-z"];
  if exclude_deleted {
    base_args.push("--diff-filter=d");
  }
  base_args.push(&range);
  let diff = Command::new("git").args(&base_args).current_dir(root).output().map_err(|e| format!("git diff: {e}"))?;
  if !diff.status.success() {
    return Err(format!("git diff {base_ref}...HEAD が失敗した: {}", String::from_utf8_lossy(&diff.stderr).trim()));
  }
  append_nul_paths(&diff.stdout, &mut files)?;

  let wt_args: &[&str] =
    if exclude_deleted { &["diff", "--name-only", "-z", "--diff-filter=d"] } else { &["diff", "--name-only", "-z"] };
  let cached_args: &[&str] = if exclude_deleted {
    &["diff", "--cached", "--name-only", "-z", "--diff-filter=d"]
  } else {
    &["diff", "--cached", "--name-only", "-z"]
  };
  for git_args in [wt_args, cached_args, &["ls-files", "--others", "--exclude-standard", "-z"][..]] {
    let out =
      Command::new("git").args(git_args).current_dir(root).output().map_err(|e| format!("git {:?}: {e}", git_args))?;
    if !out.status.success() {
      return Err(format!("git {:?} が失敗した: {}", git_args, String::from_utf8_lossy(&out.stderr).trim()));
    }
    append_nul_paths(&out.stdout, &mut files)?;
  }

  files.sort();
  files.dedup();
  Ok(files)
}

fn resolve_default_base(root: &Path) -> Option<String> {
  for candidate in ["origin/main", "main"] {
    let ok = Command::new("git")
      .args(["rev-parse", "--verify", "-q", candidate])
      .current_dir(root)
      .output()
      .is_ok_and(|out| out.status.success());
    if ok {
      return Some(candidate.to_owned());
    }
  }
  None
}

fn append_nul_paths(bytes: &[u8], out: &mut Vec<String>) -> Result<(), String> {
  for slice in bytes.split(|b| *b == 0) {
    if slice.is_empty() {
      continue;
    }
    let text = std::str::from_utf8(slice).map_err(|_| "git が UTF-8 でないパスを返した".to_owned())?;
    out.push(text.to_owned());
  }
  Ok(())
}

/// Validates formal verification evidence for `changed_files`.
pub(crate) fn check_evidence_for_files(
  root: &Path,
  changed_files: &[String],
  pr_body_file: Option<&Path>,
  base: Option<&str>,
) -> ExitCode {
  let non_deleted = match collect_non_deleted_changed_files(root, base) {
    | Ok(files) => files,
    | Err(error) => {
      eprintln!("formal-evidence: 変更ファイル一覧を取得できない: {error}");
      return ExitCode::from(2);
    },
  };
  let declaration_text = match load_declaration_text(root, pr_body_file, base) {
    | Ok(text) => text,
    | Err(error) => {
      eprintln!("formal-evidence: 宣言テキストを読めない: {error}");
      return ExitCode::from(2);
    },
  };
  check_evidence_with_text(root, changed_files, &non_deleted, &declaration_text)
}

fn check_evidence_with_text(
  root: &Path,
  changed_files: &[String],
  non_deleted: &[String],
  declaration_text: &str,
) -> ExitCode {
  let prod_files: Vec<&String> = changed_files
    .iter()
    .filter(|p| is_prod_rust(p.as_bytes(), 0, p.len()) && non_deleted.binary_search(p).is_ok())
    .collect();
  let prod_rust_changed = !prod_files.is_empty();

  let allowlist = match load_allowlist(root) {
    | Ok(entries) => entries,
    | Err(error) => {
      eprintln!("formal-evidence: {ALLOWLIST_REL} の検証に失敗しました: {error}");
      return ExitCode::from(2);
    },
  };
  let verified_files = load_verified_files(root);

  let mut valid_exempt_paths: Vec<String> = Vec::new();
  let mut invalid_reasons: Vec<String> = Vec::new();

  for (idx, line) in declaration_text.lines().enumerate() {
    match parse_exemption_line(line.as_bytes()) {
      | ExemptionParse::NotDeclaration => {},
      | ExemptionParse::RejectedAeneasUnsupported => {
        invalid_reasons.push(format!(
          "行 {}: `aeneas-unsupported` は自己申告できません。追跡 issue と代替検証付きで `{ALLOWLIST_REL}` に登録してください",
          idx + 1
        ));
      },
      | ExemptionParse::InvalidCategory => {
        invalid_reasons.push(format!(
          "行 {}: `Lean 対象外` の分類が不正です（許可: concurrency-async / ffi-unsafe-io / ci-docs-non-decider / thin-delegation-only）",
          idx + 1
        ));
      },
      | ExemptionParse::InvalidLocation => {
        invalid_reasons.push(format!("行 {}: `<file:line>` の形式が不正です", idx + 1));
      },
      | ExemptionParse::EmptyReason => {
        invalid_reasons.push(format!("行 {}: 理由が空またはプレースホルダです", idx + 1));
      },
      | ExemptionParse::InvalidAltVerification => {
        invalid_reasons.push(format!("行 {}: 代替検証（`代替検証: <パス>`）が不正です", idx + 1));
      },
      | ExemptionParse::Valid(ExemptionRecord { path_start, path_end, alt_start, alt_end, .. }) => {
        let rel_path = &line[path_start..path_end];
        let alt_path = &line[alt_start..alt_end];
        let line_no = extract_line_number(line, path_end);
        let full_path = root.join(rel_path);
        let full_alt = root.join(alt_path);
        if !full_path.is_file() {
          invalid_reasons.push(format!("行 {}: 対象ファイルが存在しません: {rel_path}", idx + 1));
        } else if !line_exists_in_file(&full_path, line_no) {
          invalid_reasons.push(format!("行 {}: 指定行番号がファイル行数を超えています: {rel_path}:{line_no}", idx + 1));
        } else if !full_alt.exists() {
          invalid_reasons.push(format!("行 {}: 代替検証パスが存在しません: {alt_path}", idx + 1));
        } else {
          valid_exempt_paths.push(rel_path.to_owned());
        }
      },
    }
  }

  let has_invalid_exemption = !invalid_reasons.is_empty();
  let mut uncovered_without_exemption = Vec::new();
  let mut all_covered_by_verification = true;

  for file in &prod_files {
    let in_verify = is_covered_by_verification(file, &verified_files, &allowlist);
    if !in_verify {
      all_covered_by_verification = false;
      if !valid_exempt_paths.iter().any(|p| p == *file) {
        uncovered_without_exemption.push((*file).clone());
      }
    }
  }

  let has_valid_exemption =
    !prod_files.is_empty() && uncovered_without_exemption.is_empty() && !all_covered_by_verification;
  let input = EvidenceInput {
    prod_rust_changed,
    covered_by_verification: all_covered_by_verification,
    has_valid_exemption,
    has_invalid_exemption,
  };

  match evidence::decide(&input) {
    | EvidenceOutcome::NotRequired | EvidenceOutcome::Passed => ExitCode::SUCCESS,
    | EvidenceOutcome::RejectedInvalidExemption => {
      eprintln!("formal-evidence: 不正な `Lean 対象外` 宣言を拒否しました:");
      for reason in &invalid_reasons {
        eprintln!("  - {reason}");
      }
      ExitCode::from(2)
    },
    | EvidenceOutcome::RejectedUncovered => {
      eprintln!(
        "formal-evidence: 本番 Rust ファイルが Lean 検証対象・`{ALLOWLIST_REL}`・有効な `Lean 対象外` 宣言のいずれにも含まれていません:"
      );
      for file in &uncovered_without_exemption {
        eprintln!("  - {file}");
      }
      eprintln!(
        "対処: `scripts/verify-lean.sh` に変換起点を追加して Lean 証明を書くか、PR 本文/コミットに厳格 4 類の `Lean 対象外:` 宣言を記載してください。"
      );
      ExitCode::from(2)
    },
  }
}

fn extract_line_number(line: &str, path_end: usize) -> usize {
  let rest = line.get(path_end + 1..).unwrap_or("");
  let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
  digits.parse::<usize>().unwrap_or(0)
}

fn line_exists_in_file(path: &Path, line_no: usize) -> bool {
  if line_no == 0 {
    return false;
  }
  fs::read_to_string(path).is_ok_and(|content| line_no <= content.lines().count())
}

fn is_valid_allowlist_path(path: &str) -> bool {
  if path.is_empty() || path.starts_with('/') || path.contains("..") {
    return false;
  }
  let trimmed = path.trim_end_matches('/');
  let segs: Vec<&str> = trimmed.split('/').collect();
  segs.len() >= 3 && (segs[0] == "crates" || segs[0] == "tools") && !segs[1].is_empty() && segs[2] == "src"
}

fn is_valid_issue_ref(issue: &str) -> bool {
  issue.strip_prefix('#').is_some_and(|digits| {
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && digits.parse::<u64>().is_ok_and(|n| n > 0)
  })
}

fn load_allowlist(root: &Path) -> Result<Vec<AllowlistEntry>, String> {
  let path = root.join(ALLOWLIST_REL);
  if !path.is_file() {
    return Ok(Vec::new());
  }
  let text = fs::read_to_string(&path).map_err(|e| format!("読めない: {e}"))?;
  let mut entries = Vec::new();
  for (idx, line) in text.lines().enumerate() {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || (idx == 0 && trimmed.starts_with("path\t")) {
      continue;
    }
    let cols: Vec<&str> = line.split('\t').collect();
    if cols.len() != 4 || cols.iter().any(|c| c.trim().is_empty()) {
      return Err(format!(
        "行 {} は 4 列（path, issue, alt_verification, reason）の TSV である必要があります",
        idx + 1
      ));
    }
    let allow_path = cols[0].trim();
    if !is_valid_allowlist_path(allow_path) {
      return Err(format!(
        "行 {} の path が不正または広すぎます（crates/<pkg>/src/... または tools/<pkg>/src/... を指定してください）: {allow_path}",
        idx + 1
      ));
    }
    if !root.join(allow_path).exists() {
      return Err(format!("行 {} の path が存在しません: {allow_path}", idx + 1));
    }
    let issue = cols[1].trim();
    if !is_valid_issue_ref(issue) {
      return Err(format!("行 {} の issue は `#<正の整数>` 形式である必要があります: {issue}", idx + 1));
    }
    let alt = cols[2].trim();
    if !root.join(alt).exists() {
      return Err(format!("行 {} の代替検証パスが存在しません: {alt}", idx + 1));
    }
    entries.push(AllowlistEntry { path: allow_path.to_owned(), alt_verification: alt.to_owned() });
  }
  Ok(entries)
}

fn load_verified_files(root: &Path) -> Vec<String> {
  let mut files = Vec::new();
  collect_start_from_files(root, &mut files);
  collect_generated_source_files(root, &mut files);
  files.sort();
  files.dedup();
  files
}

fn collect_start_from_files(root: &Path, files: &mut Vec<String>) {
  let Ok(text) = fs::read_to_string(root.join(VERIFY_LEAN_REL)) else {
    return;
  };
  for line in text.lines() {
    let trimmed = line.trim();
    let Some(quoted) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
      continue;
    };
    let clean = quoted.trim_start_matches("{impl ").trim_end_matches('}');
    let target = clean.rsplit(" for ").next().unwrap_or(clean);
    let mut parts = target.split("::");
    let Some(crate_name) = parts.next() else {
      continue;
    };
    let crate_dir = crate_name.replace('_', "-");
    let mod_segs: Vec<&str> =
      parts.take_while(|seg| !seg.chars().next().is_some_and(|c| c.is_ascii_uppercase())).collect();
    if mod_segs.is_empty() {
      continue;
    }
    let resolved_depth = (1..=mod_segs.len())
      .rev()
      .find(|&len| root.join(format!("crates/{crate_dir}/src/{}.rs", mod_segs[..len].join("/"))).is_file());
    let max_len = resolved_depth.unwrap_or(mod_segs.len());
    for len in 1..=max_len {
      files.push(format!("crates/{crate_dir}/src/{}.rs", mod_segs[..len].join("/")));
    }
    files.push(format!("crates/{crate_dir}/src/lib.rs"));
  }
}

fn collect_generated_source_files(root: &Path, files: &mut Vec<String>) {
  let generated_dir = root.join("verification/lean/FraktoryVerification/Generated");
  let Ok(entries) = fs::read_dir(generated_dir) else {
    return;
  };
  for entry in entries.flatten() {
    let path = entry.path();
    if !path.extension().is_some_and(|ext| ext == "lean") {
      continue;
    }
    let Ok(text) = fs::read_to_string(&path) else {
      continue;
    };
    for line in text.lines() {
      let Some(rel) = line.split("Source: '").nth(1).and_then(|rest| rest.split('\'').next()) else {
        continue;
      };
      if rel.starts_with("crates/") || rel.starts_with("tools/") {
        files.push(rel.to_owned());
      }
    }
  }
}

fn is_covered_by_verification(file: &str, verified_files: &[String], allowlist: &[AllowlistEntry]) -> bool {
  if verified_files.iter().any(|verified| file == verified) {
    return true;
  }
  allowlist.iter().any(|entry| {
    let _ = &entry.alt_verification;
    if entry.path.ends_with('/') {
      file.starts_with(&entry.path)
    } else {
      file == entry.path
    }
  })
}

fn load_declaration_text(root: &Path, pr_body_file: Option<&Path>, base: Option<&str>) -> Result<String, String> {
  if let Some(path) = pr_body_file {
    return fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()));
  }
  let resolved_base = base.map(str::to_owned).or_else(|| resolve_default_base(root));
  let range = match resolved_base {
    | Some(base_ref) => format!("{base_ref}..HEAD"),
    | None => "HEAD~1..HEAD".to_owned(),
  };
  let out = Command::new("git")
    .args(["log", "--format=%B", &range])
    .current_dir(root)
    .output()
    .map_err(|e| format!("git log: {e}"))?;
  if out.status.success() {
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
  } else {
    Ok(String::new())
  }
}

fn record_pr_json(
  endpoint: &str,
  pr: &Json,
  seen_prs: &mut BTreeSet<String>,
  bodies: &mut Vec<String>,
) -> Result<(), String> {
  let pr_id = match pr.get("number") {
    | Some(Json::Number(n)) => n.clone(),
    | Some(Json::String(s)) if !s.is_empty() => s.clone(),
    | _ => return Err(format!("gh api {endpoint} の PR 項目に number がありません")),
  };
  if !seen_prs.insert(pr_id) {
    return Ok(());
  }
  let body = match pr.get("body") {
    | Some(Json::String(s)) => s.clone(),
    | Some(Json::Null) | None => String::new(),
    | Some(_) => return Err(format!("gh api {endpoint} の PR 項目で body が文字列でも null でもありません")),
  };
  bodies.push(body);
  Ok(())
}

fn gh_api_json(root: &Path, endpoint: &str) -> Result<Json, String> {
  let output = Command::new("gh")
    .args(["api", endpoint])
    .current_dir(root)
    .output()
    .map_err(|e| format!("gh api {endpoint}: {e}"))?;
  if !output.status.success() {
    return Err(format!(
      "gh api {endpoint} が失敗しました (exit={:?}): {}",
      output.status.code(),
      String::from_utf8_lossy(&output.stderr).trim()
    ));
  }
  let raw = String::from_utf8(output.stdout).map_err(|_| format!("gh api {endpoint} の出力が UTF-8 でありません"))?;
  Json::read(endpoint, &raw).map_err(|e| format!("gh api {endpoint} の JSON 解析に失敗しました: {e}"))
}

fn extract_pr_number_from_subject(subject: &str) -> Option<&str> {
  let trimmed = subject.trim_end();
  let inner = trimmed.strip_suffix(')')?;
  let (_, num) = inner.rsplit_once("(#")?;
  if !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit()) {
    Some(num)
  } else {
    None
  }
}

fn commit_subject_pr_number(root: &Path, sha: &str) -> Result<Option<String>, String> {
  let out = Command::new("git")
    .args(["show", "-s", "--format=%s", sha])
    .current_dir(root)
    .output()
    .map_err(|e| format!("git show {sha}: {e}"))?;
  if !out.status.success() {
    return Err(format!("git show {sha} が失敗しました: {}", String::from_utf8_lossy(&out.stderr).trim()));
  }
  let subject = String::from_utf8_lossy(&out.stdout);
  Ok(extract_pr_number_from_subject(&subject).map(str::to_owned))
}

fn fetch_single_pr(
  root: &Path,
  repository: &str,
  pr_number: &str,
  seen_prs: &mut BTreeSet<String>,
  bodies: &mut Vec<String>,
) -> Result<(), String> {
  let endpoint = format!("repos/{repository}/pulls/{pr_number}");
  let json = gh_api_json(root, &endpoint)?;
  if json.as_object().is_none() {
    return Err(format!("gh api {endpoint} が JSON オブジェクトを返しませんでした"));
  }
  record_pr_json(&endpoint, &json, seen_prs, bodies)
}

fn fetch_merge_group_pr_bodies(root: &Path, base_sha: &str) -> Result<(usize, String), String> {
  let repository = env::var("GITHUB_REPOSITORY")
    .ok()
    .filter(|value| !value.trim().is_empty())
    .ok_or_else(|| "GITHUB_REPOSITORY 環境変数が未設定です".to_owned())?;
  let range = format!("{base_sha}..HEAD");
  let rev_list = Command::new("git")
    .args(["rev-list", &range])
    .current_dir(root)
    .output()
    .map_err(|e| format!("git rev-list: {e}"))?;
  if !rev_list.status.success() {
    return Err(format!("git rev-list {range} が失敗しました: {}", String::from_utf8_lossy(&rev_list.stderr).trim()));
  }
  let commits: Vec<&str> = std::str::from_utf8(&rev_list.stdout)
    .map_err(|_| "git rev-list の出力が UTF-8 でありません".to_owned())?
    .lines()
    .map(str::trim)
    .filter(|line| !line.is_empty())
    .collect();

  let mut seen_prs: BTreeSet<String> = BTreeSet::new();
  let mut bodies: Vec<String> = Vec::new();
  for sha in &commits {
    let endpoint = format!("repos/{repository}/commits/{sha}/pulls");
    let json = gh_api_json(root, &endpoint)?;
    let Some(pulls) = json.as_array() else {
      return Err(format!("gh api {endpoint} が JSON 配列を返しませんでした"));
    };
    if !pulls.is_empty() {
      for pr in pulls {
        record_pr_json(&endpoint, pr, &mut seen_prs, &mut bodies)?;
      }
      continue;
    }
    // 仮 squash コミットでは commits/{sha}/pulls が空配列になりうるため、コミット件名末尾 `(#<N>)` からフォールバックする。
    if let Some(pr_number) = commit_subject_pr_number(root, sha)? {
      fetch_single_pr(root, &repository, &pr_number, &mut seen_prs, &mut bodies)?;
    }
  }

  // 単一コミットで件名からも PR 番号が取れない場合のみ、merge_group.head_ref の `pr-<N>-` を補助的に参照する。
  if seen_prs.is_empty() && commits.len() == 1 {
    if let Ok(head_ref) = env::var("MERGE_GROUP_HEAD_REF") {
      if let Some((start, end)) = queue_pr_number(head_ref.as_bytes()) {
        fetch_single_pr(root, &repository, &head_ref[start..end], &mut seen_prs, &mut bodies)?;
      }
    }
  }

  Ok((seen_prs.len(), bodies.join("\n\n")))
}
