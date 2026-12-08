#!/usr/bin/env bash
# TAKT がタスクに作る複製の形ごとに、scripts/takt/gate.sh が正しい base を選ぶことを確かめる。
#
#   scripts/takt/test-gate-base.sh [検査する gate.sh]
#
# テスト本体は xtask/tests/gate_base.rs にある。このファイルは薄い入口だけを持つ。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/../.." && pwd)
if [[ -n "${1:-}" ]]; then
  gate_script=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
  export FRAKTORY_GATE_SCRIPT="$gate_script"
fi

cd "$repo_root"
exec cargo test -p xtask --test gate_base --locked -- --ignored
