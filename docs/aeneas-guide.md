# Aeneas と Lean で証明するときの決まり

Rust のコードを Charon と Aeneas で Lean に変換し、証明を書くときの決まりです。原典は Aeneas 公式の [Tips, Tricks & Pitfalls](https://github.com/AeneasVerif/aeneas/blob/main/documentation/tips-and-tricks.md) で、作業を始める前に全文を読みます。

この文書は、原典の要点と `ideo-plus/fraktor-rs` での実測にもとづく決まりを、fraktory 向けにまとめたものです。検証対象や CI の構成、fraktory で確認した制約は [lean-verification.md](lean-verification.md) にあります。

## まず覚えること

1. ドメインモデル・型・モジュール構成はドメイン本来の概念と DDD の責務境界を一次基準に設計し、Aeneas の抽出容易性や証明の書きやすさ、CI ビルド時間短縮のために本来の型・責務境界を歪めない（ビルド時間や CI 負荷は `lake` キャッシュ・差分実行・計算資源などツール・CI 運用側で吸収する）
2. `heavy-queue` を使う環境では、`lake build`、Charon、Aeneas、`mise run verify-lean` を `heavy-queue` で包んで実行する
3. Lean の定理の文は、Quint Verify が通った `.qnt` から翻訳して書く
4. 判定の関数は、ドメイン本来の設計を保った上で Aeneas が変換できる書き方に限り、文字列の組み立てや入出力は外側の殻に置く
5. 証明では `omega` と `simp_all` を避け、60秒を超える証明は補助補題に分ける

## コマンドの流し方

複数の作業を並行して動かす開発環境など `heavy-queue` を入れているマシンでは、`lake build`、Charon、Aeneas、`mise run verify-lean` を実行するときに `heavy-queue run --kind lean -- <コマンド>`（`PATH` にない場合は `~/.local/bin/heavy-queue run --kind lean -- <コマンド>`）で包みます（`fraktor-rs` と `fraktory` を合わせて Mac 全体で同時1本、ほかの種類の札や通常の札とは上限まで並んで走ります）。`scripts/verify-lean.sh` は入口で全体1枚の `--kind lean` 札を取ります。通常の枠の中から入れ子にすると終了コード 2 で止まるため、外側から包むときも `--kind lean`（または `--exclusive`）を付けます。`heavy-queue` を使わない環境や CI では、そのままコマンドを実行します。

ビルドを伴わない証明ファイル1つの検査（`lake env lean <ファイル>`）も、`heavy-queue` を使う環境では `--kind lean` で包みます。以前は条件つきで列の外で流せましたが、2026年12月7日のカーネルパニックの後に、この例外は取り消しました。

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

## 実践パターン（Issue #112・Wave 6/7）

Issue #112 で [lean-allowlist.tsv](lean-allowlist.tsv) のデータ行を 0 件へ解消した際、および Wave 6/7 で CI・変異検査を整備した際に確立した 4 つのパターンです。ドメイン本来の型と責務境界を保った上で安全に実装・証明するための参照として位置づけており、新しく Aeneas 適合の判定や証明を足すときは、ドメインモデルを歪めない範囲で次の形に揃えます。

### 1. バイト列スライス解析パターン（`parse_bytes` / `as_bytes` / `as_str`）

`str::as_bytes`、`String` の `From<&str>`、`NonZeroU64::new`/`get`、`Iterator::find`、`Vec`/`BTreeMap` の標準ライブラリ実装をそのまま Aeneas へ渡すと、Lean 側で axiom になるか変換が止まります（[lean-verification.md](lean-verification.md) の「適用範囲の制約」）。文字列やコレクションの入口は外側に残し、中核の解析・正規化・判定は `&[u8]` ベースの `#![no_std]` 純粋関数へ分離します。

- **境界の切り方**: 外側の `parse(&str)` や `Display` は `text.as_bytes()` と `as_str()` を経由して中核の `parse_bytes(&[u8])` や `as_bytes(self) -> &'static [u8]` へ委譲するだけにします。バイト列の比較は添字の `while` ループ（`attractor::bytes::equal`、`req_trace::bytes::equal`、`quint_lean::bytes::equal`）で書きます。
- **公理の検査**: Charon の `--start-from` に `&[u8]` 純粋関数を登録し、Lean 4 の標準 3 公理（`propext`、`Classical.choice`、`Quot.sound`）のみで証明します。`cargo xtask lean-audit`（`mise run lean-audit`）で `sorryAx`、コンパイラ信頼公理、未登録公理が 0 件であることを検査します。
- **`crates/fraktory-domain/src/attractor/` の実例**: `FidelityMode`（`fidelity_mode.rs`）、`ReasoningEffort`（`reasoning_effort.rs`）、`StageStatus`（`stage_status.rs`）、`BuiltInHandlerType`（`built_in_handler_type.rs`）は `parse_bytes` / `as_bytes` / `as_str` の組に揃え、`HandlerType::classify_bytes`（`handler_type.rs`）と `CustomHandlerType::check_bytes`（`custom_handler_type.rs`）で組み込み／独自ハンドラの判定を分離しています。`Timeout`（`timeout.rs`）は `NonZeroU64` を通らない `Timeout::parse_millis_bytes` と `TimeUnit::parse_bytes` / `millis` / `millis_of` / `largest_dividing` を切り出し、共有 10 進パーサ `attractor::decimal`（`decimal.rs`）の `is_ascii_digit` / `leading_digit_count` / `decimal_value` を使います。証明は `verification/lean/FraktoryVerification/Attractor/` 配下の各ファイル（`Bytes.lean`、`Decimal.lean`、`FidelityMode.lean`、`ReasoningEffort.lean`、`StageStatus.lean`、`HandlerType.lean`、`CustomHandlerType.lean`、`Timeout.lean`）で、`expectedBytes` などの仕様値を Lean 側に直接定義して標準 3 公理のみで示します。
- **`crates/fraktory-tool-decision/src/` の実例**: `tools/req-trace` から切り出した `req_trace`（`RequirementIdSpan::parse`、`TagSpan::parse`、`ArtifactKind::parse_bytes`、`EarsType::parse_bytes`、`SectionHandling::parse_bytes`、`check_ears_statement` 等、証明は `Tooling/ReqTrace.lean`）と、`crates/quint-lean` から切り出した `quint_lean`（`decide::decide_definition_mode` 等の純粋判定と `QualifierKind::parse_bytes`、`OpcodeCategory::classify_bytes`、`is_plain_ascii_ident`、`is_lean_keyword`、`needs_lean_quoting` 等、証明は `Tooling/QuintLean.lean`）が同じ構成を採っています。

### 2. `thin-delegation-only` 境界と `docs/lean-allowlist.tsv` 0 件維持

Aeneas が扱いにくい処理と純粋判定の責務をファイル・crate 単位で分け、`cargo xtask formal-evidence` の検査に整合させます。

- **薄い殻と中核純粋判定の境界**: CLI 引数処理、ファイル・git・`gh` の入出力、JSON や AST/IR の走査、利用者向けの文字列整形は薄い殻（`xtask/`、`tools/req-trace/`、`crates/quint-lean/` の走査・整形層、`crates/fraktory-domain` の `&str`/`Display` 入口）に置きます。条件分岐を含む中核の純粋判定は `crates/fraktory-domain` または `crates/fraktory-tool-decision` の `#![no_std]` 関数へ集め、殻からは判断を迂回せずに委譲します（[tooling.md](tooling.md)）。
- **`formal-evidence` 検査と `Lean 対象外` の 4 分類**: `cargo xtask formal-evidence` は、変更された本番 Rust ファイルが「Lean 検証対象」「[lean-allowlist.tsv](lean-allowlist.tsv)」「有効な `Lean 対象外` 宣言」のいずれかに含まれるかを Fail Closed で検査します。PR 本文またはコミットで自己申告できる分類は `concurrency-async`、`ffi-unsafe-io`、`ci-docs-non-decider`、`thin-delegation-only` の 4 類に限ります（書式: `` Lean 対象外: <分類> | `<file:line>` | <理由> | 代替検証: `<パス>` ``）。ローカル実行では `PR_BODY_FILE` または `--pr-body-file <path>` で PR 本文を渡し、`merge_group` では `--merge-group-base <sha>` で対象 PR 本文を取得して検査します。
- **`thin-delegation-only` の使い方と allowlist 0 件維持**: 純粋判定を検証済み関数へ移し、殻が委譲と入出力・整形だけになったファイルには `thin-delegation-only` を宣言し、統合テストや PBT・MBT などの代替検証パスを明記します。`aeneas-unsupported` の自己申告は拒否されます。Issue #112 の完了により [lean-allowlist.tsv](lean-allowlist.tsv) のデータ行は 0 件になっており、真のツールチェーン制約が出ない限り 0 件を維持します。

### 3. Quint ↔ Lean 1:1 対応・双方向 `↔`・`Quint:` 参照・`private` 補助補題

Quint のモデルで定めた不変条件を Lean 証明へ正確に写し、仕様と証明の乖離を防ぎます。

- **1:1 対応と対応表**: `verification/lean/FraktoryVerification/Tooling/` の中核判定定理は、翻訳元 `.qnt`（`models/tooling/req_trace.qnt`、`models/tooling/quint_lean.qnt` 等）の不変条件と 1:1 に対応させ、定理名を不変条件名に揃えます。ファイル冒頭のコメントに翻訳元 `.qnt` のパスと不変条件・定理の対応表を置きます。
- **双方向 `↔` の維持**: Quint 側の `iff` 不変条件を Lean 側で片方向 `→` や無 panic のみの `True` へ弱体化しません。たとえば `QuintLean.lean` の `singletonTupleUnsupported`（`r = true ↔ len ≠ 1#usize`）、`recordUniqueIffSingleMatch`（`r = true ↔ count = 1#usize`）、`itfMissingRecorderNeverEmits`、および `ReqTrace.lean` の `tagSiteValidIffAllChecksPass`、`tagTargetCoversIffApprovedMatchedNeeded` のように双方向 `↔` のまま証明します。
- **公開定理への `Quint:` 参照行**: Quint 不変条件に対応する各公開定理の doc コメントには `Quint: <相対パス> :: <不変条件名>`（例: `Quint: models/tooling/quint_lean.qnt :: singletonTupleUnsupported`）を付け、仕様から証明への追跡経路を残します。
- **補助補題の `private` 限定**: ループ不変条件の補助定理（`equal_loop_spec`、`take_succ_of_lt` など）や内部バイト判定の無 panic 補題（`@[local step] private theorem ...`）は `private` に限定し、公開定理を仕様対応の定理と明示的なヘルパ仕様だけに絞ります。
- **`docs/lean-verification.md` との同期**: 検証対象の関数や公開定理を追加・変更したら、[lean-verification.md](lean-verification.md) の「検証対象」と「証明している性質」一覧表を同じ変更で更新します。

### 4. 大規模 `.qnt` の独立サブシステム分割パターン

状態変数とアクションの多い総合モデルを 1 つの Apalache 実行へ詰め込むと、SMT コンテキストが超線形に膨らみ、`verify-model` や変異検査の実行時間が急増します。直前の状態を読まない独立サブシステム単位で単一正本モデルへ分割し、重複を排除します（Issue #162）。

- **独立サブシステムへの単一正本分割**: 旧 `models/tooling/workflow.qnt` は 11 サブシステムを単一モデルに抱えていたため Apalache 1 回あたり約 174 秒（CI 約 8 分）かかっていました。これを `workflow.qnt`（トリガ・RTR、14 不変条件）、`workflow_ops.qnt`（マージキュー・スイープ・`#[ignore]` 監査・日次、15 不変条件）、`workflow_ci.qnt`（checkout・Lean 変更判定・Wave 6 CI 制御、20 不変条件）、`workflow_gate_veil.qnt`（`Fraktory CI Gate`・標本の定数と到達状態の範囲の全状態検査である Veil の変更判定・CI ジョブ選択、8 不変条件）の 4 モデルへ重複なく分割しています。変異検査 `models/tooling/workflow.mutants.json` は `models/tooling/workflow_gate_veil.qnt` と専用 MBT ドライバ `workflow_gate_veil_mbt` を対象とし、1 回数秒で全変異を検証します。ここで扱う Veil の変更判定は「標本の定数と到達状態の範囲の全状態検査（Veil）」を実行するかの判定であり、Lean 4 カーネルが検査する証明とは別系統として区別します。
- **重複排除・欠落防止テスト**: 分割後の 4 モデル間で不変条件の重複や欠落が起きないよう、`xtask/tests/workflow_triggers.rs` の `workflow_split_models_partition_invariants_without_duplication` で 57 不変条件の排他分割を毎回検査します（重複を注入した負の対照を含みます）。
- **対照 1b（`parse` 変異）の確保**: `cargo xtask mutate-model` の自己検査では、宣言の `parse` を状態の項目へ置き換えて拒否されないことを確かめる対照 1b が走ります。分離先の変異定義にも `violated_invariants: []` かつ `mbt.item: "parse"` の変異（`models/tooling/workflow.mutants.json` の `ci-job-unknown-name-parse`）を 1 件以上含めます。

## 現行コードとの差分

この決まりを入れた時点で、既存のコードと証明には次の差分が残っています。新しく書くコードや証明はこの文書の決まりに従い、既存の箇所は別途段階的にそろえます。

- `scripts/verify-lean.sh` はまだ `-loops-to-rec` を付けておらず、既存のループの証明は `loop.spec_decr_nat` を使っています。
- 既存の証明ファイルには、冒頭に翻訳元の `.qnt` ファイル名・定義名の記載がないもの、`omega` や `simp_all` を使っているもの、定理ごとの非形式の証明の筋コメントがないものがあります。
- 抽出の起点から届く既存の型には `#[derive(Debug, PartialEq)]` が残っており、一部の判定関数には `str` / `String` の使用やループ内の早い `return` が残っています。
