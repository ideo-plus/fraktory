//! Compares `cargo xtask workflow-triggers` with `scripts/test-workflow-triggers.mjs` as it was before #83 (main at
//! 20ceb35).
//!
//! - The outcome of every event of the table for each definition equals the matrix that the mjs printed
//!   (`fixtures/workflow_triggers_matrix.tsv`).
//! - The value of generated `if:` expressions for every event of the table equals what `evaluate` of the mjs gives,
//!   run by node.
//! - What the reader takes from the workflows of the repository and from generated variants of them equals what
//!   `readDefinition` of the mjs takes.
//!
//! The expressions use the names that the workflows use, not the names of the prototype of a JavaScript object
//! (`constructor`, `toString`), which the mjs would have read from the prototype.

use std::{
  fs,
  path::{Path, PathBuf},
  process::Command,
};

/// The functions and the table of events of `scripts/test-workflow-triggers.mjs` at 20ceb35 (lines 86-304), copied
/// without change, and a main that prints what the command prints.
const JAVASCRIPT: &str = r#"const TOKEN = /\s*(?:(?<str>'(?:[^']|'')*')|(?<op>&&|\|\||==|!=|[!().])|(?<name>[A-Za-z_][A-Za-z0-9_-]*))/y;

function truthy(value) {
  return !(value === null || value === undefined || value === false || value === 0 || value === '');
}

function looseEqual(left, right) {
  if (typeof left === 'string' && typeof right === 'string') {
    return left.toLowerCase() === right.toLowerCase();
  }
  return left === right;
}

function unwrap(expression) {
  const text = expression.trim();
  return text.startsWith('${{') && text.endsWith('}}') ? text.slice(3, -2).trim() : text;
}

function tokenize(source) {
  const text = unwrap(source);
  const tokens = [];
  TOKEN.lastIndex = 0;
  while (TOKEN.lastIndex < text.length) {
    const start = TOKEN.lastIndex;
    const match = TOKEN.exec(text);
    if (!match) {
      throw new Error(`式を読めない: ${JSON.stringify(text.slice(start, start + 20))}`);
    }
    const kind = Object.keys(match.groups).find((key) => match.groups[key] !== undefined);
    tokens.push({ kind, text: match.groups[kind] });
  }
  return tokens;
}

// 起動条件で使う分だけの GitHub Actions の式（!、&&、||、==、!=、括弧、文字列、プロパティ）を評価する。
function evaluate(expression, context) {
  const tokens = tokenize(expression);
  let pos = 0;
  const peek = () => tokens[pos]?.text;
  const take = (expected) => {
    const token = tokens[pos];
    if (expected !== undefined && token?.text !== expected) {
      throw new Error(`${expected} のはずが ${token?.text}`);
    }
    pos += 1;
    return token;
  };

  const primary = () => {
    const { kind, text } = take();
    if (text === '(') {
      const result = disjunction();
      take(')');
      return result;
    }
    if (kind === 'str') {
      return text.slice(1, -1).replaceAll("''", "'");
    }
    if (text === 'true' || text === 'false' || text === 'null') {
      return { true: true, false: false, null: null }[text];
    }
    let result = context[text];
    while (peek() === '.') {
      take();
      const key = take().text;
      result = result !== null && typeof result === 'object' ? result[key] : null;
    }
    return result;
  };

  const unary = () => {
    if (peek() === '!') {
      take();
      return !truthy(unary());
    }
    const left = primary();
    if (peek() === '==' || peek() === '!=') {
      const op = take().text;
      const equal = looseEqual(left, primary());
      return op === '==' ? equal : !equal;
    }
    return left;
  };

  const conjunction = () => {
    let result = unary();
    while (peek() === '&&') {
      take();
      const right = unary();
      result = truthy(result) ? right : result;
    }
    return result;
  };

  const disjunction = () => {
    let result = conjunction();
    while (peek() === '||') {
      take();
      const right = conjunction();
      result = truthy(result) ? result : right;
    }
    return result;
  };

  const result = disjunction();
  if (pos !== tokens.length) {
    throw new Error(`余った字句 ${peek()}`);
  }
  return result;
}

function flowList(block, key) {
  const match = block.match(new RegExp(`^    ${key}: \\[(.*)\\]$`, 'm'));
  return match ? match[1].split(',').map((item) => item.trim()) : null;
}

// ワークフローの on: の購読（イベントの名前から types と branches へ。書いていなければ null）と、
// 入口ジョブ（needs を持たないジョブ）の if を取り出す。
function readJobIf(block) {
  const folded = block.match(/^ {4}if: >-\n((?: {6}.*\n)+)/m);
  const inline = block.match(/^ {4}if: (?!>-)(.+)$/m);
  if (folded) {
    return folded[1]
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean)
      .join(' ');
  }
  return inline ? inline[1] : '${{ true }}';
}

function readDefinition(text) {
  const onBlock = text.match(/^on:\n((?:[ #].*\n|\n)*)/m)[1];
  const triggers = new Map();
  for (const [, name, block] of onBlock.matchAll(/^ {2}([a-z_]+):\n((?: {4}.*\n)*)/gm)) {
    triggers.set(name, { types: flowList(block, 'types'), branches: flowList(block, 'branches') });
  }
  const jobsBlock = text.match(/^jobs:\n([\s\S]*)$/m)[1];
  const entryJobIfs = [];
  for (const [, block] of jobsBlock.matchAll(/^ {2}[a-z0-9_-]+:\n((?: {4}.*\n|\n)*)/gm)) {
    if (!/^ {4}needs:/m.test(block)) {
      entryJobIfs.push(readJobIf(block));
    }
  }
  return { triggers, entryJobIfs };
}

function sender(login) {
  return { login, type: login.endsWith('[bot]') ? 'Bot' : 'User' };
}

function prEvent(action, login, { base = 'main', changes } = {}) {
  return ['pull_request', { action, sender: sender(login), changes, pull_request: { number: 42, base: { ref: base } } }];
}

function review(action, login, body) {
  return ['pull_request_review', { action, sender: sender(login), pull_request: { number: 42 }, review: { body } }];
}

function reviewComment(action, login) {
  return [
    'pull_request_review_comment',
    { action, sender: sender(login), pull_request: { number: 42 }, comment: { user: { login }, body: 'x' } },
  ];
}

function comment(action, login, body) {
  return [
    'issue_comment',
    {
      action,
      sender: sender(login),
      issue: { number: 42, pull_request: { url: 'u' } },
      comment: { user: { login }, body },
    },
  ];
}

function mergeGroup(action) {
  return ['merge_group', { action, sender: sender('github-merge-queue[bot]') }];
}

function other(eventName, login) {
  return [eventName, { sender: sender(login) }];
}

const SUMMARY = '<!-- This is an auto-generated comment: summarize by coderabbit.ai -->\nWalkthrough';

const EVENTS = [
  ['人の push', prEvent('synchronize', 'j5ik2o'), 'evaluated'],
  ['ボットの push', prEvent('synchronize', 'renovate[bot]'), 'evaluated'],
  ['PR を開く', prEvent('opened', 'j5ik2o'), 'evaluated'],
  ['PR を再び開く', prEvent('reopened', 'j5ik2o'), 'evaluated'],
  ['draft を ready にする', prEvent('ready_for_review', 'j5ik2o'), 'no run'],
  ['PR の本文の編集', prEvent('edited', 'j5ik2o', { changes: { body: { from: '前の本文' } } }), 'skipped'],
  ['PR のタイトルの編集', prEvent('edited', 'j5ik2o', { changes: { title: { from: '前のタイトル' } } }), 'skipped'],
  [
    'base を main に付け替える',
    prEvent('edited', 'j5ik2o', { changes: { base: { ref: { from: 'feature' }, sha: { from: 'abc' } } } }),
    'evaluated',
  ],
  ['main 以外へ向けた PR への push', prEvent('synchronize', 'j5ik2o', { base: 'feature' }), 'no run'],
  ['ボットの本文のあるレビュー', review('submitted', 'coderabbitai[bot]', 'Actionable comments posted: 2'), 'evaluated'],
  ['ボットのスレッドへの返信', review('submitted', 'coderabbitai[bot]', null), 'evaluated'],
  ['ボットの本文を省いた新しい指摘のレビュー', review('submitted', 'coderabbitai[bot]', null), 'evaluated'],
  ['ボットの本文が空のレビュー', review('submitted', 'coderabbitai[bot]', ''), 'evaluated'],
  ['ボットのスレッドへの返信のコメント', reviewComment('created', 'coderabbitai[bot]'), 'no run'],
  ['人のスレッドへの返信のコメント', reviewComment('created', 'j5ik2o'), 'no run'],
  ['ボットのレビューの編集', review('edited', 'coderabbitai[bot]', 'Actionable comments posted: 2'), 'evaluated'],
  ['ボットの本文の無いレビューの却下', review('dismissed', 'coderabbitai[bot]', null), 'evaluated'],
  ['人のスレッドへの返信', review('submitted', 'j5ik2o', null), 'evaluated'],
  ['人のレビューでの対応済み', review('submitted', 'j5ik2o', '対応済み：直した'), 'evaluated'],
  ['人のトップレベルの対応済み', comment('created', 'j5ik2o', '対応済み：直した'), 'no run'],
  ['CodeRabbit の要約の編集', comment('edited', 'coderabbitai[bot]', SUMMARY), 'no run'],
  ['Codex のトップレベルのコメント', comment('created', 'chatgpt-codex-connector[bot]', 'Codex Review'), 'no run'],
  ['マージキューの検査', mergeGroup('checks_requested'), 'evaluated'],
  ['毎日の再評価', other('schedule', 'j5ik2o'), 'evaluated'],
  ['手で流す評価', other('workflow_dispatch', 'j5ik2o'), 'evaluated'],
];

function render(value) {
  if (value === undefined) return 'undefined';
  if (value === null) return 'null';
  if (typeof value === 'boolean' || typeof value === 'number') return String(value);
  if (typeof value === 'string') return `text:${value.toLowerCase()}`;
  return 'object';
}

const input = JSON.parse(require('fs').readFileSync(process.argv[2], 'utf8'));
const lines = [];
if (input.mode === 'eval') {
  input.expressions.forEach((expression, index) => {
    for (const [name, [eventName, payload]] of EVENTS) {
      let line;
      try {
        line = render(evaluate(expression, { github: { event_name: eventName, event: payload }, inputs: {} }));
      } catch {
        line = 'error';
      }
      lines.push(`${index}\t${name}\t${line}`);
    }
  });
} else {
  for (const text of input.texts) {
    let definition;
    try {
      definition = readDefinition(text);
    } catch {
      lines.push('error', '---');
      continue;
    }
    const list = (items) => (items === null ? 'null' : items.join('|'));
    for (const name of [...definition.triggers.keys()].sort()) {
      const filter = definition.triggers.get(name);
      lines.push(`on\t${name}\t${list(filter.types)}\t${list(filter.branches)}`);
    }
    for (const jobIf of definition.entryJobIfs) {
      lines.push(`if\t${jobIf}`);
    }
    lines.push('---');
  }
}
console.log(lines.join('\n'));
"#;

fn xtask() -> Command {
  Command::new(env!("CARGO_BIN_EXE_xtask"))
}

fn root() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask is in the repository").to_path_buf()
}

fn temp_dir(name: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!("xtask-workflow-triggers-{name}-{}", std::process::id()));
  let _ = fs::remove_dir_all(&dir);
  fs::create_dir_all(&dir).expect("temporary directory");
  dir
}

/// Runs the copy of the mjs on the input, given as JSON.
fn node(dir: &Path, input: &str) -> String {
  let script = dir.join("oracle.cjs");
  let data = dir.join("input.json");
  fs::write(&script, JAVASCRIPT).expect("script is written");
  fs::write(&data, input).expect("input is written");
  let output = Command::new("node").arg(&script).arg(&data).output().expect("node runs");
  assert!(output.status.success(), "node failed: {}", String::from_utf8_lossy(&output.stderr));
  String::from_utf8(output.stdout).expect("node prints UTF-8")
}

fn json_string(text: &str) -> String {
  let mut out = String::from("\"");
  for c in text.chars() {
    match c {
      | '"' => out.push_str("\\\""),
      | '\\' => out.push_str("\\\\"),
      | '\n' => out.push_str("\\n"),
      | '\t' => out.push_str("\\t"),
      | '\r' => out.push_str("\\r"),
      | c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
      | c => out.push(c),
    }
  }
  out.push('"');
  out
}

fn json_list(items: &[String]) -> String {
  format!("[{}]", items.iter().map(|item| json_string(item)).collect::<Vec<_>>().join(","))
}

/// A xorshift generator, so that the cases are the same on every run.
struct Random(u64);

impl Random {
  fn next(&mut self) -> u64 {
    self.0 ^= self.0 << 13;
    self.0 ^= self.0 >> 7;
    self.0 ^= self.0 << 17;
    self.0
  }

  fn below(&mut self, n: usize) -> usize {
    usize::try_from(self.next() % n as u64).expect("below n")
  }

  fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
    items[self.below(items.len())]
  }
}

const ATOMS: &[&str] = &[
  "github.event_name",
  "github.event.action",
  "github.event.changes.base",
  "github.event.changes",
  "github.event.changes.body.from",
  "github.event.sender.type",
  "github.event.sender.login",
  "github.event.review.body",
  "github.event.review",
  "github.event.pull_request.number",
  "github.event.pull_request.base.ref",
  "github.event.issue.pull_request",
  "github.event.comment.body",
  "github.event.missing.x",
  "github.event_name.length",
  "github",
  "inputs",
  "inputs.wait_for_other_checks",
  "unknown",
  "unknown.y",
  "'merge_group'",
  "'MERGE_GROUP'",
  "'pull_request'",
  "'edited'",
  "'Bot'",
  "'bot'",
  "''",
  "'it''s'",
  "'main'",
  "'synchronize'",
  "true",
  "false",
  "null",
];

const NOISE: &[&str] = &["=", ")", "(", ".", "'open", "1", "&", "|", "!", "==", "&&", "a b", "'a''", "$"];

const SPACES: &[&str] = &["", " ", "  ", "\t", "\n "];

fn expression(random: &mut Random, depth: usize) -> String {
  if depth == 0 {
    return random.pick(ATOMS).to_owned();
  }
  match random.below(9) {
    | 0 => random.pick(ATOMS).to_owned(),
    | 1 => {
      let space = random.pick(SPACES);
      format!("!{space}{}", expression(random, depth - 1))
    },
    | 2 => {
      let left = expression(random, depth - 1);
      let space = random.pick(SPACES);
      format!("{left} &&{space}{}", expression(random, depth - 1))
    },
    | 3 => {
      let left = expression(random, depth - 1);
      let space = random.pick(SPACES);
      format!("{left}{space}||{}", expression(random, depth - 1))
    },
    | 4 => format!("{} == {}", random.pick(ATOMS), random.pick(ATOMS)),
    | 5 => format!("{}{}!={}", random.pick(ATOMS), random.pick(SPACES), random.pick(ATOMS)),
    | 6 => {
      let space = random.pick(SPACES);
      format!("({space}{})", expression(random, depth - 1))
    },
    | 7 => format!("! {} == {}", random.pick(ATOMS), random.pick(ATOMS)),
    | _ => {
      let left = expression(random, depth - 1);
      format!("{left} {}", random.pick(NOISE))
    },
  }
}

fn expressions() -> Vec<String> {
  let mut random = Random(0x9e37_79b9_7f4a_7c15);
  let mut found: Vec<String> = (0..1500)
    .map(|index| {
      let text = expression(&mut random, 1 + index % 4);
      if random.below(4) == 0 {
        format!("${{{{ {text} }}}}")
      } else {
        text
      }
    })
    .collect();
  // The `if:` of Review Thread Resolution and the condition of the negative control.
  found.push(
    "${{ github.event_name != 'merge_group' && (github.event_name != 'pull_request' || github.event.action != 'edited' || github.event.changes.base) }}"
      .to_owned(),
  );
  found.push("${{ github.event_name == 'merge_group' }}".to_owned());
  found.push(
    "!(github.event.sender.type == 'Bot' && github.event_name == 'pull_request_review' && github.event.action == 'submitted' && !github.event.review.body)"
      .to_owned(),
  );
  found
}

#[test]
fn every_check_passes_on_the_current_workflow() {
  let output = xtask().arg("workflow-triggers").current_dir(root()).output().expect("xtask runs");
  let stdout = String::from_utf8_lossy(&output.stdout);
  assert!(output.status.success(), "{stdout}{}", String::from_utf8_lossy(&output.stderr));
  assert!(stdout.contains("ℹ tests 6\nℹ pass 6\nℹ fail 0"), "{stdout}");
}

#[test]
fn the_matrix_equals_the_matrix_of_the_mjs() {
  let output = xtask().args(["workflow-triggers", "--matrix"]).current_dir(root()).output().expect("xtask runs");
  assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
  let expected = fs::read_to_string(root().join("xtask/tests/fixtures/workflow_triggers_matrix.tsv")).expect("fixture");
  assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
}

#[test]
fn expressions_evaluate_as_in_the_mjs() {
  let dir = temp_dir("eval");
  let cases = expressions();
  let expected = node(&dir, &format!("{{\"mode\":\"eval\",\"expressions\":{}}}", json_list(&cases)));
  let output = xtask().arg("workflow-triggers").arg("--eval").args(&cases).output().expect("xtask runs");
  assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
  let actual = String::from_utf8(output.stdout).expect("UTF-8");
  // A string value may hold a newline (the summary of CodeRabbit), so a line without an index belongs to the case
  // before it.
  let mut index = 0;
  for (want, got) in expected.lines().zip(actual.lines()) {
    index = want.split('\t').next().and_then(|index| index.parse().ok()).unwrap_or(index);
    assert_eq!(got, want, "expression {:?}", cases[index]);
  }
  assert_eq!(expected.lines().count(), actual.lines().count());
  let _ = fs::remove_dir_all(dir);
}

/// Variants of the workflows: a line dropped, doubled, moved by a space, turned into a comment, given trailing
/// spaces, or an `if:` folded with `>-` or broken.
fn variants(texts: &[String]) -> Vec<String> {
  let mut random = Random(0x2545_f491_4f6c_dd1d);
  let mut found = Vec::new();
  for text in texts {
    let lines: Vec<&str> = text.split('\n').collect();
    for _ in 0..40 {
      let mut copy: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
      let at = random.below(copy.len());
      match random.below(7) {
        | 0 => {
          copy.remove(at);
        },
        | 1 => copy.insert(at, copy[at].clone()),
        | 2 => copy[at] = format!(" {}", copy[at]),
        | 3 => copy[at] = copy[at].strip_prefix(' ').unwrap_or(&copy[at]).to_owned(),
        | 4 => copy[at] = format!("# {}", copy[at]),
        | 5 => {
          if let Some(rest) = copy[at].strip_prefix("    if: ") {
            let rest = rest.to_owned();
            copy[at] = "    if: >-".to_owned();
            copy.insert(at + 1, format!("      {rest}"));
            copy.insert(at + 2, String::new());
          } else {
            copy[at] = "    if: >-".to_owned();
          }
        },
        | _ => copy[at] = format!("{}  ", copy[at]),
      }
      found.push(copy.join("\n"));
    }
  }
  found
}

#[test]
fn the_reader_reads_as_the_mjs() {
  let dir = temp_dir("read");
  let mut texts: Vec<String> = fs::read_dir(root().join(".github/workflows"))
    .expect("workflows")
    .map(|entry| fs::read_to_string(entry.expect("entry").path()).expect("workflow"))
    .collect();
  texts.sort();
  let cases: Vec<String> = texts.iter().cloned().chain(variants(&texts)).collect();
  let expected = node(&dir, &format!("{{\"mode\":\"read\",\"texts\":{}}}", json_list(&cases)));
  let mut actual = String::new();
  for (index, text) in cases.iter().enumerate() {
    let path = dir.join(format!("{index}.yml"));
    fs::write(&path, text).expect("variant is written");
    let output = xtask().args(["workflow-triggers", "--read"]).arg(&path).output().expect("xtask runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    actual.push_str(&String::from_utf8(output.stdout).expect("UTF-8"));
    actual.push_str("---\n");
  }
  let expected: Vec<&str> = expected.split("---\n").collect();
  let actual: Vec<&str> = actual.split("---\n").collect();
  for (index, (want, got)) in expected.iter().zip(&actual).enumerate() {
    assert_eq!(got, want, "variant {index}:\n{}", cases.get(index).map_or("", String::as_str));
  }
  let _ = fs::remove_dir_all(dir);
}

#[test]
fn main_pr_ci_and_ci_declare_pull_requests_read_and_lean_gate_sentinel() {
  let main_pr_ci = fs::read_to_string(root().join(".github/workflows/main-pr-ci.yml")).expect("main-pr-ci.yml");
  let ci = fs::read_to_string(root().join(".github/workflows/ci.yml")).expect("ci.yml");

  assert!(
    main_pr_ci.contains("contents: read\n      pull-requests: read"),
    "main-pr-ci.yml jobs.ci.permissions must include pull-requests: read"
  );
  assert!(
    ci.contains("permissions:\n  contents: read\n  pull-requests: read"),
    "ci.yml permissions must include pull-requests: read"
  );
  assert!(
    ci.contains("check-result: ${{ steps.lean_gate.outcome }}"),
    "ci.yml lean job must export steps.lean_gate.outcome"
  );
  assert!(ci.contains("id: lean_gate"), "ci.yml lean job must contain the final lean_gate sentinel step");
}

/// Checks a GitHub Actions YAML document for duplicate mapping keys at the same indentation level.
fn find_duplicate_yaml_keys(text: &str) -> Vec<(usize, String)> {
  let mut duplicates = Vec::new();
  // Stack of (indent, keys_seen_in_current_mapping).
  let mut stack: Vec<(usize, Vec<String>)> = Vec::new();
  let mut block_scalar_indent: Option<usize> = None;

  for (idx, raw_line) in text.lines().enumerate() {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
      continue;
    }
    let indent = raw_line.bytes().take_while(|&b| b == b' ').count();
    if let Some(scalar_indent) = block_scalar_indent {
      if indent > scalar_indent {
        continue;
      }
      block_scalar_indent = None;
    }

    // Sequence item `- ...` starts a fresh mapping scope at its content indent.
    let (effective_indent, content) = if let Some(rest) = trimmed.strip_prefix("- ") {
      let item_indent = indent + 2;
      while stack.last().is_some_and(|&(lvl, _)| lvl >= item_indent) {
        stack.pop();
      }
      (item_indent, rest.trim_start())
    } else if trimmed == "-" {
      while stack.last().is_some_and(|&(lvl, _)| lvl > indent) {
        stack.pop();
      }
      continue;
    } else {
      while stack.last().is_some_and(|&(lvl, _)| lvl > indent) {
        stack.pop();
      }
      (indent, trimmed)
    };

    // Extract mapping key before `:` (ignore quoted strings or lines without a key separator).
    let Some((key_raw, value_raw)) = content.split_once(':') else {
      continue;
    };
    let key = key_raw.trim();
    let value = value_raw.trim();
    if key.is_empty()
      || key.starts_with('\'')
      || key.starts_with('"')
      || (!value.is_empty() && !value_raw.starts_with(' '))
    {
      continue;
    }

    if stack.last().is_none_or(|&(lvl, _)| lvl < effective_indent) {
      stack.push((effective_indent, Vec::new()));
    }
    if let Some((_, keys)) = stack.last_mut() {
      if keys.iter().any(|existing| existing == key) {
        duplicates.push((idx + 1, key.to_owned()));
      } else {
        keys.push(key.to_owned());
      }
    }

    if matches!(value, "|" | "|-" | "|+" | ">" | ">-" | ">+") {
      block_scalar_indent = Some(effective_indent);
    }
  }
  duplicates
}

#[test]
fn workflow_yaml_files_have_no_duplicate_mapping_keys() {
  // Negative control: duplicate `fetch-depth: 0` must be caught.
  let broken = "jobs:\n  lean:\n    steps:\n      - uses: actions/checkout@v6\n        with:\n          fetch-depth: 0\n          fetch-depth: 0\n";
  assert_eq!(find_duplicate_yaml_keys(broken), vec![(7, "fetch-depth".to_owned())]);

  let workflows_dir = root().join(".github/workflows");
  let mut checked = 0usize;
  for entry in fs::read_dir(&workflows_dir).expect("read .github/workflows") {
    let path = entry.expect("entry").path();
    if path.extension().is_some_and(|ext| ext == "yml" || ext == "yaml") {
      let text = fs::read_to_string(&path).expect("read workflow");
      let dups = find_duplicate_yaml_keys(&text);
      assert!(dups.is_empty(), "{} has duplicate YAML keys: {dups:?}", path.display());
      checked += 1;
    }
  }
  assert!(checked >= 4, "expected to check workflow files, got {checked}");
}

/// Returns true only when `lines` (a job body) declares an active, uncommented `pull-requests: read`
/// entry inside its `permissions:` mapping.
fn job_grants_pull_requests_read(lines: &[&str]) -> bool {
  let mut perm_indent: Option<usize> = None;
  for raw_line in lines {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
      continue;
    }
    let indent = raw_line.bytes().take_while(|&b| b == b' ').count();
    let without_comment = trimmed.split('#').next().unwrap_or("").trim();
    if let Some(p_indent) = perm_indent {
      if indent <= p_indent {
        perm_indent = None;
      } else if let Some((k, v)) = without_comment.split_once(':') {
        if k.trim() == "pull-requests" && v.trim() == "read" {
          return true;
        }
      }
    }
    if perm_indent.is_none() && without_comment == "permissions:" {
      perm_indent = Some(indent);
    }
  }
  false
}

#[test]
fn all_callers_of_ci_reusable_workflow_grant_pull_requests_read() {
  // Negative controls: commented-out lines or entries outside `permissions:` must be rejected.
  assert!(!job_grants_pull_requests_read(&[
    "    permissions:",
    "      contents: read",
    "      # pull-requests: read",
    "    uses: ./.github/workflows/ci.yml",
  ]));
  assert!(!job_grants_pull_requests_read(&[
    "    env:",
    "      pull-requests: read",
    "    permissions:",
    "      contents: read",
    "    uses: ./.github/workflows/ci.yml",
  ]));
  assert!(job_grants_pull_requests_read(&[
    "    permissions:",
    "      contents: read",
    "      pull-requests: read # needed for merge_group",
    "    uses: ./.github/workflows/ci.yml",
  ]));

  let workflows_dir = root().join(".github/workflows");
  let mut callers = Vec::new();

  for entry in fs::read_dir(&workflows_dir).expect("read .github/workflows") {
    let path = entry.expect("entry").path();
    if !path.extension().is_some_and(|ext| ext == "yml" || ext == "yaml") {
      continue;
    }
    let text = fs::read_to_string(&path).expect("read workflow");
    let mut in_jobs = false;
    let mut current_job: Option<String> = None;
    let mut job_lines: Vec<&str> = Vec::new();

    let mut check_job = |job_name: &str, lines: &[&str]| {
      if lines.iter().any(|l| l.trim() == "uses: ./.github/workflows/ci.yml") {
        assert!(
          job_grants_pull_requests_read(lines),
          "{} job `{job_name}` calls ./.github/workflows/ci.yml without active `pull-requests: read` permission",
          path.display()
        );
        callers.push(format!("{}:{job_name}", path.file_name().unwrap().to_string_lossy()));
      }
    };

    for line in text.lines() {
      if line == "jobs:" {
        in_jobs = true;
        continue;
      }
      if !in_jobs {
        continue;
      }
      if !line.starts_with(' ') && !line.trim().is_empty() && !line.trim_start().starts_with('#') {
        if let Some(job) = current_job.take() {
          check_job(&job, &job_lines);
          job_lines.clear();
        }
        in_jobs = false;
        continue;
      }
      if line.starts_with("  ")
        && !line.starts_with("   ")
        && line.trim_end().ends_with(':')
        && !line.trim_start().starts_with('#')
      {
        if let Some(job) = current_job.take() {
          check_job(&job, &job_lines);
          job_lines.clear();
        }
        current_job = Some(line.trim().trim_end_matches(':').to_owned());
      } else if current_job.is_some() {
        job_lines.push(line);
      }
    }
    if let Some(job) = current_job.take() {
      check_job(&job, &job_lines);
    }
  }

  callers.sort();
  assert_eq!(
    callers,
    vec!["lean-cache-keepalive.yml:lean", "main-pr-ci.yml:ci", "verification-weekly.yml:required",],
    "unexpected callers of ./.github/workflows/ci.yml"
  );
}

fn check_main_pr_ci_guardrails(yaml: &str) -> Result<(), String> {
  if !yaml
    .contains("format('main-pr-ci-merge-group-{0}-attempt-{1}', github.event.merge_group.head_sha, github.run_attempt)")
  {
    return Err("main-pr-ci.yml must isolate merge_group concurrency by head_sha and run_attempt".to_owned());
  }
  if !yaml
    .contains("cancel-in-progress: ${{ github.event_name == 'pull_request' && github.event.action == 'synchronize' }}")
  {
    return Err("main-pr-ci.yml cancel-in-progress must be restricted to pull_request synchronize".to_owned());
  }
  if !yaml.contains("name: Fraktory CI Gate") {
    return Err("main-pr-ci.yml must preserve Fraktory CI Gate".to_owned());
  }
  Ok(())
}

fn check_ci_yml_guardrails(yaml: &str) -> Result<(), String> {
  if !yaml.contains("github.workflow == 'CI' && github.event_name == 'push' && github.ref == 'refs/heads/main'")
    || !yaml.contains("'ci-push-main'")
  {
    return Err("ci.yml must serialize push: main under github.workflow == 'CI' guard".to_owned());
  }
  if !yaml.contains(
    "cancel-in-progress: ${{ github.workflow == 'CI' && github.event_name == 'pull_request' && github.event.action == 'synchronize' }}",
  ) {
    return Err("ci.yml cancel-in-progress must require github.workflow == 'CI' && pull_request synchronize".to_owned());
  }
  if !yaml.contains("timeout-minutes: 18") || !yaml.contains("CHECK_TIMEOUT_MINUTES: 18") {
    return Err("ci.yml check job must set timeout-minutes: 18 and CHECK_TIMEOUT_MINUTES: 18".to_owned());
  }
  if !yaml.contains("timeout-minutes: 15") || !yaml.contains("QUINT_TIMEOUT_MINUTES: 15") {
    return Err("ci.yml quint job must set timeout-minutes: 15 and QUINT_TIMEOUT_MINUTES: 15".to_owned());
  }
  if !yaml.contains("timeout-minutes: 35") || !yaml.contains("VEIL_TIMEOUT_MINUTES: 35") {
    return Err("ci.yml veil job must set timeout-minutes: 35 and VEIL_TIMEOUT_MINUTES: 35".to_owned());
  }
  for required in [
    "workflow_dispatch:",
    "thumbv7em-none-eabi",
    "cargo xtask syn-check-guard",
    "cargo xtask ci-time-margin check",
    "cargo xtask ci-time-margin quint",
    "cargo xtask ci-time-margin veil",
    "cargo xtask ci-time-margin qnt-mutants",
    "cargo xtask ci-time-margin aislop",
    "cargo xtask ci-time-margin lean",
    "cargo xtask veil-changes",
    "cargo xtask veil-check",
    "prefix-key: \"v1-check\"",
    "prefix-key: \"v1-quint\"",
    "prefix-key: \"v1-veil\"",
    "prefix-key: \"v1-qnt-mutants\"",
    "path: ${{ runner.temp }}/lean-diagnostics/*.log",
    "retention-days: 7",
    "steps.checkout.outcome == 'success'",
    "github.workflow != 'CI' || github.event_name != 'workflow_dispatch' || inputs.jobs == 'all' || inputs.jobs == 'check'",
    "github.workflow != 'CI' || github.event_name != 'workflow_dispatch' || inputs.jobs == 'all' || inputs.jobs == 'quint'",
    "github.workflow != 'CI' || github.event_name != 'workflow_dispatch' || inputs.jobs == 'all' || inputs.jobs == 'veil'",
    "github.workflow != 'CI' || github.event_name != 'workflow_dispatch' || inputs.jobs == 'all' || inputs.jobs == 'aislop'",
    "github.workflow != 'CI' || github.event_name != 'workflow_dispatch' || inputs.jobs == 'all' || inputs.jobs == 'lean'",
    "github.workflow != 'CI' || github.event_name != 'workflow_dispatch' || inputs.jobs == 'all' || inputs.jobs == 'qnt-mutants'",
  ] {
    if !yaml.contains(required) {
      return Err(format!("ci.yml is missing required Wave 7 guardrail: {required}"));
    }
  }
  Ok(())
}

#[test]
fn wave6_ci_and_main_pr_ci_guardrails_hold_and_negative_controls_fail() {
  let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root");
  let main_pr_ci = fs::read_to_string(root.join(".github/workflows/main-pr-ci.yml")).expect("read main-pr-ci.yml");
  let ci_yml = fs::read_to_string(root.join(".github/workflows/ci.yml")).expect("read ci.yml");

  check_main_pr_ci_guardrails(&main_pr_ci).expect("main-pr-ci.yml guardrails pass");
  check_ci_yml_guardrails(&ci_yml).expect("ci.yml guardrails pass");

  // Negative controls: breaking concurrency, cancel-in-progress, workflow == 'CI' guard, timeout, or inputs.jobs fails.
  let bad_main_cancel = main_pr_ci.replace(
    "github.event_name == 'pull_request' && github.event.action == 'synchronize'",
    "github.event.action == 'synchronize'",
  );
  assert!(check_main_pr_ci_guardrails(&bad_main_cancel).is_err(), "unrestricted cancel-in-progress must fail");

  let bad_main_mg = main_pr_ci.replace("github.event.merge_group.head_sha", "github.run_id");
  assert!(check_main_pr_ci_guardrails(&bad_main_mg).is_err(), "non-head_sha merge_group concurrency must fail");

  let bad_ci_workflow_guard =
    ci_yml.replace("github.workflow == 'CI' && github.event_name == 'push'", "github.event_name == 'push'");
  assert!(check_ci_yml_guardrails(&bad_ci_workflow_guard).is_err(), "dropping workflow == 'CI' guard must fail");

  let bad_ci_timeout = ci_yml.replace("timeout-minutes: 18", "timeout-minutes: 25");
  assert!(check_ci_yml_guardrails(&bad_ci_timeout).is_err(), "changing check timeout-minutes must fail");

  let bad_ci_dispatch = ci_yml.replace("inputs.jobs == 'veil'", "inputs.jobs == 'other'");
  assert!(check_ci_yml_guardrails(&bad_ci_dispatch).is_err(), "breaking inputs.jobs dispatch filter must fail");

  let bad_ci_cache = ci_yml.replace("prefix-key: \"v1-quint\"", "prefix-key: \"v1-check\"");
  assert!(check_ci_yml_guardrails(&bad_ci_cache).is_err(), "colliding rust-cache prefix-key must fail");
}

fn collect_qnt_invariants(src: &str, root_invariant: &str) -> Result<Vec<String>, String> {
  let header = format!("val {root_invariant} = and {{");
  let mut lines = src.lines();
  let Some(_) = lines.find(|line| line.trim() == header) else {
    return Err(format!("missing root invariant `{header}`"));
  };
  let mut names = Vec::new();
  for line in lines {
    let trimmed = line.trim();
    if trimmed == "}" {
      return Ok(names);
    }
    let name = trimmed.trim_end_matches(',');
    if !name.is_empty() && !name.starts_with("//") {
      names.push(name.to_owned());
    }
  }
  Err(format!("unterminated root invariant `{header}`"))
}

const EXPECTED_WORKFLOW_INVARIANTS: [&str; 62] = [
  "unsubscribedNeverRuns",
  "subscribedNeedsFilters",
  "listedWithoutFiltersSubscribes",
  "evaluatedNeedsTruthyEntry",
  "skippedNeedsNoTruthyEntry",
  "subscribedValidRuns",
  "operatorsKeepTheirMeaning",
  "undefinedIsNotNull",
  "commentsNeverRun",
  "readyForReviewAndOtherBasesNeverRun",
  "editedEvaluatedOnlyOnBaseChange",
  "pullRequestUpdatesEvaluated",
  "reviewsEvaluated",
  "mergeGroupScheduleAndDispatchEvaluated",
  "queueNumberNeedsQueueRef",
  "statusSuccessOnlyOnSuccess",
  "sweepNeverCancelsLiveOrUnknownBranch",
  "sweepNeverCancelsOwnRunOrBranch",
  "sweepCancelsOnlyStaleMergeGroup",
  "sweepStaleMergeGroupCancels",
  "ignoredMissingReasonAlwaysRejected",
  "ignoredIssueRefRequiresOpen",
  "ignoredFreeFormRequiresAllowlist",
  "ignoredAuditPassesOnlyWhenClean",
  "dailyApiErrorFailsClosed",
  "dailyHealthyWithoutIssueIsNoOp",
  "dailyFailureAvoidsDuplicateIssue",
  "dailyRecoveryClosesExisting",
  "dailyUnrelatedIssueNeverManaged",
  "writtenBaseIntoMainIsVerifiedFirstParent",
  "verifiedTestMergeWritesItsFirstParent",
  "otherBranchWritesEventBase",
  "testMergeNeedsActualBaseThenHead",
  "testMergeNeedsEventBaseInFirstParentChain",
  "testMergeNeedsActualBaseOnMain",
  "matchingTestMergePasses",
  "groupHeadNeedsSameCommit",
  "groupFirstParentNeedsBaseInChain",
  "leanNoBaseRuns",
  "leanOtherEventsRun",
  "leanSkipNeedsNoRelevantChange",
  "leanUnchangedSkips",
  "mainPrCiMergeGroupNeverCancels",
  "mainPrCiCancelOnlyOnPrSynchronize",
  "ciWorkflowCallNeverInterferes",
  "ciPushMainNeverCancelsRunning",
  "ciPushMainReplacesPendingOnThirdPush",
  "synCheckSuppressionAlwaysFails",
  "synCheckPrAndMergeGroupRequireBase",
  "timeMarginExceedsOnlyAboveEightyPercent",
  "synCheckBasePullRequestRequiresCommit",
  "synCheckBaseMergeGroupRequiresCommit",
  "synCheckBasePushSkipsOnZeroBefore",
  "synCheckBaseDispatchSkipsOnEmpty",
  "veilNoBaseRuns",
  "veilOtherEventsRun",
  "veilSkipNeedsNoRelevantChange",
  "veilUnchangedSkips",
  "gatePassesOnlyWhenAllSucceed",
  "ciJobLeanOnlySkipsNonLean",
  "ciJobMergeGroupSkipsQntMutants",
  "ciJobWorkflowCallUnaffectedByDispatchFilter",
];

fn check_workflow_split_partition(models: &[(&str, &str, &str)], expected: &[&str]) -> Result<(), String> {
  let mut seen = std::collections::BTreeMap::<String, &str>::new();
  for &(file, root_invariant, src) in models {
    let invariants = collect_qnt_invariants(src, root_invariant)?;
    if invariants.is_empty() {
      return Err(format!("{file}: root invariant `{root_invariant}` is empty"));
    }
    for name in invariants {
      let decl = format!("val {name} =");
      if !src.lines().any(|line| line.trim_start().starts_with(&decl)) {
        return Err(format!("{file}: missing declaration `{decl}`"));
      }
      if let Some(prev) = seen.insert(name.clone(), file) {
        return Err(format!("duplicate invariant `{name}` in `{prev}` and `{file}`"));
      }
    }
  }
  let actual: std::collections::BTreeSet<&str> = seen.keys().map(String::as_str).collect();
  let expected_set: std::collections::BTreeSet<&str> = expected.iter().copied().collect();
  if actual != expected_set {
    let missing: Vec<&str> = expected_set.difference(&actual).copied().collect();
    let unexpected: Vec<&str> = actual.difference(&expected_set).copied().collect();
    return Err(format!("invariant set mismatch: missing={missing:?}, unexpected={unexpected:?}"));
  }
  Ok(())
}

#[test]
fn workflow_split_models_partition_invariants_without_duplication() {
  let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root");
  let workflow_qnt = fs::read_to_string(root.join("models/tooling/workflow.qnt")).expect("read workflow.qnt");
  let workflow_ops_qnt =
    fs::read_to_string(root.join("models/tooling/workflow_ops.qnt")).expect("read workflow_ops.qnt");
  let workflow_ci_qnt = fs::read_to_string(root.join("models/tooling/workflow_ci.qnt")).expect("read workflow_ci.qnt");
  let gate_veil_qnt =
    fs::read_to_string(root.join("models/tooling/workflow_gate_veil.qnt")).expect("read workflow_gate_veil.qnt");

  check_workflow_split_partition(
    &[
      ("models/tooling/workflow.qnt", "workflowInvariant", &workflow_qnt),
      ("models/tooling/workflow_ops.qnt", "workflowOpsInvariant", &workflow_ops_qnt),
      ("models/tooling/workflow_ci.qnt", "workflowCiInvariant", &workflow_ci_qnt),
      ("models/tooling/workflow_gate_veil.qnt", "workflowGateVeilInvariant", &gate_veil_qnt),
    ],
    &EXPECTED_WORKFLOW_INVARIANTS,
  )
  .expect("split workflow models must partition all 62 expected invariants cleanly");

  // Negative control 1: duplicating an invariant across two split models must fail.
  let duplicated = format!("{workflow_qnt}\n// duplicate test\n").replace(
    "    mergeGroupScheduleAndDispatchEvaluated,\n  }",
    "    mergeGroupScheduleAndDispatchEvaluated,\n    gatePassesOnlyWhenAllSucceed,\n  }\n  val gatePassesOnlyWhenAllSucceed = true",
  );
  assert!(
    check_workflow_split_partition(
      &[
        ("models/tooling/workflow.qnt", "workflowInvariant", &duplicated),
        ("models/tooling/workflow_ops.qnt", "workflowOpsInvariant", &workflow_ops_qnt),
        ("models/tooling/workflow_ci.qnt", "workflowCiInvariant", &workflow_ci_qnt),
        ("models/tooling/workflow_gate_veil.qnt", "workflowGateVeilInvariant", &gate_veil_qnt),
      ],
      &EXPECTED_WORKFLOW_INVARIANTS,
    )
    .is_err(),
    "duplicate invariant across split models must fail partition check"
  );

  // Negative control 2: swapping one expected invariant for another declared predicate (keeping count at 62) must fail.
  let swapped = workflow_qnt.replace(
    "    mergeGroupScheduleAndDispatchEvaluated,\n  }",
    "    swappedPlaceholderInvariant,\n  }\n  val swappedPlaceholderInvariant = true",
  );
  let swap_err = check_workflow_split_partition(
    &[
      ("models/tooling/workflow.qnt", "workflowInvariant", &swapped),
      ("models/tooling/workflow_ops.qnt", "workflowOpsInvariant", &workflow_ops_qnt),
      ("models/tooling/workflow_ci.qnt", "workflowCiInvariant", &workflow_ci_qnt),
      ("models/tooling/workflow_gate_veil.qnt", "workflowGateVeilInvariant", &gate_veil_qnt),
    ],
    &EXPECTED_WORKFLOW_INVARIANTS,
  )
  .expect_err("swapping an invariant while preserving count 62 must fail exact set check");
  assert!(
    swap_err.contains("mergeGroupScheduleAndDispatchEvaluated") && swap_err.contains("swappedPlaceholderInvariant"),
    "expected missing and unexpected invariant names in error, got: {swap_err}"
  );
}

/// The `run:` step of the job `check` in `ci.yml` named `name`, from its `- name:` line up to the next step.
fn check_step<'a>(yaml: &'a str, name: &str) -> &'a str {
  let start = yaml.find(&format!("      - name: {name}\n")).unwrap_or_else(|| panic!("ci.yml has no step {name}"));
  let rest = &yaml[start + 1..];
  let end = rest.find("\n      - ").map_or(rest.len(), |end| end + 1);
  &yaml[start..start + 1 + end]
}

/// Issue #173: on a pull request, the checks that diff against a base compare with the base that
/// `ci-checkout pull-request` verified and wrote, not with the base of the event, which can predate main.
#[test]
fn pull_request_checks_compare_with_the_base_that_ci_checkout_verified() {
  let ci = fs::read_to_string(root().join(".github/workflows/ci.yml")).expect("ci.yml");
  let checkout = check_step(&ci, "Verify pull request test merge parents");
  assert!(checkout.contains("id: pr_checkout\n"), "{checkout}");
  assert!(checkout.contains("if: ${{ github.event_name == 'pull_request' }}\n"), "{checkout}");
  assert!(checkout.contains("BASE_REF: ${{ github.base_ref }}\n"), "{checkout}");
  assert!(
    checkout.contains(r#"cargo xtask ci-checkout pull-request "$BASE_SHA" "$HEAD_SHA" "$BASE_REF""#),
    "{checkout}"
  );
  for name in ["Syn-check suppression and base guard", "Check formal verification evidence (pull_request)"] {
    let step = check_step(&ci, name);
    assert!(step.contains("PR_BASE: ${{ steps.pr_checkout.outputs.base }}\n"), "{name}: {step}");
    assert!(!step.contains("github.event.pull_request.base.sha"), "{name}: {step}");
  }
  // Only the steps of the job `check` see `steps.pr_checkout`; in another job the expression is empty.
  let check = &ci[ci.find("\n  check:\n").expect("job check")..ci.find("\n  quint:\n").expect("job quint")];
  assert_eq!(ci.matches("steps.pr_checkout.").count(), check.matches("steps.pr_checkout.").count());
}
