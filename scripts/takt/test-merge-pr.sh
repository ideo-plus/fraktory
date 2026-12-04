#!/usr/bin/env bash
# scripts/takt/merge-pr.sh が、PR の状態ごとに期待の Outcome を返し、正しい PR を正しい HEAD でマージすることを確かめる。
#
#   scripts/takt/test-merge-pr.sh [検査する merge-pr.sh]
#
# gh は PATH の先頭に置いたスタブに差し替え、本物の GitHub には触れない。スタブは用意した JSON に
# merge-pr.sh の --jq を jq でかけて返し、呼ばれた引数を記録する。gh pr merge は --auto を拒み
# （今の fraktory と同じ）、--match-head-commit が PR の HEAD と違えば拒む。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "${1:-$repo_root/scripts/takt/merge-pr.sh}" "$work/merge-pr.sh"
chmod +x "$work/merge-pr.sh"
failures=0

mkdir -p "$work/bin"
cat >"$work/bin/gh" <<'STUB'
#!/usr/bin/env bash
set -euo pipefail
d=$GH_STUB_DIR
printf '%s\n' "$*" >>"$d/calls"
filter=
args=()
while (($#)); do
  if [[ $1 == --jq ]]; then filter=$2; shift 2; else args+=("$1"); shift; fi
done
emit() { if [[ -n $filter ]]; then jq -r "$filter"; else cat; fi; }
pr_file() {
  [[ -f $d/pr-$1.json ]] || { printf 'GraphQL: Could not resolve to a PullRequest with the number of %s.\n' "$1" >&2; exit 1; }
  printf '%s' "$d/pr-$1.json"
}
case "${args[0]} ${args[1]}" in
  'pr view')
    number=${args[2]:-}
    if [[ -z $number || $number == --* ]]; then
      branch=$(git branch --show-current)
      [[ -f $d/branch-$branch ]] || { printf 'no pull requests found for branch "%s"\n' "$branch" >&2; exit 1; }
      number=$(cat "$d/branch-$branch")
    fi
    emit <"$(pr_file "$number")"
    ;;
  'pr checks')
    emit <"$d/checks.json"
    if jq -e 'any(.[]; .bucket == "fail")' "$d/checks.json" >/dev/null; then exit 1; fi
    if jq -e 'any(.[]; .bucket == "pending")' "$d/checks.json" >/dev/null; then exit 8; fi
    ;;
  'repo view')
    printf '{"owner":{"login":"ideo-plus"},"name":"fraktory"}' | emit
    ;;
  'api graphql')
    unresolved=$(cat "$d/unresolved")
    jq -n --argjson u "$unresolved" \
      '{data:{repository:{pullRequest:{reviewThreads:{totalCount:($u + 1),nodes:([{isResolved:true}] + [range($u) | {isResolved:false}])}}}}}' | emit
    ;;
  'pr merge')
    file=$(pr_file "${args[2]}")
    if [[ " ${args[*]} " == *' --auto '* ]]; then
      printf 'GraphQL: Pull request Auto merge is not allowed for this repository (enablePullRequestAutoMerge)\n' >&2
      exit 1
    fi
    match=
    for ((i = 0; i < ${#args[@]}; i++)); do
      [[ ${args[i]} == --match-head-commit ]] && match=${args[i + 1]}
    done
    if [[ -n $match && $match != "$(jq -r .headRefOid "$file")" ]]; then
      printf 'GraphQL: Head branch was modified. Review and try the merge again. (mergePullRequest)\n' >&2
      exit 1
    fi
    jq '.state = "MERGED"' "$file" >"$file.new" && mv "$file.new" "$file"
    ;;
  *)
    printf 'gh のスタブが知らない呼び出し: %s\n' "${args[*]}" >&2
    exit 1
    ;;
esac
STUB
chmod +x "$work/bin/gh"

git_quiet() { git -c init.defaultBranch=main "$@" >/dev/null 2>&1; }
git_quiet init "$work/repo"
cd "$work/repo"
git_quiet -c user.email=test@example.com -c user.name=test commit --allow-empty -m main
git_quiet switch -c feature
git_quiet -c user.email=test@example.com -c user.name=test commit --allow-empty -m feature
feature_head=$(git rev-parse HEAD)
other_head=1111111111111111111111111111111111111111
pr24_head=2424242424242424242424242424242424242424

# --auto が拒まれ、HEAD を固定した通常のマージに落ちたときの gh pr merge の呼び出し。
merged() { printf 'pr merge %s --auto --squash --match-head-commit %s|pr merge %s --squash --match-head-commit %s' "$1" "$2" "$1" "$2"; }

# PR #21 の gh pr checks の実際の出力に近い形。最後の「Check unresolved comments」が commit status である。
checks_json() {
  jq -n --arg gate "$1" --arg comments "$2" '[
    {name: "refresh / Refresh review-thread state", bucket: "pass"},
    {name: "Fraktory CI Gate", bucket: $gate},
    {name: "(github.event.action != '\''edited'\'' || github.event.changes.base) && '\''Fraktory CI Gate'\'' || '\''Fraktory CI skipped for text edit'\''", bucket: "skipping"},
    {name: "Run CI", bucket: "skipping"},
    {name: "Run CI / Rust and Quint", bucket: "pass"},
    {name: "CodeRabbit", bucket: "pass"},
    {name: "Check unresolved comments", bucket: $comments}
  ] | map(select(.bucket != "absent"))'
}

# setup <名前> <ブランチ> <Fraktory CI Gate> <Check unresolved comments> <未解決のスレッド数>
# PR #30 は feature ブランチの PR で HEAD は手元の feature と同じ。PR #24 はどのブランチの PR でもない。
setup() {
  stub=$work/$1
  mkdir -p "$stub"
  : >"$stub/calls"
  git_quiet switch "$2"
  printf '30' >"$stub/branch-feature"
  printf '{"number":30,"headRefOid":"%s","state":"OPEN"}' "$feature_head" >"$stub/pr-30.json"
  printf '{"number":24,"headRefOid":"%s","state":"OPEN"}' "$pr24_head" >"$stub/pr-24.json"
  checks_json "$3" "$4" >"$stub/checks.json"
  printf '%s' "$5" >"$stub/unresolved"
}

# expect <期待の Outcome> <期待の gh pr merge の呼び出しを | でつないだもの。呼ばないなら -> <説明> -- <merge-pr.sh の引数...>
expect() {
  local want=$1 want_merge=$2 label=$3 output rc=0 merges
  shift 4
  output=$(PATH="$work/bin:$PATH" GH_STUB_DIR=$stub "$work/merge-pr.sh" "$@" 2>"$stub/stderr") || rc=$?
  merges=$(grep -E '^pr merge ' "$stub/calls" | paste -sd'|' - || true)
  if [[ $rc -eq 0 && $output == "$want" && ${merges:--} == "$want_merge" ]]; then
    printf 'ok  %-8s %s\n' "$want" "$label"
  else
    printf 'NG  %-8s %s (rc=%s, stdout=%s, merge=%s, stderr=%s)\n' "$want" "$label" "$rc" "$output" "${merges:--}" "$(tail -n 1 "$stub/stderr")"
    failures=$((failures + 1))
  fi
}

setup no-arg feature pass pass 0
expect SUCCESS "$(merged 30 "$feature_head")" '番号なし: 今のブランチの PR を手元の HEAD でマージする' --

setup no-arg-dry feature pass pass 0
expect SUCCESS - '番号なし、--dry-run: 確かめるだけでマージしない' -- --dry-run

setup no-arg-head feature pass pass 0
printf '{"number":30,"headRefOid":"%s","state":"OPEN"}' "$other_head" >"$stub/pr-30.json"
expect FAIL - '番号なし: PR の HEAD が手元の HEAD と違えば止まる' --

setup no-arg-no-pr main pass pass 0
expect FAIL - '番号なし: 今のブランチに PR が無ければ FAIL を返す' --

setup number-other-branch main pass pass 0
expect SUCCESS "$(merged 24 "$pr24_head")" '番号あり: ブランチ名が PR と違う作業ツリーでも、PR の HEAD でマージする' -- 24

setup number-dry main pass pass 0
expect SUCCESS - '番号あり、--dry-run: 確かめるだけでマージしない' -- --dry-run 24

setup number-on-other-pr feature pass pass 0
expect SUCCESS "$(merged 24 "$pr24_head")" '番号あり: 今のブランチに別の PR があっても、渡した番号の PR をマージする' -- 24

setup number-missing main pass pass 0
expect FAIL - '番号あり: 無い PR なら FAIL を返す' -- 99

setup comments-failure feature pass fail 0
expect FAIL - 'Check unresolved comments が failure なら止まる' --

setup comments-failure-number main pass fail 0
expect FAIL - '番号あり: Check unresolved comments が failure なら止まる' -- 24

setup comments-pending feature pass pending 0
expect RETRY - 'Check unresolved comments が pending なら待つ' --

setup comments-absent feature pass absent 0
expect RETRY - 'Check unresolved comments がまだ無ければ待つ' --

setup gate-pending feature pending pass 0
expect RETRY - 'Fraktory CI Gate が終わっていなければ待つ' --

setup gate-failure feature fail pass 0
expect FAIL - 'Fraktory CI Gate が通っていなければ止まる' --

setup threads feature pass pass 2
expect FAIL - '未解決のレビュースレッドがあれば止まる' --

setup bad-arg feature pass pass 0
rc=0
PATH="$work/bin:$PATH" GH_STUB_DIR=$stub "$work/merge-pr.sh" 24x >"$stub/stdout" 2>/dev/null || rc=$?
if [[ $rc -eq 2 && ! -s $stub/stdout && ! -s $stub/calls ]]; then
  printf 'ok  %-8s %s\n' usage '数字でない引数は、gh を呼ばずに使い方の誤りで止まる'
else
  printf 'NG  %-8s %s (rc=%s, stdout=%s, calls=%s)\n' usage '数字でない引数は、gh を呼ばずに使い方の誤りで止まる' "$rc" "$(cat "$stub/stdout")" "$(paste -sd'|' "$stub/calls")"
  failures=$((failures + 1))
fi

if ((failures > 0)); then
  printf '%s 件が期待と違いました。\n' "$failures" >&2
  exit 1
fi
printf 'すべて期待どおりでした。\n'
