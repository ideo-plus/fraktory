//! `cargo xtask trivy-summary <report> <scan name>`: the step `Summarize findings` of `security.yml`.
//!
//! Reads the JSON report of Trivy as the former jq did (`.Results[]?` and, in each result, `.Vulnerabilities[]?`,
//! `.Misconfigurations[]?` and `.Secrets[]?`), gives each rule ID a number, and lets `fraktory-tool-decision`
//! (`workflow::trivy`) decide which findings count, how many there are of each ID, and whether the step fails. Only
//! the rule IDs and `.Status` are read; no message of this command holds any other part of the report, so the secret
//! values and the matched lines never reach the log or the summary. The report is removed on every exit, as the
//! former `trap 'rm -f "$REPORT"' EXIT` did.

use std::{cmp::Ordering, fs, io::ErrorKind, process::ExitCode};

use fraktory_tool_decision::workflow::trivy::{decide, occurrences, Finding, Section, Verdict};
use quint_lean::Json;

use crate::ci::{exit, step_summary};

const USAGE: &str = "使い方: cargo xtask trivy-summary <Trivy の JSON> <スキャンの名前>";

/// `trivy-summary`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let [report, name] = args else {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  };
  let result = summarize(report, name);
  if let Err(error) = fs::remove_file(report) {
    if error.kind() != ErrorKind::NotFound {
      eprintln!("{report} を消せない: {error}");
    }
  }
  exit(result)
}

fn summarize(report: &str, name: &str) -> Result<bool, String> {
  // [[ -s "$REPORT" ]]: the file exists and is not empty.
  let nonempty = fs::metadata(report).is_ok_and(|metadata| metadata.len() > 0);
  let (findings, ids) = if nonempty { read(report)? } else { (Vec::new(), Ids::default()) };
  let verdict = decide(nonempty, &findings);
  if let Verdict::MissingReport = verdict {
    println!("::error::The Trivy report is missing or empty.");
    return Ok(false);
  }
  let mut text = format!("## Trivy ({name})\n\n");
  let rows = rows(&findings, &ids)?;
  if rows.is_empty() {
    text.push_str("検出なし\n");
  } else {
    text.push_str("| ID | 件数 |\n|----|------|\n");
    for (id, count) in rows {
      text.push_str(&format!("| {id} | {count} |\n"));
    }
  }
  step_summary(&text)?;
  if verdict.passes() {
    return Ok(true);
  }
  println!("::error::Trivy found issues. See the job summary for the rule IDs and counts.");
  Ok(false)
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

fn read(report: &str) -> Result<(Vec<Finding>, Ids), String> {
  let bytes = fs::read(report).map_err(|error| format!("{report} を読めない: {error}"))?;
  let text = String::from_utf8(bytes).map_err(|_| format!("{report} が UTF-8 でない"))?;
  let mut findings = Vec::new();
  let mut ids = Ids::default();
  // jq は空白だけの入力を値の無い入力として読み、何も出さずに 0 で終わる。
  if text.trim_matches([' ', '\t', '\n', '\r']).is_empty() {
    return Ok((findings, ids));
  }
  let json = Json::read(report, &text).map_err(|error| error.to_string())?;
  for result in each(field(&json, "Results", ".")?) {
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
  Ok((findings, ids))
}
