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
| `pull_request`（`main` 宛） | `Main PR CI`（`.github/workflows/main-pr-ci.yml`） | `Rust and Quint`、`Quint model mutations`、`Aislop`、`Lean proofs`、`Fraktory CI Gate` |
| `merge_group` | `Main PR CI`、`Review Thread Resolution` | 統合核（`Rust and Quint`、`Lean proofs`、`Aislop`）、`Fraktory CI Gate`、キューコミットへの `Check unresolved comments` 付与 |
| `push`（`main`） | `CI`（`.github/workflows/ci.yml`） | `Rust and Quint`、`Quint model mutations`、`Aislop`、`Lean proofs` |
| 週次定期実行 | `Verification Weekly`（`.github/workflows/verification-weekly.yml`） | `Quint model mutations` を含む深い検査一式 |

`Quint model mutations` は `pull_request`、`push: main`、週次 `Verification Weekly` で必須として維持する。`merge_group` では `Quint model mutations` を起動せず、代わりに `Rust and Quint` 内で軽量な変異定義整合検査（`mise run check-mutant-definitions`）、`check-qnt-reserved`、`formal-evidence --merge-group-base`（`pull-requests: read` 権限で該当 PR 本文を取得・Fail Closed）を必須実行し、`Lean proofs` では `lean-build`・`lean-audit`・`quint-lean itf` を最終番兵ステップ `lean_gate` で統合して `Fraktory CI Gate` へ集約する。

## PR の投入と待機しない運用

PR を出す作業は、実装、手元または Spark での検証、`push`、PR の整備、そして `gh pr merge <N> --auto --squash` の設定（独立レビューを通した後に有効化する場合はその有効化）までで区切る。CI やマージキューの完了を待って実行枠を占有しない。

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

マージキューに入っている PR に対して `gh workflow run review-thread-resolution.yml` を手動で起動してはならない。`merge_group` の評価と concurrency group で競合し、キュー全体を詰まらせる原因になる。

### `scripts/takt/merge-pr.sh` はキュー外 PR に限って使う

`scripts/takt/merge-pr.sh <N>` はキューに入っていない PR にだけ実行する。内部の判断ロジック（`crates/fraktory-tool-decision/src/merge_pr/decide.rs` の `merge_pr::decide`）は、`isInMergeQueue` を読む前に `review-thread-resolution.yml` の再評価を起動するため、すでにキューにある PR へ実行すると上の禁止事項に触れる。

実行前に上の GraphQL クエリで `isInMergeQueue` が `false` であることを確認する。

## キュー内 PR を修正する手順

すでにマージキューに入っている PR へ修正やレビュー対応を入れるときは、次の順で進める。

1. `mergeQueueEntry.state` を確認する。
2. GraphQL の `dequeuePullRequest` で PR をキューから外す。
3. 修正コミットを `push` し、リモートの `headRefOid` が期待する SHA に更新されたことを確認する。
4. レビューへの返信（ボットの要約やトップレベルのコメントへの返信も含め、`gh pr review <N> --comment --body` を使う）と未解決スレッドの解決を行う。PR がキュー外にあるうちに、`gh workflow run review-thread-resolution.yml -R ideo-plus/fraktory -f pr_number=<N>` を 1 回だけ実行する。
5. `Check unresolved comments` と必須 CI の通過を確認したうえで、`gh pr merge <N> --auto --squash` または GraphQL の `enqueuePullRequest` でキューへ再投入する。

## 並行 PR の事前競合確認

同じファイル（特に `models/`、`crates/fraktory-tool-decision/`、`verification/lean/FraktoryVerification/Generated/FraktoryToolDecision.lean`）を変更する複数の PR を並行して進めるときは、キューへ投入する前に `git merge-tree --write-tree` などで競合の有無を確かめる。

```sh
git merge-tree --write-tree --merge-base=origin/main <branch-a> <branch-b>
```

終了コードが 0 以外で競合が出る場合は、2 本を同時にキューへ入れない。1 本目のマージが `main` に反映されてから、2 本目を `main` に追従させて投入する。
