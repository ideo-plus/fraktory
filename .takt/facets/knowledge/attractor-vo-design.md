# Attractor の値オブジェクトの設計（#18 の決定事項）

Attractor 仕様（https://github.com/strongdm/attractor の attractor-spec.md）のドメインモデルを、`fraktory-domain` に型として表現する。まず値オブジェクトから始める。2026-12-04 にオーナーと合意した決定事項で、変えるときはオーナーの判断が要る。

## 構成

- `fraktory_domain::attractor` を公開モジュールにし、attractor-spec のドメインだけを入れる。coding-agent-loop-spec と unified-llm-spec は対象外。
- `src/attractor.rs` と `src/attractor/` を使い、`mod.rs` は使わない。値オブジェクトは1型1ファイルで置き、`attractor::NodeId` のように再エクスポートする。
- crate は `#![no_std]` と `extern crate alloc` で組む。
- serde は付けない。fraktor-rs にも依存しない。

## 値オブジェクトの形

- フィールドは非公開。
- `parse(&str)` は常に `Result<Self, XxxError>` を返す。`new(...)` は失敗しうるときだけ `Result` を返す。
- エラーは型ごとの enum。`Default` は実装しない。外部の crate は使わない。
- 書き戻しは `Display`。`FromStr` は実装しない。
- 空の値は許さない。仕様の「空文字は未設定」は `Option<Vo>` で表す。

## 最初の一式

| 型 | 値の規則 | parse | new |
|----|----------|-------|-----|
| NodeId | `[A-Za-z_][A-Za-z0-9_]*` | Result | なし |
| Shape | 9種類の閉じた enum | Result | なし |
| HandlerType | `BuiltIn(BuiltInHandlerType)` と `Custom(CustomHandlerType)`。Custom は空でなく、組み込みの名前と重ならない | Result | なし |
| StageStatus | 5種類 | Result | なし |
| FidelityMode | 6種類 | Result | なし |
| ReasoningEffort | 3種類 | Result | なし |
| EdgeWeight | i64 | Result | `new(i64) -> Self` |
| MaxRetries | u32 | Result | `new(u32) -> Self` |
| Timeout | ms/s/m/h/d。値はミリ秒の `NonZeroU64` | Result | `new(NonZeroU64) -> Self` |

- 知らない Shape を codergen に落とす規則は、ドメインの外（DOT の読み込み）で扱う。
- Timeout の `Display` は、割り切れる中で一番大きい単位で書く。量は1以上の10進整数で、u64 を超えたら Err にする。

## 検証

- PBT（proptest）: 文字列の構文と `parse`/`Display` の往復。
- MBT（Quint）: `models/attractor/types.qnt` に値オブジェクトに対応する Quint の型を置く。`models/attractor/value_rules.qnt` に参照モデルを置く（Shape→HandlerType、MaxRetries→総実行回数、Timeout の量×単位→ミリ秒、EdgeWeight の比較）。driver では必ず `parse`/`new` を通して変換する。
- Lean（Aeneas）: Timeout、MaxRetries、EdgeWeight、NodeId で、すべての入力でパニックしないことと不変条件を証明する。NodeId は変換できるかを先に試す。
- ミューテーションテスト: `.qnt` の変異は通常の CI で毎回走らせ、必須のゲートに含める。判定は、最初に食い違った action と項目を名指して照合する。cargo-mutants は週1回と workflow_dispatch で別に走らせ、TAKT の workflow では `--in-diff` で流す。
- Quint は、壊した版で違反が出ること、全 action が起きること、本番の関数との対応表がそろってから合格とする。
- 本物が通った PR で、ダミーの `fraktory-verification-smoke` と `quint_connect_smoke` を削除する。

## PR の分け方

| PR | 範囲 |
|----|------|
| PR1 | attractor モジュール、no_std、enum 5つ、Quint の型、Shape→HandlerType の MBT、PBT、Quint のダミーの削除、`.qnt` の変異検査の本体。最初の工程で設計ファイルを書き、独立レビューを通す |
| PR2 | EdgeWeight、MaxRetries、Timeout、MBT、Lean の証明、Lean の対象を fraktory-domain に切り替え、verification-smoke を削除 |
| PR3 | NodeId、PBT、Lean の変換の試行 |

PR は `Refs #18` で参照し、最後の PR で `Closes #18` にする。
