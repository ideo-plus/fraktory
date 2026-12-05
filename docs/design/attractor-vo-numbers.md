# Attractor の値オブジェクト: 数値の3つと Lean の証明（#18 の PR2）

決定事項の正本は issue #18 の本文と knowledge `attractor-vo-design`（`prompts/knowledge/attractor-vo-design.md`）。この設計ファイルは、そこから PR2 の範囲を具体化したもので、決定事項を変えない。書き方は PR1 の [attractor-vo-enums.md](attractor-vo-enums.md) に合わせる。後の工程（設計レビュー、テスト、実装、検査）は、このファイルを正として進む。

## 目的と範囲

### 作るもの

1. 値オブジェクト3つを `crates/fraktory-domain/src/attractor/` に1型1ファイルで置き、`attractor` 直下へ再エクスポートする: `EdgeWeight`、`MaxRetries`、`Timeout`。
2. 3つが共有する10進数の読み取りを、非公開の補助モジュール `attractor/decimal.rs` に置く（値オブジェクトではない）。
3. PBT（proptest）。型ごとのファイルを `crates/fraktory-domain/tests/` に置く。
4. Quint: `models/attractor/types.qnt` に型を足し、`models/attractor/value_rules.qnt` に MaxRetries→総実行回数、Timeout の量×単位→ミリ秒、EdgeWeight の比較の参照モデルを足す。driver（`tests/value_rules_mbt.rs`）に3つの action を足す。`models/attractor/value_rules.mutants.json` に足した規則の変異を足す。
5. Lean（Aeneas）: 変換の対象を `fraktory-verification-smoke` から `fraktory-domain` に切り替える（`scripts/verify-lean.sh`、`verification/lean/`、CI の Lean のジョブの変更判定、文書）。MaxRetries の総実行回数、Timeout の量×単位→ミリ秒、EdgeWeight の比較について、パニックしないことと不変条件を証明する。
6. `crates/fraktory-verification-smoke` を削除し、参照を付け替える。

### この PR で作らないもの

| もの | 理由 |
|------|------|
| `NodeId` と、その Lean の変換の試行 | PR3 の範囲 |
| 空文字を `None` にする変換、DOT の属性の読み込み | 決定事項で「ドメインの外」が扱う |
| 前後の空白の除去、大文字の単位（`5S`）、小数（`1.5s`）、単位の組み合わせ（`1h30m`） | 決定事項にない。Timeout の量は「1以上の10進整数」、単位は5つと決まっている |
| `parse` 全体の Lean の証明 | order の Lean の対象は「量×単位→ミリ秒」「総実行回数」「比較」の3つ。文字列の走査は Aeneas で axiom になる関数（`str::as_bytes`、`u8::is_ascii_digit`）を通り、`NonZeroU64` の生成と取り出しも axiom になる（「証明」の節）。`parse` は PBT で守る |
| `MaxRetries`、`Timeout` の `Ord`、3つの `Hash` | 要求がない。EdgeWeight の `Ord` だけが order にある |
| エラー型への `Display` と `core::error::Error` の実装 | PR1 と同じ理由（要求がない） |

## 解釈して決めたこと

決定事項と order の文言から直接導いたもの。新しい規則は足していない。

| 項目 | 決めたこと | 根拠 |
|------|------------|------|
| 「10進整数」の先頭の0 | 受け取る（`007`→7、`000ms`→ZeroAmount）。`Display` は先頭の0を書かない | 「10進整数」は数字の並びで、先頭の0を禁じる文言がない。knowledge proptest の「正規形」（`s` と `to_string()` は一致しなくてよい）の対象になる |
| EdgeWeight の符号 | `-` と `+` を1つだけ先頭に受け取る。`Display` は負のときだけ `-` を書く。`-0`、`+0` は 0 | order は「符号つきの10進整数」。Timeout で「符号」を Err にすると書いた箇所と同じ語で、`+` と `-` の両方を指す |
| MaxRetries の符号 | `-1` も `+1` も Err（NotDecimal） | order は「`-1` は Err」。knowledge architecture の Domain Primitive の例（MaxRetries）は数字だけを受け取る |
| Timeout の量の上限 | 量そのものが u64 を超えるもの（21桁など）も、量×単位が u64 を超えるものも Err（Overflow） | 決定事項「ミリ秒にして u64 を超えるものは Err」。量が u64 を超えれば、ミリ秒も u64 を超える |
| Timeout の 0 | 量が 0 なら Err（ZeroAmount） | 決定事項「量は1以上」と、値が `NonZeroU64` |
| Timeout のミリ秒の取り出し | `Timeout::millis(self) -> NonZeroU64` を公開する | 決定事項の参照モデル「量×単位→ミリ秒」を本番と照合するには、ミリ秒を読む口が要る（`Display` は単位を正規化するので、ミリ秒そのものは読めない）。フィールドは非公開のまま |

## 型と関数

### crate とモジュール

```
crates/fraktory-domain/src/attractor.rs                 mod 宣言と pub use を足す
crates/fraktory-domain/src/attractor/decimal.rs         非公開。10進数の読み取り
crates/fraktory-domain/src/attractor/edge_weight.rs
crates/fraktory-domain/src/attractor/max_retries.rs
crates/fraktory-domain/src/attractor/timeout.rs         TimeUnit（非公開）も置く
```

- `attractor.rs` に `mod decimal; mod edge_weight; mod max_retries; mod timeout;` を足し、`pub use edge_weight::{EdgeWeight, ParseEdgeWeightError};`、`pub use max_retries::{MaxRetries, ParseMaxRetriesError};`、`pub use timeout::{ParseTimeoutError, Timeout};` を足す。`decimal` と `TimeUnit` は再エクスポートしない。
- `lib.rs` の lint はそのまま。公開する項目にはすべて doc コメントを付ける。
- 本体の依存は足さない。`alloc` も使わない（3つとも `Copy`）。
- `as` を使わない。広げる変換は `u64::from`、狭める変換は `try_from` を使う。

### decimal（非公開の補助）

```rust
/// 先頭から続く ASCII の数字のバイト数。
pub(super) const fn leading_digit_count(bytes: &[u8]) -> usize;

/// 数字の並び `digits` を10進数として読む。数字でないバイトがあるか、値が u64::MAX を超えれば None。
pub(super) const fn decimal_value(digits: &[u8]) -> Option<u64>;
```

- どちらも添字の `while` ループで書く（Aeneas が変換できる形。「証明」の節の試行で確かめた）。`decimal_value` は `checked_mul(10)` と `checked_add` で桁あふれを検出する。`b - b'0'` は数字と確かめた後だけ計算するので、引き算はあふれない。
- 呼び出し側は、構文（数字だけか）を先に確かめてから `decimal_value` を呼ぶ。こうすると「21桁の数字の後ろに `x`」のような入力は、構文の誤りとして報告される（値の誤りより構文の誤りを先に報告する）。`decimal_value` が数字でないバイトで None を返すのは、関数がどの入力でもパニックしないためで、呼び出し側はそこに頼らない。
- 3つの型で「10進数の構文と、u64 への読み取り」という同じ知識を共有するので、1か所に置く。

### EdgeWeight

```rust
/// Edge の重み（i64）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EdgeWeight(i64);

/// `EdgeWeight::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseEdgeWeightError {
  /// 入力が空文字だった。
  Empty,
  /// 符号（`+` か `-`、高々1つ）と1つ以上の ASCII の数字の並び、になっていない。
  NotDecimal,
  /// 10進整数としては正しいが、i64 の範囲（-9223372036854775808..=9223372036854775807）の外。
  OutOfRange,
}

impl EdgeWeight {
  #[must_use]
  pub const fn new(value: i64) -> Self;
  pub fn parse(text: &str) -> Result<Self, ParseEdgeWeightError>;
}
impl core::fmt::Display for EdgeWeight { /* i64 の10進表記 */ }
```

`parse` の手順:

1. 空文字なら `Empty`。
2. 先頭の1バイトが `+` か `-` なら符号として外す。残り（大きさの部分）が空か、`leading_digit_count` が長さと一致しなければ `NotDecimal`（`-`、`+`、`--1`、`+-1`、`1.0`、` 1` など）。
3. `decimal_value` が None なら `OutOfRange`。
4. 正なら `i64::try_from(大きさ)`、負なら `0_i64.checked_sub_unsigned(大きさ)`。失敗すれば `OutOfRange`。

`Ord` は derive する。Lean で証明できない場合の書き直しは「証明」の節に書く。

### MaxRetries

```rust
/// 最初の実行に加えて試す回数（u32）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxRetries(u32);

/// `MaxRetries::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMaxRetriesError {
  /// 入力が空文字だった。
  Empty,
  /// ASCII の数字だけの並びではない（符号、空白、小数点を含む）。
  NotDecimal,
  /// 数字だけの並びだが、u32 の上限を超える。
  Overflow,
}

impl MaxRetries {
  #[must_use]
  pub const fn new(value: u32) -> Self;
  pub fn parse(text: &str) -> Result<Self, ParseMaxRetriesError>;
  /// 最初の実行を含めた総実行回数（試す回数 + 1）。u32::MAX でも 4294967296 を返し、桁あふれしない。
  #[must_use]
  pub fn total_attempts(self) -> u64;   // u64::from(self.0) + 1
}
impl core::fmt::Display for MaxRetries { /* u32 の10進表記 */ }
```

`parse` の手順: 空文字なら `Empty`。`leading_digit_count` が長さと一致しなければ `NotDecimal`。`decimal_value` が None か、`u32::try_from` が失敗すれば `Overflow`。

`total_attempts` は `const fn` にできれば `const fn` にする（clippy の `missing_const_for_fn` に従う）。

### Timeout

```rust
/// 時間の長さ。値はミリ秒の NonZeroU64。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeout(NonZeroU64);

/// `Timeout::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseTimeoutError {
  /// 入力が空文字だった。
  Empty,
  /// 量（先頭の ASCII の数字の並び）がない。符号、空白、単位で始まる入力。
  NotDecimal,
  /// 量の後ろに単位がない。
  MissingUnit,
  /// 量の後ろが、ms、s、m、h、d のどれとも完全には一致しない。
  UnknownUnit,
  /// 量が 0 だった。
  ZeroAmount,
  /// 量、またはミリ秒にした値が u64 を超える。
  Overflow,
}

impl Timeout {
  #[must_use]
  pub const fn new(millis: NonZeroU64) -> Self;
  pub fn parse(text: &str) -> Result<Self, ParseTimeoutError>;
  /// ミリ秒の値。
  #[must_use]
  pub const fn millis(self) -> NonZeroU64;
}
impl core::fmt::Display for Timeout { /* 割り切れる中で一番大きい単位で「量 + 単位」 */ }
```

非公開の `TimeUnit`（同じファイル。Timeout の `parse` と `Display` だけが使う補助型）:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeUnit { Millisecond, Second, Minute, Hour, Day }

impl TimeUnit {
  const ALL: [Self; 5];
  /// 綴りの表。ms、s、m、h、d。
  const fn name(self) -> &'static str;
  /// 1単位のミリ秒の表。1、1000、60000、3600000、86400000。
  const fn millis(self) -> u64;
  /// 量×単位→ミリ秒。u64 に収まれば Ok、収まらなければ Err(Overflow)。Lean の証明の対象。
  const fn millis_of(self, amount: u64) -> Result<u64, ParseTimeoutError>;
}
```

- `millis_of` は `match amount.checked_mul(self.millis()) { Some(ms) => Ok(ms), None => Err(ParseTimeoutError::Overflow) }` と書く（Aeneas が透明に変換できる形。試行で確かめた）。
- 綴りの表は `name` の網羅的な `match` 1か所、ミリ秒の表は `millis` の網羅的な `match` 1か所だけに置く（ワイルドカードを使わない）。

`parse` の手順（先の検査ほど優先する）:

1. 空文字なら `Empty`。
2. `n = leading_digit_count(bytes)`。`n == 0` なら `NotDecimal`。
3. 残り（`bytes` の `n` から後ろ。`n` は長さ以下なので切り分けはパニックしない）が空なら `MissingUnit`。`TimeUnit::ALL` のどの `name()` とも完全に一致しなければ `UnknownUnit`。
4. 量（先頭の `n` バイト）の `decimal_value` が None なら `Overflow`。
5. `unit.millis_of(amount)` が `Err` ならそれを返す（`Overflow`）。
6. `NonZeroU64::new(ms)` が None なら `ZeroAmount`（単位は1以上なので、ms が 0 になるのは量が 0 のときだけ）。

`Display`: ミリ秒 `ms` について、`Day`、`Hour`、`Minute`、`Second` の順に `ms % unit.millis() == 0` を調べ、最初に割り切れる単位で `ms / unit.millis()` と `name()` を書く。どれでも割り切れなければ `Millisecond`。`if` の連鎖の最後を `Millisecond` にするので、到達しない分岐はない。

## 不変条件

| 型・関数 | 存在する値・返す値が満たす条件 |
|----------|--------------------------------|
| `EdgeWeight` | i64 の任意の値。`cmp` は中の i64 の大小と一致する全順序 |
| `MaxRetries` | u32 の任意の値 |
| `MaxRetries::total_attempts` | 中の値 + 1 に等しく、1 以上 4294967296 以下。どの値でもパニックしない |
| `Timeout` | ミリ秒は 1 以上 u64::MAX 以下（`NonZeroU64` が型で守る） |
| `TimeUnit::millis_of` | 量×単位のミリ秒が u64 に収まるなら `Ok(量×単位のミリ秒)`、収まらないなら必ず `Err(Overflow)`。どの入力でもパニックしない |
| `Timeout` の `Display` | 書いた「量 + 単位」について、量×単位のミリ秒 = 値。単位は値を割り切る中で一番大きい |
| `parse` と `Display`（3つとも） | `parse(&v.to_string()) == Ok(v)` |

## 性質

PBT（proptest）で守る性質。`tests/` に型ごとのファイルで置く。

### EdgeWeight（`tests/edge_weight.rs`）

| 番号 | 性質 |
|------|------|
| E1 往復 | 任意の i64 `v` で `parse(&EdgeWeight::new(v).to_string()) == Ok(EdgeWeight::new(v))` |
| E2 受理 | 任意の i64 `v` から、先頭の0（0〜20個）と符号の書き方（`v >= 0` なら符号なしか `+`、`v < 0` なら `-`。`v == 0` は `-0` も）を変えて作った文字列は `Ok(EdgeWeight::new(v))` |
| E3 正規形 | E2 で作った文字列 `s` で、`parse(s)` の値の `to_string()` は `-?(0\|[1-9][0-9]*)` に合い、`-0` でない |
| E4 構文の拒否 | E2 の文字列を1か所だけ壊したもの（数字でない ASCII 文字か多バイト文字の挿入、前後への空白の付加、`.` の挿入、符号の重複、数字をすべて消す）は `Err(NotDecimal)`。壊した結果がまだ正しい文字列になったものと、空になったもの（符号のない文字列から数字をすべて消した場合。例のテストで `Empty` を確かめる）は除く |
| E5 範囲の拒否 | i64 の範囲の外の整数（i128 で i64::MAX + 1 以上と i64::MIN - 1 以下を作る）の10進表記と、先頭が 1〜9 の21〜40桁の数字の並び（符号つきも）は `Err(OutOfRange)` |
| E6 順序 | 任意の i64 `a`、`b` で `EdgeWeight::new(a).cmp(&EdgeWeight::new(b)) == a.cmp(&b)` |
| E7 パニックしない | 任意の `String` で `parse` がパニックしない |

### MaxRetries（`tests/max_retries.rs`）

| 番号 | 性質 |
|------|------|
| M1 往復 | 任意の u32 `v` で `parse(&MaxRetries::new(v).to_string()) == Ok(MaxRetries::new(v))` |
| M2 受理 | 任意の u32 `v` に先頭の0（0〜20個）を付けた文字列は `Ok(MaxRetries::new(v))` |
| M3 正規形 | M2 の文字列 `s` で、`parse(s)` の値の `to_string()` は先頭に0を持たない（0 そのものを除く） |
| M4 構文の拒否 | M2 の文字列を1か所だけ壊したもの（符号 `-`、`+` の付加、数字でない文字の挿入、前後への空白の付加、`.` の挿入）は `Err(NotDecimal)`。空になったものは除く（例のテストで `Empty` を確かめる） |
| M5 範囲の拒否 | u32::MAX + 1 以上の u64 の10進表記と、先頭が 1〜9 の21〜40桁の数字の並びは `Err(Overflow)` |
| M6 総実行回数 | 任意の u32 `v` で `MaxRetries::new(v).total_attempts() == u64::from(v) + 1` |
| M7 パニックしない | 任意の `String` で `parse` がパニックしない |

### Timeout（`tests/timeout.rs`）

テストの側の単位の表（綴りとミリ秒）は仕様の定数として `tests/timeout.rs` に置く。

| 番号 | 性質 |
|------|------|
| T1 値の往復 | 任意の `NonZeroU64` `ms` で `parse(&Timeout::new(ms).to_string()) == Ok(Timeout::new(ms))` |
| T2 受理 | 任意の単位 `u` と、1 以上 `u64::MAX / u のミリ秒` 以下の量 `a`（先頭の0を0〜5個付けてもよい）で、`parse(a + u)` は `Ok(t)` で `t.millis().get() == a * u のミリ秒` |
| T3 一番大きい単位 | 任意の `NonZeroU64` `ms` で、`Timeout::new(ms).to_string()` を量 `a` と単位 `u` に分けると `a * u のミリ秒 == ms`、`a` は先頭に0を持たず、`u` が `d` でなければ1つ大きい単位では `ms` が割り切れない。生成器は任意の値に加え、各単位のミリ秒の倍数（`k * 86400000` など）を混ぜる |
| T4 構文の拒否 | T2 の文字列を1か所だけ壊したもの: 先頭に符号・空白・文字を付ける→`NotDecimal`、単位を消す→`MissingUnit`、単位を大文字にする・後ろに空白を付ける・単位の後ろに文字を足す・量の中に `.` を入れる→`UnknownUnit` |
| T5 値の拒否 | 量が 0（`0`、`000`）で各単位→`Err(ZeroAmount)`。量が `u64::MAX / u のミリ秒 + 1` 以上 u64::MAX 以下で各単位（ms を除く）→`Err(Overflow)`。先頭が 1〜9 の21〜40桁の量で各単位→`Err(Overflow)` |
| T6 パニックしない | 任意の `String` で `parse` がパニックしない |

- 性質の範囲を狭めるものはない。除くのは、壊した結果が偶然正しい文字列になったものと空文字だけで、前者は E2、M2、T2 が受理を、後者は例のテストが `Empty` を確かめる。
- 21〜40桁の並びの先頭を 1〜9 に限るのは、先頭の0を受け取る（「解釈して決めたこと」）ため。先頭が0の長い並びは値が範囲の中に入りうるので `Ok`（すべて0なら Timeout では `ZeroAmount`）になり、範囲の拒否の性質に入らない。先頭の0つきの受理は E2、M2、T2 が確かめる。
- T3 の生成器に倍数を混ぜるのは、任意の u64 ではほとんどが `ms` で書かれ、`s`、`m`、`h`、`d` の分岐をほとんど通らないため。各単位が実際に出ることを、`prop_assert` ではなく生成器の構成（単位ごとの `prop_oneof!` の枝）で保証する。

## モデル

### `models/attractor/types.qnt`

PR2 の型を足す。先頭のコメントを「PR3 の NodeId は PR3 で足す」に直す。

```quint
  type EdgeWeight = int
  type MaxRetries = int
  type Timeout = int                    // ミリ秒
  type TimeUnit = Millisecond | Second | Minute | Hour | Day
  type EdgeOrder = Less | Equal | Greater
```

構成子の名前が衝突して型検査に落ちる場合は、実装の工程で接頭辞を付けて直し、この表を直す（`mise run check-model`）。

### `models/attractor/value_rules.qnt` に足すもの

Quint には整数を文字列にする関数がない。そこで、driver に渡す入力は「綴りの文字列 → 値」の表から選び、driver はその綴りをそのまま本番の `parse` に通す。モデルは表の値で規則を計算する。

| 名前 | 種類 | 内容 |
|------|------|------|
| `U64_MAX`、`I64_MIN`、`I64_MAX`、`WORD` | `pure val` | 18446744073709551615、-9223372036854775808、9223372036854775807、4294967296（2^32） |
| `MAX_RETRIES_SAMPLES: str -> MaxRetries` | `pure val` | `"0" -> 0`、`"1" -> 1`、`"2" -> 2`、`"3" -> 3`、`"4294967294" -> 4294967294`、`"4294967295" -> 4294967295` |
| `totalAttempts(retries)` | `pure def` | `retries + 1` |
| `TIME_UNITS` | `pure val` | 5つの TimeUnit |
| `unitMillis(u)` | `pure def` | `match` で 1、1000、60000、3600000、86400000（腕は `\| Minute => 60000` の形で1行ずつ） |
| `timeoutFits(ms)` | `pure def` | `ms <= U64_MAX` |
| `TIMEOUT_SAMPLES: str -> (int, TimeUnit)` | `pure val` | 下の表の19個 |
| `EDGE_WEIGHT_SAMPLES: str -> EdgeWeight` | `pure val` | `"-9223372036854775808"`、`"-1"`、`"0"`、`"1"`、`"42"`、`"9223372036854775807"` とそれぞれの値 |
| `EDGE_WEIGHTS` | `pure val` | `EDGE_WEIGHT_SAMPLES` の値の集合 |
| `compareWeights(left, right)` | `pure def` | `if (left < right) Less else if (left > right) Greater else Equal` |
| `edgeOrderName(o)` | `pure def` | `less`、`equal`、`greater` |

`TIMEOUT_SAMPLES`（各単位の 1、上限ちょうど、上限 + 1 と、単位が切り上がる値）:

| 綴り | 量 | 単位 | モデルの結果 |
|------|----|------|--------------|
| `1ms`、`1000ms` | 1、1000 | Millisecond | 収まる |
| `18446744073709551615ms` | u64::MAX | Millisecond | 収まる（上限ちょうど） |
| `18446744073709551616ms` | u64::MAX + 1 | Millisecond | 桁あふれ（量そのものが u64 を超える） |
| `1s`、`60s` | 1、60 | Second | 収まる |
| `18446744073709551s`、`18446744073709552s` | 上限、上限 + 1 | Second | 収まる、桁あふれ |
| `1m` | 1 | Minute | 収まる |
| `307445734561825m`、`307445734561826m` | 上限、上限 + 1 | Minute | 収まる、桁あふれ |
| `1h`、`24h` | 1、24 | Hour | 収まる |
| `5124095576030h`、`5124095576031h` | 上限、上限 + 1 | Hour | 収まる、桁あふれ |
| `1d` | 1 | Day | 収まる |
| `213503982334d`、`213503982335d` | 上限、上限 + 1 | Day | 収まる、桁あふれ |

上限は `u64::MAX / 単位のミリ秒`（この工程で計算した）。

状態（`init` の値は「まだ解決していない」を表すテスト用の値で、ドメインの値ではない）:

| 状態 | 型 | `init` | 内容 |
|------|----|--------|------|
| `shape_text`、`handler_text` | `str` | `""` | PR1 のまま |
| `total_attempts` | `int` | `-1` | 直前に解決した MaxRetries の総実行回数 |
| `timeout_millis_low` | `int` | `0` | 直前に解決した Timeout のミリ秒の下位32ビット。桁あふれなら `-1` |
| `timeout_millis_high` | `int` | `0` | 同じく上位32ビット。桁あふれなら `-1` |
| `edge_order` | `str` | `""` | 直前に比べた2つの EdgeWeight の順序の名前 |

状態の整数の欄は、元のモデルでも、下の変異のどれを当てた写しでも、i64 に収まるように作る（`total_attempts` は高々 2^32 + 1、`timeout_millis_low` は 2^32 未満か -1、`timeout_millis_high` は下の理由で高々約 2^32）。quint-connect がモデルの状態を `ValueRulesState` に読み込む順（driver の step の前か後か）は未確認で、読み込みに失敗すると `mutate-model` の照合器は食い違いを取り出せず、変異を拒否できないと数えるため。

ミリ秒を下位と上位に分けるのは、quint-connect が状態の整数を Rust の整数へ戻すときに、i64 を超える値（u64::MAX のミリ秒）を扱えるかが未確認なため。分ければ、桁あふれの変異でモデルが u64 を超える値を作っても、どちらの欄も i64 に収まる（上位は高々 (u64::MAX + 86400000) / 2^32 ≈ 2^32）。下位を上位より先に置くのは、食い違いが最初に現れる欄を下位に揃えるため（変異の節）。

action:

| action | 内容 |
|--------|------|
| `init` | すべての状態を上の `init` の値にする |
| `resolveShape` | PR1 のまま。足した状態は変えない（`x' = x`） |
| `resolveMaxRetries` | `nondet retries_text = MAX_RETRIES_SAMPLES.keys().oneOf()`。`total_attempts' = totalAttempts(MAX_RETRIES_SAMPLES.get(retries_text))`。ほかの状態は変えない |
| `resolveTimeout` | `nondet timeout_text = TIMEOUT_SAMPLES.keys().oneOf()`。`ms = 量 * unitMillis(単位)`。`timeoutFits(ms)` なら `timeout_millis_low' = ms % WORD`、`timeout_millis_high' = ms / WORD`、そうでなければ両方 `-1`。ほかの状態は変えない |
| `compareEdgeWeights` | `nondet left_text`、`nondet right_text` を `EDGE_WEIGHT_SAMPLES.keys()` から選ぶ。`edge_order' = edgeOrderName(compareWeights(値, 値))`。ほかの状態は変えない |
| `step` | `any { resolveShape, resolveMaxRetries, resolveTimeout, compareEdgeWeights }` |

不変条件（足すもの。`valueRulesInvariant` はこれと PR1 の3つの論理積にする）:

| 名前 | 内容 | 守る規則 |
|------|------|----------|
| `totalAttemptsIncludeFirstRun` | `total_attempts == -1 or total_attempts >= 1` | 総実行回数は最初の実行を含む |
| `totalAttemptsAtMostTwoPow32` | `total_attempts <= WORD`（2^32） | u32 の値から作る総実行回数は u32::MAX + 1 = 2^32 以下で、u64 に収まる（u32::MAX でも桁あふれしない） |
| `timeUnitsAreConsistent` | `unitMillis(Millisecond) == 1`、`Second == 1000 * Millisecond`、`Minute == 60 * Second`、`Hour == 60 * Minute`、`Day == 24 * Hour`（unitMillis で） | 単位の表 |
| `timeoutMillisFitInU64` | 未解決（下位と上位が 0）か、桁あふれ（両方 -1）か、`0 <= 下位 < WORD`、`0 <= 上位` で `1 <= 上位 * WORD + 下位 <= U64_MAX` | 解決した Timeout のミリ秒は 1 以上 u64::MAX 以下 |
| `edgeOrderIsTotal` | `EDGE_WEIGHTS` のすべての `a`、`b`、`c` で、`compareWeights(a, b) == Equal` iff `a == b`、`compareWeights(a, b) == Less` iff `compareWeights(b, a) == Greater`、Less の推移律 | 比較は全順序 |
| `edgeOrderIsAscending` | `compareWeights(I64_MIN, I64_MAX) == Less` かつ `compareWeights(-1, 0) == Less` | 比較の向き（大きいほど Greater） |

- `timeoutFits` の中の `ms <= U64_MAX` を、`timeoutMillisFitInU64` で同じ綴りの式として書かない（変異の `from` がちょうど1か所に当たるようにする）。`timeoutFits(ms: int): bool = ms <= U64_MAX` の行全体で1か所に当たればよい。
- `edgeOrderIsTotal` と `edgeOrderIsAscending` は状態によらない表の性質（PR1 の `shapeMappingIsBijective` と同じ扱い）。向きを逆にした比較も全順序なので、向きは `edgeOrderIsAscending` が別に守る。

### driver（`crates/fraktory-domain/tests/value_rules_mbt.rs`）

```rust
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct ValueRulesState {
  shape_text: String,
  handler_text: String,
  total_attempts: i64,
  timeout_millis_low: i64,
  timeout_millis_high: i64,
  edge_order: String,
}

struct ValueRulesDriver {
  resolved: Option<(Shape, BuiltInHandlerType)>,
  max_retries: Option<MaxRetries>,
  timeout: TimeoutResolution,          // テストの側の enum: Unresolved | Resolved(Timeout) | Overflow
  edge_order: Option<core::cmp::Ordering>,
}

// switch!:
//   init                                       => すべて未解決に戻す
//   resolveShape(name: String)                 => PR1 のまま
//   resolveMaxRetries(retries_text: String)    => MaxRetries::parse（失敗は目印つきのエラー）
//   resolveTimeout(timeout_text: String)       => Timeout::parse: Ok(t) → Resolved(t)、Err(Overflow) → Overflow、
//                                                 それ以外の Err → 目印つきのエラー
//   compareEdgeWeights(left_text: String, right_text: String)
//                                              => 両方を EdgeWeight::parse（失敗は目印つき）、left.cmp(&right)
// State::from_driver:
//   total_attempts: 未解決なら -1、解決済みなら i64::try_from(m.total_attempts())
//   timeout_millis_low / high: 未解決なら 0 / 0、Overflow なら -1 / -1、Resolved(t) なら t.millis().get() の下位 / 上位32ビット
//   edge_order: 未解決なら ""、Less/Equal/Greater なら "less"/"equal"/"greater"
```

- 目印は PR1 と同じ形 `driver parse failed: action=<action の名前> ` にし、action の名前を `resolveMaxRetries`、`resolveTimeout`、`compareEdgeWeights` にする。
- State のフィールドの順は上のとおりにする。`mutate-model` は quint-connect の統一 diff で最初に現れたフィールドを「最初に食い違った項目」とするので、順が変異の期待を決める。
- driver は `parse` 以外の組み立て口を使わない（`MaxRetries::new` なども使わない）。`Timeout::parse` の `Err(Overflow)` はモデルの「桁あふれ」に対応する正常な結果で、エラーにしない。
- `#[quint_run]` の設定: 固定の種の通常のテストを `max_samples = 32`、`max_steps = 16`、`seed = "42"` に上げる。理由は、action が4つになり、`TIMEOUT_SAMPLES` の19個を固定の種で通すため（8本では resolveTimeout が約30回しか起きない）。`scripts/mutate-model.mjs` の `MBT_MAX_SAMPLES` も `32` に揃える（action の出現回数を同じ設定で数えるため）。種をランダムにする週1回のテストは `max_samples = 200`、`max_steps = 32` のまま。

### action と本番の関数の対応表

| Quint | 本番の関数 | 照合する項目 |
|-------|------------|--------------|
| `init` | なし | すべての欄が `init` の値 |
| `resolveShape` | PR1 のまま | `shape_text`、`handler_text` |
| `resolveMaxRetries` の `retries_text` | `MaxRetries::parse` | 失敗しないこと（失敗すれば目印つきのエラー。項目 `parse`） |
| `resolveMaxRetries` の `total_attempts'` | `MaxRetries::total_attempts` | `total_attempts` |
| `resolveTimeout` の `timeout_text` | `Timeout::parse` | `Overflow` 以外の失敗をしないこと（項目 `parse`） |
| `resolveTimeout` の `timeout_millis_low'`、`timeout_millis_high'` | `Timeout::parse`（中で `TimeUnit::millis_of`）と `Timeout::millis` | `timeout_millis_low`、`timeout_millis_high`。桁あふれは `Err(Overflow)` と -1 の対応 |
| `compareEdgeWeights` の `left_text`、`right_text` | `EdgeWeight::parse` | 失敗しないこと（項目 `parse`） |
| `compareEdgeWeights` の `edge_order'` | `EdgeWeight` の `Ord::cmp` | `edge_order` |
| 不変条件 9つ | なし（参照モデルの性質） | `quint verify` で検査 |

### 対応しないものと理由

| もの | 理由 |
|------|------|
| 3つの `Display` | 参照モデルの規則（決定事項の4つ）に入っていない。PBT の E1、M1、T1、T3 で守る |
| `Timeout` の `Display` の単位の選び方 | 同上。T3 で守る |
| `parse` の構文の拒否（`Empty`、`NotDecimal`、`MissingUnit`、`UnknownUnit`）、`ZeroAmount`、EdgeWeight の `OutOfRange`、MaxRetries の `Overflow` | 参照モデルは正しい入力の規則を表す。拒否は E4、E5、M4、M5、T4、T5 で守る。Timeout の `Overflow` だけは「量×単位→ミリ秒（上限で Err）」の規則なのでモデルに入れる |
| `EdgeWeight::new`、`MaxRetries::new`、`Timeout::new` | driver は `parse` を通す。`new` は E1、M1、T1 が使う |
| 綴りの表の数（`MAX_RETRIES_SAMPLES` などの範囲） | モデルの入力は表の綴りに限る。表の外の値は PBT が任意の値で守る。表は各規則の境界（0、上限、上限 + 1、i64 の両端）を含める |

### 検査の範囲の上限

- `quint verify --max-steps 5`（必須の CI）と `--max-steps 20`（週1回）。足した不変条件は、表の性質（3つ）か、1手で全部の表の値に届く状態の性質（3つ）なので、5手で足りる。
- MBT は固定の種で 32本×16手。`TIMEOUT_SAMPLES` の19個、`MAX_RETRIES_SAMPLES` の6個、`EDGE_WEIGHT_SAMPLES` の左右がすべて出ることを、実装の工程で `QUINT_VERBOSE=1 mise run test-model` の出力から確かめ、結果を実装のレポートに書く。出ないものがあれば、テストと `mutate-model` の `max_samples` を同じ値だけ増やす。境界の綴りに当たらないと下の変異（`timeout-fits-exclusive` など）を拒否できず `mutate-model` が失敗するので、取りこぼしは検査で見つかる。

## `.qnt` の変異検査（`mise run mutate-model`）

`models/attractor/value_rules.mutants.json` を次のように直す。判定の手順、自己検査、照合器は PR1 のまま（[attractor-vo-enums.md](attractor-vo-enums.md) の「判定の手順」「食い違いの取り出し方と、判定器の自己検査」）。

- `actions`: `["init", "resolveShape", "resolveMaxRetries", "resolveTimeout", "compareEdgeWeights"]`
- `state_fields`: `["shape_text", "handler_text", "total_attempts", "timeout_millis_low", "timeout_millis_high", "edge_order"]`
- `invariants`: PR1 の3つに、上の6つを足す。
- `mutants`: PR1 の4つ（先頭は `house-maps-to-tool` のまま。自己検査の対照1が使う）の後ろに、次の7つを足す。

| id | 置き換え（`from` → `to`） | 期待する違反 | 期待する MBT の食い違い |
|----|---------------------------|--------------|-------------------------|
| `total-attempts-without-first-run` | `totalAttempts(retries: MaxRetries): int = retries + 1` → `totalAttempts(retries: MaxRetries): int = retries` | `totalAttemptsIncludeFirstRun` | `resolveMaxRetries` / `total_attempts` |
| `retries-sample-beyond-u32` | `"4294967295" -> 4294967295` → `"4294967296" -> 4294967296` | `totalAttemptsAtMostTwoPow32` | `resolveMaxRetries` / `parse`（`MaxRetries::parse("4294967296")` が `Overflow`） |
| `minute-is-6000-ms` | `\| Minute => 60000` → `\| Minute => 6000` | `timeUnitsAreConsistent` | `resolveTimeout` / `timeout_millis_low` |
| `timeout-overflow-ignored` | `timeoutFits(ms: int): bool = ms <= U64_MAX` → `timeoutFits(ms: int): bool = true` | `timeoutMillisFitInU64` | `resolveTimeout` / `timeout_millis_low` |
| `timeout-fits-exclusive` | `timeoutFits(ms: int): bool = ms <= U64_MAX` → `timeoutFits(ms: int): bool = ms < U64_MAX` | なし | `resolveTimeout` / `timeout_millis_low`（`18446744073709551615ms`） |
| `edge-less-or-equal` | `if (left < right) Less` → `if (left <= right) Less` | `edgeOrderIsTotal` | `compareEdgeWeights` / `edge_order`（左右が同じ値のとき） |
| `edge-order-reversed` | `if (left < right) Less else if (left > right) Greater` → `if (left > right) Less else if (left < right) Greater` | `edgeOrderIsAscending` | `compareEdgeWeights` / `edge_order` |

- 足した6つの不変条件は、どれも少なくとも1つの変異に殺される。
- Timeout の変異の食い違いが、どの綴りで最初に出ても `timeout_millis_low` になることを、この工程で確かめた: `minute-is-6000-ms` で `1m` は下位が 60000 と 6000、`307445734561825m` は下位が 4294915680 と 2576975216（差は 2^32 の倍数でない）、`307445734561826m` は実装が -1、モデルが収まる値。`timeout-overflow-ignored` と `timeout-fits-exclusive` は、片方が -1、もう片方が 0 以上なので下位で食い違う。
- `edge-less-or-equal` の `from` は `edge-order-reversed` の `from` の一部だが、どちらも元のファイルではちょうど1か所に当たる（判定は変異ごとに元のファイルへ当てる）。
- `from` は、実装の工程で書いた `value_rules.qnt` の中でちょうど1か所に当たる文字列にする。綴りが変わったらこの表を直す。

## 証明

### この工程で試したこと

固定した Charon 0.1.332 と Aeneas `nightly-2026.12.03-bdd300b`（mise の導入済みのもの）で、次を試した。生成物はリポジトリの外（作業用の一時ディレクトリ）に置き、リポジトリは変えていない。

1. 今の `fraktory-domain`（PR1 の型）を `charon cargo --preset=aeneas` と `aeneas -backend lean -abort-on-error` で変換した。止まらずに変換できた。文字列の比較、`String`、配列のイテレーターと `find` は axiom になった。生成した Lean のビルド（`lake build`）は、手元に mathlib の依存がないため試していない（未確認）。
2. PR2 で使う書き方を小さな crate で変換した。結果:

| 書き方 | 変換の結果 |
|--------|------------|
| `match amount.checked_mul(unit.millis()) { Some(ms) => Ok(ms), None => Err(..) }` | 透明（`U64.checked_mul` を使う定義） |
| 単位の表の `match` | 透明 |
| `u64::from(self.0) + 1` | 透明（`core.convert.num.FromU64U32.from` と、あふれを検査する `+`） |
| 添字の `while` ループで `checked_mul`、`checked_add` | 透明（`loop` と本体の関数） |
| `#[derive(PartialOrd, Ord)]` の newtype（i64） | `cmp` は Aeneas のライブラリの `core.cmp.impls.OrdI64.cmp` を呼ぶ定義になる |
| 手書きの `Ord::cmp`（`if self.0 < other.0 { Less } else if ...`） | 透明（`if` の連鎖） |
| `NonZeroU64::new`、`NonZeroU64::get` | axiom |
| `u8::is_ascii_digit`、`str::as_bytes` | axiom |

### 変換の対象と証明の対象

- 変換の対象は `fraktory-domain` の crate 全体（Charon の既定の `crate` から）。PR3 以降の型も同じ流れに載る。
- 証明の対象は、axiom を通らない次の4つの関数にする。`Timeout` の値と `parse` は `NonZeroU64` と文字列の axiom を通るので、証明の対象にしない（PBT で守る）。この分け方のために、量×単位→ミリ秒を `u64` だけで書いた `TimeUnit::millis_of` に切り出している。

| 生成される名前（`fraktory_domain` の名前空間。実装の工程で生成物から確かめる） | 証明する性質 |
|--------------------------------------------------|--------------|
| `attractor.max_retries.MaxRetries.total_attempts` | すべての入力で `ok` を返し（パニックしない）、値は `m.val + 1`。系として、u32::MAX で 4294967296 を返す |
| `attractor.timeout.TimeUnit.millis` | すべての単位で `ok` を返し、値は証明の側に書いた仕様の表（1、1000、60000、3600000、86400000）と一致する |
| `attractor.timeout.TimeUnit.millis_of` | すべての量と単位で `ok` を返し、`amount.val * 表の値 ≤ U64.max` なら `Ok ms` で `ms.val = amount.val * 表の値`、`U64.max < amount.val * 表の値` なら `Err Overflow` |
| `attractor.edge_weight.EdgeWeight` の `Ord` の `cmp`（と `PartialOrd` の `partial_cmp`） | すべての入力で `ok` を返し、`lt ↔ a.val < b.val`、`eq ↔ a.val = b.val`、`gt ↔ b.val < a.val`。系として、反射、反対称（`cmp a b = lt ↔ cmp b a = gt`）、推移（lt の連鎖）、全順序（3つのどれか1つ）。`partial_cmp a b` は `some (cmp a b)` |

- 証明の側の仕様の表（単位のミリ秒）は、Rust の表を参照せず、証明のファイルに仕様の値として直接書く。Rust の表を壊したときに証明が落ちるようにするため。

### 変換できない、または証明できない場合の書き直し

| 場合 | 書き直し |
|------|----------|
| `core.cmp.impls.OrdI64.cmp` が Aeneas のライブラリで axiom か、中身を展開できない | `EdgeWeight` の `PartialOrd` と `Ord` の derive をやめ、`Ord::cmp` を `if self.0 < other.0 { Less } else if self.0 > other.0 { Greater } else { Equal }`、`PartialOrd::partial_cmp` を `Some(self.cmp(other))` で手書きする（試行で透明に変換できた形）。derive をやめた理由をコメントに書く |
| `core.convert.num.FromU64U32.from` に Lean の側の仕様の補題がなく、展開もできない | `total_attempts` を `u64::from` で書いたまま、Lean の側でその関数の値の補題を証明する。axiom で証明できない場合だけ、広げる変換の `self.0 as u64` に書き直す（切り詰めではない）。どちらにしたかを記録する |
| crate 全体の生成物が Lean でビルドできない（PR1 の型の生成物を含む） | `scripts/verify-lean.sh` の Charon に `--start-from` を付け、証明の対象の4つの関数から辿れるものだけを変換する。止めた箇所と理由を `docs/lean-verification.md` の「適用範囲の制約」に書く |
| `-abort-on-error` で変換が止まる PR2 のコード | 止まった関数を、上の表の透明な書き方（添字のループ、`checked_*` の `match`、`if` の連鎖）に書き直す |

実装の工程は、どの場合に当たったか、どう直したかを、このファイルの末尾の「実装で分かったこと」に追記する（order の「変換できなかった点と直し方を設計ファイルに書く」）。

### Lean のファイル

| ファイル | 内容 |
|----------|------|
| `verification/lean/FraktoryVerification/Generated/FraktoryDomain.lean` | 生成物（手で編集しない）。`llbc` の名前を `fraktory_domain.llbc` にすると、この名前で生成される |
| `verification/lean/FraktoryVerification/Attractor/MaxRetries.lean` | `total_attempts` の証明 |
| `verification/lean/FraktoryVerification/Attractor/Timeout.lean` | `TimeUnit.millis` と `millis_of` の証明 |
| `verification/lean/FraktoryVerification/Attractor/EdgeWeight.lean` | `cmp` と `partial_cmp` の証明 |
| `verification/lean/FraktoryVerification.lean` | 上の3つを import する |
| 削除: `FraktoryVerification/Smoke.lean`、`FraktoryVerification/Generated/FraktoryVerificationSmoke.lean` | ダミーの証明と生成物 |

- 証明は、パニックしないこと（`ok` を返すこと）と、値の性質を、Aeneas の `⦃ ⦄` の仕様の形で書く。`sorry` を残さない（`lake build --wfail`）。

### 証明が誤りを捕まえることの確認

実装の工程で、次をそれぞれ1か所だけ壊して `mise run verify-lean` が失敗することを確かめ、元に戻す。結果を `docs/lean-verification.md` に書く（ダミーのときと同じ扱い）。

| 壊し方 | 落ちるはずの証明 |
|--------|------------------|
| `total_attempts` を `u64::from(self.0 + 1)` にする（u32 で足す） | `total_attempts` の証明（u32::MAX であふれて `ok` にならない） |
| `TimeUnit::millis` の `Minute` を `6000` にする | `TimeUnit.millis` と `millis_of` の証明 |
| `millis_of` の `checked_mul` を `saturating_mul` にする | `millis_of` の証明（収まらないときに `Err` にならない） |
| `cmp` を逆向きにする（手書きにした場合は `<` と `>` を入れ替える。derive のままの場合は、逆向きの手書きの `Ord` に一時的に置き換える） | `cmp` の証明 |

## Lean の対象の切り替えと、ダミーの削除

| 対象 | 変更 |
|------|------|
| `scripts/verify-lean.sh` | `crate_dir="$repo_root/crates/fraktory-domain"`、`llbc="$charon_target_dir/fraktory_domain.llbc"`。`crate_dir=` の行の形は変えない（`scripts/takt/gate.sh` の `lean_crate_dir` がこの形で読む） |
| `.github/workflows/ci.yml` の `Detect changes to the verified code and tools` | `crates/fraktory-verification-smoke` を `crates/fraktory-domain/src crates/fraktory-domain/Cargo.toml` に替える。Charon が変換するのはライブラリの本体だけで、`tests/` は変換に関わらない |
| `Cargo.toml` | `members` から `crates/fraktory-verification-smoke` を外す |
| `Cargo.lock` | `fraktory-verification-smoke` の項を消す（`cargo` で更新し、`--locked` が通る状態にする） |
| `crates/fraktory-verification-smoke/` | 削除 |
| `verification/lean/` | 上の「Lean のファイル」の表のとおり |
| `docs/lean-verification.md` | 「検証対象はダミーです」の節を、`fraktory-domain` を対象にする説明（crate 全体を変換し、証明は4つの関数）に置き換える。「構成」「証明している性質」「証明が誤りを捕まえることの確認」「CI の変更判定のファイル」を直す。「適用範囲の制約」に、この工程と実装の工程で分かったこと（`NonZeroU64` と文字列の関数が axiom になること、derive の `Ord` の扱い）を足す |
| `docs/testing.md` | 「Attractor の値オブジェクトのテスト」に3つの型の PBT と参照モデルの規則を足す。照合の本数を 32 本に直す。「不変条件の検査」に足した6つを足す。設計ファイルへのリンクに `attractor-vo-numbers.md` を足す |
| `prompts/knowledge/architecture.md` | crate の役割の表から `fraktory-verification-smoke` の行を消す（削除した crate が残っていると、後の工程の前提が事実と食い違う） |
| `prompts/knowledge/aeneas-lean.md` | 「今はダミーの `fraktory-verification-smoke` で、#18 の PR2 で `fraktory-domain` に切り替える」を「`fraktory-domain`」に直す |
| `.takt/facets/knowledge/` | `mise run takt-generate` で生成し直す（`check-takt-generated` が CI で一致を確かめる） |

直さないもの: `prompts/knowledge/attractor-vo-design.md`（決定事項。PR の分け方の記述は経緯として正しい）、`docs/design/attractor-vo-enums.md`（PR1 の設計の記録）、`.github/workflows/verification-weekly.yml` と `lean-cache-keepalive.yml`（mise のタスクの名前が変わらない）、`scripts/takt/gate.sh`（`crate_dir` を読むので直さなくてよい）。

## 壊しうる入力

| 入力 | 期待 |
|------|------|
| `""` | 3つとも `Err(Empty)` |
| `" "`、`"\t"`、`" 1"`、`"1 "`、`" 5s"`、`"5s "`、`"5 s"` | EdgeWeight、MaxRetries は `NotDecimal`。Timeout は先頭が数字でなければ `NotDecimal`、数字の後ろなら `UnknownUnit` |
| 符号だけ（`"-"`、`"+"`）、符号の重複（`"--1"`、`"+-1"`）、後ろの符号（`"1-"`） | EdgeWeight は `NotDecimal` |
| `"-1"`、`"+1"` | EdgeWeight は -1、1。MaxRetries は `NotDecimal` |
| `"-5s"`、`"+5s"` | Timeout は `NotDecimal` |
| 小数（`"1.0"`、`"1.5s"`）、指数（`"1e3"`）、16進（`"0x10"`） | EdgeWeight、MaxRetries は `NotDecimal`。Timeout の `"1.5s"`、`"0x10s"` は `UnknownUnit`（数字の後ろが単位でない）、`"1e3ms"` も `UnknownUnit` |
| 全角や他の文字体系の数字（`"１"`、`"٣"`） | `NotDecimal`（ASCII の数字だけを数字とする） |
| 先頭の0（`"007"`、`"-0005"`、`"0005s"`） | 受け取る。7、-5、5s |
| `"-0"`、`"+0"` | EdgeWeight は 0（`Display` は `0`） |
| EdgeWeight の境界 `"9223372036854775807"`、`"-9223372036854775808"` | 受け取る |
| `"9223372036854775808"`、`"-9223372036854775809"` | EdgeWeight は `OutOfRange` |
| 21桁以上の数字（`"99999999999999999999999"`） | EdgeWeight は `OutOfRange`、MaxRetries は `Overflow`、Timeout（`ms` を付けて）は `Overflow` |
| 21桁以上の数字の後ろに数字でない文字（`"99999999999999999999999x"`） | EdgeWeight、MaxRetries は `NotDecimal`（構文を先に報告）。Timeout は `UnknownUnit` |
| MaxRetries の境界 `"4294967295"`、`"4294967296"` | 4294967295（総実行回数 4294967296）、`Overflow` |
| Timeout の単位なし（`"5"`、`"0"`） | `MissingUnit`（単位の検査は量の値の検査より先） |
| Timeout の単位だけ（`"s"`、`"ms"`） | `NotDecimal` |
| Timeout の知らない単位（`"5S"`、`"5MS"`、`"5sec"`、`"5us"`、`"5w"`、`"5mss"`、`"5ms5"`） | `UnknownUnit` |
| Timeout の 0（`"0ms"`、`"000d"`） | `ZeroAmount` |
| Timeout の各単位の上限と上限 + 1（「モデル」の `TIMEOUT_SAMPLES` の表） | 上限は受け取る、上限 + 1 は `Overflow` |
| `"18446744073709551616ms"` | `Overflow`（量そのものが u64 を超える） |
| 多バイト文字、制御文字、NUL、非常に長い文字列 | パニックしない（E7、M7、T6） |

## テストの一覧

先に書いて失敗させるテスト（RED）。実装の前は `EdgeWeight`、`MaxRetries`、`Timeout` がないのでコンパイルに失敗し、失敗の場所は追加・変更したテストのファイルを指す。

### 例と PBT（`crates/fraktory-domain/tests/`）

| ファイル | テスト | 守る振る舞い |
|----------|--------|--------------|
| `edge_weight.rs` | `"42"`、`"-1"`、`"0"`、`"+7"`、`"-0"`、`"007"` を受け取り、`Display` が `42`、`-1`、`0`、`7`、`0`、`7` | 受理と正規形 |
| | i64 の両端を受け取る。両端の外側は `OutOfRange` | 範囲の境界 |
| | `""` は `Empty`。`"-"`、`"+"`、`"--1"`、`" 1"`、`"1 "`、`"1.0"`、`"1e3"`、`"１"` は `NotDecimal`。`"99999999999999999999999"` は `OutOfRange`、その後ろに `x` を付けたものは `NotDecimal` | 拒否の理由 |
| | `EdgeWeight::parse("-1") < EdgeWeight::parse("0")`、`parse("42") == new(42)`、`max` が大きいほうを返す | 比較 |
| | E1〜E7 | 往復、受理、正規形、構文の拒否、範囲の拒否、順序、パニックしない |
| `max_retries.rs` | `"0"`、`"3"`、`"007"`、`"4294967295"` を受け取る。`Display` は `0`、`3`、`7`、`4294967295` | 受理と正規形 |
| | `""` は `Empty`。`"-1"`、`"+1"`、`" 1"`、`"1.0"` は `NotDecimal`。`"4294967296"`、`"99999999999999999999999"` は `Overflow` | 拒否の理由 |
| | `total_attempts`: 0→1、3→4、u32::MAX→4294967296 | 総実行回数と u32::MAX で桁あふれしないこと |
| | M1〜M7 | 往復、受理、正規形、構文の拒否、範囲の拒否、総実行回数、パニックしない |
| `timeout.rs` | `"250ms"`→250、`"900s"`→900000 で `Display` は `15m`、`"2h"`→7200000、`"1d"`→86400000、`"1000ms"` の `Display` は `1s`、`"0005s"`→5000 | 受理、ミリ秒、一番大きい単位 |
| | 各単位の上限を受け取り、上限 + 1 は `Overflow`（「モデル」の表の10個）。`"18446744073709551616ms"` は `Overflow`。`Timeout::new(NonZeroU64::MAX)` の `Display` は `18446744073709551615ms` | 桁あふれの境界 |
| | `""` は `Empty`。`"s"`、`"-5s"`、`"+5s"`、`" 5s"` は `NotDecimal`。`"5"`、`"0"` は `MissingUnit`。`"5S"`、`"5sec"`、`"5 s"`、`"5s "`、`"1.5s"`、`"5ms5"` は `UnknownUnit`。`"0ms"`、`"000d"` は `ZeroAmount` | 拒否の理由と検査の順 |
| | T1〜T6 | 値の往復、受理、一番大きい単位、構文の拒否、値の拒否、パニックしない |

- proptest が保存する `crates/fraktory-domain/proptest-regressions/` はコミットする。
- `Default`、`FromStr` を実装しないこと、フィールドが非公開であることは、テストで固定しない（PR1 と同じく、レビューの工程で確かめる）。

### MBT（`crates/fraktory-domain/tests/value_rules_mbt.rs`）

| テスト | 守る振る舞い |
|--------|--------------|
| 固定の種の `#[quint_run]`（32本×16手） | PR1 の対応に加え、`MaxRetries::parse` と `total_attempts`、`Timeout::parse`（桁あふれを含む）と `millis`、`EdgeWeight::parse` と `cmp` が参照モデルと一致する |
| 種をランダムにした `#[quint_run]`（`#[ignore]`） | 同上を多くの操作列で（週1回） |

`.qnt` のモデルと `value_rules.mutants.json` は仕様の側なので、実装の工程で書く。

### 変異検査

`mise run mutate-model` の11の変異（PR1 の4つと上の7つ）と、判定器の自己検査（PR1 のまま）。

### Lean

「証明」の節の4つの関数の証明と、「証明が誤りを捕まえることの確認」の4つの壊し方。証明は生成物が要るので、実装の工程で書く。

## 検査

### この変更で動く検査ゲート

| ゲート | 動くか | 内容 |
|--------|--------|------|
| Rust（`gate.sh rust`） | 動く | `cargo fmt --check`、`cargo clippy --workspace --all-targets -D warnings`、`cargo test --workspace`（PBT と固定の種の MBT）。ワークスペースから smoke の crate が外れる |
| Quint（`gate.sh quint`） | 動く | `mise run verify-model`（型検査と、9つの論理積の `valueRulesInvariant`）、`mise run test-model` |
| `.qnt` の変異（`gate.sh qnt-mutants`） | 動く | `mise run mutate-model`（11の変異と自己検査） |
| Lean（`gate.sh lean`） | 動く | `crate_dir` が `crates/fraktory-domain` になり、その下と `verification/lean/` が変わる。`mise run verify-lean`（生成し直しと証明の検査） |
| cargo-mutants（`gate.sh mutants`） | 動く | `crates/fraktory-domain/src/` の差分に当たる変異。`decimal_value` の算術、`TimeUnit` の表の腕、`millis_of`、`Display` の単位の選び方、`total_attempts`、`parse` の分岐は、例のテストと E・M・T の性質が見分ける。除外は作らない |

### CI

- `ci.yml` の Lean のジョブは、変更判定のファイルを直す（上の表）。この PR では `crates/fraktory-domain/src` と `verification/lean` が変わるので、生成物の一致の検査と証明の検査が動く。
- `mutate-model` は `check` ジョブの中で動く。不変条件が3つから9つ、変異が4つから11になり、`quint verify` の回数が 12 回から 99 回に増える。実装の工程で手元の所要時間を測り、実装のレポートに書く。収まらなければ、変異を減らさずに `timeout-minutes` を上げる（検査の範囲は狭めない）。PR の CI では変異1つに約2分10秒かかり（手元は約56秒）、18分で7つ目の変異の後に打ち切られた。11の変異と自己検査で25分前後になる見込みなので、`timeout-minutes` を18から40に上げ、22分49秒で通った。ただし、これでは関係しない PR の CI も毎回約23分かかるので、オーナーの判断で次のように直した。
  - `mutate-model` を `check` ジョブから外し、別のジョブ `Quint model mutations`（`timeout-minutes: 40`）で `check` と並べて動かす。`check` ジョブは `timeout-minutes: 18` に戻す。
  - 新しいジョブは、`scripts/mutate-model-changes.sh` で、参照モデル、変異の定義、変異検査の本体、MBT の driver、照合する値オブジェクト、検査の道具のどれかが変わったときだけ `mutate-model` を走らせる。判定は Lean のジョブと同じくジョブの中で行い、トリガーの `paths` では絞らない（スキップされたジョブが必須の検査を満たしてしまうため）。走らせないときも手順は成功で終わり、`Fraktory CI Gate` はその結果を必須として見る。
  - main への push、手動の実行、定期実行では変更に関係なく走らせる。週1回の検査（`verification-weekly.yml`）の定期実行には、`mutate-model` のジョブを足した。
  - 判定の正しさは `scripts/test-mutate-model-changes.sh`（`mise run test-mutate-model-changes`、`check` ジョブで実行）で、変更したファイルとイベントごとに確かめる。

## 未確認のまま残るもの

決定事項で決まらない問いは残っていない。次は事実の確認で、後の工程で確かめる。

| 項目 | 確かめる工程と方法 |
|------|--------------------|
| quint-connect 0.1.2 が状態の `int` を Rust の `i64` に戻せること | 実装。`mise run test-model`。戻せなければ、状態の整数の欄を設計に戻す（FAIL） |
| quint-connect 0.1.2 がモデルの状態を読み込む順（driver の step の前か後か） | 状態の欄は、元のモデルでもすべての変異の写しでも i64 に収まるように作ったので、どちらの順でも読み込みは失敗しない。実装の工程で、変異ごとに `mutate-model` が食い違いを取り出せた（null でない）ことを出力で確かめる |
| 生成した `FraktoryDomain.lean`（PR1 の型を含む crate 全体）が Lean でビルドできること | 実装。`mise run verify-lean`。できなければ「変換できない、または証明できない場合の書き直し」の `--start-from` |
| `core.cmp.impls.OrdI64.cmp` と `core.convert.num.FromU64U32.from` を Lean で展開・証明できること | 実装。同じ表の書き直し |
| 生成される Lean の名前（`attractor.timeout.TimeUnit.millis_of` など） | 実装。生成物を読む |
| 固定の種で、3つの表の綴りがすべて出ること | 実装。`QUINT_VERBOSE=1 mise run test-model` |
| `mutate-model` が `check` ジョブの `timeout-minutes: 18` に収まること | 実装。手元で測る |
| `types.qnt` の構成子（`Second`、`Less`、`Equal` など）が衝突しないこと | 実装。`mise run check-model` |
| 仕様の Duration と Integer の綴り（attractor-spec の値の型の節） | この工程はネットワークを使えないので照合していない（PR1 と同じ）。単位の5つと「量は1以上の10進整数」は決定事項にあり、それに従う |

## レビュー対応

### 設計レビュー 1回目

| 指摘 | 対応 | 内容 |
|------|------|------|
| 1. `retries-sample-beyond-u32` の変異で、モデルの `total_attempts` が 2^64 になり i64 を超える | 直した | 不変条件 `totalAttemptsFitInU64`（`<= U64_MAX`）を `totalAttemptsAtMostTwoPow32`（`<= WORD`、u32 の値から作る総実行回数は 2^32 以下で u64 に収まる）に替え、変異の置き換えを `"4294967296" -> 4294967296` にした。変異の写しでも `total_attempts` は高々 2^32 + 1 で i64 に収まり、`MaxRetries::parse("4294967296")` は `Overflow` なので項目 `parse` で食い違う。「モデル」の節に、状態の整数の欄は元のモデルでもすべての変異でも i64 に収まるように作るという規則と理由を書き、quint-connect の読み込みの順を「未確認のまま残るもの」に足した |
| 2. E5、M5、T5 の21〜40桁の並びに先頭の0が混ざる | 直した | 3つとも「先頭が 1〜9 の21〜40桁」に限り、理由を性質の節の注記に書いた |
| 3. E4 の「数字をすべて消す」で空文字ができる | 直した | E4 に「空になったものは除く（例のテストで `Empty` を確かめる）」を足し、性質の節の注記も直した |


## 実装で分かったこと

実装の工程で、実際に動かして分かったことと、設計から変えた書き方。規則、表の綴り、不変条件の意味、変異の狙いは変えていない。

### Quint の Rust の評価器は i64 の外の整数を扱えない

| 項目 | 内容 |
|------|------|
| 分かったこと | Quint 0.32.0 の Rust の評価器（`quint run` の既定）は、i64 の範囲の外の整数リテラルを `QNT600`、i64 を超える演算の結果を `QNT601` で止める。`-9223372036854775808` も `-(9223372036854775808)` と読まれて `QNT600` になる。quint-connect 0.1.2 が渡す引数は `run --seed --max-samples --n-traces --out-itf --mbt --verbosity --max-steps` で、`--backend` を渡さない（テストのバイナリの文字列と、`target/` に置いた引数を記録する起動スクリプトで確認）。quint 本体も環境変数（`QUINT_BACKEND`）では評価器を変えない。`--backend typescript` なら動くが、quint-connect からは選べない |
| 影響 | 設計の `U64_MAX`、`18446744073709551616ms` の量、ミリ秒の `量 * unitMillis(単位)` が、元のモデルで i64 を超える |
| 直し方 | u64 の量とミリ秒を、上位と下位の32ビットに分けて計算する。`TIMEOUT_SAMPLES` は `綴り -> (量の上位32ビット, 量の下位32ビット, 単位)`。`millisWords(amountHigh, amountLow, u)` が `(amountHigh * unitMillis(u) + lowProduct / WORD, lowProduct % WORD)`（`lowProduct = amountLow * unitMillis(u)`）を返す。途中の値は 2^60 未満。`timeoutFits(millisHigh: int): bool = millisHigh <= U32_MAX`。`I64_MIN` は `-9223372036854775807 - 1` と書く。`U64_MAX` は使わない |
| 不変条件 `timeoutMillisFitInU64` | 「1 以上 u64::MAX 以下」を、`0 <= 下位 < WORD`、`0 <= 上位 < WORD`、`上位 > 0 or 下位 > 0` で書く。意味は設計の「`1 <= 上位 * WORD + 下位 <= U64_MAX`」と同じで、i64 を超える式を作らない |
| 変異の置き換え元 | `timeout-overflow-ignored` と `timeout-fits-exclusive` の `from` を `timeoutFits(millisHigh: int): bool = millisHigh <= U32_MAX` にした。`to` はそれぞれ `= true` と `= millisHigh < U32_MAX`。`timeout-fits-exclusive` は、上位がちょうど u32::MAX のミリ秒（`18446744073709551615ms` と各単位の上限）を桁あふれとみなす境界の1つずれで、狙いは設計と同じ |
| 確認 | 18個の綴りのすべてで、分けた量と `millisWords` の結果が元の値と一致することを、実装の工程で別に計算して確かめた。変異の写しでも状態の欄と途中の値は i64 に収まる（`timeout-overflow-ignored` の上位は高々 2^32） |

「モデル」の節の表にある `TIME_UNITS` は、どの action と不変条件からも参照されないので置いていない（単位の集合は `unitMillis` の網羅的な `match` と `TIMEOUT_SAMPLES` が持つ）。

`TIMEOUT_SAMPLES` は、「モデル」の節の文では「19個」と書いたが、表の行は18個（ms 4、s 4、m 3、h 4、d 3）だった。表の行のとおり18個で書いた。固定の種（42、32本×16手）で、`TIMEOUT_SAMPLES` の18個、`MAX_RETRIES_SAMPLES` の6個、`EDGE_WEIGHT_SAMPLES` の左右それぞれ6個がすべて選ばれた（`QUINT_VERBOSE=1 mise run test-model` の出力と、同じ引数で出した ITF で確認）。action の出現は、resolveTimeout 142、resolveMaxRetries 130、compareEdgeWeights 124、resolveShape 116、init 32 回。

### Aeneas の変換で止まった書き方

| 箇所 | 止まった理由 | 直し方 |
|------|--------------|--------|
| `EdgeWeight::parse` の符号の `match`（分岐ごとに `(bool, 切れ端)` を返す） | `Could not match the contexts`（分岐の合流で借用を合わせられない） | 先頭のバイトで `negative` と符号の長さ（0 か 1）だけを決め、`bytes.split_at(sign_length)` で1か所で切り分ける |
| `EdgeWeight::parse` の `if negative { checked_sub_unsigned } else { try_from(..).ok() }` | 同上 | 負のときは `checked_sub_unsigned` の結果で早く返し、合流させない |

### Lean のビルドと証明

| 項目 | 当たった場合 | 内容 |
|------|--------------|------|
| crate 全体の生成物が Lean でビルドできない | 当たった | 生成（Aeneas）は通るが、`lake build` で `Iterator::find`（PR1 の型の `parse` も使う）の field が解決できず、`NonZero` の `ZeroablePrimitive` が未定義になり、`Timeout` の関数に universe level の未解決の変数が残る。`scripts/verify-lean.sh` に `start_from` を足し、Charon の `--start-from` で証明の対象から辿れるものだけを変換する。起点は `MaxRetries::total_attempts`、`TimeUnit::millis`、`TimeUnit::millis_of`、`{impl core::cmp::Ord for EdgeWeight}`。`--start-from` は trait の impl をパスの先頭にしか置けず、trait の型引数（`PartialOrd<EdgeWeight>`）を受け付けないので、`PartialOrd` は `Ord` の impl の上位の trait として辿らせる。生成物は171行 |
| `core.cmp.impls.OrdI64.cmp` を展開できない | 当たらなかった | Aeneas のライブラリで `compare x.val y.val` と定義されている。derive の `Ord` のまま証明した |
| `FromU64U32.from` の値の補題がない | 当たらなかった | ライブラリに `from_val_eq` がある。`u64::from` のまま証明した |
| `-abort-on-error` で変換が止まる PR2 のコード | 当たった | 上の「Aeneas の変換で止まった書き方」 |

生成される Lean の名前は、`attractor.max_retries.MaxRetries.total_attempts`、`attractor.timeout.TimeUnit.millis`、`attractor.timeout.TimeUnit.millis_of`、`attractor.edge_weight.EdgeWeight.Insts.CoreCmpOrd.cmp`、`attractor.edge_weight.EdgeWeight.Insts.CoreCmpPartialOrdEdgeWeight.partial_cmp`（名前空間 `fraktory_domain`）。

「証明が誤りを捕まえることの確認」の4つは、どれも `mise run verify-lean` を失敗させた（結果は `docs/lean-verification.md`）。

### Rust の書き方

- `decimal_value` と `MaxRetries::total_attempts` は `const fn` にしていない。`u64::from` は trait の関数で、安定版の `const fn` の中では呼べないため（`as` は使わない）。clippy の `missing_const_for_fn` は指摘しない。
- `Timeout` の `Display` の単位の選び方は、`TimeUnit::largest_dividing(millis)`（非公開）に置いた。`if` の連鎖で、最後は `Millisecond`。割り切れるかは `is_multiple_of` で調べる（clippy の `manual_is_multiple_of`）。

### 手元で流した検査の結果

- **不変条件の検査（5手）**: `mise run verify-model`（必須の CI と同じ `--max-steps 5`）は、`TIME_UNITS` を消した後のモデルで通った（`[ok] No violation found`）。
- **不変条件の検査（20手）**: `QUINT_VERIFY_MAX_STEPS=20 mise run verify-model`（週1回の検査と同じ深さ）は、手元で途中で終わり、未確認。
  - 1回目は変異検査と同時に流して、Apalache との接続が切れた（`14 UNAVAILABLE: Connection dropped`）。
  - 2回目は単独で流したが、State 19 の不変条件の確認の途中でログが切れ、終わりの行がない。
  - 20手での確認はこの PR の必須ではない（必須の CI は5手。「検査の範囲の上限」の節）。週1回の検査で確かめる。
- **MBT**: `QUINT_VERBOSE=1 mise run test-model` は通った。
- **`.qnt` の変異検査**: `mise run mutate-model` は rc=0 で、所要時間は 9分53秒。11の変異すべてを、宣言どおりの違反の集合と action・項目で拒否した。自己検査も通った。
- **cargo-mutants（差分に当たる変異）**: `scripts/takt/gate.sh mutants` の判定は `PARTIAL_SUCCESS`。45個の変異のうち caught 38、missed 0、unviable 5、timeout 2。
  - timeout の2つは、`decimal.rs` のループの添字の `+=` を `*=` に替えた変異（`leading_digit_count` と `decimal_value`）。添字が0から進まず、ループが終わらなくなる。見逃しではなく、テストが時間切れで止めている。
  - workflow の `gate_mutants` は、`PARTIAL_SUCCESS` を `SUCCESS` と同じく完了として扱う。

## 実装レビューの裁定

TAKT の実装レビュー（5件）を裁定した結果。直すと決まったのは1件で、ほかは留意点として持ち越した。持ち越した4つのうち、`check-generated` の一致は引き継いだ後に手元で確かめた。`check` ジョブの時間は PR の CI で収まらず、`mutate-model` を別のジョブに分けて、関係するファイルが変わったときだけ走らせるようにした（「CI」の節）。

| 項目 | 扱い | 内容 |
|------|------|------|
| `docs/testing.md` の不変条件の一覧の最後の項目と、続く `quint verify` の段落の間に空行がなく、段落が一覧の項目に取り込まれて表示される（architecture-review） | 直した | 空行を1行入れた |
| 生成した Lean のファイルが `check-generated` で一致すること | 確かめた | TAKT の実行では生成物が未追跡で照合できなかった。引き継いだ後、生成物を追加して `mise run verify-lean check-generated` を流し、差分がないことを確かめた。PR の CI の Lean のジョブでも確かめる |
| `mutate-model` を含む `check` ジョブが `timeout-minutes: 18` に収まること | 直した | 手元の `mutate-model` は9分53秒と10分20秒（引き継いだ後の `gate.sh qnt-mutants`）だったが、PR の CI では18分で打ち切られた。変異1つに約2分10秒かかる。変異を減らさずに、`mutate-model` を別のジョブ（`timeout-minutes: 40`）に分け、関係するファイルが変わったときだけ走らせる（「CI」の節） |
| 20手の `quint verify`（`QUINT_VERIFY_MAX_STEPS=20 mise run verify-model`） | 持ち越した | 手元では途中で終わり、未確認（「手元で流した検査の結果」）。この PR の必須ではなく、週1回の検査（`verification-weekly.yml`）で確かめる |
| cargo-mutants（`gate.sh mutants`）が `PARTIAL_SUCCESS` | 持ち越した | 引き継いだ後に流し直しても同じで、45個のうち caught 38、missed 0、unviable 5、timeout 2。timeout の2つはループの添字が進まなくなる変異で、見逃しではない（「手元で流した検査の結果」） |
