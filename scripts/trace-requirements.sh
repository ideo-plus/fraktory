#!/usr/bin/env bash
# docs/requirements の要求と、crates、models、verification/lean のコメントのタグを突き合わせる。
# 規則は docs/requirements/README.md にある。覆われていない要求か、要求に結び付かないタグがあれば終了コード 1 で終わる。
# 引数にリポジトリの写しの場所を渡すと、そこを検査する（scripts/test-trace-requirements.sh が使う）。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
# rust-toolchain.toml が効くように、ビルドはリポジトリの中で行い、検査は対象の場所で動かす（報告のパスを相対にするため）。
bin=$(cd "$repo_root" && cargo build --quiet --locked -p req-trace --message-format=json |
  jq -r 'select(.reason == "compiler-artifact" and .executable != null) | .executable')
cd "${1:-$repo_root}"
"$bin" --spec docs/requirements --src crates models verification/lean
