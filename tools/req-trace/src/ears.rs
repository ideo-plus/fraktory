//! Thin formatting wrapper around `fraktory_tool_decision::req_trace` EARS checks.

use std::fmt;

use fraktory_tool_decision::req_trace::check_ears_statement;
pub use fraktory_tool_decision::req_trace::EarsType;

/// Parses a Japanese EARS template name by delegating to `fraktory_tool_decision`.
pub fn parse_ears_type(name: &str) -> Option<EarsType> {
  EarsType::parse_bytes(name.as_bytes())
}

/// Japanese display label for `EarsType`.
pub const fn ears_type_label(ears: EarsType) -> &'static str {
  match ears {
    | EarsType::Ubiquitous => "常時",
    | EarsType::EventDriven => "事象",
    | EarsType::StateDriven => "状態",
    | EarsType::Optional => "任意の機能",
    | EarsType::Unwanted => "望まない振る舞い",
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
      | Self::NotShall => write!(f, "の文が「なければならない。」で終わらない"),
      | Self::Parenthetical => write!(f, "の文に括弧の補足がある"),
      | Self::Opening(ears) => write!(f, "の文の書き出しが EARS の型（{}）と合わない", ears_type_label(*ears)),
    }
  }
}

/// Checks the statement against the form by delegating to `fraktory_tool_decision::req_trace::check_ears_statement`.
pub fn check(statement: &str, ears: Option<EarsType>) -> Vec<FormProblem> {
  let report = check_ears_statement(statement.as_bytes(), ears);
  let mut problems = Vec::new();
  if report.not_one_sentence {
    problems.push(FormProblem::NotOneSentence { full_stops: report.full_stops });
  }
  if report.not_shall {
    problems.push(FormProblem::NotShall);
  }
  if report.parenthetical {
    problems.push(FormProblem::Parenthetical);
  }
  if report.opening_mismatch {
    if let Some(ears) = ears {
      problems.push(FormProblem::Opening(ears));
    }
  }
  problems
}
