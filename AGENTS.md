# エージェント向けの規則

## 重い処理は heavy-queue で順番に流す

この Mac では、重い処理を `heavy-queue` に渡し、マシン全体の順番待ちに並べて動かします。

- 重い処理は、すべて `/Users/j5ik2o/.local/bin/heavy-queue run -- <コマンド>` で包みます。cargo のビルドと試験、clippy を動かす aislop、Quint（`quint run` など）、Docker のビルドなどがこれに当たります（`quint verify`・Lean・計測とベンチは下の専用の札を使います）。
- PR 前の Rust の検査（fmt、clippy、Quint 以外のワークスペーステスト、要求の追跡、Attractor 仕様の節の照合、ツールとスクリプトの試験）は、`mise run check`（`cargo xtask check`）から流します。手元の Mac では `heavy-queue-remote-check` を通じて DGX Spark の `fraktor-rs` コンテナへ送ります（外側から `heavy-queue run` で包まないでください）。`heavy-queue-remote-check`（`c3c74e92` 以降）は、`ssh://git@j5ik2o.github.com/...` のような SSH の Host 別名でも `ssh -G` で接続先が `github.com` と分かれば Spark で流します。作業ツリーに未コミット・未追跡のファイルがあるとき、GitHub でない `origin` や `ssh -G` が接続先を返さないときは、自動で Mac の `heavy-queue` に戻って通常の札で流れます。`fraktor-rs` イメージに無い道具が要る検査（`syn-check`、Quint の MBT・`verify-model`・`mutate-model`、Lean、Aislop、`test-takt-gate-base`）は引き続き Mac の `heavy-queue` で流します。詳しくは [docs/tooling.md](docs/tooling.md) にあります。
- `quint verify`（Apalache）は `/Users/j5ik2o/.local/bin/heavy-queue run --kind apalache -- timeout 300 quint verify ...` で包みます。`mise run verify-model` と `mise run mutate-model` は、手元の Mac では `cargo xtask verify-model`・`cargo xtask mutate-model` を通じて、実行全体で `--kind apalache` の札を1枚だけ取って流します。
- Lean の実行（`lake build`・`lake env lean`・Charon・Aeneas・`mise run verify-lean`・`mise run lean-build`・`mise run lean-audit`・`mise run quint-lean itf` 等）は `/Users/j5ik2o/.local/bin/heavy-queue run --kind lean -- <コマンド>` で包みます（`fraktor-rs` と `fraktory` を合わせて Mac 全体で同時1本、ほかの種類の札や通常の札とは上限まで並んで走ります）。`scripts/verify-lean.sh`、`cargo xtask lean-audit`、`cargo xtask quint-lean`（`itf`・`controls`・`mutants`）は、手元の Mac では入口で実行全体に対して `--kind lean` の札を1枚だけ取って流します。
- 同じ種類の札（`--kind lean`・`--kind apalache`）は Mac 全体で同時1本になり、ほかの種類の札や通常の札とは上限まで並んで走ります。`--kind` と `--priority`、および `--kind` と `--exclusive` は併用できません。
- 計測とベンチには `--exclusive` を付けます。ほかに何も走っていないときに単独で動きます。
- 重い処理を列の外で、裏で流しっぱなしにしません。
- 列の状態は `/Users/j5ik2o/.local/bin/heavy-queue status` で見ます。同時数の上限の設定ファイルには触りません。
- `heavy-queue run`（特に `--kind lean`・`--kind apalache` 等の順番待ち込みの実行）を呼ぶ側のタイムアウトは、待機込みで 2 時間以上（7200 秒以上）にします。`heavy-queue` の 60 分超え昇格段（`AGED_TICKS = 3600s`）の直前に呼び出し側の 60 分（`3600000ms`）タイムアウトや短い既定タイムアウトで打ち切られると、昇格の瞬間にプロセスが終了し、並び直しで `enqueued` の時計が 0 に戻るためです。`quint verify` のコマンド内側に付ける `timeout 300` は実実行の暴走を防ぐための上限であり、外側の `heavy-queue run` の待機込みタイムアウト（2 時間以上）とは別です。
- 順番待ちの途中でプロセスを止めて同じ札を並び直しません。並び直すと `enqueued` の時計が 0 に戻り、昇格までの待ち時間がやり直しになります。
- `heavy-queue run` の中から `heavy-queue run` を呼ぶと、新しく並ばずに親の枠で動きます。ただし、通常の枠の中から `--exclusive` を付けて呼ぶとエラーで終わります。`--kind <種類>` も、親が同じ種類か `--exclusive` の枠でない限り終了コード 2 で終わります。そのため、`--exclusive`・`--kind apalache`・`--kind lean` が要る処理（`mise run verify-model`、`mise run mutate-model`、`mise run verify-lean`、`mise run lean-build`、`scripts/takt/gate.sh quint`、`scripts/takt/gate.sh qnt-mutants`、`scripts/takt/gate.sh lean` など）を外側で包むときは、外側の `heavy-queue run` に同じ札を付けます。`env -i` などで環境変数 `HEAVY_QUEUE_HELD` が引き継がれないと、親の枠で動けずに並び直し、枠が埋まっていれば自分の枠が空くのを待って止まります。
- 自分で起こした処理は、PID を指定して止めます。パターンで止めると、ほかのエージェントの処理まで止めてしまいます。
- CI（GitHub Actions）の中では heavy-queue を使いません。

### 担当の依頼文に写せる共通の文

> 手元の Mac で重い処理を流すときは `/Users/j5ik2o/.local/bin/heavy-queue` の列を通します。cargo・aislop・`quint run` は `/Users/j5ik2o/.local/bin/heavy-queue run -- <コマンド>`、`quint verify`（Apalache）は `/Users/j5ik2o/.local/bin/heavy-queue run --kind apalache -- timeout 300 quint verify ...`、Lean（`lake build`・`lake env lean`・Charon・Aeneas・`mise run verify-lean`・`mise run lean-build`・`mise run quint-lean itf` 等）は `/Users/j5ik2o/.local/bin/heavy-queue run --kind lean -- <コマンド>`（`fraktor-rs` と `fraktory` を合わせて Mac 全体で同時1本、ほかの札とは上限まで並んで走る）、計測とベンチは `--exclusive` で包みます。`--kind` と `--priority`・`--exclusive` は併用できません。`mise run verify-model`・`mutate-model`・`verify-lean`・`lean-build`・`quint-lean itf` は入口で全体1枚の種類の札を取るため、外側から包むときも同じ `--kind` を付けてください（通常の枠の中からは終了コード 2 で止まります）。`heavy-queue run` の呼び出し側タイムアウトは待機込みで 2 時間以上（7200 秒以上）にし、60 分（`3600000ms`）や短い既定タイムアウトでの打ち切り（`AGED_TICKS = 3600s` 昇格直前の終了と `enqueued` リセット）および順番待ち途中の停止・並び直しを避けてください（`quint verify` 内側の `timeout 300` は実実行の暴走防止であり、外側の待機込みタイムアウトとは別です）。CI（GitHub Actions）では heavy-queue を使わず、自分で起こした処理は PID で止めます。

Lean は、ビルドを伴わない証明ファイル1つの検査（`lake env lean <ファイル>`）も含めて、heavy-queue の外では流しません。

例外は、`mise run check`（`cargo xtask check`）、`scripts/takt/merge-pr.sh`、`scripts/takt/gate.sh`、`scripts/mutate-model-changes.sh` の入口で xtask をビルドする部分です。ここは heavy-queue で包みません。`gate.sh` 自身は cargo を包まないので、手元で流すときは入口ごと包みます（`quint` と `qnt-mutants` のゲートは `heavy-queue run --kind apalache -- scripts/takt/gate.sh <ゲート>`、`lean` は `heavy-queue run --kind lean -- scripts/takt/gate.sh lean`、そのほかは `heavy-queue run -- scripts/takt/gate.sh <ゲート>`）。理由は [docs/tooling.md](docs/tooling.md) にあります。

## ロジックは Rust に寄せる

- 中核のロジックは、できるだけ Rust に寄せ、Lean で定理証明できる形にします。プロダクトコードだけでなく、CI やローカルの検証ツールも Rust で書きます。
- sh、py、mjs は、入口と呼び出しだけの薄いものにします。新しいツールや検査を足すときも、sh や mjs に処理を書きません。
- 組み方は、[docs/tooling.md](docs/tooling.md) の3つの層（mise のタスク、xtask、判断のライブラリ）に従います。
- 判断のロジックは、Quint のモデルで不変条件を定めるところから始め、MBT、Lean の証明の順に進めます。手順は [docs/tooling.md](docs/tooling.md) の「新しいツールを足す手順」にあります。文字列の構文のように Quint で表せない規則は、PBT と Lean の証明で守ります（[docs/testing.md](docs/testing.md)）。
- ドメインモデル・型・モジュール構成は、ドメイン本来の概念と DDD の責務境界を一次基準に設計します。Lean 4 の抽出容易性（Charon / Aeneas の都合）・定理の書きやすさ・CI ビルド時間短縮（再ビルド範囲縮小）のために、ドメインモデルへ不自然な分割・人工的な中間型・薄い判定関数の切り出しを持ち込みません。
- Lean のビルド時間や CI 負荷はドメインモデルを歪めて対処せず、ツール・CI 運用側（`lake` キャッシュ、差分実行、計算資源）で吸収します。

## GPL 系と出所不明のコードを入れない

fraktory のライセンスは `MIT OR Apache-2.0` です。

- GPL・AGPL・LGPL（強いコピーレフトと弱いコピーレフト）のコードと、ライセンスや出所が分からないコードは、取り込むことも、読みながら写すことも禁止します。
- 対象は依存クレートだけではありません。コード断片、AI やコード生成器が出したコード、スクリプト、CI のワークフロー、テストのコードも含みます。
- 依存を足すか上げたら、`mise run deny-offline`（ネットワークを使うなら `mise run deny`）を流します。設定は [deny.toml](deny.toml) にあります。
- 検査で落ちた依存やコードを、自分の判断で `deny.toml` の `allow`・`exceptions` や `scanoss.json` に足しません。オーナーの判断を仰ぎます。
- 今ある例外は `colored` 3.1.1（MPL-2.0）の 1 つだけです。`quint-connect` が連れてくる dev 依存で、改変せずに使います。MPL-2.0 はファイル単位のコピーレフトなので、改変しない依存なら fraktory のコードに及びません。MPL-2.0 を `allow` には入れず、`deny.toml` の `exceptions` でこの版だけを許しています（オーナーの決定、2026-12-13）。
- cargo-deny の CI は必須の検査に入れず、毎 PR・毎 push では動かしません。関係するファイルの変更、毎日の定期実行、手動で起動します。
- SCANOSS は CI に入れません。ワークフロー（`scanoss.yml`）の起動は手動だけです。ワークフローの手動の起動も、手元の `scanoss-py` も、外部（公開の OSSKB）への送信です。オーナーか元帥が指示したときだけ流し、担当の判断では流しません。定期の実行と PR での実行は入れていません（オーナーの決定、2026-12-13）。
- 詳しい方針、検査の流し方、指示があるときに `scanoss-py` で手動スキャンする手順は [docs/license-policy.md](docs/license-policy.md) にあります。

## PR の返信

- ボットの要約・トップレベルのコメントへの返事や全体のまとめ報告は、`gh pr review <N> --comment --body` で書きます。
- レビュースレッドへの返信（修正報告および確認返信）は、対象スレッド内への返信（例: GraphQL `addPullRequestReviewThreadReply` 等）で投稿します。修正報告（`対応済み`・`対応しました`・`対処しました`・`修正済み`・`修正しました`・`直しました` で始まる返信）を伴ってレビュースレッドを解決する場合は、必ずその PR のコミット履歴（PR HEAD の祖先または force-push 前の履歴）に含まれる push 済みコミット SHA（7〜40 桁の小文字 16 進数、短縮 7 桁以上またはフル SHA）をスレッド内の返信本文へ明記してから解決します。修正を伴わない確認返信は `確認しました` など修正語以外で書き出して区別します（`merge_group` の `Check resolved threads' fix commits` はスレッド内コメントのみを検査します）。
- トップレベルで返してしまったときと、スレッドを解決した後は、PR がマージキュー外であることを確認してから `gh workflow run review-thread-resolution.yml -R ideo-plus/fraktory -f pr_number=<N>` を1回流します。トップレベルのコメントとスレッドの解決では、`Check unresolved comments` の評価が走らないためです。詳しくは [docs/takt/README.md](docs/takt/README.md) の「マージ（fraktory-merge）」と [docs/github/merge-queue.md](docs/github/merge-queue.md) にあります。

## マージキューの運用

- マージキューに入っている PR に対して、`gh workflow run review-thread-resolution.yml` を手動で実行しないでください（`workflow_dispatch` と `merge_group` は concurrency グループが分離されていますが、手動実行は PR HEAD の再評価であって進行中のキューコミット評価にならず、評価整合の乱れや再投入コストを生みます）。
- `scripts/takt/merge-pr.sh <N>` はキュー外の PR に限って使います。内部で `isInMergeQueue` を確認する前に `review-thread-resolution.yml` を起動するため、実行前に `isInMergeQueue` が `false` であることを確認してください。
- キュー内の PR を修正するときは、`mergeQueueEntry.state` の確認 → `dequeuePullRequest` でキューから外す → 修正を `push` して `headRefOid` を確認 → レビュー返信（修正報告には push 済み SHA を明記）・スレッド解決 → キュー外で `review-thread-resolution.yml` を1回実行 → 必須チェックを確認して再投入、の順を守ります。
- キュー内 PR の状態は `autoMergeRequest` や `mergeable` ではなく、`isInMergeQueue` と `mergeQueueEntry.state` で確認します。脱落・競合時は別ブランチを作らず元のブランチで直して再投入します。
- PR の投入作業は `gh pr merge <N> --auto --squash` の設定までで区切り、CI やキューの完了待ちで実行枠を占有しません。同一ファイルを触る並行 PR は `git merge-tree --write-tree` 等で事前に競合を確認し、競合する場合は1本目のマージ後に2本目を追従させます。
- キュー再編成などで消滅した古い `merge_group` 実行は `Merge Group Sweep`（`.github/workflows/merge-group-sweep.yml`）が自動キャンセルします。`Main PR CI` と `Review Thread Resolution` の `merge_group` 実行は `head_sha` と `run_attempt` で concurrency グループを分離しており、`cancel-in-progress` は `Main PR CI` の `pull_request`（`synchronize`）に限定しています。`push: main` の `CI` は `ci-push-main` で直列化されます。
- `Main PR CI` の `Fraktory CI Gate` は `ci.yml` の並列ジョブ（`Rust checks`・`Quint models`・`Veil full-state check`・`Aislop`・`Lean proofs`・`Quint model mutations`）を集約します（`pull_request` は 6 ジョブすべて、`merge_group` は `qnt-mutants` を除く 5 ジョブすべて `success` 必須）。`Veil full-state check` は「標本の定数と到達状態の範囲の全状態検査（Veil）」であり、Lean カーネル証明とは厳格に区別します。
- 詳しいルールセット構成と手順は [docs/github/merge-queue.md](docs/github/merge-queue.md) にあります。

## TAKT の外でも従う規則

TAKT の工程に渡しているコーディングの規則と設計の知識は、TAKT の外で作業するときも従います。正本は `prompts/` にあり、`.takt/facets/` はそこから生成した写しです。

- [prompts/policies/coding.md](prompts/policies/coding.md): crate の構成と、値オブジェクト（Always Valid と Domain Primitive）の規則
- [prompts/knowledge/architecture.md](prompts/knowledge/architecture.md): crate の役割と、Domain Primitive の形
- [prompts/rules/fraktory-domain-rules.md](prompts/rules/fraktory-domain-rules.md): `fraktory-domain` の必須の規約。「作業の範囲」の節は TAKT のタスクの中だけの規則です
- [prompts/policies/testing.md](prompts/policies/testing.md): 検証の手段ごとの分担

## ほかの規則のありか

規則の中身は次の文書にあります。ここには写しません。

- [docs/tooling.md](docs/tooling.md): `tools/` と `scripts/` のツールの組み方と、merge-pr と gate の移行の記録
- [docs/syn-check.md](docs/syn-check.md): syn-check で `crates` の Rust のコードに守らせる規則（再エクスポートの形、1ファイル1型など）
- [docs/requirements/README.md](docs/requirements/README.md): 要求の書き方と、タグによる追跡の検査
- [docs/lean-verification.md](docs/lean-verification.md): Charon と Aeneas で Lean に変換して証明する手順
- [docs/testing.md](docs/testing.md): テストの方針と、Quint Connect を使ったテストの準備と実行
- [docs/license-policy.md](docs/license-policy.md): GPL 系と出所不明のコードを入れない方針と、cargo-deny と SCANOSS の流し方
- [docs/git-hooks.md](docs/git-hooks.md): `main` への直接 push を止める pre-push フック
- [docs/github/merge-queue.md](docs/github/merge-queue.md): マージキューの運用規律、キュー内操作の禁止事項と修正手順
- [docs/takt/README.md](docs/takt/README.md): TAKT の workflow の置き場所とマージの工程
