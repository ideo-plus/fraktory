/**
 * .qnt の変異検査。参照モデルの写しに文字列の置き換えを1か所当て、モデル検査と MBT の再生で捕まえられるかを確かめる。
 *
 *   node scripts/mutate-model.mjs models/attractor/value_rules.mutants.json
 *
 * 定義の package は MBT の driver を持つ crate（省略すると fraktory-domain）、test はその driver のテストの名前。
 *
 * 変異を「拒否できた」と数えるのは、次の両方が宣言と一致したときだけ。
 * - 違反した不変条件の集合（quint verify）が violated_invariants と完全に一致する。
 * - MBT（cargo test）が失敗し、最初に食い違った action と項目が expect.mbt と一致する。
 * 「落ちれば拒否」と数えると、別の理由で落ちた変異まで拒否に数えてしまう（fraktor-rs #969）。
 *
 * 判定器がそこへ退化していないことを、実行ごとに対照の宣言で確かめる（自己検査）。
 */
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

// quint-connect 0.1.2 が状態の食い違いを報告するときの見出し。
const DIVERGENCE_HEADING = 'Specification and implementation states diverge';
// driver が Shape::parse などの変換に失敗したときに出す目印（crates/fraktory-domain/tests/value_rules_mbt.rs）。
const PARSE_FAILURE_MARKER = /driver parse failed: action=([A-Za-z_][A-Za-z0-9_]*) /;
const PARSE_ITEM = 'parse';
const MBT_SEED = '42';
const MBT_MAX_SAMPLES = '32';
const MBT_MAX_STEPS = '16';
const VERIFY_MAX_STEPS = '5';

class DefinitionError extends Error {}

function run(command, args, options) {
  const result = spawnSync(command, args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024, ...options });
  if (result.error) {
    throw result.error;
  }
  return { status: result.status, output: `${result.stdout}${result.stderr}` };
}

function countOccurrences(text, needle) {
  let count = 0;
  for (let at = text.indexOf(needle); at !== -1; at = text.indexOf(needle, at + needle.length)) {
    count += 1;
  }
  return count;
}

function applyReplacement(source, replace) {
  if (replace.from === '') {
    throw new DefinitionError('replace.from が空文字');
  }
  const count = countOccurrences(source, replace.from);
  if (count !== 1) {
    throw new DefinitionError(`replace.from ${JSON.stringify(replace.from)} が ${count} か所に当たる（ちょうど1か所でなければならない）`);
  }
  // 置き換えの文字列の $ を特殊な意味に取らせないため、関数で渡す。
  return source.replace(replace.from, () => replace.to);
}

/** base からの path を解決する。base の中に収まらない path は DefinitionError にする。 */
function containedPath(base, path) {
  const resolved = resolve(base, path);
  const fromBase = relative(base, resolved);
  if (fromBase === '' || fromBase === '..' || fromBase.startsWith(`..${sep}`) || isAbsolute(fromBase)) {
    throw new DefinitionError(`spec ${JSON.stringify(path)} がリポジトリの中のファイルを指していない`);
  }
  return resolved;
}

/** 変異を写しにだけ書く。写しの外を指す spec は書く前に DefinitionError にする。 */
function writeMutant(copy, spec, mutated) {
  writeFileSync(containedPath(copy, spec), mutated);
}

function loadDefinition(path) {
  const definition = JSON.parse(readFileSync(resolve(root, path), 'utf8'));
  for (const key of ['spec', 'test']) {
    if (typeof definition[key] !== 'string' || definition[key] === '') {
      throw new DefinitionError(`${key} がない`);
    }
  }
  if (definition.package !== undefined && (typeof definition.package !== 'string' || definition.package === '')) {
    throw new DefinitionError('package が空でない文字列でない');
  }
  containedPath(root, definition.spec);
  for (const key of ['actions', 'invariants', 'state_fields', 'mutants']) {
    if (!Array.isArray(definition[key]) || definition[key].length === 0) {
      throw new DefinitionError(`${key} が空でない配列でない`);
    }
  }
  const items = new Set([...definition.state_fields, PARSE_ITEM]);
  const ids = new Set();
  for (const mutant of definition.mutants) {
    if (ids.has(mutant.id)) {
      throw new DefinitionError(`変異の id ${mutant.id} が重複している`);
    }
    ids.add(mutant.id);
    const unknownInvariant = mutant.expect.violated_invariants.find((name) => !definition.invariants.includes(name));
    if (unknownInvariant !== undefined) {
      throw new DefinitionError(`${mutant.id}: invariants にない不変条件 ${unknownInvariant} を宣言している`);
    }
    if (!definition.actions.includes(mutant.expect.mbt.action)) {
      throw new DefinitionError(`${mutant.id}: actions にない action ${mutant.expect.mbt.action} を宣言している`);
    }
    if (!items.has(mutant.expect.mbt.item)) {
      throw new DefinitionError(`${mutant.id}: 項目 ${mutant.expect.mbt.item} は state_fields にも ${PARSE_ITEM} にもない`);
    }
  }
  return definition;
}

function repositoryFiles() {
  const { status, output } = run('git', ['ls-files', '-z', '-co', '--exclude-standard'], { cwd: root });
  if (status !== 0) {
    throw new Error(`git ls-files が失敗した:\n${output}`);
  }
  // 作業ツリーで消したが index に残っているファイルは、作業ツリーの状態に合わせて写さない。
  return output.split('\0').filter((path) => path !== '' && existsSync(join(root, path)));
}

function withRepositoryCopy(files, action) {
  const copy = mkdtempSync(join(tmpdir(), 'fraktory-mutate-model-'));
  try {
    for (const path of files) {
      mkdirSync(dirname(join(copy, path)), { recursive: true });
      copyFileSync(join(root, path), join(copy, path));
    }
    return action(copy);
  } finally {
    rmSync(copy, { recursive: true, force: true });
  }
}

function withTemporaryDirectory(action) {
  const directory = mkdtempSync(join(tmpdir(), 'fraktory-mutate-model-itf-'));
  try {
    return action(directory);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

function countActionsTaken(definition) {
  return withTemporaryDirectory((directory) => {
    const { status, output } = run(
      'quint',
      [
        'run',
        '--mbt',
        '--seed',
        MBT_SEED,
        '--max-samples',
        MBT_MAX_SAMPLES,
        '--n-traces',
        MBT_MAX_SAMPLES,
        '--max-steps',
        MBT_MAX_STEPS,
        '--out-itf',
        join(directory, 'trace_{seq}.itf.json'),
        definition.spec,
      ],
      { cwd: root },
    );
    if (status !== 0) {
      throw new Error(`元のモデルで quint run が失敗した:\n${output}`);
    }
    const counts = new Map(definition.actions.map((action) => [action, 0]));
    for (const file of readdirSync(directory)) {
      for (const state of JSON.parse(readFileSync(join(directory, file), 'utf8')).states) {
        const action = state['mbt::actionTaken'];
        counts.set(action, (counts.get(action) ?? 0) + 1);
      }
    }
    return counts;
  });
}

function observeInvariants(copy, definition) {
  const violated = [];
  for (const invariant of definition.invariants) {
    const { status, output } = run(
      'quint',
      ['verify', '--max-steps', VERIFY_MAX_STEPS, '--invariant', invariant, definition.spec],
      { cwd: copy },
    );
    if (status === 0) {
      continue;
    }
    if (!output.includes('[violation]')) {
      throw new Error(`quint verify --invariant ${invariant} が違反の報告なしに失敗した:\n${output}`);
    }
    violated.push(invariant);
  }
  return violated;
}

/** cargo test の出力から、最初に現れた失敗の action と項目を取り出す。取り出せなければ null。 */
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
  // 統一 diff の仕様側の行（"-    handler_text: ..."）のうち最初のものが、最初に食い違ったフィールド。
  const field = /^\s*-\s+([A-Za-z_][A-Za-z0-9_]*):/m.exec(output.slice(divergenceAt));
  if (actions.length === 0 || field === null) {
    return null;
  }
  return { action: actions[actions.length - 1][1], item: field[1] };
}

function observeMbt(copy, definition) {
  const { status, output } = run(
    'cargo',
    ['test', '-p', definition.package ?? 'fraktory-domain', '--test', definition.test, '--locked'],
    {
      cwd: copy,
      // 依存の再ビルドを避けるため、リポジトリの target を共有する。QUINT_VERBOSE は action の名前を出させるため。
      env: { ...process.env, CARGO_TARGET_DIR: join(root, 'target'), QUINT_VERBOSE: '1' },
    },
  );
  return { passed: status === 0, mismatch: status === 0 ? null : firstMismatch(output), output };
}

function sameSet(left, right) {
  const sortedLeft = [...left].sort();
  const sortedRight = [...right].sort();
  return sortedLeft.length === sortedRight.length && sortedLeft.every((name, index) => name === sortedRight[index]);
}

function judge(observation, expect) {
  const reasons = [];
  if (!sameSet(observation.violated, expect.violated_invariants)) {
    reasons.push(
      `違反した不変条件 [${observation.violated.join(', ')}] が宣言 [${expect.violated_invariants.join(', ')}] と一致しない`,
    );
  }
  if (observation.mbt.passed) {
    reasons.push('MBT が通った');
  } else if (observation.mbt.mismatch === null) {
    reasons.push('MBT は失敗したが、食い違った action と項目を出力から取り出せない');
  } else {
    const { action, item } = observation.mbt.mismatch;
    if (action !== expect.mbt.action || item !== expect.mbt.item) {
      reasons.push(`MBT が ${action}/${item} で食い違った（宣言は ${expect.mbt.action}/${expect.mbt.item}）`);
    }
  }
  return { rejected: reasons.length === 0, reasons };
}

function observeMutant(files, definition, source, mutant) {
  const mutated = applyReplacement(source, mutant.replace);
  return withRepositoryCopy(files, (copy) => {
    writeMutant(copy, definition.spec, mutated);
    const typecheck = run('quint', ['typecheck', definition.spec], { cwd: copy });
    if (typecheck.status !== 0) {
      throw new DefinitionError(`${mutant.id}: 変異の写しが型検査に通らない:\n${typecheck.output}`);
    }
    return { violated: observeInvariants(copy, definition), mbt: observeMbt(copy, definition) };
  });
}

function selfCheck(definition, source, observations) {
  const failures = [];
  const expectNotRejected = (label, observation, expect) => {
    if (judge(observation, expect).rejected) {
      failures.push(`${label}: 宣言を替えても「拒否できた」と判定された`);
    }
  };

  const [first] = definition.mutants;
  const otherItem = [...definition.state_fields, PARSE_ITEM].find((item) => item !== first.expect.mbt.item);
  expectNotRejected('対照1（項目だけを替える）', observations.get(first.id), {
    ...first.expect,
    mbt: { ...first.expect.mbt, item: otherItem },
  });

  const parseMutant = definition.mutants.find((mutant) => mutant.expect.mbt.item === PARSE_ITEM);
  if (parseMutant === undefined) {
    failures.push(`対照1b: 項目 ${PARSE_ITEM} を宣言した変異がない`);
  } else {
    expectNotRejected('対照1b（parse を状態の項目に替える）', observations.get(parseMutant.id), {
      ...parseMutant.expect,
      mbt: { ...parseMutant.expect.mbt, item: definition.state_fields[0] },
    });
  }

  const withInvariants = definition.mutants.find((mutant) => mutant.expect.violated_invariants.length > 0);
  if (withInvariants === undefined) {
    failures.push('対照2: 不変条件の違反を宣言した変異がない');
  } else {
    expectNotRejected('対照2（違反する不変条件を1つ抜く）', observations.get(withInvariants.id), {
      ...withInvariants.expect,
      violated_invariants: withInvariants.expect.violated_invariants.slice(1),
    });
  }

  const expectDefinitionError = (label, from) => {
    try {
      applyReplacement(source, { from, to: '' });
      failures.push(`${label}: 定義の誤りとして弾かれなかった`);
    } catch (error) {
      if (!(error instanceof DefinitionError)) {
        throw error;
      }
    }
  };
  const absent = `${first.replace.from}\u0000`;
  const repeated = 'match';
  if (countOccurrences(source, absent) !== 0 || countOccurrences(source, repeated) < 2) {
    failures.push('対照3: 0か所と2か所以上に当たる from を spec から作れない');
  } else {
    expectDefinitionError('対照3（0か所）', absent);
    expectDefinitionError('対照3（2か所以上）', repeated);
  }

  withTemporaryDirectory((outer) => {
    const copy = join(outer, 'copy');
    mkdirSync(copy);
    const escape = join(outer, 'escape.qnt');
    for (const [label, spec] of [['対照4（../）', '../escape.qnt'], ['対照4（絶対パス）', escape]]) {
      try {
        writeMutant(copy, spec, '');
        failures.push(`${label}: 写しの外を指す spec が定義の誤りとして弾かれなかった`);
      } catch (error) {
        if (!(error instanceof DefinitionError)) {
          throw error;
        }
      }
      if (existsSync(escape)) {
        failures.push(`${label}: 写しの外にファイルを書いた`);
        rmSync(escape);
      }
    }
  });
  return failures;
}

function main(definitionPath) {
  const definition = loadDefinition(definitionPath);
  const source = readFileSync(join(root, definition.spec), 'utf8');

  const unguarded = definition.invariants.filter(
    (name) => !definition.mutants.some((mutant) => mutant.expect.violated_invariants.includes(name)),
  );
  if (unguarded.length > 0) {
    throw new DefinitionError(`どの変異にも違反を宣言されていない不変条件がある: ${unguarded.join(', ')}`);
  }
  for (const mutant of definition.mutants) {
    applyReplacement(source, mutant.replace);
  }

  const counts = countActionsTaken(definition);
  console.log(`action の出現回数（seed ${MBT_SEED}、${MBT_MAX_SAMPLES} 本 × ${MBT_MAX_STEPS} 手）:`);
  for (const [action, count] of counts) {
    console.log(`  ${action}: ${count}`);
  }
  const missing = definition.actions.filter((action) => (counts.get(action) ?? 0) === 0);
  if (missing.length > 0) {
    console.error(`一度も起きない action がある: ${missing.join(', ')}`);
    return 1;
  }

  const files = repositoryFiles();
  const observations = new Map();
  let survived = 0;
  for (const mutant of definition.mutants) {
    const observation = observeMutant(files, definition, source, mutant);
    observations.set(mutant.id, observation);
    const verdict = judge(observation, mutant.expect);
    const mismatch = observation.mbt.mismatch === null ? 'なし' : `${observation.mbt.mismatch.action}/${observation.mbt.mismatch.item}`;
    console.log(
      `${verdict.rejected ? '拒否できた' : '拒否できない'}: ${mutant.id}（違反 [${observation.violated.join(', ')}]、MBT の食い違い ${mismatch}）`,
    );
    if (!verdict.rejected) {
      survived += 1;
      for (const reason of verdict.reasons) {
        console.error(`  ${reason}`);
      }
      if (!observation.mbt.passed && observation.mbt.mismatch === null) {
        console.error(observation.mbt.output);
      }
    }
  }

  const selfCheckFailures = selfCheck(definition, source, observations);
  for (const failure of selfCheckFailures) {
    console.error(`自己検査の失敗: ${failure}`);
  }
  if (selfCheckFailures.length === 0) {
    console.log('自己検査: 対照1、1b、2、3、4 はどれも期待どおり「拒否できない」か「定義の誤り」と判定された');
  }

  return survived === 0 && selfCheckFailures.length === 0 ? 0 : 1;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [definitionPath] = process.argv.slice(2);
  if (definitionPath === undefined) {
    console.error('使い方: node scripts/mutate-model.mjs <変異の定義の JSON>');
    process.exit(2);
  }
  try {
    process.exit(main(definitionPath));
  } catch (error) {
    console.error(error instanceof DefinitionError ? `変異の定義の誤り: ${error.message}` : error);
    process.exit(1);
  }
}
