#!/usr/bin/env bash
# Rust の crate を Charon と Aeneas で Lean に変換し、verification/lean の証明を検査する。
# mise の verify-lean タスクと lean-build タスクから呼ぶ。道具の版は mise.toml で固定している。
#
#   verify-lean.sh                     生成し直してから証明を検査する（手元で使う）
#   verify-lean.sh generate            Lean のファイルを生成し直す
#   verify-lean.sh check-generated     生成し直し、コミット済みのファイルと違えば失敗する
#   verify-lean.sh build [--no-cache]  コミット済みの生成ファイルと証明を検査する
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
crate_dir="$repo_root/crates/fraktory-domain"
lean_dir="$repo_root/verification/lean"
generated_dir="$lean_dir/FraktoryVerification/Generated"
charon_target_dir="$repo_root/target/charon"
llbc="$charon_target_dir/fraktory_domain.llbc"
# 証明の対象の関数と、そこから辿れるものだけを変換する。crate 全体の生成物は Lean でビルドできない
# （Iterator::find と NonZeroU64 が Aeneas のライブラリで解決できない）。理由と経緯は docs/lean-verification.md。
start_from=(
  "fraktory_domain::attractor::max_retries::MaxRetries::total_attempts"
  "fraktory_domain::attractor::timeout::TimeUnit::millis"
  "fraktory_domain::attractor::timeout::TimeUnit::millis_of"
  "{impl core::cmp::Ord for fraktory_domain::attractor::edge_weight::EdgeWeight}"
  "fraktory_domain::attractor::node_id::check_identifier"
  "fraktory_domain::attractor::node_id::NodeId::parse"
)

check_lean_version() {
  local expected actual
  expected=$(<"$lean_dir/lean-toolchain")
  actual="leanprover/lean4:v$(lean --version | sed -n 's/^Lean (version \([^,]*\),.*/\1/p')"
  if [[ "$expected" != "$actual" ]]; then
    printf 'Lean の版が違います: verification/lean/lean-toolchain=%s 実行環境=%s\n' "$expected" "$actual" >&2
    exit 1
  fi
}

check_aeneas_pins() {
  local expected aeneas_root aeneas_lean aeneas_commit lake_rev
  expected=$(<"$lean_dir/lean-toolchain")
  aeneas_root=$(dirname "$(readlink -f "$(command -v aeneas)")")
  aeneas_lean=$(<"$aeneas_root/backends/lean/lean-toolchain")
  if [[ "$expected" != "$aeneas_lean" ]]; then
    printf 'Lean の版が違います: verification/lean/lean-toolchain=%s Aeneas=%s\n' "$expected" "$aeneas_lean" >&2
    exit 1
  fi
  aeneas_commit=$(aeneas -version | sed -n 's/^aeneas nightly-[0-9.]*-\([0-9a-f]*\)$/\1/p')
  lake_rev=$(sed -n 's/^rev = "\([0-9a-f]*\)"$/\1/p' "$lean_dir/lakefile.toml")
  if [[ -z "$aeneas_commit" || "$lake_rev" != "$aeneas_commit"* ]]; then
    printf 'Aeneas のコミットが違います: mise.toml=%s verification/lean/lakefile.toml=%s\n' \
      "${aeneas_commit:-<不明>}" "${lake_rev:-<不明>}" >&2
    exit 1
  fi
}

generate() {
  check_aeneas_pins
  local rust_toolchain
  rust_toolchain=$(charon toolchain-version)
  rustup toolchain install "$rust_toolchain" --profile minimal \
    --component rustc-dev --component llvm-tools --component rust-src --component miri

  mkdir -p "$charon_target_dir"
  local start_from_args=()
  local item
  for item in "${start_from[@]}"; do
    start_from_args+=(--start-from "$item")
  done
  (cd "$crate_dir" && CARGO_TARGET_DIR="$charon_target_dir" charon cargo --preset=aeneas "${start_from_args[@]}" --dest-file "$llbc")

  rm -rf "$generated_dir"
  mkdir -p "$generated_dir"
  aeneas -backend lean -abort-on-error -dest "$generated_dir" "$llbc"
}

check_generated() {
  generate
  local untracked
  untracked=$(git -C "$repo_root" ls-files --others --exclude-standard -- "$generated_dir")
  if [[ -n "$untracked" ]] || ! git -C "$repo_root" --no-pager diff --exit-code -- "$generated_dir" >&2; then
    [[ -z "$untracked" ]] || printf 'コミットされていないファイル:\n%s\n' "$untracked" >&2
    echo 'コミット済みの Lean のファイルが Rust のコードと合っていません。mise run verify-lean を実行し、生成されたファイルをコミットしてください。' >&2
    exit 1
  fi
}

build() {
  local cache_mode=--try-cache
  if [[ "${1:-}" == --no-cache ]]; then
    cache_mode=--no-cache
  fi
  check_lean_version
  cd "$lean_dir"
  # Aeneas の lakefile は CI があると AeneasMeta を共有ライブラリにしない。リリースのビルド済みファイルは
  # CI なしで作られているので、CI があると trace が食い違い、Aeneas の Lean ライブラリを作り直してしまう。
  env -u CI lake exe cache get
  env -u CI lake build "$cache_mode" --wfail
}

case "${1:-all}" in
  all)
    generate
    build
    ;;
  generate) generate ;;
  check-generated) check_generated ;;
  build) build "${2:-}" ;;
  *)
    printf '使い方: %s [all|generate|check-generated|build [--no-cache]]\n' "$0" >&2
    exit 2
    ;;
esac
