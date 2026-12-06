#!/usr/bin/env bash
# docs/requirements/attractor.sections.tsv の節の一覧が、third_party/attractor に取り込んだ版の attractor-spec.md と
# 一致することを確かめる。一覧の頭の sha256 の行と取り込んだファイルのハッシュを照合し、節の番号と見出しの並びを照合する。
#
#   scripts/attractor-spec-sections.sh [--print] [<一覧> [<仕様のファイル>]]
#
# --print を付けると、照合せずに、取り込んだ版の節の番号と見出しを TSV で書き出す（一覧を作り直すとき）。
# 一覧と仕様のファイルの場所を引数で渡すと、それを照合する（scripts/test-trace-requirements.sh が使う）。
# 規則は docs/requirements/README.md にある。食い違いがあれば終了コード 1、読めなければ 2 で終わる。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
print=false
if [[ "${1:-}" == --print ]]; then
  print=true
  shift
fi
sections=${1:-"$repo_root/docs/requirements/attractor.sections.tsv"}
spec=${2:-"$repo_root/third_party/attractor/attractor-spec.md"}
if [[ ! -f "$spec" ]]; then
  printf '%s がない\n' "$spec" >&2
  exit 2
fi

# 番号のある見出し（## N. と ### N.M）と付録（## Appendix X:）だけを節にする。コードの囲みの中は読まない。
extract() {
  awk '
    /^```/ { fenced = !fenced; next }
    fenced { next }
    match($0, /^## [0-9]+\. /) { title = substr($0, RLENGTH + 1); split($2, n, "."); print "§" n[1] "\t" title; next }
    match($0, /^### [0-9]+\.[0-9]+ /) { title = substr($0, RLENGTH + 1); print "§" $2 "\t" title; next }
    match($0, /^## Appendix [A-Z]: /) { title = substr($0, RLENGTH + 1); print "付録 " substr($3, 1, 1) "\t" title; next }
  ' "$1"
}

if "$print"; then
  extract "$spec"
  exit 0
fi

sha256=$(sed -n 's/^# sha256: //p' "$sections")
if [[ -z "$sha256" ]]; then
  printf '%s に sha256 の行がない\n' "$sections" >&2
  exit 2
fi
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
status=0
actual=$(shasum -a 256 "$spec" | cut -d' ' -f1)
if [[ "$actual" != "$sha256" ]]; then
  printf 'NG %s の sha256 が一覧と違う（一覧 %s、ファイル %s）\n' "$spec" "$sha256" "$actual"
  status=1
fi
if ! diff <(extract "$spec") <(grep -v '^#' "$sections" | cut -f1,2) >"$work/diff"; then
  printf 'NG 節の番号と見出しが取り込んだ版と違う（< 取り込んだ版、> 一覧）\n'
  cat "$work/diff"
  status=1
fi
if ((status == 0)); then
  printf 'OK 節の一覧は取り込んだ版の attractor-spec.md と一致する\n'
fi
exit "$status"
