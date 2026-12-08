#!/usr/bin/env bash
# syn-check の負の対照（14 ケース）を実行する。実装は xtask/tests/syn_check.rs にある。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"
if command -v mise >/dev/null 2>&1; then
  exec mise exec -- cargo test --locked -p xtask --test syn_check -- --ignored "$@"
fi
exec cargo test --locked -p xtask --test syn_check -- --ignored "$@"
