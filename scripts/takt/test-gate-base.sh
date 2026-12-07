#!/usr/bin/env bash
# TAKT がタスクに作る複製の形ごとに、scripts/takt/gate.sh が正しい base を選ぶことを確かめる。
#
#   scripts/takt/test-gate-base.sh [検査する gate.sh]
#
# base の選び方は qnt-mutants ゲートの結果で見分ける。base より前に入った .qnt は差分に入らず SKIPPED、
# タスクで足した .qnt は差分に入り、一時リポジトリに mutate-model タスクが無いので FAIL になる。
# ゴールのブランチには .qnt を1つ足してあるので、base をゴールより古い main に取り違えると、
# タスクが何も変えていなくても FAIL になる。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp "${1:-$repo_root/scripts/takt/gate.sh}" "$work/gate.sh"
# gate.sh は xtask を動かす入口なので、xtask をビルドするワークスペースを渡す（#54 の前の gate.sh はこれを読まない）。
export FRAKTORY_TOOLS_WORKSPACE=$repo_root
failures=0
goal=takt/20261204T1119-goal-766770eb
# タスクのブランチの名前にも -goal- が入りうる。ゴールのブランチと取り違えないことも確かめる。
task=takt/20261204T1120-track-goal-progress

git_quiet() { git -c init.defaultBranch=main -c advice.detachedHead=false "$@" >/dev/null 2>&1; }

git_quiet init "$work/src"
cd "$work/src"
git config user.email test@example.com
git config user.name test
mkdir -p scripts/takt models
cp "$work/gate.sh" scripts/takt/gate.sh
chmod +x scripts/takt/gate.sh
printf '[tasks.noop]\nrun = "true"\n' >mise.toml
printf '.takt/\n' >.gitignore
printf 'module m {}\n' >models/main.qnt
git add -A
git_quiet commit -m main
git_quiet switch -c "$goal"
printf 'module g {}\n' >models/goal.qnt
git add -A
git_quiet commit -m goal
git_quiet switch main

# TAKT の src/infra/task/clone.ts と同じ手順で複製を作る。
clone_from_branch() {
  git_quiet clone --no-local --branch "$2" "$work/src" "$1"
  git -C "$1" remote remove origin
  git_quiet -C "$1" checkout -b "$task"
}

clone_with_fetched_base() {
  git_quiet clone --no-local "$work/src" "$1"
  git_quiet -C "$1" fetch --force --no-write-fetch-head "$work/src" "refs/heads/$2:refs/takt/base/$2"
  git_quiet -C "$1" reset --hard "refs/takt/base/$2"
  git -C "$1" remote remove origin
  git_quiet -C "$1" checkout -b "$task"
}

expect() {
  local dir=$1 want=$2 label=$3 output rc=0
  output=$("$dir/scripts/takt/gate.sh" qnt-mutants 2>"$dir.stderr") || rc=$?
  if [[ $rc -eq 0 && $output == "$want" ]] \
    || [[ $want == ambiguous && $rc -eq 1 && $(cat "$dir.stderr") == *'候補が複数'* ]]; then
    printf 'ok  %-7s %s\n' "$want" "$label"
  else
    printf 'NG  %-7s %s (rc=%s, stdout=%s, stderr=%s)\n' "$want" "$label" "$rc" "$output" "$(head -n 1 "$dir.stderr")"
    failures=$((failures + 1))
  fi
}

add_task_qnt() { printf 'module t {}\n' >"$1/models/task.qnt"; }

clone_from_branch "$work/goal" "$goal"
expect "$work/goal" SKIPPED 'ゴールのタスク（main が無く、ゴールのブランチだけがある）で、変更なし'
add_task_qnt "$work/goal"
expect "$work/goal" FAIL 'ゴールのタスクで、.qnt を足した'

clone_with_fetched_base "$work/goal-fetched" "$goal"
expect "$work/goal-fetched" SKIPPED 'ゴールのタスク（基点を refs/takt/base/ に fetch した）で、変更なし'
add_task_qnt "$work/goal-fetched"
expect "$work/goal-fetched" FAIL 'ゴールのタスク（基点を refs/takt/base/ に fetch した）で、.qnt を足した'

clone_from_branch "$work/main" main
expect "$work/main" SKIPPED 'main を基点にしたタスクで、変更なし'
add_task_qnt "$work/main"
expect "$work/main" FAIL 'main を基点にしたタスクで、.qnt を足した'

clone_from_branch "$work/main-prefix" "$goal"
add_task_qnt "$work/main-prefix"
git -C "$work/main-prefix" add -A
git_quiet -C "$work/main-prefix" -c user.email=test@example.com -c user.name=test commit -m task
git -C "$work/main-prefix" update-ref refs/remotes/origin/main/topic HEAD
expect "$work/main-prefix" FAIL 'origin/main/topic があっても origin/main とみなさない（.qnt をコミットした）'

clone_from_branch "$work/two-goals" "$goal"
git -C "$work/two-goals" branch takt/20261204T1200-goal-00000000 HEAD
expect "$work/two-goals" ambiguous 'ゴールのブランチが2つある複製では、推測せずに止まる'

if (( failures > 0 )); then
  printf '%s 件が期待と違いました。\n' "$failures" >&2
  exit 1
fi
printf 'すべて期待どおりでした。\n'
