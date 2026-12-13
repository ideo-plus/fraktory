# fraktory のコーディング規約

builtin のコーディングポリシーに、fraktory の規約を足す。両者が食い違うときは、この節を優先する。

## crate の構成

| 項目 | 規約 |
|------|------|
| `fraktory-domain` | `#![no_std]` と `extern crate alloc`。I/O を構造で締め出す |
| 依存 | 外部の crate を使わない。serde を付けない。fraktor-rs に依存しない |
| モジュール | `src/attractor.rs` と `src/attractor/` の形。`mod.rs` は使わない |
| 型の置き方 | 公開する型は1ファイルに1つ。値オブジェクトとそのエラーの enum も分ける（`node_id.rs` と `parse_node_id_error.rs`）。親で `pub use` し、`attractor::NodeId` の形で使わせる |
| rustdoc | `///` と `//!` は英語で書く。日本語の説明は `//` のコメントか別の資料に置く |
| 構文の検査 | `mise run syn-check` の全規則を通す。規則と理由は `docs/syn-check.md` にある |

## 値オブジェクト（Always Valid と Domain Primitive）

存在する値は常に正しい。正しさは組み立ての入口だけで確かめ、型の内側では確かめ直さない。

| 規則 | 判定 |
|------|------|
| フィールド | 非公開。`pub`、`pub(crate)`、`pub(super)` のフィールドは REJECT |
| `parse(&str)` | 常に `Result<Self, XxxError>` を返す |
| `new(...)` | 失敗しうるときだけ `Result<Self, XxxError>`。失敗しないなら `Self` |
| エラー | 型ごとの enum。バリアントは失敗の理由ごと。`Other(String)` や `Unknown` は REJECT |
| `Default` | 実装しない。derive も REJECT |
| `FromStr` | 実装しない。入口は `parse` だけにする |
| 書き戻し | `Display`。`parse` と `Display` は往復する |
| 空の値 | 許さない。「未設定」は `Option<Vo>`。空文字を `None` にするのはドメインの外 |
| 型の外での組み立て | 構造体リテラルは、その型の固有 `impl` の中にだけ書く |
| 失敗の伝え方 | `Result` で返す。`panic!`、`unwrap`、`expect`、算術の桁あふれによるパニックは REJECT |
| 閉じた集合 | 種類が決まっている値は enum にし、`match` で網羅する。ワイルドカードで新しい種類を飲み込まない |

## 数値

- 桁あふれは `checked_*` で検出して `Err` にする。`as` による切り詰めを使わない。
- 0 を許さない量は `NonZeroU64` のような型で表し、検査を型に移す。

## 入れてはいけないコード

fraktory のライセンスは `MIT OR Apache-2.0`。方針の全体と検査の流し方は `docs/license-policy.md` にある。

| 項目 | 規約 |
|------|------|
| GPL・AGPL・LGPL のコード | 取り込むことも、読みながら写すことも REJECT。強いコピーレフトも弱いコピーレフトも含む |
| ライセンスや出所が分からないコード | REJECT。出典とライセンスを示せないコードは入れない |
| 対象 | 依存クレート、コード断片、生成したコード、スクリプト、CI のワークフロー、テストのコード |
| 依存を足すか上げたとき | `mise run deny-offline` を通す。設定は `deny.toml` にある |
| 検査で落ちたとき | `deny.toml` の `allow`・`exceptions` や `scanoss.json` に自分で足さない。オーナーの判断を仰ぐ |

{extends: coding}
