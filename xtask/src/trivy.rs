//! `cargo xtask trivy-summary`: the step `Summarize findings` of `security.yml`.
//!
//! Accepts either the single-scan form `cargo xtask trivy-summary <report> <scan name>` or the multi-scan form
//! `cargo xtask trivy-summary --scan <scan name> <report> <step outcome> [--scan ...]`.
//!
//! Reads the JSON report of Trivy as the former jq did (`.Results[]?` and, in each result, `.Vulnerabilities[]?`,
//! `.Misconfigurations[]?` and `.Secrets[]?`), gives each rule ID a number, and lets `fraktory-tool-decision`
//! (`workflow::trivy`) decide which findings count, how many there are of each ID, and whether the step fails. Only
//! the rule IDs and `.Status` (plus `.Class`/`.Target` for `lang-pkgs` on vulnerability scans) are read; no message of
//! this command holds any secret value or matched line, so secret values and matched lines never reach the log or the
//! summary. Workspace manifest discovery reads directory entries only and never opens file contents. Every report is
//! removed on every exit, as the former `trap 'rm -f "$REPORT"' EXIT` did.

use std::{cmp::Ordering, collections::BTreeSet, fs, io::ErrorKind, path::Path, process::ExitCode};

use fraktory_tool_decision::workflow::{
  succeeded,
  trivy::{decide, occurrences, Finding, Section, Verdict},
};
use quint_lean::Json;

use crate::ci::{exit, step_summary};

const USAGE: &str = "使い方: cargo xtask trivy-summary <Trivy の JSON> <スキャンの名前> | \
                     --scan <スキャンの名前> <Trivy の JSON> <ステップ結果> [--scan ...]";

const MANIFEST_NAMES: &[&str] = &[
  "Cargo.toml",
  "Cargo.lock",
  "package.json",
  "package-lock.json",
  "lake-manifest.json",
  "lakefile.toml",
  "lakefile.lean",
  "uv.lock",
  "pyproject.toml",
];

const EXCLUDED_DIRS: &[&str] = &["target", "node_modules", ".git", ".lake", "_apalache-out"];

struct ScanArg<'a> {
  name: &'a str,
  report: &'a str,
  outcome: &'a str,
}

enum Mode<'a> {
  Single { report: &'a str, name: &'a str },
  Multi(Vec<ScanArg<'a>>),
}

fn parse_args(args: &[String]) -> Option<Mode<'_>> {
  match args {
    | [report, name] if !report.starts_with("--") => Some(Mode::Single { report, name }),
    | _ if !args.is_empty() => {
      let (chunks, remainder) = args.as_chunks::<4>();
      if !remainder.is_empty() {
        return None;
      }
      let mut scans = Vec::with_capacity(chunks.len());
      for [flag, name, report, outcome] in chunks {
        if flag != "--scan" {
          return None;
        }
        scans.push(ScanArg { name, report, outcome });
      }
      Some(Mode::Multi(scans))
    },
    | _ => None,
  }
}

fn remove_report(report: &str) {
  if let Err(error) = fs::remove_file(report) {
    if error.kind() != ErrorKind::NotFound {
      eprintln!("{report} を消せない: {error}");
    }
  }
}

/// `trivy-summary`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let Some(mode) = parse_args(args) else {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  };
  match mode {
    | Mode::Single { report, name } => {
      let result = summarize(report, name, false);
      remove_report(report);
      exit(result)
    },
    | Mode::Multi(scans) => {
      let mut all_passed = true;
      for scan in &scans {
        let passed = run_one_scan(scan);
        remove_report(scan.report);
        if !passed {
          all_passed = false;
        }
      }
      if all_passed {
        ExitCode::SUCCESS
      } else {
        ExitCode::FAILURE
      }
    },
  }
}

fn run_one_scan(scan: &ScanArg<'_>) -> bool {
  if !succeeded(scan.outcome.as_bytes()) {
    let text = format!("## Trivy ({})\n\nTrivy failed before completing the scan.\n\n", scan.name);
    if let Err(error) = step_summary(&text) {
      eprintln!("{error}");
    }
    println!("::error::Trivy ({}) failed before completing the scan.", scan.name);
    return false;
  }
  match summarize(scan.report, scan.name, true) {
    | Ok(passed) => passed,
    | Err(message) => {
      let text = format!("## Trivy ({})\n\nCould not read the Trivy report.\n\n", scan.name);
      if let Err(error) = step_summary(&text) {
        eprintln!("{error}");
      }
      eprintln!("{message}");
      false
    },
  }
}

fn summarize(report: &str, name: &str, multi_scan: bool) -> Result<bool, String> {
  // 前の段の [[ -s "$REPORT" ]] と同じく、ファイルがあって空でないか。
  let nonempty = fs::metadata(report).is_ok_and(|metadata| metadata.len() > 0);
  let collect_lang_pkgs = name == "vulnerabilities";
  let (findings, ids, lang_pkgs) =
    if nonempty { read(report, collect_lang_pkgs)? } else { (Vec::new(), Ids::default(), Vec::new()) };
  let verdict = decide(nonempty, &findings);
  if let Verdict::MissingReport = verdict {
    if multi_scan {
      step_summary(&format!("## Trivy ({name})\n\nTrivy report is missing or empty.\n\n"))?;
    }
    println!("::error::The Trivy report is missing or empty.");
    return Ok(false);
  }
  let mut text = format!("## Trivy ({name})\n\n");
  if collect_lang_pkgs {
    let manifests = collect_workspace_manifests(Path::new("."));
    if multi_scan || !manifests.is_empty() || !lang_pkgs.is_empty() {
      append_manifest_summary(&mut text, &manifests, &lang_pkgs);
    }
  }
  let rows = rows(&findings, &ids)?;
  if rows.is_empty() {
    text.push_str("検出なし\n");
  } else {
    text.push_str("| ID | 件数 |\n|----|------|\n");
    for (id, count) in rows {
      text.push_str(&format!("| {id} | {count} |\n"));
    }
  }
  if multi_scan {
    text.push('\n');
  }
  step_summary(&text)?;
  if verdict.passes() {
    return Ok(true);
  }
  println!("::error::Trivy found issues. See the job summary for the rule IDs and counts.");
  Ok(false)
}

fn append_manifest_summary(text: &mut String, manifests: &[String], lang_pkgs: &[String]) {
  text.push_str("走査対象マニフェスト: ");
  if manifests.is_empty() {
    text.push_str("なし\n");
  } else {
    let joined = manifests.iter().map(|path| format!("`{path}`")).collect::<Vec<_>>().join(", ");
    text.push_str(&joined);
    text.push('\n');
  }
  if !lang_pkgs.is_empty() {
    let joined = lang_pkgs.iter().map(|path| format!("`{path}`")).collect::<Vec<_>>().join(", ");
    text.push_str(&format!("Trivy `lang-pkgs` 検出対象: {joined}\n"));
  }
  let excluded = EXCLUDED_DIRS.iter().map(|dir| format!("`{dir}`")).collect::<Vec<_>>().join(", ");
  text.push_str(&format!("除外ディレクトリ: {excluded}\n\n"));
}

/// Lists existing dependency manifest paths under `root` without opening or reading any file contents.
fn collect_workspace_manifests(root: &Path) -> Vec<String> {
  let mut found = Vec::new();
  walk_manifests(root, "", &mut found);
  found.sort();
  found
}

fn walk_manifests(dir: &Path, prefix: &str, found: &mut Vec<String>) {
  let Ok(entries) = fs::read_dir(dir) else {
    return;
  };
  let mut items = Vec::new();
  for entry in entries.flatten() {
    let Ok(file_type) = entry.file_type() else {
      continue;
    };
    if file_type.is_symlink() {
      continue;
    }
    let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
      continue;
    };
    items.push((name, entry.path(), file_type.is_dir(), file_type.is_file()));
  }
  items.sort_by(|left, right| left.0.cmp(&right.0));
  for (name, path, is_dir, is_file) in items {
    if is_dir {
      if EXCLUDED_DIRS.contains(&name.as_str()) {
        continue;
      }
      let next_prefix = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
      walk_manifests(&path, &next_prefix, found);
    } else if is_file && MANIFEST_NAMES.contains(&name.as_str()) {
      let relative = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
      found.push(relative);
    }
  }
}

/// The rows of the table: each rule ID that has counted findings, in the order of jq's `group_by(.)`, with its count.
fn rows(findings: &[Finding], ids: &Ids) -> Result<Vec<(String, usize)>, String> {
  let mut order: Vec<u32> = (0..ids.keys.len()).map(|index| u32::try_from(index).expect("few IDs")).collect();
  order.sort_by(|left, right| ids.keys[*left as usize].cmp(&ids.keys[*right as usize]));
  let mut rows = Vec::new();
  for id in order {
    let count = occurrences(findings, id);
    if count > 0 {
      rows.push((ids.keys[id as usize].text()?, count));
    }
  }
  Ok(rows)
}

/// A rule ID as jq compares and prints it: `null < false < true < numbers < strings < arrays < objects`.
#[derive(Clone, Debug)]
enum Key {
  Null,
  Bool(bool),
  /// The value, and the text of its first occurrence (jq prints the first of a group).
  Number(f64, String),
  String(String),
  /// An array or an object. jq can group them, but a rule ID of Trivy is never one, so the table refuses them.
  Other(u8),
}

impl Key {
  fn of(value: Option<&Json>) -> Self {
    match value {
      | None | Some(Json::Null) => Self::Null,
      | Some(Json::Bool(value)) => Self::Bool(*value),
      | Some(Json::Number(text)) => Self::Number(text.parse().unwrap_or(f64::NAN), text.clone()),
      | Some(Json::String(text)) => Self::String(text.clone()),
      | Some(Json::Array(_)) => Self::Other(0),
      | Some(Json::Object(_)) => Self::Other(1),
    }
  }

  const fn rank(&self) -> u8 {
    match self {
      | Self::Null => 0,
      | Self::Bool(false) => 1,
      | Self::Bool(true) => 2,
      | Self::Number(..) => 3,
      | Self::String(_) => 4,
      | Self::Other(kind) => 5 + *kind,
    }
  }

  fn cmp(&self, other: &Self) -> Ordering {
    match (self, other) {
      | (Self::Number(left, _), Self::Number(right, _)) => left.total_cmp(right),
      | (Self::String(left), Self::String(right)) => left.as_bytes().cmp(right.as_bytes()),
      | _ => self.rank().cmp(&other.rank()),
    }
  }

  /// The text of `"\(.)"` in jq.
  fn text(&self) -> Result<String, String> {
    match self {
      | Self::Null => Ok("null".to_owned()),
      | Self::Bool(value) => Ok(value.to_string()),
      | Self::Number(_, text) => Ok(text.clone()),
      | Self::String(text) => Ok(text.clone()),
      | Self::Other(_) => Err("Trivy の結果のルールの ID が、文字列、数、真偽値、null のどれでもない".to_owned()),
    }
  }
}

/// The rule IDs met so far. The number of an ID is its index; IDs that jq groups together share one.
#[derive(Default)]
struct Ids {
  keys: Vec<Key>,
}

impl Ids {
  fn number(&mut self, value: Option<&Json>) -> u32 {
    let key = Key::of(value);
    let index = match self.keys.iter().position(|known| known.cmp(&key) == Ordering::Equal && same_kind(known, &key)) {
      | Some(index) => index,
      | None => {
        self.keys.push(key);
        self.keys.len() - 1
      },
    };
    u32::try_from(index).expect("fewer IDs than u32::MAX")
  }
}

/// Arrays and objects compare equal by rank alone; they are never grouped with each other, since the table refuses
/// them anyway.
const fn same_kind(left: &Key, right: &Key) -> bool {
  !matches!((left, right), (Key::Other(_), Key::Other(_)))
}

/// jq's `.<key>`: the member of an object (the last one, when a key repeats), `null` for `null`, an error otherwise.
fn field<'a>(value: &'a Json, key: &str, path: &str) -> Result<Option<&'a Json>, String> {
  match value {
    | Json::Object(members) => Ok(members.iter().rev().find(|(name, _)| name == key).map(|(_, value)| value)),
    | Json::Null => Ok(None),
    | _ => Err(format!("Trivy の結果を読めない: {path} が object でも null でもない")),
  }
}

/// jq's `.[]?`: the items of an array, the values of an object, nothing otherwise.
fn each(value: Option<&Json>) -> Vec<&Json> {
  match value {
    | Some(Json::Array(items)) => items.iter().collect(),
    | Some(Json::Object(members)) => members.iter().map(|(_, value)| value).collect(),
    | _ => Vec::new(),
  }
}

fn read(report: &str, collect_lang_pkgs: bool) -> Result<(Vec<Finding>, Ids, Vec<String>), String> {
  let bytes = fs::read(report).map_err(|error| format!("{report} を読めない: {error}"))?;
  let text = String::from_utf8(bytes).map_err(|_| format!("{report} が UTF-8 でない"))?;
  let mut findings = Vec::new();
  let mut ids = Ids::default();
  let mut lang_pkgs = BTreeSet::new();
  // jq は空白だけの入力を値の無い入力として読み、何も出さずに 0 で終わる。
  if text.trim_matches([' ', '\t', '\n', '\r']).is_empty() {
    return Ok((findings, ids, Vec::new()));
  }
  let json = Json::read(report, &text).map_err(|error| error.to_string())?;
  for result in each(field(&json, "Results", ".")?) {
    if collect_lang_pkgs {
      let class = field(result, "Class", ".Results[]")?.and_then(Json::as_str);
      if class == Some("lang-pkgs") {
        if let Some(target) = field(result, "Target", ".Results[]")?.and_then(Json::as_str) {
          lang_pkgs.insert(target.to_owned());
        }
      }
    }
    for vulnerability in each(field(result, "Vulnerabilities", ".Results[]")?) {
      let id = field(vulnerability, "VulnerabilityID", ".Results[].Vulnerabilities[]")?;
      findings.push(Finding::new(Section::Vulnerability, b"", ids.number(id)));
    }
    for misconfiguration in each(field(result, "Misconfigurations", ".Results[]")?) {
      let path = ".Results[].Misconfigurations[]";
      let status = field(misconfiguration, "Status", path)?.and_then(Json::as_str).unwrap_or("");
      let id = field(misconfiguration, "ID", path)?;
      findings.push(Finding::new(Section::Misconfiguration, status.as_bytes(), ids.number(id)));
    }
    for secret in each(field(result, "Secrets", ".Results[]")?) {
      let id = field(secret, "RuleID", ".Results[].Secrets[]")?;
      findings.push(Finding::new(Section::Secret, b"", ids.number(id)));
    }
  }
  Ok((findings, ids, lang_pkgs.into_iter().collect()))
}
