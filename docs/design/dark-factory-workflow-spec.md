# fraktory ダークファクトリ ワークフロー仕様書

- 版: 0.3（Draft）
- 対象システム: `fraktory`（Attractor ワークフローグラフ ＋ `fraktor-rs` アクターモデル基盤）
- 運用モデル: **HOTL（Human-on-the-Loop）**
- ドメイン設計の正本基盤: **Lean 4 述語論理で定理証明済みのオントロジー＆ナレッジグラフ**

---

## 1. 目的と基本哲学（HOTL ダークファクトリ）

本仕様は、人間の途中介入なしで要件の構造化から実装・形式検証・結合までを完走する、無人ソフトウェア工場（ダークファクトリ）のワークフローを定義する。フェーズ分割（構想後の Inception から Construction への展開と Unit 単位の依存 DAG）は AI-DLC v2 を参考にしつつ、対話前提の承認工程を排して完全無人実行向けに再設計したものである。

### 1.1 HOTL スプリントサイクル

人間が各ステージの合間に承認を与える HITL（Human-in-the-Loop）は採らない。スクラムのスプリントと同様の **HOTL サイクル** で運用する。

1. **スプリント先頭（Intent Handoff）**: 顧客・PO がスプリント目標（ゴール・背景・制約・受け入れ条件の種）を投入する。
2. **完全無人実行（Autonomous Run）**: 工場は Inception → Construction → Integration → Review Package 生成まで、人間を待たずに完走する。
3. **スプリントレビュー（Review & Steer）**: 人間は Review Package（要求・ドメインモデル要約・形式検証の証拠・差分・実行結果）を確認し、意図とずれていれば修正指示を **次スプリントの先頭入力** として投入する（OODA ループによる軌道修正）。

### 1.2 無人運用に向けた 4 つの設計原則

| 観点 | 採用する設計原則 |
|---|---|
| 品質ゲート | 人間の対話承認を置かず、形式検証・トレーサビリティ・独立レビューによる機械ゲートで判定する |
| ステージ間データ | 散文 Markdown を正本にせず、機械可読な正本（Lean オントロジー・OFT 付き EARS・Gherkin・`.qnt`・型付き DAG）と閲覧用 Markdown を分離する |
| 既存コード把握（RE） | タスクごとの全量再生成を避け、コミット SHA に紐づく増分スナップショット（静的抽出優先＋LLM 補足）として共有する |
| ビルド・テスト | 末尾一括テストを採らず、Unit 内の短い 3 段検証ループ（Fail First）と最終結合検証の二段構成にする |

---

## 2. 知識基盤・成果物派生・形式検証の背骨

無人実行で AI の解釈がブレない根幹として、**「静的真実（Lean 証明済みオントロジー＆ナレッジグラフ）」×「動的真実（Quint）」×「実装真実（Rust → Charon/Aeneas → Lean ＋ MBT/PBT）」** の 3 層合流モデルを採る。

- **静的真実（TBox / オントロジー）**: ドメインの概念・語彙・関係・排他制約・境界ルールを Lean 4 の型と述語論理で定義し、無矛盾性・包摂・境界不変条件を事前に定理証明した知識基盤。ダークファクトリへの入力として与える。
- **観測実体（ABox / ナレッジグラフ）**: 既存リポジトリのモジュール・型・API・要求・実装をコミット SHA 単位で静的抽出し、オントロジーの概念へ紐付けたグラフ。
- **動的真実（Quint）**: オントロジー上の概念と関係を使って状態遷移・時相性質・Unit 間プロトコルを記述し、`Z3 / TLC / Lean` で検証する。
- **実装の合流**: Rust 実装（`Charon → Aeneas → Lean`）に対し、**オントロジー由来の Lean 述語** と **Quint 由来の遷移定理** の両方を Lean 4 で証明して合流させる。

```mermaid
flowchart TD
    ONT["基盤: Lean証明済みオントロジー (TBox: 概念・述語・公理・無矛盾性定理)"] --> KG["ナレッジグラフ (ABox: 既存コード・要求・契約の実体グラフ)"]
    S["スプリント入力 (Intent / Goal)"] --> REQ["I-2 EARS / Gherkin (OFT＋オントロジー語彙タグ)"]
    KG --> REQ
    REQ --> DM["I-3 / C-1 ドメインモデル＆契約定義 (オントロジー部分グラフへ射影)"]
    ONT --> DM
    DM --> DP["脇レーン1: Domain Primitives (Rustコンストラクタ <-> オントロジーLean述語)"]
    DM --> PBT["脇レーン2: PBT (構文・境界値)"]
    DM --> QNT["I-4 / C-1 Quint仕様 (.qnt: 状態遷移・不変条件・時相性質)"]
    QNT --> QV{"Quint検証ゲート (Z3 / TLC / Lean / mutate-model)"}
    QV -- "反例・モデル不備" --> DM
    QV -- "通過・Lock" --> MBT["MBTトレース生成"]
    QV -- "通過・Lock" --> THM["Lean定理の文 (遷移・不変条件の証明責務)"]
    DP --> RUST["C-3 Rust実装 (Tier Aコア / Tier Bシェル)"]
    RUST --> CHARON["Charon (LLBC) -> Aeneas (Leanモデル)"]
    CHARON --> PROOF["C-3 Lean定理証明で合流 (オントロジー述語 ＋ Quint遷移定理)"]
    THM --> PROOF
    ONT --> PROOF
    MBT --> RUNMBT["C-3 MBTドライバ実行 (実装の振る舞い一致)"]
    RUST --> RUNMBT
    PBT --> RUNMBT
```

### 2.1 検証根拠の厳密な区分（Verifier メタデータ）

すべての自動判定と Review Package には、検証結果の強さを混同しないよう次の区分を明記する。

- **有限範囲のモデル検査**: `TLC`・有界探索・有限定数下の全状態検査（対象 `.qnt` パス・コミット SHA・定数範囲・不変条件名を記録）。
- **SMT ソルバー信頼の検証／証明**: `Z3`（Apalache 等）を用いた帰納不変条件・有界検査（ソルバーへの信頼前提を明記）。
- **Lean カーネル確認済みの証明**: Lean 4 カーネルが検証し、禁止公理・`sorry` 監査を通過した証明（オントロジー述語および `Rust → Charon/Aeneas → Lean` の合流証明を含む）。
- **動的・統計的検査**: `MBT`（Quint トレース再生）、`PBT`、単体・結合テスト、ミューテーション検査（`mutate-model`）。

---

## 3. ステージ仕様（Inception / Construction）

### 3.1 Inception（意図の構造化・契約固定・実行グラフ生成）

| ステージ | 実行条件 | 正本成果物（機械可読） | 機械通過ゲート（Exit Gate） |
|---|---|---|---|
| **I-1 増分リポジトリ＆知識同期** | Brownfield 常時（SHA 差分のみ） | Lean 証明済みオントロジー（TBox、Read-Only）＋ コミット SHA 紐付きナレッジグラフ（ABox、後述 3.2）＋ 既存規約インデックス | オントロジー Lean ビルド緑・禁止公理 0、静的抽出 0 エラー、対象 SHA 一致。新規発見ルールは advisory 止まり（無人昇格禁止） |
| **I-2 要求構造化** | 常時（利用者ストーリー／ペルソナは UI・利用者向け案件のみ条件付き） | OFT タグ＋オントロジー概念 ID 付き日本語 EARS、Gherkin `.feature` | EARS 構文検査通過、Gherkin 構文妥当、参照語彙がオントロジーに存在、OFT 要求 ID 一意・欠損 0 |
| **I-3 ドメインモデル＆契約定義** | 常時（画面モックは UI 案件のみ条件付き） | 該当スプリントの部分オントロジー射影、Domain Primitive 定義（オントロジー Lean 述語へ紐付け）、Unit 間契約、ADR（必要時のみオントロジー拡張案を分離出力） | オントロジー述語・制約との無矛盾性（Lean 検査）、3 層境界違反 0、EARS からの OFT 網羅 |
| **I-4 境界仕様の形式検証** | 常時 | システム／契約レベルの `.qnt` | `Z3 / TLC`（必要に応じ `Lean`）通過、`mutate-model` で空虚仕様を棄却、**ここで契約と `.qnt` をハッシュ固定（Lock）** |
| **I-5 Unit DAG コンパイル** | 常時 | 型付き Unit DAG（Attractor 実行グラフ）、各 Unit の検証ティア（Tier A/B/C）、予算・リトライ上限 | DAG 無閉路（acyclic）、全要求の Unit 割当 100%、依存先契約の存在確認 |

### 3.2 既存リポジトリ解析（RE 成果物）の無人生成分担

タスクごとに全量再生成せず、`main` のコミット SHA ごとに増分更新する。事実系は決定論的ツールで抽出し、LLM は構造解釈だけに限定する。

| # | 成果物 | 無人生成方式 | 備考 |
|---|---|---|---|
| 1 | `business-overview` | LLM 増分要約 | 変更モジュール関連のみ更新 |
| 2 | `architecture`（Interaction 図含む） | 静的依存グラフ ＋ LLM 補足 | 呼び出し関係は AST / Cargo から抽出 |
| 3 | `code-structure` | **静的抽出（100%）** | ファイル分類・モジュール木・クレート境界 |
| 4 | `api-documentation` | **静的抽出（100%）** | 公開型・trait・CLI・メッセージ契約 |
| 5 | `component-inventory` | 静的抽出 ＋ 責務要約 | クレート・アクター一覧と依存 |
| 6 | `technology-stack` | **静的抽出（100%）** | `Cargo.toml` / `mise.toml` / toolchain から生成 |
| 7 | `dependencies` | **静的抽出（100%）** | `cargo metadata` による内外依存グラフ |
| 8 | `code-quality-assessment` | **静的抽出（100%）** | テスト結果・`aislop`・`syn-check`・OFT・Lean 監査指標 |
| 9 | `reverse-engineering-timestamp` | **機械メタデータ化** | 対象 commit SHA・抽出日時・スコープをキャッシュキー化 |

### 3.3 Construction（Unit 並列実行・3 段検証漏斗・結合）

I-5 で生成された Unit DAG に従い、依存関係が満たされた Unit から並列に起動する。

| ステージ | 実行単位・条件 | 正本成果物 | 機械通過ゲート（Exit Gate） |
|---|---|---|---|
| **C-1 Unit 詳細ドメイン＆形式仕様** | Unit ごと（Tier A/B、最大リトライ回数・時間予算付き。Tier C は C-1 をスキップし C-3 へ直行） | Unit 内部ドメインモデル詳細、Unit `.qnt`、Lean 定理の文、MBT 計画 | 上位契約（I-4 Lock 済み）との整合、Unit `.qnt` 検証＋`mutate-model` 通過、OFT 対応確認（予算超過または解決不能時は `UnitBlocked` へ遷移） |
| **C-2 機械検証可能 NFR / Infra 制約** | 条件付き（該当 Unit のみ） | 測定可能な制約定義（`no_std`・性能/時間上限・セキュリティ制約・IaC） | 検証手段（ベンチ・リンタ・静的検査）が紐付いていない散文 NFR は却下 |
| **C-3 実装 ↔ 検証ループ** | Unit ごと常時（最大リトライ回数・時間予算付き） | Rust 実装、Domain Primitive、PBT、MBT ドライバ、Lean 証明（検証ティア別の該当成果物） | 下記 3.4 の検証ティア別適用範囲に従う 3 段漏斗通過 ＋ 書き手と別文脈の独立レビュー（ブロッカー 0） |
| **C-4 全体結合＆回帰検証** | 全完了 Unit 統合時に 1 回 | 統合ビルド・全結合 MBT・全体 OFT・全体 Lean 監査結果 | 全完了 Unit 結合後の全検査緑（Merge Queue 相当） |
| **C-5 CI パイプライン変更** | 条件付き（権限分離） | CI 設定差分（別 PR / 別ゲート） | `actionlint`・既存ゲート弱体化禁止検査・段階測定窓ポリシー適合 |

### 3.4 C-3 内の 3 段検証漏斗（Fail First）

重い形式検証を毎回先頭に置かず、速く落ちる検査から順に回す。各段の適用範囲は第 4 章「リスク 2」の検証ティア（Tier A/B/C）に従う。

1. **Fast 段（数秒）**: `cargo check` / `clippy` / `syn-check` / `aislop` / 単体テスト・PBT / `quint run`（シミュレーション） / Tier C 静的・ポリシー検査（`actionlint`・OFT 等）
2. **Mid 段（数十秒〜数分）**: `Quint + MBT`（トレース再生） / `Z3`（Apalache） / `TLC`（明示状態・時相性質）
3. **Heavy 段（資源調停下）**: `mutate-model` / `Rust → Charon → Aeneas → Lean` 定理証明 / 禁止公理・`sorry` 監査 / 独立レビューアクター

検証ティア別の通過要件は次のとおりとする。

- **Tier A**: Fast / Mid / Heavy の全段（`Rust → Charon → Aeneas → Lean` 定理証明・禁止公理/`sorry` 監査を含む）＋ 独立レビュー通過。
- **Tier B**: `Rust → Charon → Aeneas → Lean` を除く該当段（Fast 段・プロトコル `Quint` / 結合 `MBT` / PBT 等）＋ 独立レビュー通過。
- **Tier C**: Tier C 対象の静的・ポリシー検査（`actionlint`・`syn-check`・OFT 等）＋ 独立レビュー通過。

---

## 4. 無人運用で生じる 3 つの構造的リスクへの対策

### リスク 1: 意図のズレ と Spec Gaming（仕様の緩め逃げ）

意図のズレと Spec Gaming は性質が異なるため、対策を分離する。

- **意図のズレ（HOTL で受容し次スプリントで修正）**:
  - スプリント途中で人間に質問して止めない。曖昧さが残る場合は「最も保守的かつ可逆な解釈」を明示的に記録して完走し、Review Package の「前提・仮定一覧」に並べる。
  - 意図と異なる場合は、スプリントレビューで人間が差し戻し条件を与え、次スプリントの増分変更として軌道修正する。
- **Spec Gaming およびオントロジー逸脱（スプリント内で機械的に封じる）**:
  1. **Immutable Ontology & Contract Lock（権限分離）**: 投入された Lean 証明済みオントロジー（TBox）および I-4（・C-1）でハッシュ固定した EARS・Gherkin・契約・`.qnt` 不変条件・Lean 定理の文は、C-3 実装アクターから読み取り専用とする。実装側がテストや証明を通すために仕様や公理を弱める改変を構造的に禁止する。
  2. **参照だけでなく型・証明で閉じる**: AI にオントロジーをプロンプト参照させるだけに留めず、I-2/I-3 では概念 ID の機械照合、C-3 では `Rust → Charon/Aeneas → Lean` のモデルに対してオントロジーの Lean 述語そのものを証明対象に組み込むことで、読み飛ばしや語彙ドリフトを機械的に排除する。
  3. **空虚仕様の排除**: `mutate-model`（変異を確実に落とす負の対照）と OFT トレーサビリティ 100% を I-4 / C-1 の必須通過条件とする。
  4. **オントロジー拡張と正規の逆流経路**: 既存オントロジーにない新概念・新公理が必要な場合は、スプリント中に既存公理を直接変更せず、保守的拡張（既存定理を壊さない Lean 差分＋無矛盾性証明）を別枠の「オントロジー拡張提案」として扱い、Review Package に含めて HOTL レビューで正本へ昇格する。実装中に既存契約・オントロジーとの矛盾が判明した場合は、C-3 から書き換えず、予算内であれば Attractor のエスカレーション遷移で I-3/I-4 へ差し戻し、新たな I-4 Lock の取得後に影響を受ける契約と依存 Unit を再検証・再実行する（予算超過または解決不能な場合は反例付きで `UnitBlocked` へ遷移し `Escalated` 報告する）。

### リスク 2: Aeneas 対象層と非対象層の混在

I-3 / I-5 でアーキテクチャの 3 層境界（Aeneas 対象コア / 薄い I/O・アクター配線シェル / CI・設定）を強制し、各 Unit に検証ティアを明示付与する。

| 検証ティア | 対象コード | 必須の機械検証 |
|---|---|---|
| **Tier A（ドメイン・判断コア）** | 所有権で閉じた Rust（`no_std`・I/O なし・`unsafe` なし） | `Quint (Z3/TLC/Lean)` ＋ `mutate-model` ＋ `MBT` ＋ `Rust → Charon/Aeneas → Lean` ＋ Domain Primitive / PBT |
| **Tier B（I/O・アクター配線・アダプタ）** | ファイル・Git・ネットワーク・アクター実行配線 | `Quint`（プロトコル）＋ `MBT`（結合ドライバ）＋ PBT ＋ 決定論的モック（Aeneas 非対象を設計上明示） |
| **Tier C（CI・ツール・設定）** | Workflow・設定・ドキュメント | `actionlint`・`syn-check`・OFT・ポリシー検査 |

### リスク 3: 計算資源の枯渇と無限ループ

- **サーキットブレーカー**: 各 Unit（C-1 および C-3）に「Fast/Mid/Heavy の最大反復回数」「単一 Unit 時間上限」「総コスト上限」を設定する。
- **部分完走（Partial Completion）**: ある Unit が C-1 または C-3 で上限到達・解決不能なエスカレーションにより `UnitBlocked` になっても、工場全体を即座に廃棄せず、その Unit と下流依存だけを隔離し、独立した他 Unit は完走させて C-4・Review Package まで届ける。未着手の待機状態（`UnitPending`）にある下流依存 Unit は、上流 Unit が `UnitBlocked` になった時点で直接 `UnitBlocked`（理由: 上流依存ブロック）へ遷移して終端する。未達 Unit の反例・失敗ログは次スプリントの軌道修正入力として構造化保存する。
- **重い検証の直列調停**: Lean / Apalache / TLC / Charon-Aeneas の実行は `VerifierActor` 経由の資源キュー（`heavy-queue` 相当）で同時実行数を制限し、ホスト破綻を防ぐ。

---

## 5. Attractor グラフと fraktor-rs アクター構成

### 5.1 ワークフロー状態遷移（Attractor）

```mermaid
stateDiagram-v2
    [*] --> I1_RepoSync: スプリント入力投入
    I1_RepoSync --> I2_Requirements
    I2_Requirements --> I3_DomainContract
    I3_DomainContract --> I4_FormalSpecVerify
    I4_FormalSpecVerify --> I3_DomainContract: 反例・仕様不備 (上限内)
    I4_FormalSpecVerify --> ReviewPackage: 仕様矛盾で上限超過 (Fail Closed)
    I4_FormalSpecVerify --> I5_CompileUnitDAG: 契約・.qnt Lock
    I5_CompileUnitDAG --> Construction: Unit DAG展開

    state Construction {
        [*] --> UnitPending: DAG登録
        UnitPending --> C1_UnitSpec: 依存Unit完了 (Tier A/B)
        UnitPending --> C3_ImplVerifyLoop: 依存Unit完了 (Tier C / C-1スキップ)
        UnitPending --> UnitBlocked: 上流依存ブロック
        C1_UnitSpec --> C3_ImplVerifyLoop: Tier A/Bゲート確定
        C1_UnitSpec --> UnitBlocked: モデル検証の予算超過 or 解決不能エスカレーション
        C3_ImplVerifyLoop --> C3_ImplVerifyLoop: 該当ティア検証失敗 (予算内)
        C3_ImplVerifyLoop --> UnitDone: 該当ティア検証＋独立レビュー通過
        C3_ImplVerifyLoop --> UnitBlocked: 予算超過 or 解決不能エスカレーション
    }

    Construction --> I3_DomainContract: 契約矛盾エスカレーション (予算内 / 新I-4 Lock後に対象契約と依存Unitを再検証・再実行)
    Construction --> C4_Integration: 全Unit終端 (UnitDone/UnitBlocked確定)
    C4_Integration --> ReviewPackage: 結合検証完了
    ReviewPackage --> [*]: 人間レビュー (次スプリント入力へ)
```

### 5.2 アクター責務と監督構造（fraktor-rs）

| アクター | 責務 | 監督戦略・隔離 |
|---|---|---|
| `SprintSupervisor` | 1 スプリントのライフサイクル管理、予算監視、契約ロック保持、最終 Review Package 集約 | 子アクターの異常終了を検知し、契約破綻時は関連 Unit のみ停止・隔離 |
| `OntologyKnowledgeActor` | Lean 証明済みオントロジー（TBox）の保持、I-1（ABox 増分 RE・既存規約キャッシュ）のコミット SHA 同期、各 Unit 向け関連部分グラフの抽出配信 | 複数スプリント・Unit から読み取り専用で共有。コンテキスト肥大を防ぐため対象 Unit に関係する部分グラフと Lean 述語のみを供給 |
| `InceptionActor` | I-2〜I-5 を担当し、Lock 済み契約と型付き Unit DAG を生成 | I-4 通過後に成果物を不変スナップショットとして `SprintSupervisor` へ渡す |
| `UnitActor`（Unit ごとに動的起動） | 独立ワークツリー上で C-1〜C-3 を実行 | `OneForOne` 監督。Lock 済み契約・オントロジーへの書き込み権限を持たない |
| `VerifierActor` | Fast/Mid/Heavy 検証、形式検証キュー調停、独立レビュー実行 | 実装アクターと別プロセス／別文脈。判定結果に検証区分メタデータを付与 |
| `ReviewPackageActor` | 完了 Unit・未達 Unit・検証根拠・仮定一覧を人間向けパッケージへ整形 | スプリント末尾で必ず成果物を出力（異常終了時も診断パッケージを生成） |

---

## 6. スプリントレビュー（Review Package）と軌道修正プロトコル

HOTL の成否は「人間が全コードを読まずに 5〜15 分で軌道修正を判断できるか」に掛かっている。スプリント終了時、`ReviewPackageActor` は必ず次の 6 点をまとめたパッケージを出力する。

1. **達成サマリ**: 完了 Unit / 未達（Blocked）Unit の一覧、変更 PR 群と統合状態。
2. **要求と仮定の対応表**: EARS / Gherkin の各項目と、工場が自動採用した解釈・仮定（人間の意図と照合する最重要箇所）。
3. **ドメインモデル＆不変条件一覧**: 参照したオントロジー概念・述語、新設されたオントロジー拡張案（ある場合）、境界契約、`.qnt` で検証した不変条件の自然言語要約。
4. **形式検証の根拠台帳**: 有限検査（TLC 等）・SMT（Z3）・Lean カーネル証明・MBT/PBT・`mutate-model` の区分別結果と対象 SHA。
5. **未達・エスカレーション詳細**: Blocked になった Unit の反例、仕様矛盾の根拠、予算到達箇所。
6. **次スプリントへの推奨アクション**: Accept（マージ採用）、Revise（修正点を次スプリント入力へ自動整形）、Reject（ロールバック）。

---

## 7. 段階導入ロードマップ（MVP → 拡張）

全ステージを一度に実装せず、`fraktory` 自身に対するセルフホスト試作を最小の垂直スライスから通す。

1. **Phase 1（MVP 垂直スライス・5 段）**:
   - `I-1（オントロジー読み込み＋最小静的 RE） → I-2（EARS/Gherkin） → I-3/I-4（オントロジー射影＋契約＋Quint 検証＋Lock） → I-5（Unit DAG） → C-3（Tier A/B Unit 内 3 段検証ループ＋独立レビュー） → Review Package`
   - 対象は UI・Infra なしの Rust クレート（`fraktory-domain` 等）に絞る。
2. **Phase 2（並列結合と逆流制御）**:
   - 複数 Unit の並列実行（`fraktor-rs` 監督）、C-4 結合検証、仕様矛盾時の自動逆流・部分完走、サーキットブレーカーの実装。
3. **Phase 3（条件付きステージ拡張）**:
   - 新規発見規約の PR 提案フロー、UI 案件向けのストーリー／モック工程、C-2（機械計測 NFR / IaC）、C-5（権限分離された CI パイプライン更新）の追加。

---

## 8. 確定させたい設計判断（確認事項）

- （解決済み）ドメインモデル定義の正本形式: **Lean 4 述語論理で定理証明済みのオントロジー＆ナレッジグラフ**を工場の基盤正本として与える。

残る確認事項は次の 3 点である。

1. **スプリント中のオントロジー拡張の扱い**: 新機能で既存オントロジーにない概念・述語が必要になった場合、(a) 工場が保守的拡張（既存定理を壊さない Lean 差分＋無矛盾性証明）を仮適用して完走しレビューで昇格するか、(b) オントロジー更新は常に別系統／人間先行とし、工場は既存オントロジーの範囲内だけで実装するか。
2. **I-5（Unit DAG）の Attractor 表現**: `SprintSupervisor`（`fraktor-rs` 側）が DAG を解釈して固定の Unit 用 Attractor ワークフローを並列起動するか、Attractor グラフ仕様自体に動的サブグラフ展開ノードを持たせるか。
3. **スプリントの成果物反映先**: 1 スプリントの完走時に、統合ブランチ上の 1 本の統合 PR としてレビューに出すか、Unit ごとの PR 群（＋Review Package）として出すか。
