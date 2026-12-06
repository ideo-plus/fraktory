#!/usr/bin/env bash
# 要求の追跡の検査（scripts/trace-requirements.sh）が、落とすべきものを落とすことを確かめる。
# 要求とタグのあるファイルを一時ディレクトリに写し、ケースごとにタグを外すか足して検査を流す。
# 手を加えない写しが通ること、要求のある種類のタグをすべて外すと落ちること、要求に無いタグ、
# 版の違うタグ、Needs: にない種類のタグ、置き場所の違うタグ、形の崩れたタグを足すと落ちることを見る。
# draft の要求は、覆われていなくても落ちず、指すタグを足すと落ち、draft を外すと今どおり落ちることを見る。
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

# 仮の要求を使うケース。実際の draft の要求は実装が入ると draft でなくなるので、写しに仮の要求を足して使う。
# 引数は、要求の文、EARS の型、出典の行、Status: の行。行を空にすると、その行のない要求になる。
probe_statement='負の対照のための仮の要求は、検査で数えられなければならない。'
append_probe() {
  local statement=$1 ears=$2 source=$3 status=$4
  {
    printf '\n### 負の対照のための仮の要求\n\n`req~attractor-probe~1`\n\n%s\n\n' "$statement"
    [[ -n "$source" ]] && printf -- '- %s\n' "$source"
    [[ -n "$ears" ]] && printf -- '- EARS の型: %s\n' "$ears"
    printf '\n'
    [[ -n "$status" ]] && printf '%s\n' "$status"
    printf 'Needs: impl, utest\n'
  } >>"$work/repo/$requirements"
}
probe_line() { line_of "$requirements" '`req~attractor-probe~1`'; }
probe=req~attractor-probe~1

fresh_copy
append_probe "$probe_statement" 常時 '出典: §2.1' 'Status: draft'
expect 0 '覆われていない draft の要求では落ちない'

fresh_copy
append_probe "$probe_statement" 常時 '出典: §2.1' 'Status: draft'
file=crates/fraktory-domain/src/attractor/node_id.rs
line=$(append_line "$file" "// [impl->$probe]")
expect 1 'draft の要求を指すタグを足すと落ちる' \
  "$file:$line: [impl->$probe] の指す要求は draft（draft を外してからタグを付ける）"

fresh_copy
append_probe "$probe_statement" 常時 '出典: §2.1' ''
expect 1 'draft を外した覆われていない要求は落ちる' \
  "$requirements:$(probe_line): $probe を覆う impl のタグがない" \
  "$requirements:$(probe_line): $probe を覆う utest のタグがない"

# EARS の文の形
fresh_copy
append_probe '仮の要求は、数えられなければならない。仮の要求は、読まれなければならない。' 常時 '出典: §2.1' 'Status: draft'
expect 1 '要求の文が2文だと落ちる' "$requirements:$(probe_line): $probe の文が1文でない（「。」が 2 個ある）"

fresh_copy
append_probe '仮の要求は、数えられる。' 常時 '出典: §2.1' 'Status: draft'
expect 1 '「なければならない。」で終わらない文は落ちる' \
  "$requirements:$(probe_line): $probe の文が「なければならない。」で終わらない"

fresh_copy
append_probe '仮の要求は、検査（負の対照）で数えられなければならない。' 常時 '出典: §2.1' 'Status: draft'
expect 1 '文に括弧の補足があると落ちる' "$requirements:$(probe_line): $probe の文に括弧の補足がある"

fresh_copy
append_probe "$probe_statement" 事象 '出典: §2.1' 'Status: draft'
expect 1 '書き出しが EARS の型と合わない文は落ちる' \
  "$requirements:$(probe_line): $probe の文の書き出しが EARS の型（事象）と合わない"

fresh_copy
append_probe 'キーが `outcome`、`preferred_label` のどれでもないとき、Fraktory は、空の文字列を返さなければならない。' \
  事象 '出典: §2.1' 'Status: draft'
expect 0 '書き出しに読点を含む事象の文は通る'

fresh_copy
append_probe "$probe_statement" '' '出典: §2.1' 'Status: draft'
expect 1 'EARS の型の行のない要求は落ちる' "$requirements:$(probe_line): $probe に EARS の型の行がない"

# 出典の節の実在と、仕様の節の被覆
fresh_copy
append_probe "$probe_statement" 常時 '出典: §2.99、付録 Z' 'Status: draft'
src_line=$(line_of "$requirements" '- 出典: §2.99、付録 Z')
expect 1 '仕様にない節を出典にすると落ちる' \
  "$requirements:$src_line: 出典の §2.99 が仕様の節の一覧にない" \
  "$requirements:$src_line: 出典の 付録 Z が仕様の節の一覧にない"

fresh_copy
append_probe "$probe_statement" 常時 '' 'Status: draft'
expect 1 '出典の行のない要求は落ちる' "$requirements:$(probe_line): $probe に出典の行がない"

fresh_copy
sections=docs/requirements/attractor.sections.tsv
sed -i.bak 's/^§2\.13	\(.*\)	対象外	.*$/§2.13	\1	要求	/' "$work/repo/$sections" && rm "$work/repo/$sections.bak"
expect 1 '要求で扱う節を出典にした要求がないと落ちる' \
  "$sections:$(line_of "$sections" '§2.13	'): §2.13 を出典にした要求がない（扱いは 要求）"

fresh_copy
sed -i.bak 's/^\(§2\.13	.*	対象外\)	.*$/\1	/' "$work/repo/$sections" && rm "$work/repo/$sections.bak"
expect 1 '理由のない対象外の節は落ちる' \
  "$sections:$(line_of "$sections" '§2.13	'): 節の一覧の行を読めない（対象外と未着手には理由が要る）: §2.13	Minimal Examples	対象外	"

fresh_copy
sed -i.bak 's/^\(§2\.13	.*	\)対象外	.*$/\1未着手	後で書く/' "$work/repo/$sections" && rm "$work/repo/$sections.bak"
expect 1 '未着手の節が残ると落ちる' \
  "$sections:$(line_of "$sections" '§2.13	'): §2.13 が未着手のまま（要求を書くか、理由を付けて対象外にする）"

# utest のタグの置き場所
fresh_copy
file=crates/fraktory-domain/tests/node_id.rs
line=$(append_line "$file" '// [utest->req~attractor-node-id~1]')
append_line "$file" 'fn not_a_test() {}' >/dev/null
expect 1 'テストでない関数の utest のタグは落ちる' \
  "$file:$line: [utest->req~attractor-node-id~1] が走るテストの関数か MBT の driver の分岐の直前にない"

fresh_copy
line=$(append_line "$file" '// [utest->req~attractor-node-id~1]')
printf '#[test]\n#[ignore = "負の対照"]\nfn ignored() {}\n' >>"$work/repo/$file"
expect 1 '#[ignore] のテストの utest のタグは落ちる' \
  "$file:$line: [utest->req~attractor-node-id~1] が走るテストの関数か MBT の driver の分岐の直前にない"

fresh_copy
file=crates/fraktory-domain/tests/names/not_a_module.rs
printf '// [utest->req~attractor-node-id~1]\n#[test]\nfn never_compiled() {}\n' >"$work/repo/$file"
expect 1 'テストのターゲットから読まれないファイルの utest のタグは落ちる' \
  "$file:1: [utest->req~attractor-node-id~1] のファイルはテストのターゲットから読まれない"

# 節の一覧と取り込んだ版の照合（attractor-spec-sections.sh）。見出しを変えた一覧と、中身を変えた仕様のファイルで落ちる。
expect_sections() {
  local label=$1 want=$2 output status
  set +e
  output=$("$repo_root/scripts/attractor-spec-sections.sh" "$work/sections.tsv" "$work/spec.md" 2>&1)
  status=$?
  set -e
  if [[ "$status" == 1 && "$output" == *"$want"* ]]; then
    printf 'OK  %s\n' "$label"
  else
    printf 'NG  %s（終了コード %s、期待 1）\n出力:\n%s\n' "$label" "$status" "$output"
    failures=$((failures + 1))
  fi
}

cp "$repo_root/third_party/attractor/attractor-spec.md" "$work/spec.md"
sed 's/^\(§2\.13	\)Minimal Examples/\1Examples/' "$repo_root/$sections" >"$work/sections.tsv"
expect_sections '節の一覧の見出しを取り込んだ版と変えると落ちる' 'NG 節の番号と見出しが取り込んだ版と違う'

cp "$repo_root/$sections" "$work/sections.tsv"
printf '\n' >>"$work/spec.md"
expect_sections '取り込んだ仕様のファイルを変えると落ちる' 'の sha256 が一覧と違う'

if ((failures > 0)); then
  printf '%d 件のケースが期待と違った\n' "$failures" >&2
  exit 1
fi
