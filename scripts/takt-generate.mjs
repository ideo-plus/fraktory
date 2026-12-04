/**
 * TAKT の資産のうち、正本から作れるものを生成する。
 *
 *   node scripts/takt-generate.mjs          生成し直す
 *   node scripts/takt-generate.mjs --check  生成物と正本が食い違えば失敗する
 *
 * 1. prompts/ を正本にして、TAKT が名前で引く facet（.takt/facets/）と全工程ルール
 *    （.takt/workflows/rules/）を作る。prompts/ は frontmatter も TAKT の指示行も持たない
 *    Markdown にする（Attractor の DOT へ移すため）。TAKT は workflow_call の引数に
 *    .takt/facets/ の名前しか受け取らず、パスは呼ばれる側の workflow を基準に解決されて失敗する。
 *    builtin を継承するものは本文の後ろに {extends: 親} の1行を足す。本文を先に置くのは、
 *    TAKT がプロンプトに policy と knowledge の先頭 2,000 字しか載せないため。
 * 2. .takt/workflows/<名前>.yaml を正本にして、同じ流れの Attractor の DOT（docs/takt/<名前>.dot）を作る。
 *    YAML はこの workflow の書き方だけを読む。知らない書き方があれば止める。
 */
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

const FACET_DIRS = {
  policies: '.takt/facets/policies',
  knowledge: '.takt/facets/knowledge',
  instructions: '.takt/facets/instructions',
  rules: '.takt/workflows/rules',
};

const BUILTIN_PARENTS = {
  'policies/coding': 'coding',
  'policies/testing': 'testing',
  'knowledge/architecture': 'architecture',
  'instructions/fraktory-plan': 'scenario-based-plan',
  'instructions/fraktory-tests-present': 'scenario-based-write-tests-first',
};

const DOT_WORKFLOWS = ['fraktory-domain-vo'];

const OUTCOMES = ['SUCCESS', 'PARTIAL_SUCCESS', 'RETRY', 'FAIL', 'SKIPPED'];

const TAKT_ONLY_SYNTAX = [/^---\s*$/m, /\{\s*extends\s*:/, /\{\{\s*include\s*:/];

function read(path) {
  return readFileSync(join(root, path), 'utf-8');
}

function markdownFiles(dir) {
  return existsSync(join(root, dir)) ? readdirSync(join(root, dir)).filter((name) => name.endsWith('.md')).sort() : [];
}

function facetOutputs(outputs, problems) {
  for (const [kind, outputDir] of Object.entries(FACET_DIRS)) {
    for (const file of markdownFiles(join('prompts', kind))) {
      const key = `${kind}/${file.slice(0, -'.md'.length)}`;
      const body = read(join('prompts', kind, file));
      const syntax = TAKT_ONLY_SYNTAX.find((pattern) => pattern.test(body));
      if (syntax) {
        problems.push(`prompts/${kind}/${file} は TAKT だけの書式を含む（${syntax}）`);
        continue;
      }
      const parent = BUILTIN_PARENTS[key];
      outputs.set(join(outputDir, file), parent ? `${body.trimEnd()}\n\n{extends: ${parent}}\n` : body);
    }
  }
  for (const key of Object.keys(BUILTIN_PARENTS)) {
    if (!existsSync(join(root, 'prompts', `${key}.md`))) {
      problems.push(`BUILTIN_PARENTS の prompts/${key}.md がない`);
    }
  }
}

/**
 * workflow の steps を読む。各工程は、2 字下げの `- name:`、4 字下げのフィールド、
 * 6 字下げのリストと rules の `- condition:`、8 字下げの `next:` で書く。
 */
function parseSteps(yaml, source) {
  const lines = yaml.split('\n');
  const start = lines.indexOf('steps:');
  if (start < 0) {
    throw new Error(`${source} に steps: がない`);
  }
  const initial = yaml.match(/^initial_step: (\S+)$/m)?.[1];
  const steps = [];
  let step;
  let list;
  let folded;
  for (const line of lines.slice(start + 1)) {
    let match;
    if ((match = line.match(/^ {2}- name: (\S+)$/))) {
      step = { name: match[1], kind: 'agent', fields: {}, lists: {}, rules: [] };
      steps.push(step);
      list = undefined;
      folded = undefined;
    } else if ((match = line.match(/^ {4}([a-z_]+):(?: (.*))?$/))) {
      list = undefined;
      folded = undefined;
      if (match[2] === '>-') {
        folded = match[1];
        step.fields[folded] = '';
      } else if (/^[|>]/.test(match[2] ?? '')) {
        throw new Error(`${source} の工程 ${step.name} の ${match[1]} は読めない書き方（${match[2]}）。>- か1行で書く`);
      } else if (match[2] === undefined) {
        list = match[1];
        step.lists[list] = [];
      } else {
        step.fields[match[1]] = match[2];
      }
    } else if ((match = line.match(/^ {6}(\S.*)$/)) && folded) {
      step.fields[folded] = `${step.fields[folded]} ${match[1]}`.trim();
    } else if ((match = line.match(/^ {6}- condition: (.+)$/)) && list === 'rules') {
      step.rules.push({ condition: match[1] });
    } else if ((match = line.match(/^ {8}next: (\S+)$/)) && list === 'rules') {
      step.rules.at(-1).next = match[1];
    } else if ((match = line.match(/^ {6}- (\S+)$/)) && list && list !== 'rules') {
      step.lists[list].push(match[1]);
    } else if ((match = line.match(/^ {8}command: (.+)$/)) && list === 'system_inputs') {
      step.fields.command = match[1];
    }
  }
  for (const each of steps) {
    each.kind = each.fields.kind ?? 'agent';
    if (each.rules.length === 0 || each.rules.some((rule) => rule.next === undefined)) {
      throw new Error(`${source} の工程 ${each.name} の rules を読めない`);
    }
  }
  return { initial, steps };
}

function edgeCondition(step, condition, source) {
  if (step.kind === 'system') {
    if (condition === 'when(true)') {
      return 'outcome=fail';
    }
    const outcome = condition.match(/\.result\.stdout == "([A-Z_]+)"\)$/)?.[1];
    if (OUTCOMES.includes(outcome)) {
      return `context.tool.output=${outcome}`;
    }
  } else if (step.kind === 'workflow_call') {
    const outcome = { COMPLETE: 'success', ABORT: 'fail' }[condition];
    if (outcome) {
      return `outcome=${outcome}`;
    }
  } else {
    const outcome = condition.match(/^([A-Z_]+)（/)?.[1];
    if (OUTCOMES.includes(outcome)) {
      return `outcome=${outcome.toLowerCase()}`;
    }
  }
  throw new Error(`${source} の工程 ${step.name} の条件「${condition}」を Outcome に対応づけられない`);
}

function quote(value) {
  return `"${value.replaceAll('\\', '\\\\').replaceAll('"', '\\"')}"`;
}

function attributes(pairs) {
  return pairs.filter(([, value]) => value !== undefined).map(([key, value]) => `${key}=${quote(value)}`).join(', ');
}

function promptPath(kind, name) {
  return existsSync(join(root, 'prompts', kind, `${name}.md`)) ? `prompts/${kind}/${name}.md` : `takt-builtin:${name}`;
}

function nodeStatement(step) {
  const common = [['label', step.name], ['goal_gate', 'true']];
  if (step.kind === 'system') {
    return `${step.name} [shape=parallelogram, ${attributes([...common, ['tool_command', step.fields.command]])}]`;
  }
  if (step.kind === 'workflow_call') {
    return `${step.name} [shape=box, ${attributes([...common, ['prompt', step.fields.description], ['takt_call', step.fields.call]])}]`;
  }
  return `${step.name} [shape=box, ${attributes([
    ...common,
    ['prompt', step.fields.description],
    ['prompt_file', promptPath('instructions', step.fields.instruction)],
    ['persona', step.fields.persona],
    ['policy', step.lists.policy?.map((name) => promptPath('policies', name)).join(',')],
    ['knowledge', step.lists.knowledge?.map((name) => promptPath('knowledge', name)).join(',')],
  ])}]`;
}

function dot(name) {
  const source = `.takt/workflows/${name}.yaml`;
  const { initial, steps } = parseSteps(read(source), source);
  const target = (next) => (next === 'COMPLETE' || next === 'ABORT' ? 'exit' : next);
  const lines = [
    `// ${source} から scripts/takt-generate.mjs が生成する。手で編集しない。`,
    '// 工程と Node の対応は docs/takt/README.md にある。',
    `digraph ${name.replaceAll('-', '_')} {`,
    `  graph [goal=${quote(`TAKT の workflow ${name} と同じ流れ`)}]`,
    '  start [shape=Mdiamond, label="start"]',
    '  exit [shape=Msquare, label="exit"]',
    ...steps.map((step) => `  ${nodeStatement(step)}`),
    `  start -> ${initial}`,
    ...steps.flatMap((step) =>
      step.rules.map((rule) => `  ${step.name} -> ${target(rule.next)} [condition=${quote(edgeCondition(step, rule.condition, source))}]`),
    ),
    '}',
    '',
  ];
  return lines.join('\n');
}

function expectedOutputs() {
  const outputs = new Map();
  const problems = [];
  facetOutputs(outputs, problems);
  for (const name of DOT_WORKFLOWS) {
    try {
      outputs.set(`docs/takt/${name}.dot`, dot(name));
    } catch (error) {
      problems.push(error.message);
    }
  }
  return { outputs, problems };
}

function existingFacetOutputs() {
  return Object.values(FACET_DIRS).flatMap((dir) => markdownFiles(dir).map((file) => join(dir, file)));
}

function check(outputs) {
  const problems = [];
  for (const [path, content] of outputs) {
    const actual = existsSync(join(root, path)) ? read(path) : undefined;
    if (actual !== content) {
      problems.push(`${path} が正本から生成したものと食い違う`);
    }
  }
  for (const path of existingFacetOutputs()) {
    if (!outputs.has(path)) {
      problems.push(`${path} に対応する prompts/ のファイルがない`);
    }
  }
  return problems;
}

function generate(outputs) {
  for (const path of existingFacetOutputs()) {
    if (!outputs.has(path)) {
      rmSync(join(root, path));
    }
  }
  for (const [path, content] of outputs) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), content);
  }
}

const { outputs, problems } = expectedOutputs();
if (problems.length === 0) {
  if (process.argv.includes('--check')) {
    problems.push(...check(outputs));
  } else {
    generate(outputs);
    console.log(`${outputs.size} 件を生成した`);
  }
}
if (problems.length > 0) {
  console.error(problems.join('\n'));
  console.error('直すには prompts/ か .takt/workflows/ を編集して `node scripts/takt-generate.mjs` を実行する。');
  process.exit(1);
}
