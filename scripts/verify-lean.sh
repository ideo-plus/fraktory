#!/usr/bin/env bash
# Rust の crate を Charon と Aeneas で Lean に変換し、verification/lean の証明を検査する。
# mise run verify-lean から呼ぶ。aeneas、charon、lean、lake は mise.toml のタスクで固定している。
set -euo pipefail

repo_root=$(cd "$(dirname "$0")/.." && pwd)
crate_dir="$repo_root/crates/fraktory-verification-smoke"
lean_dir="$repo_root/verification/lean"
generated_dir="$lean_dir/FraktoryVerification/Generated"
charon_target_dir="$repo_root/target/charon"
llbc="$charon_target_dir/fraktory_verification_smoke.llbc"

aeneas_root=$(dirname "$(readlink -f "$(command -v aeneas)")")
expected_lean=$(<"$lean_dir/lean-toolchain")
aeneas_lean=$(<"$aeneas_root/backends/lean/lean-toolchain")
actual_lean="leanprover/lean4:v$(lean --version | sed -n 's/^Lean (version \([^,]*\),.*/\1/p')"
if [[ "$expected_lean" != "$aeneas_lean" || "$expected_lean" != "$actual_lean" ]]; then
  printf 'Lean のバージョンが揃っていません: verification/lean=%s Aeneas=%s 実行環境=%s\n' \
    "$expected_lean" "$aeneas_lean" "$actual_lean" >&2
  exit 1
fi

rust_toolchain=$(charon toolchain-version)
rustup toolchain install "$rust_toolchain" --profile minimal \
  --component rustc-dev --component llvm-tools --component rust-src --component miri

mkdir -p "$charon_target_dir"
(cd "$crate_dir" && CARGO_TARGET_DIR="$charon_target_dir" charon cargo --preset=aeneas --dest-file "$llbc")

rm -rf "$generated_dir"
mkdir -p "$generated_dir"
aeneas -backend lean -abort-on-error -dest "$generated_dir" "$llbc"

cd "$lean_dir"
lake exe cache get
lake build --wfail
