//! `cargo xtask workflow-triggers`: sends GitHub events to Review Thread Resolution and checks which make a run and a
//! job.
//!
//! The command keeps the checks of the former `scripts/test-workflow-triggers.mjs`: the table of events against the
//! current `.github/workflows/review-thread-resolution.yml`, and the negative controls (the definition before the fix,
//! the definition without `edited`, the definition without `merge_group`, and the condition that skips bot reviews
//! without a body), each with the same violations as before. It adds one check: the subscription rules of the
//! reference model `models/tooling/workflow.qnt` hold for every combination of the events it knows. The exit code is
//! 0 when every check passes, 1 when one fails, and 2 for a wrong use.
//!
//! `fraktory-tool-decision` makes the decision (`workflow::trigger`). This file reads the workflow and the `if:`
//! expressions, reads the properties of the events, and renders the results.
//!
//! `--matrix` prints the outcome of every event of the table for each definition, `--eval <expression>...` prints the
//! value of each expression for every event of the table, and `--read <workflow>` prints what the reader takes from a
//! workflow. The tests compare them with the mjs.

mod definition;
mod events;
mod expression;
mod payload;

use std::{fs, process::ExitCode};

use fraktory_tool_decision::workflow::trigger::{decide, evaluate, subscribed, Outcome, Value};

use self::{
  definition::Definition,
  events::{Event, BEFORE, EVALUATED, NO_RUN, SKIPPED, SKIP_BOT_NO_BODY},
  expression::{parse, push, unwrap},
  payload::{Js, Numbering},
};
use crate::quint_lean::repository_root;

const USAGE: &str = "使い方: cargo xtask workflow-triggers [--matrix | --eval <式>... | --read <workflow>]";
const WORKFLOW: &str = ".github/workflows/review-thread-resolution.yml";
const TYPES_WITH_EDITED: &str = "types: [opened, synchronize, reopened, edited]";
const TYPES_WITHOUT_EDITED: &str = "types: [opened, synchronize, reopened]";
const MERGE_GROUP: &str = "  merge_group:\n    types: [checks_requested]\n";

/// Runs the command with the arguments after `workflow-triggers`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let result = match args {
    | [] => checks(),
    | [flag] if flag == "--matrix" => matrix(),
    | [flag, expressions @ ..] if flag == "--eval" => {
      for (index, expression) in expressions.iter().enumerate() {
        eval_table(index, expression);
      }
      Ok(true)
    },
    | [flag, path] if flag == "--read" => {
      fs::read_to_string(path).map_err(|error| format!("{path}: {error}")).map(|text| {
        print_definition(&text);
        true
      })
    },
    | _ => {
      eprintln!("{USAGE}");
      return ExitCode::from(2);
    },
  };
  match result {
    | Ok(true) => ExitCode::SUCCESS,
    | Ok(false) => ExitCode::FAILURE,
    | Err(message) => {
      eprintln!("{message}");
      ExitCode::FAILURE
    },
  }
}

/// Numbers exact strings, for the `types:` and `branches:` lists and the names they hold.
#[derive(Default)]
struct Exact(Vec<String>);

impl Exact {
  fn id(&mut self, text: &str) -> u32 {
    let index = self.0.iter().position(|known| known == text).unwrap_or_else(|| {
      self.0.push(text.to_owned());
      self.0.len() - 1
    });
    u32::try_from(index).expect("fewer than 2^32 names")
  }

  fn list(&mut self, list: Option<&Vec<String>>) -> Option<Vec<u32>> {
    list.map(|names| names.iter().map(|name| self.id(name)).collect())
  }

  fn name(&mut self, value: Option<&Js>) -> Option<u32> {
    match value {
      | Some(Js::Text(text)) => Some(self.id(text)),
      | _ => None,
    }
  }
}

fn context(event: &Event) -> Js {
  Js::object(&[
    ("github", Js::object(&[("event_name", Js::text(event.name)), ("event", event.payload.clone())])),
    ("inputs", Js::object(&[])),
  ])
}

/// What the event does to the workflow: `no run`, `skipped`, or `evaluated`.
fn outcome(definition: &Definition, event: &Event) -> Result<&'static str, String> {
  let filter = definition.triggers.get(event.name);
  let mut exact = Exact::default();
  let types = exact.list(filter.and_then(|filter| filter.types.as_ref()));
  let branches = exact.list(filter.and_then(|filter| filter.branches.as_ref()));
  let action = exact.name(event.payload.get("action"));
  let base = if branches.is_some() && types.as_ref().is_none_or(|types| action.is_some_and(|a| types.contains(&a))) {
    let base = event
      .payload
      .get("pull_request")
      .and_then(|pr| pr.get("base"))
      .ok_or_else(|| format!("{} に pull_request.base が無いので branches を比べられない", event.name))?;
    exact.name(base.get("ref"))
  } else {
    None
  };
  if !subscribed(filter.is_some(), types.as_deref(), action, branches.as_deref(), base) {
    return Ok(NO_RUN);
  }
  let context = context(event);
  let mut numbering = Numbering::default();
  let mut nodes = Vec::new();
  let mut entries = Vec::new();
  for job_if in &definition.entry_job_ifs {
    entries.push(push(&parse(job_if)?, &context, &mut numbering, &mut nodes));
  }
  match decide(true, &nodes, &entries) {
    | Some(Outcome::Evaluated) => Ok(EVALUATED),
    | Some(Outcome::Skipped) => Ok(SKIPPED),
    | Some(Outcome::NoRun) => Ok(NO_RUN),
    | None => Err(format!("if: の式が大きすぎて評価できない（{} 個の節）", nodes.len())),
  }
}

fn violations(definition: &Definition) -> Result<Vec<String>, String> {
  let mut found = Vec::new();
  for (name, event, expected) in events::table() {
    let actual = outcome(definition, &event)?;
    if actual != expected {
      found.push(format!("{name}: {actual}（期待は {expected}）"));
    }
  }
  Ok(found)
}

fn current_text() -> Result<String, String> {
  let path = repository_root()?.join(WORKFLOW);
  fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The definitions of `--matrix`, by name.
fn definitions(text: &str) -> Result<Vec<(&'static str, Definition)>, String> {
  let current = definition::read(text)?;
  let with_skip = Definition {
    triggers: current.triggers.clone(),
    entry_job_ifs: current
      .entry_job_ifs
      .iter()
      .map(|job_if| format!("({}) && {SKIP_BOT_NO_BODY}", unwrap(job_if)))
      .collect(),
  };
  Ok(vec![
    ("current", current),
    ("before", definition::read(BEFORE)?),
    ("without-edited", definition::read(&replaced(text, TYPES_WITH_EDITED, TYPES_WITHOUT_EDITED)?)?),
    ("without-merge-group", definition::read(&replaced(text, MERGE_GROUP, "")?)?),
    ("skip-bot-no-body", with_skip),
  ])
}

/// Replaces the first `from` with `to`, and fails when the text does not hold `from`: a negative control that changes
/// nothing would pass for the wrong reason.
fn replaced(text: &str, from: &str, to: &str) -> Result<String, String> {
  if text.contains(from) {
    Ok(text.replacen(from, to, 1))
  } else {
    Err(format!("負の対照を作れない: {WORKFLOW} に {from:?} が無い"))
  }
}

fn checks() -> Result<bool, String> {
  let text = current_text()?;
  let named = definitions(&text)?;
  let expected: [(&str, &str, Vec<&str>); 5] = [
    ("PR のイベントだけで run を作り、レビューと merge_group を評価する", "current", vec![]),
    (
      "直す前の定義では、コメントと ready_for_review で run ができ、base の付け替えと merge_group で run ができなかった",
      "before",
      vec![
        "draft を ready にする: evaluated（期待は no run）",
        "PR の本文の編集: no run（期待は skipped）",
        "PR のタイトルの編集: no run（期待は skipped）",
        "base を main に付け替える: no run（期待は evaluated）",
        "ボットのスレッドへの返信のコメント: evaluated（期待は no run）",
        "人のスレッドへの返信のコメント: evaluated（期待は no run）",
        "人のトップレベルの対応済み: evaluated（期待は no run）",
        "CodeRabbit の要約の編集: evaluated（期待は no run）",
        "Codex のトップレベルのコメント: evaluated（期待は no run）",
        "マージキューの検査: no run（期待は evaluated）",
      ],
    ),
    (
      "edited を購読しないと、base を main に付け替えた PR に status が付かない",
      "without-edited",
      vec![
        "PR の本文の編集: no run（期待は skipped）",
        "PR のタイトルの編集: no run（期待は skipped）",
        "base を main に付け替える: no run（期待は evaluated）",
      ],
    ),
    (
      "merge_group を購読しないと、マージキューのコミットに status が付かない",
      "without-merge-group",
      vec!["マージキューの検査: no run（期待は evaluated）"],
    ),
    (
      "ボットの本文の無いレビューを飛ばすと、新しいスレッドを取りこぼす",
      "skip-bot-no-body",
      vec![
        "ボットのスレッドへの返信: skipped（期待は evaluated）",
        "ボットの本文を省いた新しい指摘のレビュー: skipped（期待は evaluated）",
        "ボットの本文が空のレビュー: skipped（期待は evaluated）",
      ],
    ),
  ];
  let mut failed = 0;
  for (title, name, want) in &expected {
    let definition = &named.iter().find(|(key, _)| key == name).expect("every definition is named").1;
    let got = violations(definition)?;
    failed += usize::from(!report(title, &got, want));
  }
  let rules = rule_violations(&named[0].1)?;
  failed +=
    usize::from(!report("models/tooling/workflow.qnt の購読の決まりが、イベントのすべての組で成り立つ", &rules, &[]));
  println!("ℹ tests {}\nℹ pass {}\nℹ fail {failed}", expected.len() + 1, expected.len() + 1 - failed);
  Ok(failed == 0)
}

fn report(title: &str, got: &[String], want: &[&str]) -> bool {
  if got.iter().map(String::as_str).eq(want.iter().copied()) {
    println!("✔ {title}");
    return true;
  }
  println!("✖ {title}\n  得た違反:");
  for line in got {
    println!("    {line}");
  }
  println!("  期待した違反:");
  for line in want {
    println!("    {line}");
  }
  false
}

/// The rules of `workflow.qnt` (`commentsNeverRun`, `readyForReviewAndOtherBasesNeverRun`,
/// `editedEvaluatedOnlyOnBaseChange`, `pullRequestUpdatesEvaluated`, `reviewsEvaluated`,
/// `mergeGroupScheduleAndDispatchEvaluated`), checked on the real workflow for every event made of the names, the
/// actions, the base branches, the shapes of `changes`, the senders, and the review bodies below.
fn rule_violations(current: &Definition) -> Result<Vec<String>, String> {
  const NAMES: [&str; 7] = [
    "pull_request",
    "pull_request_review",
    "pull_request_review_comment",
    "issue_comment",
    "merge_group",
    "schedule",
    "workflow_dispatch",
  ];
  const ACTIONS: [&str; 11] = [
    "",
    "opened",
    "synchronize",
    "reopened",
    "edited",
    "ready_for_review",
    "submitted",
    "dismissed",
    "created",
    "deleted",
    "checks_requested",
  ];
  let mut found = Vec::new();
  for name in NAMES {
    for action in ACTIONS {
      for base in ["main", "feature"] {
        for changes in ["none", "other", "base"] {
          for login in ["j5ik2o", "coderabbitai[bot]"] {
            for body in [None, Some(""), Some("本文")] {
              let event = rule_event(name, action, base, changes, login, body);
              let actual = outcome(current, &event)?;
              if let Some(want) = rule_expectation(name, action, base, changes) {
                if actual != want {
                  found.push(format!(
                    "{name} action={action:?} base={base} changes={changes} sender={login} body={body:?}: {actual}（期待は {want}）"
                  ));
                }
              }
            }
          }
        }
      }
    }
  }
  Ok(found)
}

fn rule_event(name: &'static str, action: &str, base: &str, changes: &str, login: &str, body: Option<&str>) -> Event {
  let mut entries = vec![("sender", events::sender(login))];
  if !action.is_empty() {
    entries.push(("action", Js::text(action)));
  }
  match changes {
    | "other" => entries.push(("changes", Js::object(&[("body", Js::object(&[("from", Js::text("前の本文"))]))]))),
    | "base" => entries
      .push(("changes", Js::object(&[("base", Js::object(&[("ref", Js::object(&[("from", Js::text("feature"))]))]))]))),
    | _ => {},
  }
  entries.push((
    "pull_request",
    Js::object(&[("number", Js::Number(42)), ("base", Js::object(&[("ref", Js::text(base))]))]),
  ));
  entries.push(("review", Js::object(&[("body", body.map_or(Js::Null, Js::text))])));
  Event { name, payload: Js::object(&entries) }
}

fn rule_expectation(name: &str, action: &str, base: &str, changes: &str) -> Option<&'static str> {
  match name {
    | "issue_comment" | "pull_request_review_comment" => Some(NO_RUN),
    | "pull_request" if action == "ready_for_review" || base != "main" => Some(NO_RUN),
    | "pull_request" if action == "edited" => Some(if changes == "base" { EVALUATED } else { SKIPPED }),
    | "pull_request" if ["opened", "synchronize", "reopened"].contains(&action) => Some(EVALUATED),
    | "pull_request_review" if ["submitted", "edited", "dismissed"].contains(&action) => Some(EVALUATED),
    | "merge_group" if action == "checks_requested" => Some(EVALUATED),
    | "schedule" | "workflow_dispatch" => Some(EVALUATED),
    | _ => None,
  }
}

fn matrix() -> Result<bool, String> {
  let text = current_text()?;
  for (name, definition) in definitions(&text)? {
    for (event_name, event, expected) in events::table() {
      println!("{name}\t{event_name}\t{}\t{expected}", outcome(&definition, &event)?);
    }
  }
  Ok(true)
}

/// Prints the value of the expression for each event of the table, one line each.
fn eval_table(index: usize, expression: &str) {
  let parsed = parse(expression);
  for (name, event, _) in events::table() {
    let line = match &parsed {
      | Err(_) => "error".to_owned(),
      | Ok(expr) => {
        let context = context(&event);
        let mut numbering = Numbering::default();
        let mut nodes = Vec::new();
        let root = push(expr, &context, &mut numbering, &mut nodes);
        match evaluate(&nodes) {
          | None => "too large".to_owned(),
          | Some(values) => render(values[root], &numbering),
        }
      },
    };
    println!("{index}\t{name}\t{line}");
  }
}

fn render(value: Value, numbering: &Numbering) -> String {
  match value {
    | Value::Undefined => "undefined".to_owned(),
    | Value::Null => "null".to_owned(),
    | Value::Boolean(value) => value.to_string(),
    | Value::Number(value) => value.to_string(),
    | Value::Text(id) => format!("text:{}", numbering.folded(id)),
    | Value::Object(_) => "object".to_owned(),
  }
}

/// Prints the subscriptions, sorted by event, and the `if:` of the entry jobs.
fn print_definition(text: &str) {
  match definition::read(text) {
    | Err(_) => println!("error"),
    | Ok(definition) => {
      let mut names: Vec<_> = definition.triggers.keys().collect();
      names.sort();
      for name in names {
        let filter = &definition.triggers[name];
        let list = |list: &Option<Vec<String>>| list.as_ref().map_or("null".to_owned(), |items| items.join("|"));
        println!("on\t{name}\t{}\t{}", list(&filter.types), list(&filter.branches));
      }
      for job_if in &definition.entry_job_ifs {
        println!("if\t{job_if}");
      }
    },
  }
}
