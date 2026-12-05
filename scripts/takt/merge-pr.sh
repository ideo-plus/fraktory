#!/usr/bin/env bash
# TAKT の workflow fraktory-merge のマージ工程。PR をマージする。Attractor の tool Node にあたる。
#
#   scripts/takt/merge-pr.sh [--dry-run] [<PR 番号>]
#
# PR 番号を渡さなければ、今のブランチの PR を、その HEAD が手元の HEAD と一致するときだけマージする（TAKT はこちら）。
# PR 番号を渡すと、ブランチ名や手元の HEAD に関係なくその PR を読み、読んだ PR の HEAD に固定してマージする。
#
# 標準出力には Outcome（SUCCESS、PARTIAL_SUCCESS、RETRY、FAIL）の1語だけを改行なしで書き、理由は標準エラーに書く。
#   SUCCESS          マージした（MERGED を確かめた）
#   PARTIAL_SUCCESS  自動マージを設定したか、マージキューに入れた。マージはまだ終わっていない
#   RETRY            必須のチェックがまだ終わっていないか、まだ無い。再評価が期限までに終わらないか、
#                    取り消された。再評価の実行が作られた後にコメントやレビューが付いた
#   FAIL             PR を読めない、必須のチェックが通っていない、未解決のレビュースレッドがある、
#                    再評価を起こせないか、再評価で未返信のコメントが見つかった、HEAD が食い違う、
#                    マージを拒否された
# --dry-run は再評価までを行ってマージの前で止まり、確認の結果だけを返す。引数の誤りは Outcome を書かずに
# 終了コード 2 で止まる。
#
# Check unresolved comments は次に review-thread-resolution が走るまで前の結果のまま残るので、success でも
# その後に付いたコメントを見ていないことがある。そこでマージの直前に review-thread-resolution.yml を
# workflow_dispatch（pr_number と wait_for_other_checks=false）で起こし、その実行の結論で判定する。
# 同じ context には別の実行も書き込むので、status ではなく、起こした実行の結論を見る。
# 実行は dispatch の後に作られるので、評価はその作成時刻より後になる。作成時刻より後に付いた（編集された）
# コメントやレビューがあれば RETRY にする。次の回は新しい実行を起こし、その作成時刻はそのコメントより後に
# なるので、再評価を起こさないコメント（GITHUB_TOKEN で投稿したものなど）があっても RETRY は終わる。
# dispatch には gh の認証に actions の書き込み権限が要る。
#
# マージはマージキューと自動マージを前提にする。gh pr merge --auto を試し、自動マージが設定されたか、
# キューに入ったかを確かめる。今の fraktory（Free の非公開）では --auto が拒否されるので、そのときは
# --match-head-commit で HEAD を固定した通常のマージに落とす。どちらの経路でも、先に必須のチェックと
# 未解決のレビュースレッドを確かめる（自動マージが無効な場では --auto がすぐマージすることがあるため）。
set -euo pipefail

if [[ -z "${HOME:-}" ]]; then
  # TAKT は固定コマンドに HOME を渡さない。gh は HOME の下の認証情報を使う。
  HOME=$(eval printf '%s' "~$(id -un)")
  export HOME
fi

# Check unresolved comments は review-thread-resolution の workflow が載せる commit status で、
# 未返信のレビューコメントがあると failure になる。fraktory にはブランチ保護が無いので、ここで止める。
required_checks=("Fraktory CI Gate" "Check unresolved comments")
dry_run=false
number=
for arg in "$@"; do
  case "$arg" in
    --dry-run) dry_run=true ;;
    '' | *[!0-9]*)
      printf 'usage: %s [--dry-run] [<PR 番号>]\n' "$0" >&2
      exit 2
      ;;
    *)
      if [[ -n "$number" ]]; then
        printf 'usage: %s [--dry-run] [<PR 番号>]\n' "$0" >&2
        exit 2
      fi
      number=$arg
      ;;
  esac
done

finish() {
  printf 'merge: %s\n' "$2" >&2
  printf '%s' "$1"
  exit 0
}

# 番号が空なら gh は今のブランチの PR を探す。
if ! pr=$(gh pr view ${number:+"$number"} --json number,headRefOid,state --jq '"\(.number) \(.headRefOid) \(.state)"'); then
  finish FAIL "PR ${number:+#$number }を読めない"
fi
given_number=$number
read -r number head state <<<"$pr"
if [[ "$state" != OPEN ]]; then
  finish FAIL "PR #$number は $state で、マージできない"
fi
if [[ -z "$given_number" ]]; then
  local_head=$(git rev-parse HEAD)
  if [[ "$head" != "$local_head" ]]; then
    finish FAIL "PR #$number の HEAD（$head）が手元の HEAD（$local_head）と食い違う"
  fi
fi

# 判定に使うのは必須のチェックだけにする。ほかのチェック（取り消された古い実行など）では止めない。
# gh pr checks は check run と commit status のどちらも、名前（status は context）ごとの最新を返す。
# 未解決のレビュースレッドは、チェックの結果ではなく下で直接数える。
# gh pr checks は終わっていないチェックや失敗したチェックがあると 0 以外で終わるので、終了コードは見ない。
checks=$(gh pr checks "$number" --json name,bucket --jq '.[] | "\(.bucket) \(.name)"' || true)
for required_check in "${required_checks[@]}"; do
  buckets=$(awk -v name="$required_check" '{ bucket = $1; sub(/^[^ ]+ /, "") } $0 == name { print bucket }' <<<"$checks")
  if [[ -z "$buckets" ]] || grep -qx pending <<<"$buckets"; then
    finish RETRY "PR #$number の必須のチェック「$required_check」がまだ終わっていない"
  fi
  if grep -qvx pass <<<"$buckets"; then
    finish FAIL "PR #$number の必須のチェック「$required_check」が通っていない（$(paste -sd, - <<<"$buckets")）"
  fi
done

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

# 再評価の実行を待つ間隔と期限（秒）。期限は merge 工程の timeout（300 秒）より短くする。
reeval_poll_seconds=${MERGE_PR_REEVAL_POLL_SECONDS:-5}
reeval_timeout_seconds=${MERGE_PR_REEVAL_TIMEOUT_SECONDS:-240}
if ! dispatch_output=$(gh workflow run review-thread-resolution.yml --ref main \
  -f pr_number="$number" -f wait_for_other_checks=false 2>&1); then
  finish FAIL "PR #$number の再評価（review-thread-resolution.yml）を起こせない: $(head -n 1 <<<"$dispatch_output")"
fi
run_id=$(grep -oE '/actions/runs/[0-9]+' <<<"$dispatch_output" | head -n 1 | sed 's#.*/##' || true)
if [[ -z "$run_id" ]]; then
  finish FAIL "PR #$number の再評価の実行を特定できない（gh workflow run の出力: $(head -n 1 <<<"$dispatch_output")）"
fi
reeval_started=$SECONDS
while :; do
  # gh のエラーは標準エラーにそのまま出す。標準出力だけを読むので、警告が混じっても解析は崩れない。
  if ! run=$(gh run view "$run_id" --json status,conclusion,createdAt,url \
    --jq '"\(.status) \(.createdAt) \(.url) \(.conclusion)"'); then
    finish FAIL "PR #$number の再評価の実行 $run_id を読めない"
  fi
  read -r run_status run_created run_url run_conclusion <<<"$run"
  [[ "$run_status" == completed ]] && break
  if ((SECONDS - reeval_started >= reeval_timeout_seconds)); then
    finish RETRY "PR #$number の再評価 $run_url が ${reeval_timeout_seconds} 秒で終わらない"
  fi
  sleep "$reeval_poll_seconds"
done
case "$run_conclusion" in
  success) ;;
  failure) finish FAIL "PR #$number の再評価が failure で終わった。未返信のコメントがあるか、実行が失敗した（$run_url）" ;;
  *) finish RETRY "PR #$number の再評価 $run_url が $run_conclusion で終わった" ;;
esac
if [[ ! "$run_created" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$ ]]; then
  finish FAIL "PR #$number の再評価 $run_url の作成時刻（$run_created）を読めない"
fi
# 再評価の実行が作られた後に付いた（編集された）ものを数える。--paginate と --jq はページごとに数を出すので足す。
# comments の since は更新時刻で絞るので編集も拾う。REST のレビューには更新時刻が無いので、レビューは
# GraphQL の updatedAt で比べ、要約の編集も拾う（共有の判定もレビューを updatedAt で比べる）。
after_reeval=0
for query in \
  "issues/$number/comments?since=$run_created" \
  "pulls/$number/comments?since=$run_created"; do
  if ! counts=$(gh api "repos/$owner/$name/$query" --paginate --jq length); then
    finish FAIL "PR #$number の再評価の後のコメントを読めない（${query%%\?*}）"
  fi
  after_reeval=$((after_reeval + $(awk '{ total += $1 } END { print total + 0 }' <<<"$counts")))
done
if ! counts=$(gh api graphql --paginate -F owner="$owner" -F name="$name" -F number="$number" -f query='
  query($owner: String!, $name: String!, $number: Int!, $endCursor: String) {
    repository(owner: $owner, name: $name) {
      pullRequest(number: $number) {
        reviews(first: 100, after: $endCursor) {
          nodes { submittedAt updatedAt }
          pageInfo { hasNextPage endCursor }
        }
      }
    }
  }' --jq '[.data.repository.pullRequest.reviews.nodes[] | select(.submittedAt != null and .updatedAt >= "'"$run_created"'")] | length'); then
  finish FAIL "PR #$number の再評価の後のレビューを読めない"
fi
after_reeval=$((after_reeval + $(awk '{ total += $1 } END { print total + 0 }' <<<"$counts")))
if ((after_reeval > 0)); then
  finish RETRY "PR #$number に再評価 $run_url の後のコメントやレビューが $after_reeval 件ある。次の回で再評価する"
fi

if [[ "$dry_run" == true ]]; then
  finish SUCCESS "PR #$number は必須のチェックが通り、未解決のレビュースレッドがなく、再評価 $run_url も通った。--dry-run のためマージしない（HEAD $head）"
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
