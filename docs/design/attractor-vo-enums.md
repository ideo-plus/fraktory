# Attractor の値オブジェクト: 土台と enum（#18 の PR1）

決定事項の正本は issue #18 の本文と knowledge `attractor-vo-design`（`prompts/knowledge/attractor-vo-design.md`）。この設計ファイルは、そこから PR1 の範囲を具体化したもので、決定事項を変えない。後の工程（設計レビュー、テスト、実装、検査）は、このファイルを正として進む。

## 目的と範囲

### 作るもの

1. `crates/fraktory-domain` を `#![no_std]` と `extern crate alloc` で組み直す。`tests/` の結合テストは別の crate なので std を使う。
2. 公開モジュール `fraktory_domain::attractor` を作る。`src/attractor.rs` と `src/attractor/` に置き、`mod.rs` は使わない。値オブジェクトは1型1ファイルにし、`attractor` 直下へ `pub use` で再エクスポートする。
3. enum の値オブジェクト5つと、HandlerType を組み立てる2つの型を作る: `Shape`、`HandlerType`（`BuiltInHandlerType`、`CustomHandlerType`）、`StageStatus`、`FidelityMode`、`ReasoningEffort`。
4. Shape から BuiltInHandlerType への対応（仕様 §2.8）を、ドメインの関数 `Shape::handler_type` として持つ。
5. PBT（proptest を `fraktory-domain` の dev-dependencies に追加）。
6. Quint のモデル `models/attractor/types.qnt` と `models/attractor/value_rules.qnt`、quint-connect による MBT。
7. `.qnt` の変異検査の本体（mise タスク `mutate-model`）。通常の CI で毎回走らせ、必須のゲートに含める。
8. Quint のダミー（`crates/fraktory-domain/tests/models/quint_connect_smoke.qnt`、`crates/fraktory-domain/tests/quint_connect.rs`）を削除し、mise のタスク、CI、文書の参照を直す。

### この PR で作らないもの

| もの | 理由 |
|------|------|
| `EdgeWeight`、`MaxRetries`、`Timeout` と、それらの参照モデル（MaxRetries→総実行回数、Timeout の量×単位→ミリ秒、EdgeWeight の比較） | PR2 の範囲 |
| `NodeId` | PR3 の範囲 |
| Lean の対象を `fraktory-domain` に切り替えること、`fraktory-verification-smoke` の削除 | PR2 の範囲。`scripts/verify-lean.sh` の `crate_dir` は `crates/fraktory-verification-smoke` のまま |
| 知らない Shape を codergen に落とす規則、`type` 属性と Shape の優先順位、空文字を `None` にする変換 | 決定事項で「ドメインの外（DOT の読み込み）」が扱う |
| 大文字小文字の揺れ、前後の空白の正規化 | 決定事項にない規則で、加えると `parse` と `Display` の対応が1対1でなくなる。正規化が要るなら外の層で行う |
| エラー型への `Display` と `core::error::Error` の実装 | 決定事項と order に要求がない。外の層が要るようになったときに足す |

## 仕様の値の綴り（要確認）

値の綴りは Attractor 仕様（strongdm/attractor の `attractor-spec.md`）で決まる。この工程はネットワークを使えず、仕様の本文を読めなかった。下の表の綴りのうち「リポジトリで確認」の列が「確認」でないものは、仕様の本文との照合が**未確認**である。PR を出す前に、ネットワークを使える工程かオーナーが、仕様 §2.8 と、StageStatus、fidelity、reasoning_effort の節に照らして確かめる（設計レビューの1回目もネットワークを使えず、照らせなかった）。種類の数は決定事項（Shape 9、StageStatus 5、FidelityMode 6、ReasoningEffort 3）と一致する。

| 型 | 綴り（`parse` が受け取り、`Display` が書く） | リポジトリで確認 |
|----|--------------------------------------------|------------------|
| Shape | `Mdiamond`、`Msquare`、`box`、`hexagon`、`diamond`、`component`、`tripleoctagon`、`parallelogram`、`house` | `Mdiamond`、`Msquare`、`box`、`parallelogram`、`hexagon`、`diamond` は `docs/takt/README.md` と `docs/takt/fraktory-domain-vo.dot` で確認。残り3つは未確認 |
| BuiltInHandlerType | `start`、`exit`、`codergen`、`wait.human`、`conditional`、`parallel`、`parallel.fan_in`、`tool`、`stack.manager_loop` | `codergen`、`tool`、`wait.human`、`conditional` は `docs/takt/README.md` で確認。残りは未確認 |
| StageStatus | `success`、`partial_success`、`retry`、`fail`、`skipped` | Outcome の5種類（`scripts/takt-generate.mjs` の `OUTCOMES`）と、DOT の小文字の条件 `outcome=success`、`outcome=fail`、`outcome=retry` で確認。`partial_success`、`skipped` の小文字の綴りは未確認 |
| FidelityMode | `full`、`truncate`、`compact`、`summary:low`、`summary:medium`、`summary:high` | 未確認 |
| ReasoningEffort | `low`、`medium`、`high` | 未確認 |

Shape → BuiltInHandlerType の対応（仕様 §2.8）:

| Shape | BuiltInHandlerType |
|-------|--------------------|
| `Mdiamond` | `start` |
| `Msquare` | `exit` |
| `box` | `codergen` |
| `hexagon` | `wait.human` |
| `diamond` | `conditional` |
| `component` | `parallel` |
| `tripleoctagon` | `parallel.fan_in` |
| `parallelogram` | `tool` |
| `house` | `stack.manager_loop` |

`box`→`codergen`、`hexagon`→`wait.human`、`diamond`→`conditional`、`parallelogram`→`tool` は `docs/takt/README.md` の「工程と Node の対応」と「使わない Node の種類」で確認した。残りは未確認。

綴りが仕様と違った場合は、この節の表を直すだけで済むよう、綴りは各型の名前の表（後述の `name`）と `value_rules.qnt` の名前の関数の2か所だけに置く。テストの期待値もこの表から作る。

## 型と関数

### crate とモジュール

```
crates/fraktory-domain/src/lib.rs              #![no_std]、extern crate alloc、pub mod attractor
crates/fraktory-domain/src/attractor.rs        mod 宣言と pub use
crates/fraktory-domain/src/attractor/shape.rs
crates/fraktory-domain/src/attractor/built_in_handler_type.rs
crates/fraktory-domain/src/attractor/custom_handler_type.rs
crates/fraktory-domain/src/attractor/handler_type.rs
crates/fraktory-domain/src/attractor/stage_status.rs
crates/fraktory-domain/src/attractor/fidelity_mode.rs
crates/fraktory-domain/src/attractor/reasoning_effort.rs
```

- `lib.rs` の既存の lint の設定（`missing_docs`、`unreachable_pub`、`missing_const_for_fn`、`must_use_candidate` など）は残す。公開する項目にはすべて doc コメントを付ける。
- 子モジュールは非公開（`mod shape;` と `mod parse_shape_error;`）にし、`attractor.rs` で `pub use shape::Shape;` と `pub use parse_shape_error::ParseShapeError;` のように型とエラー型を再エクスポートする。使う側は `fraktory_domain::attractor::Shape` と書く。
- エラーの enum は、兄弟のファイル（`parse_shape_error.rs`）に置く。syn-check の type-per-file が、1つのファイルに公開の型を1つだけ許すため（[syn-check.md](../syn-check.md)）。最初はその型のファイルに同居させていたが、全 11 規則を有効にしたときに分けた。
- `alloc` を使うのは `CustomHandlerType`（`alloc::string::String`）だけ。
- 本体の依存は追加しない。dev-dependencies に `proptest` を足す。既存の `quint-connect` と `serde`（MBT の `State` の `Deserialize` に使う）は dev-dependencies のまま残す。

### 閉じた enum（Shape、BuiltInHandlerType、StageStatus、FidelityMode、ReasoningEffort）

5つとも同じ形にする。Shape で示す。

```rust
/// 仕様 §2.8 の Node の形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
  Mdiamond, Msquare, Box, Hexagon, Diamond, Component, Tripleoctagon, Parallelogram, House,
}

/// `Shape::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseShapeError {
  /// 入力が空文字だった。未設定は `Option<Shape>` で表し、空文字を `None` にするのは外の層の仕事。
  Empty,
  /// 入力が Shape の名前の表にない。
  UnlistedName,
}

impl Shape {
  pub fn parse(text: &str) -> Result<Self, ParseShapeError>;
  #[must_use]
  pub const fn handler_type(self) -> BuiltInHandlerType;   // Shape だけが持つ
  const ALL: [Self; 9];                                     // 非公開
  const fn name(self) -> &'static str;                      // 非公開。名前の表
}

impl core::fmt::Display for Shape { /* f.write_str(self.name()) */ }
```

| 型 | バリアント | エラー型 |
|----|------------|----------|
| `Shape` | `Mdiamond`、`Msquare`、`Box`、`Hexagon`、`Diamond`、`Component`、`Tripleoctagon`、`Parallelogram`、`House` | `ParseShapeError { Empty, UnlistedName }` |
| `BuiltInHandlerType` | `Start`、`Exit`、`Codergen`、`WaitHuman`、`Conditional`、`Parallel`、`ParallelFanIn`、`Tool`、`StackManagerLoop` | `ParseBuiltInHandlerTypeError { Empty, UnlistedName }` |
| `StageStatus` | `Success`、`PartialSuccess`、`Retry`、`Fail`、`Skipped` | `ParseStageStatusError { Empty, UnlistedName }` |
| `FidelityMode` | `Full`、`Truncate`、`Compact`、`SummaryLow`、`SummaryMedium`、`SummaryHigh` | `ParseFidelityModeError { Empty, UnlistedName }` |
| `ReasoningEffort` | `Low`、`Medium`、`High` | `ParseReasoningEffortError { Empty, UnlistedName }` |

実装の規則:

- 名前の表は `name(self)` の網羅的な `match` 1か所だけに置く（ワイルドカードを使わない）。`parse` は `ALL` を走査して `name()` が `text` と一致するものを返し、`Display` は `name()` を書く。表が1つなので往復が崩れない。`ALL` にバリアントを書き漏らすと、そのバリアントが `parse` できなくなり、PBT の往復が失敗して見つかる。
- `parse` は空文字を先に `Empty` で返し、表にない文字列を `UnlistedName` で返す。比較は完全一致（大文字小文字を区別し、空白を削らない）。
- `UnlistedName` は「名前の表にない」という1つの理由を表すバリアントで、何でも入る `Other(String)` ではない。入力の文字列は持たせない（`Copy` に保ち、`alloc` を使わない）。
- `Default`、`FromStr` は実装しない。`PartialOrd`、`Hash` も要求がないので付けない。
- `Shape::handler_type` は網羅的な `match` で上の対応表を書く。`const fn` で `#[must_use]`。

### HandlerType

```rust
/// Node の handler の種類。組み込みか独自か。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerType {
  BuiltIn(BuiltInHandlerType),
  Custom(CustomHandlerType),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseHandlerTypeError {
  Empty,
}

impl HandlerType {
  pub fn parse(text: &str) -> Result<Self, ParseHandlerTypeError>;
}
impl core::fmt::Display for HandlerType { /* 中の型の Display に委ねる */ }
```

```rust
/// 組み込みの名前と重ならない、空でない独自の handler の名前。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomHandlerType(String);   // フィールドは非公開

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseCustomHandlerTypeError {
  Empty,
  /// 組み込みの handler の名前と同じだった。どの名前と重なったかを持つ。
  BuiltInName(BuiltInHandlerType),
}

impl CustomHandlerType {
  pub fn parse(text: &str) -> Result<Self, ParseCustomHandlerTypeError>;
}
impl core::fmt::Display for CustomHandlerType { /* 中の文字列をそのまま書く */ }
```

- `CustomHandlerType::parse`: 空文字なら `Empty`。`BuiltInHandlerType::parse(text)` が `Ok(b)` なら `BuiltInName(b)`。それ以外は `Self(String::from(text))`。構造体リテラルはこの固有 `impl` の中だけに書く。
- `HandlerType::parse` は `CustomHandlerType::parse` の結果で分ける: `Ok(c)` → `Custom(c)`、`Err(BuiltInName(b))` → `BuiltIn(b)`、`Err(Empty)` → `Err(ParseHandlerTypeError::Empty)`。`BuiltInName` が重なった組み込みの値を持つので、到達しない分岐（`unreachable!`）も、型の外での構造体リテラルも要らない。
- `HandlerType` のバリアントは公開（決定事項の形）。中の型が不変条件を守るので、`HandlerType::BuiltIn(x)` と `HandlerType::Custom(c)` を外から組み立てても正しい値しかできない。
- 独自の名前に、空でないこと、組み込みの名前と重ならないこと以外の制限（使える文字、長さ、空白）は付けない。決定事項にないため。
- `CustomHandlerType` に中の文字列を返すアクセサは付けない。書き戻しは `Display` で足りる。

## 不変条件

| 型 | 存在する値が満たす条件 |
|----|------------------------|
| `Shape` | 9種類のどれか。`name()` は互いに異なり、空でない |
| `BuiltInHandlerType` | 9種類のどれか。`name()` は互いに異なり、空でない |
| `StageStatus` | 5種類のどれか。名前は互いに異なり、空でない |
| `FidelityMode` | 6種類のどれか。名前は互いに異なり、空でない |
| `ReasoningEffort` | 3種類のどれか。名前は互いに異なり、空でない |
| `CustomHandlerType` | 中の文字列は空でなく、`BuiltInHandlerType` のどの名前とも一致しない |
| `HandlerType` | `BuiltIn` か `Custom`。`HandlerType::parse` が返す値は、組み込みの名前なら必ず `BuiltIn` で、`Custom` にならない |
| `Shape::handler_type` | 9つの Shape を9つの BuiltInHandlerType へ1対1に写す（仕様 §2.8 の表） |

## 性質

PBT（proptest）で守る性質。`tests/` に型ごとのファイルで置く。閉じた enum の生成器は `prop_oneof!` で全バリアントを出す。

| 番号 | 性質 | 対象 |
|------|------|------|
| P1 往復 | すべての値 `v` で `parse(&v.to_string()) == Ok(v)` | 閉じた enum 5つ、`CustomHandlerType`、`HandlerType` |
| P2 受理は名前の表だけ | 任意の `&str` `s` で、`parse(s)` が `Ok(v)` なら `v.to_string() == s`。`Err` なら `s` は名前の表にない | 閉じた enum 5つ |
| P3 構文の拒否 | 正しい名前を1か所だけ壊した文字列（1文字の挿入、削除、置換、大文字小文字の反転、前後への空白の付加）は、名前の表に偶然一致するものを除き、`Err(UnlistedName)` | 閉じた enum 5つ |
| P4 パニックしない | 任意の `&str`（`any::<String>()`）で `parse` がパニックしない | 7型すべて |
| P5 組み込みの名前は BuiltIn | 組み込みの名前9つで、`HandlerType::parse` は `BuiltIn` を返す | `HandlerType` |
| P6 独自の名前は Custom | 空でなく組み込みの名前と一致しない任意の文字列 `s` で、`HandlerType::parse(s) == Ok(Custom(c))` かつ `c.to_string() == s` | `HandlerType`、`CustomHandlerType` |
| P7 独自の名前の拒否 | 組み込みの名前 `b` で `CustomHandlerType::parse(&b.to_string()) == Err(BuiltInName(b))` | `CustomHandlerType` |

- P6 の生成器は、任意の空でない文字列に加え、組み込みの名前を1か所だけ壊した文字列（`Tool`、`tool `、`wait_human`、`parallel.fan` のような、境界の近くの入力）を混ぜる。組み込みの名前に一致したものは `prop_filter` で除く。
- P3 の生成器も、壊した結果が名前の表に一致したもの（と空文字）を `prop_filter` で除く。除く集合は「別の正しい名前になった入力」で、それらは P1 と P2 が受理を確かめる。
- 性質の範囲を狭めるものはない。

## モデル

### `models/attractor/types.qnt`

値オブジェクトに対応する Quint の型を置く。PR1 で作る型だけを置き、PR2 と PR3 の型はそれぞれの PR で足す。

```quint
module types {
  type Shape = Mdiamond | Msquare | Box | Hexagon | Diamond | Component | Tripleoctagon | Parallelogram | House
  type BuiltInHandlerType = Start | Exit | Codergen | WaitHuman | Conditional | Parallel | ParallelFanIn | Tool | StackManagerLoop
  type HandlerType = BuiltIn(BuiltInHandlerType) | Custom(str)
  type StageStatus = Success | PartialSuccess | Retry | Fail | Skipped
  type FidelityMode = Full | Truncate | Compact | SummaryLow | SummaryMedium | SummaryHigh
  type ReasoningEffort = Low | Medium | High
}
```

構成子の名前がほかの型や Quint の予約語と衝突して型検査に落ちる場合は、実装の工程で接頭辞を付けて直し、このファイルの表を直す（`mise run check-model` で確かめる）。

### `models/attractor/value_rules.qnt`

Shape→HandlerType の参照モデル。`import types.* from "./types"` で型を使う。

| 名前 | 種類 | 内容 |
|------|------|------|
| `SHAPES` | `pure val` | 9つの Shape の集合 |
| `BUILT_IN_HANDLER_TYPES` | `pure val` | 9つの BuiltInHandlerType の構成子を直接並べた集合。`SHAPES.map(handlerTypeOfShape)` から作らない（理由は表の下） |
| `shapeName(s)` | `pure def` | Shape の綴り（上の表） |
| `builtInHandlerName(h)` | `pure def` | BuiltInHandlerType の綴り（上の表） |
| `handlerTypeOfShape(s)` | `pure def` | 仕様 §2.8 の対応 |
| `shape_text: str` | 状態 | 直前に解決した Shape の `Display`。解決の前は `""` |
| `handler_text: str` | 状態 | 直前に解決した BuiltInHandlerType の `Display`。解決の前は `""` |
| `init` | action | `shape_text' = ""`、`handler_text' = ""` |
| `resolveShape` | action | `nondet name = SHAPES.map(shapeName).oneOf()` で Shape の綴りを選び、`shape_text' = name`、`handler_text' = builtInHandlerName(handlerTypeOfShape(s))`（`s` は `shapeName(s) == name` の Shape） |
| `step` | action | `any { resolveShape }`。`any` で包まないと quint-connect が action を `step` として報告し、driver の `resolveShape` に届かない（実装の工程で `Unimplemented action step` を確かめた） |
| `shapeMappingIsBijective` | 不変条件 | `SHAPES.map(handlerTypeOfShape).size() == SHAPES.size()` |
| `namesAreDistinct` | 不変条件 | `SHAPES.map(shapeName).size() == 9` かつ `BUILT_IN_HANDLER_TYPES.map(builtInHandlerName).size() == 9` |
| `terminalHandlersComeFromTerminalShapes` | 不変条件 | `(handler_text == "start") iff (shape_text == "Mdiamond")` かつ `(handler_text == "exit") iff (shape_text == "Msquare")` |
| `valueRulesInvariant` | 不変条件 | 上の3つの論理積。`verify-model` が使う |

- `BUILT_IN_HANDLER_TYPES` を `handlerTypeOfShape` と独立に定義するのは、不変条件どうしが同じ変異に巻き込まれないようにするためである。`SHAPES.map(handlerTypeOfShape)` から作ると、対応を1つ替えた変異（`house-maps-to-tool`、`mdiamond-maps-to-codergen`）で像が8要素になり、`namesAreDistinct` まで違反する。変異の判定は違反した不変条件の集合を宣言と完全一致で比べるので、どの不変条件がどの規則を守っているかを分けておく必要がある。
- `nondet` で選ぶのは Shape の値ではなく綴りの文字列にする。driver が受け取る引数を文字列にして、必ず `Shape::parse` を通すためである。
- 状態の `""` は「まだ解決していない」を表すテスト用の状態で、ドメインの値ではない。値オブジェクトの空の禁止とは関係しない。

### driver（`crates/fraktory-domain/tests/value_rules_mbt.rs`）

```rust
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct ValueRulesState { shape_text: String, handler_text: String }

struct ValueRulesDriver { resolved: Option<(Shape, BuiltInHandlerType)> }   // init 前の値を Default にしない

// switch!:
//   init                       => self.resolved = None
//   resolveShape(name: String) => let shape = Shape::parse(&name).map_err(|error| {
//                                   anyhow::anyhow!("driver parse failed: action=resolveShape Shape::parse({name:?}) -> {error:?}")
//                                 })?;
//                                 self.resolved = Some((shape, shape.handler_type()))
// State::from_driver: None なら両方 ""、Some なら shape.to_string() と handler.to_string()
```

### driver の変換の失敗の目印

- `Shape::parse` の失敗は、`map_err` で `anyhow::Error` に変えてから quint-connect に返す。エラー型の `Debug`（`{error:?}`）だけを使うので、エラー型に `Display` や `core::error::Error` は要らない。`anyhow` は `fraktory-domain` の dev-dependencies に既にあり、`Cargo.lock` で quint-connect 0.1.2 も `anyhow` に依存している（`Cargo.lock` の 568〜569 行）。
- quint-connect の `Result` のエラー型が `anyhow::Error` かは未確認（レジストリのソースを読めなかった）。実装の工程で確かめ、`anyhow::Error` でなければ、そのエラー型へ変換する。どちらの場合も、次の目印の文字列をそのまま出力に残す。
- 目印は、行の中の固定の文字列 `driver parse failed: action=<action の名前> `。照合器はこの目印を見つけたら、項目を `parse`、action を目印の `action=` の値として取り出す。action の名前を目印に入れるのは、quint-connect の出力の形式に頼らずに、driver の失敗がどの action で起きたかを決めるためである。
- 目印は driver の変換の失敗のときだけ出す。driver のほかのコードでは使わない。

- 照合は2つの `#[quint_run]` で行う。既存のダミーと同じ設定を引き継ぐ: 固定の種 `seed = "42"`、`max_samples = 8`、`max_steps = 16` の通常のテストと、種をランダムにした `max_samples = 200`、`max_steps = 32` の `#[ignore]` のテスト（週1回の `test-model-random`）。
- `spec` は crate から見た `../../models/attractor/value_rules.qnt`。
- driver は `Shape::parse` 以外の組み立て口を使わない。`Shape::Box` のようなバリアントを直接書かない。
- `Shape::parse` の失敗は、次の節の目印を付けたエラーとして quint-connect の `Result` に流す（`unwrap` を使わない。テストのコードでも、失敗した action を報告に残すため）。

### action と本番の関数の対応表

| Quint | 本番の関数 | 照合する項目 |
|-------|------------|--------------|
| `init` | なし（driver の状態を `None` にする） | `shape_text`、`handler_text` が `""` |
| `resolveShape` の `name` | `Shape::parse` | 失敗しないこと（失敗すれば driver がエラーを返す） |
| `resolveShape` の `shape_text'` | `Shape` の `Display` | `shape_text` |
| `resolveShape` の `handler_text'` | `Shape::handler_type` と `BuiltInHandlerType` の `Display` | `handler_text` |
| 不変条件 3つ | なし（参照モデルの表そのものの性質） | `quint verify` で検査 |

### 対応しないものと理由

| もの | 理由 |
|------|------|
| `StageStatus`、`FidelityMode`、`ReasoningEffort` | 決定事項の参照モデルに規則がない（名前の表だけで、値どうしの規則がない）。`types.qnt` に型だけを置き、`parse`/`Display` は PBT で守る |
| `HandlerType::parse`、`CustomHandlerType::parse` | 決定事項の参照モデルは Shape→HandlerType だけ。組み込みと独自の分類は P5〜P7 で守る |
| `parse` の拒否（`Empty`、`UnlistedName`） | 参照モデルは正しい入力の対応を表す。拒否は P2〜P4 で守る |
| PR2 の規則（MaxRetries、Timeout、EdgeWeight） | PR2 の範囲 |

### 検査の範囲の上限

- `quint verify --max-steps 5`（必須の CI）と `--max-steps 20`（週1回）。不変条件の2つは状態によらない表の性質で、残り1つも1手で全 Shape に届くので、5手で足りる。
- MBT は固定の種で 8本×16手（128回の `resolveShape`）。9つの Shape がすべて出ることを、実装の工程で `QUINT_VERBOSE=1 mise run test-model` の出力から確かめ、結果を実装のレポートに書く。出ない Shape があれば `max_samples` を増やす。どの Shape でも、名前と対応は P1 と例のテストが別に守る。

## `.qnt` の変異検査（`mise run mutate-model`）

### 置き場所

| もの | 置き場所 |
|------|----------|
| 本体 | `scripts/mutate-model.mjs`（Node。mise で Node 24.22.3 を固定済み。JSON の読み込みと、文字列の出現回数の数え上げを確実に書けるため） |
| 変異の定義 | `models/attractor/value_rules.mutants.json` |
| mise タスク | `[tasks.mutate-model]`、`depends = ["check-model"]`、`run = "node scripts/mutate-model.mjs models/attractor/value_rules.mutants.json"` |

### 変異の定義の形

```json
{
  "spec": "models/attractor/value_rules.qnt",
  "test": "value_rules_mbt",
  "actions": ["init", "resolveShape"],
  "state_fields": ["shape_text", "handler_text"],
  "invariants": ["shapeMappingIsBijective", "namesAreDistinct", "terminalHandlersComeFromTerminalShapes"],
  "mutants": [
    {
      "id": "house-maps-to-tool",
      "replace": { "from": "<元の文字列>", "to": "<置き換え>" },
      "expect": {
        "violated_invariants": ["shapeMappingIsBijective"],
        "mbt": { "action": "resolveShape", "item": "handler_text" }
      }
    }
  ]
}
```

- `item` は `state_fields` に並べた `State` のフィールド名（`shape_text`、`handler_text`）か、driver の変換の失敗を表す `parse`。`state_fields` は、宣言の検査と、自己検査の対照1、1b で項目を別のフィールドに替えるときに使う。
- `violated_invariants` は、その変異で違反が出るべき不変条件の集合。空でもよい（名前の綴りの変異のように、表の性質を崩さない変異）。

### 最初に入れる変異

| id | 置き換え | 期待する違反 | 期待する MBT の食い違い |
|----|----------|--------------|-------------------------|
| `house-maps-to-tool` | `handlerTypeOfShape` の `House => StackManagerLoop` を `House => Tool` | `shapeMappingIsBijective` | `resolveShape` / `handler_text` |
| `mdiamond-maps-to-codergen` | `Mdiamond => Start` を `Mdiamond => Codergen` | `shapeMappingIsBijective`、`terminalHandlersComeFromTerminalShapes` | `resolveShape` / `handler_text` |
| `fan-in-named-parallel` | `builtInHandlerName` の `ParallelFanIn => "parallel.fan_in"` を `ParallelFanIn => "parallel"` | `namesAreDistinct` | `resolveShape` / `handler_text` |
| `parallelogram-capitalized` | `shapeName` の `Parallelogram => "parallelogram"` を `Parallelogram => "Parallelogram"` | なし | `resolveShape` / `parse` |

3つの不変条件は、どれも少なくとも1つの変異に殺される。置き換えの `from` は、実装の工程で書いた `value_rules.qnt` の中でちょうど1か所に当たる文字列にする（`match` の腕の1行など）。

### 判定の手順

各変異について、次をすべて満たしたときだけ「拒否できた」と数える。1つでも拒否できない変異があれば、タスクは 0 以外で終わる。

1. `replace.from` が `spec` の中にちょうど1か所ある。0か所、2か所以上なら、変異の定義の誤りとして失敗にする。
2. リポジトリの追跡中と未追跡（無視されていない）ファイル（`git ls-files -co --exclude-standard`）を、OS の一時ディレクトリ（`os.tmpdir()` の下の `mkdtemp`）へ写し、写しの `spec` に置き換えを当てる。`spec` は、正規化したパスがリポジトリの中（写しでは写しの中）に収まるものだけを受け付け、外を指す定義（`../` で抜けるもの、絶対パス）は何も書かずに定義の誤りとして失敗にする。写しはリポジトリの外に置き、CI がまとめて検査するディレクトリに入れない。終わったら（失敗しても）消す。
3. 写しで `quint typecheck` が通る。通らない変異は定義の誤りとして失敗にする（型の誤りは振る舞いの食い違いではない）。
4. `invariants` の各不変条件について、写しで `quint verify --max-steps 5 --invariant <名前>` を流し、違反が出た不変条件の集合が `violated_invariants` と**一致**する。宣言にない不変条件の違反も、宣言した不変条件が違反しないことも、不一致として拒否と数えない。
5. 写しで `cargo test -p fraktory-domain --test <test> --locked` を流す（`CARGO_TARGET_DIR` はリポジトリの `target` を共有して依存の再ビルドを避ける）。テストが通ったら拒否できていない。失敗したら、出力から**最初に食い違った action と項目**を取り出し、`expect.mbt` と一致したときだけ拒否と数える。別の action や別の項目で落ちたもの、取り出せなかったものは、拒否と数えない（fraktor-rs #969 の誤判定を避ける）。

変異の前に、元のモデルで次を確かめる。満たさなければ失敗にする。

- `actions` のすべてが、固定の種で生成した操作列に1回以上出る。`quint run --mbt --seed 42 --max-samples 8 --max-steps 16 --out-itf <一時ファイル>` の ITF の `mbt::actionTaken` から数える（`--mbt` と `--out-itf` の綴りは実装の工程で Quint 0.32.0 の `quint run --help` で確かめる）。
- `invariants` のどれも、少なくとも1つの変異の `violated_invariants` に入っている（何も守っていない不変条件を残さない）。

### 食い違いの取り出し方と、判定器の自己検査

quint-connect 0.1.2 が照合の失敗をどう報告するか（action の名前と、期待した状態と実際の状態の出し方）は、この工程では未確認（ネットワークとレジストリのソースを読めなかった）。実装の工程で、次の順に決める。

1. 上の `house-maps-to-tool` と `parallelogram-capitalized` を手で当て、`QUINT_VERBOSE=1` で `cargo test` を流し、失敗の出力を記録する。
2. 状態の食い違い: 出力に失敗した action の名前が出ることを確かめる。項目は、期待した `State` と実際の `State`（`Debug` の表示）をフィールドごとに比べて、最初に違うフィールドとする。
3. driver の変換の失敗: 出力に「driver の変換の失敗の目印」がそのまま出ることを確かめる。照合器は目印から項目 `parse` と action を取り出す。
4. 照合器は、出力の中で最初に現れた失敗（目印か、状態の食い違いの報告の、先に出たほう）だけを使う。目印も状態の食い違いの報告も見つからない失敗（コンパイルの失敗、quint の起動の失敗、パニックなど）は、取り出せなかったものとして拒否と数えない。
5. 出力に action の名前か状態が出ない場合は、状態の食い違いの `expect.mbt` を判定できないので、この設計に戻す（FAIL）。

判定器が「落ちれば拒否」に退化していないことを、`mutate-model` の実行ごとに確かめる（自己検査）。

- 対照1: 1つ目の変異を、`expect.mbt.item` だけを別のフィールドに替えた宣言で判定し、「拒否できない」と判定されること。
- 対照1b: `parallelogram-capitalized` を、`expect.mbt.item` を `handler_text` に替えた宣言で判定し、「拒否できない」と判定されること（目印による `parse` の判定が、状態の食い違いと区別されていることを確かめる）。
- 対照2: 1つ目の変異を、`violated_invariants` から1つ抜いた宣言で判定し、「拒否できない」と判定されること。
- 対照3: `from` が2か所に当たる定義と、0か所の定義が、定義の誤りとして弾かれること。
- 対照4: 一時ディレクトリの中に作った写しに対し、写しの外を指す `spec`（`../` で抜けるものと絶対パス）で変異を書かせ、定義の誤りとして弾かれ、写しの外にファイルができないこと。

自己検査が期待どおりにならなければ、タスクは 0 以外で終わる。

## 証明

PR1 では Lean の証明を作らない。決定事項の Lean の対象は Timeout、MaxRetries、EdgeWeight、NodeId で、どれも PR2、PR3 の範囲。`scripts/verify-lean.sh` の `crate_dir` は `crates/fraktory-verification-smoke` のままにする。

## 壊しうる入力

| 入力 | 期待 |
|------|------|
| `""` | 7型すべてで `Err(...::Empty)` |
| `" "`、`"\t"`、`"\n"` | 閉じた enum は `Err(UnlistedName)`。`CustomHandlerType` と `HandlerType` は空でなく組み込みの名前でもないので `Custom` として受け取る（決定事項に空白の制限がないため） |
| 前後に空白の付いた正しい名前（`" box"`、`"box\n"`、`"tool "`） | 閉じた enum は `Err(UnlistedName)`。`HandlerType::parse("tool ")` は組み込みの名前と一致しないので `Custom` |
| 大文字小文字の違い（`"Box"`、`"mdiamond"`、`"SUCCESS"`、`"Tool"`） | 閉じた enum は `Err(UnlistedName)`。`HandlerType::parse("Tool")` は `Custom` |
| 区切りの違い（`"partial-success"`、`"summary_low"`、`"summary:"`、`"wait_human"`、`"parallel.fan"`） | 閉じた enum は `Err(UnlistedName)`。`HandlerType` では `Custom` |
| 名前の接頭辞と延長（`"summary"`、`"summary:lowest"`、`"boxx"`） | `Err(UnlistedName)` |
| 組み込みの名前9つ | `CustomHandlerType::parse` は `Err(BuiltInName(b))`、`HandlerType::parse` は `BuiltIn(b)` |
| 仕様にない Shape（`"ellipse"`、`"circle"`） | `Shape::parse` は `Err(UnlistedName)`。codergen に落とすのはドメインの外 |
| 多バイト文字、制御文字、NUL、非常に長い文字列 | パニックしない（P4）。閉じた enum は `Err(UnlistedName)`、`HandlerType` は `Custom` |
| `.qnt` の変異の `from` が0か所、2か所以上 | 変異の定義の誤りとして `mutate-model` が失敗する |

## テストの一覧

先に書いて失敗させるテスト（RED）。実装の前は `attractor` モジュールがないのでコンパイルに失敗し、失敗の場所は追加したテストのファイルを指す。

### 例と PBT（`crates/fraktory-domain/tests/names/`。1つのテストの crate `tests/names/main.rs` にまとめている）

| ファイル | テスト | 守る振る舞い |
|----------|--------|--------------|
| `shape.rs` | 9つの綴りがそれぞれのバリアントになる | 仕様の綴りの受理 |
| | 空文字は `Empty` | 空の禁止 |
| | `ellipse`、`Box`、`" box"` は `UnlistedName` | 知らない名前と揺れの拒否 |
| | `handler_type` が §2.8 の表どおり（9件） | Shape→BuiltInHandlerType の対応 |
| | P1、P2、P3、P4 | 往復、受理は表だけ、構文の拒否、パニックしない |
| `built_in_handler_type.rs` | 9つの綴り、空文字、揺れ（`wait_human`、`Tool`） | 受理と拒否 |
| | P1、P2、P3、P4 | 同上 |
| `custom_handler_type.rs` | 組み込みの名前9つは `BuiltInName(b)` | 組み込みの名前との重なりの拒否 |
| | 空文字は `Empty` | 空の禁止 |
| | `my.handler` が受理され、`Display` が同じ文字列を書く | 独自の名前の受理と書き戻し |
| | P1、P4、P6（`CustomHandlerType` の側）、P7 | 往復、パニックしない、受理、拒否 |
| `handler_type.rs` | 組み込みの名前9つは `BuiltIn`、`Tool` と `"tool "` は `Custom`、空文字は `Empty` | 分類 |
| | P1、P4、P5、P6 | 往復、パニックしない、分類 |
| `stage_status.rs` | 5つの綴り、空文字、揺れ（`SUCCESS`、`partial-success`） | 受理と拒否 |
| | P1、P2、P3、P4 | 同上 |
| `fidelity_mode.rs` | 6つの綴り、空文字、揺れ（`summary`、`summary:`、`summary_low`、`summary:lowest`） | 受理と拒否 |
| | P1、P2、P3、P4 | 同上 |
| `reasoning_effort.rs` | 3つの綴り、空文字、揺れ（`Low`、`med`） | 受理と拒否 |
| | P1、P2、P3、P4 | 同上 |

- proptest が保存する `crates/fraktory-domain/proptest-regressions/` はコミットする。
- `Default`、`FromStr` を実装しないこと、フィールドが非公開であることは、テストで固定しない（観測できる振る舞いではない）。レビューの工程で確かめる。

### MBT（`crates/fraktory-domain/tests/value_rules_mbt.rs`）

| テスト | 守る振る舞い |
|--------|--------------|
| 固定の種の `#[quint_run]` | `Shape::parse`、`Shape` の `Display`、`Shape::handler_type`、`BuiltInHandlerType` の `Display` が参照モデルと一致する |
| 種をランダムにした `#[quint_run]`（`#[ignore]`） | 同上を多くの操作列で（週1回） |

### 変異検査

`mise run mutate-model` の4つの変異と、判定器の自己検査3つ（上述）。

## 検査

### この変更で動く検査ゲート

| ゲート | 動くか | 内容 |
|--------|--------|------|
| Rust（`gate.sh rust`） | 動く | `cargo fmt --check`、`cargo clippy --workspace --all-targets -D warnings`、`cargo test --workspace`（PBT と固定の種の MBT を含む） |
| Quint（`gate.sh quint`） | 動く | `mise run verify-model`（型検査と `valueRulesInvariant`）、`mise run test-model` |
| `.qnt` の変異（`gate.sh qnt-mutants`） | 動く | `mise run mutate-model` |
| Lean（`gate.sh lean`） | 動かない（SKIPPED） | Lean の対象は `crates/fraktory-verification-smoke` のままで、それと `verification/lean/` を変えない。切り替えは PR2 |
| cargo-mutants（`gate.sh mutants`） | 動く | `crates/fraktory-domain/src/` の差分に当たる変異。`name` の腕、`handler_type` の腕、`parse` の分岐、`Display` の変異は、P1 と例のテストが見分ける。除外は作らない |

### mise タスクの変更

| タスク | 変更後 |
|--------|--------|
| `check-model` | `quint typecheck models/attractor/types.qnt` と `quint typecheck models/attractor/value_rules.qnt` |
| `verify-model` | `quint verify --max-steps ${QUINT_VERIFY_MAX_STEPS:-5} --invariant valueRulesInvariant models/attractor/value_rules.qnt` |
| `test-model` | `cargo test -p fraktory-domain --test value_rules_mbt --locked -- --nocapture` |
| `test-model-random` | `cargo test -p fraktory-domain --test value_rules_mbt --locked -- --ignored --nocapture` |
| `mutate-model`（新規） | `node scripts/mutate-model.mjs models/attractor/value_rules.mutants.json`。`depends = ["check-model"]` |

### CI の変更

- `.github/workflows/ci.yml` の `check` ジョブで、`Quint model type check and invariants` の次、`Workspace tests` の前に `mise run mutate-model` の手順を足す。`Fraktory CI Gate` は `needs.ci.result` が success であることを求めるので、この手順の失敗は必須のゲートを落とす。
- `verification-weekly.yml` はタスクの名前が変わらないので直さない。

### 削除と参照の付け替え

| 削除するもの | 付け替える参照 |
|--------------|----------------|
| `crates/fraktory-domain/tests/models/quint_connect_smoke.qnt` | `mise.toml` の `check-model`、`verify-model` |
| `crates/fraktory-domain/tests/quint_connect.rs` | `mise.toml` の `test-model`、`test-model-random` |
| ― | `docs/testing.md` の「導入確認用のモデルとテスト」と「不変条件の検査」を、Attractor のモデル、`mutate-model`、PBT の説明に書き換える |

`docs/lean-verification.md` の `quint_connect` の記述は、Charon で試したときの経緯（結合テストが使う crate の名前）なので直さない。`prompts/knowledge/` と `.takt/facets/knowledge/` の記述は決定事項と手順の説明で、PR1 の後も正しいので直さない。

## 未確認のまま残るもの

決定事項で決まらない問いは残っていない。次は事実の確認で、後の工程で確かめる。

| 項目 | 確かめる工程と方法 |
|------|--------------------|
| 仕様の値の綴り（「仕様の値の綴り」の節の未確認のもの） | ネットワークを使える工程かオーナーが、PR を出す前に `attractor-spec.md` の §2.8 と、StageStatus、fidelity、reasoning_effort の節に照らす（設計レビューの1回目もネットワークを使えず、照合できていない） |
| quint-connect 0.1.2 の照合の失敗の出力形式 | 実装。「食い違いの取り出し方と、判定器の自己検査」の手順 |
| quint-connect 0.1.2 の `Result` のエラー型 | 実装。`anyhow::Error` でなければ、目印を残したままそのエラー型へ変換する（「driver の変換の失敗の目印」） |
| `mutate-model` が CI の `check` ジョブの `timeout-minutes: 18` に収まること | 実装。手元で `mise run mutate-model` の所要時間を測り、実装のレポートに書く。収まらなければ、変異を減らさずに `timeout-minutes` を上げる（検査の範囲は狭めない） |
| Quint 0.32.0 の `quint run` の MBT 出力のオプションの綴り | 実装。`quint run --help` |
| `types.qnt` の構成子の名前が衝突しないこと | 実装。`mise run check-model` |
| 固定の種で9つの Shape がすべて出ること | 実装。`QUINT_VERBOSE=1 mise run test-model` |

## レビュー対応

### 設計レビュー 1回目

| 指摘 | 対応 | 内容 |
|------|------|------|
| F-001 照合器が「項目 `parse`」を見分ける手段が決まっていない | 直した | 「driver の変換の失敗の目印」の節を足した。`Shape::parse` の失敗は `map_err` で `anyhow::anyhow!` に変え、固定の目印 `driver parse failed: action=<action の名前> ` を付ける。エラー型は `Debug` だけを使い、`Display` と `core::error::Error` は要らない。照合器は目印から項目 `parse` と action を取り出し、最初に現れた失敗だけを使い、目印も状態の食い違いもない失敗を拒否と数えない（「食い違いの取り出し方」の手順 3、4）。自己検査に、目印の判定を状態の食い違いと区別できることを確かめる対照1b を足した。quint-connect の `Result` のエラー型は未確認のまま、実装の工程で確かめるとした |
| F-002 `namesAreDistinct` が使う BuiltInHandlerType の集合が定義されていない | 直した | `value_rules.qnt` の表に `BUILT_IN_HANDLER_TYPES`（9つの構成子を直接並べた集合）を足し、`namesAreDistinct` をその集合で定義した。`SHAPES.map(handlerTypeOfShape)` から作らない理由（違反した不変条件の集合を完全一致で比べるため）を表の下に書いた |
| 未確認: 仕様の値の綴り | 直さない（この工程では照合できない） | この工程もネットワークを使えない（`gh`、WebFetch、WebSearch、`curl` はどれも承認が要った）。「未確認のまま残るもの」で、PR を出す前にネットワークを使える工程かオーナーが照合すると書き直した |
| 未確認: CI の時間 | 未確認の表に足した | 実装の工程で所要時間を測る。収まらないときは、変異を減らさずに `timeout-minutes` を上げる |
