#!/usr/bin/env bash
# 要求の追跡の検査（scripts/trace-requirements.sh）が、落とすべきものを落とすことを確かめる。
# 要求とタグのあるファイルを一時ディレクトリに写し、ケースごとにタグを外すか足して検査を流す。
# 手を加えない写しが通ること、要求のある種類のタグをすべて外すと落ちること、要求に無いタグ、
# 版の違うタグ、Needs: にない種類のタグ、置き場所の違うタグ、形の崩れたタグを足すと落ちることを見る。
# 落ちた理由も確かめるため、終了コードに加えて、NG の行の集合が期待と完全に一致することを見る。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
script="$repo_root/scripts/trace-requirements.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

# 写しを作り直す。ケースごとに前のケースの変更を残さない。verification/lean の .lake（約8GB）は写さない。
# -L でシンボリックリンクを実体にして写し、ケースの書き込みが写しの外に届かないようにする。
fresh_copy() {
  rm -rf "$work/repo"
  mkdir -p "$work/repo/docs" "$work/repo/verification/lean"
  cp -RL "$repo_root/docs/requirements" "$work/repo/docs/requirements"
  cp -RL "$repo_root/crates" "$repo_root/models" "$work/repo/"
  cp -RL "$repo_root/verification/lean/FraktoryVerification" "$work/repo/verification/lean/"
}

# パターンを含む行をすべて消す。消した行が1つもなければ、ケースの前提が崩れているので止める。
remove_lines() {
  local file=$1 pattern=$2 tmp
  grep -qF -- "$pattern" "$work/repo/$file" || { printf '前提が崩れている: %s に %s がない\n' "$file" "$pattern" >&2; exit 2; }
  tmp=$(mktemp "$work/remove.XXXXXX")
  grep -vF -- "$pattern" "$work/repo/$file" >"$tmp" || true
  mv "$tmp" "$work/repo/$file"
}

# ファイルの末尾に1行足し、その行番号を返す。
append_line() {
  local file=$1 text=$2
  printf '%s\n' "$text" >>"$work/repo/$file"
  wc -l <"$work/repo/$file" | tr -d ' '
}

# 写しを検査し、終了コードと NG の行の集合（最後の件数の行を除く）を期待と照合する。
expect() {
  local want_status=$1 label=$2 output status got want
  shift 2
  set +e
  output=$("$script" "$work/repo" 2>&1)
  status=$?
  set -e
  got=$(printf '%s\n' "$output" | grep '^NG ' | grep -v '^NG 欠陥 ' | LC_ALL=C sort || true)
  if (($# > 0)); then
    want=$(printf 'NG %s\n' "$@" | LC_ALL=C sort)
  else
    want=""
  fi
  if [[ "$status" == "$want_status" && "$got" == "$want" ]]; then
    printf 'OK  %s\n' "$label"
  else
    printf 'NG  %s（終了コード %s、期待 %s）\n期待した NG の行:\n%s\n出力:\n%s\n' \
      "$label" "$status" "$want_status" "${want:-<なし>}" "$output"
    failures=$((failures + 1))
  fi
}

fresh_copy
expect 0 '手を加えない写しは通る'

requirements=docs/requirements/attractor.md
line_of() { grep -nF -- "$2" "$work/repo/$1" | cut -d: -f1; }

fresh_copy
req_line=$(line_of "$requirements" '`req~attractor-timeout-display~1`')
remove_lines crates/fraktory-domain/src/attractor/timeout.rs '[impl->req~attractor-timeout-display~1]'
expect 1 'impl のタグを外すと落ちる' \
  "$requirements:$req_line: req~attractor-timeout-display~1 を覆う impl のタグがない"

fresh_copy
req_line=$(line_of "$requirements" '`req~attractor-timeout-overflow~1`')
remove_lines models/attractor/value_rules.qnt '[qnt->req~attractor-timeout-overflow~1]'
expect 1 'qnt のタグを外すと落ちる' \
  "$requirements:$req_line: req~attractor-timeout-overflow~1 を覆う qnt のタグがない"

fresh_copy
req_line=$(line_of "$requirements" '`req~attractor-node-id~1`')
remove_lines verification/lean/FraktoryVerification/Attractor/NodeId.lean '[lean->req~attractor-node-id~1]'
expect 1 'lean のタグを外すと落ちる' \
  "$requirements:$req_line: req~attractor-node-id~1 を覆う lean のタグがない"

fresh_copy
req_line=$(line_of "$requirements" '`req~attractor-custom-handler-type~1`')
remove_lines crates/fraktory-domain/tests/names/custom_handler_type.rs '[utest->req~attractor-custom-handler-type~1]'
expect 1 'utest のタグを外すと落ちる' \
  "$requirements:$req_line: req~attractor-custom-handler-type~1 を覆う utest のタグがない"

fresh_copy
file=models/attractor/value_rules.qnt
line=$(append_line "$file" '// [qnt->req~attractor-no-such-rule~1]')
expect 1 '要求に無いタグを足すと落ちる' "$file:$line: [qnt->req~attractor-no-such-rule~1] の指す要求がない"

fresh_copy
file=crates/fraktory-domain/src/attractor/shape.rs
line=$(append_line "$file" '// [impl->req~attractor-shape-names~2]')
expect 1 '版の違うタグを足すと落ちる' "$file:$line: [impl->req~attractor-shape-names~2] の版が要求と違う（要求の版は 1）"

fresh_copy
file=verification/lean/FraktoryVerification/Attractor/EdgeWeight.lean
line=$(append_line "$file" '-- [lean->req~attractor-edge-weight-syntax~1]')
expect 1 'Needs: にない種類のタグを足すと落ちる' \
  "$file:$line: [lean->req~attractor-edge-weight-syntax~1] の種類 lean を要求の Needs: が挙げていない"

fresh_copy
file=crates/fraktory-domain/src/attractor/custom_handler_type.rs
line=$(append_line "$file" '// [utest->req~attractor-custom-handler-type~1]')
expect 1 '置き場所の違うタグを足すと落ちる' \
  "$file:$line: [utest->req~attractor-custom-handler-type~1] は tests/ の下の .rs のファイルにしか置けない"

fresh_copy
file=crates/fraktory-domain/tests/node_id.rs
line=$(append_line "$file" '// [utest->req~attractor-node-id]')
expect 1 '形の崩れたタグを足すと落ちる' "$file:$line: タグを読めない: // [utest->req~attractor-node-id]"

if ((failures > 0)); then
  printf '%d 件のケースが期待と違った\n' "$failures" >&2
  exit 1
fi
