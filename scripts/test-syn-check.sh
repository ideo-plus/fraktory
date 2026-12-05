#!/usr/bin/env bash
# crates を一時ディレクトリに写し、規則に反する再エクスポートを1つずつ足して scripts/syn-check.sh を流す。
# 手を加えない写しが通ること、親子関係のない pub use と prelude の再エクスポートが落ちることを確かめる。
# 落ちた理由も確かめるため、終了コードに加えて、違反の (規則, パス, 行) の組が期待と完全に一致し、
# パースの失敗が0件であることを見る。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
script="$repo_root/scripts/syn-check.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0
domain=crates/fraktory-domain

# 写しを作り直し、その中に移る。ケースごとに前のケースの変更を残さない。
fresh_copy() {
  cd "$work"
  rm -rf "$work/repo"
  mkdir -p "$work/repo"
  cp -R "$repo_root/crates" "$work/repo/crates"
  cd "$work/repo"
}

# ファイルの末尾に1行足し、その行番号を返す。
append_line() {
  local file=$1 text=$2
  printf '%s\n' "$text" >>"$file"
  wc -l <"$file" | tr -d ' '
}

# ファイルの指定した行の後ろに1行足し、その行番号を返す。
insert_after() {
  local file=$1 after=$2 text=$3 tmp
  tmp=$(mktemp "$work/insert.XXXXXX")
  awk -v after="$after" -v text="$text" '{ print } NR == after { print text }' "$file" >"$tmp"
  mv "$tmp" "$file"
  printf '%s\n' "$((after + 1))"
}

# scripts/syn-check.sh を crates に当て、終了コードと違反の組（規則 パス:行）を期待と照合する。
# 期待の違反は「規則 パス:行」を1行ずつ並べる。違反なしを期待するときは何も渡さない。
expect() {
  local want_status=$1 label=$2 output status got want summary
  shift 2
  set +e
  output=$("$script" crates 2>&1)
  status=$?
  set -e
  got=$(printf '%s\n' "$output" |
    sed -nE 's/^([^:]+):([0-9]+):[0-9]+: ([a-z-]+): .*/\3 \1:\2/p' | LC_ALL=C sort)
  if (($# > 0)); then
    want=$(printf '%s\n' "$@" | LC_ALL=C sort)
  else
    want=""
  fi
  summary=$(printf '%s\n' "$output" | tail -n 1)
  if [[ "$status" == "$want_status" && "$got" == "$want" && "$summary" == *" 0 parse failures,"* ]]; then
    printf 'OK  %s\n' "$label"
  else
    printf 'NG  %s\n' "$label"
    printf '    終了コード: 期待 %s、実際 %s\n' "$want_status" "$status"
    printf '    期待の違反:\n%s\n' "$(printf '%s\n' "$want" | sed 's/^/      /')"
    printf '    実際の違反:\n%s\n' "$(printf '%s\n' "$got" | sed 's/^/      /')"
    printf '    出力の末尾: %s\n' "$summary"
    failures=$((failures + 1))
  fi
}

fresh_copy
expect 0 '手を加えない crates は通る（直属の親が末端の子を配線する pub use だけがある）'

fresh_copy
line=$(append_line "$domain/src/attractor.rs" 'pub use alloc::string::String;')
expect 1 '親子関係のない外部のパスの pub use は落ちる' \
  "module-wiring $domain/src/attractor.rs:$line"

fresh_copy
line=$(append_line "$domain/src/lib.rs" 'pub use attractor::NodeId;')
expect 1 '子を持つモジュールを経由した孫の再エクスポートは落ちる' \
  "module-wiring $domain/src/lib.rs:$line"

fresh_copy
line=$(insert_after "$domain/src/attractor/timeout.rs" 1 'pub use super::node_id::NodeId;')
expect 1 '末端のモジュールから super を経由する pub use は落ちる' \
  "module-wiring $domain/src/attractor/timeout.rs:$line"

fresh_copy
line=$(append_line "$domain/src/lib.rs" 'pub mod prelude;')
printf '%s\n' 'pub use crate::attractor::NodeId;' >"$domain/src/prelude.rs"
expect 1 'prelude の再エクスポートは落ちる（例外として許さない）' \
  "module-wiring $domain/src/lib.rs:$line" \
  "module-wiring $domain/src/prelude.rs:1"

fresh_copy
append_line "$domain/src/lib.rs" 'mod target;' >/dev/null
printf '%s\n' 'mod value;' '' 'pub use value::Value;' >"$domain/src/target.rs"
mkdir "$domain/src/target"
printf '%s\n' 'pub use alloc::string::String;' '' 'pub struct Value;' >"$domain/src/target/value.rs"
expect 1 'target という名前のディレクトリの中のモジュールも検査する' \
  "module-wiring $domain/src/target/value.rs:1"

fresh_copy
set +e
"$script" crates missing-directory >/dev/null 2>&1
status=$?
set -e
if ((status != 0)); then
  printf 'OK  %s\n' 'ないパスを渡すと、ほかのパスに .rs があっても落ちる'
else
  printf 'NG  %s\n' 'ないパスを渡すと、ほかのパスに .rs があっても落ちる'
  printf '    終了コード: 期待 0 以外、実際 %s\n' "$status"
  failures=$((failures + 1))
fi

if ((failures > 0)); then
  printf '%d 件のケースが期待と違った\n' "$failures"
  exit 1
fi
