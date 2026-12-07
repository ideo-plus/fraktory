#!/usr/bin/env bash
# CI で .qnt の変異検査（mise run mutate-model）を走らせるかを決める。
#
#   scripts/mutate-model-changes.sh <イベント名> [<base のコミット>]
#
# 標準出力に true（走らせる）か false（飛ばす）を書き、比べたファイルを標準エラーに書く。
# pull_request と merge_group では、base から HEAD までに、参照モデル、変異の定義、変異検査の本体、
# MBT の driver、MBT が照合する値オブジェクトとゲートの判断、検査の道具のどれかが変わったときだけ true にする。
# main への push、手動の実行、定期実行、比べられる base がないときは、変更に関係なく true にする。
set -euo pipefail

event=${1:?usage: mutate-model-changes.sh <event> [<base>]}
base=${2:-}

case "$event" in
  pull_request | merge_group) ;;
  *)
    printf '%s では変更に関係なく走らせる\n' "$event" >&2
    echo true
    exit 0
    ;;
esac

if [[ -z "$base" || "$base" =~ ^0+$ ]] || ! git cat-file -e "$base^{commit}" 2>/dev/null; then
  printf '%s に比べられる base がないので走らせる\n' "$event" >&2
  echo true
  exit 0
fi

files=$(git diff --name-only "$base" HEAD -- \
  models \
  ':(glob)**/*.mutants.json' \
  scripts/mutate-model.mjs \
  scripts/mutate-model-changes.sh \
  crates/fraktory-domain/tests/value_rules_mbt.rs \
  crates/fraktory-domain/src/attractor.rs \
  crates/fraktory-domain/src/attractor \
  crates/fraktory-tool-decision/tests/gate_mbt.rs \
  crates/fraktory-tool-decision/src/gate.rs \
  crates/fraktory-tool-decision/src/gate \
  .github/workflows/ci.yml \
  .github/actions/quint-evaluator \
  mise.toml)
printf 'Changed files since %s:\n%s\n' "$base" "${files:-<none>}" >&2
if [[ -n "$files" ]]; then echo true; else echo false; fi
