#!/usr/bin/env bash
# CI で .qnt の変異検査（mise run mutate-model）を走らせるかを決める。
#
#   scripts/mutate-model-changes.sh <イベント名> [<base のコミット>]
#
# 標準出力に true（走らせる）か false（飛ばす）を書き、比べたファイルを標準エラーに書く。
# pull_request と merge_group では、base から HEAD までに、参照モデル、変異の定義、変異検査の判断と命令、
# MBT の driver、MBT が照合する値オブジェクトとゲートの判断、検査の道具のどれかが変わったときだけ true にする。
# main への push、手動の実行、定期実行、比べられる base がないときは、変更に関係なく true にする。
#
# 判断は crates/fraktory-tool-decision の mutate_model::changes に、git を読む部分は xtask の mutate-model-changes に
# ある。このファイルは xtask を動かすだけの入口で、上の引数、出力、終了コードの約束を保つ。組み方は docs/tooling.md、
# 判断の参照モデルは models/tooling/mutate_model.qnt にある。
set -euo pipefail

# xtask はワークスペースの中でビルドし（rust-toolchain.toml と .cargo/config.toml がワークスペースの版で効く）、
# git が呼び出し元のリポジトリを見るように、作業ディレクトリを変えずに動かす。
repo_root=$(cd "$(dirname "$0")/.." && pwd)
(cd "$repo_root" && CARGO_TARGET_DIR="$repo_root/target" cargo build --quiet --locked --package xtask)
exec "$repo_root/target/debug/xtask" mutate-model-changes "$@"
