# Attractor の値オブジェクト: NodeId と Lean の変換の試行（#18 の PR3）

決定事項の正本は issue #18 の本文と knowledge `attractor-vo-design`（`prompts/knowledge/attractor-vo-design.md`）。この設計ファイルは、そこから PR3 の範囲を具体化したもので、決定事項を変えない。書き方は PR1 の [attractor-vo-enums.md](attractor-vo-enums.md) と PR2 の [attractor-vo-numbers.md](attractor-vo-numbers.md) に合わせる。後の工程（設計レビュー、テスト、実装、検査）は、このファイルを正として進む。PR3 は #18 の最後の PR で、PR の本文に `Closes #18` を入れる。

## 目的と範囲

### 作るもの

1. 値オブジェクト `NodeId` を `crates/fraktory-domain/src/attractor/node_id.rs` に置き、`attractor` 直下へ再エクスポートする（`attractor::NodeId`、`attractor::ParseNodeIdError`）。
2. PBT（proptest）と例のテスト。`crates/fraktory-domain/tests/node_id.rs` に置く。
3. Quint: `models/attractor/types.qnt` に `type NodeId = str` を足す。参照モデル、driver、変異の定義は変えない。
4. Lean（Aeneas）: `NodeId::parse` と、その中の識別子の検査を Lean に変換し、「Ok なら必ず規則を満たす」「規則を満たす入力は必ず Ok」「パニックしない」を証明する（「証明」の節）。変換や証明ができなかった部分は、何が変換できなかったかと試した書き方を、このファイルの「実装で分かったこと」に記録する（それでも PR は作る）。
5. 文書: `docs/testing.md` と `docs/lean-verification.md` に NodeId を足す（「検査」の節の表）。

### この PR で作らないもの

| もの | 理由 |
|------|------|
| `NodeId::new` | 決定事項で「new なし」。入口は `parse` だけ |
| `NodeId` の Quint の参照モデル、driver の action、`.qnt` の変異 | order で「Quint は文字列を等しいかしか比べられないので参照モデルは作らない。types.qnt に str として足す程度」 |
| 空文字を `None` にする変換、DOT の識別子の読み込み（引用符つきの ID など） | 決定事項で「ドメインの外」が扱う |
| 前後の空白の除去、Unicode の文字（`é`、全角の `Ａ`）の受理、大文字と小文字の同一視 | 決定事項の規則は `[A-Za-z_][A-Za-z0-9_]*` だけ。範囲は ASCII の文字 |
| `NodeId` の `Hash`、`Ord`、文字列を借りる口（`as_str`） | 要求がない（PR2 で `Hash` を作らなかったのと同じ）。グラフの型を作るときに要れば足す |
| エラー型への `Display` と `core::error::Error` の実装 | PR1、PR2 と同じ理由（要求がない） |

## 解釈して決めたこと

決定事項と order の文言から直接導いたもの。新しい規則は足していない。

| 項目 | 決めたこと | 根拠 |
|------|------------|------|
| エラー型の名前 | order の `NodeIdError` ではなく `ParseNodeIdError` にする | 既存の値オブジェクトのエラーは10個すべて `Parse<型名>Error` の形（`crates/fraktory-domain/src/attractor.rs` の `ParseEdgeWeightError`、`ParseMaxRetriesError`、`ParseCustomHandlerTypeError` など）。knowledge の決定事項は `Result<Self, XxxError>` と形だけを決め、名前を決めていない。order の `NodeIdError` は「NodeId の型ごとのエラー」という役目を指していて、名前の指定ではないと読んだ。役目（型ごとの enum、`parse` の失敗の理由）は変えない |
| 規則の文字の範囲 | `[A-Za-z_]` と `[A-Za-z0-9_]` は ASCII の範囲だけを指す。`é`、`Ａ`（全角）、`０`（全角）は規則に合わない | 決定事項の規則は文字の範囲の書き方で、Unicode の文字の種類（「字母」など）を指していない |
| エラーの位置の数え方 | `InvalidCharacter { index }` の `index` は、0 から数えた文字（`char`）の位置。先頭の文字は 0 | order の「何番目の文字かを持つ」。Rust の添字の慣習に合わせて 0 から数える。名前を `index` にして、1 から数える「番目」と取り違えないようにする |
| 先頭の文字の誤りの位置 | `InvalidStart` は位置を持たない。位置はバリアントの意味で常に 0 | 同じ事実（位置 0）を2つの形で持たない（コーディングポリシー「状態の正規化」）。order の「先頭の文字が不正」と「途中の文字が不正」を別のバリアントにする |
| 誤りが複数あるとき | 先頭から見て最初に規則に合わない文字だけを報告する。先頭が不正なら、途中の文字は見ない | 型ごとの enum は1つの理由を返す。PR2 の数値と同じく、先に見つかった誤りを報告する |
| バイトで検査することと文字の位置 | 検査は UTF-8 のバイト列（`text.as_bytes()`）で行い、最初に規則に合わないバイトの位置を `index` にする。これは文字の位置と一致する | 規則に合う文字はすべて ASCII で1バイト。最初に合わないバイトより前はすべて規則に合う ASCII の文字なので、バイトの位置 = 文字の位置。ASCII でない文字の UTF-8 のバイトはどれも 0x80 以上で、規則の範囲に入らないので、文字が規則に合わないこととバイトが合わないことは一致する。Lean に変換するためにバイトで書く（「証明」の節） |

## 型と関数

### crate とモジュール

```
crates/fraktory-domain/src/attractor.rs             mod node_id; と pub use を足す
crates/fraktory-domain/src/attractor/node_id.rs     NodeId、ParseNodeIdError、非公開の検査の関数
```

- `attractor.rs` に `mod node_id;` と `pub use node_id::{NodeId, ParseNodeIdError};` を足す（並びは今の名前順に合わせる）。
- 後に syn-check の全 11 規則を有効にしたとき、`ParseNodeIdError` を `src/attractor/parse_node_id_error.rs` に分けた（[syn-check.md](../syn-check.md)）。
- `lib.rs` の lint はそのまま。公開する項目にはすべて doc コメントを付ける。
- 本体の依存は足さない。値は `alloc::string::String` で持つ（`CustomHandlerType` と同じ）。

### NodeId

```rust
/// `[A-Za-z_][A-Za-z0-9_]*`（ASCII）に合う、node の識別子。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeId(String);

/// `NodeId::parse` が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseNodeIdError {
  /// 入力が空文字だった。未設定は `Option<NodeId>` で表し、空文字を `None` にするのは外の層の仕事。
  Empty,
  /// 先頭の文字が ASCII の英字か `_` ではない（数字、記号、空白、ASCII でない文字）。
  InvalidStart,
  /// 先頭より後ろの文字が ASCII の英数字か `_` ではない。`index` は 0 から数えた、最初に規則に合わない文字の位置（1 以上）。
  InvalidCharacter {
    /// 0 から数えた文字の位置。
    index: usize,
  },
}

impl NodeId {
  /// 識別子の文字列から作る。
  ///
  /// # Errors
  ///
  /// 空文字なら Empty、先頭の文字が規則に合わなければ InvalidStart、
  /// 2文字目以降に規則に合わない文字があれば、最初のものの位置を持つ InvalidCharacter を返す。
  pub fn parse(text: &str) -> Result<Self, ParseNodeIdError>;
}

impl fmt::Display for NodeId { /* f.write_str(&self.0) */ }
```

- `parse` は `check_identifier(text.as_bytes())` が `Ok(())` なら `Ok(Self(String::from(text)))`、`Err(e)` ならそのまま `Err(e)` を返す（`match` で書く。試行で変換できた形）。
- `Default`、`FromStr` は実装しない。フィールドは非公開。構造体リテラルは `parse` の中だけ。

### 非公開の検査の関数（`node_id.rs` の中）

```rust
/// 識別子の先頭に置ける ASCII の文字（英字と `_`）のバイトか。
const fn is_identifier_start(byte: u8) -> bool {
  matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'_')
}

/// 識別子の2文字目以降に置ける ASCII の文字（英数字と `_`）のバイトか。
const fn is_identifier_continue(byte: u8) -> bool {
  matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_')
}

/// バイト列が `[A-Za-z_][A-Za-z0-9_]*` に合うか。合わなければ、最初に合わない理由と位置を返す。
const fn check_identifier(bytes: &[u8]) -> Result<(), ParseNodeIdError>;
```

- `check_identifier` は、`bytes.is_empty()` なら `Empty`、`bytes[0]` が `is_identifier_start` でなければ `InvalidStart`、`index = 1` から添字の `while index < bytes.len()` で進み、`is_identifier_continue` でないバイトがあればその `index` で `InvalidCharacter`、最後まで合えば `Ok(())`。
- 標準の `u8::is_ascii_alphabetic`、`is_ascii_alphanumeric`、`is_ascii_digit` は使わない。Aeneas で axiom になる（「証明」の節の試行）。範囲のパターンの `matches!` は透明に変換できた。
- `is_identifier_continue` を `is_identifier_start(byte) || matches!(byte, b'0'..=b'9')` と書くと、clippy の `manual_is_ascii_check` が `is_ascii_digit` を勧め、それは axiom になる。そこで範囲を4つ並べた1つの `matches!` にする。
- 3つとも `const fn`（`clippy::missing_const_for_fn` が deny）。イテレーター、`chars()`、`first()`、`split_first()` は使わない。
- 試作の crate で、この形が `cargo clippy -- -D warnings -W clippy::pedantic`（`missing_const_for_fn`、`unreachable_pub` を deny）に通ることを確かめた。

## 不変条件

| 型・関数 | 存在する値・返す値が満たす条件 |
|----------|--------------------------------|
| `NodeId` | 中の文字列は空でなく、先頭の文字は ASCII の英字か `_`、2文字目以降は ASCII の英数字か `_`。ゆえにすべて ASCII で、バイトの長さ = 文字の数 |
| `NodeId` の `Display` | 中の文字列をそのまま書く。`parse(&v.to_string()) == Ok(v)` で、`parse(s)` が `Ok(v)` なら `v.to_string() == s`（正規化しない） |
| `check_identifier` | どのバイト列でもパニックしない。`Ok(())` ⇔ バイト列が規則に合う。`InvalidCharacter { index }` なら `1 <= index < bytes.len()`、`bytes[index]` は規則に合わず、`bytes[1..index]` はすべて合う |
| `ParseNodeIdError` | `Empty` ⇔ 入力が空。`InvalidStart` ⇔ 空でなく先頭の文字が規則に合わない。`InvalidCharacter { index }` ⇔ 先頭は合い、`index` が最初に合わない文字の位置 |

## 性質

PBT（proptest）で守る性質。`tests/node_id.rs` に置く。テストの側の規則の判定は、本番の関数を使わず、`char` 単位で `char::is_ascii_alphabetic`、`is_ascii_alphanumeric` と `'_'` から書く（本番がバイトで書いていることと独立にし、「解釈して決めたこと」のバイトと文字の一致も確かめる）。

| 番号 | 性質 |
|------|------|
| N1 受理と往復 | 規則に合う任意の文字列 `s`（先頭1文字 + 後ろ0〜63文字）で、`parse(s)` は `Ok(v)`、`v.to_string() == s`、`parse(&v.to_string()) == Ok(v)` |
| N2 先頭の拒否 | 規則の先頭に置けない任意の文字 `c` と任意の `String` `rest` で、`parse(c + rest)` は `Err(InvalidStart)` |
| N3 途中の拒否と位置 | 規則に合う任意の文字列 `p`（1〜32文字）、2文字目以降に置けない任意の文字 `c`、任意の `String` `rest` で、`parse(p + c + rest)` は `Err(InvalidCharacter { index: p の文字の数 })` |
| N4 任意の文字列 | 任意の `String` `s` で `parse(s)` がパニックせず、結果がテストの側の判定と一致する（空→`Empty`、先頭が合わない→`InvalidStart`、最初に合わない文字の位置 `i`→`InvalidCharacter { index: i }`、すべて合う→`Ok(v)` で `v.to_string() == s`） |

生成器:

- 規則に合う文字は、範囲（`'A'..='Z'`、`'a'..='z'`、`'0'..='9'`）からの選択に、範囲の両端（`A`、`Z`、`a`、`z`、`0`、`9`）と `_` を `prop_oneof!` の枝として必ず混ぜる。
- 規則に合わない文字は、範囲のすぐ外の ASCII（`/`、`:`、`@`、`[`、`` ` ``、`{`）、ほかの ASCII の記号と制御文字（空白、`\t`、`\n`、`-`、`.`、`\0`、DEL `\u{7f}`）、ASCII でない文字（`é`、`Ａ`、`０`、`日`、`\u{80}`、任意の `char`）を枝として混ぜ、`char` 単位の判定で規則に合うものを除く。N2 では数字 `0`〜`9` も混ぜる（先頭に置けない）。
- N4 は `any::<String>()` に加え、N1 の文字列を1か所だけ壊したもの（規則に合わない文字の挿入・置き換え、前後への空白の付加）を混ぜる。任意の文字列だけでは、ほとんどが先頭で `InvalidStart` になり、途中の位置の判定を通らないため。
- 境界の文字と ASCII でない文字が実際に出ることは、`prop_assert` ではなく生成器の構成（`prop_oneof!` の枝）で保証する。

性質の範囲を狭めるものはない。N2、N3 で `c` から規則に合う文字を除くのは、除かなければ期待するエラーが成り立たないためで、規則に合う文字列は N1 が受理を確かめる。

## モデル

### `models/attractor/types.qnt`

先頭のコメントの「PR3 の NodeId は PR3 で足す。」を消し、次を足す。

```quint
  // `[A-Za-z_][A-Za-z0-9_]*` の識別子。Quint は文字列を等しいかしか比べられないので、規則はモデルに持たない。
  type NodeId = str
```

### 参照モデルを作らない理由と、対応しないもの

| もの | 対応 | 理由 |
|------|------|------|
| `NodeId::parse` の規則 | 参照モデルを作らない。PBT（N1〜N4）と Lean の証明で守る | order の決定。Quint は文字列の文字を取り出せず、規則を計算できない |
| `value_rules.qnt`、`value_rules_mbt.rs`、`value_rules.mutants.json` | 変えない | NodeId の action がない。照合の本数（32本×16手）、不変条件、変異の数（11）は PR2 のまま |

knowledge quint の「合格の条件」（変異で違反が出る、全 action が起きる、対応表）は、新しいモデルを採用するときの条件で、この PR はモデルを足さないので新しく満たすものはない。`types.qnt` の変更は `mise run check-model`（型検査）で確かめる。

## 証明

### この工程で試したこと

固定した Charon 0.1.332 と Aeneas `nightly-2026.12.03-bdd300b`（mise の導入済みのもの）で、NodeId の書き方を小さな試作の crate で変換した（`charon cargo --preset=aeneas --start-from ...` と `aeneas -backend lean -abort-on-error`）。試作はクローンの中の `target/`（`.gitignore` の対象）に置き、リポジトリのファイルは変えていない。生成した Lean のビルド（`lake build`）は試していない（未確認）。

| 書き方 | 変換の結果 |
|--------|------------|
| A: `&str` を `text.chars()` の `for` で1文字ずつ見て、`char::is_ascii_alphabetic`、`is_ascii_alphanumeric` で判定 | 変換は止まらないが、`core.str.Str.chars` と `Char.is_ascii_alphabetic`、`Char.is_ascii_alphanumeric` が axiom（中身のない宣言）になる。規則の判定が axiom の中にあるので、規則についての証明は書けない |
| B: `&[u8]` を添字の `while` で見て、範囲を比べる（`b >= b'A' && b <= b'Z'` など） | 検査の関数とループは透明（`loop` と本体の関数、`Slice.index_usize`、`core.slice.Slice.is_empty`）。ただし `manual_range_contains` で clippy に落ちる |
| C: B の判定を `matches!(byte, b'A'..=b'Z' \| ...)` の `const fn` にし、非公開の入れ子のモジュールに置く | 透明（範囲は `if` の連鎖と `match` になる）。`--start-from` の非公開の関数のパスも通る。`u8::is_ascii_digit` を使った版だけ axiom が残った |
| `NodeId::parse`（`check_identifier(text.as_bytes())` を `match` して `String::from(text)` で包む） | 透明な定義になる。中で呼ぶ `core.str.Str.as_bytes` と `String` の `From<&str>` が axiom。`NodeId` は Lean の `String` の別名になり、`ParseNodeIdError` は `InvalidCharacter : Std.Usize → ...` を持つ帰納型になる |

結論: `&str` の1文字ずつの処理（A）は、変換はできるが証明できない。order の手順どおり、バイト列（`&[u8]`）を見る実装（C）にする。証明は axiom を通らない `check_identifier` について書き、`parse` については axiom の結果を前提にした形で書く。

### 変換の対象と証明の対象

`scripts/verify-lean.sh` の `start_from` に次の2つを足す。生成物（`verification/lean/FraktoryVerification/Generated/FraktoryDomain.lean`）は生成し直してコミットする。

```
"fraktory_domain::attractor::node_id::check_identifier"
"fraktory_domain::attractor::node_id::NodeId::parse"
```

証明は、証明の側に仕様の値として直接書いた判定で述べる（Rust の関数を参照しない。Rust の範囲を壊したときに証明が落ちるようにするため）。

```lean
def IsStart (b : U8) : Prop := (65 ≤ b.val ∧ b.val ≤ 90) ∨ (97 ≤ b.val ∧ b.val ≤ 122) ∨ b.val = 95
def IsContinue (b : U8) : Prop := IsStart b ∨ (48 ≤ b.val ∧ b.val ≤ 57)
def IsIdentifier (l : List U8) : Prop :=
  ∃ h : 0 < l.length, IsStart (l.get ⟨0, h⟩) ∧ ∀ (i : Nat) (hi : i < l.length), 0 < i → IsContinue (l.get ⟨i, hi⟩)
```

| 生成される名前（`fraktory_domain` の名前空間。実装の工程で生成物から確かめる） | 証明する性質 |
|--------------------------------------------------|--------------|
| `attractor.node_id.check_identifier` | すべてのバイト列で `ok` を返す（パニックしない）。返す値 `r` について、`r = Ok ()` なら `IsIdentifier bytes.val`（Ok なら必ず規則を満たす）、`IsIdentifier bytes.val` なら `r = Ok ()`（規則を満たす入力は必ず Ok） |
| `attractor.node_id.NodeId.parse` | `as_bytes text = ok b` のとき、`parse text = ok (Ok id)` なら `IsIdentifier b`、`IsIdentifier b` なら `parse text` は `Err` を返さない（`String` の `from` が `ok` ならば `Ok`）。`check_identifier b = ok (Err e)` なら `parse text = ok (Err e)` |

- `NodeId.parse` の「パニックしない」と「規則を満たす入力は必ず Ok」は、axiom の `as_bytes` と `String` の `from` が `ok` を返すことを前提にしないと書けない。axiom に仕様を与えると何でも証明できてしまうので、前提として書き、axiom の振る舞いは PBT（N1、N4）で守る。
- `as_bytes` の結果が `text` の UTF-8 のバイト列であることと、バイトと文字の一致（「解釈して決めたこと」）は Lean では示さない。PBT の N3、N4（テストの側は `char` 単位の判定）で守る。
- 証明は、パニックしないこと（`ok` を返すこと）と、規則の2方向を、Aeneas の `⦃ ⦄` の仕様の形で書く。ループは `check_identifier_loop` の不変条件（`1 ≤ index ≤ len`、`bytes[1..index]` はすべて `IsContinue`）で示す。`sorry` を残さない（`lake build --wfail`）。

### 変換できない、または証明できない場合

order により、変換や証明ができなくても PR は作る。そのときは、何が変換・ビルド・証明できなかったかと、試した書き方を「実装で分かったこと」に書く。

| 場合 | 対応 |
|------|------|
| `NodeId::parse` を足した生成物が Lean でビルドできない（`String` の `From<&str>` の axiom など） | `start_from` から `NodeId::parse` を外し、`check_identifier` だけを変換する。`parse` の証明は作らず、外した理由を `docs/lean-verification.md` の「適用範囲の制約」に書く |
| `core.slice.Slice.is_empty` が Aeneas のライブラリで展開できない | Lean の側で、ライブラリの補題か定義の展開で `is_empty ↔ len = 0` を示す。示せなければ、どの書き方を試したかを記録する |
| `check_identifier` の `-abort-on-error` で変換が止まる | 止まった箇所を、試行で透明だった書き方（添字の `while`、範囲の `matches!`、分岐で値だけを決める）に書き直す |
| ループの証明が書けない | 書けなかった性質と、試した不変条件を記録する。`sorry` は残さず、その定理はファイルに入れない |

### Lean のファイル

| ファイル | 内容 |
|----------|------|
| `verification/lean/FraktoryVerification/Generated/FraktoryDomain.lean` | 生成し直す（手で編集しない） |
| `verification/lean/FraktoryVerification/Attractor/NodeId.lean` | 判定の定義（`IsStart`、`IsContinue`、`IsIdentifier`）と、`check_identifier`、`NodeId.parse` の証明 |
| `verification/lean/FraktoryVerification.lean` | `import FraktoryVerification.Attractor.NodeId` を足す |

### 証明が誤りを捕まえることの確認

実装の工程で、次をそれぞれ1か所だけ壊して `mise run verify-lean` が失敗することを確かめ、元に戻す。結果を `docs/lean-verification.md` の表に足す（PR2 と同じ扱い）。

| 壊し方 | 落ちるはずの証明 |
|--------|------------------|
| `is_identifier_start` の `b'A'..=b'Z'` を `b'B'..=b'Z'` にする | `check_identifier`（規則を満たす `A` が Ok にならない） |
| `is_identifier_continue` に `b'-'` を足す | `check_identifier`（Ok なのに規則を満たさない） |
| ループの開始を `index = 2` にする（2文字目を見ない） | `check_identifier`（`a-` が Ok になる） |
| 先頭の検査に `is_identifier_continue` を使う | `check_identifier`（`0a` が Ok になる） |

## 壊しうる入力

| 入力 | 期待 | 壊しうる理由 |
|------|------|--------------|
| `""` | `Empty` | 空の検査を忘れると `bytes[0]` でパニックする |
| `"a"`、`"_"`、`"Z"`（1文字） | `Ok` | ループに入らない経路 |
| `"_"`、`"__"`、`"_1"` | `Ok` | `_` だけ、`_` の後ろの数字 |
| `"0"`、`"9a"`、`"1_"` | `InvalidStart` | 数字は2文字目以降だけに置ける。先頭と途中で判定を取り違えると受理する |
| `"@a"`、`"[a"`、`` "`a" ``、`"{a"`、`"/a"`、`":a"` | `InvalidStart` | 範囲のすぐ外。`<=` と `<` の取り違え |
| `"a@"`、`"a["`、`` "a`" ``、`"a{"`、`"a/"`、`"a:"` | `InvalidCharacter { index: 1 }` | 途中の判定の範囲のすぐ外 |
| `"A"`、`"z"`、`"a0"`、`"a9"`、`"aZ"`、`"az"` | `Ok` | 範囲の両端 |
| `" a"`、`"a "`、`"a b"`、`"a\n"`、`"a\t"` | `InvalidStart`、`InvalidCharacter { index: 1 }` | 前後の空白を除かない |
| `"a-b"`、`"a.b"`、`"a-b-c"` | `InvalidCharacter { index: 1 }` | DOT で使われがちな記号。最初の1つだけを報告する |
| `"abc "`、`"node_1!"` | `InvalidCharacter { index: 3 }`、`{ index: 6 }` | 末尾の文字。ループの終わりの判定 |
| `"é"`、`"日本"`、`"Ａ"`、`"\u{80}"` | `InvalidStart` | ASCII でない文字（多バイト）。Unicode の英字を受理しない |
| `"aé"`、`"ab日"`、`"a０"` | `InvalidCharacter { index: 1 }`、`{ index: 2 }`、`{ index: 1 }` | 位置は文字の位置。多バイト文字の後ろのバイトを数えない |
| `"a\0"`、`"a\u{7f}"` | `InvalidCharacter { index: 1 }` | 制御文字 |
| 非常に長い識別子（数万文字） | `Ok` | 再帰をしないこと（添字のループ）。PBT の上限は64文字で、例のテストで長いものを1つ確かめる |

## テストの一覧

先に書いて失敗させるテスト（RED）。実装の前は `NodeId` と `ParseNodeIdError` がないのでコンパイルに失敗し、失敗の場所は追加したテストのファイル `crates/fraktory-domain/tests/node_id.rs` を指す。

### 例と PBT（`crates/fraktory-domain/tests/node_id.rs`）

| テスト | 守る振る舞い |
|--------|--------------|
| `"a"`、`"_"`、`"A"`、`"Z"`、`"z"`、`"__"`、`"_1"`、`"start"`、`"node_1"`、`"a0"`、`"a9"`、`"aZ"`、`"MyNode_42"` を受け取り、`Display` が同じ文字列 | 受理と、正規化しない書き戻し |
| `"a"` の後ろに `_` を 100000 個並べた文字列を受け取る | 長い入力でもパニックしない |
| `""` は `Empty` | 空の拒否 |
| `"0"`、`"9a"`、`"1_"`、`"@a"`、`"[a"`、`` "`a" ``、`"{a"`、`"/a"`、`":a"`、`" a"`、`"-a"`、`"é"`、`"日本"`、`"Ａ"`、`"\u{80}"` は `InvalidStart` | 先頭の拒否（範囲のすぐ外、数字、空白、ASCII でない文字） |
| `"a@"`、`"a["`、`` "a`" ``、`"a{"`、`"a/"`、`"a:"`、`"a "`、`"a\n"`、`"a\t"`、`"a-b"`、`"a.b"`、`"a-b-c"`、`"aé"`、`"a０"`、`"a\0"`、`"a\u{7f}"` は `InvalidCharacter { index: 1 }`。`"ab日"` は `{ index: 2 }`、`"abc "` は `{ index: 3 }`、`"node_1!"` は `{ index: 6 }` | 途中の拒否と、最初に合わない文字の位置（文字の位置で数える） |
| `NodeId::parse("a") == NodeId::parse("a")`、`NodeId::parse("a") != NodeId::parse("A")` | 等価は値で決まり、大文字と小文字を区別する |
| N1〜N4 | 受理と往復、先頭の拒否、途中の拒否と位置、任意の文字列での一致とパニックしないこと |

- proptest が保存する `crates/fraktory-domain/proptest-regressions/` はコミットする。
- `Default`、`FromStr` を実装しないこと、フィールドが非公開であること、`new` がないことは、テストで固定しない（PR1、PR2 と同じく、レビューの工程で確かめる）。

### Quint

`mise run check-model` が `types.qnt` の型検査を通すこと。MBT と変異検査のテストは変えない。

### Lean

「証明」の節の `check_identifier` と `NodeId.parse` の証明と、「証明が誤りを捕まえることの確認」の4つの壊し方。証明は生成物が要るので、実装の工程で書く。

## 検査

### この変更で動く検査ゲート

| ゲート | 動くか | 内容 |
|--------|--------|------|
| Rust（`gate.sh rust`） | 動く | `cargo fmt --check`、`cargo clippy --workspace --all-targets -D warnings`、`cargo test --workspace`（例のテスト、N1〜N4、既存のテストと固定の種の MBT） |
| Quint（`gate.sh quint`） | 動く | `.rs` と `.qnt` が変わるので動く。`mise run verify-model`（`types.qnt` と `value_rules.qnt` の型検査と不変条件）、`mise run test-model`（照合は PR2 のまま） |
| `.qnt` の変異（`gate.sh qnt-mutants`） | 動く | `types.qnt` が変わるので動く。`mise run mutate-model`（PR2 の11の変異と自己検査。足す変異はない。NodeId の規則がモデルにないため） |
| Lean（`gate.sh lean`） | 動く | `crates/fraktory-domain` と `verification/lean/` が変わる。`mise run verify-lean`（生成し直しと証明の検査） |
| cargo-mutants（`gate.sh mutants`） | 動く | `node_id.rs` の差分に当たる変異。`is_identifier_start`・`is_identifier_continue`・`check_identifier` の戻り値の置き換え、`!` の削除、`<` の置き換え、`index += 1` の置き換え、`Display` の置き換えは、例のテスト（範囲の両端とすぐ外、位置）と N1〜N4 が見分ける。`index += 1` を `*=` にする変異は、PR2 の `decimal.rs` と同じくループが終わらず timeout になりうる（見逃しではない）。除外は作らない |

### CI

- `ci.yml` の Lean のジョブは、`crates/fraktory-domain/src` と `verification/lean` が変わるので、生成物の一致の検査と証明の検査が動く。変更判定のファイルは直さない。
- `Quint model mutations` のジョブは、`scripts/mutate-model-changes.sh` が `models` と `crates/fraktory-domain/src/attractor` の変更を見るので動く。

### 文書の変更

| 対象 | 変更 |
|------|------|
| `docs/testing.md` | 「Attractor の値オブジェクトのテスト」の設計ファイルへのリンクに `attractor-vo-node-id.md`（`NodeId`）を足す。型ごとのファイルの説明に `node_id.rs`（規則に合う文字列の受理と往復、先頭と途中の拒否の理由と位置）を足す。`types.qnt` の説明に、NodeId は文字列の型だけで規則をモデルに持たないことを足す |
| `docs/lean-verification.md` | 「検証対象」の一覧に `check_identifier` と `NodeId::parse` を足す。「証明している性質」の表に2行を足す。「証明が誤りを捕まえることの確認」の表に4行を足す（#18 の PR3 で確認）。「適用範囲の制約」に、`str::chars`、`char::is_ascii_alphabetic`、`is_ascii_alphanumeric`、`u8::is_ascii_digit` が axiom になること、範囲のパターンの `matches!` は透明なこと、`String` の `From<&str>` が axiom になることを足す |
| `models/attractor/types.qnt` | 「モデル」の節のとおり |

直さないもの: `prompts/knowledge/`（決定事項と、NodeId は変換を先に試すという手順。手順は今回のとおり守った）、`.takt/facets/`（prompts を変えないので生成し直さない）、`docs/design/attractor-vo-enums.md` と `attractor-vo-numbers.md`（前の PR の設計の記録）、`.github/workflows/`、`scripts/takt/gate.sh`、`scripts/mutate-model-changes.sh`（見るファイルの範囲に NodeId の変更が入っている）。

## 未確認のまま残るもの

決定事項で決まらない問いは残っていない。次は事実の確認で、後の工程で確かめる。

| 項目 | 確かめる工程と方法 |
|------|--------------------|
| `check_identifier` と `NodeId::parse` を足した生成物が Lean でビルドできること（`String`、`Slice.is_empty`、`ParseNodeIdError` の帰納型） | 実装。`mise run verify-lean`。できなければ「変換できない、または証明できない場合」の表 |
| 生成される Lean の名前（`attractor.node_id.check_identifier` など） | 実装。生成物を読む |
| 本物の crate の lint（`lib.rs` の deny の一覧）で、設計の形が clippy に通ること | 実装。`gate.sh rust`。試作では主な lint で通った |
| `mise run mutate-model` が `types.qnt` の変更後も11の変異を拒否すること | 実装。`gate.sh qnt-mutants` |
| 仕様（attractor-spec）の node の ID の綴り | この工程は仕様の本文を照合していない。規則は決定事項の `[A-Za-z_][A-Za-z0-9_]*` に従う |

## レビュー対応

### 設計レビュー 1回目

| 指摘 | 対応 | 内容 |
|------|------|------|
| ARCH-NODEID-001: エラー型の名前が order の `NodeIdError` と違うのに、理由が書かれていない | 直した | 案 (a) を採った。名前は `ParseNodeIdError` のままにし、「解釈して決めたこと」の表に「エラー型の名前」の行を足して根拠を書いた。根拠は3つある。既存の10個のエラーがすべて `Parse<型名>Error` であること。knowledge の決定事項は `XxxError` の形だけを決めていること。order の `NodeIdError` は役目を指していて、名前の指定ではないと読んだこと |

## 実装で分かったこと

実装の工程で、実際に動かして分かったことと、設計から変えた書き方。規則、エラーの意味、不変条件、性質（N1〜N4）、壊し方は変えていない。

### Lean の変換とビルド

| 項目 | 当たった場合 | 内容 |
|------|--------------|------|
| `NodeId::parse` を足した生成物が Lean でビルドできない | 当たらなかった | `start_from` に `check_identifier` と `NodeId::parse` を足した生成物は、`lake build --wfail` で通った。`NodeId::parse` を `start_from` から外す必要はなかった |
| `core.slice.Slice.is_empty` が展開できない | 当たらなかった | Aeneas のライブラリに `core.slice.Slice.is_empty_spec`（`b = (s.length = 0)`）があり、そのまま使えた |
| `check_identifier` の `-abort-on-error` で変換が止まる | 当たらなかった | 設計の形（添字の `while`、範囲の `matches!`、`const fn`）のまま変換できた |
| ループの証明が書けない | 当たらなかった | `loop.spec_decr_nat` に、測度 `len - index` と不変条件（`1 ≤ index ≤ len`、先頭を除く `index` より前はすべて `IsContinue`）を与えて示した |

- 生成物で axiom になったのは、設計の試行のとおり `core.str.Str.as_bytes` と `String` の `From<&str>`（`alloc.string.String.Insts.CoreConvertFromShared0Str.from`）の2つ。axiom が入ったので、Aeneas が生成物に `noncomputable section` を付けた。既存の証明（`MaxRetries`、`Timeout`、`EdgeWeight`）はそのまま通った。
- 生成される Lean の名前は、`attractor.node_id.check_identifier`、`attractor.node_id.check_identifier_loop`（本体は `check_identifier_loop.body`）、`attractor.node_id.is_identifier_start`、`attractor.node_id.is_identifier_continue`、`attractor.node_id.NodeId.parse`（名前空間 `fraktory_domain`）。`NodeId` は `String` の別名、`ParseNodeIdError` は `InvalidCharacter : Std.Usize → ...` を持つ帰納型。

### 証明の書き方を設計から変えたところ

| 設計の書き方 | 実際の書き方 | 理由 |
|--------------|--------------|------|
| `check_identifier` の2方向（Ok なら規則、規則なら Ok）を別々に述べる | `check_identifier_spec` の1つの定理で、`⦃ r => (r = .Ok () ↔ IsIdentifier bytes.val) ⦄` と同値で述べる | 同値は2方向をどちらも含み、`⦃ ⦄` の形なのでパニックしない（`ok` を返す）ことも含む |
| `parse` を、`parse text = ok (Ok id)` などの等式を前提・結論にして述べる | `NodeId.parse_spec` で、`as_bytes text = ok b` と `String` の `from` が `⦃ _ => True ⦄`（panic しない）を前提に、`⦃ r => Ok _ なら IsIdentifier b.val、Err _ なら ¬ IsIdentifier b.val ⦄` と述べる。エラーをそのまま返すことは `NodeId.parse_err`（`check_identifier b = ok (.Err e)` なら `parse text = ok (.Err e)`）で等式のまま述べる | 固定した Aeneas の `Result` は `ok`/`fail`/`div` の帰納型ではなく（`cases` の枝が `ret` と `vis` になる）、`⦃ ⦄` の結果から `= ok v` を取り出す補題もライブラリにない。前提の axiom の振る舞いは設計のとおり PBT（N1、N4）で守る。意味（Ok なら規則を満たす、規則を満たす入力は Err にならない、エラーをそのまま返す）は設計と同じ |
| `IsIdentifier` の先頭を `l.get ⟨0, h⟩` で書く | `l[0]`（`h : 0 < l.length` のもとでの添字）で書く | 同じ要素を指す書き方の違い。Aeneas の補題（`Slice.index_usize_spec` の `v.val[i.val]`）の形に合わせた |
| — | 補題として `is_identifier_start_spec`、`is_identifier_continue_spec`（`r = true ↔ IsStart b` など）、`check_identifier_loop_spec` を置き、前の2つに `@[step]` を付けた | `check_identifier_spec` とループの証明で `step` に使わせるため |

### 証明が誤りを捕まえることの確認

「証明が誤りを捕まえることの確認」の4つを、`node_id.rs` を1か所ずつ壊して `mise run verify-lean` で確かめ、元に戻した（戻したことはファイルの比較で確認）。4つとも失敗した。

| 壊し方 | 失敗した証明 |
|--------|--------------|
| `is_identifier_start` の `b'A'..=b'Z'` を `b'B'..=b'Z'` にする | `is_identifier_start_spec`（未解決のゴール） |
| `is_identifier_continue` に `b'-'` を足す | `is_identifier_continue_spec`（未解決のゴール） |
| ループの開始を `index = 2` にする | `check_identifier_spec`（証明の途中の `rw` で失敗） |
| 先頭の検査に `is_identifier_continue` を使う | `is_identifier_start_spec`（`is_identifier_start` が使われなくなり、生成されない）と `check_identifier_spec`（未解決のゴール） |

設計では、壊し方の1つめから3つめは `check_identifier` の証明で落ちる見込みだった。実際には、1つめと2つめは判定の補題（`is_identifier_start_spec`、`is_identifier_continue_spec`）で先に落ちた。補題は `check_identifier_spec` が使うので、`check_identifier` の証明の一部として落ちたことになる。

### 検査の結果

| 検査 | 結果 |
|------|------|
| `scripts/takt/gate.sh rust` | SUCCESS。`tests/node_id.rs` の10本（例6、proptest 4）を含めて通った |
| `mise run check-model` | 通った（`types.qnt` と `value_rules.qnt` の型検査） |
| `scripts/takt/gate.sh quint` | SUCCESS（照合は PR2 と同じ32本×16手） |
| `scripts/takt/gate.sh qnt-mutants` | SUCCESS。11の変異をすべて拒否し、自己検査も期待どおり |
| `scripts/takt/gate.sh lean` | SUCCESS（生成し直しと `lake build --wfail`） |
| `scripts/takt/gate.sh mutants` | PARTIAL_SUCCESS。14の変異のうち、12を捕まえ、1つはビルドできず（`parse` を `Ok(Default::default())` にするもの。`NodeId` は `Default` を持たない）、1つ（`check_identifier` の `index += 1` を `*=` にするもの）が時間切れ。見逃し（missed）はない。時間切れは「検査」の節の見込みどおり（`index` が 1 から `*= 1` で進まずループが終わらない）で、除外は作らない |

proptest は失敗しなかったので、`crates/fraktory-domain/proptest-regressions/` は作られなかった。
