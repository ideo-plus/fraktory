# syn-check による Rust のコードの検査

`crates` の Rust のファイルを syn-check の 11 規則で検査し、再エクスポートの規則（module-wiring）、英語の rustdoc、1ファイル1型などを CI で守らせます。syn-check は対象のコードをコンパイルせず、構文だけを見ます。

## 再エクスポートの規則

再エクスポートで許すのは、末端のモジュールの直属の親が、その子を配線する形だけです。

```rust
// src/attractor.rs（子を持つモジュール）
mod node_id;
mod parse_node_id_error;

pub use node_id::NodeId;
pub use parse_node_id_error::ParseNodeIdError;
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
| リポジトリ | [fraktor-io/fraktor-rs](https://github.com/fraktor-io/fraktor-rs) の `tools/syn-check`（crate 名 `syn-check`）。公開のリポジトリなので、CI は認証なしで取得できる |
| 版 | `ace47f4b052553973ab216e01943d18b63c5aae1`（main の版。`tools/syn-check` を最後に変えたのは fraktor-io/fraktor-rs#227） |
| 固定している場所 | `mise.toml` の `[tools]` の `"cargo:https://github.com/fraktor-io/fraktor-rs"` |

この版の module-wiring には、許す一覧（取り込み元の旧 `port_reexport.rs`）も、prelude の例外の分岐もありません。fraktory でも、規則を弱める設定や除外するパスを足しません。

## 取り込み方式

`tools/syn-check` を crate ごと写さず、mise の cargo の指定で版を固定して参照し、`cargo install --git … --rev <完全な SHA> --locked syn-check` でビルドします。

| 比べたこと | crate ごと写す | 版を固定して参照する（採用） |
|------------|----------------|------------------------------|
| CI の時間 | ビルドが要る | ビルドが要る。キャッシュがない CI で約 42 秒（`jdx/mise-action` の段）。そのあとは `mise.toml` が変わるまでキャッシュから戻す |
| 保守の手間 | 約 420 個のファイルを持ち込み、取り込み元が更新されるたびに写し直す。aislop はリポジトリ全体を走査するので、写したコードへの指摘も受け持つことになる | `mise.toml` の rev を1行書き換えるだけで版を上げられる |

CI の時間に大きな差はないので、保守の手間が小さい方を選びました。版を上げるときは、`mise.toml` の rev を完全な SHA で書き換え、`mise run syn-check` と `mise run test-syn-check` が通ることを確かめます。

## 使う規則

syn-check の 14 規則のうち、下の 11 規則を使います。新しい版で増えた 3 規則（`inline-qualified-path`、`internal-pub-fn`、`tell-self-sender`）は、まだ使いません。この 3 規則は #186 で入れます。規則の一覧は `scripts/syn-check.sh` にだけ置きます。

| 規則 | 禁じること | 今の fraktory での当たり方 |
|------|------------|----------------------------|
| `module-wiring` | 直属の親が末端の子を配線する形のほかの再エクスポート、`#[path]`（`#[cfg(test)] #[path = "<stem>_test.rs"] mod tests;` の形だけは許す）、`include!`、末端モジュールの `pub mod` | `tests/` を含むすべてのファイルに当たる |
| `mod-file` | `mod.rs` | すべてのファイルに当たる。fraktory は `src/attractor.rs` と `src/attractor/node_id.rs` の形 |
| `use-placement` | ファイルかモジュールの冒頭の外にある `use` と `mod`、関数とブロックの中の `use` | テスト、ベンチ、例を除くすべてのファイルに当たる |
| `ambiguous-suffix` | `Manager`、`Service`、`Util` のような、意味のあいまいな接尾辞の名前 | テストを除くすべてのファイルに当たる |
| `rustdoc` | `///` と `//!` の日本語と、コードフェンスの `ignore` | `tests/` を含むすべてのファイルに当たる。日本語の説明は `//` のコメントか別の資料に置く |
| `type-per-file` | 1つのファイルに2つ以上の公開の構造体、列挙型、トレイト | テストのファイルを除くすべてのファイルに当たる。値オブジェクトとそのエラー（`ParseXxxError`）を別のファイルに置く。非公開の補助型（`TimeUnit`）は数えない |
| `tests-location` | 本番のファイルの中のテスト（`mod tests { … }`、`#[test]`、`cfg(test)` で有無が変わるコード） | 本番のファイルに当たる。今のテストはすべて `tests/` にあり、本番のファイルにはない。例のテストを型の近くに置くときは、兄弟のファイル `<module>_test.rs` に置き、親に `#[cfg(test)] #[path = "<module>_test.rs"] mod tests;` だけを書く |
| `module-examples` | `crates/<crate>/examples/` の下の実行できる例 | `examples/` を作ったときに当たる。今はない |
| `port-adaptor-boundary` | `src/adaptor.rs` と `src/adaptor/` の公開の構造体が、kernel の具体の API（`crate::kernel::…` か `fraktor_*::kernel::…` の名前が `Api` で終わる型）を持つこと | `src/adaptor` を作ったときに当たる。今はない |
| `cfg-std-forbid` | `src/kernel.rs` と `src/kernel/` の `#[cfg(feature = "std")]` と `use std::…` | `src/kernel` を作ったときに当たる。今はない。`fraktory-domain` の `no_std` は、`#![no_std]` でもコンパイルの段階で守っている |
| `lock-callback` | ロックのガードを持ったまま、ジェネリックの `T` のメソッド、クロージャー、関数の値、`Waker::wake` を呼ぶこと。ガードを持ったまま `dyn` かクロージャーの型のフィールドを代入で置き換えて古い値を落とすことと、`with` の区間の中で引数のクロージャーを呼ぶことも禁じる | テスト、ベンチ、例を除くすべてのファイルに当たる。今のコードにはロックがない。syn-check の既定でも有効な規則で、`--rules` でも名指ししている |

`module-examples`、`port-adaptor-boundary`、`cfg-std-forbid`、`lock-callback` は、今の `crates` では違反の対象になるコードがないので、何も検出しません。fraktor-rs のアクター基盤の上に `kernel` と `adaptor` を作ったときや、ロックを使うコードを書いたときから効きます。今の配置でも規則が動くことは、`mise run test-syn-check` の負の対照で確かめています。

`--rules` の指定に関係なく、syn-check は抑制のコメント（`syn-check:`）を必ず違反にします（`suppression`）。fraktory では抑制のコメントを使いません。

## 今の main を規則に合わせた変更

### module-wiring を入れたとき（PR #36）

取り込む前の main には、module-wiring の違反が7件ありました。名前の補助（1か所だけ壊した名前の生成器）を、7つのテストのファイルが `#[path = "support/name_mutation.rs"] mod name_mutation;` で読み込んでいたためです。

7つのテストと補助を、1つのテストの crate `crates/fraktory-domain/tests/names/` にまとめ、`tests/names/main.rs` の `mod` 宣言だけで配線しました。テストの中身は変えていません。

### 全 11 規則に広げたとき

全 11 規則で流すと、違反が 175 件ありました。rustdoc が 164 件、type-per-file が 11 件で、ほかの規則の違反はありませんでした。rustdoc は doc コメントのまとまりごとに最初の日本語の行だけを数えるので、英語にした行はこれより多くあります。

- type-per-file：11 個の値オブジェクトのファイルから、エラーの enum（`ParseNodeIdError` など）を兄弟のファイル（`src/attractor/parse_node_id_error.rs` など）に分けました。`src/attractor.rs` が配線するので、公開のパス（`fraktory_domain::attractor::ParseNodeIdError`）は変わりません。Lean の生成ファイルでは型の名前空間が `attractor.parse_node_id_error` と `attractor.parse_timeout_error` に変わるので、証明の `open` に足しました。
- rustdoc：`src` と `tests` の `///` と `//!` を英語にしました。中身は変えていません。`//` のコメントは日本語のままです。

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
  - `src/attractor/decimal.rs` に足した日本語の `///` は落ちる（rustdoc）
  - `src/attractor/shape.rs` に足した2つ目の公開の型は落ちる（type-per-file）
  - `src/attractor/node_id.rs` に足した `#[cfg(test)] mod tests {}` は落ちる（tests-location）
  - `crates/fraktory-domain/examples/demo.rs` は落ちる（module-examples）
  - `src/kernel.rs` の `use std::vec::Vec;` は落ちる（cfg-std-forbid）
  - `src/adaptor/store.rs` の公開の構造体が持つ `crate::kernel::RegistryApi` は落ちる（port-adaptor-boundary）
  - `src/attractor/timeout.rs` に足した、ロックのガードを持ったままクロージャーを呼ぶコードは落ちる（lock-callback）
  - `scripts/syn-check.sh crates missing-directory` のように、ないパスを渡すと落ちる

## CI

必須の CI の `Rust and Quint` のジョブ（`Fraktory CI Gate` が結果を見る）で、Clippy の後に `Syn-check negative controls` と `Syn-check` を、変更の有無に関係なく毎回動かします。PR #36 の CI で測った所要時間は、キャッシュがないときの syn-check のビルドが約 42 秒（`jdx/mise-action` の段の中）、`Syn-check negative controls` と `Syn-check` の段がどちらも1秒未満です。ビルドした syn-check は `jdx/mise-action` が `mise.toml` の内容を鍵にキャッシュするので、`mise.toml` が変わらない限り次からはビルドしません。
