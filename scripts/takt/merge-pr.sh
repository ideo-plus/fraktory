#!/usr/bin/env bash
# TAKT の workflow fraktory-merge のマージ工程。今のブランチの PR をマージする。Attractor の tool Node にあたる。
#
#   scripts/takt/merge-pr.sh [--dry-run]
#
# 標準出力には Outcome（SUCCESS、PARTIAL_SUCCESS、RETRY、FAIL）の1語だけを改行なしで書き、理由は標準エラーに書く。
#   SUCCESS          マージした（MERGED を確かめた）
#   PARTIAL_SUCCESS  自動マージを設定したか、マージキューに入れた。マージはまだ終わっていない
#   RETRY            CI がまだ終わっていない
#   FAIL     CI が失敗した、未解決のレビュースレッドがある、HEAD が食い違う、マージを拒否された
# --dry-run はマージの前で止まり、確認の結果だけを返す。
#
# マージはマージキューと自動マージを前提にする。gh pr merge --auto を試し、自動マージが設定されたか、
# キューに入ったかを確かめる。今の fraktory（Free の非公開）では --auto が拒否されるので、そのときは
# --match-head-commit で HEAD を固定した通常のマージに落とす。どちらの経路でも、先に CI と
# 未解決のレビュースレッドを確かめる（自動マージが無効な場では --auto がすぐマージすることがあるため）。
set -euo pipefail

if [[ -z "${HOME:-}" ]]; then
  # TAKT は固定コマンドに HOME を渡さない。gh は HOME の下の認証情報を使う。
  HOME=$(eval printf '%s' "~$(id -un)")
  export HOME
fi

required_check="Fraktory CI Gate"
dry_run=false
if [[ "${1:-}" == --dry-run ]]; then
  dry_run=true
fi

finish() {
  printf 'merge: %s\n' "$2" >&2
  printf '%s' "$1"
  exit 0
}

pr=$(gh pr view --json number,headRefOid,state --jq '"\(.number) \(.headRefOid) \(.state)"')
read -r number head state <<<"$pr"
local_head=$(git rev-parse HEAD)
if [[ "$state" != OPEN ]]; then
  finish FAIL "PR #$number は $state で、マージできない"
fi
if [[ "$head" != "$local_head" ]]; then
  finish FAIL "PR #$number の HEAD（$head）が手元の HEAD（$local_head）と食い違う"
fi

checks=$(gh pr checks "$number" --json name,bucket --jq '.[] | "\(.bucket)\t\(.name)"' || true)
if [[ -z "$checks" ]]; then
  finish RETRY "PR #$number の CI がまだ始まっていない"
fi
if grep -qE '^(fail|cancel)	' <<<"$checks"; then
  finish FAIL "PR #$number の CI が失敗した: $(grep -E '^(fail|cancel)	' <<<"$checks" | cut -f2 | paste -sd, -)"
fi
if grep -qE '^pending	' <<<"$checks"; then
  finish RETRY "PR #$number の CI がまだ終わっていない"
fi
if ! grep -qxF "pass	$required_check" <<<"$checks"; then
  finish FAIL "PR #$number に必須のチェック「$required_check」の成功がない"
fi

repo=$(gh repo view --json owner,name --jq '"\(.owner.login) \(.name)"')
read -r owner name <<<"$repo"
# 未解決のレビュースレッドを数える。100 件を超える PR は想定しない（超えたら止める）。
threads=$(gh api graphql -F owner="$owner" -F name="$name" -F number="$number" -f query='
  query($owner: String!, $name: String!, $number: Int!) {
    repository(owner: $owner, name: $name) {
      pullRequest(number: $number) {
        reviewThreads(first: 100) { totalCount nodes { isResolved } }
      }
    }
  }' --jq '.data.repository.pullRequest.reviewThreads | "\(.totalCount) \([.nodes[] | select(.isResolved | not)] | length)"')
read -r total unresolved <<<"$threads"
if ((total > 100)); then
  finish FAIL "PR #$number のレビュースレッドが $total 件あり、すべてを確かめられない"
fi
if ((unresolved > 0)); then
  finish FAIL "PR #$number に未解決のレビュースレッドが $unresolved 件ある"
fi

if [[ "$dry_run" == true ]]; then
  finish SUCCESS "PR #$number は CI が通り、未解決のレビュースレッドがない。--dry-run のためマージしない（HEAD $head）"
fi

if auto_error=$(gh pr merge "$number" --auto --squash --match-head-commit "$head" 2>&1); then
  after=$(gh api graphql -F owner="$owner" -F name="$name" -F number="$number" -f query='
    query($owner: String!, $name: String!, $number: Int!) {
      repository(owner: $owner, name: $name) {
        pullRequest(number: $number) { state isInMergeQueue autoMergeRequest { enabledAt } }
      }
    }' --jq '.data.repository.pullRequest | "\(.state) \(.isInMergeQueue) \(.autoMergeRequest != null)"')
  read -r after_state in_queue auto_enabled <<<"$after"
  if [[ "$after_state" == MERGED ]]; then
    finish SUCCESS "PR #$number をマージした（--auto、HEAD $head）"
  fi
  if [[ "$in_queue" == true ]]; then
    finish PARTIAL_SUCCESS "PR #$number をマージキューに入れた（HEAD $head）"
  fi
  if [[ "$auto_enabled" == true ]]; then
    finish PARTIAL_SUCCESS "PR #$number に自動マージを設定した（HEAD $head）"
  fi
  finish FAIL "gh pr merge --auto は成功したが、マージも自動マージもキューも確かめられない（$after）"
fi
printf 'merge: --auto は使えない: %s\n' "$(head -n 1 <<<"$auto_error")" >&2

if ! merge_error=$(gh pr merge "$number" --squash --match-head-commit "$head" 2>&1); then
  finish FAIL "PR #$number のマージを拒否された: $(head -n 1 <<<"$merge_error")"
fi
if [[ "$(gh pr view "$number" --json state --jq .state)" != MERGED ]]; then
  finish FAIL "PR #$number のマージを実行したが、MERGED になっていない"
fi
finish SUCCESS "PR #$number を HEAD $head に固定してマージした"
