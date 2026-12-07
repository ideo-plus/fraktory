//! Compares the byte decisions of the mutation testing with what `scripts/mutate-model.mjs` and
//! `scripts/mutate-model-changes.sh` ran before #73.
//!
//! - `MismatchAt::read` against `firstMismatch` of `mutate-model.mjs`, run by node on the same outputs.
//! - `Occurrence::of` against `countOccurrences` of `mutate-model.mjs`.
//! - `relevant` against the pathspecs of `git diff --name-only`, in a temporary repository.

use std::{
  fs,
  io::Write,
  path::PathBuf,
  process::{Command, Stdio},
};

use fraktory_tool_decision::mutate_model::{changes::relevant, ItemAt, MismatchAt, Occurrence};
use proptest::{prelude::*, strategy::ValueTree, test_runner::TestRunner};

/// `firstMismatch` and `countOccurrences` of `scripts/mutate-model.mjs` at 2129f36, copied without change.
const JAVASCRIPT: &str = r#"
const DIVERGENCE_HEADING = 'Specification and implementation states diverge';
const PARSE_FAILURE_MARKER = /driver parse failed: action=([A-Za-z_][A-Za-z0-9_]*) /;
const PARSE_ITEM = 'parse';

function countOccurrences(text, needle) {
  let count = 0;
  for (let at = text.indexOf(needle); at !== -1; at = text.indexOf(needle, at + needle.length)) {
    count += 1;
  }
  return count;
}

function firstMismatch(output) {
  const marker = PARSE_FAILURE_MARKER.exec(output);
  const divergenceAt = output.indexOf(DIVERGENCE_HEADING);
  if (marker !== null && (divergenceAt === -1 || marker.index < divergenceAt)) {
    return { action: marker[1], item: PARSE_ITEM };
  }
  if (divergenceAt === -1) {
    return null;
  }
  const actions = [...output.slice(0, divergenceAt).matchAll(/Action taken: ([A-Za-z_][A-Za-z0-9_]*)/g)];
  const field = /^\s*-\s+([A-Za-z_][A-Za-z0-9_]*):/m.exec(output.slice(divergenceAt));
  if (actions.length === 0 || field === null) {
    return null;
  }
  return { action: actions[actions.length - 1][1], item: field[1] };
}

const cases = JSON.parse(require('fs').readFileSync(process.argv[2], 'utf8'));
console.log(JSON.stringify(cases.map(([output, needle]) => {
  const mismatch = firstMismatch(output);
  return [mismatch === null ? null : [mismatch.action, mismatch.item], needle === '' ? -1 : countOccurrences(output, needle)];
})));
"#;

const HEADING: &str = "Specification and implementation states diverge";

/// Pieces that the patterns look for, and the whitespace and line terminators where Rust and JavaScript could part.
fn piece() -> impl Strategy<Value = &'static str> {
  proptest::sample::select(vec![
    "Action taken: ",
    "Action taken:",
    HEADING,
    "driver parse failed: action=",
    "-",
    "--",
    " ",
    "  ",
    "\n",
    "\r",
    "\t",
    "\u{b}",
    "\u{c}",
    "\u{a0}",
    "\u{1680}",
    "\u{2000}",
    "\u{200a}",
    "\u{200b}",
    "\u{2028}",
    "\u{2029}",
    "\u{202f}",
    "\u{205f}",
    "\u{3000}",
    "\u{feff}",
    "\u{85}",
    ":",
    "a",
    "resolveShape",
    "handler_text",
    "_x9",
    "9",
    "é",
    "State {",
  ])
}

fn output() -> impl Strategy<Value = String> {
  proptest::collection::vec(piece(), 0..24).prop_map(|pieces| pieces.concat())
}

fn needle() -> impl Strategy<Value = String> {
  prop_oneof![Just(String::new()), proptest::collection::vec(piece(), 1..3).prop_map(|pieces| pieces.concat())]
}

fn scratch(name: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!("fraktory-mutate-model-oracle-{name}-{}", std::process::id()));
  let _ = fs::remove_dir_all(&dir);
  fs::create_dir_all(&dir).expect("the scratch directory is made");
  dir
}

fn json_string(text: &str) -> String {
  let mut quoted = String::from("\"");
  for character in text.chars() {
    match character {
      | '"' => quoted.push_str("\\\""),
      | '\\' => quoted.push_str("\\\\"),
      | control if u32::from(control) < 0x20 || control == '\u{2028}' || control == '\u{2029}' => {
        quoted.push_str(&format!("\\u{:04x}", u32::from(control)));
      },
      | other => quoted.push(other),
    }
  }
  quoted.push('"');
  quoted
}

fn rust_answer(output: &str, needle: &str) -> String {
  let mismatch = match MismatchAt::read(output.as_bytes()) {
    | None => "null".to_owned(),
    | Some(mismatch) => {
      let item = match mismatch.item {
        | ItemAt::Parse => "parse".to_owned(),
        | ItemAt::Field(span) => output[span.range()].to_owned(),
      };
      format!("[{},{}]", json_string(&output[mismatch.action.range()]), json_string(&item))
    },
  };
  let count = match Occurrence::of(output.as_bytes(), needle.as_bytes()) {
    | Occurrence::EmptyNeedle => -1,
    | Occurrence::Once(_) => 1,
    | Occurrence::Times(count) => i64::try_from(count).expect("the count fits"),
  };
  format!("[{mismatch},{count}]")
}

#[test]
fn reading_and_counting_agree_with_the_javascript_of_mutate_model() {
  let mut runner = TestRunner::default();
  let strategy = proptest::collection::vec((output(), needle()), 400);
  let cases = strategy.new_tree(&mut runner).expect("cases are generated").current();
  let dir = scratch("node");
  let input = dir.join("cases.json");
  let encoded: Vec<String> =
    cases.iter().map(|(output, needle)| format!("[{},{}]", json_string(output), json_string(needle))).collect();
  fs::write(&input, format!("[{}]", encoded.join(","))).expect("the cases are written");
  let mut child = Command::new("node")
    .arg("-")
    .arg(&input)
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::inherit())
    .spawn()
    .expect("node starts");
  child.stdin.take().expect("stdin is piped").write_all(JAVASCRIPT.as_bytes()).expect("the script is written");
  let result = child.wait_with_output().expect("node finishes");
  let _ = fs::remove_dir_all(&dir);
  assert!(result.status.success(), "node failed");
  let expected = String::from_utf8(result.stdout).expect("node writes UTF-8");
  let actual =
    format!("[{}]", cases.iter().map(|(output, needle)| rust_answer(output, needle)).collect::<Vec<_>>().join(","));
  if expected.trim_end() != actual {
    let expected: Vec<&str> = expected.trim_end().trim_start_matches('[').split("],[").collect();
    let actual: Vec<&str> = actual.trim_start_matches('[').split("],[").collect();
    let first = expected.iter().zip(&actual).position(|(left, right)| left != right).unwrap_or(0);
    panic!(
      "the first case that differs: {:?}\n javascript: {}\n rust: {}",
      cases.get(first),
      expected.get(first).unwrap_or(&""),
      actual.get(first).unwrap_or(&"")
    );
  }
}

/// The pathspecs that `mutate-model-changes.sh` gave to `git diff`, with the files of #73 in place of
/// `scripts/mutate-model.mjs`.
const PATHSPECS: [&str; 19] = [
  "models",
  ":(glob)**/*.mutants.json",
  "scripts/mutate-model-changes.sh",
  "crates/fraktory-domain/tests/value_rules_mbt.rs",
  "crates/fraktory-domain/src/attractor.rs",
  "crates/fraktory-domain/src/attractor",
  "crates/fraktory-tool-decision/tests/gate_mbt.rs",
  "crates/fraktory-tool-decision/src/gate.rs",
  "crates/fraktory-tool-decision/src/gate",
  "crates/fraktory-tool-decision/src/mutate_model.rs",
  "crates/fraktory-tool-decision/src/mutate_model",
  "xtask/src/mutate_model.rs",
  "xtask/src/mutate_model",
  "xtask/src/quint_lean.rs",
  "xtask/src/main.rs",
  "crates/quint-lean/src/json.rs",
  ".github/workflows/ci.yml",
  ".github/actions/quint-evaluator",
  "mise.toml",
];

fn git(dir: &PathBuf, args: &[&str]) -> Vec<u8> {
  let output = Command::new("git")
    .args(["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "core.quotePath=false"])
    .args(args)
    .current_dir(dir)
    .output()
    .expect("git starts");
  assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
  output.stdout
}

fn path_part() -> impl Strategy<Value = &'static str> {
  proptest::sample::select(vec![
    "models",
    "modelsx",
    "a.mutants.json",
    ".mutants.json",
    "mutants.json",
    "b.mutants.jsonx",
    "scripts",
    "mutate-model-changes.sh",
    "mutate-model.mjs",
    "crates",
    "fraktory-domain",
    "fraktory-tool-decision",
    "src",
    "tests",
    "attractor",
    "attractor.rs",
    "gate",
    "gate.rs",
    "gate_mbt.rs",
    "mutate_model",
    "mutate_model.rs",
    "quint-lean",
    "json.rs",
    "quint_lean.rs",
    "main.rs",
    "xtask",
    ".github",
    "workflows",
    "ci.yml",
    "actions",
    "quint-evaluator",
    "mise.toml",
    "x",
  ])
}

#[test]
fn relevant_paths_agree_with_the_pathspecs_of_git() {
  let mut runner = TestRunner::default();
  let strategy = proptest::collection::vec(proptest::collection::vec(path_part(), 1..5), 300);
  let mut paths: Vec<String> = strategy
    .new_tree(&mut runner)
    .expect("paths are generated")
    .current()
    .iter()
    .map(|parts| parts.join("/"))
    .collect();
  paths.sort();
  paths.dedup();
  // ファイルとディレクトリに同じ名前は使えないので、別のパスの親になるパスは除く。
  let all = paths.clone();
  paths.retain(|path| !all.iter().any(|other| other.starts_with(&format!("{path}/"))));

  let dir = scratch("git");
  git(&dir, &["init", "-q"]);
  git(&dir, &["commit", "-q", "--allow-empty", "-m", "base"]);
  for path in &paths {
    let file = dir.join(path);
    fs::create_dir_all(file.parent().expect("a file has a parent")).expect("the directory is made");
    fs::write(&file, "changed\n").expect("the file is written");
  }
  git(&dir, &["add", "-A"]);
  git(&dir, &["commit", "-q", "-m", "changed"]);
  let mut args = vec!["diff", "--name-only", "-z", "HEAD~1", "HEAD", "--"];
  args.extend(PATHSPECS);
  let listed = git(&dir, &args);
  let _ = fs::remove_dir_all(&dir);
  let mut expected: Vec<String> = listed
    .split(|byte| *byte == 0)
    .filter(|path| !path.is_empty())
    .map(|path| String::from_utf8_lossy(path).into_owned())
    .collect();
  expected.sort();
  let actual: Vec<String> = paths.iter().filter(|path| relevant(path.as_bytes(), 0, path.len())).cloned().collect();
  assert_eq!(actual, expected);
}
