#!/usr/bin/env bash
# TAKT の workflow fraktory-domain-vo の検査ゲート。Attractor の tool Node にあたる。
#
#   scripts/takt/gate.sh <red|rust|quint|qnt-mutants|lean|mutants>
#
# 標準出力には Outcome（SUCCESS、PARTIAL_SUCCESS、RETRY、FAIL、SKIPPED）の1語だけを改行なしで書く。
# TAKT は when(context.<step>.result.stdout == "SUCCESS") で、Attractor は
# condition="context.tool.output=SUCCESS" で分岐するため。判定できなかったときだけ 0 以外で終わる。
# 検査の出力は .takt/gate-logs/<ゲート>.log に書き、標準エラーには末尾だけを出す
# （TAKT は標準出力と標準エラーの合計が 64KiB を超えると工程ごと失敗させる）。
# どのゲートも、base との差分（コミットしていない変更と未追跡のファイルを含む）で対象を決める。
set -euo pipefail

if [[ -z "${HOME:-}" ]]; then
  # TAKT は固定コマンドに HOME を渡さない。cargo、rustup、mise、gh は HOME を使う。
  HOME=$(eval printf '%s' "~$(id -un)")
  export HOME
fi

root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"
log_dir="$root/.takt/gate-logs"
mkdir -p "$log_dir"

gate=${1:-}
log="$log_dir/$gate.log"

finish() {
  local outcome=$1 reason=$2
  printf '%s: %s\n' "$gate" "$reason" >&2
  if [[ -s "$log" ]]; then
    tail -n 40 "$log" | cut -c1-300 >&2
  fi
  if [[ "$outcome" == FAIL ]]; then
    printf '%s\n%s\n%s\n' "$gate" "$log" "$reason" >"$log_dir/last-failure.txt"
  fi
  printf '%s' "$outcome"
  exit 0
}

run_logged() {
  printf '$ %s\n' "$*" >>"$log"
  "$@" >>"$log" 2>&1
}

base_commit() {
  local pattern refs hex='[0-9a-f]'
  # TAKT はタスクを origin を外した複製で動かし、基点のブランチを、複製元から fetch したときは
  # refs/takt/base/<基点> に、しなかったときは clone --branch で写した refs/heads/<基点> に置く。
  # ゴールのタスクの基点はゴールのブランチ（takt/<日時>-goal-<ゴールの ID の先頭8桁>）で、その複製に main は無い。
  # 基点の名前は固定コマンドに渡らないので、ref から決める。候補が複数あれば推測せずに止める。
  for pattern in refs/takt/base/ refs/remotes/origin/main refs/heads/main \
    "refs/heads/takt/*-goal-$hex$hex$hex$hex$hex$hex$hex$hex"; do
    if [[ "$pattern" == */ || "$pattern" == *'*'* ]]; then
      refs=$(git for-each-ref --format='%(refname)' "$pattern")
    elif git show-ref --verify --quiet "$pattern"; then
      # for-each-ref は refs/heads/main で refs/heads/main/topic にも当たるので、固定の名前は完全一致で見る。
      refs=$pattern
    else
      continue
    fi
    [[ -z "$refs" ]] && continue
    if [[ "$refs" == *$'\n'* ]]; then
      printf 'base の候補が複数ある: %s\n' "$(tr '\n' ' ' <<<"$refs")" >&2
      exit 1
    fi
    git merge-base HEAD "$refs"
    return
  done
  printf 'base（refs/takt/base/*、origin/main、main、takt/*-goal-<ID の8桁>）が見つからない\n' >&2
  exit 1
}

changed_files() {
  git diff --name-only "$base"
  git ls-files --others --exclude-standard
}

changed_matching() {
  changed_files | grep -E "$1" || true
}

write_diff() {
  local file
  git diff "$base" >"$1"
  while IFS= read -r file; do
    git diff --no-index /dev/null "$file" >>"$1" || true
  done < <(git ls-files --others --exclude-standard)
}

# Lean に変換する crate のディレクトリを、verify-lean.sh の translate の行から | でつないで返す。
lean_crate_dirs() {
  local dirs
  dirs=$(sed -n 's|^  translate \([^ ]*\) .*|\1|p' scripts/verify-lean.sh | paste -sd'|' -)
  if [[ -z "$dirs" ]]; then
    printf 'scripts/verify-lean.sh から変換する crate を読めない\n' >&2
    exit 1
  fi
  printf '%s' "$dirs"
}

failure_files() {
  # コンパイルエラーの場所（error の見出しに続く -->。warning の --> は数えない）と、パニックした場所。
  awk '/^error(\[[A-Z0-9]+\])?:/ { in_error = 1; next }
       /^warning/ { in_error = 0; next }
       in_error && /^ *--> / { sub(/^ *--> /, ""); print }' "$log"
  grep -o 'panicked at [^ ]*' "$log" | sed 's/^panicked at //' || true
}

failure_points_at_change() {
  local file failed
  failed=$(failure_files | cut -d: -f1 | sort -u)
  while IFS= read -r file; do
    case "$file" in
      *.rs) grep -qxF "$file" <<<"$failed" && return 0 ;;
      *.qnt) grep -qF "$(basename "$file")" "$log" && return 0 ;;
    esac
  done < <(changed_matching '\.(rs|qnt)$')
  return 1
}

has_mise_task() {
  mise tasks ls --no-header 2>/dev/null | awk '{print $1}' | grep -qx "$1"
}

case "$gate" in
  red | rust | quint | qnt-mutants | lean | mutants) ;;
  *)
    printf '使い方: %s <red|rust|quint|qnt-mutants|lean|mutants>\n' "$0" >&2
    exit 2
    ;;
esac

: >"$log"
base=$(base_commit)
mise trust --quiet "$root/mise.toml" >/dev/null 2>&1

case "$gate" in
  red)
    if [[ -z "$(changed_matching '\.(rs|qnt)$')" ]]; then
      finish RETRY "テストの変更がない"
    fi
    if run_logged mise exec -- cargo test --workspace --locked --no-fail-fast; then
      finish RETRY "実装の前からテストが通った。テストが何も確かめていない疑いがある"
    fi
    # 失敗すれば RED とはみなさない。失敗の場所が変更したファイルを指すときだけ RED と認める。
    if ! failure_points_at_change; then
      finish RETRY "テストは失敗したが、失敗の場所が変更したファイルを指していない。変更と関係のない理由で落ちている"
    fi
    finish SUCCESS "変更したテストが失敗した（RED）"
    ;;
  rust)
    run_logged cargo fmt --all --check || finish FAIL "cargo fmt の差分がある"
    run_logged cargo clippy --workspace --all-targets --locked -- -D warnings || finish FAIL "clippy の指摘がある"
    run_logged mise exec -- cargo test --workspace --locked || finish FAIL "テストが失敗した"
    finish SUCCESS "fmt、clippy、テストが通った"
    ;;
  quint)
    if [[ -z "$(changed_matching '\.(rs|qnt)$')" ]]; then
      finish SKIPPED "Rust と Quint の変更がない"
    fi
    run_logged mise run verify-model || finish FAIL "Quint の型検査か不変条件の検査が失敗した"
    run_logged mise run test-model || finish FAIL "Quint のモデルと Rust の照合が失敗した"
    finish SUCCESS "Quint の検査と照合が通った"
    ;;
  qnt-mutants)
    if [[ -z "$(changed_matching '\.qnt$')" ]]; then
      finish SKIPPED ".qnt の変更がない"
    fi
    if ! has_mise_task mutate-model; then
      finish FAIL ".qnt が変わったが、変異検査のタスク mutate-model が mise.toml にない"
    fi
    run_logged mise run mutate-model || finish FAIL ".qnt の変異を、宣言した action と項目で拒否できなかった"
    finish SUCCESS ".qnt の変異をすべて拒否した"
    ;;
  lean)
    lean_crates=$(lean_crate_dirs)
    if [[ -z "$(changed_matching "^($lean_crates|verification/lean)/")" ]]; then
      finish SKIPPED "Lean の検証対象（${lean_crates//|/、} と verification/lean）の変更がない"
    fi
    run_logged mise run verify-lean || finish FAIL "Lean の変換か証明の検査が失敗した"
    finish SUCCESS "Lean の証明が通った"
    ;;
  mutants)
    if [[ -z "$(changed_matching '^crates/[^/]+/src/.*\.rs$')" ]]; then
      finish SKIPPED "本番コードの変更がない"
    fi
    write_diff "$log_dir/in-diff.patch"
    status=0
    rm -rf "$log_dir/mutants.out"
    run_logged mise run mutants-diff --output "$log_dir" --in-diff "$log_dir/in-diff.patch" || status=$?
    # cargo-mutants は時間切れ（3）を見逃し（2）より優先して返すので、3 でも missed.txt を見る。
    if [[ "$status" == 3 && -s "$log_dir/mutants.out/missed.txt" ]]; then
      status=2
    fi
    case "$status" in
      0) finish SUCCESS "差分の変異をすべて見分けた" ;;
      3) finish PARTIAL_SUCCESS "見逃しはないが、時間切れの変異がある（$log_dir/mutants.out/timeout.txt）" ;;
      2) finish FAIL "テストが見分けられない変異がある（$log_dir/mutants.out/missed.txt）" ;;
      4) finish FAIL "変異させる前のテストが失敗した" ;;
      *) finish FAIL "cargo-mutants が終了コード $status で終わった" ;;
    esac
    ;;
esac
