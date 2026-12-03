#!/usr/bin/env bash
# .githooks/pre-push を、今いるリポジトリの共有の hooks ディレクトリに写す。
# 共有の hooks ディレクトリはすべての git worktree から使われるので、フックの無い古いブランチの worktree でも効く。
# core.hooksPath に相対パスを入れる方法は、worktree ごとのチェックアウトから探すので、フックの無いブランチでは効かない。
set -euo pipefail

source=$(cd "$(dirname "$0")/.." && pwd)/.githooks/pre-push

if hooks_path=$(git config core.hooksPath); then
  printf 'core.hooksPath=%s が設定されているので、共有の hooks ディレクトリのフックは使われません。設定を外してから実行してください。\n' "$hooks_path" >&2
  exit 1
fi

hooks_dir="$(git rev-parse --path-format=absolute --git-common-dir)/hooks"
target="$hooks_dir/pre-push"
if [[ -e "$target" ]] && ! grep -q FRAKTORY_ALLOW_PUSH_TO_MAIN "$target"; then
  printf '%s には別のフックがあります。上書きしないので、中身を確かめてから移してください。\n' "$target" >&2
  exit 1
fi
mkdir -p "$hooks_dir"
cp "$source" "$target"
chmod +x "$target"
printf '%s を入れました。\n' "$target"
