//! The form of a requirement statement: one Japanese sentence in one of the five EARS templates of
//! `docs/requirements/README.md`.

use std::fmt;

/// The EARS template a requirement names in its `EARS の型` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarsType {
  Ubiquitous,
  EventDriven,
  StateDriven,
  Optional,
  Unwanted,
}

impl EarsType {
  const ALL: [Self; 5] = [Self::Ubiquitous, Self::EventDriven, Self::StateDriven, Self::Optional, Self::Unwanted];

  pub fn parse(name: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|ears| ears.name() == name)
  }

  const fn name(self) -> &'static str {
    match self {
      | Self::Ubiquitous => "常時",
      | Self::EventDriven => "事象",
      | Self::StateDriven => "状態",
      | Self::Optional => "任意の機能",
      | Self::Unwanted => "望まない振る舞い",
    }
  }

  /// The words that end the clause before the system in the template. The ubiquitous template has no such clause.
  const fn opening(self) -> Option<&'static str> {
    match self {
      | Self::Ubiquitous => None,
      | Self::EventDriven => Some("とき、"),
      | Self::StateDriven => Some("の間、"),
      | Self::Optional => Some("を持つ場合、"),
      | Self::Unwanted => Some("ならば、"),
    }
  }
}

impl fmt::Display for EarsType {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(self.name())
  }
}

/// A way a statement breaks the form.
#[derive(Debug)]
pub enum FormProblem {
  NotOneSentence { full_stops: usize },
  NotShall,
  Parenthetical,
  Opening(EarsType),
}

impl fmt::Display for FormProblem {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | Self::NotOneSentence { full_stops } => write!(f, "の文が1文でない（「。」が {full_stops} 個ある）"),
      | Self::NotShall => write!(f, "の文が「しなければならない。」で終わらない"),
      | Self::Parenthetical => write!(f, "の文に括弧の補足がある"),
      | Self::Opening(ears) => write!(f, "の文の書き出しが EARS の型（{ears}）と合わない"),
    }
  }
}

/// Checks the statement against the form. Inline code is left out first, so that a `。` or a parenthesis in a code
/// span does not count. The opening is checked only when the EARS type is known.
pub fn check(statement: &str, ears: Option<EarsType>) -> Vec<FormProblem> {
  let prose = without_inline_code(statement);
  let mut problems = Vec::new();
  let full_stops = prose.matches('。').count();
  if full_stops != 1 || !prose.ends_with('。') {
    problems.push(FormProblem::NotOneSentence { full_stops });
  }
  if !prose.ends_with("しなければならない。") {
    problems.push(FormProblem::NotShall);
  }
  if prose.contains(['（', '）', '(', ')']) {
    problems.push(FormProblem::Parenthetical);
  }
  if let Some(ears) = ears {
    if !opens_as(&prose, ears) {
      problems.push(FormProblem::Opening(ears));
    }
  }
  problems
}

/// Whether the text before the system (`<システム>は、`) ends its clause with the words of `ears` and of no other
/// template. The text before the first `は、` holds the opening clause and the system; a list with `、` inside the
/// opening clause does not move it.
fn opens_as(prose: &str, ears: EarsType) -> bool {
  let Some(system_end) = prose.find("は、") else {
    return false;
  };
  let head = &prose[..system_end];
  EarsType::ALL
    .into_iter()
    .filter_map(|other| other.opening().map(|words| (other, words)))
    .all(|(other, words)| head.contains(words) == (other == ears))
}

fn without_inline_code(text: &str) -> String {
  text.split('`').enumerate().map(|(index, part)| if index % 2 == 0 { part } else { "X" }).collect()
}
