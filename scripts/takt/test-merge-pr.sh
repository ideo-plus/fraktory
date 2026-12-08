#!/usr/bin/env bash
# scripts/takt/merge-pr.sh の統合テスト（xtask/tests/merge_pr.rs）を動かす薄い入口。
#
#   scripts/takt/test-merge-pr.sh [cargo test への追加引数...]
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$repo_root"
exec cargo test --locked -p xtask --test merge_pr "$@"
