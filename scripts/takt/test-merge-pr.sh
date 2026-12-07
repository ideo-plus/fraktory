#!/usr/bin/env bash
# scripts/takt/merge-pr.sh が、PR の状態ごとに期待の Outcome を返し、正しい PR を正しい HEAD でマージすることを確かめる。
#
#   scripts/takt/test-merge-pr.sh [検査する merge-pr.sh]
#
# gh は PATH の先頭に置いたスタブに差し替え、本物の GitHub には触れない。スタブは用意した JSON に
# merge-pr.sh の --jq を jq でかけて返し、呼ばれた引数を記録する。gh pr merge は --auto を拒み
# （マージキューも自動マージも無いリポジトリと同じ）、--match-head-commit が PR の HEAD と違えば拒む。
# merge-queue のファイルを置くと、base にマージキューがあるものとして、gh 2.106.0 と同じく gh pr merge は
# --auto の有無に関係なく自動マージを頼み、GitHub は CLEAN の PR をキューに入れ、そうでない PR には自動マージを付ける。
# gh workflow run は呼ばれるたびに次の実行（101、102、…）を作ったものとして、その URL を出す。
# gh run view はその実行の JSON を返す。run-<id>.missing に残る回数だけ、作った直後の実行を GitHub がまだ返さない
# ときと同じく 404 を返す。REST のコメントは PR ごとの JSON を返し、since があれば
# updated_at で絞る（GitHub の issues/pulls の comments と同じ）。GraphQL はレビュースレッドと、
# -F number= の PR のレビュー（submittedAt と updatedAt）とキューの状態を1つの応答で返し、merge-pr.sh の --jq が要る方を
# 取る。enqueuePullRequest は expectedHeadOid が PR の HEAD と違えば拒み、enqueue-reject に書いた理由でも拒む。
# キューに入れた呼び出しは calls に「enqueue <PR の ID> <HEAD>」と記録する。
set -euo pipefail
# 手元の GH_REPO があると、gh がリポジトリを決める経路が変わる。テストの中で渡すときだけ渡す。
unset GH_REPO

repo_root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# merge-pr.sh は置き場所からワークスペースを探して xtask を動かす入口なので、写さずにその場所のまま bash で動かす
# （git show で取り出した移行前の merge-pr.sh のように、実行の権限がなくても動かせる）。
merge_pr=${1:-$repo_root/scripts/takt/merge-pr.sh}
merge_pr=$(cd "$(dirname "$merge_pr")" && pwd)/$(basename "$merge_pr")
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
    # 本物の gh と同じく、引数のない gh repo view は GH_REPO を見ず、作業ツリーの remote から決める。
    url=$(git remote get-url origin 2>/dev/null || true)
    [[ -n $url ]] || { printf 'no git remotes found\n' >&2; exit 1; }
    path=${url%.git}
    path=${path#*github.com[:/]}
    jq -n --arg owner "${path%%/*}" --arg name "${path#*/}" '{owner: {login: $owner}, name: $name}' | emit
    ;;
  'workflow run')
    if [[ -f $d/dispatch-fail ]]; then
      printf 'HTTP 403: Resource not accessible by integration (https://api.github.com/repos/ideo-plus/fraktory/actions/workflows/review-thread-resolution.yml/dispatches)\n' >&2
      exit 1
    fi
    count=$(($(cat "$d/dispatch-count" 2>/dev/null || printf 0) + 1))
    printf '%s' "$count" >"$d/dispatch-count"
    if [[ ! -f $d/dispatch-no-url ]]; then
      printf 'https://github.com/ideo-plus/fraktory/actions/runs/%s\n' "$((100 + count))"
    fi
    ;;
  'run view')
    id=${args[2]:-}
    missing=$(cat "$d/run-$id.missing" 2>/dev/null || printf 0)
    if ((missing > 0)); then
      printf '%s' "$((missing - 1))" >"$d/run-$id.missing"
      printf 'failed to get run: HTTP 404: Not Found (https://api.github.com/repos/ideo-plus/fraktory/actions/runs/%s?exclude_pull_requests=true)\n' "$id" >&2
      exit 1
    fi
    [[ -f $d/run-$id.json ]] || { printf 'HTTP 404: Not Found (https://api.github.com/repos/ideo-plus/fraktory/actions/runs/%s)\n' "$id" >&2; exit 1; }
    # run-<id>.pending に残る回数だけ、まだ終わっていない実行として返す。
    pending=$(cat "$d/run-$id.pending" 2>/dev/null || printf 0)
    if ((pending > 0)); then
      printf '%s' "$((pending - 1))" >"$d/run-$id.pending"
      jq '.status = "in_progress" | .conclusion = ""' "$d/run-$id.json" | emit
    else
      emit <"$d/run-$id.json"
    fi
    ;;
  'api '*)
    endpoint=
    since=
    gql_number=
    gql_repository=
    gql_query=
    gql_pr_id=
    gql_head=
    hostname=
    for ((i = 1; i < ${#args[@]}; i++)); do
      case "${args[i]}" in
        -X | --method | -H | --header) i=$((i + 1)) ;;
        --hostname)
          hostname=${args[i + 1]:-}
          i=$((i + 1))
          ;;
        -f | -F | --field | --raw-field)
          case "${args[i + 1]:-}" in
            number=*) gql_number=${args[i + 1]#number=} ;;
            query=*) gql_query=${args[i + 1]#query=} ;;
            pullRequestId=*) gql_pr_id=${args[i + 1]#pullRequestId=} ;;
            expectedHeadOid=*) gql_head=${args[i + 1]#expectedHeadOid=} ;;
            owner=*) gql_repository=${args[i + 1]#owner=}$gql_repository ;;
            name=*) gql_repository=$gql_repository/${args[i + 1]#name=} ;;
          esac
          i=$((i + 1))
          ;;
        --paginate) ;;
        -*) ;;
        *) [[ -z $endpoint ]] && endpoint=${args[i]} ;;
      esac
    done
    endpoint=${endpoint#/}
    # gh api は GH_REPO のホストを見ない。GH_REPO がホストを名指すなら、同じホスト（github.com）を名指していなければならない。
    want_hostname=
    [[ ${GH_REPO:-} == */*/* ]] && want_hostname=github.com
    if [[ $hostname != "$want_hostname" ]]; then
      printf 'gh api の --hostname が「%s」で、GH_REPO（%s）と合わない\n' "$hostname" "${GH_REPO:-}" >&2
      exit 1
    fi
    queue_enabled=false
    [[ -f $d/merge-queue && ! -f $d/merge-queue-hidden ]] && queue_enabled=true
    if [[ $endpoint == graphql && $gql_query == *enqueuePullRequest* ]]; then
      file=$(pr_file "${gql_pr_id#PR_}")
      if [[ $queue_enabled != true ]]; then
        printf 'GraphQL: Merge queue is not enabled for this branch (enqueuePullRequest)\n' >&2
        exit 1
      fi
      if [[ -f $d/enqueue-reject ]]; then
        printf 'GraphQL: %s (enqueuePullRequest)\n' "$(cat "$d/enqueue-reject")" >&2
        exit 1
      fi
      if [[ $gql_head != "$(jq -r .headRefOid "$file")" ]]; then
        printf 'GraphQL: Head branch was modified. Review and try the merge again. (enqueuePullRequest)\n' >&2
        exit 1
      fi
      if [[ $(jq -r '.isInMergeQueue // false' "$file") == true ]]; then
        printf 'GraphQL: Pull request is already in the merge queue (enqueuePullRequest)\n' >&2
        exit 1
      fi
      printf 'enqueue %s %s\n' "$gql_pr_id" "$gql_head" >>"$d/calls"
      jq '.isInMergeQueue = true' "$file" >"$file.new" && mv "$file.new" "$file"
      jq -n '{data:{enqueuePullRequest:{mergeQueueEntry:{state:"QUEUED"}}}}' | emit
      exit 0
    fi
    if [[ $endpoint == graphql ]]; then
      if [[ $gql_repository != ideo-plus/fraktory ]]; then
        printf "GraphQL: Could not resolve to a Repository with the name '%s'. (repository)\n" "$gql_repository" >&2
        exit 1
      fi
      unresolved=$(cat "$d/unresolved")
      reviews='[]'
      [[ -n $gql_number && -f $d/reviews-$gql_number.json ]] &&
        reviews=$(jq 'map({submittedAt: .submitted_at, updatedAt: (.updated_at // .submitted_at)})' "$d/reviews-$gql_number.json")
      pr='{}'
      [[ -n $gql_number && -f $d/pr-$gql_number.json ]] &&
        pr=$(jq --argjson q "$queue_enabled" '{id: "PR_\(.number)", state, headRefOid, isMergeQueueEnabled: $q,
          isInMergeQueue: (.isInMergeQueue // false), autoMergeRequest: (.autoMergeRequest // null)}' "$d/pr-$gql_number.json")
      jq -n --argjson u "$unresolved" --argjson r "$reviews" --argjson pr "$pr" \
        '{data:{repository:{pullRequest:($pr + {
          reviewThreads:{totalCount:($u + 1),nodes:([{isResolved:true}] + [range($u) | {isResolved:false}])},
          reviews:{nodes:$r,pageInfo:{hasNextPage:false,endCursor:null}}})}}}' | emit
      exit 0
    fi
    path=${endpoint%%\?*}
    if [[ $endpoint == *\?* ]]; then
      query=${endpoint#*\?}
      IFS='&' read -r -a params <<<"$query"
      for param in "${params[@]}"; do
        [[ $param == since=* ]] && since=${param#since=}
      done
    fi
    case "$path" in
      repos/ideo-plus/fraktory/issues/*/comments) kind=issue-comments ;;
      repos/ideo-plus/fraktory/pulls/*/comments) kind=review-comments ;;
      *)
        printf 'gh のスタブが知らない呼び出し: %s\n' "${args[*]}" >&2
        exit 1
        ;;
    esac
    pr=${path#repos/ideo-plus/fraktory/*/}
    pr=${pr%%/*}
    [[ -f $d/$kind-$pr.json ]] || { printf 'gh: Not Found (HTTP 404)\n' >&2; exit 1; }
    page=$(jq --arg since "$since" 'if $since == "" then . else map(select(.updated_at >= $since)) end' "$d/$kind-$pr.json")
    emit <<<"$page"
    exit 0
    ;;
  'pr merge')
    file=$(pr_file "${args[2]}")
    if [[ -f $d/merge-queue ]]; then
      # gh 2.106.0 は、キューにある PR には何もせず 0 で終わる。それ以外は --auto の有無に関係なく自動マージを頼む。
      if [[ $(jq -r '.isInMergeQueue // false' "$file") == true ]]; then
        printf '! Pull request ideo-plus/fraktory#%s is already queued to merge\n' "${args[2]}" >&2
        exit 0
      fi
      printf '! The merge strategy for main is set by the merge queue\n' >&2
      # PR #62 では --auto の呼び出しが失敗し、--auto なしの呼び出しはキューに入れた（#65）。
      if [[ " ${args[*]} " == *' --auto '* && -f $d/auto-rejected ]]; then
        printf 'GraphQL: Pull request is in clean status (enablePullRequestAutoMerge)\n' >&2
        exit 1
      fi
      if [[ $(jq -r '.mergeStateStatus // "CLEAN"' "$file") == CLEAN ]]; then
        jq '.isInMergeQueue = true' "$file" >"$file.new" && mv "$file.new" "$file"
      else
        jq '.autoMergeRequest = {mergeMethod: "MERGE"}' "$file" >"$file.new" && mv "$file.new" "$file"
      fi
      exit 0
    fi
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
git remote add origin https://github.com/ideo-plus/fraktory.git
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
  for pr in 30 24; do
    for kind in issue-comments review-comments reviews; do
      printf '[]' >"$stub/$kind-$pr.json"
    done
  done
  # 既定では、merge-pr.sh が起こす再評価（実行 101）は success で終わり、その後のコメントは無い。
  run_json 101 completed success "$reeval_at"
}

# 再評価の実行が作られた時刻と、その前後の時刻。
before_reeval=2026-12-05T05:59:00Z
reeval_at=2026-12-05T06:00:00Z
after_reeval=2026-12-05T06:00:05Z
next_reeval_at=2026-12-05T06:01:00Z

# run_json <実行 ID> <status> <conclusion> <createdAt>
run_json() {
  jq -n --argjson id "$1" --arg status "$2" --arg conclusion "$3" --arg created "$4" \
    '{databaseId: $id, status: $status, conclusion: $conclusion, createdAt: $created,
      url: "https://github.com/ideo-plus/fraktory/actions/runs/\($id)"}' >"$stub/run-$1.json"
}

# add_comment <issue-comments|review-comments> <PR 番号> <created_at> <updated_at>
add_comment() {
  jq --arg created "$3" --arg updated "$4" \
    '. + [{id: (length + 1), user: {login: "someone"}, body: "コメント", created_at: $created, updated_at: $updated}]' \
    "$stub/$1-$2.json" >"$stub/$1-$2.json.new" && mv "$stub/$1-$2.json.new" "$stub/$1-$2.json"
}

# add_review <PR 番号> <submitted_at> [<updated_at>]
add_review() {
  jq --arg submitted "$2" --arg updated "${3:-$2}" \
    '. + [{id: (length + 1), user: {login: "someone"}, body: "レビュー", state: "COMMENTED", submitted_at: $submitted, updated_at: $updated}]' \
    "$stub/reviews-$1.json" >"$stub/reviews-$1.json.new" && mv "$stub/reviews-$1.json.new" "$stub/reviews-$1.json"
}

# expect <期待の Outcome> <期待の gh pr merge とキューへの投入の呼び出しを | でつないだもの。呼ばないなら -> <説明> -- <merge-pr.sh の引数...>
expect() {
  local want=$1 want_merge=$2 label=$3 output rc=0 merges
  shift 4
  output=$(PATH="$work/bin:$PATH" GH_STUB_DIR=$stub bash "$merge_pr" "$@" 2>"$stub/stderr") || rc=$?
  merges=$(grep -E '^(pr merge|enqueue) ' "$stub/calls" | paste -sd'|' - || true)
  if [[ $rc -eq 0 && $output == "$want" && ${merges:--} == "$want_merge" ]]; then
    printf 'ok  %-8s %s\n' "$want" "$label"
  else
    printf 'NG  %-8s %s (rc=%s, stdout=%s, merge=%s, stderr=%s)\n' "$want" "$label" "$rc" "$output" "${merges:--}" "$(tail -n 1 "$stub/stderr")"
    failures=$((failures + 1))
  fi
}

# expect_dispatch <PR 番号> <説明>
# 直前の merge-pr.sh が、review-thread-resolution.yml を main で1回だけ dispatch し、
# その PR の番号と wait_for_other_checks=false を渡したことを確かめる。
expect_dispatch() {
  local want_pr=$1 label=$2 lines line words ok=true ref='' pr='' wait='' i
  lines=$(grep -E '^workflow run ' "$stub/calls" || true)
  if [[ $(grep -c . <<<"$lines") -ne 1 ]]; then
    ok=false
  else
    line=$lines
    read -r -a words <<<"$line"
    [[ ${words[2]} == review-thread-resolution.yml ]] || ok=false
    for ((i = 3; i < ${#words[@]}; i++)); do
      case "${words[i]}" in
        --ref | -r) ref=${words[i + 1]} ;;
        --ref=*) ref=${words[i]#--ref=} ;;
        -f | -F | --field | --raw-field)
          case "${words[i + 1]}" in
            pr_number=*) pr=${words[i + 1]#pr_number=} ;;
            wait_for_other_checks=*) wait=${words[i + 1]#wait_for_other_checks=} ;;
          esac
          ;;
      esac
    done
    [[ $ref == main && $pr == "$want_pr" && $wait == false ]] || ok=false
  fi
  if [[ $ok == true ]]; then
    printf 'ok  %-8s %s\n' dispatch "$label"
  else
    printf 'NG  %-8s %s (workflow run の呼び出し=%s)\n' dispatch "$label" "$(paste -sd'|' - <<<"${lines:--}")"
    failures=$((failures + 1))
  fi
}

# 再評価の実行を待つ間隔。テストでは待たない。
export MERGE_PR_REEVAL_POLL_SECONDS=0

setup no-arg feature pass pass 0
expect SUCCESS "$(merged 30 "$feature_head")" '番号なし: 今のブランチの PR を手元の HEAD でマージする' --
expect_dispatch 30 '番号なし: マージの前に、今のブランチの PR の番号で再評価を起こす'

setup no-arg-dry feature pass pass 0
expect SUCCESS - '番号なし、--dry-run: 確かめるだけでマージしない' -- --dry-run

setup no-arg-head feature pass pass 0
printf '{"number":30,"headRefOid":"%s","state":"OPEN"}' "$other_head" >"$stub/pr-30.json"
expect FAIL - '番号なし: PR の HEAD が手元の HEAD と違えば止まる' --

setup no-arg-no-pr main pass pass 0
expect FAIL - '番号なし: 今のブランチに PR が無ければ FAIL を返す' --

setup number-other-branch main pass pass 0
expect SUCCESS "$(merged 24 "$pr24_head")" '番号あり: ブランチ名が PR と違う作業ツリーでも、PR の HEAD でマージする' -- 24
expect_dispatch 24 '番号あり: マージの前に、渡した番号の PR で再評価を起こす'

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

# Check unresolved comments が success のままでも、その後に付いたコメントは再評価でしか分からない。
setup reeval-failure feature pass pass 0
run_json 101 completed failure "$reeval_at"
expect FAIL - 'status が success でも、マージの直前の再評価が failure なら止まる' --

setup reeval-failure-number main pass pass 0
run_json 101 completed failure "$reeval_at"
expect FAIL - '番号あり: status が success でも、マージの直前の再評価が failure なら止まる' -- 24

setup reeval-failure-dry feature pass pass 0
run_json 101 completed failure "$reeval_at"
expect FAIL - '--dry-run: 再評価が failure なら FAIL を返す' -- --dry-run

setup reeval-wait feature pass pass 0
printf '2' >"$stub/run-101.pending"
expect SUCCESS "$(merged 30 "$feature_head")" '再評価の実行が終わるまで待ち、success ならマージする' --

setup reeval-cancelled feature pass pass 0
run_json 101 completed cancelled "$reeval_at"
expect RETRY - '再評価の実行が取り消されたら待つ' --

setup reeval-timeout feature pass pass 0
printf '1000000' >"$stub/run-101.pending"
MERGE_PR_REEVAL_TIMEOUT_SECONDS=1 expect RETRY - '再評価の実行が期限までに終わらなければ、マージせずに待つ' --

setup dispatch-fail feature pass pass 0
: >"$stub/dispatch-fail"
expect FAIL - '再評価を起こせなければ止まる' --

setup dispatch-no-url feature pass pass 0
: >"$stub/dispatch-no-url"
expect FAIL - '起こした再評価の実行を特定できなければ止まる' --

setup issue-comment-after feature pass pass 0
add_comment issue-comments 30 "$after_reeval" "$after_reeval"
expect RETRY - '再評価の実行の後にトップレベルのコメントが付いたら、マージせずに待つ' --

setup issue-comment-edited feature pass pass 0
add_comment issue-comments 30 "$before_reeval" "$after_reeval"
expect RETRY - '再評価の実行の後にトップレベルのコメントが編集されたら、マージせずに待つ' --

setup review-comment-after feature pass pass 0
add_comment review-comments 30 "$after_reeval" "$after_reeval"
expect RETRY - '再評価の実行の後にレビューコメントが付いたら、マージせずに待つ' --

setup review-after feature pass pass 0
add_review 30 "$after_reeval"
expect RETRY - '再評価の実行の後にレビューが提出されたら、マージせずに待つ' --

setup review-edited feature pass pass 0
add_review 30 "$before_reeval" "$after_reeval"
expect RETRY - '再評価の実行の前のレビューが、その後に編集されたら、マージせずに待つ' --

setup comments-before feature pass pass 0
add_comment issue-comments 30 "$before_reeval" "$before_reeval"
add_comment review-comments 30 "$before_reeval" "$before_reeval"
add_review 30 "$before_reeval"
expect SUCCESS "$(merged 30 "$feature_head")" '再評価の実行より前のコメントとレビューだけなら、マージする' --

# 再評価を起こさないコメント（GITHUB_TOKEN で投稿したものなど）でも、次の回の再評価がその後になるので RETRY は終わる。
setup retry-then-merge feature pass pass 0
add_comment issue-comments 30 "$after_reeval" "$after_reeval"
run_json 102 completed success "$next_reeval_at"
expect RETRY - '1回目: 再評価の実行の後にコメントがあれば待つ' --
expect SUCCESS "$(merged 30 "$feature_head")" '2回目: 新しい再評価がそのコメントより後ならマージする' --

# main にマージキューがあるとき（#65）。キューへは enqueuePullRequest で、読んだ PR の HEAD に固定して入れる。
# gh pr merge は使わない。gh はキューのある base では自動マージを頼み、GitHub がその PR をマージできないと見ると、
# 自動マージを付けたままキューに入らずに残るため。
setup queue-clean feature pass pass 0
: >"$stub/merge-queue"
expect PARTIAL_SUCCESS "enqueue PR_30 $feature_head" 'マージキュー: CLEAN の PR を、読んだ HEAD に固定してキューに入れる' --

setup queue-auto-rejected feature pass pass 0
: >"$stub/merge-queue"
: >"$stub/auto-rejected"
expect PARTIAL_SUCCESS "enqueue PR_30 $feature_head" 'マージキュー: gh pr merge --auto が失敗する場でも、キューに入れて PARTIAL_SUCCESS を返す' --

setup queue-number main pass pass 0
: >"$stub/merge-queue"
expect PARTIAL_SUCCESS "enqueue PR_24 $pr24_head" 'マージキュー、番号あり: 渡した番号の PR を、その HEAD でキューに入れる' -- 24

setup queue-rejected feature pass pass 0
: >"$stub/merge-queue"
printf '%s' 'Pull request Required status check "Fraktory CI Gate" is expected.' >"$stub/enqueue-reject"
jq '.mergeStateStatus = "BLOCKED"' "$stub/pr-30.json" >"$stub/pr-30.json.new" && mv "$stub/pr-30.json.new" "$stub/pr-30.json"
expect FAIL - 'マージキュー: GitHub がキューへの投入を拒めば、自動マージを残さずに FAIL を返す' --
if ! grep -q 'Fraktory CI Gate" is expected' "$stub/stderr"; then
  printf 'NG  %-8s %s (stderr=%s)\n' FAIL 'マージキュー: 拒まれた理由を GitHub の文のまま書く' "$(paste -sd'|' "$stub/stderr")"
  failures=$((failures + 1))
fi

setup queue-already feature pass pass 0
: >"$stub/merge-queue"
jq '.isInMergeQueue = true' "$stub/pr-30.json" >"$stub/pr-30.json.new" && mv "$stub/pr-30.json.new" "$stub/pr-30.json"
expect PARTIAL_SUCCESS - 'マージキュー: すでにキューにある PR は、入れ直さずに PARTIAL_SUCCESS を返す' --

setup queue-dry feature pass pass 0
: >"$stub/merge-queue"
expect SUCCESS - 'マージキュー、--dry-run: キューに入れない' -- --dry-run

# キューの有無を読んだ後にキューが有効になるなど、通常のマージの経路で PR がキューに入ったとき（#65 の PR #62 と同じ呼び出し）。
setup queue-hidden feature pass pass 0
: >"$stub/merge-queue"
: >"$stub/merge-queue-hidden"
: >"$stub/auto-rejected"
expect PARTIAL_SUCCESS "$(merged 30 "$feature_head")" '--auto が拒まれた後の通常のマージで PR がキューに入れば、PARTIAL_SUCCESS を返す' --

# 再評価を dispatch した直後は、GitHub がまだ実行を返さず 404 になることがある（#61）。期限の中で読み直す。
setup reeval-404 feature pass pass 0
printf '2' >"$stub/run-101.missing"
expect SUCCESS "$(merged 30 "$feature_head")" '再評価の実行が dispatch の直後に 404 でも、読み直して success ならマージする' --

setup reeval-404-forever feature pass pass 0
rm "$stub/run-101.json"
MERGE_PR_REEVAL_TIMEOUT_SECONDS=1 expect FAIL - '再評価の実行を期限まで読めなければ、マージせずに FAIL を返す' --
reads=$(grep -c '^run view ' "$stub/calls" || true)
if ((reads < 2)); then
  printf 'NG  %-8s %s (gh run view の回数=%s)\n' FAIL '再評価の実行を読めなくても、期限まで読み直す' "$reads"
  failures=$((failures + 1))
fi

# TAKT はマージ工程を作業用の複製で動かし、gh に対象のリポジトリを GH_REPO で渡す（#51）。複製には remote が
# 無いか、別のリポジトリ（fork の PR の head）を指す origin がある。
# GH_REPO は、手元の origin から TAKT が作る HOST/OWNER/REPO の形（ホストは SSH の別名のこともある）でも渡る。
git remote remove origin
setup gh-repo-no-remote feature pass pass 0
GH_REPO=ideo-plus/fraktory expect SUCCESS - 'remote が無くても、GH_REPO の OWNER/REPO でリポジトリを決める' -- --dry-run

setup gh-repo-host-no-remote feature pass pass 0
GH_REPO=j5ik2o.github.com/ideo-plus/fraktory expect SUCCESS "$(merged 30 "$feature_head")" \
  'remote が無くても、GH_REPO の HOST/OWNER/REPO でリポジトリを決めてマージする' --

git remote add origin https://github.com/someone/fraktory-fork.git
setup gh-repo-over-remote main pass pass 0
GH_REPO=ideo-plus/fraktory expect SUCCESS "$(merged 24 "$pr24_head")" '作業ツリーの remote が別のリポジトリでも、GH_REPO のリポジトリを使う' -- 24

for value in https://github.com/ideo-plus/fraktory ideo-plus ideo-plus/fraktory/ github.com/ideo-plus/fraktory/x 'ideo-plus/frak tory' \
  ideo-plus/.. ghe.example.com/ideo-plus/fraktory; do
  setup gh-repo-malformed main pass pass 0
  label="GH_REPO が「$value」なら、remote に落ちずに FAIL を返し、gh を呼ばない"
  GH_REPO=$value expect FAIL - "$label" -- 24
  if [[ -s $stub/calls ]]; then
    printf 'NG  %-8s %s (calls=%s)\n' FAIL "$label" "$(paste -sd'|' "$stub/calls")"
    failures=$((failures + 1))
  fi
done
git remote set-url origin https://github.com/ideo-plus/fraktory.git
setup gh-repo-empty feature pass pass 0
GH_REPO= expect SUCCESS - 'GH_REPO が空なら、gh と同じく渡していないものとして、作業ツリーの remote から決める' -- --dry-run

setup bad-arg feature pass pass 0
rc=0
PATH="$work/bin:$PATH" GH_STUB_DIR=$stub bash "$merge_pr" 24x >"$stub/stdout" 2>/dev/null || rc=$?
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
