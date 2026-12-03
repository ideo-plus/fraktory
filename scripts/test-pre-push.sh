#!/usr/bin/env bash
# 一時的な bare リポジトリを相手に実際に push し、pre-push フックが main への更新と削除だけを止めることを確かめる。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

git init -q --bare -b main "$work/remote.git"
git clone -q "$work/remote.git" "$work/clone" 2>/dev/null
cd "$work/clone"
git config user.email test@example.com
git config user.name test
git commit -q --allow-empty -m base
git push -q origin main
(cd "$work/clone" && "$repo_root/scripts/install-hooks.sh" >/dev/null)

remote_main() { git --git-dir="$work/remote.git" rev-parse --verify -q refs/heads/main || echo deleted; }

expect() {
  local want=$1 label=$2 before output rc=0
  shift 2
  git commit -q --allow-empty -m "$label"
  before=$(remote_main)
  output=$("$@" 2>&1) || rc=$?
  if [[ $want == blocked && ( $rc -eq 0 || $output != *pre-push:* || $(remote_main) != "$before" ) ]] \
    || [[ $want == allowed && $rc -ne 0 ]]; then
    printf 'NG  %-8s %s (rc=%s)\n' "$want" "$label" "$rc"
    failures=$((failures + 1))
  else
    printf 'ok  %-8s %s\n' "$want" "$label"
  fi
}

expect blocked 'git push origin main' git push origin main
expect blocked 'git push origin HEAD:main' git push origin HEAD:main
expect blocked 'git push --force origin main' git push --force origin main
expect blocked 'git push origin +HEAD:main' git push origin +HEAD:main
expect blocked 'git push origin :main' git push origin :main
expect blocked 'git push --all origin' git push --all origin
expect blocked 'git push (upstream が main)' git push
expect blocked 'git push --dry-run origin main' git push --dry-run origin main

expect allowed 'git push origin HEAD:work' git push origin HEAD:work
expect allowed 'git push origin HEAD:main-foo' git push origin HEAD:main-foo
expect allowed 'git push origin HEAD:feature/main' git push origin HEAD:feature/main
git tag v0
expect allowed 'git push origin v0' git push origin v0
expect allowed 'git push origin :work' git push origin :work

git worktree add -q "$work/other" -b other HEAD
cd "$work/other"
expect blocked '.githooks の無いブランチの worktree から git push origin HEAD:main' git push origin HEAD:main
cd "$work/clone"

expect allowed 'FRAKTORY_ALLOW_PUSH_TO_MAIN=1 git push origin main' env FRAKTORY_ALLOW_PUSH_TO_MAIN=1 git push origin main

if (( failures > 0 )); then
  printf '%s 件が期待と違いました。\n' "$failures" >&2
  exit 1
fi
