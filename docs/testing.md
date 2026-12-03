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

## 導入確認用のモデルとテスト

- `crates/fraktory-domain/tests/models/quint_connect_smoke.qnt` は、値の加算とリセットを定義するモデルです。
- `crates/fraktory-domain/tests/quint_connect.rs` は、モデルの操作を再生し、カウンターの値を照合します。

このカウンターは接続の導入確認用です。`fraktory-domain` の機能を実装したら、その機能のモデルと、実装を操作する `Driver` を追加します。`State` には照合する状態を定義します。

導入確認用テストは乱数の種を `42` に固定し、8本の操作列を最大16ステップずつ生成します。別の乱数の種で実行するには、テストの `#[quint_run]` に指定した `seed` を変更します。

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

導入確認用のモデルには、値が負にならないという不変条件 `countIsNonNegative` があります。`quint verify` は Apalache を使って、指定した手数までのすべての実行でこの条件が成り立つことを確かめます。Apalache は初回に Quint が取得します。実行には Java が必要です。

```sh
mise run verify-model
QUINT_VERIFY_MAX_STEPS=20 mise run verify-model
```

必須の CI では `--max-steps 5` で、週1回の検査では `--max-steps 20` で実行します。

詳細は [Quint Connect の公式ドキュメント](https://docs.rs/quint-connect/0.1.2/quint_connect/)を参照してください。

## Lean による形式検証

Charon と Aeneas で Rust のコードを Lean に変換し、Lean で証明を検査する手順は [lean-verification.md](lean-verification.md) にまとめています。
