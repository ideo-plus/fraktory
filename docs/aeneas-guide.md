# Aeneas と Lean で証明するときの決まり

Rust のコードを Charon と Aeneas で Lean に変換し、証明を書くときの決まりです。原典は Aeneas 公式の [Tips, Tricks & Pitfalls](https://github.com/AeneasVerif/aeneas/blob/main/documentation/tips-and-tricks.md) で、作業を始める前に全文を読みます。

この文書は、原典の要点と `ideo-plus/fraktor-rs` での実測にもとづく決まりを、fraktory 向けにまとめたものです。検証対象や CI の構成、fraktory で確認した制約は [lean-verification.md](lean-verification.md) にあります。

## まず覚えること

1. `heavy-queue` を使う環境では、`lake build`、Charon、Aeneas、`mise run verify-lean` を `heavy-queue` で包んで実行する
2. Lean の定理の文は、Quint Verify が通った `.qnt` から翻訳して書く
3. 判定の関数は Aeneas が変換できる書き方に限り、文字列の組み立てや入出力は外側の殻に置く
4. 証明では `omega` と `simp_all` を避け、60秒を超える証明は補助補題に分ける

## コマンドの流し方

複数の作業を並行して動かす開発環境など `heavy-queue` を入れているマシンでは、`lake build`、Charon、Aeneas、`mise run verify-lean` を実行するときに `heavy-queue run --kind lean -- <コマンド>`（`PATH` にない場合は `~/.local/bin/heavy-queue run --kind lean -- <コマンド>`）で包みます（`fraktor-rs` と `fraktory` を合わせて Mac 全体で同時1本、ほかの種類の札や通常の札とは上限まで並んで走ります）。`scripts/verify-lean.sh` は入口で全体1枚の `--kind lean` 札を取ります。通常の枠の中から入れ子にすると終了コード 2 で止まるため、外側から包むときも `--kind lean`（または `--exclusive`）を付けます。`heavy-queue` を使わない環境や CI では、そのままコマンドを実行します。

`heavy-queue` を使う環境でも、ビルドを伴わない証明ファイル1つの検査（`lake env lean <ファイル>`）は例外として `heavy-queue` の外で実行できます。この例外を使うには、次の5条件をすべて満たす必要があります。

1. 1担当につき同時に1本まで
2. 新しいビルドを起こさない
3. 最初の1回で `/usr/bin/time -l` により実行時間と最大メモリを測って記録し、2分超または 4GB 超なら例外を使わない
4. 実行前に5分の load average が 35 未満である
5. 実行前に `heavy-queue status`（`PATH` にない場合は `~/.local/bin/heavy-queue status`）で `--exclusive`（独占）の札が実行中でないことを確かめ、実行中なら独占の計測の数字の意味を守るため終わるまで待つ

## 定理の文の出どころ

振る舞いのマスターは Quint です。Lean の定理の文は、Quint Verify が通った `models/` 配下の `.qnt` にある不変条件と `action` の事前・事後条件を翻訳して作ります。仕様書や実装から直接書き起こしません。

対応する記述が `.qnt` にないときは、先に `.qnt` に足して Quint Verify を通します。仕様書の出典は `.qnt` 側に書きます。

証明ファイルの冒頭には、翻訳元の `.qnt` ファイル名と定義名を書きます。状態遷移の関数は `&mut self` が目標ですが、`&self` で新しい値を返す形でも構いません。形をそろえるために振る舞いを変えてはいけません。

## 抽出

ループは Aeneas に `-loops-to-rec` を付けて再帰関数として抽出します。既定の不動点（`loop`）の形は証明の補題や自動化がまだ十分に整っていないため、原典でも `-loops-to-rec` が推奨されています。再帰関数として抽出したループは、`unfold` と `step` で証明します。

## 証明の書き方

### 着手前と分割

- 証明を書く前に、非形式の証明の筋をコメントで書きます。
- `if` と `match` は fold 定理つきの補助関数に切り出し、証明を小さく分けます。
- 大きな `exact ⟨..., fun x => by ...⟩` は書きません。編集のたびに式全体が再検査されるため、`refine ⟨..., ?_, ?_⟩` か `apply` でゴールを分け、`·` で1つずつ証明します。
- 関数が `match` や `if` で始まるときは、`step` の前に `split` を入れます。先に入れないと termination error になります。

### タクティクの選び方

- `Nat` の引き算は 0 で止まります。`Int` にするか、前提 `(h : a ≥ b)` を付けるか、`z + y = x` の形に書き換えます。
- `simp_all` は必要な仮説を消すことがあります。代わりに `simp [h1, h2]` または `simp [*]` を使います。
- `grind` より `agrind` を使います。`agrind` が失敗したら `simp [*]; agrind` を試します。
- `omega` は使いません。機械整数、`U32.max`、リストの長さを扱えないためです。代わりに `scalar_tac` と `agrind` を使います。

### 保守性と仕上げ

- 生成されたモデルの名前を並べた大きな `simp only [...]` は書きません。再抽出で名前が変わると壊れるためです。使われていない `simp` の引数は消します。
- `Aeneas.Std` の定義（`Slice`、`Array`、`UScalar`、`core.*` など）は `unfold` しません。`unfold` したくなったら補題が足りない合図なので、Aeneas のライブラリを grep で探し、なければ補題を足します。
- 後ろの条件が前の条件に依存する事後条件は、`a ∧ b` ではなく `∃ (_ : a), b` で書きます。
- `step*?` で展開した証明を出し、局所の `agrind` 補題を足して `step*` を再実行する手順で、証明を短く整えます。

## 時間の目安と上限

証明の所要時間の目安と、超えたときの対応は次のとおりです（原典の基準）。

| 関数の大きさ | 目安 | 超えたときの対応 |
| --- | --- | --- |
| bind 3〜5 | 0.5〜2秒 | — |
| bind 10〜15 | 2〜10秒 | — |
| bind 20以上 | 10〜60秒 | 分割を検討する |
| 60秒超 | — | fold 定理や補助補題に分ける |

`set_option maxHeartbeats ... in` と `maxRecDepth` は最後の手段とし、既定の設定にはしません。1,000,000 heartbeats 以上が要る場合は、上限を上げずに証明を組み直します。

証明が遅くなる主な兆しは次の5つです。

- `step` を約25回以上続けている
- 仕様の量化子が深い
- `agrind` ではなく `grind` を使っている
- 仮説の多い大きな `simp` を呼んでいる
- 大きな関数の中で `simp_all` を使っている

## Aeneas に合う書き方の約束

判定の関数は、Aeneas の仕様と `fraktor-rs` での実測にもとづく次の約束に沿って書きます。fraktory での試行結果や制約は [lean-verification.md](lean-verification.md) の「適用範囲の制約」も参照してください。

1. 入力を値で受け、出力を値で返します。内部可変性（`Atomic` など）、IO、時計、クロージャー、`dyn` は使いません。`&mut self` は使って構いません。
2. 判定の中で `str` と `String` を使いません。名前は外側で番号に置き換えるか、`&[u8]` を添字のループで読みます。`str::contains` は使いません。`fraktor-rs` の実測で、Aeneas が crate ごと止まりました。
3. 文面は判定の外側で組み立てます。判定は値を持った enum のエラーを返します。`format!` と `to_string` は殻の側に置きます。`fraktor-rs` の実測で、どちらも Lean 側で公理になりました。
4. イテレーターの連鎖を使わず、`while` と添字で書きます。ループの中の早い `return` は補助関数に分けます。
5. `f64` は使いません。`BTreeMap` や `HashMap` を判定に渡さず、必要な行だけか、整列した `Vec` またはスライスを渡します。
6. 抽出の起点から届く型に、`#[derive(Debug, PartialEq)]` と手書きの `Debug` を付けません（`fraktor-rs` の実測にもとづく方針）。比較が要るなら `fn same(&self, other: &Self) -> bool` を手で書き、`Debug` は殻の側の型に付けます。
7. 時間はできるだけナノ秒の `u64` で受けます。`Duration` を使う場合は、足りない演算のモデルを Lean 側に先に足します。
8. 桁あふれは `checked_*` や `saturating_*` で明示します。定理には「どの入力でも値を返す（panic しない）」を必ず含めます。
9. 型引数は使って構いませんが、トレイト境界は付けません。可変参照で具体化する型引数は Aeneas が扱えません。

## 構造の規約

- 1型1ファイルとし、配線は直属の親モジュールが `mod x; pub use x::X;` で子を公開する形だけにします。fraktory では `syn-check` の `type-per-file` と `module-wiring` で CI 検査しています（[syn-check.md](syn-check.md)）。
- `#![no_std]` で書き、判定の中では `alloc` もできるだけ使いません。`Vec` が要る箇所は、スライスを受け取る形にできないかを先に考えます。
- 殻（`xtask` など）は判定の関数を呼ぶだけにし、判定を迂回して同じ規則を書き直しません（[tooling.md](tooling.md)）。
- 呼び出しの入口は値オブジェクトを引数に取らないと呼べない形にし、判定を通らずに済む経路を作りません。

## 現行コードとの差分

この決まりを入れた時点で、既存のコードと証明には次の差分が残っています。新しく書くコードや証明はこの文書の決まりに従い、既存の箇所は別途段階的にそろえます。

- `scripts/verify-lean.sh` はまだ `-loops-to-rec` を付けておらず、既存のループの証明は `loop.spec_decr_nat` を使っています。
- 既存の証明ファイルには、冒頭に翻訳元の `.qnt` ファイル名・定義名の記載がないもの、`omega` や `simp_all` を使っているもの、定理ごとの非形式の証明の筋コメントがないものがあります。
- 抽出の起点から届く既存の型には `#[derive(Debug, PartialEq)]` が残っており、一部の判定関数には `str` / `String` の使用やループ内の早い `return` が残っています。
