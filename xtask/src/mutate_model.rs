//! `cargo xtask mutate-model <変異の定義の JSON>`: the mutation testing of a `.qnt` model.
//!
//! The command applies one replacement at a time to a copy of the reference model, and checks that the model check and
//! the replay of the model-based test catch it. It keeps the contract of the former `scripts/mutate-model.mjs`: the
//! same arguments, the same lines on standard output and standard error, and the exit codes 0 (every mutant rejected
//! and the self check passed), 1 (a mutant survived, the self check failed, the definition is wrong, or a tool failed),
//! and 2 (usage).
//!
//! `fraktory-tool-decision` makes the decisions (`mutate_model`). This file reads the definition, runs quint and cargo
//! on copies of the repository, resolves the names in their output to the indices of the definition, and renders the
//! verdicts.

mod changes;
mod parallel;

pub(crate) use changes::run as run_changes;

#[cfg(unix)]
use std::os::unix::{fs::DirBuilderExt, process::ExitStatusExt};
use std::{
  collections::HashSet,
  fs::{self, DirBuilder},
  io::{self, Read},
  path::{Component, Path, PathBuf},
  process::{self, Command, ExitCode, Stdio},
  sync::{
    atomic::{AtomicUsize, Ordering},
    mpsc,
  },
  thread,
};

use fraktory_tool_decision::mutate_model::{
  judge, Expectation, ItemAt, Mbt, MbtVerdict, Mismatch, MismatchAt, Occurrence, Verdict,
};
use quint_lean::Json;

use crate::{quint_lean::repository_root, quint_verify};

const USAGE: &str =
  "使い方: cargo xtask mutate-model [--check-definitions [<変異の定義の JSON>...]] | <変異の定義の JSON>...";
const PARSE_ITEM: &str = "parse";
const DEFAULT_PACKAGE: &str = "fraktory-domain";
const MBT_SEED: &str = "42";
const MBT_MAX_SAMPLES: &str = "32";
const MBT_MAX_STEPS: &str = "16";
const MAX_TOOL_OUTPUT: usize = 64 * 1024 * 1024;
const VERIFY_MAX_STEPS: &str = "5";

/// Why the command stopped before judging every mutant. A wrong definition gets the prefix `変異の定義の誤り: `.
enum Stop {
  Definition(String),
  Tool(String),
}

/// Runs the command with the arguments after `mutate-model`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  if args.is_empty() {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  }
  if args[0] == "--check-definitions" {
    let owned: Vec<String>;
    let definitions: &[String] = if args.len() == 1 {
      let root = match repository_root() {
        | Ok(dir) => dir,
        | Err(message) => {
          eprintln!("{message}");
          return ExitCode::FAILURE;
        },
      };
      owned = match discover_mutant_definitions(&root) {
        | Ok(found) => found,
        | Err(Stop::Definition(message)) => {
          eprintln!("変異の定義の誤り: {message}");
          return ExitCode::FAILURE;
        },
        | Err(Stop::Tool(message)) => {
          eprintln!("{message}");
          return ExitCode::FAILURE;
        },
      };
      &owned
    } else {
      &args[1..]
    };
    for definition in definitions {
      match check_definition(definition) {
        | Ok(()) => {},
        | Err(Stop::Definition(message)) => {
          eprintln!("変異の定義の誤り: {message}");
          return ExitCode::FAILURE;
        },
        | Err(Stop::Tool(message)) => {
          eprintln!("{message}");
          return ExitCode::FAILURE;
        },
      }
    }
    return ExitCode::SUCCESS;
  }
  let decided_jobs = match quint_verify::resolve_apalache_jobs("mutate-model") {
    | Ok(jobs) => jobs,
    | Err(code) => return code,
  };
  if quint_verify::is_github_actions() && decided_jobs > 1 {
    let mut verify_env = quint_verify::ParallelVerifyEnv::from_process_env();
    for definition in args {
      match parallel::run_definition(definition, decided_jobs, &mut verify_env) {
        | Ok(true) => {},
        | Ok(false) => return ExitCode::FAILURE,
        | Err(Stop::Definition(message)) => {
          eprintln!("変異の定義の誤り: {message}");
          return ExitCode::FAILURE;
        },
        | Err(Stop::Tool(message)) => {
          eprintln!("{message}");
          return ExitCode::FAILURE;
        },
      }
    }
    return ExitCode::SUCCESS;
  }
  if let Some(code) = quint_verify::enter_apalache_slot("mutate-model", args) {
    return code;
  }
  for definition in args {
    match main(definition) {
      | Ok(true) => {},
      | Ok(false) => return ExitCode::FAILURE,
      | Err(Stop::Definition(message)) => {
        eprintln!("変異の定義の誤り: {message}");
        return ExitCode::FAILURE;
      },
      | Err(Stop::Tool(message)) => {
        eprintln!("{message}");
        return ExitCode::FAILURE;
      },
    }
  }
  ExitCode::SUCCESS
}

/// Recursively discovers all `*.mutants.json` files under `models/`, sorted lexicographically.
fn discover_mutant_definitions(root: &Path) -> Result<Vec<String>, Stop> {
  let models_dir = root.join("models");
  if !models_dir.is_dir() {
    return Err(Stop::Definition("models/ ディレクトリが存在しない".to_owned()));
  }
  let mut found = Vec::new();
  collect_mutants_json(root, &models_dir, &mut found)?;
  found.sort();
  if found.is_empty() {
    return Err(Stop::Definition("models/ 配下に *.mutants.json が見つからない".to_owned()));
  }
  Ok(found)
}

fn collect_mutants_json(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), Stop> {
  let entries = fs::read_dir(dir).map_err(|e| Stop::Tool(format!("{}: {e}", dir.display())))?;
  for entry in entries {
    let entry = entry.map_err(|e| Stop::Tool(e.to_string()))?;
    let path = entry.path();
    if path.is_dir() {
      collect_mutants_json(root, &path, out)?;
    } else if path.file_name().and_then(|n| n.to_str()).is_some_and(|name| name.ends_with(".mutants.json")) {
      let rel = path.strip_prefix(root).map_err(|e| Stop::Tool(e.to_string()))?;
      let rel_str = rel.to_str().ok_or_else(|| Stop::Tool(format!("UTF-8 でないパス: {}", rel.display())))?;
      out.push(rel_str.replace('\\', "/"));
    }
  }
  Ok(())
}

/// Lightweight definition integrity check without Apalache or MBT.
/// Validates JSON schema, unguarded invariants, unique `replace.from` matches, and `quint typecheck` for every mutant.
fn check_definition(definition_path: &str) -> Result<(), Stop> {
  let root = repository_root().map_err(Stop::Tool)?;
  let definition = load_definition(&root, definition_path)?;
  let source = read(&root.join(&definition.spec))?;

  let unguarded: Vec<&str> = definition
    .invariants
    .iter()
    .filter(|name| !definition.mutants.iter().any(|mutant| mutant.violated_invariants.contains(name)))
    .map(String::as_str)
    .collect();
  if !unguarded.is_empty() {
    return Err(Stop::Definition(format!(
      "どの変異にも違反を宣言されていない不変条件がある: {}",
      unguarded.join(", ")
    )));
  }

  let mut mutated_sources = Vec::with_capacity(definition.mutants.len());
  for mutant in &definition.mutants {
    mutated_sources.push(apply_replacement(&source, &mutant.from, &mutant.to)?);
  }

  let copy = copy_qnt_tree(&root, &definition.spec)?;
  let base_typecheck = run_tool(Command::new("quint").args(["typecheck", &definition.spec]).current_dir(&copy.0))?;
  if !base_typecheck.success {
    return Err(Stop::Definition(format!(
      "{}: 元のモデルが型検査に通らない:\n{}",
      definition.spec, base_typecheck.output
    )));
  }

  for (mutant, mutated) in definition.mutants.iter().zip(mutated_sources.iter()) {
    write_mutant(&copy.0, &definition.spec, mutated)?;
    let typecheck = run_tool(Command::new("quint").args(["typecheck", &definition.spec]).current_dir(&copy.0))?;
    if !typecheck.success {
      return Err(Stop::Definition(format!("{}: 変異の写しが型検査に通らない:\n{}", mutant.id, typecheck.output)));
    }
  }
  println!("定義整合 OK: {definition_path}（変異 {} 件、quint typecheck 通過）", definition.mutants.len());
  Ok(())
}

/// Copies the `.qnt` files needed for `quint typecheck` of `spec` into a temporary directory.
fn copy_qnt_tree(root: &Path, spec: &str) -> Result<Scratch, Stop> {
  let copy = Scratch::new("fraktory-check-def-")?;
  let models_dir = root.join("models");
  if models_dir.is_dir() {
    copy_qnt_dir(root, &models_dir, &copy.0)?;
  }
  let spec_src = contained_path(root, spec)?;
  if let Some(parent) = spec_src.parent() {
    if !parent.starts_with(&models_dir) {
      copy_qnt_dir(root, parent, &copy.0)?;
    }
  }
  Ok(copy)
}

fn copy_qnt_dir(root: &Path, dir: &Path, dest_root: &Path) -> Result<(), Stop> {
  let entries = fs::read_dir(dir).map_err(|e| Stop::Tool(format!("{}: {e}", dir.display())))?;
  for entry in entries {
    let entry = entry.map_err(|e| Stop::Tool(e.to_string()))?;
    let path = entry.path();
    if path.is_dir() {
      copy_qnt_dir(root, &path, dest_root)?;
    } else if path.extension().is_some_and(|ext| ext == "qnt") {
      let rel = path.strip_prefix(root).map_err(|e| Stop::Tool(e.to_string()))?;
      let target = dest_root.join(rel);
      if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| Stop::Tool(format!("{}: {e}", parent.display())))?;
      }
      fs::copy(&path, &target).map_err(|e| Stop::Tool(format!("{}: {e}", rel.display())))?;
    }
  }
  Ok(())
}

/// One mutant of the definition.
struct Mutant {
  id: String,
  from: String,
  to: String,
  violated_invariants: Vec<String>,
  action: String,
  item: String,
}

/// A definition of mutants (`*.mutants.json`), checked as `mutate-model.mjs` checked it.
struct Definition {
  spec: String,
  test: String,
  package: String,
  verify_max_steps: String,
  actions: Vec<String>,
  invariants: Vec<String>,
  /// The state fields followed by `parse`, with repeats dropped. The index of an item is its place here.
  items: Vec<String>,
  mutants: Vec<Mutant>,
}

impl Definition {
  /// How many times each invariant of the definition occurs in `names`, in the order of the definition.
  fn counts(&self, names: &[String]) -> Vec<u32> {
    self
      .invariants
      .iter()
      .map(|invariant| names.iter().filter(|name| *name == invariant).fold(0, |count, _| count + 1))
      .collect()
  }

  fn expectation(&self, mutant: &Mutant) -> Expectation {
    // 定義を読むときに、宣言の action と項目が定義にあることを確かめている。
    Expectation {
      action: index_of(&self.actions, &mutant.action).unwrap_or(0),
      item: index_of(&self.items, &mutant.item).unwrap_or(0),
    }
  }
}

fn index_of(names: &[String], name: &str) -> Option<usize> {
  names.iter().position(|candidate| candidate == name)
}

/// How the model-based test of a mutant ended, with the names it diverged at as the output wrote them.
struct MbtRun {
  passed: bool,
  mismatch: Option<(String, String)>,
  output: String,
}

/// What was observed for one mutant: the violated invariants in the order of the definition, and the test.
struct Observation {
  violated: Vec<String>,
  mbt: MbtRun,
}

impl Observation {
  fn mbt(&self, definition: &Definition) -> Mbt {
    match &self.mbt.mismatch {
      | _ if self.mbt.passed => Mbt::Passed,
      | None => Mbt::Unreadable,
      | Some((action, item)) => Mbt::Diverged(Mismatch {
        action: index_of(&definition.actions, action),
        item: index_of(&definition.items, item),
      }),
    }
  }

  fn judge(&self, definition: &Definition, declared: &[String], expectation: Expectation) -> Verdict {
    judge(&definition.counts(&self.violated), &definition.counts(declared), self.mbt(definition), expectation)
  }
}

struct PreparedDefinition {
  root: PathBuf,
  definition: Definition,
  source: String,
}

fn prepare_definition(definition_path: &str) -> Result<Option<PreparedDefinition>, Stop> {
  let root = repository_root().map_err(Stop::Tool)?;
  let definition = load_definition(&root, definition_path)?;
  let source = read(&root.join(&definition.spec))?;

  let unguarded: Vec<&str> = definition
    .invariants
    .iter()
    .filter(|name| !definition.mutants.iter().any(|mutant| mutant.violated_invariants.contains(name)))
    .map(String::as_str)
    .collect();
  if !unguarded.is_empty() {
    return Err(Stop::Definition(format!(
      "どの変異にも違反を宣言されていない不変条件がある: {}",
      unguarded.join(", ")
    )));
  }
  for mutant in &definition.mutants {
    apply_replacement(&source, &mutant.from, &mutant.to)?;
  }

  let counts = count_actions_taken(&root, &definition)?;
  println!("action の出現回数（seed {MBT_SEED}、{MBT_MAX_SAMPLES} 本 × {MBT_MAX_STEPS} 手）:");
  for (action, count) in &counts {
    println!("  {action}: {count}");
  }
  let missing: Vec<&str> = definition
    .actions
    .iter()
    .filter(|action| counts.iter().all(|(name, count)| name != *action || *count == 0))
    .map(String::as_str)
    .collect();
  if !missing.is_empty() {
    eprintln!("一度も起きない action がある: {}", missing.join(", "));
    return Ok(None);
  }

  Ok(Some(PreparedDefinition { root, definition, source }))
}

fn render_verdict(definition: &Definition, mutant: &Mutant, observation: &Observation) -> bool {
  let verdict = observation.judge(definition, &mutant.violated_invariants, definition.expectation(mutant));
  let mismatch = match &observation.mbt.mismatch {
    | Some((action, item)) if !observation.mbt.passed => format!("{action}/{item}"),
    | _ => "なし".to_owned(),
  };
  println!(
    "{}: {}（違反 [{}]、MBT の食い違い {mismatch}）",
    if verdict.rejected() { "拒否できた" } else { "拒否できない" },
    mutant.id,
    observation.violated.join(", ")
  );
  if !verdict.rejected() {
    for reason in reasons(observation, mutant, verdict) {
      eprintln!("  {reason}");
    }
    if !observation.mbt.passed && observation.mbt.mismatch.is_none() {
      eprintln!("{}", observation.mbt.output);
    }
  }
  verdict.rejected()
}

fn run_self_check(definition: &Definition, source: &str, observations: &[Observation]) -> Result<bool, Stop> {
  let failures = self_check(definition, source, observations)?;
  for failure in &failures {
    eprintln!("自己検査の失敗: {failure}");
  }
  if failures.is_empty() {
    println!("自己検査: 対照1、1b、2、3、4 はどれも期待どおり「拒否できない」か「定義の誤り」と判定された");
  }
  Ok(failures.is_empty())
}

fn main(definition_path: &str) -> Result<bool, Stop> {
  let Some(prepared) = prepare_definition(definition_path)? else {
    return Ok(false);
  };
  let files = repository_files(&prepared.root)?;
  let mut observations = Vec::with_capacity(prepared.definition.mutants.len());
  let mut survived = 0;
  for mutant in &prepared.definition.mutants {
    let observation = observe_mutant(&prepared.root, &files, &prepared.definition, &prepared.source, mutant)?;
    if !render_verdict(&prepared.definition, mutant, &observation) {
      survived += 1;
    }
    observations.push(observation);
  }

  let self_check_ok = run_self_check(&prepared.definition, &prepared.source, &observations)?;
  Ok(survived == 0 && self_check_ok)
}

/// The reasons why a mutant is not rejected, as `mutate-model.mjs` wrote them.
fn reasons(observation: &Observation, mutant: &Mutant, verdict: Verdict) -> Vec<String> {
  let mut reasons = Vec::new();
  if !verdict.invariants_match {
    reasons.push(format!(
      "違反した不変条件 [{}] が宣言 [{}] と一致しない",
      observation.violated.join(", "),
      mutant.violated_invariants.join(", ")
    ));
  }
  match (verdict.mbt, &observation.mbt.mismatch) {
    | (MbtVerdict::Matched, _) => {},
    | (MbtVerdict::Passed, _) => reasons.push("MBT が通った".to_owned()),
    | (MbtVerdict::Unreadable, _) | (MbtVerdict::Differs, None) => {
      reasons.push("MBT は失敗したが、食い違った action と項目を出力から取り出せない".to_owned());
    },
    | (MbtVerdict::Differs, Some((action, item))) => {
      reasons.push(format!("MBT が {action}/{item} で食い違った（宣言は {}/{}）", mutant.action, mutant.item));
    },
  }
  reasons
}

fn read(path: &Path) -> Result<String, Stop> {
  fs::read_to_string(path).map_err(|error| Stop::Tool(format!("{}: {error}", path.display())))
}

/// `JSON.stringify` of a string, for the messages that quote a definition.
fn quoted(text: &str) -> String {
  let mut quoted = String::from("\"");
  for character in text.chars() {
    match character {
      | '"' => quoted.push_str("\\\""),
      | '\\' => quoted.push_str("\\\\"),
      | '\n' => quoted.push_str("\\n"),
      | '\r' => quoted.push_str("\\r"),
      | '\t' => quoted.push_str("\\t"),
      | '\u{8}' => quoted.push_str("\\b"),
      | '\u{c}' => quoted.push_str("\\f"),
      | control if u32::from(control) < 0x20 => quoted.push_str(&format!("\\u{:04x}", u32::from(control))),
      | other => quoted.push(other),
    }
  }
  quoted.push('"');
  quoted
}

/// Replaces the one occurrence of `from` in `source`. An empty `from`, or one that occurs zero or several times, is
/// a wrong definition.
fn apply_replacement(source: &str, from: &str, to: &str) -> Result<String, Stop> {
  match Occurrence::of(source.as_bytes(), from.as_bytes()) {
    | Occurrence::EmptyNeedle => Err(Stop::Definition("replace.from が空文字".to_owned())),
    | Occurrence::Times(count) => Err(Stop::Definition(format!(
      "replace.from {} が {count} か所に当たる（ちょうど1か所でなければならない）",
      quoted(from)
    ))),
    | Occurrence::Once(at) => {
      let mut mutated = String::with_capacity(source.len() - from.len() + to.len());
      mutated.push_str(&source[..at]);
      mutated.push_str(to);
      mutated.push_str(&source[at + from.len()..]);
      Ok(mutated)
    },
  }
}

/// The path without `.` and with each `..` taking off the part before it, as `path.resolve` writes it.
fn normalized(path: &Path) -> PathBuf {
  let mut parts = PathBuf::new();
  for component in path.components() {
    match component {
      | Component::CurDir => {},
      | Component::ParentDir => {
        parts.pop();
      },
      | other => parts.push(other),
    }
  }
  parts
}

/// Resolves `path` from `base`. A path that does not lie inside `base` is a wrong definition.
fn contained_path(base: &Path, path: &str) -> Result<PathBuf, Stop> {
  let base = normalized(base);
  let resolved = normalized(&base.join(path));
  match resolved.strip_prefix(&base) {
    | Ok(inside) if inside.components().next().is_some() => Ok(resolved),
    | _ => Err(Stop::Definition(format!("spec {} がリポジトリの中のファイルを指していない", quoted(path)))),
  }
}

/// Writes the mutant only to the copy. A spec that points outside the copy is a wrong definition, before writing.
fn write_mutant(copy: &Path, spec: &str, mutated: &str) -> Result<(), Stop> {
  let path = contained_path(copy, spec)?;
  fs::write(&path, mutated).map_err(|error| Stop::Tool(format!("{}: {error}", path.display())))
}

fn text_member(json: &Json, key: &str) -> Option<String> {
  json.get(key).and_then(Json::as_str).map(str::to_owned)
}

fn texts(json: &Json, key: &str) -> Option<Vec<String>> {
  json.get(key)?.as_array()?.iter().map(|item| item.as_str().map(str::to_owned)).collect()
}

fn load_definition(root: &Path, path: &str) -> Result<Definition, Stop> {
  let text = read(&root.join(path))?;
  let json = Json::read(path, &text).map_err(|error| Stop::Tool(error.to_string()))?;
  let mut required = Vec::new();
  for key in ["spec", "test"] {
    match text_member(&json, key) {
      | Some(value) if !value.is_empty() => required.push(value),
      | _ => return Err(Stop::Definition(format!("{key} がない"))),
    }
  }
  let package = match json.get("package") {
    | None => DEFAULT_PACKAGE.to_owned(),
    | Some(package) => match package.as_str() {
      | Some(package) if !package.is_empty() => package.to_owned(),
      | _ => return Err(Stop::Definition("package が空でない文字列でない".to_owned())),
    },
  };
  let verify_max_steps = match json.get("verify_max_steps") {
    | None => VERIFY_MAX_STEPS.to_owned(),
    | Some(Json::Number(text)) => match text.parse::<u32>() {
      | Ok(steps) if steps > 0 => steps.to_string(),
      | _ => return Err(Stop::Definition("verify_max_steps が正の整数でない".to_owned())),
    },
    | Some(_) => return Err(Stop::Definition("verify_max_steps が正の整数でない".to_owned())),
  };
  let test = required.pop().unwrap_or_default();
  let spec = required.pop().unwrap_or_default();
  contained_path(root, &spec)?;
  let mut lists = Vec::new();
  for key in ["actions", "invariants", "state_fields"] {
    match texts(&json, key) {
      | Some(list) if !list.is_empty() => lists.push(list),
      | _ => return Err(Stop::Definition(format!("{key} が空でない配列でない"))),
    }
  }
  let mutant_values = match json.get("mutants").and_then(Json::as_array) {
    | Some(mutants) if !mutants.is_empty() => mutants,
    | _ => return Err(Stop::Definition("mutants が空でない配列でない".to_owned())),
  };
  let state_fields = lists.pop().unwrap_or_default();
  let invariants = lists.pop().unwrap_or_default();
  let actions = lists.pop().unwrap_or_default();
  if state_fields.iter().any(|field| field == PARSE_ITEM) {
    return Err(Stop::Definition(format!("state_fields に予約名の {PARSE_ITEM} は置けない")));
  }
  let mut items: Vec<String> = Vec::new();
  for item in state_fields.iter().map(String::as_str).chain([PARSE_ITEM]) {
    if !items.iter().any(|known| known == item) {
      items.push(item.to_owned());
    }
  }
  let mut ids = HashSet::new();
  let mut mutants = Vec::with_capacity(mutant_values.len());
  for value in mutant_values {
    let mutant = read_mutant(value)?;
    if !ids.insert(mutant.id.clone()) {
      return Err(Stop::Definition(format!("変異の id {} が重複している", mutant.id)));
    }
    if let Some(unknown) = mutant.violated_invariants.iter().find(|name| !invariants.contains(name)) {
      return Err(Stop::Definition(format!("{}: invariants にない不変条件 {unknown} を宣言している", mutant.id)));
    }
    if !actions.contains(&mutant.action) {
      return Err(Stop::Definition(format!("{}: actions にない action {} を宣言している", mutant.id, mutant.action)));
    }
    if !items.contains(&mutant.item) {
      return Err(Stop::Definition(format!(
        "{}: 項目 {} は state_fields にも {PARSE_ITEM} にもない",
        mutant.id, mutant.item
      )));
    }
    mutants.push(mutant);
  }
  Ok(Definition { spec, test, package, verify_max_steps, actions, invariants, items, mutants })
}

fn read_mutant(value: &Json) -> Result<Mutant, Stop> {
  let id = text_member(value, "id").ok_or_else(|| Stop::Definition("変異に文字列の id がない".to_owned()))?;
  let missing = |what: &str| Stop::Definition(format!("{id}: {what} がない"));
  let replace = value.get("replace").ok_or_else(|| missing("replace"))?;
  let from = text_member(replace, "from").ok_or_else(|| missing("replace.from"))?;
  let to = text_member(replace, "to").ok_or_else(|| missing("replace.to"))?;
  let expect = value.get("expect").ok_or_else(|| missing("expect"))?;
  let violated_invariants =
    texts(expect, "violated_invariants").ok_or_else(|| missing("expect.violated_invariants"))?;
  let mbt = expect.get("mbt").ok_or_else(|| missing("expect.mbt"))?;
  let action = text_member(mbt, "action").ok_or_else(|| missing("expect.mbt.action"))?;
  let item = text_member(mbt, "item").ok_or_else(|| missing("expect.mbt.item"))?;
  Ok(Mutant { id, from, to, violated_invariants, action, item })
}

/// What a finished command wrote (standard output, then standard error) and its exit status.
struct Ran {
  success: bool,
  code: Option<i32>,
  signal: Option<i32>,
  output: String,
}

fn read_bounded<R: Read>(mut reader: R, limit: usize) -> Result<Vec<u8>, Option<io::Error>> {
  let mut buffer = Vec::new();
  let mut chunk = [0u8; 8192];
  loop {
    match reader.read(&mut chunk) {
      | Ok(0) => return Ok(buffer),
      | Ok(count) => {
        if buffer.len().saturating_add(count) > limit {
          return Err(None);
        }
        buffer.extend_from_slice(&chunk[..count]);
      },
      | Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
      | Err(error) => return Err(Some(error)),
    }
  }
}

fn run_tool(command: &mut Command) -> Result<Ran, Stop> {
  let program = command.get_program().to_string_lossy().into_owned();
  let mut child = command
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .spawn()
    .map_err(|error| Stop::Tool(format!("{program}: {error}")))?;
  let Some(stdout) = child.stdout.take() else {
    let _ = child.kill();
    let _ = child.wait();
    return Err(Stop::Tool(format!("{program}: stdout のパイプを開けなかった")));
  };
  let Some(stderr) = child.stderr.take() else {
    let _ = child.kill();
    let _ = child.wait();
    return Err(Stop::Tool(format!("{program}: stderr のパイプを開けなかった")));
  };
  let (tx, rx) = mpsc::channel();
  let tx_out = tx.clone();
  let out_handle = thread::spawn(move || {
    let _ = tx_out.send((true, read_bounded(stdout, MAX_TOOL_OUTPUT)));
  });
  let err_handle = thread::spawn(move || {
    let _ = tx.send((false, read_bounded(stderr, MAX_TOOL_OUTPUT)));
  });
  let mut out_bytes = None;
  let mut err_bytes = None;
  for _ in 0..2 {
    match rx.recv() {
      | Ok((is_stdout, Ok(bytes))) => {
        if is_stdout {
          out_bytes = Some(bytes);
        } else {
          err_bytes = Some(bytes);
        }
      },
      | Ok((_, Err(None))) => {
        let _ = child.kill();
        let _ = child.wait();
        let _ = out_handle.join();
        let _ = err_handle.join();
        return Err(Stop::Tool(format!("{program}: 出力が上限（{MAX_TOOL_OUTPUT} バイト）を超えた")));
      },
      | Ok((_, Err(Some(error)))) => {
        let _ = child.kill();
        let _ = child.wait();
        let _ = out_handle.join();
        let _ = err_handle.join();
        return Err(Stop::Tool(format!("{program}: {error}")));
      },
      | Err(_) => {
        let _ = child.kill();
        let _ = child.wait();
        let _ = out_handle.join();
        let _ = err_handle.join();
        return Err(Stop::Tool(format!("{program}: 出力の読み取りスレッドが途中で終了した")));
      },
    }
  }
  let _ = out_handle.join();
  let _ = err_handle.join();
  let status = child.wait().map_err(|error| Stop::Tool(format!("{program}: {error}")))?;
  let mut bytes = out_bytes.unwrap_or_default();
  bytes.extend_from_slice(&err_bytes.unwrap_or_default());
  #[cfg(unix)]
  let signal = status.signal();
  #[cfg(not(unix))]
  let signal = None;
  Ok(Ran {
    success: status.success(),
    code: status.code(),
    signal,
    output: String::from_utf8_lossy(&bytes).into_owned(),
  })
}

/// A temporary directory that is removed when dropped, as `mkdtemp` in the OS temporary directory.
struct Scratch(PathBuf);

impl Scratch {
  fn new(prefix: &str) -> Result<Self, Stop> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let name = format!("{prefix}{}-{}", process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    let dir = std::env::temp_dir().join(name);
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(&dir).map_err(|error| Stop::Tool(format!("{}: {error}", dir.display())))?;
    Ok(Self(dir))
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

/// How many times each action occurs in the traces of the fixed seed, in the order of the definition and then of the
/// traces.
fn count_actions_taken(root: &Path, definition: &Definition) -> Result<Vec<(String, usize)>, Stop> {
  let traces = Scratch::new("fraktory-mutate-model-itf-")?;
  let ran = run_tool(
    Command::new("quint")
      .args(["run", "--mbt", "--seed", MBT_SEED, "--max-samples", MBT_MAX_SAMPLES, "--n-traces", MBT_MAX_SAMPLES])
      .args(["--max-steps", MBT_MAX_STEPS, "--out-itf"])
      .arg(traces.0.join("trace_{seq}.itf.json"))
      .arg(&definition.spec)
      .current_dir(root),
  )?;
  if !ran.success {
    return Err(Stop::Tool(format!("元のモデルで quint run が失敗した:\n{}", ran.output)));
  }
  let mut counts: Vec<(String, usize)> = definition.actions.iter().map(|action| (action.clone(), 0)).collect();
  let entries = fs::read_dir(&traces.0).map_err(|error| Stop::Tool(format!("{}: {error}", traces.0.display())))?;
  for entry in entries {
    let path = entry.map_err(|error| Stop::Tool(error.to_string()))?.path();
    let trace =
      Json::read(&path.display().to_string(), &read(&path)?).map_err(|error| Stop::Tool(error.to_string()))?;
    let states = trace.get("states").and_then(Json::as_array).unwrap_or_default();
    for state in states {
      let action = state.get("mbt::actionTaken").and_then(Json::as_str).unwrap_or("undefined");
      match counts.iter_mut().find(|(name, _)| name == action) {
        | Some((_, count)) => *count += 1,
        | None => counts.push((action.to_owned(), 1)),
      }
    }
  }
  Ok(counts)
}

/// The files git knows (tracked and untracked, not ignored) that the work tree still has.
fn repository_files(root: &Path) -> Result<Vec<String>, Stop> {
  let ran = run_tool(Command::new("git").args(["ls-files", "-z", "-co", "--exclude-standard"]).current_dir(root))?;
  if !ran.success {
    return Err(Stop::Tool(format!("git ls-files が失敗した:\n{}", ran.output)));
  }
  // 作業ツリーで消したが index に残っているファイルは、作業ツリーの状態に合わせて写さない。
  Ok(ran.output.split('\0').filter(|path| !path.is_empty() && root.join(path).exists()).map(str::to_owned).collect())
}

fn copy_repository(root: &Path, files: &[String]) -> Result<Scratch, Stop> {
  let copy = Scratch::new("fraktory-mutate-model-")?;
  for path in files {
    let target = copy.0.join(path);
    if let Some(parent) = target.parent() {
      fs::create_dir_all(parent).map_err(|error| Stop::Tool(format!("{}: {error}", parent.display())))?;
    }
    fs::copy(root.join(path), &target).map_err(|error| Stop::Tool(format!("{path}: {error}")))?;
  }
  Ok(copy)
}

fn classify_verify_run(prefix: &str, invariant: &str, ran: &Ran) -> Result<bool, Stop> {
  if ran.success {
    return Ok(false);
  }
  if ran.code == Some(quint_verify::TIMEOUT_EXIT_CODE) {
    return Err(Stop::Tool(format!(
      "{prefix}quint verify --invariant {invariant} が {} 秒の上限で時間切れになった（終了コード {}）:\n{}",
      quint_verify::timeout_seconds(),
      quint_verify::TIMEOUT_EXIT_CODE,
      ran.output
    )));
  }
  if let Some(sig) = ran.signal {
    return Err(Stop::Tool(format!(
      "{prefix}quint verify --invariant {invariant} がシグナル {sig} で異常終了した:\n{}",
      ran.output
    )));
  }
  if !ran.output.contains("[violation]") {
    let code_detail = ran.code.map_or_else(String::new, |code| format!("（終了コード {code}）"));
    return Err(Stop::Tool(format!(
      "{prefix}quint verify --invariant {invariant} が違反の報告なしに失敗した{code_detail}:\n{}",
      ran.output
    )));
  }
  Ok(true)
}

fn observe_invariants(copy: &Path, definition: &Definition) -> Result<Vec<String>, Stop> {
  let mut violated = Vec::new();
  for invariant in &definition.invariants {
    let ran = run_tool(
      quint_verify::command(["--max-steps", &definition.verify_max_steps, "--invariant", invariant, &definition.spec])
        .current_dir(copy),
    )?;
    if classify_verify_run("", invariant, &ran)? {
      violated.push(invariant.clone());
    }
  }
  Ok(violated)
}

/// Strips `Nondet picks:` value lines (`+ <name>: <value>`) printed by `quint-connect` under `QUINT_VERBOSE=1`.
///
/// Models such as `mutate_model.qnt` sample strings containing `Specification and implementation states diverge`,
/// `Action taken: ...`, or `driver parse failed: action=...` as nondet inputs. Leaving those lines in the buffer
/// would let [`MismatchAt::read`] match a sampled input instead of the real failure.
fn strip_nondet_picks(output: &str) -> String {
  let mut filtered = String::with_capacity(output.len());
  let mut in_nondet_picks = false;
  for line in output.split_inclusive('\n') {
    let trimmed = line.trim();
    if trimmed == "Nondet picks:" {
      in_nondet_picks = true;
      filtered.push_str(line);
      continue;
    }
    if in_nondet_picks {
      if line.trim_start().starts_with("+ ") {
        continue;
      }
      in_nondet_picks = false;
    }
    filtered.push_str(line);
  }
  filtered
}

fn observe_mbt(root: &Path, copy: &Path, definition: &Definition) -> Result<MbtRun, Stop> {
  let ran = run_tool(
    Command::new("cargo")
      .args(["test", "-p", &definition.package, "--test", &definition.test, "--locked"])
      .current_dir(copy)
      // 依存の再ビルドを避けるため、リポジトリの target を共有する。QUINT_VERBOSE は action の名前を出させるため。
      .env("CARGO_TARGET_DIR", root.join("target"))
      .env("QUINT_VERBOSE", "1"),
  )?;
  let mismatch = if ran.success {
    None
  } else {
    let sanitized = strip_nondet_picks(&ran.output);
    MismatchAt::read(sanitized.as_bytes()).map(|mismatch| {
      let text = |range: std::ops::Range<usize>| sanitized.get(range).unwrap_or_default().to_owned();
      let item = match mismatch.item {
        | ItemAt::Parse => PARSE_ITEM.to_owned(),
        | ItemAt::Field(span) => text(span.range()),
      };
      (text(mismatch.action.range()), item)
    })
  };
  Ok(MbtRun { passed: ran.success, mismatch, output: ran.output })
}

fn observe_mutant(
  root: &Path,
  files: &[String],
  definition: &Definition,
  source: &str,
  mutant: &Mutant,
) -> Result<Observation, Stop> {
  let mutated = apply_replacement(source, &mutant.from, &mutant.to)?;
  let copy = copy_repository(root, files)?;
  write_mutant(&copy.0, &definition.spec, &mutated)?;
  let typecheck = run_tool(Command::new("quint").args(["typecheck", &definition.spec]).current_dir(&copy.0))?;
  if !typecheck.success {
    return Err(Stop::Definition(format!("{}: 変異の写しが型検査に通らない:\n{}", mutant.id, typecheck.output)));
  }
  let violated = observe_invariants(&copy.0, definition)?;
  let mbt = observe_mbt(root, &copy.0, definition)?;
  Ok(Observation { violated, mbt })
}

/// Checks that the judge has not degenerated, with control declarations that must not count as rejected and control
/// definitions that must be wrong. Returns the controls that failed.
fn self_check(definition: &Definition, source: &str, observations: &[Observation]) -> Result<Vec<String>, Stop> {
  let mut failures = Vec::new();
  let expect_not_rejected =
    |failures: &mut Vec<String>, label: &str, observation: &Observation, declared: &[String], expectation| {
      if observation.judge(definition, declared, expectation).rejected() {
        failures.push(format!("{label}: 宣言を替えても「拒否できた」と判定された"));
      }
    };

  let first = &definition.mutants[0];
  expect_not_rejected(
    &mut failures,
    "対照1（項目だけを替える）",
    &observations[0],
    &first.violated_invariants,
    definition.expectation(first).other_item(),
  );

  match definition.mutants.iter().position(|mutant| mutant.item == PARSE_ITEM) {
    | None => failures.push(format!("対照1b: 項目 {PARSE_ITEM} を宣言した変異がない")),
    | Some(index) => {
      let mutant = &definition.mutants[index];
      // 状態の最初の項目は、項目の並びの最初にある。
      let expectation = Expectation { item: 0, ..definition.expectation(mutant) };
      expect_not_rejected(
        &mut failures,
        "対照1b（parse を状態の項目に替える）",
        &observations[index],
        &mutant.violated_invariants,
        expectation,
      );
    },
  }

  match definition.mutants.iter().position(|mutant| !mutant.violated_invariants.is_empty()) {
    | None => failures.push("対照2: 不変条件の違反を宣言した変異がない".to_owned()),
    | Some(index) => {
      let mutant = &definition.mutants[index];
      expect_not_rejected(
        &mut failures,
        "対照2（違反する不変条件を1つ抜く）",
        &observations[index],
        &mutant.violated_invariants[1..],
        definition.expectation(mutant),
      );
    },
  }

  let absent = format!("{}\u{0}", first.from);
  let count = |needle: &str| match Occurrence::of(source.as_bytes(), needle.as_bytes()) {
    | Occurrence::Once(_) => 1,
    | Occurrence::Times(count) => count,
    | Occurrence::EmptyNeedle => 0,
  };
  let repeated = ["match", "pure", "val"].into_iter().find(|token| count(token) >= 2).unwrap_or("match");
  if count(&absent) != 0 || count(repeated) < 2 {
    failures.push("対照3: 0か所と2か所以上に当たる from を spec から作れない".to_owned());
  } else {
    for (label, from) in [("対照3（0か所）", absent.as_str()), ("対照3（2か所以上）", repeated)] {
      if apply_replacement(source, from, "").is_ok() {
        failures.push(format!("{label}: 定義の誤りとして弾かれなかった"));
      }
    }
  }

  let outer = Scratch::new("fraktory-mutate-model-itf-")?;
  let copy = outer.0.join("copy");
  fs::create_dir(&copy).map_err(|error| Stop::Tool(format!("{}: {error}", copy.display())))?;
  let escape = outer.0.join("escape.qnt");
  let absolute = escape.display().to_string();
  for (label, spec) in [("対照4（../）", "../escape.qnt"), ("対照4（絶対パス）", absolute.as_str())] {
    match write_mutant(&copy, spec, "") {
      | Ok(()) => failures.push(format!("{label}: 写しの外を指す spec が定義の誤りとして弾かれなかった")),
      | Err(Stop::Definition(_)) => {},
      | Err(error) => return Err(error),
    }
    if escape.exists() {
      failures.push(format!("{label}: 写しの外にファイルを書いた"));
      let _ = fs::remove_file(&escape);
    }
  }
  Ok(failures)
}
