//! Thin I/O and TSV reader for specification sections, delegating handling and ID validation to
//! `fraktory_tool_decision::req_trace`.

use std::{
  collections::BTreeSet,
  fmt,
  path::{Path, PathBuf},
};

pub use fraktory_tool_decision::req_trace::SectionHandling as Handling;
use fraktory_tool_decision::req_trace::{decide_section_row_reason_ok, is_valid_section_id};

use crate::Location;

/// A section of the specification as a source line names it: `§2.6` or `付録 C`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SectionId(String);

impl SectionId {
  /// Every section named in `text`, in order.
  pub fn find_all(text: &str) -> Vec<Self> {
    let mut sections = Vec::new();
    for (start, marker) in text.match_indices(['§', '付']) {
      let rest = &text[start + marker.len()..];
      if marker == "§" {
        let number: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        let number = number.trim_end_matches('.');
        let candidate = format!("§{number}");
        if is_valid_section_id(candidate.as_bytes()) {
          sections.push(Self(candidate));
        }
      } else if let Some(letter) = rest.strip_prefix('録').map(|after| after.trim_start_matches(' ')) {
        if let Some(letter) = letter.chars().next() {
          let candidate = format!("付録 {letter}");
          if is_valid_section_id(candidate.as_bytes()) {
            sections.push(Self(candidate));
          }
        }
      }
    }
    sections
  }

  /// The section when `text` is exactly one valid section id.
  fn parse(text: &str) -> Option<Self> {
    is_valid_section_id(text.as_bytes()).then(|| Self(text.to_owned()))
  }
}

impl fmt::Display for SectionId {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

#[derive(Debug)]
pub struct SectionRow {
  pub id: SectionId,
  pub handling: Handling,
  pub location: Location,
}

/// A row of the list that cannot be read, with what is wrong when it is more than the shape of the row.
#[derive(Debug)]
pub struct MalformedRow {
  pub location: Location,
  pub line: String,
  pub detail: Option<String>,
}

#[derive(Debug)]
pub struct SectionList {
  pub rows: Vec<SectionRow>,
}

impl SectionList {
  /// The path of the list for the requirements file `requirements`.
  pub fn path_for(requirements: &Path) -> PathBuf {
    let stem = requirements.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
    requirements.with_file_name(format!("{stem}.sections.tsv"))
  }

  pub fn read(path: &Path, text: &str, malformed: &mut Vec<MalformedRow>) -> Self {
    let mut rows: Vec<SectionRow> = Vec::new();
    let mut seen = BTreeSet::new();
    for (index, line) in text.lines().enumerate() {
      if line.is_empty() || line.starts_with('#') {
        continue;
      }
      let location = Location { path: path.to_owned(), line: index + 1 };
      let malformed_row =
        |detail: Option<String>| MalformedRow { location: location.clone(), line: line.to_owned(), detail };
      let columns: Vec<&str> = line.split('\t').collect();
      let (id, title, handling, reason) = match columns.as_slice() {
        | [id, title, handling] => (*id, *title, *handling, ""),
        | [id, title, handling, reason] => (*id, *title, *handling, *reason),
        | _ => {
          malformed.push(malformed_row(None));
          continue;
        },
      };
      let Some(handling) = Handling::parse_bytes(handling.as_bytes()) else {
        malformed.push(malformed_row(None));
        continue;
      };
      let Some(id) = SectionId::parse(id).filter(|_| !title.is_empty()) else {
        malformed.push(malformed_row(None));
        continue;
      };
      if !decide_section_row_reason_ok(handling, reason.trim().is_empty()) {
        malformed.push(malformed_row(Some(String::from("対象外と未着手には理由が要る"))));
        continue;
      }
      if !seen.insert(id.clone()) {
        malformed.push(malformed_row(Some(format!("{id} が2回ある"))));
        continue;
      }
      rows.push(SectionRow { id, handling, location });
    }
    Self { rows }
  }

  pub fn contains(&self, id: &SectionId) -> bool {
    self.rows.iter().any(|row| &row.id == id)
  }

  pub fn count(&self, handling: Handling) -> usize {
    self.rows.iter().filter(|row| row.handling == handling).count()
  }
}
