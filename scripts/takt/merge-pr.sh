#!/usr/bin/env bash
# TAKT の workflow fraktory-merge のマージ工程。PR をマージする。Attractor の tool Node にあたる。
#
#   scripts/takt/merge-pr.sh [--dry-run] [<PR 番号>]
#
# PR 番号を渡さなければ、今のブランチの PR を、その HEAD が手元の HEAD と一致するときだけマージする（TAKT はこちら）。
# PR 番号を渡すと、ブランチ名や手元の HEAD に関係なくその PR を読み、読んだ PR の HEAD に固定してマージする。
#
# 標準出力には Outcome（SUCCESS、PARTIAL_SUCCESS、RETRY、FAIL）の1語だけを改行なしで書き、理由は標準エラーに書く。
#   SUCCESS          マージした（MERGED を確かめた）
#   PARTIAL_SUCCESS  自動マージを設定したか、マージキューに入れた（すでにキューにあった）。マージはまだ終わっていない
#   RETRY            必須のチェックがまだ終わっていないか、まだ無い。再評価が期限までに終わらないか、
#                    取り消された。再評価の実行が作られた後にコメントやレビューが付いた
#   FAIL             PR を読めない、必須のチェックが通っていない、未解決のレビュースレッドがある、
#                    再評価を起こせないか、再評価で未返信のコメントが見つかった、HEAD が食い違う、
#                    マージかマージキューへの投入を拒否された
# --dry-run は再評価までを行ってマージの前で止まり、確認の結果だけを返す。引数の誤りは Outcome を書かずに
# 終了コード 2 で止まる。
# 再評価の実行を読む間隔は MERGE_PR_REEVAL_POLL_SECONDS（既定 5）、待つ期限は MERGE_PR_REEVAL_TIMEOUT_SECONDS
# （既定 240）で変えられる。どちらも単位を付けない秒数で渡す（間隔は 0.5 のような小数でもよい。期限は整数）。
# 期限は dispatch の前から測る。dispatch の直後に GitHub がまだ実行を返さない（404）ときも、この期限の中で読み直す。
# 期限に上限は設けていない。TAKT の merge 工程は 300 秒で止まるので、TAKT では既定のまま使う。
#
# Check unresolved comments は次に review-thread-resolution が走るまで前の結果のまま残るので、success でも
# その後に付いたコメントを見ていないことがある。そこでマージの直前に review-thread-resolution.yml を
# workflow_dispatch（pr_number と wait_for_other_checks=false）で起こし、その実行の結論で判定する。
# 同じ context には別の実行も書き込むので、status ではなく、起こした実行の結論を見る。
# 実行は dispatch の後に作られるので、評価はその作成時刻より後になる。作成時刻より後に付いた（編集された）
# コメントやレビューがあれば RETRY にする。次の回は新しい実行を起こし、その作成時刻はそのコメントより後に
# なるので、再評価を起こさないコメント（GITHUB_TOKEN で投稿したものなど）があっても RETRY は終わる。
# dispatch には gh の認証に actions の書き込み権限が要る。
#
# 判断は crates/fraktory-tool-decision の merge_pr::decide に、GitHub を読んで動かす部分は xtask の merge-pr に
# ある。このファイルは xtask の merge-pr を動かすだけの入口で、上の引数、出力、終了コードの約束を保つ。
# 組み方は docs/tooling.md にある。
#
# base にマージキューがあれば、GraphQL の enqueuePullRequest で HEAD を固定してキューに入れ、gh pr merge は使わない。
# キューのある base では gh pr merge は自動マージを頼み、GitHub が PR をマージできないと見ると、自動マージが
# 付いたままキューに入らずに残るため（#65）。キューが無ければ gh pr merge --auto を試し、拒否されたら
# --match-head-commit で HEAD を固定した通常のマージに落とす。どの経路でも、最後に PR がキューにあれば
# PARTIAL_SUCCESS を返す。先に必須のチェックと未解決のレビュースレッドを確かめる（自動マージが無効な場では
# --auto がすぐマージすることがあるため）。
set -euo pipefail

if [[ -z "${HOME:-}" ]]; then
  # TAKT は固定コマンドに HOME を渡さない。gh と cargo は HOME の下の認証情報と道具を使う。
  HOME=$(eval printf '%s' "~$(id -un)")
  export HOME
fi

# xtask はワークスペースの中でビルドし（rust-toolchain.toml と .cargo/config.toml がワークスペースの版で効く）、
# gh と git が呼び出し元のリポジトリを見るように、作業ディレクトリを変えずに動かす。
repo_root=$(cd "$(dirname "$0")/../.." && pwd)
(cd "$repo_root" && CARGO_TARGET_DIR="$repo_root/target" cargo build --quiet --locked --package xtask)
exec "$repo_root/target/debug/xtask" merge-pr "$@"
