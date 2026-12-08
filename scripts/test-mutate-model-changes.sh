#!/usr/bin/env bash
# scripts/mutate-model-changes.sh の統合テストを実行する。実装は xtask/tests/mutate_model_changes.rs にある。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo_root"
exec cargo test --locked -p xtask --test mutate_model_changes "$@"
