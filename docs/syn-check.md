# syn-check によるモジュールの配線の検査

`crates` の Rust のファイルを syn-check で検査し、再エクスポートの規則（module-wiring）などを CI で守らせます。syn-check は対象のコードをコンパイルせず、構文だけを見ます。

## 再エクスポートの規則

再エクスポートで許すのは、末端のモジュールの直属の親が、その子を配線する形だけです。

```rust
// src/attractor.rs（子を持つモジュール）
mod node_id;

pub use node_id::{NodeId, ParseNodeIdError};
```

次の再エクスポートは、すべて違反になります。

- 親子関係のない便利のための再エクスポート（`pub use alloc::string::String;` など、先頭が直属の子モジュールでないもの）
- 子を持つモジュールを経由した孫の再エクスポート（`src/lib.rs` の `pub use attractor::NodeId;`）
- `self`、`super`、`crate` から始まる再エクスポートと、`as` による付け替え
- prelude（`pub mod prelude;` と、その中の `pub use crate::…;`）

使う側は、定義の場所のパスから import します（`use fraktory_domain::attractor::NodeId;`）。許す一覧（例外）と prelude の例外は置きません。

## 取り込み元の版

| 項目 | 値 |
|------|----|
| リポジトリ | [ideo-plus/fraktor-rs](https://github.com/ideo-plus/fraktor-rs) の `tools/syn-check`（crate 名 `syn-check`） |
| 版 | `b6b45324a5957abef5ff04279644f3c6cb8e4a24`（main に入った PR #1210 の版） |
| 固定している場所 | `mise.toml` の `[tools]` の `"cargo:https://github.com/ideo-plus/fraktor-rs"` |

この版の module-wiring には、許す一覧（取り込み元の旧 `port_reexport.rs`）も、prelude の例外の分岐もありません。fraktory でも、規則を弱める設定や除外するパスを足しません。

## 取り込み方式

`tools/syn-check` を crate ごと写さず、mise の cargo の指定で版を固定して参照し、`cargo install --git … --rev <完全な SHA> --locked syn-check` でビルドします。

| 比べたこと | crate ごと写す | 版を固定して参照する（採用） |
|------------|----------------|------------------------------|
| CI の時間 | ビルドが要る | ビルドが要る。キャッシュがない CI で約 42 秒（`jdx/mise-action` の段）。そのあとは `mise.toml` が変わるまでキャッシュから戻す |
| 保守の手間 | 約 420 個のファイルを持ち込み、取り込み元が更新されるたびに写し直す。aislop はリポジトリ全体を走査するので、写したコードへの指摘も受け持つことになる | `mise.toml` の rev を1行書き換えるだけで版を上げられる |

CI の時間に大きな差はないので、保守の手間が小さい方を選びました。版を上げるときは、`mise.toml` の rev を完全な SHA で書き換え、`mise run syn-check` と `mise run test-syn-check` が通ることを確かめます。

## 使う規則と使わない規則

規則の一覧は `scripts/syn-check.sh` にだけ置きます。

| 規則 | 使うか | 理由 |
|------|--------|------|
| `module-wiring` | 使う | 再エクスポートの規則そのもの。`#[path]`（`#[cfg(test)] #[path = "<stem>_test.rs"] mod tests;` の形だけは許す）、`include!`、末端モジュールの `pub mod` も禁じる |
| `mod-file` | 使う | fraktory は `mod.rs` を使わない（`src/attractor.rs` と `src/attractor/node_id.rs` の形）。規約と一致する |
| `use-placement` | 使う | `use` と `mod` をファイルの冒頭に置く前提と食い違う規約がない |
| `ambiguous-suffix` | 使う | 名前の規則で、配置に関係しない。食い違う規約がない |
| `rustdoc` | 使わない | doc コメントの日本語を禁じる規則だが、fraktory は rustdoc を日本語で書いている |
| `type-per-file` | 使わない | fraktory の値オブジェクトは、型と `ParseXxxError` を同じファイルに置く形にしている |
| `tests-location` | 使わない | 本番のファイルの中のテストを禁じる規則だが、fraktory のテスト方針は、例のテストを型のファイルの `#[cfg(test)]` に置くことを認めている |
| `module-examples` | 使わない | 取り込み元の `examples/` と `showcases/` の配置を前提にした規則で、fraktory にはその配置がない |
| `port-adaptor-boundary` | 使わない | 取り込み元の `src/kernel/**` と `src/adaptor/**` の配置を前提にした規則で、fraktory にはその配置がない |
| `cfg-std-forbid` | 使わない | 同じく `src/kernel/**` の配置が前提。`fraktory-domain` の `no_std` は `#![no_std]` でコンパイルの段階で守っている |

`--rules` の指定に関係なく、syn-check は抑制のコメント（`syn-check:`）を必ず違反にします（`suppression`）。fraktory では抑制のコメントを使いません。

## 今の main を規則に合わせた変更

取り込む前の main には、module-wiring の違反が7件ありました。名前の補助（1か所だけ壊した名前の生成器）を、7つのテストのファイルが `#[path = "support/name_mutation.rs"] mod name_mutation;` で読み込んでいたためです。

7つのテストと補助を、1つのテストの crate `crates/fraktory-domain/tests/names/` にまとめ、`tests/names/main.rs` の `mod` 宣言だけで配線しました。テストの中身は変えていません。

## ローカルでの流し方

```sh
mise trust
mise install
mise run syn-check
mise run test-syn-check
```

- `mise run syn-check` は `crates` 全体を検査します。違反があれば `パス:行:列: 規則: 理由` を出し、終了コード 1 で終わります。`scripts/syn-check.sh crates/fraktory-domain/src` のように、パスを渡して一部だけを見ることもできます。
- `scripts/syn-check.sh` は、渡したパスの下の `.rs` のファイルを `find` で集め、1つずつ syn-check に渡します。syn-check はディレクトリを渡すと、`target` という名前のディレクトリと `.` で始まるディレクトリを飛ばすので、そのままでは `src/target/value.rs` のようなモジュールが検査から漏れるためです。ワークスペースのビルドの出力は、リポジトリの直下の `target/` にでき、`crates` の下にはできません。渡したパスのどれかが読めなければ、ほかのパスで `.rs` のファイルが見つかっても、検査せずに失敗で終わります。
- `mise run test-syn-check` は負の対照です。`crates` を一時ディレクトリに写し、次のケースごとに写しを作り直して `scripts/syn-check.sh` を流します。終了コードに加えて、違反の（規則、パス、行）の組が期待と完全に一致し、パースの失敗が0件であることを確かめます。
  - 手を加えない写しは通る
  - `src/attractor.rs` に足した `pub use alloc::string::String;` は落ちる
  - `src/lib.rs` に足した `pub use attractor::NodeId;` は落ちる
  - `src/attractor/timeout.rs` に足した `pub use super::node_id::NodeId;` は落ちる
  - `src/lib.rs` の `pub mod prelude;` と `src/prelude.rs` の `pub use crate::attractor::NodeId;` は、どちらも落ちる
  - `target` という名前のディレクトリの中のモジュール（`src/target/value.rs`）に足した `pub use alloc::string::String;` は落ちる
  - `scripts/syn-check.sh crates missing-directory` のように、ないパスを渡すと落ちる

## CI

必須の CI の `Rust and Quint` のジョブ（`Fraktory CI Gate` が結果を見る）で、Clippy の後に `Syn-check negative controls` と `Syn-check` を、変更の有無に関係なく毎回動かします。PR #36 の CI で測った所要時間は、キャッシュがないときの syn-check のビルドが約 42 秒（`jdx/mise-action` の段の中）、`Syn-check negative controls` と `Syn-check` の段がどちらも1秒未満です。ビルドした syn-check は `jdx/mise-action` が `mise.toml` の内容を鍵にキャッシュするので、`mise.toml` が変わらない限り次からはビルドしません。
