# Quint Connect を使ったテスト

Quint Connect は、Quint のモデルから生成した操作列を Rust で再生し、各操作後の状態が一致するかを検証するテスト用ライブラリです。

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

GitHub Actions は pre-push フックの検査（[git-hooks.md](git-hooks.md)）、Rust の整形、Clippy による静的解析、Quint の型検査と不変条件の検査、ワークスペース全体のテストを実行します。Aislop のコード検査も実行し、`main` への変更提案では `Fraktory CI Gate` に結果をまとめます。

Aislop の検査を手元で実行するには、`mise install` のあとに次を実行します。

```sh
mise exec -- npm ci --ignore-scripts
mise exec -- npm run check:aislop
```

Aislop が依存する `tar` は、既知の脆弱性を修正した版に固定しています。

## Attractor の値オブジェクトのテスト

`fraktory_domain::attractor` の値オブジェクトは、次の3つで検査します。設計は [attractor-vo-enums.md](design/attractor-vo-enums.md) にあります。

- `crates/fraktory-domain/tests/` の型ごとのファイル（`shape.rs` など）は、例のテストと proptest による性質のテストです。`parse` と `Display` の往復、名前の表にない文字列の拒否、任意の文字列でパニックしないことを確かめます。proptest が失敗した入力を保存する `crates/fraktory-domain/proptest-regressions/` はコミットします。
- `models/attractor/types.qnt` は、値オブジェクトに対応する Quint の型です。
- `models/attractor/value_rules.qnt` は、Shape から組み込みの handler への対応（仕様 §2.8）の参照モデルです。`crates/fraktory-domain/tests/value_rules_mbt.rs` の `Driver` が、モデルの選んだ綴りを必ず `Shape::parse` に通し、`Display` の結果をモデルの状態と照合します。

照合のテストは乱数の種を `42` に固定し、8本の操作列を最大16ステップずつ生成します。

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

参照モデルには、対応が1対1であること（`shapeMappingIsBijective`）、名前が互いに異なること（`namesAreDistinct`）、開始と終了の handler が開始と終了の形からだけ来ること（`terminalHandlersComeFromTerminalShapes`）の3つの不変条件があり、`valueRulesInvariant` はその論理積です。`quint verify` は Apalache を使って、指定した手数までのすべての実行でこの条件が成り立つことを確かめます。Apalache は初回に Quint が取得します。実行には Java が必要です。

```sh
mise run verify-model
QUINT_VERIFY_MAX_STEPS=20 mise run verify-model
```

必須の CI では `--max-steps 5` で、週1回の検査では `--max-steps 20` で実行します。

## モデルの変異検査

`mise run mutate-model` は、`models/attractor/value_rules.mutants.json` に定義した変異を参照モデルの写しに1つずつ当て、モデル検査と照合のテストで捕まえられるかを確かめます。必須の CI で毎回実行します。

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
