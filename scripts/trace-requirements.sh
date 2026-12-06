#!/usr/bin/env bash
# docs/requirements の要求と、crates、models、verification/lean のコメントのタグを突き合わせる。
# 規則は docs/requirements/README.md にある。覆われていない要求か、要求に結び付かないタグがあれば終了コード 1 で終わる。
# 引数にリポジトリの写しの場所を渡すと、そこを検査する（scripts/test-trace-requirements.sh が使う）。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
cd "${1:-$repo_root}"
cargo run --quiet --locked --manifest-path "$repo_root/Cargo.toml" -p req-trace -- \
  --spec docs/requirements --src crates models verification/lean
