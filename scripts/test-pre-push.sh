#!/usr/bin/env bash
# pre-push フックの統合テスト（xtask/tests/pre_push.rs）を実行する薄い入口。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"
exec cargo test --locked -p xtask --test pre_push "$@"
