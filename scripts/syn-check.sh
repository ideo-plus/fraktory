#!/usr/bin/env bash
# crates の Rust のファイルを syn-check の全 11 規則で検査する。使う規則はここだけに置く。理由は docs/syn-check.md にある。
# 引数を省くと crates 全体を見る。違反があれば終了コード 1 で終わる。
# syn-check はディレクトリを渡すと target という名前のディレクトリと . で始まるディレクトリを飛ばすので、
# .rs のファイルをここで1つずつ集めて渡す（src/target/ のようなモジュールも検査から漏らさない）。
set -euo pipefail

list=$(mktemp)
trap 'rm -f "$list"' EXIT
# find が1つでもパスを読めなければ、ここで終わる（集められたファイルだけで検査を通さない）。
find "${@:-crates}" -type f -name '*.rs' -print0 | LC_ALL=C sort -z >"$list"

files=()
while IFS= read -r -d '' file; do
  files+=("$file")
done <"$list"

if ((${#files[@]} == 0)); then
  printf '検査する .rs のファイルが見つからない: %s\n' "${*:-crates}" >&2
  exit 2
fi

syn-check --rules module-wiring,mod-file,use-placement,ambiguous-suffix,rustdoc,type-per-file,tests-location,module-examples,port-adaptor-boundary,cfg-std-forbid,lock-callback --format text "${files[@]}"
