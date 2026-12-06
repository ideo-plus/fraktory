#!/usr/bin/env bash
# docs/requirements/attractor.sections.tsv の節の一覧が、固定した版の attractor-spec.md と一致することを確かめる。
# 一覧の頭の commit と sha256 の行で版を固定し、その版を取ってきて、ハッシュと、節の番号と見出しの並びを照合する。
# --print を付けると、照合せずに、固定した版の節の番号と見出しを TSV で書き出す（一覧を作り直すとき）。
# 一覧の場所を引数で渡すと、その一覧を照合する（scripts/test-trace-requirements.sh が使う）。
# 規則は docs/requirements/README.md にある。食い違いがあれば終了コード 1、取ってこられなければ 2 で終わる。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
print=false
if [[ "${1:-}" == --print ]]; then
  print=true
  shift
fi
sections=${1:-"$repo_root/docs/requirements/attractor.sections.tsv"}
header() { sed -n "s/^# $1: //p" "$sections"; }
commit=$(header commit)
sha256=$(header sha256)
if [[ -z "$commit" || -z "$sha256" ]]; then
  printf '%s に commit と sha256 の行がない\n' "$sections" >&2
  exit 2
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
spec="$work/attractor-spec.md"
curl -sSfL --retry 3 -o "$spec" "https://raw.githubusercontent.com/strongdm/attractor/$commit/attractor-spec.md" || exit 2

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

status=0
actual=$(shasum -a 256 "$spec" | cut -d' ' -f1)
if [[ "$actual" != "$sha256" ]]; then
  printf 'NG %s の sha256 が一覧と違う（一覧 %s、取ってきた版 %s）\n' "$commit" "$sha256" "$actual"
  status=1
fi
if ! diff <(extract "$spec") <(grep -v '^#' "$sections" | cut -f1,2) >"$work/diff"; then
  printf 'NG 節の番号と見出しが固定した版と違う（< 固定した版、> 一覧）\n'
  cat "$work/diff"
  status=1
fi
if ((status == 0)); then
  printf 'OK 節の一覧は %s の attractor-spec.md と一致する\n' "$commit"
fi
exit "$status"
