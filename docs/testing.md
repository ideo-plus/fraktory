# Quint Connect を使ったテスト

Quint Connect は、Quint のモデルから生成した操作列を Rust で再生し、各操作後の状態が一致するかを検証するテスト用ライブラリです。

## テストの方針

例のテストと PBT（proptest）だけで済ませず、参照モデルを書けるところでは MBT（Quint Connect）も使います。

テストが壊れた版を見分けるかは、変異の検査で確かめることも考えます。`.qnt` の変異検査（後述の「モデルの変異検査」）は、Quint の不変条件と MBT が壊したモデルを見分けるかを確かめます。cargo-mutants は、テストが本番コードの変更を見分けるかを確かめます。TAKT の検査ゲートでは、`mise run mutants-diff` で差分に当たる変異だけを流します。

重い検査は、通常の CI と起動のタイミングを分けます。今は、`.qnt` の変異検査を関係するファイルが変わったときと main への push で動かし、深い検査を週1回の検査（`verification-weekly.yml`）で動かしています。

手段ごとの分担（何をどの手段で守るか）は、TAKT の policy の正本 `prompts/policies/testing.md` にあります。

## 準備と実行

リポジトリのルートで、mise を使って Node.js と Quint をインストールします。使用するバージョンは `mise.toml` に指定しています。Rust は `rust-toolchain.toml` に従って安定版を使用します。

```sh
mise trust
mise install
mise run test-model
```

`test-model` はモデルの型検査と、対応する Rust の結合テストを実行します。ワークスペース全体のテストは次のコマンドで実行できます。

```sh
mise exec -- cargo test --workspace --locked
```

## GitHub Actions で実行する検査

GitHub Actions は pre-push フックの検査（[git-hooks.md](git-hooks.md)）、Rust の整形、Clippy による静的解析、syn-check の全 11 規則によるコードの検査（[syn-check.md](syn-check.md)）、Quint の型検査と不変条件の検査、ワークスペース全体のテストを実行します。Aislop のコード検査も実行し、`main` への変更提案では `Fraktory CI Gate` に結果をまとめます。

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

## 不変条件の検査

参照モデルには次の9つの不変条件があり、`valueRulesInvariant` はその論理積です。

- 対応が1対1であること（`shapeMappingIsBijective`）
- 名前が互いに異なること（`namesAreDistinct`）
- 開始と終了の handler が開始と終了の形からだけ来ること（`terminalHandlersComeFromTerminalShapes`）
- 総実行回数は最初の実行を含むこと（`totalAttemptsIncludeFirstRun`）と、2^32 以下であること（`totalAttemptsAtMostTwoPow32`）
- 単位の表が ms、s、m、h、d の関係に合うこと（`timeUnitsAreConsistent`）
- 解決した Timeout のミリ秒が 1 以上 u64::MAX 以下であること（`timeoutMillisFitInU64`）
- EdgeWeight の比較が全順序であること（`edgeOrderIsTotal`）と、大きいほど `Greater` になる向きであること（`edgeOrderIsAscending`）

`quint verify` は Apalache を使って、指定した手数までのすべての実行でこの条件が成り立つことを確かめます。Apalache は初回に Quint が取得します。実行には Java が必要です。

```sh
mise run verify-model
QUINT_VERIFY_MAX_STEPS=20 mise run verify-model
```

必須の CI では `--max-steps 5` で、週1回の検査では `--max-steps 20` で実行します。

## モデルの変異検査

`mise run mutate-model` は、`models/attractor/value_rules.mutants.json` に定義した変異を参照モデルの写しに1つずつ当て、モデル検査と照合のテストで捕まえられるかを確かめます。CI では約25分かかるので、必須の CI では `Quint model mutations` のジョブで、関係するファイルが変わったときだけ実行します。関係するファイルは、`models/`、変異の定義（`*.mutants.json`）、`scripts/mutate-model.mjs`、MBT の driver（`crates/fraktory-domain/tests/value_rules_mbt.rs`）、照合する値オブジェクト（`crates/fraktory-domain/src/attractor`）、`ci.yml`、Quint の評価器の準備、`mise.toml` と、判定の `scripts/mutate-model-changes.sh` です。main への push と週1回の検査では、変更に関係なく実行します。判定は `mise run test-mutate-model-changes` で確かめられます。

```sh
mise run mutate-model
```

- 変異は、写しの `.qnt` の文字列を1か所だけ置き換えて作ります。置き換え前の文字列がちょうど1か所に当たらない定義は誤りとして失敗します。写しは OS の一時ディレクトリに作り、終わったら消します。
- 変異を拒否できたと数えるのは、違反した不変条件の集合が宣言と完全に一致し、照合のテストが宣言した action と項目で最初に食い違ったときだけです。項目は状態のフィールド名か、driver の変換の失敗を表す `parse` です。別の理由で落ちた変異は拒否に数えません。
- 変異の前に、固定の種で生成した操作列にすべての action が1回以上出ることを確かめます。
- 判定器が「落ちれば拒否」に退化していないことを、宣言を替えた対照で毎回確かめます。

詳細は [Quint Connect の公式ドキュメント](https://docs.rs/quint-connect/0.1.2/quint_connect/)を参照してください。

## Lean による形式検証

Charon と Aeneas で Rust のコードを Lean に変換し、Lean で証明を検査する手順は [lean-verification.md](lean-verification.md) にまとめています。
