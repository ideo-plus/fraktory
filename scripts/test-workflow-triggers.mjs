/**
 * Review Thread Resolution の起動条件に PR のイベントを流し、run とジョブができるかを確かめる。
 *
 *   node scripts/test-workflow-triggers.mjs
 *
 * issue_comment は既定のブランチで走るので、購読すると main に run ができる。
 * pull_request_review_comment は、スレッドへの返信1件で pull_request_review と2本目の run を作る。
 * ready_for_review は HEAD を変えないので、status を付け直す run は要らない。
 * base を main に付け替えると HEAD は変わらず edited だけが届くので、edited は購読して評価する。
 * 本文やタイトルだけの edited は base が変わらないので、refresh の if でジョブを作らない。
 * マージキューのコミットにも status を載せるため、merge_group（checks_requested）を購読して評価する。
 * ボットの本文の無いレビューも評価する。スレッドへの返信か、本文を省いて新しい指摘を付けた
 * レビューかは、イベントの中身では区別できない（ペイロードが同じ）。
 * 直す前の定義、edited を購読しない定義、merge_group を購読しない定義、本文の無いボットのレビューを飛ばす条件を、負の対照として再生する。
 *
 * j5ik2o/dotfiles の tests/workflow_triggers_test.py を写した。このリポジトリのスクリプトに合わせて
 * Node で書き（Python を足すと aislop の検査に ruff が要る）、pull_request の types と branches も読む。
 * YAML のライブラリは使わず、ワークフローの決まった形だけを読む。
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const WORKFLOW = join(dirname(fileURLToPath(import.meta.url)), '..', '.github', 'workflows', 'review-thread-resolution.yml');

// 直す前の定義（そのままの写し）。issue_comment と pull_request_review_comment を購読し、
// pull_request に ready_for_review があった。ジョブに if は無かった。
const BEFORE = `name: Review Thread Resolution

# Check unresolved comments は HEAD のコミットに付く commit status なので、PR を開いたときと push したときにも
# 走らせ、新しい HEAD に必ず載せる（載らないと scripts/takt/merge-pr.sh が RETRY を返し続ける）。
# 閉じている間の push には synchronize が届かないので reopened も、draft の扱いは共有の workflow 次第なので
# ready_for_review も足す。
on:
  pull_request:
    branches: [main]
    types: [opened, synchronize, reopened, ready_for_review]
  pull_request_review:
    types: [submitted, edited, dismissed]
  pull_request_review_comment:
    types: [created, edited, deleted]
  issue_comment:
    types: [created, edited, deleted]
  schedule:
    - cron: "17 18 * * *"
  workflow_dispatch:
    inputs:
      pr_number:
        description: PR number to refresh. Leave empty to refresh all open main PRs.
        required: false
        type: string
      wait_for_other_checks:
        description: Refresh the review status (true) or fail the run when comments are unresolved (false).
        required: false
        default: true
        type: boolean

jobs:
  refresh:
    uses: j5ik2o/ci/.github/workflows/review-thread-resolution.yml@v2
    permissions:
      contents: read
      statuses: write
      issues: read
      pull-requests: read
    with:
      pr_number: \${{ github.event_name == 'pull_request' && format('{0}', github.event.pull_request.number) || inputs.pr_number }}
      wait_for_other_checks: \${{ (github.event_name != 'workflow_dispatch' || inputs.wait_for_other_checks) && 'true' || 'false' }}
      base_branch: main
      required_context: Check unresolved comments
      extra_ignored_auto_report_author_patterns: |
        coderabbitai\tReview limit reached
        cursor\tBugbot couldn't run - usage limit reached
        chatgpt-codex-connector\tCodex Review Summary
      ci_ref: v2
`;

// ボットの本文の無いレビューを飛ばす条件（ideo-plus/fraktor-rs#1381 の形）。今の if に足して再生する。
// マージキューの無いリポジトリでは、本文を省いた新しい指摘のレビューを取りこぼす。
const SKIP_BOT_NO_BODY =
  "!(github.event.sender.type == 'Bot' && github.event_name == 'pull_request_review'" +
  " && github.event.action == 'submitted' && !github.event.review.body)";

const TOKEN = /\s*(?:(?<str>'(?:[^']|'')*')|(?<op>&&|\|\||==|!=|[!().])|(?<name>[A-Za-z_][A-Za-z0-9_-]*))/y;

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

function subscribed(triggers, [eventName, payload]) {
  const filter = triggers.get(eventName);
  if (!filter) {
    return false;
  }
  if (filter.types && !filter.types.includes(payload.action)) {
    return false;
  }
  return !filter.branches || filter.branches.includes(payload.pull_request.base.ref);
}

function outcome(triggers, entryJobIfs, event) {
  if (!subscribed(triggers, event)) {
    return 'no run';
  }
  const [eventName, payload] = event;
  const context = { github: { event_name: eventName, event: payload }, inputs: {} };
  return entryJobIfs.some((jobIf) => truthy(evaluate(jobIf, context))) ? 'evaluated' : 'skipped';
}

function violations({ triggers, entryJobIfs }) {
  return EVENTS.flatMap(([name, event, expected]) => {
    const actual = outcome(triggers, entryJobIfs, event);
    return actual === expected ? [] : [`${name}: ${actual}（期待は ${expected}）`];
  });
}

const currentText = () => readFileSync(WORKFLOW, 'utf8');
const current = () => readDefinition(currentText());

test('PR のイベントだけで run を作り、レビューと merge_group を評価する', () => {
  assert.deepEqual(violations(current()), []);
});

test('直す前の定義では、コメントと ready_for_review で run ができ、base の付け替えと merge_group で run ができなかった', () => {
  assert.deepEqual(violations(readDefinition(BEFORE)), [
    'draft を ready にする: evaluated（期待は no run）',
    'PR の本文の編集: no run（期待は skipped）',
    'PR のタイトルの編集: no run（期待は skipped）',
    'base を main に付け替える: no run（期待は evaluated）',
    'ボットのスレッドへの返信のコメント: evaluated（期待は no run）',
    '人のスレッドへの返信のコメント: evaluated（期待は no run）',
    '人のトップレベルの対応済み: evaluated（期待は no run）',
    'CodeRabbit の要約の編集: evaluated（期待は no run）',
    'Codex のトップレベルのコメント: evaluated（期待は no run）',
    'マージキューの検査: no run（期待は evaluated）',
  ]);
});

test('edited を購読しないと、base を main に付け替えた PR に status が付かない', () => {
  const text = currentText();
  const withoutEdited = text.replace('types: [opened, synchronize, reopened, edited]', 'types: [opened, synchronize, reopened]');
  assert.notEqual(withoutEdited, text);
  assert.deepEqual(violations(readDefinition(withoutEdited)), [
    'PR の本文の編集: no run（期待は skipped）',
    'PR のタイトルの編集: no run（期待は skipped）',
    'base を main に付け替える: no run（期待は evaluated）',
  ]);
});

test('merge_group を購読しないと、マージキューのコミットに status が付かない', () => {
  const text = currentText();
  const withoutMergeGroup = text.replace('  merge_group:\n    types: [checks_requested]\n', '');
  assert.notEqual(withoutMergeGroup, text);
  assert.deepEqual(violations(readDefinition(withoutMergeGroup)), [
    'マージキューの検査: no run（期待は evaluated）',
  ]);
});

test('ボットの本文の無いレビューを飛ばすと、新しいスレッドを取りこぼす', () => {
  const { triggers, entryJobIfs } = current();
  assert.deepEqual(
    violations({ triggers, entryJobIfs: entryJobIfs.map((jobIf) => `(${unwrap(jobIf)}) && ${SKIP_BOT_NO_BODY}`) }),
    [
      'ボットのスレッドへの返信: skipped（期待は evaluated）',
      'ボットの本文を省いた新しい指摘のレビュー: skipped（期待は evaluated）',
      'ボットの本文が空のレビュー: skipped（期待は evaluated）',
    ],
  );
});
