#!/usr/bin/env bash
# crates のモジュールの配線を syn-check で検査する。使う規則はここだけに置く。理由は docs/syn-check.md にある。
# 引数を省くと crates 全体を見る。違反があれば終了コード 1 で終わる。
set -euo pipefail

exec syn-check --rules module-wiring,mod-file,use-placement,ambiguous-suffix --format text "${@:-crates}"
