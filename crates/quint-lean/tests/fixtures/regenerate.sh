#!/usr/bin/env bash
# 試験の入力（各 .qnt の中間表現と source map）を Quint で作り直す。Quint の版を上げたときに流す。
# source map の絶対パスは、リポジトリからの相対パスに直す（試験が場所の表示を比べるため）。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/../../../.." && pwd)
cd "$repo_root"
for qnt in crates/quint-lean/tests/fixtures/*.qnt; do
  base=${qnt%.qnt}
  quint compile --out "$base.ir.json" "$qnt"
  quint parse --out /dev/null --source-map "$base.map.json" "$qnt"
  sed -i.bak "s#\"$repo_root/#\"#g" "$base.map.json"
  rm "$base.map.json.bak"
done
