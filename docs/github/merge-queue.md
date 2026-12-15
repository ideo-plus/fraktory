# マージキューの運用規律

`main` ブランチの保護設定と GitHub Merge Queue を使うときの手順・禁止事項を定める。TAKT の自動マージ工程（`fraktory-merge`）の詳細は [docs/takt/README.md](../takt/README.md) の「マージ（fraktory-merge）」にある。

## ルールセットと CI の役割分担

`main` ブランチは GitHub のルールセット `28901583`（[main-ruleset.json](main-ruleset.json)）とマージキューで保護している。主な設定は次のとおり。

- マージ方法は `SQUASH`、グルーピング戦略は `ALLGREEN`（同時にビルド・マージする最大件数はいずれも 2、チェックの応答期限は 60 分）
- 必須のステータスチェックは `Fraktory CI Gate` と `Check unresolved comments` の 2 つ
- 未解決のレビュースレッドが残っている PR はマージできない（`required_review_thread_resolution: true`）

CI は「PR 段を重く、`merge_group` 段を軽くする」方針で役割を分けている。

| 実行契機 | ワークフロー | 実行する主な検査 |
|----------|--------------|------------------|
| `pull_request`（`main` 宛） | `Main PR CI`（`.github/workflows/main-pr-ci.yml`） | `Rust checks`、`Quint models`、`Veil full-state check`（標本の定数と到達状態の範囲の全状態検査。Lean カーネル証明とは別系統）、`Quint model mutations`、`Aislop`、`Lean proofs`、`Fraktory CI Gate`（6 ジョブ集約） |
| `merge_group` | `Main PR CI`、`Review Thread Resolution`、`Merge Group Sweep` | 統合核（`Rust checks`、`Quint models`、`Veil full-state check`、`Lean proofs`、`Aislop`）、`Fraktory CI Gate`（5 ジョブ集約、`qnt-mutants` のみ空文字許容）、`Check resolved threads' fix commits` を含む `Check unresolved comments` 付与、消滅済みキュー実行の自動キャンセル |
| `push`（`main`） | `CI`（`.github/workflows/ci.yml`） | `Rust checks`、`Quint models`、`Veil full-state check`、`Quint model mutations`、`Aislop`、`Lean proofs` |
| 週次定期実行 | `Verification Weekly`（`.github/workflows/verification-weekly.yml`） | `Quint model mutations`・Veil 全状態検査・キャッシュなし Lean 検証を含む深い検査一式 |

`Quint model mutations` は `pull_request`、`push: main`、週次 `Verification Weekly` で必須として維持する。`merge_group` では `Quint model mutations` を起動せず、代わりに並列の `Quint models` ジョブ内で `verify-model`・`check-qnt-reserved`・軽量な変異定義整合検査（`mise run check-mutant-definitions`）を実行し、`Rust checks` 内で `formal-evidence --merge-group-base`（`pull-requests: read` 権限で該当 PR 本文を取得・Fail Closed）、`Veil full-state check` で `cargo xtask veil-changes` による対象変更時のみ全状態検査（対象外変更時も exit 0 で `outputs.check-result=success` を保証）、`Lean proofs` で `lean-build`・`lean-audit`・`quint-lean itf` を最終番兵ステップ `lean_gate` で統合して `Fraktory CI Gate` へ集約する。

### concurrency 分離・第 1 親検証・古い実行の掃除

- **`Merge Group Sweep`（`.github/workflows/merge-group-sweep.yml`）**: `merge_group`（`checks_requested`）で起動し、`cargo xtask merge-group-sweep`（判断は `crates/fraktory-tool-decision` の `workflow::sweep`）がキュー再編成（regroup）やマージ完了で `gh-readonly-queue/...` ブランチが消滅した古い `merge_group` 実行を自動キャンセルする。必須チェックではなく、GitHub API を読めない場合は何もキャンセルせずに成功終了する。
- **`Main PR CI` と `Review Thread Resolution` の concurrency 分離**: `Main PR CI` は `merge_group` を `main-pr-ci-merge-group-<head_sha>-attempt-<run_attempt>`、`pull_request` 初回を `main-pr-ci-pr-<number>`、再実行（`run_attempt != '1'`）等を `main-pr-ci-run-<run_id>-attempt-<run_attempt>` に分離し、`cancel-in-progress` は `pull_request` の `synchronize` に限定する。`Review Thread Resolution` も `merge_group` を `review-thread-resolution-merge-group-<head_sha>-attempt-<run_attempt>` へ分離し、`workflow_dispatch`・`schedule`・再実行も `run_id` と `run_attempt` で分離する（`cancel-in-progress: false`）。これにより `merge_group` 実行同士や PR 実行との衝突・誤キャンセルを防ぐ。
- **`merge_group` の第 1 親検証**: `CI`（`.github/workflows/ci.yml`）の `Verify merge group head`（`cargo xtask ci-checkout merge-group`）は、`HEAD` が `merge_group.head_sha` と一致することに加え、`git rev-list --first-parent --skip=1 HEAD` で `merge_group.base_sha` が `HEAD` の第 1 親系列上にあることを検証する（`merge_group_first_parent`）。
- **`pull_request` のテストマージ検証**: `main` が進んだ直後の `pull_request` イベントは、`pull_request.base.sha` が古い `main` のまま、テストマージの第 1 親だけが新しい `main` になることがある（#108）。`Verify pull request test merge parents`（`cargo xtask ci-checkout pull-request`）は、第 2 親が `pull_request.head.sha` と一致し、第 1 親が `pull_request.base.sha` と同じか、そこから第 1 親系列を進んだ `main`（`refs/remotes/origin/main` の第 1 親系列）上のコミットであれば通す（`test_merge`）。通したテストマージの第 1 親を `outputs.base` に書き、base と比べる後ろの `syn-check-guard` と `formal-evidence` はイベントの古い base ではなくこれと比べる（#173）。古い base と比べると、`main` の前進分をこの PR の変更と取り違えて偽の失敗をするためである。そのため、`main` の前進で起きるこれらの失敗を `update-branch` で避ける必要はない。
- **`push: main` の直列化**: `CI` の `push: main`（初回 `run_attempt == '1'`）は `ci-push-main` グループで `cancel-in-progress: false` のまま直列化する。GitHub Actions は 1 つの concurrency グループにつき「実行中 1 件＋待機中 1 件」までを保持する仕様のため、短時間に 3 件以上の push が続いても実行中の検査は中断されず、待機中の 1 件だけが最新の push で置き換わる。`workflow_call`・`workflow_dispatch`・再実行（`run_attempt != '1'`）は `ci-run-<run_id>-attempt-<run_attempt>` へ分離され、`ci-push-main` や PR 実行に干渉しない。

## 解決済みスレッドの修正コミット SHA 規則

`merge_group` 時の `Review Thread Resolution`（`.github/workflows/review-thread-resolution.yml`）は、`merge-group-review` と並行して `Check resolved threads' fix commits`（`fix-commits` ジョブ、`cargo xtask check-thread-fix-commits --require-sha-since 2026-12-09T02:00:00Z`）を実行する。`merge-group-status` は `merge-group-pr`・`merge-group-review`・`fix-commits` の 3 ジョブがすべて成功したときだけ、必須チェック `Check unresolved comments` に `success` を載せる（Fail Closed）。

- **修正報告を伴って解決する場合**: `Check resolved threads' fix commits` は対象レビュースレッド内の返信コメントのみを検査するため、修正報告は必ず対象スレッド内への返信（例: GraphQL `addPullRequestReviewThreadReply` 等）で投稿する。人間の返信が `対応済み`・`対応しました`・`対処しました`・`修正済み`・`修正しました`・`直しました` のいずれかで始まる場合、PR HEAD まで（PR HEAD の祖先および force-push 前の履歴を含む）に push 済みのコミット SHA（7〜40 桁の小文字 16 進数、短縮 7 桁以上またはフル SHA。`_` や `-` に隣接しない形式）をスレッド内の返信本文へ明記してからスレッドを解決する。実在する未 push コミットの引用、有効な push 済み SHA が 1 つも無く存在しない SHA のみを引用した場合、およびカットオフ日時（`2026-12-09T02:00:00Z`）以降で SHA 未記載の修正報告は失敗になる。一方、1 つの返信に複数の SHA が書かれている場合、実在する未 push コミットを含まず少なくとも 1 つが有効な push 済み SHA であれば、他に存在しない SHA が混ざっていても通過する（同一スレッド内の後続の人間返信が有効な push 済み SHA のみを引用して補完した場合も救済される）。
- **修正を伴わない確認返信の場合**: 仕様確認・質問への回答・対応不要の説明などコード修正を伴わない返信は、`確認しました` など上の修正語以外で書き出し、修正報告と区別する。

## PR の投入と待機しない運用

PR を出す作業は、実装、手元での軽い検査（`mise run check`）、`push`、PR の整備、そして `gh pr merge <N> --auto --squash` の設定（独立レビューを通した後に有効化する場合はその有効化）までで区切る。CI やマージキューの完了を待って実行枠を占有しない。

キューに入っている PR では、GitHub GraphQL API の `autoMergeRequest` が `null`、`mergeable` が `UNKNOWN` になることがある。競合やキュー内の状態を確認するときは、これらを見ずに `isInMergeQueue` と `mergeQueueEntry.state`（`UNMERGEABLE` 等）を直接参照する。

```sh
gh api graphql -f query='
  query($owner: String!, $repo: String!, $number: Int!) {
    repository(owner: $owner, name: $repo) {
      pullRequest(number: $number) {
        headRefOid
        isInMergeQueue
        mergeQueueEntry { state }
      }
    }
  }' -f owner=ideo-plus -f repo=fraktory -F number=<N>
```

キューから脱落したときや競合が起きたときは、別のブランチを増やさず、元のブランチで修正して再投入する。

## キュー内操作の禁止事項

### キュー内 PR への `review-thread-resolution.yml` 手動実行は禁止

マージキューに入っている PR に対して `gh workflow run review-thread-resolution.yml` を手動で起動してはならない。現在は `workflow_dispatch` と `merge_group` の concurrency グループを分離しているため直接競合はしないが、手動実行は PR HEAD の再評価であって進行中の `merge_group` コミットの評価にはならず、キュー内評価との不整合や不要な再評価・再投入コストを生む。

### `scripts/takt/merge-pr.sh` はキュー外 PR に限って使う

`scripts/takt/merge-pr.sh <N>` はキューに入っていない PR にだけ実行する。内部の判断ロジック（`crates/fraktory-tool-decision/src/merge_pr/decide.rs` の `merge_pr::decide`）は、`isInMergeQueue` を読む前に `review-thread-resolution.yml` の再評価を起動するため、すでにキューにある PR へ実行すると上の禁止事項に触れる。

実行前に上の GraphQL クエリで `isInMergeQueue` が `false` であることを確認する。

## キュー内 PR を修正する手順

すでにマージキューに入っている PR へ修正やレビュー対応を入れるときは、次の順で進める。

1. `mergeQueueEntry.state` を確認する。
2. GraphQL の `dequeuePullRequest` で PR をキューから外す。
3. 修正コミットを `push` し、リモートの `headRefOid` が期待する SHA に更新されたことを確認する。
4. レビューへの返信と未解決スレッドの解決を行う。各レビュースレッドへの返信は対象スレッド内への返信（例: GraphQL `addPullRequestReviewThreadReply` 等）で投稿し、修正報告を伴う場合は push 済みコミット SHA を明記、修正を伴わない確認返信は `確認しました` などで区別してからスレッドを解決する。ボットの要約・トップレベルのコメントへの返信や全体のまとめ報告は `gh pr review <N> --comment --body` を使う。PR がキュー外にあるうちに、`gh workflow run review-thread-resolution.yml -R ideo-plus/fraktory -f pr_number=<N>` を 1 回だけ実行する。
5. `Check unresolved comments` と必須 CI の通過を確認したうえで、`gh pr merge <N> --auto --squash` または GraphQL の `enqueuePullRequest` でキューへ再投入する。

## 並行 PR の事前競合確認

同じファイル（特に `models/`、`crates/fraktory-tool-decision/`、`verification/lean/FraktoryVerification/Generated/FraktoryToolDecision.lean`）を変更する複数の PR を並行して進めるときは、キューへ投入する前に `git merge-tree --write-tree` などで競合の有無を確かめる。

```sh
git merge-tree --write-tree --merge-base=origin/main <branch-a> <branch-b>
```

終了コードが 0 以外で競合が出る場合は、2 本を同時にキューへ入れない。1 本目のマージが `main` に反映されてから、2 本目を `main` に追従させて投入する。
