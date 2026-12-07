#!/usr/bin/env bash
# TAKT の workflow fraktory-domain-vo の検査ゲート。Attractor の tool Node にあたる。
#
#   scripts/takt/gate.sh <red|rust|quint|qnt-mutants|lean|mutants>
#
# 標準出力には Outcome（SUCCESS、PARTIAL_SUCCESS、RETRY、FAIL、SKIPPED）の1語だけを改行なしで書く。
# TAKT は when(context.<step>.result.stdout == "SUCCESS") で、Attractor は
# condition="context.tool.output=SUCCESS" で分岐するため。判定できなかったときだけ 0 以外で終わる
# （引数の誤りは 2、base や Lean に変換する crate が決まらないときは 1）。
# 検査の出力は .takt/gate-logs/<ゲート>.log に書き、標準エラーには理由とログの末尾だけを出す
# （TAKT は標準出力と標準エラーの合計が 64KiB を超えると工程ごと失敗させる）。FAIL のときは
# .takt/gate-logs/last-failure.txt にゲートの名前、ログのパス、理由を1行ずつ書く。
# どのゲートも、base との差分（コミットしていない変更と未追跡のファイルを含む）で対象を決める。
#
# 判断は crates/fraktory-tool-decision の gate に、検査を走らせてファイルと git を読み書きする部分は xtask の gate に
# ある。このファイルは xtask の gate を動かすだけの入口で、上の引数、出力、ログ、終了コードの約束を保つ。
# 組み方は docs/tooling.md、判断の参照モデルは models/tooling/gate.qnt にある。
#
# ゲートは heavy-queue を呼ばない。重い検査を順番待ちに並べるときは、呼び出す側がこの入口ごと包む
# （heavy-queue run -- scripts/takt/gate.sh rust）。理由は docs/tooling.md にある。
set -euo pipefail

if [[ -z "${HOME:-}" ]]; then
  # TAKT は固定コマンドに HOME を渡さない。cargo、rustup、mise、gh は HOME を使う。
  HOME=$(eval printf '%s' "~$(id -un)")
  export HOME
fi

# 検査するのは、このファイルを置いたリポジトリ。xtask は FRAKTORY_TOOLS_WORKSPACE（既定はそのリポジトリ）の
# ワークスペースでビルドする（rust-toolchain.toml と .cargo/config.toml がワークスペースの版で効く）。
# scripts/takt/test-gate-base.sh は、ワークスペースの無い一時リポジトリにこのファイルを写して動かすので、これを使う。
root=$(cd "$(dirname "$0")/../.." && pwd)
workspace=$(cd "${FRAKTORY_TOOLS_WORKSPACE:-$root}" && pwd)
(cd "$workspace" && CARGO_TARGET_DIR="$workspace/target" cargo build --quiet --locked --package xtask)
cd "$root"
exec "$workspace/target/debug/xtask" gate "$@"
