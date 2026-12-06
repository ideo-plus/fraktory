//! The list of the sections of a pinned specification, and how the requirements handle each section.
//!
//! The list for `<name>.md` is `<name>.sections.tsv` beside it. Each row is `<section>\t<title>\t<handling>\t<reason>`,
//! and a line that starts with `#` is a comment. The rules are in `docs/requirements/README.md`.

use std::{
  collections::BTreeSet,
  fmt,
  path::{Path, PathBuf},
};

use crate::Location;

/// A section of the specification as a source line names it: `§2.6` or `付録 C`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SectionId(String);

impl SectionId {
  /// Every section named in `text`, in order. `§` followed by numbers joined with `.` names a numbered section, and
  /// `付録` followed by a capital letter names an appendix.
  pub fn find_all(text: &str) -> Vec<Self> {
    let mut sections = Vec::new();
    for (start, marker) in text.match_indices(['§', '付']) {
      let rest = &text[start + marker.len()..];
      if marker == "§" {
        let number: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        let number = number.trim_end_matches('.');
        if number.starts_with(|c: char| c.is_ascii_digit()) {
          sections.push(Self(format!("§{number}")));
        }
      } else if let Some(letter) = rest.strip_prefix('録').map(|after| after.trim_start_matches(' ')) {
        if let Some(letter) = letter.chars().next().filter(char::is_ascii_uppercase) {
          sections.push(Self(format!("付録 {letter}")));
        }
      }
    }
    sections
  }

  /// The section when `text` is exactly one section id.
  fn parse(text: &str) -> Option<Self> {
    match Self::find_all(text).as_slice() {
      | [section] if section.0 == text => Some(section.clone()),
      | _ => None,
    }
  }
}

impl fmt::Display for SectionId {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(&self.0)
  }
}

/// How the requirements handle a section.
#[derive(Debug, PartialEq, Eq)]
pub enum Handling {
  /// At least one requirement must name the section in its source line.
  Required,
  /// Not normative, or used only to cross-check the requirements.
  Excluded,
  /// Normative, but its requirements are not written yet. The trace reports it as a defect; it names what is left.
  Pending,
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
      let handling = match handling {
        | "要求" => Handling::Required,
        | "対象外" => Handling::Excluded,
        | "未着手" => Handling::Pending,
        | _ => {
          malformed.push(malformed_row(None));
          continue;
        },
      };
      let Some(id) = SectionId::parse(id).filter(|_| !title.is_empty()) else {
        malformed.push(malformed_row(None));
        continue;
      };
      if handling != Handling::Required && reason.trim().is_empty() {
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

  pub fn count(&self, handling: &Handling) -> usize {
    self.rows.iter().filter(|row| &row.handling == handling).count()
  }
}
