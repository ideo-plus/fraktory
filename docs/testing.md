# Quint Connect を使ったテスト

Quint Connect は、Quint のモデルから生成した操作列を Rust で再生し、各操作後の状態が一致するかを検証するテスト用ライブラリです。

## テストの方針

例のテストと PBT（proptest）だけで済ませず、参照モデルを書けるところでは MBT（Quint Connect）も使います。

テストが壊れた版を見分けるかは、変異の検査で確かめることも考えます。`.qnt` の変異検査（後述の「モデルの変異検査」）は、Quint の不変条件と MBT が壊したモデルを見分けるかを確かめます。cargo-mutants は、テストが本番コードの変更を見分けるかを確かめます。TAKT の検査ゲートでは、`mise run mutants-diff` で差分に当たる変異だけを流します。

重い検査は、通常の CI と起動のタイミングを分けます。`ci.yml` では、標本の定数と到達状態の範囲の全状態検査（Veil）と `.qnt` の変異検査を並列ジョブに分離し、PR 等では関係するファイルが変わったときだけ動かします（`Quint model mutations` は `merge_group` では起動せず、PR・`main` への push・週次で担保します）。ランダム種の MBT、キャッシュなしの Lean 検証、および `quint-lean-mutants` などの深い検査は週1回の検査（`verification-weekly.yml`）で動かしています。

手段ごとの分担（何をどの手段で守るか）は、TAKT の policy の正本 `prompts/policies/testing.md` にあります。

## 準備と実行

リポジトリのルートで、mise を使って Node.js と Quint をインストールします。使用するバージョンは `mise.toml` に指定しています。Rust は `rust-toolchain.toml` に従って安定版を使用します。

```sh
mise trust
mise install
mise run test-model
```

`test-model` は `check-model`（15 件の `.qnt` の型検査）のあとに、14 件の Rust の結合テスト（MBT）を実行します。ワークスペース全体のテストは次のコマンドで実行できます。

```sh
mise exec -- cargo test --workspace --locked
```

### Quint モデル・MBT・変異検査スイート一覧

`mise.toml`・`models/`・`xtask/src/quint_verify.rs` で管理している現行スイートは次の 14 モデル（型検査対象は参照専用の `models/attractor/types.qnt` を含め 15 ファイル、Apalache 検査は 15 件、変異検査定義は 9 件）です。

| モデル | MBT スイート（`test-model` / `test-model-random`） | Apalache 不変条件検査（`verify-model`） | 変異検査定義（`mutate-model`） |
| --- | --- | --- | --- |
| `models/attractor/value_rules.qnt`（`types.qnt` を参照） | `fraktory-domain` `value_rules_mbt`（種 `42`・32×16 / 200×32） | `valueRulesInvariant`（`--max-steps 5`、別途標本の定数と到達状態の範囲の全状態検査（Veil）） | `models/attractor/value_rules.mutants.json` |
| `models/tooling/gate.qnt` | `fraktory-tool-decision` `gate_mbt`（種 `42`・32×16 / 200×32） | `gateInvariant`（`--max-steps 5`）、`gateInductive`（`--inductive-invariant`） | `models/tooling/gate.mutants.json` |
| `models/tooling/mutate_model.qnt` | `fraktory-tool-decision` `mutate_model_mbt`（種 `42`・32×16 / 200×32） | `mutateModelInductive`（`--inductive-invariant`） | `models/tooling/mutate_model.mutants.json` |
| `models/tooling/merge_pr.qnt` | `fraktory-tool-decision` `merge_pr_mbt`（種 `42`・32×16 / 200×32） | `mergePrInvariant`（`--max-steps 5`） | なし |
| `models/tooling/workflow.qnt` | `fraktory-tool-decision` `workflow_mbt`（種 `42`・32×16 / 200×16） | `workflowInvariant`（`--max-steps 1`） | なし |
| `models/tooling/workflow_ops.qnt` | `fraktory-tool-decision` `workflow_ops_mbt`（種 `42`・32×16 / 200×16） | `workflowOpsInvariant`（`--max-steps 1`） | なし |
| `models/tooling/workflow_ci.qnt` | `fraktory-tool-decision` `workflow_ci_mbt`（種 `42`・32×16 / 200×16） | `workflowCiInvariant`（`--max-steps 1`） | なし |
| `models/tooling/workflow_gate_veil.qnt` | `fraktory-tool-decision` `workflow_gate_veil_mbt`（種 `42`・32×16 / 200×16） | `workflowGateVeilInvariant`（`--max-steps 1`） | `models/tooling/workflow.mutants.json` |
| `models/tooling/security_weekly.qnt` | `fraktory-tool-decision` `security_weekly_mbt`（種 `42`・32×32 / 200×32） | `securityWeeklyInvariant`（`--max-steps 1`） | なし |
| `models/tooling/local_gate.qnt` | `fraktory-tool-decision` `local_gate_mbt`（種 `42`・32×32 / 200×32） | `localGateInvariant`（`--max-steps 1`） | `models/tooling/local_gate.mutants.json` |
| `models/tooling/bug_pr_mbt.qnt` | `fraktory-tool-decision` `bug_pr_mbt_mbt`（種 `42`・32×32 / 200×32） | `bugPrMbtInvariant`（`--max-steps 1`） | `models/tooling/bug_pr_mbt.mutants.json` |
| `models/tooling/thread_fix_commits.qnt` | `fraktory-tool-decision` `thread_fix_commits_mbt`（種 `42`・64×32 / 200×32） | `threadFixCommitsInvariant`（`--max-steps 1`） | `models/tooling/thread_fix_commits.mutants.json` |
| `models/tooling/req_trace.qnt` | `fraktory-tool-decision` `req_trace_mbt`（種 `0x11206`・40×25 / 200×30） | `reqTraceInvariant`（`--max-steps 1`） | `models/tooling/req_trace.mutants.json` |
| `models/tooling/quint_lean.qnt` | `fraktory-tool-decision` `quint_lean_mbt`（種 `0x11207`・40×25 / 200×30） | `quintLeanInvariant`（`--max-steps 1`） | `models/tooling/quint_lean.mutants.json` |

## GitHub Actions で実行する検査

`main` への変更提案（`pull_request` の `opened`・`synchronize`・`reopened`）およびマージキュー（`merge_group` の `checks_requested`）では、`main-pr-ci.yml`（`Main PR CI`）が `ci.yml`（`CI`）を呼び出し、並列 6 ジョブの結果を `Fraktory CI Gate`（`cargo xtask ci-gate`）へ集約します。`pull_request` では 6 ジョブすべて、`merge_group` では `Quint model mutations`（`qnt-mutants`）を除く 5 ジョブすべてが `success` であることが必須です。全 6 ジョブに 80% 時間枠マージン警告（`cargo xtask ci-time-margin`）を配置し、`workflow_dispatch` の `inputs.jobs` で単一ジョブの手動実行もできます（ワークフロー全体の詳細は [tooling.md](tooling.md) を参照してください）。

| ジョブ名（ID / timeout） | 主な検査内容 |
| --- | --- |
| `Rust checks`（`check` / 18 分） | pre-push フックの試験（[git-hooks.md](git-hooks.md)）、`ci-checkout`（PR テストマージと `merge_group` 第 1 親検証）、TAKT 生成物・ゲート・マージ・変異変更判定・Review Thread Resolution トリガーの各テスト、`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`no_std` クロスビルド検査（`fraktory-domain`・`fraktory-tool-decision`・`quint-lean` の `thumbv7em-none-eabi`）、syn-check 全 11 規則の負の対照と抑制禁止・base 差分検査（`cargo xtask syn-check-guard`、[syn-check.md](syn-check.md)）、要求トレーサビリティ負の対照と検査（`mise run trace-requirements`）、Attractor 仕様節照合（`mise run check-attractor-spec-sections`）、形式検証証跡検査（`cargo xtask formal-evidence`）、ワークスペース全体のテスト（`cargo test --workspace --locked`、MBT 14 スイートを含む） |
| `Quint models`（`quint` / 15 分） | `mise run verify-model`（15 ファイルの型検査と 15 件の Apalache 不変条件検査。GitHub Actions 上では既定 3 並列）、`cargo xtask check-qnt-reserved`（`val invariant` 予約語衝突の拒否）、`mise run check-mutant-definitions`（`models/` 配下の全 9 件の `*.mutants.json` の構文・対象一致・変異後 `quint typecheck`） |
| `Veil full-state check`（`veil` / 35 分） | `models/attractor/value_rules.qnt`（参照先の `models/attractor/types.qnt` を含む）の `valueRulesInvariant` を対象とした、標本の定数と到達状態の範囲の全状態検査（Veil、`cargo xtask veil-check`、Lean `v4.35.0`・mathlib なし）。ジョブ内の `cargo xtask veil-changes` で対象ファイルの変更を判定し、`pull_request`・`merge_group` で対象外変更のときだけスキップして終了コード 0（`outputs.check-result=success`）で閉じ、`push`・`workflow_dispatch`・base 不明時は Fail Closed で実行する。これは標本の定数と到達状態の範囲の全状態検査（Veil）であり、Lean カーネル証明とは厳格に区別する |
| `Quint model mutations`（`qnt-mutants` / 55 分） | `merge_group` を除いて起動し、`scripts/mutate-model-changes.sh` で関係するファイルの変更を判定したうえで `mise run mutate-model`（全 9 件の `*.mutants.json`）を実行する |
| `Aislop`（`aislop` / 15 分） | `npm ci --ignore-scripts` と `npm run check:aislop` によるコード検査 |
| `Lean proofs`（`lean` / 30 分） | `cargo xtask lean-changes` で変更を判定し、`mise run quint-lean check`、`mise run verify-lean check-generated`、`mise run lean-build`、`mise run lean-audit`、`mise run quint-lean itf` を実行し、最終番兵ステップ `lean_gate` で合否を統合する（[lean-verification.md](lean-verification.md)） |

依存のライセンスの検査（`Cargo Deny`、cargo-deny）は、この必須の検査とは別のワークフローです。毎 PR では動かず、関係するファイルを変えた PR、毎日の定期実行、手動で起動します。コード断片の検査（`SCANOSS`）は CI に入れていません。外部（公開の OSSKB）への送信なので、メンテナが指示したときだけ手動で起動します。流し方は [license-policy.md](license-policy.md) にあります。

Aislop の検査を手元で実行するには、`mise install` のあとに次を実行します。

```sh
mise exec -- npm ci --ignore-scripts
mise exec -- npm run check:aislop
```

Aislop が依存する `tar` は、既知の脆弱性を修正した版に固定しています。

## Attractor の値オブジェクトのテスト

`fraktory_domain::attractor` の値オブジェクトは、次の3つで検査します。設計は [attractor-vo-enums.md](design/attractor-vo-enums.md)（enum の5つ）、[attractor-vo-numbers.md](design/attractor-vo-numbers.md)（`EdgeWeight`、`MaxRetries`、`Timeout`）、[attractor-vo-node-id.md](design/attractor-vo-node-id.md)（`NodeId`）にあります。

- `crates/fraktory-domain/tests/` の型ごとのファイル（`shape.rs` など。名前の表で受理する7つの型は、名前の補助を共有するため `tests/names/` にまとめている）は、例のテストと proptest による性質のテストです。`parse` と `Display` の往復、名前の表にない文字列の拒否、任意の文字列でパニックしないことを確かめます。数値の3つ（`edge_weight.rs`、`max_retries.rs`、`timeout.rs`）では、先頭の0や符号の書き方を変えた文字列の受理、1か所だけ壊した文字列の拒否の理由、範囲の外の値の拒否、`Timeout` の値の往復と一番大きい単位での書き戻しも確かめます。`node_id.rs` では、規則に合う文字列の受理と同じ文字列への書き戻し、先頭の文字と途中の文字の拒否の理由と位置（0 から数えた文字の位置）を、範囲の両端とすぐ外の文字、ASCII でない文字で確かめます。テストの側の規則の判定は、本番がバイトで検査するのと独立に、`char` 単位で書いています。proptest が失敗した入力を保存する `crates/fraktory-domain/proptest-regressions/` はコミットします。
- `models/attractor/types.qnt` は、値オブジェクトに対応する Quint の型です。`NodeId` は `str` の型だけを置き、規則はモデルに持ちません。Quint は文字列を等しいかしか比べられないためで、規則はプロパティベーステストと Lean の証明（[lean-verification.md](lean-verification.md)）で守ります。
- `models/attractor/value_rules.qnt` は、次の規則の参照モデルです。`crates/fraktory-domain/tests/value_rules_mbt.rs` の `Driver` が、モデルの選んだ綴りを必ず本番の `parse` に通し、その結果をモデルの状態と照合します。
  - Shape から組み込みの handler への対応（仕様 §2.8）。`Shape::parse`、`Shape::handler_type`、`Display` と照合します。
  - node の `type` 属性による `shape` 由来 handler の上書き（仕様 §2.6、§2.8）。`Shape::parse`、`HandlerType::resolve_str`、`Display` と照合します。
  - MaxRetries から総実行回数（試す回数 + 1）。`MaxRetries::parse` と `total_attempts` と照合します。
  - Timeout の量×単位からミリ秒（u64 を超えれば `Err(Overflow)`）。`Timeout::parse` と `millis` と照合します。各単位の上限ちょうどと上限 + 1 の綴りを含みます。
  - EdgeWeight の比較。`EdgeWeight::parse` と `Ord::cmp` と照合します。

Quint には整数を文字列にする関数がないので、モデルは綴りから値への表を持ち、規則は表の値で計算します。照合に使う Quint の Rust の評価器は i64 の範囲の外の整数を扱えない（リテラルは `QNT600`、演算は `QNT601` で止まる）ため、u64 の量とミリ秒は上位と下位の32ビットに分けて持ちます。

照合のテストは乱数の種を `42` に固定し、32本の操作列を最大16ステップずつ生成します。この設定で、3つの表の綴りがすべて1回以上選ばれます。

```sh
QUINT_VERBOSE=1 mise run test-model
```

`QUINT_VERBOSE=1` を指定すると、再生した操作と非決定的に選んだ値を表示します。

週1回の検査では、種をランダムにして200本の操作列を照合します。手元で実行するには次を使います。失敗したときは、ログに出た種を `QUINT_SEED` に指定すると再現できます。

```sh
mise run test-model-random
QUINT_SEED=0x2da5ed42 mise run test-model-random
```

## 検査ゲートの判断のテスト

TAKT の検査ゲート（`scripts/takt/gate.sh`）の判断は、`crates/fraktory-tool-decision` の `gate` モジュールにあります。組み方は [tooling.md](tooling.md) にあります。次の4つで検査します。

- `models/tooling/gate.qnt` は判断の参照モデルです。差分から各ゲートの対象を決める規則、検査の結果から Outcome を決める規則、標準エラーに出す量、`scripts/verify-lean.sh` の translate の行の読み方を持ちます。パスと translate の行は、値の規則と同じく、綴りから構造への表で持ちます。`crates/fraktory-tool-decision/tests/gate_mbt.rs` の `Driver` が、モデルの選んだ綴りと検査の結果を判断の関数に渡し、ゲートの名前、対象の有無、Outcome、理由、標準エラーのバイト数をモデルの状態と照合します。種は `42` に固定し、32本の操作列を最大16ステップずつ生成します。
- `crates/fraktory-tool-decision/tests/gate.rs` は、例のテストと、モデルの不変条件と同じ性質の proptest です。
- `crates/fraktory-tool-decision/tests/gate_shell.rs` は、#54 で移す前の `gate.sh` が使っていたコマンド（`grep -E`、`sed`、`tail | cut`、`awk`）を C ロケールで動かし、同じ入力で判断の関数と結果が一致することを proptest で確かめます。TAKT は固定コマンドに `LANG` を渡さないので、C ロケールが TAKT での動き方です。
- `xtask/tests/gate.rs` は、`mise` と `cargo` をスタブに差し替えて `cargo xtask gate` を一時リポジトリで動かし、標準出力の1語、ログ、`last-failure.txt`、終了コード、標準エラーの量を確かめます。

## 変異検査の判断のテスト

`.qnt` の変異検査（`cargo xtask mutate-model`）と、CI でそれを走らせるかの判定（`scripts/mutate-model-changes.sh` が呼ぶ `cargo xtask mutate-model-changes`）の判断は、`crates/fraktory-tool-decision` の `mutate_model` モジュールにあります。組み方は [tooling.md](tooling.md) にあります。次の4つで検査します。

- `models/tooling/mutate_model.qnt` は判断の参照モデルです。変異を拒否できたと数える判定と自己検査の対照、置き換え元がちょうど1か所に当たることの確認、cargo test の出力から最初の食い違いを読む処理、CI で走らせるかの判定を持ちます。置き換え元の文、出力の行、変更したファイルのパスは、綴りから答えへの表で持ちます。`crates/fraktory-tool-decision/tests/mutate_model_mbt.rs` の `Driver` が、モデルの選んだ宣言と観測、綴りを判断の関数に渡し、判定、対照の判定、数えた回数、読んだ action と項目、走らせるかと理由をモデルの状態と照合します。種は `42` に固定し、32本の操作列を最大16ステップずつ生成します。
- `crates/fraktory-tool-decision/tests/mutate_model.rs` は、例のテストと、モデルの不変条件と同じ性質の proptest です。
- `crates/fraktory-tool-decision/tests/mutate_model_oracles.rs` は、#73 で移す前の振る舞いと比べます。`mutate-model.mjs` の `firstMismatch` と `countOccurrences` を node で動かし、生成した400の出力で `MismatchAt::read` と `Occurrence::of` の結果が一致することを確かめます。JavaScript の `\s` の空白と、`^` の行の区切り（U+2028 など）も生成に含めます。また、一時リポジトリで `git diff --name-only` に前と同じ形の pathspec を渡し、生成した300のパスで `relevant` の結果が一致することを確かめます。
- `mise run test-mutate-model-changes`（`scripts/test-mutate-model-changes.sh`）は、一時リポジトリで変更を1つずつコミットし、入口の `scripts/mutate-model-changes.sh` が走らせるか飛ばすかを、変更したファイルとイベントごとに確かめます。

## マージ工程の判断のテスト

TAKT のマージ工程（`scripts/takt/merge-pr.sh`）の判断は、`crates/fraktory-tool-decision` の `merge_pr` モジュールにあります。組み方は [tooling.md](tooling.md) にあります。次の4つで検査します。

- `models/tooling/merge_pr.qnt` は判断の参照モデルです（#65、#61）。観測の答えから、判断が求める観測の列、固定する HEAD、理由、Outcome を決める規則と、再評価の実行を1回読んだ後に読み直すかを決める規則（`RunWait::after`）を持ちます。答えの種類は Rust の列挙型の構成子と同じ綴りの文字列で持ちます。`crates/fraktory-tool-decision/tests/merge_pr_mbt.rs` の `Driver` が、モデルの選んだ答えで `decide` を最後まで進め、求めた観測の列、固定した HEAD、理由、Outcome と、待ちの結果と読み取りの回数をモデルの状態と照合します。答えを独立に選ぶとマージの前の検査をすべて通る組はほとんど選ばれないので、モデルは半分の手で、マージの前の答えを通るものから選びます。種は `42` に固定し、32本の操作列を最大16ステップずつ生成します。
- `crates/fraktory-tool-decision/tests/merge_pr.rs` は、例のテストと、モデルの不変条件と同じ性質の proptest です。
- `xtask/tests/merge_pr.rs` は、`gh` をスタブに差し替えて `cargo xtask merge-pr` を動かし、判断が求めた HEAD がそのまま `gh pr merge --match-head-commit` と `enqueuePullRequest` の `expectedHeadOid` に渡ることを確かめます。
- `scripts/takt/test-merge-pr.sh` は、`gh` のスタブで PR の状態ごとの Outcome とマージの呼び出しを確かめます。マージキューのある base（CLEAN の PR、`gh pr merge --auto` が失敗する場、GitHub がキューへの投入を拒む場、すでにキューにある PR）と、dispatch の直後に `gh run view` が 404 を返す場を含みます。

## workflow の判断のテスト

GitHub Actions の workflow の判断は、`crates/fraktory-tool-decision` の `workflow` モジュールにあります（#83）。イベントで run とジョブができるか（`workflow::trigger`）と、`run:` から移した判断（CI の checkout の確かめ、Lean の検査を走らせるか、`Fraktory CI Gate` の集約、マージキューの PR 番号と `Check unresolved comments` の state）です。組み方は [tooling.md](tooling.md) にあります。次の5つで検査します。

- `models/tooling/workflow.qnt`（トリガ評価・Review Thread Resolution 購読）、`models/tooling/workflow_ops.qnt`（マージキュー PR 番号・state・スイープ・`#[ignore]` 監査・日次トレーサビリティ）、`models/tooling/workflow_ci.qnt`（CI checkout・Lean 変更判定・Wave 6 CI 実行制御）、`models/tooling/workflow_gate_veil.qnt`（Fraktory CI Gate・標本の定数と到達状態の範囲の全状態検査である Veil の変更判定・CI ジョブ選択）の 4 モデルが判断の参照モデルです（Issue #162 で Apalache の SMT 負荷を削減するために独立サブシステム単位へ分割し、重複を解消しました）。`if:` の式は、xtask が読んで葉に値を入れた節の並びで持ち、モデルが選んだ式の形と葉の値、入口、購読の組で `subscribed`、`evaluate`、`decide` の結果を決めます。checkout の見出し、変更したファイルのパス、マージキューの ref は、綴りから答えへの表で持ちます。各 MBT ドライバ（`workflow_mbt.rs`・`workflow_ops_mbt.rs`・`workflow_ci_mbt.rs`・`workflow_gate_veil_mbt.rs`）が、同じ入力を判断の関数に渡してモデルの状態と照合します（種 `42`・32 本 × 最大 16 ステップ）。モデルの Review Thread Resolution の写し（`fireReviewThreadResolution`）は照合しません。本物の workflow で同じ決まりを確かめるのは、下の `cargo xtask workflow-triggers` です。
- `crates/fraktory-tool-decision/tests/workflow.rs` は、例のテストと、モデルの不変条件と同じ性質の proptest です。式の木を節の並びにしたものが、木を mjs と同じ規則で評価した値と一致することも確かめます。
- `mise run test-workflow-triggers`（`cargo xtask workflow-triggers`）は、#83 で移す前の `scripts/test-workflow-triggers.mjs` の検査です。25のイベントを今の `review-thread-resolution.yml` に流し、直す前の定義、`edited` を購読しない定義、`merge_group` を購読しない定義、本文の無いボットのレビューを飛ばす条件の4つの負の対照で、前と同じ違反が出ることを確かめます。加えて、`workflow.qnt` の Review Thread Resolution の購読の決まりが、イベントの名前、action、base、`changes` の形、送り手、レビューの本文のすべての組（2,772 通り）で成り立つことを、本物の workflow で確かめます。
- `xtask/tests/workflow_triggers.rs` は、移す前の mjs と比べます。mjs の関数と表を写して node で動かし、5つの定義と25のイベントの結果の表（`xtask/tests/fixtures/workflow_triggers_matrix.tsv`、125行）、生成した1,503の `if:` の式の値（25のイベントごと）、リポジトリの workflow と生成した変種の読み方が、どれも一致することを確かめます。
- `xtask/tests/ci.rs` は、移す前の `run:` のスクリプト（main の 444fa33）を GitHub Actions と同じ `bash --noprofile --norc -eo pipefail` で動かし、同じ入力で新しい命令と、標準出力、標準エラー、`$GITHUB_OUTPUT`、`gh` に渡した引数、終了コードが一致することを確かめます。一時リポジトリで作ったテストマージ、`main` が進んだ後のテストマージ、親の逆のマージ、親が3つのマージと、base と head の組（350通り）、Lean の検査の変更判定のイベント、base、変更の組（100通り）、ゲートの結果の組（251通り）、マージキューの ref（11通り）、status の結果と PR 番号と `gh` の失敗の組（20通り）です。緑の CI では通らない失敗の側も含みます。`ci-checkout` の参照スクリプトには、マージキューの第 1 親検証と、`pull_request` のテストマージ検証（#108）で足した第 1 親鎖の確かめを書き足してあります。
- `xtask/tests/ci.rs` の `a_test_merge_onto_main_that_moved_after_the_event_base_passes` は、#108 を一時リポジトリで再現します。`main` がイベントの base から進んだ後に作ったテストマージが通ることを確かめます。`a_test_merge_onto_anything_but_main_at_or_after_the_event_base_fails` は負の対照で、head が違うもの、古い `main` に重ねたもの（逆行）、base から分かれた枝や無関係の枝に重ねたもの、base が第 2 親の側にしか無いもの、親が逆のもの、親が 0・1・3 個のものがどれも落ちることを確かめます。`a_test_merge_without_the_main_ref_fails_closed` は、`refs/remotes/origin/main` が無いと落ちることを確かめます。`formal_evidence_compares_a_test_merge_with_the_verified_first_parent` と `syn_check_guard_compares_a_test_merge_with_the_verified_first_parent` は #173 を再現します。`main` の前進分に本番の Rust や緩めた syn-check の規則があっても、`ci-checkout` が書いた第 1 親と比べれば通り、イベントの base と比べると落ちることを確かめます。

## security と週1回の検証の判断のテスト

`security.yml` と `verification-weekly.yml` の `run:` から移した判断は、`crates/fraktory-tool-decision` の `workflow::trivy` と `workflow::weekly` にあります（#86）。Trivy の結果を数えるかと ID ごとの件数、schedule で前回の run から main が進んだか、Veil のログから読む数と所要時間の分け方、issue に載せるジョブです。組み方は [tooling.md](tooling.md) の「移行の記録（security と週1回の検証）」にあります。次の3つで検査します。

- `models/tooling/security_weekly.qnt` は判断の参照モデルです。Veil のログの行は、種類（正しい行と、数の無い行や末尾の `.` の無い行のような形の崩れた行）と数の組で持ちます。`crates/fraktory-tool-decision/tests/security_weekly_mbt.rs` の `Driver` が、その組を本物の行の文字列に書き起こして判断の関数に渡し、Trivy の結果の判定と ID ごとの件数、前回の run を読んだかと理由と動かすか、読んだ3つの数とチェッカーの起動の行の有無、3つの所要時間、issue に載せるジョブをモデルの状態と照合します。種は `42` に固定し、32本の操作列を最大32ステップずつ生成します。結果の並びは、FAIL でない設定の誤りが1つだけの並びと、数える結果が1つだけの並びも、自由な並びと同じくらい選びます。issue の結果の組も、1つだけが cancelled の組を同じくらい選びます。自由に選ぶと、判断が1つを見落とす誤りを捕まえる組がほとんど選ばれないためです（#83 の記録）。
- `crates/fraktory-tool-decision/tests/security_weekly.rs` は、例のテストと、モデルの不変条件と同じ性質の proptest です。標準ライブラリで書いた参照と比べます。ログの数の読み方は、パターンの断片と数字と雑音をつないだログで、すべての位置から試した最後の一致と比べます。
- `xtask/tests/security_weekly.rs` は、移す前の4つの `run:`（main の 77b3c59）を GitHub Actions と同じ `bash --noprofile --norc -eo pipefail` で動かし、同じ入力で新しい命令と、標準出力、`$GITHUB_OUTPUT`、`$GITHUB_STEP_SUMMARY`、`gh` に渡した引数、終了コードを比べます。検出ありの Trivy の結果と、workflow_dispatch では通らない schedule の道（前回の run との比較と issue の作成）を含みます。前の段は jq を使うので、jq が無ければテストは失敗します。入力の一覧は [tooling.md](tooling.md) にあります。

## 不変条件の検査

### 値の規則

参照モデルには次の10個の不変条件があり、`valueRulesInvariant` はその論理積です。

- 対応が1対1であること（`shapeMappingIsBijective`）
- 名前が互いに異なること（`namesAreDistinct`）
- 開始と終了の handler が開始と終了の形からだけ来ること（`terminalHandlersComeFromTerminalShapes`）
- 総実行回数は最初の実行を含むこと（`totalAttemptsIncludeFirstRun`）と、2^32 以下であること（`totalAttemptsAtMostTwoPow32`）
- 単位の表が ms、s、m、h、d の関係に合うこと（`timeUnitsAreConsistent`）
- 解決した Timeout のミリ秒が 1 以上 u64::MAX 以下であること（`timeoutMillisFitInU64`）
- EdgeWeight の比較が全順序であること（`edgeOrderIsTotal`）と、大きいほど `Greater` になる向きであること（`edgeOrderIsAscending`）
- `type` 属性が空でなければ `shape` より `type` の値が優先され、空なら `shape` 由来の組み込み handler にフォールバックし、状態上の解決結果もその規則に従うこと（`nodeTypeOverridesShape`）

`quint verify` は Apalache を使って、指定した手数までのすべての実行でこの条件が成り立つことを確かめます。Apalache は初回に Quint が取得します。実行には Java が必要です。

```sh
mise run verify-model
```

必須の CI（`ci.yml` の `Quint models` ジョブ）では Apalache を `--max-steps 5` で実行します。また、`ci.yml` の必須ジョブ `Veil full-state check`（対象変更時および `push`・`workflow_dispatch`・base 不明時）と週1回の検査（`verification-weekly.yml`）では、`models/attractor/value_rules.qnt`（参照先の `models/attractor/types.qnt` を含む）の `valueRulesInvariant` を Veil のコンパイル済みモデル検査器（`cargo xtask veil-check` が呼ぶ `quint verify models/attractor/value_rules.qnt --backend veil --invariants valueRulesInvariant`、`#model_check compiled`）で到達する状態の範囲を残らずたどって検査します。これは標本の定数と到達状態の範囲の全状態検査（Veil）であり、Lean のカーネルが検査した証明ではありません（信頼の前提は Quint のパーサと型検査、Veil の取り込み、Veil のモデル検査器の実装、Lean のコンパイラと実行時）。

### 検査ゲートの判断

`models/tooling/gate.qnt` には次の4つの不変条件があり、`gateInvariant` はその論理積です。Lean の証明（`verification/lean/FraktoryVerification/Tooling/Gate.lean`）は、同じ名前の定理で同じ性質を Rust の判断の関数について示します。

- 対象のファイルが1つも無いゲートは、red なら RETRY、rust 以外のほかのゲートなら SKIPPED になり、SUCCESS にならないこと（`noTargetIsSkipped`）
- 検査が1つでも失敗したら、SUCCESS も PARTIAL_SUCCESS も返さないこと（`failedCheckNeverSucceeds`）。red ではテストが実装の前に通ることと、失敗が変更を指さないことを、mutants では終了コードが 0 でも 3 でもないことと、3 で見逃しがあることを失敗とみなします
- SUCCESS は、ゲートのすべての検査が通ったときだけ返すこと（`successNeedsEveryCheck`）
- 標準エラーに書く量の3倍に標準出力の語の長さを足しても、TAKT の上限の 65,536 バイトを超えないこと（`stderrWithinLimit`）。TAKT は出力を UTF-8 として読み、不正なバイトを3バイトの U+FFFD に置き換えて数えるためです

どの手も直前の状態を見ずに結果を決めるので、`gateInvariant` は帰納的です。`mise run verify-model` は、手数を区切った検査に加えて、変数の範囲と `gateInvariant` の論理積（`gateInductive`）を `quint verify --inductive-invariant` でも確かめます。

### 変異検査の判断

`models/tooling/mutate_model.qnt` には次の9つの不変条件があり、`mutateModelInvariant` はその論理積です。Lean の証明（`verification/lean/FraktoryVerification/Tooling/MutateModel.lean`）が、どの不変条件をどの定理で示しているかは、そのファイルの冒頭の表にあります。

- 違反した不変条件の集合が宣言と一致しなければ、拒否できたと数えないこと（`rejectedNeedsSameInvariants`）。宣言の並びに同じ名前が2度あれば、一致しません
- MBT が失敗し、最初に食い違った action と項目が宣言と一致しなければ、拒否できたと数えないこと（`rejectedNeedsMbtMismatch`）
- 違反の集合と MBT の食い違いがどちらも宣言と一致すれば、拒否できたと数えること（`matchingMutantIsRejected`）
- 拒否できた変異の観測で、宣言を自己検査の対照に替えると、拒否できたと数えないこと（`controlsAreNotRejected`）
- 置き換えられるのは、空でない置き換え元がちょうど1か所に当たるときだけであること（`replacementHitsExactlyOnce`）
- pull_request と merge_group のほかは、変更に関係なく走らせること（`otherEventsAlwaysRun`）
- 比べられる base が無ければ走らせること（`noBaseRuns`）
- 飛ばすのは、関係するファイルが1つも変わっていないときだけであること（`skipNeedsNoRelevantChange`）
- pull_request と merge_group で、比べられる base があり、関係するファイルが変わっていなければ飛ばすこと（`unchangedPullRequestSkips`）

`gate.qnt` と同じく、どの手も直前の状態を見ずに互いに独立な変数を書くので、`mutateModelInvariant` は帰納的です。必須の CI（`mise run verify-model`）では、変数の範囲との論理積（`mutateModelInductive`）を `quint verify --inductive-invariant` で検査します（初期状態と任意の1手の遷移で `mutateModelInductive` が保たれることを確かめ、手数に関係なく到達可能なすべての状態で `mutateModelInvariant` が成り立つことを押さえます）。これはモデルに書いた有限の定数集合の範囲で Quint の変換・Apalache・SMT ソルバーを信頼した検査であり、Lean のカーネルが検査した証明ではありません（Rust 実装についての証明は `MutateModel.lean` で別途行います）。有界検査（`--max-steps 5`）はこの帰納的不変条件の検査に包含され、`decideChanges` の展開が各手で積み上がって Apalache の既定の Java ヒープ（4GB）を超えるため、週1回の検査（`verification-weekly.yml`）には置きません。

### マージ工程の判断

`models/tooling/merge_pr.qnt` には次の11の不変条件があり、`mergePrInvariant` はその論理積です。Lean の証明（`verification/lean/FraktoryVerification/Tooling/MergePr.lean`）は、各定理の説明の `Quint:` の行が指す不変条件と同じ性質を、Rust の判断の関数について示します。

- SUCCESS か PARTIAL_SUCCESS を返すのは、マージの前の条件がすべて通ったときだけ（`successNeedsEveryCheck`）。SUCCESS は、`--dry-run` か、マージを確かめたときだけ（`successNeedsMergeOrDryRun`）
- 未解決のスレッドが1件でもあれば、マージもキューへの投入も求めず、SUCCESS も PARTIAL_SUCCESS も返さない（`unresolvedThreadNeverMerges`）
- マージかキューへの投入を求めたなら、固定する HEAD は読んだ PR の HEAD と等しい（`pinnedHeadIsReadHead`）
- マージの前の条件を通り、マージの最後の観測が PR はキューにあると言うなら、PARTIAL_SUCCESS を返す（`queuedIsPartialSuccess`）
- base にマージキューが無いと読めたときだけ `gh pr merge` を使う（`mergeQueueNeverAutoMerges`）
- 求めるのはまだ観測していないものだけで、観測の種類の数（10）を超えない（`observationLoopStops`）
- 再評価の待ちは `timeout / poll + 2` 回以内の読み取りで止まる（`waitStops`）。RunUnreadable にするのは、404 以外の失敗で読めなかったときか、期限の時点でまだ 404 だったときだけ（`unreadableOnlyAtDeadline`）。読み直すのは、404 か終わっていない実行を読んだときだけ（`readAgainOnlyForNotFoundOrInProgress`）。完了を読めばその結論を使う（`completedIsUsed`）

キューに入ったかと、`gh pr merge` を使ったかの2つの不変条件は、判断の道筋ではなく選んだ答えから決めます。判断を崩す変異が、不変条件の側まで巻き込まないようにするためです。どの手も直前の状態を見ずに結果を決め、2種類の手はそれぞれ別の変数を書くので、2手で到達できる状態がすべての状態です。必須の CI の `--max-steps 5` で足ります。

### workflow の判断

workflow 系の全 62 不変条件は、Apalache の SMT 負荷を削減するために独立した 4 つの単一正本モデルへ重複なく分割しています（Issue #162。`xtask/tests/workflow_triggers.rs` の `workflow_split_models_partition_invariants_without_duplication` で 62 件の重複なし・欠落なしを検証します）。Lean のカーネルが確かめた証明（`verification/lean/FraktoryVerification/Tooling/Workflow.lean`）が、どの `.qnt` ファイルのどの不変条件をどの定理で示しているかは、そのファイルの冒頭の表と各定理の `Quint:` 行にあります。

- `models/tooling/workflow.qnt`（`workflowInvariant`・14 不変条件）: トリガ式評価と Review Thread Resolution 購読
- `models/tooling/workflow_ops.qnt`（`workflowOpsInvariant`・15 不変条件）: マージキュー PR 番号・state、`merge-group-sweep`、`ignored-tests`、`requirements-trace-daily`
- `models/tooling/workflow_ci.qnt`（`workflowCiInvariant`・22 不変条件）: CI checkout（`pull_request` のテストマージ検証と `merge_group` 第 1 親検証を含む）、`lean_changes`、Wave 6 concurrency 分離・`syn-check-guard`・80% 時間枠マージン
- `models/tooling/workflow_gate_veil.qnt`（`workflowGateVeilInvariant`・8 不変条件）: `veil_changes`（標本の定数と到達状態の範囲の全状態検査である Veil の変更判定）・`Fraktory CI Gate`・`ci.yml` ジョブ実行条件（`models/tooling/workflow.mutants.json` の対象）

- 購読していないイベントは run を作らない（`unsubscribedNeverRuns`）。購読するのは、`on:` に名前があり、`types:` と `branches:` が書いていないか action と base を含むときだけで、そのときは必ず購読する（`subscribedNeedsFilters`）、どちらも書いていなければどの action でも購読する（`listedWithoutFiltersSubscribes`）。`types:` を書いていないイベントでは、GitHub がそのイベントに決めている既定の action（`pull_request` なら `opened`、`synchronize`、`reopened`）に絞らず、どの action でも購読するとみなします。移す前の mjs と同じ扱いで、`types:` を書かない購読は Review Thread Resolution の `schedule` と `workflow_dispatch` だけなので、今の検査の結果には関わりません
- ジョブができるのは、購読していて入口の `if:` のどれかが真のときだけ（`evaluatedNeedsTruthyEntry`）。どれも真でなければ、run はできてジョブは飛ばされる（`skippedNeedsNoTruthyEntry`）。購読していて式が正しければ、どちらかになる（`subscribedValidRuns`）
- `!` は真偽値、`&&` は左が真なら右の値で偽なら左の値、`||` は左が真なら左の値で偽なら右の値、`==` と `!=` は真偽値（`operatorsKeepTheirMeaning`）。`undefined` と `null` はどちらも偽で、互いに等しくない（`undefinedIsNotNull`）
- Review Thread Resolution は、`issue_comment` と `pull_request_review_comment` では run を作らない（`commentsNeverRun`）。`ready_for_review` と main 以外へ向けた PR でも作らない（`readyForReviewAndOtherBasesNeverRun`）。main へ向けた PR の `edited` は、base が変わったときだけ評価し、ほかはジョブを飛ばす（`editedEvaluatedOnlyOnBaseChange`）。PR を開く、push する、再び開くと評価し（`pullRequestUpdatesEvaluated`）、レビューの `submitted`、`edited`、`dismissed` は本文やボットかに関係なく評価し（`reviewsEvaluated`）、マージキューの `checks_requested`、毎日の再評価、手で流す評価も評価する（`mergeGroupScheduleAndDispatchEvaluated`）
- CI の checkout を PR のテストマージと認めるのは、head と第 1 親が空でなく、親がちょうど第 1 親、head の順のときだけ（`testMergeNeedsActualBaseThenHead`）。第 1 親はイベントの base と同じでなくてよいが（`main` が進んだ直後はイベントの base が古い。#108）、base が空でなく、第 1 親から始まる第 1 親鎖に含まれ（`testMergeNeedsEventBaseInFirstParentChain`）、第 1 親が `main` の第 1 親鎖に含まれなければならない（`testMergeNeedsActualBaseOnMain`）。これらがそろえば認める（`matchingTestMergePasses`）。モデルの手 `checkCheckout` は値を別々に引くので、認める組にはほとんど当たらない。手 `checkTestMerge` は、第 1 親を第 1 親鎖の先頭にし、見出しの最初の親もそれに合わせて引くので、`main` が進んだ直後に認める組と、head の違い、逆行、base から分かれた枝で認めない組に当たる。`outputs.base` に書くのは、`main` への PR では `test_merge` が確かめた第 1 親だけで（`writtenBaseIntoMainIsVerifiedFirstParent`）、確かめたときは必ず書く（`verifiedTestMergeWritesItsFirstParent`）。ほかの枝への PR ではイベントの base を書く（`otherBranchWritesEventBase`、#173）。マージキューの checkout を認めるのは、head が空でなく checkout が head と同じときだけ（`groupHeadNeedsSameCommit`）
- 比べられる base が無ければ Lean の検査を走らせ（`leanNoBaseRuns`）、pull_request、merge_group、push のほかのイベントでも走らせる（`leanOtherEventsRun`）。飛ばすのは、関係するファイルが1つも変わっていないときだけで（`leanSkipNeedsNoRelevantChange`）、比べられる base があり関係するファイルが変わっていなければ飛ばす（`leanUnchangedSkips`）
- `Fraktory CI Gate` を通すのは、`ci`・`check`・`quint`・`veil`・`aislop`・`lean` の 6 つがどれも `success` で、かつ `qnt_mutants` が `success` か（`merge_group` に限り）空文字のときだけ（`gatePassesOnlyWhenAllSucceed`）。マージキューの ref から番号を読めるのは決まった形の ref だけで（`queueNumberNeedsQueueRef`）、`Check unresolved comments` に success を載せるのは再評価が success のときだけ（`statusSuccessOnlyOnSuccess`）

どの手も直前の状態を見ずに結果を決め、手ごとに別の変数を書くので、1手で到達できる状態を全部確かめれば、到達できるすべての状態を確かめたことになります。必須の CI（`mise run verify-model` が呼ぶ `cargo xtask verify-model`）では 4 モデルそれぞれを `quint verify --max-steps 1` で検査します（手元で 4 モデル合計約 52 秒: `workflow.qnt` 約 36.7 秒、`workflow_ci.qnt` 約 6.2 秒、`workflow_ops.qnt` 約 4.7 秒、`workflow_gate_veil.qnt` 約 4.1 秒）。

`gate.qnt` や `mutate_model.qnt` のような帰納的な不変条件（`--inductive-invariant`）は、必須の検査に置いていません。帰納的な検査は、どの変数にも取りうる値の有限の集合を書く必要があります。このモデルは `if:` の式を節の並び（`List[Node]`）で状態に持つので、並びの集合（式の形 11 通り × 葉の値 11 通りの3乗）を書くことになります。状態に並びの代わりに選び（式の形と葉の値）を持たせ、並びを不変条件の中で求める形に書き直して試したところ、`--inductive-invariant` は手元で21分を超えても終わらず、`--max-steps 1` も11分を超えました（並びを不変条件のたびに求め直すため）。帰納的な検査に替えると必須の検査がかえって長くなるので、今の形と `--max-steps 1` を残しました。

### security と週1回の検証の判断

`models/tooling/security_weekly.qnt`（blob SHA `e81db700cf1c15c529b8749af07ef7667934c346`）には次の18の不変条件があり、`securityWeeklyInvariant` はその論理積です。Lean のカーネルが確かめた証明（`verification/lean/FraktoryVerification/Tooling/SecurityWeekly.lean`）が、どの不変条件をどの定理で示しているかは、そのファイルの冒頭の表にあります。

- Trivy のレポートが無いか空なら、MissingReport で失敗にし、件数を出さない（`trivyMissingReportFails`）。レポートがあれば、数える結果があるときだけ Found（失敗）にし（`trivyFoundIffCounted`）、無ければ Clean にする（`trivyCleanWithoutCounted`）。ID ごとの件数は、その ID の数える結果の数（`trivyCountsAreCountedFindings`）。設定の誤りを数えるのは Status がちょうど `FAIL` のときだけで、脆弱性と秘密は Status に関係なく数える（`trivyMisconfigurationNeedsFail`）。失敗にするのは、件数の表に1行以上あるときだけ（`trivyFoundIffTableHasRows`）
- schedule でなければ、前回の run を読まずに動かす（`changesOtherEventsRun`）。schedule なら前回の run の head を読み（`changesScheduleAsksPrevious`）、今の main と同じなら動かさず（`changesSameHeadSkips`）、違えば動かす（`changesMovedRuns`）。前回の run が無い（空）も違うとみなす。動かさないのは、schedule で前回の head と今の main が同じときだけ（`changesSkipNeedsSameHead`）
- Veil のログから読む数は、その項目を読ませる行のうち最後の行の数で、そういう行が無ければ読まない（`veilReadsTheLastNumber`）。形の崩れた行からは読まない（`veilIgnoresMalformedLines`）。合計は終了から開始を引いた秒で、時計が戻れば負になる（`veilTotalIsEndMinusStart`）。チェッカーの起動の行が無ければ、構築と探索の時間は分からない（`veilNoMarkerUnknown`）。起動の行があれば、2つの和が合計になる（`veilSplitSumsToTotal`）
- issue に載せるのは、結果が `failure` か `cancelled` のジョブだけで、そういうジョブは全部載せる（`reportSelectsFailureAndCancelled`）。載せる順は needs の並びの順（`reportKeepsTheOrder`）

どの手も直前の状態を見ずに結果を決め、手ごとに別の変数を書くので、`workflow.qnt` と同じく、1手で到達できる状態を全部確かめれば足ります。必須の CI（`cargo xtask verify-model`）では `quint verify --max-steps 1 --invariant securityWeeklyInvariant` で検査します（手元で Apalache が約5秒）。

### ローカル形式検証ゲートの判断

`models/tooling/local_gate.qnt` は、`cargo xtask check` と `.githooks/pre-push` のフェーズ選択（`local_gate::plan`）、Fail Closed 実行モードと Apalache 並列数判定（`local_gate::mode`）、`Lean 対象外` の厳格 4 類と証拠判定（`local_gate::evidence`）の参照モデルです。21 の不変条件の論理積 `localGateInvariant` を `cargo xtask verify-model` の `--max-steps 1` で Apalache 検査し、`crates/fraktory-tool-decision/tests/local_gate_mbt.rs` で Quint Connect による MBT（`local_gate_matches_model`）を、`xtask/tests/local_gate.rs` で 6 件の負の対照（壊した `.qnt`、`sorry` 混入 `.lean`、道具不在、偽 `CI=1` / ガード環境変数迂回、`Lean 対象外` 不正宣言と `aeneas-unsupported` 自己申告拒否、`val invariant` 予約語衝突）を検査します。Lean の証明は `verification/lean/FraktoryVerification/Tooling/LocalGate.lean` にあります。

なお、Quint 0.35.0 の Veil `--proofs` で構文衝突を起こす `val invariant` 宣言は、`cargo xtask check-qnt-reserved` および `cargo xtask verify-model` で機械的に拒否します。

### そのほかのツールの判断（`bug_pr_mbt`・`thread_fix_commits`・`req_trace`・`quint_lean`）

Wave 4 以降および Issue #112 で追加した 4 つの判断モジュールも、同じ 3 層（Quint 参照モデル・MBT/PBT・Lean 証明）で検査します。いずれも各手が直前の状態を読まないため、`cargo xtask verify-model` では `--max-steps 1` で Apalache 検査します。

- `models/tooling/bug_pr_mbt.qnt`（`bugPrMbtInvariant`、8 つの不変条件）: バグ修正 PR のトリアージと shift-left 証跡判定（`crates/fraktory-tool-decision/tests/bug_pr_mbt_mbt.rs`・`bug_pr_mbt.rs`、`verification/lean/FraktoryVerification/Tooling/BugPrMbt.lean`）。
- `models/tooling/thread_fix_commits.qnt`（`threadFixCommitsInvariant`、8 つの不変条件）: 解決済みレビュースレッドの修正コミット SHA 検査と `merge_group` ステータス統合（`crates/fraktory-tool-decision/tests/thread_fix_commits_mbt.rs`・`thread_fix_commits.rs`、`verification/lean/FraktoryVerification/Tooling/ThreadFixCommits.lean`）。
- `models/tooling/req_trace.qnt`（`reqTraceInvariant`、12 の不変条件）: 要求トレーサビリティのタグ配置・カバレッジ・仕様節照合と実行可能テスト判定（`crates/fraktory-tool-decision/tests/req_trace_mbt.rs`・`req_trace.rs`、`verification/lean/FraktoryVerification/Tooling/ReqTrace.lean`）。
- `models/tooling/quint_lean.qnt`（`quintLeanInvariant`、8 つの不変条件）: Quint から Lean への翻訳モード判定・構文制約・ITF 記録検査（`crates/fraktory-tool-decision/tests/quint_lean_mbt.rs`・`quint_lean.rs`、`verification/lean/FraktoryVerification/Tooling/QuintLean.lean`）。

## モデルの変異検査

`mise run mutate-model` は、次の 9 件の変異定義を参照モデルの写しに1つずつ当て、モデル検査と照合のテストで捕まえられるかを確かめます。

- `models/attractor/value_rules.mutants.json`
- `models/tooling/gate.mutants.json`
- `models/tooling/local_gate.mutants.json`
- `models/tooling/mutate_model.mutants.json`
- `models/tooling/workflow.mutants.json`
- `models/tooling/bug_pr_mbt.mutants.json`
- `models/tooling/thread_fix_commits.mutants.json`
- `models/tooling/req_trace.mutants.json`
- `models/tooling/quint_lean.mutants.json`

定義の `package` は照合のテストを持つ crate で、省略すると `fraktory-domain` です。Apalache を伴う変異実行は時間がかかるため、必須の CI の `Quint models` ジョブでは軽量検証 `mise run check-mutant-definitions`（`cargo xtask mutate-model --check-definitions`、`models/` 配下の全 `*.mutants.json` の構文・対象一致・変異適用後の `quint typecheck`）を毎回動かし、実際の変異実行は `Quint model mutations` ジョブで関係するファイルが変わったときだけ動かします（`merge_group` では起動しません）。関係するファイルの一覧は `crates/fraktory-tool-decision/src/mutate_model/changes/relevant.rs` の `mutate_model::changes::relevant` にあります（`models/`、`*.mutants.json`、`scripts/mutate-model-changes.sh`、`crates/fraktory-domain/tests/value_rules_mbt.rs`、`crates/fraktory-domain/src/attractor.rs`、`crates/fraktory-domain/src/attractor`、`crates/fraktory-tool-decision/tests/gate_mbt.rs`、`crates/fraktory-tool-decision/src/gate.rs`、`crates/fraktory-tool-decision/src/gate`、`crates/fraktory-tool-decision/src/mutate_model.rs`、`crates/fraktory-tool-decision/src/mutate_model`、`xtask/src/mutate_model.rs`、`xtask/src/mutate_model`、`xtask/src/quint_lean.rs`、`xtask/src/main.rs`、`crates/quint-lean/src/json.rs`、`.github/workflows/ci.yml`、`.github/actions/quint-evaluator`、`mise.toml`）。`main` への push では関係するパスの変更有無にかかわらず実行します。週1回の検査（`verification-weekly.yml` の `schedule`）では、まず `changes` ジョブが実行され、前回の定期実行から `main` が進んでいない場合は `mutations` ジョブ（および各検査ジョブ）がスキップされます。`main` が進んでいるときは関係するパスの変更有無にかかわらず `mutations` ジョブで変異検査を実行します。判定は `mise run test-mutate-model-changes` で確かめられます。

```sh
mise run mutate-model
```

- 変異は、写しの `.qnt` の文字列を1か所だけ置き換えて作ります。置き換え前の文字列がちょうど1か所に当たらない定義は誤りとして失敗します。写しは OS の一時ディレクトリに作り、終わったら消します。
- 変異を拒否できたと数えるのは、違反した不変条件の集合が宣言と完全に一致し、照合のテストが宣言した action と項目で最初に食い違ったときだけです。項目は状態のフィールド名か、driver の変換の失敗を表す `parse` です。別の理由で落ちた変異は拒否に数えません。
- 変異の前に、固定の種で生成した操作列にすべての action が1回以上出ることを確かめます。
- 判定器が「落ちれば拒否」に退化していないことを、宣言を替えた対照で毎回確かめます。
- 判定は `crates/fraktory-tool-decision` の `mutate_model` にあり、quint と cargo を写しで動かす部分は `xtask/src/mutate_model.rs` にあります（#73 で `scripts/mutate-model.mjs` から移しました）。

詳細は [Quint Connect の公式ドキュメント](https://docs.rs/quint-connect/0.1.2/quint_connect/)を参照してください。

## Lean による形式検証

Charon と Aeneas で Rust のコードを Lean に変換し、Lean で証明を検査する手順は [lean-verification.md](lean-verification.md) にまとめています。
