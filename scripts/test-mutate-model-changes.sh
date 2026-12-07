#!/usr/bin/env bash
# 一時的なリポジトリで変更を1つずつコミットし、scripts/mutate-model-changes.sh が
# .qnt の変異検査を走らせるか（true）飛ばすか（false）を、変更したファイルとイベントごとに確かめる。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
script="$repo_root/scripts/mutate-model-changes.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

cd "$work"
git init -q -b main
git config user.email test@example.com
git config user.name test
for file in docs/testing.md README.md models/attractor/value_rules.qnt models/attractor/value_rules.mutants.json \
  scripts/mutate-model-changes.sh scripts/verify-lean.sh \
  crates/fraktory-domain/tests/value_rules_mbt.rs crates/fraktory-domain/tests/shape.rs \
  crates/fraktory-domain/src/attractor.rs crates/fraktory-domain/src/attractor/timeout.rs crates/fraktory-domain/src/lib.rs \
  crates/fraktory-tool-decision/tests/gate_mbt.rs crates/fraktory-tool-decision/src/gate.rs \
  crates/fraktory-tool-decision/src/gate/decide.rs crates/fraktory-tool-decision/src/merge_pr.rs \
  crates/fraktory-tool-decision/src/mutate_model.rs crates/fraktory-tool-decision/src/mutate_model/judge.rs \
  crates/fraktory-tool-decision/src/mutate_model/changes/decide.rs crates/fraktory-tool-decision/tests/mutate_model_mbt.rs \
  crates/quint-lean/src/json.rs \
  xtask/src/mutate_model.rs xtask/src/mutate_model/changes.rs xtask/src/quint_lean.rs xtask/src/main.rs xtask/src/merge_pr.rs \
  .github/workflows/ci.yml .github/workflows/main-pr-ci.yml .github/actions/quint-evaluator/action.yml mise.toml; do
  mkdir -p "$(dirname "$file")"
  printf 'base\n' >"$file"
done
git add -A
git commit -q -m base
base=$(git rev-parse HEAD)

expect() {
  local want=$1 event=$2 label=$3 got
  shift 3
  git checkout -q --detach "$base"
  for file in "$@"; do
    mkdir -p "$(dirname "$file")"
    printf 'changed\n' >>"$file"
  done
  git add -A
  git commit -q --allow-empty -m "$label"
  got=$("$script" "$event" "$base" 2>/dev/null) || got="error($?)"
  if [[ "$got" == "$want" ]]; then
    printf 'OK  %-5s %s\n' "$want" "$label"
  else
    printf 'NG  %-5s %s (got %s)\n' "$want" "$label" "$got"
    failures=$((failures + 1))
  fi
}

expect false pull_request 'docs だけ' docs/testing.md README.md
expect false pull_request 'MBT と関係しない Rust と Lean の道具' crates/fraktory-domain/src/lib.rs \
  crates/fraktory-domain/tests/shape.rs scripts/verify-lean.sh .github/workflows/main-pr-ci.yml \
  crates/fraktory-tool-decision/src/merge_pr.rs xtask/src/merge_pr.rs crates/fraktory-tool-decision/tests/mutate_model_mbt.rs
expect false pull_request '変更なし'
expect true pull_request 'models/ の1行' models/attractor/value_rules.qnt
expect true pull_request '新しい .qnt' models/attractor/new_rules.qnt
expect true pull_request '変異の定義' models/attractor/value_rules.mutants.json
expect true pull_request 'models/ の外の変異の定義' other/extra.mutants.json
expect true pull_request '変異検査の判断のモジュール' crates/fraktory-tool-decision/src/mutate_model.rs
expect true pull_request '変異検査の判断' crates/fraktory-tool-decision/src/mutate_model/judge.rs
expect true pull_request 'この判定の判断' crates/fraktory-tool-decision/src/mutate_model/changes/decide.rs
expect true pull_request '変異検査の命令' xtask/src/mutate_model.rs
expect true pull_request 'この判定の命令' xtask/src/mutate_model/changes.rs
expect true pull_request '変異検査が使うリポジトリのルート解決' xtask/src/quint_lean.rs
expect true pull_request 'xtask のサブコマンドの分岐' xtask/src/main.rs
expect true pull_request '変異検査が使う JSON の読み取り' crates/quint-lean/src/json.rs
expect true pull_request 'この判定のスクリプト' scripts/mutate-model-changes.sh
expect true pull_request 'MBT の driver' crates/fraktory-domain/tests/value_rules_mbt.rs
expect true pull_request 'attractor のモジュール' crates/fraktory-domain/src/attractor.rs
expect true pull_request '値オブジェクト' crates/fraktory-domain/src/attractor/timeout.rs
expect true pull_request 'ゲートの MBT の driver' crates/fraktory-tool-decision/tests/gate_mbt.rs
expect true pull_request 'ゲートの判断のモジュール' crates/fraktory-tool-decision/src/gate.rs
expect true pull_request 'ゲートの判断' crates/fraktory-tool-decision/src/gate/decide.rs
expect true pull_request 'ci.yml' .github/workflows/ci.yml
expect true pull_request 'Quint の評価器の準備' .github/actions/quint-evaluator/action.yml
expect true pull_request 'mise.toml' mise.toml
expect true merge_group 'マージキューで models/' models/attractor/value_rules.qnt
expect false merge_group 'マージキューで docs だけ' docs/testing.md
expect true push 'main への push は docs だけでも走らせる' docs/testing.md
expect true workflow_dispatch '手動の実行（週1回の検査から呼ぶ場合を含む）は docs だけでも走らせる' docs/testing.md
expect true schedule '定期実行は docs だけでも走らせる' docs/testing.md

git checkout -q --detach "$base"
git mv models/attractor/value_rules.qnt docs/value_rules.qnt
git commit -q -m 'models/ の外へ移す'
got=$("$script" pull_request "$base" 2>/dev/null) || got="error($?)"
if [[ "$got" == true ]]; then printf 'OK  true  models/ の外へ移したファイル\n'; else
  printf 'NG  true  models/ の外へ移したファイル (got %s)\n' "$got"; failures=$((failures + 1)); fi

git checkout -q --detach "$base"
printf 'changed\n' >>docs/testing.md
git commit -q -am 'base のない pull_request'
got=$("$script" pull_request '' 2>/dev/null) || got="error($?)"
if [[ "$got" == true ]]; then printf 'OK  true  base がなければ走らせる\n'; else
  printf 'NG  true  base がなければ走らせる (got %s)\n' "$got"; failures=$((failures + 1)); fi
got=$("$script" pull_request 0000000000000000000000000000000000000000 2>/dev/null) || got="error($?)"
if [[ "$got" == true ]]; then printf 'OK  true  base が 0 なら走らせる\n'; else
  printf 'NG  true  base が 0 なら走らせる (got %s)\n' "$got"; failures=$((failures + 1)); fi

if ((failures > 0)); then
  printf '%d 件が期待と違った\n' "$failures" >&2
  exit 1
fi
