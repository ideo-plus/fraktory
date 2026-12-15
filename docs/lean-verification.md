# Aeneas と Lean による形式検証

Rust のコードを [Charon](https://github.com/AeneasVerif/charon) と [Aeneas](https://github.com/AeneasVerif/aeneas) で Lean に変換し、変換結果について Lean で証明を書いて検査します。Quint Connect によるモデルベーステスト（[testing.md](testing.md)）が実行例をモデルと照合するのに対し、こちらはすべての入力について性質が成り立つことを示します。

証明の書き方、Aeneas に合う Rust の書き方の約束、コマンドの流し方は [aeneas-guide.md](aeneas-guide.md) にまとめています。

## 検証対象

検証対象は `crates/fraktory-domain` と `crates/fraktory-tool-decision` のライブラリの本体です。Charon の `--start-from` で、証明の対象の関数と、そこから辿れるものだけを変換します（`scripts/verify-lean.sh` の `domain_start_from` と `tool_decision_start_from`）。

`crates/fraktory-domain` で変換するのは次の関数です。

- `attractor::max_retries::MaxRetries::total_attempts`
- `attractor::timeout::Timeout::parse_millis_bytes`、`TimeUnit::parse_bytes`、`TimeUnit::millis`、`TimeUnit::millis_of`、`TimeUnit::largest_dividing`（`Timeout` の `"amount + unit"` バイト列解析・単位解析・単位換算・桁あふれ／ゼロ拒否・最大割切単位選択。中で呼ぶ `attractor::bytes::equal`・`attractor::decimal::leading_digit_count`・`attractor::decimal::decimal_value` も辿られる）
- `attractor::edge_weight::EdgeWeight` の `Ord` の実装（上位の trait の `PartialOrd` と `PartialEq` も辿られる）
- `attractor::node_id::check_identifier`（識別子の規則の検査）と `NodeId::parse`
- `attractor::shape::Shape::handler_type`（形から組み込み handler への対応）
- `attractor::fidelity_mode::FidelityMode::parse_bytes` と `FidelityMode::as_bytes`（忠実度モードのバイト列解析・正規バイト列変換。中で呼ぶ `attractor::bytes::equal` も辿られる）
- `attractor::reasoning_effort::ReasoningEffort::parse_bytes` と `ReasoningEffort::as_bytes`（推論強度のバイト列解析・正規バイト列変換。中で呼ぶ `attractor::bytes::equal` も辿られる）
- `attractor::stage_status::StageStatus::parse_bytes` と `StageStatus::as_bytes`（段階結果のバイト列解析・正規バイト列変換。中で呼ぶ `attractor::bytes::equal` も辿られる）
- `attractor::built_in_handler_type::BuiltInHandlerType::parse_bytes`、`BuiltInHandlerType::as_bytes`、`attractor::handler_type::HandlerType::classify_bytes`、`HandlerType::resolve_bytes`（組み込みハンドラ名のバイト列解析・正規バイト列変換、組み込み／独自ハンドラの排他的振り分け、および `type` 属性による `shape` 由来ハンドラの上書き解決。中で呼ぶ `attractor::bytes::equal` と `Shape::handler_type` も辿られる）
- `attractor::custom_handler_type::CustomHandlerType::check_bytes`（独自ハンドラ名のバイト列検証。空文字と組み込み 9 種を拒否し、空白のみを含むそれ以外の非空バイト列を受理する。中で呼ぶ `BuiltInHandlerType::parse_bytes` と `attractor::bytes::equal` も辿られる）
- `attractor::decimal::leading_digit_count` と `attractor::decimal::decimal_value`（`EdgeWeight`・`MaxRetries`・`Timeout` が共有する ASCII 10 進数字列の先頭数字長と `u64` 10 進値変換。中で呼ぶ `attractor::decimal::is_ascii_digit` も辿られる）

`crates/fraktory-tool-decision` は、開発のツールの判断のライブラリです（[tooling.md](tooling.md)）。変換するのは次の関数です。

- `merge_pr::decide`（マージの判断。中で呼ぶ `CommitId::same` も辿られる）
- `merge_pr::CheckState::of`（必須のチェックの実行ごとの bucket の要約）
- `merge_pr::Reason::outcome`（理由ごとの結果の語）
- `merge_pr::RunWait::after`（再評価の実行を1回読んだ後に、読み直すかを決める）
- `merge_pr::RepositorySource::of`（`GH_REPO` のバイト列からリポジトリの取得元を決める。中で呼ぶ `find_slash`、`is_valid`、`all_allowed_bytes`、`is_allowed_byte`、`is_github_com`、`holds_ascii_lower_at` も辿られる）
- `gate::decide`、`gate::Reason::outcome`、`gate::GateKind::target_rule`（検査ゲートの Outcome の判断）
- `gate::TargetRule::any`、`gate::TranslateDir::readable`（差分から対象を決める処理と、`verify-lean.sh` の translate の行の読み方）
- `gate::StderrPlan::new` と `written`（標準エラーに出す量）
- `gate::failure_points_at_change`、`gate::BaseChoice::of`（red の失敗の場所の読み方と、base の候補の選び方）
- `mutate_model::judge`、`mutate_model::Verdict::rejected`、`mutate_model::Expectation::other_item`（変異の拒否の判定と自己検査の対照）
- `mutate_model::Occurrence::of`、`mutate_model::MismatchAt::read`（置き換え元の出現回数と、cargo test 出力からの最初の食い違いの読み取り）
- `mutate_model::changes::decide`、`mutate_model::changes::Reason::runs`、`mutate_model::changes::any_relevant`（CI で変異検査を走らせるかの判定）
- `workflow::trigger::decide`、`workflow::trigger::subscribed`（イベントで workflow の run とジョブができるか。中で呼ぶ `evaluate`、`Value::truthy`、`Value::same` も辿られる）
- `workflow::test_merge`、`workflow::merge_group_head`、`workflow::pull_request_base`（CI の checkout が、イベントの名指すコミットか。PR の検査がどのコミットと比べるか）
- `workflow::lean_changes::BaseSource::of`、`workflow::lean_changes::decide`、`workflow::lean_changes::Reason::runs`、`workflow::lean_changes::any_relevant`（CI で Lean の検査を走らせるか）
- `workflow::all_succeeded`、`workflow::queue_pr_number`（`Fraktory CI Gate` の集約と、マージキューの PR 番号。中で呼ぶ `succeeded` も辿られる）
- `workflow::trivy::Finding::new`、`workflow::trivy::occurrences`、`workflow::trivy::decide`、`workflow::trivy::Verdict::passes`（Trivy の結果を数えるか、ID ごとの件数、失敗にするか。中で呼ぶ `Finding::counted` と `any_counted` も辿られる）
- `workflow::weekly::decide`、`workflow::weekly::Reason::runs`、`workflow::weekly::failed`（schedule で main が進んだか、issue に載せるジョブ）
- `workflow::weekly::Durations::of`、`workflow::weekly::checker_ms`、`workflow::weekly::explored_states`、`workflow::weekly::explore_ms`、`workflow::weekly::starts_checker`（Veil の検査の所要時間の分け方と、ログから読む数。中で呼ぶ `last_number` も辿られる）
- `local_gate::plan::decide`、`is_prod_rust`、`is_quint_relevant`、`is_lean_relevant`、`is_veil_relevant`、`Plan::needs_formal_tools`（ローカル形式検証ゲートのフェーズ選択）
- `local_gate::mode::decide`（Fail Closed な実行モード判定）
- `local_gate::evidence::decide`、`parse_exemption_line`、`has_reserved_val_invariant`（`Lean 対象外` 厳格 4 類パーサ、証拠判定、`val invariant` 予約語検査）
- `req_trace::decide::decide_tag_site`、`decide_tag_target`、`decide_requirement_coverage`、`decide_section_coverage`、`decide_section_row_reason_ok`、`is_running_test`、`is_valid_section_id`、`opens_as_ears`、`check_ears_statement`、`ArtifactKind`、`RequirementStatus`、`RequirementIdSpan`、`TagSpan`、`EarsType`、`EarsReport`、`SectionHandling`（`tools/req-trace` から切り出した要求トレーサビリティ・EARS 形式・節被覆・テスト配置の純粋判定とバイト列パーサ）
- `quint_lean::decide::decide_definition_mode`、`is_invariant_definition`、`decide_let_binding`、`decide_var_access`、`decide_state_arg`、`decide_action_call`、`decide_tuple_arity`、`is_valid_tuple_item_index`、`decide_record_match`、`decide_itf_invariant`、`is_plain_ascii_ident`、`is_lean_keyword`、`needs_lean_quoting`、`is_generated_name`、`is_atomic_term` および各判定型（`TranslationMode`、`QualifierKind`、`ModeVerdict`、`LetBindingVerdict`、`StateArgVerdict`、`ActionCallVerdict`、`TupleSupportVerdict`、`RecordMatchVerdict`、`ItfInvariantVerdict`、`OpcodeCategory`）（`crates/quint-lean` から切り出した Quint→Lean 翻訳の純粋判定とバイト列分類）

`crates/fraktory-domain` の crate 全体を変換すると、生成物が Lean でビルドできません（「適用範囲の制約」）。`NodeId`・`FidelityMode`・`ReasoningEffort`・`StageStatus`・`BuiltInHandlerType`・`HandlerType`・`CustomHandlerType`・`Timeout` 以外の未移行型の `parse` は、文字列の関数が axiom になるため引き続きプロパティベーステストで守ります（[testing.md](testing.md)）。`NodeId::parse` は規則の検査をバイト列の `check_identifier` に切り出して証明し、`parse` 本体は中で呼ぶ axiom（`str::as_bytes` と `String` の `From<&str>`）の振る舞いを前提にした形で証明します。`FidelityMode`・`ReasoningEffort`・`StageStatus`・`BuiltInHandlerType` はバイト列の `parse_bytes` と `as_bytes`（および内部の `attractor::bytes::equal`）を切り出して標準 3 公理のみで証明し、`HandlerType` は組み込み／独自振り分けを `classify_bytes`、`CustomHandlerType` は独自ハンドラ名の検証を `check_bytes` として切り出して標準 3 公理のみで証明します。`Timeout` は `NonZeroU64` を通らない `parse_millis_bytes`・`TimeUnit::parse_bytes`・`TimeUnit::millis`・`TimeUnit::millis_of`・`TimeUnit::largest_dividing` を切り出して標準 3 公理のみで証明し、外側の `parse(&str)`・`parse_bytes(&[u8])`・`Display` はこれらへ委譲します。

検証対象をテストのコードに置く案は採りませんでした。固定している Charon 0.1.332 にはテストのコードだけを変換するオプション（`--test`）がありません。`charon cargo -- --lib --tests` で試したところ、結合テストが使う `quint_connect` や `serde` まで変換対象に入り、LLBC が約33万行になりました。

## 構成

- `crates/fraktory-domain/src/` と `crates/fraktory-tool-decision/src/` は、変換する Rust のコードです。
- `verification/lean/` は Lean のプロジェクトです。`lakefile.toml` で Aeneas の Lean ライブラリを、`lake-manifest.json` で mathlib などの依存をコミット単位で固定しています。
- `verification/lean/FraktoryVerification/Generated/` には、Aeneas が生成した Lean のファイルを置きます。crate ごとに1つのファイル（`FraktoryDomain.lean`、`FraktoryToolDecision.lean`）になります。証明がどのコードについてのものかをレビューで読めるように、生成したファイルもコミットします。手で編集してはいけません。
- `verification/lean/FraktoryVerification/Attractor/` は、生成されたコードについての証明です。型ごとに `Bytes.lean`、`Decimal.lean`、`MaxRetries.lean`、`Timeout.lean`、`EdgeWeight.lean`、`NodeId.lean`、`Shape.lean`、`FidelityMode.lean`、`ReasoningEffort.lean`、`StageStatus.lean`、`HandlerType.lean`、`CustomHandlerType.lean` を置きます。
- `verification/lean/FraktoryVerification/Tooling/` は、ツールの判断についての証明です。マージの判断の証明を `MergePr.lean` に、検査ゲートの判断の証明を `Gate.lean` に、変異検査の判断の証明を `MutateModel.lean` に、workflow の判断の証明を `Workflow.lean` に、security と週1回の検証の判断の証明を `SecurityWeekly.lean` に、ローカル形式検証ゲートの判断の証明を `LocalGate.lean` に、要求トレーサビリティの判断の証明を `ReqTrace.lean` に置きます。`Gate.lean`、`MutateModel.lean`、`Workflow.lean`、`SecurityWeekly.lean`、`LocalGate.lean`、`ReqTrace.lean` の定理は対応する Quint モデル（`models/tooling/gate.qnt`、`models/tooling/mutate_model.qnt`、`models/tooling/workflow.qnt`・`workflow_ops.qnt`・`workflow_ci.qnt`・`workflow_gate_veil.qnt`、`models/tooling/security_weekly.qnt`、`models/tooling/local_gate.qnt`、`models/tooling/req_trace.qnt`）の不変条件と同じ名前で、各定理の説明の `Quint:` の行が対応する不変条件を指します。`MergePr.lean` の定理は #46 からの名前を保ち、`models/tooling/merge_pr.qnt` の不変条件を各定理の説明の `Quint:` の行で指します。
- `verification/lean/FraktoryVerification/Quint/` は、Quint のモデルから生成した命題と、その証明です。Aeneas の生成物とは別の仕組みで、生成物は `Quint/Generated/` に置きます。翻訳の表と検査は [quint-lean.md](quint-lean.md) にあります。
- `scripts/verify-lean.sh` は、変換から証明の検査までを流すスクリプトです。

## 準備と実行

リポジトリのルートで次を実行します。

```sh
mise trust
mise run verify-lean
```

`heavy-queue` を使う環境では、`mise run verify-lean` や `mise run lean-build` を `heavy-queue run --kind lean -- ...` で包んで実行します（`fraktor-rs` と `fraktory` を合わせて Mac 全体で同時1本、ほかの札とは上限まで並んで走ります。`scripts/verify-lean.sh` 自身も入口で全体1枚の `--kind lean` 札を取ります）。通常の枠の中から入れ子にしません。詳細は [aeneas-guide.md](aeneas-guide.md) の「コマンドの流し方」にあります。

`verify-lean` は Lean のファイルを生成し直してから証明を検査します。Rust のコードを変えたら、生成し直されたファイルもコミットします。用途に合わせて、次の形でも実行できます。

| コマンド | すること |
| --- | --- |
| `mise run verify-lean generate` | Lean のファイルを生成し直すだけ |
| `mise run verify-lean check-generated` | 生成し直し、コミット済みのファイルと違えば失敗する |
| `mise run lean-build` | コミット済みの生成ファイルと証明を検査する（Aeneas と Rust の nightly は使わない） |
| `mise run lean-build --no-cache` | Aeneas の Lean ライブラリもビルド済みのものを使わずにビルドして検査する |

初回は次のものを取得するので時間がかかります。2回目以降は、手元の macOS（Apple Silicon）で十数秒で終わりました。

- Aeneas のリリース（Charon を同梱）と Lean 4.36.0 です。`mise.toml` の `verify-lean` タスクと `lean-build` タスクで固定しています。タスクだけが使う道具として指定しているため、`mise install` や必須の CI では取得しません。
- Charon が使う Rust の nightly ツールチェーン（`nightly-2026-11-25` と `rustc-dev` などのコンポーネント）です。版は `charon toolchain-version` から決まり、スクリプトが `rustup` で入れます。
- mathlib のビルド済みファイルです。`lake exe cache get` で `~/.cache/mathlib` に取得します（約460MB）。`verification/lean/.lake` は展開後に約8GBになります。
- Aeneas の Lean ライブラリのビルド済みファイルです。Aeneas のリリースに含まれるものを `lake build --try-cache` で取得します。

スクリプトは次の順に進み、どこかで失敗すれば0以外で終わります。

1. 実行環境の Lean、`verification/lean/lean-toolchain`、Aeneas が想定する Lean の版が一致することと、`mise.toml` の Aeneas と `lakefile.toml` の Aeneas が同じコミットであることを確かめます。
2. Charon で crate ごとに証明の対象（`domain_start_from`、`tool_decision_start_from`）を LLBC に変換します。生成物は `target/charon` に置き、普段の `target` とは分けます。
3. Aeneas で LLBC を Lean に変換します。`-abort-on-error` を付けているので、変換できない箇所があれば止まります。
4. `lake build --try-cache --wfail` で証明を検査します。証明が通らない場合や、`sorry` が残っている場合は失敗します。

### Rust のツールチェーン

リポジトリの `rust-toolchain.toml` は安定版を指定していますが、Charon は自分の nightly を使います。`cargo build` や `cargo test` は従来どおり安定版で動きます。

### エディターで証明を書く場合

`verification/lean/lean-toolchain` に Lean の版を書いているので、elan を使うエディターの Lean 拡張でも同じ版が選ばれます。先に `mise run verify-lean` を一度実行して、生成されたファイルと依存を用意してから `verification/lean` を開きます。

## 証明している性質

どれも、すべての入力で panic しない（`ok` を返す）ことを含みます。

| 関数 | 性質 | 証明 |
| --- | --- | --- |
| `MaxRetries::total_attempts` | 値は試す回数 + 1 で、1 以上 2^32 以下。u32::MAX でも 4294967296 を返し、桁あふれしない | `MaxRetries.lean` の `total_attempts_spec`、`total_attempts_at_u32_max` |
| `TimeUnit::millis` | 1単位のミリ秒は、証明の側に書いた仕様の表（1、1000、60000、3600000、86400000）と一致する | `Timeout.lean` の `TimeUnit.millis_spec` |
| `TimeUnit::millis_of` | 量×単位のミリ秒が u64 に収まるなら `Ok` でその値、収まらないなら必ず `Err(Overflow)` | `Timeout.lean` の `TimeUnit.millis_of_spec` |
| `TimeUnit::parse_bytes` | 全 5 種の単位（`ms`/`s`/`m`/`h`/`d`）だけを受理し、空入力は `MissingUnit`、表外非空入力は `UnknownUnit` で拒否し、同じ `Ok` 単位を返す 2 入力は等しい（成功パースに対する単射性） | `Timeout.lean` の `TimeUnit.parse_bytes_spec`、`parse_bytes_accepts_known`、`parse_bytes_rejects_empty`、`parse_bytes_rejects_unknown`、`parse_bytes_injective` |
| `TimeUnit::largest_dividing` | どのミリ秒でも panic せず、割り切る単位のうち最大のものを返し、商×単位ミリ秒が元の値と一致する（正のミリ秒なら商も 1 以上） | `Timeout.lean` の `TimeUnit.largest_dividing_spec`、`largest_dividing_exact_quotient` |
| `Timeout::parse_millis_bytes` | どのバイト列でも panic せず、空→`Empty`、非数字開始→`NotDecimal`、単位なし→`MissingUnit`、未知単位→`UnknownUnit` の順で単位エラーを数値エラーより優先して判定し（例: `0x` や桁あふれ数値 + `x` は `UnknownUnit`）、有効な単位を認識した後にのみ桁あふれ→`Overflow`、量 0→`ZeroAmount` で拒否し、正当な入力では `1 ≤ ms` かつ `量 × 単位ミリ秒` を返す | `Timeout.lean` の `Timeout.parse_millis_bytes_spec`、`parse_millis_bytes_ok_positive`、`parse_millis_bytes_accepts_valid`、`parse_millis_bytes_rejects_empty`、`parse_millis_bytes_rejects_non_digit_start`、`parse_millis_bytes_rejects_missing_unit`、`parse_millis_bytes_rejects_zero`、`parse_millis_bytes_rejects_overflow`、`parse_millis_bytes_rejects_unknown_unit` |
| `EdgeWeight` の `Ord::cmp` と `PartialOrd::partial_cmp` | `lt`、`eq`、`gt` は中の i64 の `<`、`=`、`>` と一致する。反射、反対称、推移、全順序。`partial_cmp` は `some (cmp a b)` | `EdgeWeight.lean` の `cmp_spec`、`cmp_refl`、`cmp_antisymm`、`cmp_trans`、`cmp_total`、`partial_cmp_spec` |
| `node_id::check_identifier` | `Ok` を返すことと、バイト列が `[A-Za-z_][A-Za-z0-9_]*`（ASCII）に合うことは同値（`Ok` なら必ず規則を満たし、規則を満たす入力は必ず `Ok`） | `NodeId.lean` の `check_identifier_spec`（補題 `is_identifier_start_spec`、`is_identifier_continue_spec`、`check_identifier_loop_spec`） |
| `NodeId::parse` | `as_bytes` が `b` を返し、`String` の `from` が panic しないなら、`Ok` のとき `b` は規則を満たし、`Err` のとき `b` は規則を満たさない。`check_identifier` のエラーはそのまま返す | `NodeId.lean` の `NodeId.parse_spec`、`NodeId.parse_err` |
| `Shape::handler_type` | 全 9 種の形について panic せず、Attractor §2.8 の対応表および Quint 仕様（`ValueRules.lean`）と一致する。単射・全射（全単射）であり、`Start` は `Mdiamond` だけ、`Exit` は `Msquare` だけに対応する | `Shape.lean` の `handler_type_spec`、`handler_type_eq`、`handler_type_matches_quint`、`handler_type_injective`、`handler_type_surjective`、`handler_type_start_iff`、`handler_type_exit_iff` |
| `attractor::bytes::equal` | どのバイト列でも panic せず、2 つのスライスのバイト列が等しいときだけ `true` を返す | `Bytes.lean` の `equal_spec`（補題 `equal_loop_spec`） |
| `FidelityMode::parse_bytes` と `FidelityMode::as_bytes` | 全 6 種の正規バイト列について panic せず、`parse_bytes (as_bytes m) = Ok m`（ラウンドトリップ）、正規バイト列の受理、空入力の `Empty` 拒否、表外非空入力の `UnlistedName` 拒否、単射性・全射性を満たす | `FidelityMode.lean` の `as_bytes_spec`、`as_bytes_injective`、`parse_bytes_spec`、`parse_bytes_accepts_known`、`parse_bytes_rejects_empty`、`parse_bytes_rejects_unlisted`、`parse_bytes_roundtrip`、`parse_bytes_injective`、`parse_bytes_surjective` |
| `ReasoningEffort::parse_bytes` と `ReasoningEffort::as_bytes` | 全 3 種の正規バイト列について panic せず、`parse_bytes (as_bytes e) = Ok e`（ラウンドトリップ）、正規バイト列の受理、空入力の `Empty` 拒否、表外非空入力の `UnlistedName` 拒否、単射性・全射性を満たす | `ReasoningEffort.lean` の `as_bytes_spec`、`as_bytes_injective`、`parse_bytes_spec`、`parse_bytes_accepts_known`、`parse_bytes_rejects_empty`、`parse_bytes_rejects_unlisted`、`parse_bytes_roundtrip`、`parse_bytes_injective`、`parse_bytes_surjective` |
| `StageStatus::parse_bytes` と `StageStatus::as_bytes` | 全 5 種の正規バイト列について panic せず、`parse_bytes (as_bytes s) = Ok s`（ラウンドトリップ）、正規バイト列の受理、空入力の `Empty` 拒否、表外非空入力の `UnlistedName` 拒否、単射性・全射性を満たす | `StageStatus.lean` の `as_bytes_spec`、`as_bytes_injective`、`parse_bytes_spec`、`parse_bytes_accepts_known`、`parse_bytes_rejects_empty`、`parse_bytes_rejects_unlisted`、`parse_bytes_roundtrip`、`parse_bytes_injective`、`parse_bytes_surjective` |
| `BuiltInHandlerType::parse_bytes`・`BuiltInHandlerType::as_bytes`・`HandlerType::classify_bytes`・`HandlerType::resolve_bytes` | 全 9 種の組み込みハンドラ正規バイト列について panic せず、`parse_bytes (as_bytes h) = Ok h` と `classify_bytes (as_bytes h) = Ok (some h)`（ラウンドトリップ）、組み込み名の受理、表外非空入力の独自振り分け（`Ok none`）、空入力の `Empty` 拒否、単射性・全射性を満たす。また `resolve_bytes` は、`type` が非空なら `shape` によらず `type` 由来（組み込み `some h`／独自 `none`）を優先し、空なら `shape` 由来の組み込みハンドラへフォールバックして Quint 仕様（`resolveNodeHandlerName`）と一致する | `HandlerType.lean` の `BuiltInHandlerType.as_bytes_spec`、`as_bytes_injective`、`parse_bytes_spec`、`parse_bytes_accepts_known`、`parse_bytes_rejects_empty`、`parse_bytes_rejects_unlisted`、`parse_bytes_roundtrip`、`parse_bytes_injective`、`parse_bytes_surjective` および `HandlerType.classify_bytes_spec`、`classify_bytes_accepts_built_in`、`classify_bytes_accepts_custom`、`classify_bytes_rejects_empty`、`classify_bytes_roundtrip_built_in`、`classify_bytes_built_in_injective`、`resolve_bytes_spec`、`resolve_bytes_empty_falls_back_to_shape`、`resolve_bytes_built_in_overrides_shape`、`resolve_bytes_custom_overrides_shape`、`resolve_bytes_none_iff_custom`、`resolve_bytes_empty_matches_quint` |
| `CustomHandlerType::check_bytes` | どのバイト列でも panic せず、非空かつ組み込み 9 種と一致しないバイト列（ASCII 空白先頭の非空バイト列を含む）だけを `Ok ()` で受理し、空入力は `Empty`、組み込み 9 種は重なった `BuiltInName h` で拒否し、`HandlerType::classify_bytes` と排他的に整合する | `CustomHandlerType.lean` の `check_bytes_spec`、`check_bytes_accepts_custom`、`check_bytes_rejects_empty`、`check_bytes_rejects_built_in`、`check_bytes_rejects_built_in_as_bytes`、`check_bytes_iff_custom`、`check_bytes_built_in_injective`、`check_bytes_matches_classify_bytes`、`check_bytes_accepts_ascii_whitespace_leading` |
| `attractor::decimal::is_ascii_digit`・`leading_digit_count`・`decimal_value` | どのバイト列でも panic せず、`is_ascii_digit` は `'0'`〜`'9'`（48〜57）だけで `true`、`leading_digit_count` は先頭連続数字長を返し長さ一致と全桁数字が同値・0 と空列または先頭非数字が同値、`decimal_value` は全桁数字かつ `u64::MAX` 以下なら `some` で 10 進値を返し非数字または桁あふれなら `none`、先頭 `'0'` 正規化と `u64::MAX` / `u64::MAX + 1` 境界を満たす | `Decimal.lean` の `is_ascii_digit_spec`、`leading_digit_count_loop_spec`、`leading_digit_count_spec`、`leading_digit_count_eq_len_iff`、`leading_digit_count_zero_iff`、`leading_digit_count_empty`、`decimal_value_loop_spec`、`decimal_value_spec`、`decimal_value_accepts_in_range`、`decimal_value_rejects_non_digit`、`decimal_value_rejects_overflow`、`decimal_value_is_some_iff`、`decimal_value_empty`、`decimal_value_leading_zero`、`decimal_value_at_u64_max`、`decimal_value_at_u64_max_plus_one` |
| `merge_pr::Reason::outcome` | 理由ごとの結果の語は、証明の側に書いた表（`OutcomeOf`）と一致する | `MergePr.lean` の `Reason.outcome_spec` |
| `merge_pr::CommitId::same` | `true` を返すことと、2つの id の 20 バイトがすべて等しいことは同値 | `MergePr.lean` の `CommitId.same_spec`（補題 `CommitId.same_loop_spec`） |
| `merge_pr::CheckState::of` | bucket が無いか pending があれば終わっていない。そうでなければ、すべて pass なら成功、pass でないものがあれば失敗 | `MergePr.lean` の `CheckState.of_spec`（補題 `CheckState.of_loop_spec`） |
| `merge_pr::decide` | どの入力でも panic しない | `MergePr.lean` の `decide_no_panic` |
| `merge_pr::decide` | SUCCESS か PARTIAL_SUCCESS を返すのは、マージの前の条件（PR が OPEN、番号なしなら手元の HEAD と一致、必須のチェックが両方成功、スレッドが 100 件以下で未解決が 0、再評価が success で作成時刻を読めた、その後のコメントやレビューが 0 件）がすべて通ったときだけ。SUCCESS は、さらに `--dry-run` か、マージを確かめたときだけ | `MergePr.lean` の `decide_success_spec` |
| `merge_pr::decide` | マージ（キューへの投入、`--auto`、通常のマージ）を求めるのは、マージの前の条件がすべて通り、`--dry-run` でないときだけ。固定する HEAD は読んだ PR の HEAD と等しい（Quint の `pinnedHeadIsReadHead`） | `MergePr.lean` の `decide_merge_spec`、`decide_merge_head_spec` |
| `merge_pr::decide` | 未解決のスレッドが1件でもあれば、マージもキューへの投入も求めず、SUCCESS も PARTIAL_SUCCESS も返さない（Quint の `unresolvedThreadNeverMerges`） | `MergePr.lean` の `decide_unresolved_spec` |
| `merge_pr::decide` | マージの前の条件を通り、マージの最後の観測が PR はマージキューにあると言うなら PARTIAL_SUCCESS（Quint の `queuedIsPartialSuccess`、#65） | `MergePr.lean` の `decide_queued_is_partial_success` |
| `merge_pr::decide` | `gh pr merge`（`--auto` か通常のマージ）を求めるのは、base にマージキューが無いと読めたときだけ（Quint の `mergeQueueNeverAutoMerges`、#65） | `MergePr.lean` の `decide_merge_queue_never_auto_merges` |
| `merge_pr::RunWait::after` | 完了を読めば、期限に関係なくその結論で終わる。404 以外の失敗で読めなければ、待たずに RunUnreadable。読み直すのは、404 か終わっていない実行の、期限の前だけ。期限で 404 なら RunUnreadable、終わっていなければ TimedOut（Quint の `completedIsUsed`、`unreadableOnlyAtDeadline`、`readAgainOnlyForNotFoundOrInProgress`、#61） | `MergePr.lean` の `RunWait.after_spec` |
| `merge_pr::RunWait::after` | k 番目（0 から）の読み取りが dispatch から `k * poll` 秒以上の後なら、`timeout / poll + 1` 番目の読み取りでは読み直さず、読み取りは `timeout / poll + 2` 回以内で終わる（Quint の `waitStops`、#61）。前提は、間隔 `poll` が1秒以上の整数であること。xtask は 0 秒や 0.5 秒のような間隔も受け付けるが、そのときの回数の上限はこの定理の外である（その場合も、経過の秒数が期限に達すれば読み直さないことは `RunWait.after_spec` が示す）。時計が進むことは xtask が守り、証明しない | `MergePr.lean` の `RunWait.wait_stops` |
| `merge_pr::RepositorySource::of` | どの入力でも panic しない。空でない入力は `Remote` にならない（`Remote` は空の入力のときだけ）。`GhRepo` を返すとき、`owner` と `name` は入力値の中の空でない範囲であり、許可された文字（`A-Z`、`a-z`、`0-9`、`-`、`_`、`.`）だけからなり、`.` と `..` ではない。`on_github_com` が真なら、先頭に `/` で区切られた有効なホストがあり、そのホストは `github.com` であるか末尾が `.github.com` である（ASCII の大文字小文字を区別しない。空のラベルの `.github.com` も含む、#68） | `MergePr.lean` の `RepositorySource.of_no_panic`、`RepositorySource.of_nonempty_not_remote`、`RepositorySource.of_gh_repo_segments`、`RepositorySource.of_on_github_com_host`（主定理 `RepositorySource.of_spec`、補題 `is_allowed_byte_spec`、`all_allowed_bytes_spec`、`is_valid_spec`、`find_slash_spec`、`holds_ascii_lower_at_spec`、`is_github_com_spec`） |
| `merge_pr::decide` | PR が OPEN で HEAD の確認を通り、必須のチェックのどれかが終わっておらず、失敗したチェックが無ければ RETRY。Fraktory CI Gate が終わっていなければ、Check unresolved comments に関係なく RETRY | `MergePr.lean` の `decide_not_finished_spec`、`decide_ci_gate_not_finished_spec` |
| `merge_pr::decide` | 求めるのは、まだ観測していないものだけ（呼び出し側のループが観測の種類の数の10回以内で止まる。Quint の `observationLoopStops`） | `MergePr.lean` の `decide_observe_spec` |
| `gate::Reason::outcome` | 理由ごとの結果の語は、証明の側に書いた表（`GateOutcomeOf`）と一致する | `Gate.lean` の `Reason.outcome_spec` |
| `gate::decide` | どの入力でも panic しない | `Gate.lean` の `decide_no_panic` |
| `gate::decide` | 対象のファイルが1つも無いゲートは、red なら RETRY、rust 以外のほかのゲートなら SKIPPED で終わり、SUCCESS にならない（Quint の `noTargetIsSkipped`） | `Gate.lean` の `noTargetIsSkipped` |
| `gate::decide` | 検査が1つでも失敗したら、SUCCESS も PARTIAL_SUCCESS も返さない（Quint の `failedCheckNeverSucceeds`） | `Gate.lean` の `failedCheckNeverSucceeds` |
| `gate::decide` | SUCCESS は、ゲートのすべての検査が通ったときだけ返す（Quint の `successNeedsEveryCheck`） | `Gate.lean` の `successNeedsEveryCheck` |
| `gate::decide` | 求めるのは、まだ観測していないものだけ（`cargo xtask gate` のループが止まる） | `Gate.lean` の `decide_observe_spec` |
| `gate::StderrPlan::new` と `written` | どの理由の行の長さとログでも panic せず（`StderrPlan` と `LineSpan` のフィールドは crate の外から書けないので、`written` に渡る計画は必ず `new` が作ったもの）、書く量は 21,840 バイト以下で、その3倍に標準出力の語を足しても 65,536 バイトを超えない（Quint の `stderrWithinLimit`） | `Gate.lean` の `stderrWithinLimit`（補題 `new_spec`、`written_spec`、`tail_start_spec`、`line_end_spec`） |
| `gate::TargetRule::any`、`gate::TranslateDir::find` と `readable`、`gate::failure_points_at_change`、`gate::BaseChoice::of`、`gate::GateKind::target_rule` | どの入力（変更したファイルの一覧、`verify-lean.sh`、ログ、ref の候補の数）でも panic しない | `Gate.lean` の `any_no_panic`、`find_spec`、`readable_no_panic`、`failure_points_no_panic`、`base_choice_no_panic`、`target_rule_spec` |
| `mutate_model::judge`、`mutate_model::Verdict::rejected` | どの入力でも panic せず、違反した不変条件の集合が宣言と一致し、かつ MBT が宣言した action と項目で最初に食い違ったときだけ拒否できたと数える（Quint の `rejectedNeedsSameInvariants`、`rejectedNeedsMbtMismatch`、`matchingMutantIsRejected`） | `MutateModel.lean` の `judge_no_panic`、`rejectedNeedsSameInvariants`、`rejectedNeedsMbtMismatch`、`matchingMutantIsRejected`（補題 `same_counts_spec`、`mbt_verdict_spec`、`judge_spec`、`rejected_spec`、`rejectedBy_spec`） |
| `mutate_model::Expectation::other_item` と自己検査の対照 | どの入力でも panic せず、拒否できた変異の観測で宣言の項目を替える対照1や不変条件を1つ抜く対照2は拒否と判定されない。一方「落ちれば拒否」に退化した判定（`anyFailureRejects`）は対照1でも拒否と数えて自己検査で捕まる（Quint の `controlsAreNotRejected`） | `MutateModel.lean` の `other_item_spec`、`controlsAreNotRejected`、`selfCheckCatchesAnyFailureJudge` |
| `mutate_model::Occurrence::of`、`mutate_model::MismatchAt::read` | どのバイト列でも panic しない | `MutateModel.lean` の `of_no_panic`、`read_no_panic` |
| `mutate_model::changes::decide`、`Reason::runs`、`any_relevant` | どの入力でも panic せず、まだ観測していない項目だけを求め、base が空か `0` だけ・またはコミットでなければ必ず走らせ（`Reason.runs = ok true`）、飛ばす（`Reason.runs = ok false`）のは base が空でも `0` だけでもなくコミットかつ関係するファイルが未変更と観測したときだけ（Quint の `noBaseRuns`、`skipNeedsNoRelevantChange`） | `MutateModel.lean` の `decide_observe_spec`、`noBaseRuns`、`skipNeedsNoRelevantChange`、`any_relevant_no_panic` |
| `workflow::trigger::decide` | 購読していないイベントは、式を見ずに NoRun（Quint の `unsubscribedNeverRuns`）。購読していれば、Evaluated は入口がどれも節の中にあり、どれかの値が真のときだけ、Skipped は入口がどれも節の中にあり、どの値も真でないときだけ（Quint の `evaluatedNeedsTruthyEntry`、`skippedNeedsNoTruthyEntry`、`subscribedValidRuns`） | `Workflow.lean` の `unsubscribedNeverRuns`、`evaluatedNeedsTruthyEntry` |
| `workflow::trigger::evaluate` の節の値 | `!` は子が偽のときだけ真の真偽値、`&&` は左が真なら右の値で偽なら左の値、`\|\|` は左が真なら左の値で偽なら右の値、`==` と `!=` は左右が同じか違うかの真偽値。どの式の並びでも panic しない（Quint の `operatorsKeepTheirMeaning`） | `Workflow.lean` の `notIsBool`、`andKeepsAnOperand`、`orKeepsAnOperand`、`equalIsSame`、`notEqualIsNotSame`、`evaluate_no_panic` |
| `workflow::trigger::Value::truthy`、`same` | 偽は `undefined`、`null`、`false`、`0`、空の文字列だけ。等しいのは同じ形で同じ中身のときだけで、`undefined` は `null` と等しくない（Quint の `undefinedIsNotNull`） | `Workflow.lean` の `truthy_spec`、`same_spec`、`undefinedIsNotNull` |
| `workflow::trigger::subscribed` | 購読するのは、`on:` に名前があり、`types:` と `branches:` が書いていないか、action と base を含むときだけ（Quint の `subscribedNeedsFilters`、`listedWithoutFiltersSubscribes`） | `Workflow.lean` の `subscribedNeedsFilters` |
| `workflow::test_merge`、`workflow::merge_group_head` | どの入力でも panic せず、見出しの親の数え上げ（`parent_count`）が `n` を返すとき、テストマージと認めるのは、base、head、第 1 親が空でなく、`n` が 2 で、checkout の第 1 親鎖が第 1 親で始まって base を含み、main の第 1 親鎖が第 1 親を含むとき、またそのときに限る（親の行の読み方は証明せず、数え上げの結果を仮定に置く）。マージキューの checkout を認めるのは、head が空でなく checkout と同じバイト列のときだけ（Quint の `testMergeNeedsActualBaseThenHead`、`testMergeNeedsEventBaseInFirstParentChain`、`testMergeNeedsActualBaseOnMain`、`matchingTestMergePasses`、`groupHeadNeedsSameCommit`） | `Workflow.lean` の `testMergeNeedsActualBaseOnMain`、`groupHeadNeedsSameCommit` |
| `workflow::pull_request_base` | どの入力でも panic せず、テストマージの第 1 親と比べるのは base の ref がちょうど `main` のときだけで、ほかの ref ではイベントの base と比べる（Quint の `writtenBaseIntoMainIsVerifiedFirstParent`、`verifiedTestMergeWritesItsFirstParent`、`otherBranchWritesEventBase`） | `Workflow.lean` の `pullRequestBaseIntoMainUsesTheTestMerge` |
| `workflow::lean_changes::decide`、`Reason::runs`、`any_relevant`、`BaseSource::of` | どの入力でも panic せず、まだ観測していない項目だけを求め、base が空か `0` だけ・またはコミットでなければ必ず走らせ、飛ばすのは base がコミットで関係するファイルが変わっていないと観測したときだけで、そのときは必ず飛ばす（Quint の `leanNoBaseRuns`、`leanOtherEventsRun`、`leanSkipNeedsNoRelevantChange`、`leanUnchangedSkips`） | `Workflow.lean` の `lean_decide_observe_spec`、`leanNoBaseRuns`、`leanSkipNeedsNoRelevantChange`、`leanUnchangedSkips`、`lean_any_relevant_no_panic`、`of_no_panic` |
| `workflow::veil_changes::decide`、`VeilBaseSource::of`、`any_relevant` | 標本の定数と到達状態の範囲の全状態検査（Veil、Lean カーネル証明とは別系統）を実行するか判定する。`pull_request` と `merge_group` 以外（`push`・`workflow_dispatch` 等）および base 不明時は必ず走らせ（Fail Closed）、飛ばすのは base がコミットで対象ファイルが未変更のときだけ（Quint の `veilNoBaseRuns`、`veilOtherEventsRun`、`veilSkipNeedsNoRelevantChange`、`veilUnchangedSkips`） | `Workflow.lean` の `veilNoBaseRuns`、`veilOtherEventsRun`、`veilSkipNeedsNoRelevantChange`、`veilUnchangedSkips` |
| `workflow::all_succeeded`、`workflow::succeeded` | `Fraktory CI Gate` を通すのは、先頭 6 件（`ci`・`check`・`quint`・`veil`・`aislop`・`lean`）がどれもちょうど `success` で、かつ `qnt-mutants` がちょうど `success` か（`merge_group` に限り）空文字のときだけ。`Check unresolved comments` に success を載せるのは、再評価がちょうど `success` のときだけ（Quint の `gatePassesOnlyWhenAllSucceed`、`statusSuccessOnlyOnSuccess`） | `Workflow.lean` の `gatePassesOnlyWhenAllSucceed`、`statusSuccessOnlyOnSuccess`（補題 `equal_spec`） |
| `workflow::queue_pr_number` | どの ref でも panic せず、番号を返すなら、番号は空でなく ref の中にある（Quint の `queueNumberNeedsQueueRef` の一部） | `Workflow.lean` の `queueNumberNeedsQueueRef` |
| `workflow::trivy::Finding::new`、`Finding::counted` | `status_fail` を立てるのは Status がちょうど `FAIL` のときだけ。数えるのは、脆弱性と秘密の全部と、`status_fail` の立った設定の誤り（Quint の `trivyMisconfigurationNeedsFail`） | `SecurityWeekly.lean` の `new_spec`、`counted_spec`、`trivyMisconfigurationNeedsFail` |
| `workflow::trivy::decide`、`Verdict::passes` | レポートが無いか空なら MissingReport。あれば、数える結果があるときだけ Found、無ければ Clean。失敗にしないのは Clean のときだけ（Quint の `trivyMissingReportFails`、`trivyFoundIffCounted`、`trivyCleanWithoutCounted`） | `SecurityWeekly.lean` の `trivyMissingReportFails`、`trivyFoundIffCounted`、`passes_spec` |
| `workflow::trivy::occurrences` | どの並びでも panic せず（足し算はあふれない）、その ID の数える結果の数を返す。Found は、ある ID の件数が正であることと同じ（Quint の `trivyCountsAreCountedFindings`、`trivyFoundIffTableHasRows`） | `SecurityWeekly.lean` の `trivyCountsAreCountedFindings`、`trivyFoundIffTableHasRows` |
| `workflow::weekly::decide`、`Reason::runs` | schedule でなければ NotScheduled。schedule なら、前回の head を読む前は ObservePrevious、読んだ後は必ず終わり、今の main と同じなら Unchanged、違えば Moved。動かさないのは Unchanged のときだけで、Unchanged は schedule で前回の head と今の main が同じときだけ（Quint の `changesOtherEventsRun`、`changesScheduleAsksPrevious`、`changesSameHeadSkips`、`changesMovedRuns`、`changesSkipNeedsSameHead`） | `SecurityWeekly.lean` の `changesOtherEventsRun`、`changesScheduleAsksPrevious`、`changes_observed_finishes`、`changesSameHeadSkips`、`changesSkipNeedsSameHead`、`runs_spec` |
| `workflow::weekly::checker_ms`、`explored_states`、`explore_ms`、`starts_checker` | どのログでも panic せず、読んだ範囲はログに収まる空でない ASCII の数字の並び（Quint の `veilReadsTheLastNumber` の一部。前後の文字列と、最後の一致であることは MBT と proptest で確かめる） | `SecurityWeekly.lean` の `veilReadsADigitRun`、`checker_ms_spec`、`explored_states_spec`、`explore_ms_spec`、`starts_checker_no_panic` |
| `workflow::weekly::Durations::of` | どの入力でも panic せず、合計は i64 に収まる限り終了 − 開始で、収まらないときだけ `None`。起動の行が無ければ構築と探索は `None`。あれば、3つとも収まるとき構築 + 探索 = 合計（Quint の `veilTotalIsEndMinusStart`、`veilNoMarkerUnknown`、`veilSplitSumsToTotal`） | `SecurityWeekly.lean` の `veilTotalIsEndMinusStart`、`veilNoMarkerUnknown`、`veilSplitSumsToTotal` |
| `workflow::weekly::failed` | 結果がちょうど `failure` か `cancelled` のときだけ `true`（Quint の `reportSelectsFailureAndCancelled`） | `SecurityWeekly.lean` の `reportSelectsFailureAndCancelled` |
| `req_trace::decide::decide_tag_site`、`decide_tag_target`、`decide_requirement_coverage`、`decide_section_coverage`、`decide_section_row_reason_ok`、`is_running_test` および各判定結果ヘルパ（`TagSiteVerdict::is_valid`、`TagTargetVerdict::covers`、`RequirementCoverageVerdict::is_defect`、`SectionHandling::requires_reason`、`SectionCoverageVerdict::is_defect`、`EarsReport::is_valid`） | 未知種別の拒否、`utest` の実行テスト・テストターゲット必須、タグ照合の欠落／版不一致／Needs 不一致の `DraftTarget` 優先、`Draft` 要求の非覆い免除、`Pending`／未出典 `Required` 節の欠陥判定、理由必須検査、条件付き／`ignore` テスト除外が Quint モデルと一致し、各ヘルパメソッドが仕様通り真偽を返す | `ReqTrace.lean` の `unknownArtifactAlwaysRejected`、`utestSiteRequiresRunningAndCompiled`、`tagSiteValidIffAllChecksPass`、`orphanedAndUnwantedTakePrecedenceOverDraft`、`draftTargetNeverCovers`、`tagTargetCoversIffApprovedMatchedNeeded`、`draftRequirementNeverUncovered`、`approvedNeededRequiresCoverage`、`pendingSectionAlwaysDefect`、`requiredSectionNeedsCitation`、`nonRequiredSectionNeedsReason`、`runningTestForbidsSkipAndConditional`、`tag_site_verdict_is_valid_spec`、`tag_target_verdict_covers_spec`、`req_cov_verdict_is_defect_spec`、`section_handling_requires_reason_spec`、`section_coverage_verdict_is_defect_spec`、`ears_report_is_valid_spec` |
| `req_trace` のバイト列パーサ・EARS 検査（`RequirementIdSpan::parse`、`TagSpan::parse`、`ArtifactKind::parse_bytes`／`is_syntax_valid`／`admits_path`、`EarsType::parse_bytes`、`SectionHandling::parse_bytes`、`is_valid_section_id`、`opens_as_ears`、`check_ears_statement`） | どのバイト列でも panic せず、`RequirementIdSpan::parse` は `name_start = 4` かつ入力境界内の非空範囲を返し、`TagSpan::parse` は `artifact`・`name` の両スライスが非空・順序整合・入力境界内であることを保証し、`check_ears_statement` は `ears = none` で書き出し不一致を起こさず句点数 ≠ 1 で `not_one_sentence = true` を返す | `ReqTrace.lean` の `equal_spec`、`matches_at_no_panic`、`ends_with_range_no_panic`、`artifact_kind_parse_bytes_no_panic`、`artifact_kind_is_syntax_valid_no_panic`、`artifact_kind_admits_path_no_panic`、`requirement_status_is_draft_value_no_panic`、`ears_type_parse_bytes_no_panic`、`section_handling_parse_bytes_no_panic`、`is_valid_section_id_no_panic`、`requirement_id_span_parse_range_spec`、`requirement_id_span_parse_spec`、`tag_span_parse_spec`、`opens_as_ears_no_panic`、`check_ears_statement_spec` |
| `quint_lean::decide::decide_definition_mode`、`is_invariant_definition`、`decide_let_binding`、`decide_var_access`、`decide_state_arg`、`decide_action_call`、`decide_tuple_arity`、`is_valid_tuple_item_index`、`decide_record_match`、`decide_itf_invariant` および各判定結果ヘルパ（`TranslationMode::is_action`、`ModeVerdict::is_accepted`、`LetBindingVerdict::is_supported`、`StateArgVerdict::is_allowed`、`ActionCallVerdict::is_allowed`、`TupleSupportVerdict::is_supported`、`RecordMatchVerdict::is_unique`、`ItfInvariantVerdict::emits_check`、`OpcodeCategory::is_supported`） | 共有 `action` 拒否、主モジュール `bool` 型 `val` の不変条件抽出、`action` 外の `nondet` 拒否、`Pure`/`Init` からの状態読み出し禁止、同一モード `action` 呼び出し制約、1 要素タプル非対応、1 始まりタプル添字範囲、構造的レコードの一意解決、ITF 欠損記録の非出力が Quint モデルと双方向（`↔`）に一致し、各ヘルパが仕様どおり真偽を返す | `QuintLean.lean` の `sharedActionRejected`、`invariantOnlyMainBoolVal`、`nondetAllowedOnlyInAction`、`pureAndInitCannotReadState`、`actionCallRequiresMatchingActionMode`、`singletonTupleUnsupported`、`recordUniqueIffSingleMatch`、`itfMissingRecorderNeverEmits`、`decide_var_access_spec`、`is_valid_tuple_item_index_spec`、`translation_mode_is_action_spec`、`mode_verdict_is_accepted_spec`、`let_binding_verdict_is_supported_spec`、`state_arg_verdict_is_allowed_spec`、`action_call_verdict_is_allowed_spec`、`tuple_support_verdict_is_supported_spec`、`record_match_verdict_is_unique_spec`、`itf_invariant_verdict_emits_check_spec`、`opcode_category_is_supported_spec` |
| `quint_lean` のバイト列分類・識別子・予約語・原子項判定（`bytes::equal`、`QualifierKind::parse_bytes`、`OpcodeCategory::classify_bytes`、`is_plain_ascii_ident`、`is_lean_keyword`、`needs_lean_quoting`、`is_generated_name`、`is_atomic_term`） | どのバイト列でも panic せず、`bytes::equal` はバイト列等価性（`↔`）を正確に判定する | `QuintLean.lean` の `equal_spec`、`qualifier_kind_parse_bytes_no_panic`、`opcode_category_classify_bytes_no_panic`、`is_plain_ascii_ident_no_panic`、`is_lean_keyword_no_panic`、`needs_lean_quoting_no_panic`、`is_generated_name_no_panic`、`is_atomic_term_no_panic` |

単位の表と識別子の規則（`IsStart`、`IsContinue`、`IsIdentifier`）、マージの判断の結果の語の表（`OutcomeOf`）とマージの前の条件（`PassesBeforeMerge`）とキューに入ったこと（`QueuedAfterEveryCheck`）、検査ゲートの結果の語の表（`GateOutcomeOf`）と検査の失敗（`CheckFailed`）とすべての検査が通ったこと（`EveryCheckPassed`）は Rust の表や関数を参照せず、証明のファイルに仕様の値として直接書いています。検査ゲートの3つは、`models/tooling/gate.qnt` の `decision`、`checkFailed`、`everyCheckPassed` を写したものです。Rust の側を壊すと証明が落ちるようにするためです。

証明が実装の誤りを捕まえることも確かめています。次のように1か所ずつ壊すと、`mise run verify-lean` はそれぞれの証明の検査で失敗しました（`NodeId` の4行は #18 の PR3、`merge_pr::decide` の行は #46、`gate` の行は #54、`workflow` の行は #83、`workflow::trivy` と `workflow::weekly` の行は #86、それ以外は PR2 で確認）。

| 壊し方 | 落ちた証明 |
| --- | --- |
| `total_attempts` を `u64::from(self.0 + 1)` にする（u32 で足す） | `MaxRetries.lean` の `total_attempts_spec` |
| `TimeUnit::millis` の `Minute` を `6_000` にする | `Timeout.lean` の `TimeUnit.millis_spec` |
| `millis_of` の `checked_mul` を `saturating_mul` にする | `Timeout.lean` の `TimeUnit.millis_of_spec` |
| `EdgeWeight` の `Ord` を、逆向きの手書きの実装に置き換える | `EdgeWeight.lean` の `cmp_spec` ほか |
| `is_identifier_start` の `b'A'..=b'Z'` を `b'B'..=b'Z'` にする | `NodeId.lean` の `is_identifier_start_spec` |
| `is_identifier_continue` に `b'-'` を足す | `NodeId.lean` の `is_identifier_continue_spec` |
| `check_identifier` のループの開始を `index = 2` にする（2文字目を見ない） | `NodeId.lean` の `check_identifier_spec` |
| `check_identifier` の先頭の検査に `is_identifier_continue` を使う | `NodeId.lean` の `is_identifier_start_spec`（`is_identifier_start` が使われなくなり生成されない）と `check_identifier_spec` |
| `merge_pr::decide` から未解決のスレッドの判定（`if threads.unresolved > 0`）を外す（#46） | `MergePr.lean` の `decide_success_spec` と `decide_merge_spec`（`↑threads.unresolved = 0` を示せない） |
| `gate::decide` の rust のゲートで、clippy の失敗を見ない（`Some(Run::Failed)` と `Some(Run::Passed)` の腕を `Some(_) => {}` の1つにまとめる）（#54） | `Gate.lean` の `decide_rust_failed` と `decide_rust_success`（`failedCheckNeverSucceeds` と `successNeedsEveryCheck` の補題） |
| `gate::StderrPlan::new` で、理由の行を `STDERR_LIMIT` を超えるときだけ切る（#54） | `Gate.lean` の `new_spec`（理由の行が 9,799 バイト以下であることを示せない） |
| `mutate_model::Verdict::rejected` の `&&` を `||` に緩める（#73） | `MutateModel.lean` の `rejected_spec`（`false.Matched`、`true.Passed`、`true.Unreadable`、`true.Differs` の 4 ケースで失敗） |
| `workflow::trigger::Value::truthy` で、空の文字列（`Text(0)`）も真にする（#83） | `Workflow.lean` の `truthy_spec`（`Text` の場合で `¬↑a = 0` を示せない） |
| `workflow::all_succeeded` で、Lean の結果を見ない（`succeeded(lean) \|\| succeeded(check)`）（#83） | `Workflow.lean` の `gatePassesOnlyWhenAllSucceed` |
| `workflow::trivy::Finding::counted` で、設定の誤りを Status に関係なく数える（#86） | `SecurityWeekly.lean` の `counted_spec` |
| `workflow::weekly::decide` で、前回の run が無い（空の）ときも Unchanged にする（#86） | `SecurityWeekly.lean` の `changesSameHeadSkips`、`changesSkipNeedsSameHead` |

## 導入方式の比較

| 方式 | 結果 |
| --- | --- |
| Aeneas のリリース（mise の GitHub バックエンド） | 採用しました。Charon と、Charon が要求する Rust の版の情報が同梱されています。取得は GitHub Actions で約10秒でした。macOS（Apple Silicon）と Linux（x86_64、aarch64）向けのリリースがあり、試したのは macOS と Linux x86_64 です。 |
| Nix（Aeneas の flake） | 固定したコミットを手元の macOS（Apple Silicon）でビルドでき、約10分（605秒）かかりました。Aeneas 用のバイナリキャッシュがないため、Charon（Rust）と Aeneas（OCaml）をソースからビルドします。 |
| ソースからのビルド（opam と `make`） | 試していません。OCaml 5 と opam の環境を別に用意する必要があり、リリースと Nix より手間がかかります。 |

mise の GitHub バックエンドは、Linux では同じリリースにある `lean-build-aeneas-*.tar.gz` を誤って選びます。そのため `asset_pattern = "aeneas-*.tar.gz"` を指定しています。

版を上げるときは、`mise.toml` の Aeneas の版と `verification/lean/lakefile.toml` の `rev` を、同じリリースのタグとコミットに揃えます。そのあと `verification/lean` で `lake update` を実行し、Aeneas の `backends/lean/lean-toolchain` に合わせて `lean-toolchain` と `mise.toml` の Lean の版を更新します。これらが揃っていなければ、`scripts/verify-lean.sh` が理由を出して止まります。

## CI

Actions の利用時間（非公開組織の Free プランでは月2000分）に収まるように、検査を2つに分けています。

### 変更提案ごとの検査（`ci.yml` の `Lean proofs`）

`main` への変更提案、マージキュー、`main` への push で毎回動き、`Fraktory CI Gate` の必須の検査に含まれます。ジョブの最初に、比較元（変更提案の base など）からの差分に次のファイルが含まれるかを調べます。含まれなければ、何もせずに成功します。

- `crates/fraktory-domain/src/`、`crates/fraktory-domain/Cargo.toml`、`crates/fraktory-tool-decision/src/`、`crates/fraktory-tool-decision/Cargo.toml`（検証対象の crate。`tests/` は変換に関わらない）
- `verification/lean/`（証明、`lean-toolchain`、`lakefile.toml`、`lake-manifest.json`）
- `mise.toml`（Charon、Aeneas、Lean の版）
- `scripts/verify-lean.sh`、`.github/workflows/ci.yml`、`.github/workflows/main-pr-ci.yml`
- `models/`、`crates/quint-lean/`、`xtask/`、`.github/actions/quint-evaluator/`（Quint から Lean への翻訳。[quint-lean.md](quint-lean.md)）

変更の判定はトリガーの `paths` ではなくジョブの中で行います。トリガーで絞ると、スキップされたジョブが必須の検査を満たしたことになるためです。

含まれていれば、Quint と Aeneas から生成し直したファイルがコミット済みのものと一致するかを確かめてから、証明を検査し、最後に Quint の実行記録で翻訳を照合します（[quint-lean.md](quint-lean.md)）。時間を縮めるために次をキャッシュします。

| キャッシュ | キー | 内容 |
| --- | --- | --- |
| `verification/lean/.lake/packages`（mathlib 自身のビルド済みファイルを除く） | `lake-manifest.json` | 依存のソースと、Aeneas などの Lean ライブラリのビルド結果。依存の版が変わるまで使い回す |
| `~/.cache/mathlib` | `lake-manifest.json` | mathlib のビルド済みファイルのアーカイブ。`lake exe cache get` で展開する。展開後の約6GBを保存するより、復元が速い |
| `verification/lean/.lake/build` | `lake-manifest.json` とコミット（前方一致で直前のものを復元） | 証明のビルド結果。変わったモジュールとそれに依存するモジュールだけを Lake が再ビルドする |
| Charon が使う Rust の nightly | `mise.toml` | 道具。Aeneas と Lean は mise が毎回取得する（キャッシュから復元しても速くならなかった） |

`.lake` は展開後に約8GBになり、標準のランナーの空き（約14GB）では足りません。使わない Android SDK と .NET を消して空きを作ります。消すのに約1分かかるので、場所をとらない生成と差分検査を先に済ませ、その間に進めます。

`actions/cache` の `!` で始まる除外パターンでは mathlib の展開済みのファイルを除けなかったため、依存のキャッシュは `actions/cache/restore` と `actions/cache/save` に分け、保存の直前に展開済みのファイルを消しています。

### 週1回の検査（`verification-weekly.yml`）

毎週日曜の 17:41（UTC）に動きます。前回の schedule の実行から `main` が進んでいなければ何もしません。手動（workflow_dispatch）でも実行でき、そのときは必須の CI もあわせて動かします。

- `models/attractor/value_rules.qnt`（参照先の `models/attractor/types.qnt` を含む）の `valueRulesInvariant` を、Veil のコンパイル済みモデル検査器（`--backend veil`、`#model_check compiled`、Lean `v4.35.0`・mathlib なし）で到達する状態の範囲を残らずたどって検査する（非必須ジョブ）。信頼の前提は Quint のパーサと型検査、Veil の取り込み、Veil のモデル検査器の実装、Lean のコンパイラと実行時であり、Lean のカーネルが検査した証明ではない。Actions のキャッシュは保持7日・上限10GBのため、週1回の schedule では空のキャッシュから組み立てるのが通常の経路になる。
- 種をランダムにしたモデルベーステスト（200本の操作列）を実行し、使った種をログに出す。種は `QUINT_SEED` で固定して再現できる。
- キャッシュを使わずに、Lean のファイルを生成し直して比べ、Aeneas の Lean ライブラリもソースからビルドして証明を検査する。

schedule の実行が失敗したときは、issue を立てます。この job だけに `issues: write` の権限を与えています。

## 適用範囲の制約

固定した版で実際に試して分かったことは次のとおりです。

- イテレーターの連鎖（`xs.iter().copied().sum()`）は、Aeneas の内部エラーで変換が止まります。
- `&dyn Fn` の呼び出しは変換できず、その関数は中身のない宣言（axiom）になります。
- `Option` に対する `?` は変換できますが、標準ライブラリの `Try` の実装が axiom として残ります。その関数について証明するには、Lean 側で `Try` のモデルを用意する必要があります。
- `#[derive(Debug)]` は変換できます（`fmt` の呼び出しは Aeneas のモデルを使います）。
- `fraktory-domain` の crate 全体を変換すると、Aeneas の変換は通りますが、生成物が Lean でビルドできません。`Iterator::find`（各型の `parse` が使う）の field が解決できず、`NonZeroU64` の `ZeroablePrimitive` が未定義になり、`Timeout` の関数に universe level の未解決の変数が残ります。そのため Charon の `--start-from` で証明の対象に絞っています。
- `--start-from` の trait の impl は、パスの先頭に置く必要があり、trait の型引数（`PartialOrd<EdgeWeight>`）は指定できません。`Ord` の impl を起点にすると、上位の trait の `PartialOrd` も辿られます。
- `NonZeroU64::new` と `NonZeroU64::get`、`str::as_bytes`、`u8::is_ascii_digit`、`i64::checked_sub_unsigned`、`String` の `From<&str>` は axiom になります。axiom を含む生成物には、Aeneas が `noncomputable section` を付けます。
- `&str` を `chars()` で1文字ずつ見る書き方は変換できますが、`str::chars`、`char::is_ascii_alphabetic`、`char::is_ascii_alphanumeric` が axiom になり、規則について証明できません（#18 の PR3 の設計の工程で試行）。`NodeId` の検査は、バイト列を添字の `while` で見て、範囲のパターンの `matches!`（`b'A'..=b'Z' | ...`）で判定します。範囲のパターンは `if` の連鎖と `match` に変換され、axiom になりません。
- 配列の `==`（`[u8; 20]` の比較）は標準ライブラリの trait の実装を呼ぶので使わず、添字の `while` で1バイトずつ比べます（`CommitId::same`）。固定長の配列の添字は `Array.index_usize` になり、axiom になりません。
- `if !cond { match … }` の後に続く処理は、Aeneas が `if` の両方の枝に複製します（`decide` の、番号を渡したときと渡さないときの枝）。生成物は長くなりますが、証明は場合分けの数が増えるだけです。
- `match` の分岐ごとに別の借用（スライスの切れ端）を返して合流させる書き方は、`Could not match the contexts` で変換が止まります。分岐では長さなどの値だけを決め、切り分けは1か所で行います。
- スライスの定数（`const RS: &[u8] = b".rs";`）を、ループを持つ関数の中で読むと、Aeneas が `Joining region abstractions containing shared loans whose shared value contains borrows is not supported yet` か、`InterpBorrows.ml` の `Unreachable` で止まります（#54）。定数はループを持たない小さな関数の中だけで読み、ループのある関数はその関数を呼びます（`gate::target_rule` の `production_rust`、`gate::translate_dir` の `dir_start`）。
- 関数の引数の名前が crate の最上位のモジュールの名前と同じ（`gate` モジュールの関数の引数 `gate`）だと、生成物の `match` で `gate.gate_kind.GateKind.Red` が引数のフィールドの参照と解釈され、Lean でビルドできません（#54）。引数の名前を変えます（`decide` の `kind`）。
- derive した `Ord`（i64 の newtype）の `cmp` は、Aeneas のライブラリの `core.cmp.impls.OrdI64.cmp`（`compare x.val y.val`）を呼ぶ定義になり、そのまま証明できます。`u64::from(u32)` は `FromU64U32.from` になり、値の補題 `from_val_eq` があります。

Aeneas の lakefile は、環境変数 `CI` があると `AeneasMeta` を共有ライブラリにしません。Aeneas のリリースのビルド済みファイルは `CI` なしで作られているため、`CI` があると各モジュールの trace の入力（`import dynlibs`）が食い違い、Lake が Aeneas の Lean ライブラリをソースからビルドし直します（GitHub Actions で約6分）。そのため `scripts/verify-lean.sh` は `CI` を外して Lake を実行します。

Aeneas の README は、次を現時点の制約として挙げています。

- `unsafe` なコードと並行処理は扱えません。
- 入れ子のループの内側からの `return` と、外側のループへの `break` や `continue` は扱えません。
- ジェネリックな型を可変参照で具体化すること（`fn id<T>(x: T) -> T` を `&mut` で呼ぶなど）は扱えません。

標準ライブラリや外部の crate の関数のうち、Aeneas がモデルを持たないものは axiom になります。証明がそれらに依存する場合は、Lean 側でモデルを書く必要があります。

## 「検査」と「証明」の書き分けと `Lean 対象外` の規則

- **検査（モデル検査・MBT・PBT）**: `quint verify --backend veil` の `#model_check compiled` は有限モデルの全到達状態をたどる網羅検査であり、Lean カーネルによる証明ではありません。Apalache（`--max-steps` / `--inductive-invariant`）も SMT ソルバを信頼する検査です。
- **証明（Lean カーネル証明）**: Charon＋Aeneas＋`lake build --wfail` による Rust 実装の証明、`crates/quint-lean`＋`#check_quint_proofs` による Quint 仕様の証明、および Veil `--proofs`（`--trust-smt` なし）が Lean 4 カーネルの検査した証明です。
- **`Lean 対象外` の厳格 4 類と allowlist**: PR 本文・コミットで自己申告できるのは `concurrency-async`・`ffi-unsafe-io`・`ci-docs-non-decider`・`thin-delegation-only` の 4 類のみ（書式: `Lean 対象外: <分類> | \`<file:line>\` | <理由> | 代替検証: \`<パス>\``）です。ローカル実行時はコミットメッセージのほか `PR_BODY_FILE=<ファイル>` または `cargo xtask formal-evidence --pr-body-file <ファイル>` で PR 本文を渡せます。`aeneas-unsupported` の自己申告は拒否し、真のツールチェーン制約が出た場合のみ [lean-allowlist.tsv](lean-allowlist.tsv) で追跡 issue と代替検証を明示して管理します（`#112` の全段完了により、現在の [lean-allowlist.tsv](lean-allowlist.tsv) のデータ行は 0 件です）。
