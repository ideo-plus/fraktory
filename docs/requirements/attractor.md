# Attractor の要求

Attractor 仕様（[strongdm/attractor](https://github.com/strongdm/attractor) の `attractor-spec.md`）を要求として書きます。書き方の規則は [README.md](README.md) にあります。

- 前半は、`fraktory_domain::attractor` に実装済みの値オブジェクトの規則です。
- 後半は、まだ実装していない要求です。すべて `Status: draft` を付けています。

各要求の「出典」は、[attractor.sections.tsv](attractor.sections.tsv) で版を固定した仕様の節です。仕様の各節を要求でどう扱うか（要求で扱う、対象外、未着手）も、この一覧にあります。仕様と実装の扱いが違うところは「仕様との違い」に書き、その違いを決めた設計の文書を挙げます。違いは仕様の誤りではなく、[attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) と各設計の文書で決めた扱いです。

## NodeId

### node の識別子

`req~attractor-node-id~1`

NodeId は、ASCII の `[A-Za-z_][A-Za-z0-9_]*` に合う文字列だけを受理し、受理した文字列をそのまま書き戻さなければならない。

- 出典: §2.2（`Identifier`）、§2.3（node の ID は識別子だけ）
- EARS の型: 常時

Needs: impl, utest, lean

## Shape

### 形の名前

`req~attractor-shape-names~1`

Shape は、`Mdiamond`、`Msquare`、`box`、`hexagon`、`diamond`、`component`、`tripleoctagon`、`parallelogram`、`house` のどれかと大文字小文字まで一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §2.6（`shape`）、§2.8
- EARS の型: 常時
- 仕様との違い: 仕様では、表にない形の node は既定の handler（codergen）で動く（§4.2）。その読み替えは DOT を読む側の仕事とし、Shape は表にない名前を拒否する（[attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md)）。

Needs: impl, utest

### 形から組み込みの handler への対応

`req~attractor-shape-handler-type~1`

Shape は、§2.8 の表のとおりに、9つの形を9つの組み込みの handler へ1対1に対応させなければならない。

- 出典: §2.8、付録 B
- EARS の型: 常時
- 補足: 対応は、`Mdiamond` は `start`、`Msquare` は `exit`、`box` は `codergen`、`hexagon` は `wait.human`、`diamond` は `conditional`、`component` は `parallel`、`tripleoctagon` は `parallel.fan_in`、`parallelogram` は `tool`、`house` は `stack.manager_loop` である。

Needs: impl, utest, qnt

## HandlerType

### 組み込みの handler の名前

`req~attractor-built-in-handler-type-names~1`

BuiltInHandlerType は、`start`、`exit`、`codergen`、`wait.human`、`conditional`、`parallel`、`parallel.fan_in`、`tool`、`stack.manager_loop` のどれかと一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §2.8、§4.2
- EARS の型: 常時

Needs: impl, utest

### 独自の handler の名前

`req~attractor-custom-handler-type~1`

CustomHandlerType は、空でなく組み込みの handler の名前のどれとも一致しない文字列だけを、空白だけの文字列も含めて受理し、受理した文字列をそのまま書き戻さなければならない。

- 出典: §4.12
- EARS の型: 常時
- 補足: 組み込みの名前を渡されたときは、重なった組み込みの handler を示して拒否する。
- 仕様との違い: 仕様は独自の handler を名前で登録するだけで、組み込みの名前と重ならないことは求めていない。§4.2 では、登録済みの名前で登録すると前の handler を置き換える。重なりを許さないことは [attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) で決めた。

Needs: impl, utest

### handler の名前の振り分け

`req~attractor-handler-type-classification~1`

handler の名前を読むとき、HandlerType は、組み込みの名前を BuiltIn に、それ以外の空でない名前を Custom に振り分けなければならない。

- 出典: §2.6（`type`）、§4.2、§4.12
- EARS の型: 事象

Needs: impl, utest

## StageStatus

### 段階の結果の名前

`req~attractor-stage-status-names~1`

StageStatus は、`success`、`partial_success`、`retry`、`fail`、`skipped` のどれかと一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §5.2、付録 C
- EARS の型: 常時
- 仕様との違い: §5.2 は大文字（`SUCCESS` など）で書き、付録 C の `status.json` は小文字で書くが `skipped` を挙げていない。綴りは小文字にそろえ、5種類を受理する（[attractor-vo-enums.md](../design/attractor-vo-enums.md)）。

Needs: impl, utest

## FidelityMode

### 文脈の忠実度の名前

`req~attractor-fidelity-mode-names~1`

FidelityMode は、`full`、`truncate`、`compact`、`summary:low`、`summary:medium`、`summary:high` のどれかと一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §5.4
- EARS の型: 常時

Needs: impl, utest

## ReasoningEffort

### 推論の度合いの名前

`req~attractor-reasoning-effort-names~1`

ReasoningEffort は、`low`、`medium`、`high` のどれかと一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §2.6（`reasoning_effort`）
- EARS の型: 常時

Needs: impl, utest

## EdgeWeight

### 重みの綴り

`req~attractor-edge-weight-syntax~1`

EdgeWeight は、先頭に `+` か `-` を高々1つ置いた1桁以上の10進数で、i64 の範囲に収まる文字列だけを受理し、先頭の0と `+` を付けない形で書き戻さなければならない。

- 出典: §2.4（`Integer`）、§2.7（`weight`）
- EARS の型: 常時
- 仕様との違い: 仕様の `Integer` は `-` だけを書くが、`+` も受理する（[attractor-vo-numbers.md](../design/attractor-vo-numbers.md)）。仕様は範囲を決めていない。i64 で持つことは [attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) で決めた。

Needs: impl, utest

### 重みの比較

`req~attractor-edge-weight-order~1`

EdgeWeight は、中の i64 の大小と同じ向きの全順序で比べなければならない。

- 出典: §2.7（`weight`）、§3.3
- EARS の型: 常時
- 補足: 重みが大きいほど優先される。

Needs: impl, utest, qnt, lean

## MaxRetries

### 試す回数の綴り

`req~attractor-max-retries-syntax~1`

MaxRetries は、数字だけからなる1桁以上の10進数で、u32 の範囲に収まる文字列だけを受理し、先頭の0を付けない形で書き戻さなければならない。

- 出典: §2.4（`Integer`）、§2.6（`max_retries`）
- EARS の型: 常時
- 仕様との違い: 仕様の `Integer` は `-` を書けるが、符号は受理しない（[attractor-vo-numbers.md](../design/attractor-vo-numbers.md)）。仕様は範囲を決めていない。u32 で持つことは [attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) で決めた。

Needs: impl, utest

### 総実行回数

`req~attractor-max-retries-total-attempts~1`

MaxRetries は、総実行回数として、試す回数に最初の1回を足した値を、u32 の最大値でも桁あふれせずに返さなければならない。

- 出典: §2.6（`max_retries`）、§3.5
- EARS の型: 常時

Needs: impl, utest, qnt, lean

## Timeout

### 時間の綴り

`req~attractor-timeout-syntax~1`

Timeout は、1以上の10進数の量の直後に `ms`、`s`、`m`、`h`、`d` のどれか1つの単位が続く文字列だけを受理しなければならない。

- 出典: §2.2（`Duration`）、§2.4（`Duration`）、§2.6（`timeout`）
- EARS の型: 常時
- 仕様との違い: 仕様の `Duration` は `Integer` に単位を付けるので符号と0を書けるが、符号も量の0も受理しない（[attractor-vo-numbers.md](../design/attractor-vo-numbers.md)）。

Needs: impl, utest

### 量と単位からミリ秒

`req~attractor-timeout-millis~1`

Timeout は、量に単位のミリ秒を掛けた値を、ミリ秒の値として持たなければならない。

- 出典: §2.4（`Duration`）
- EARS の型: 常時
- 補足: 単位のミリ秒は、`ms` は 1、`s` は 1000、`m` は 60000、`h` は 3600000、`d` は 86400000 である。

Needs: impl, utest, qnt, lean

### ミリ秒の桁あふれ

`req~attractor-timeout-overflow~1`

量に単位のミリ秒を掛けた値が u64 を超えるならば、Timeout は、桁あふれとして拒否しなければならない。

- 出典: §2.4（`Duration`）
- EARS の型: 望まない振る舞い
- 補足: 仕様は上限を決めていない。ミリ秒を u64 で持つことは [attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) で決めた。

Needs: impl, utest, qnt, lean

### 時間の書き戻し

`req~attractor-timeout-display~1`

Timeout を書き戻すとき、Timeout は、ミリ秒を割り切れる単位のうち一番大きい単位で書かなければならない。

- 出典: §2.4（`Duration` の例）
- EARS の型: 事象
- 補足: 書き戻しの形は仕様になく、[attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) で決めた。

Needs: impl, utest

## DOT の構文（§2）

DOT のファイルを読んでパイプラインのグラフにする規則です。まだ実装していないので、すべて draft です。属性の値の意味（goal gate、再試行、文脈の忠実度、stylesheet など）は、その意味を決めている節の要求に書きます。node の識別子、形の名前、形から handler への対応、重み、試す回数、時間の綴りは、上の値オブジェクトの要求にあります。

### 1つのファイルに1つの有向グラフ

`req~attractor-dot-single-digraph~1`

Fraktory は、`digraph` のグラフを1つだけ書いた DOT のファイルだけを受理し、2つ以上のグラフ、無向のグラフ、`strict` を付けたグラフを書いたファイルを拒否しなければならない。

- 出典: §2.1、§2.2（`Graph`）、§2.3
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 有向の辺だけ

`req~attractor-dot-directed-edges-only~1`

辺を `--` で書いた DOT のファイルを渡されたならば、Fraktory は、そのファイルを拒否しなければならない。

- 出典: §2.1、§2.3
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### 文法

`req~attractor-dot-grammar~1`

Fraktory は、§2.2 の文法の文だけからなる DOT のファイルを受理し、文法に合わないファイルを拒否しなければならない。

- 出典: §2.1、§2.2
- EARS の型: 常時
- 補足: 文法の文は、グラフの属性のブロック、node の既定のブロック、辺の既定のブロック、subgraph、node の文、辺の文、`key = value` の宣言である。HTML のラベル（`<...>` で書いた値）は文法の `Value` にないので拒否する。

Status: draft
Needs: impl, utest

### 属性を区切るコンマ

`req~attractor-dot-attribute-commas~1`

属性のブロックの中で隣り合う属性の間にコンマがないならば、Fraktory は、その DOT のファイルを拒否しなければならない。

- 出典: §2.2（`AttrBlock`）、§2.3
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### 複数行の属性のブロック

`req~attractor-dot-multiline-attribute-block~1`

Fraktory は、`[` と `]` の間で改行をまたいで書いた属性のブロックを、1行で書いたブロックと同じに読まなければならない。

- 出典: §2.2（`AttrBlock`）、§11.1
- EARS の型: 常時

Status: draft
Needs: impl, utest

### コメント

`req~attractor-dot-comments~1`

Fraktory は、DOT のファイルのうち二重引用符で囲んだ文字列の値の外にある `//` から行末までと `/*` から `*/` までを、構文を読む前にコメントとして取り除かなければならない。

- 出典: §2.3、§11.1
- EARS の型: 常時
- 補足: 仕様は文字列の中を除くとは書いていないが、除かないと `prompt="https://example.org"` のような値が壊れ、文字列の値の要求と食い違う。

Status: draft
Needs: impl, utest

### 文の終わりのセミコロン

`req~attractor-dot-optional-semicolons~1`

Fraktory は、文の終わりのセミコロンがあってもなくても、同じ文として読まなければならない。

- 出典: §2.2、§2.3
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 修飾した属性の名前

`req~attractor-dot-qualified-keys~1`

Fraktory は、属性のブロックの属性の名前として、識別子と、識別子を `.` でつないだ名前を受理しなければならない。

- 出典: §2.2（`Key`、`QualifiedId`）
- EARS の型: 常時
- 補足: `.` でつないだ名前の例は `stack.child_dotfile` である。文法では、トップレベルの `key = value` の宣言の名前は識別子だけで、`.` でつないだ名前は書けない。

Status: draft
Needs: impl, utest

### 文字列の値

`req~attractor-dot-string-value~1`

Fraktory は、二重引用符で囲んだ文字列の値を、`\"`、`\n`、`\t`、`\\` のエスケープをそれぞれ二重引用符、改行、タブ、逆スラッシュに戻して読まなければならない。

- 出典: §2.2（`String`）、§2.4
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 整数、小数、真偽値の値

`req~attractor-dot-scalar-values~1`

Fraktory は、前に `-` を高々1つ置いた数字の列を整数、前に `-` を高々1つ置き `.` の後に1桁以上の数字が続く数を小数、`true` と `false` を真偽値として読まなければならない。

- 出典: §2.2（`Integer`、`Float`、`Boolean`）、§2.4
- EARS の型: 常時
- 補足: 属性ごとに受理する範囲と符号は、値オブジェクトの要求（重みの綴り、試す回数の綴り、時間の綴り）が決める。

Status: draft
Needs: impl, utest

### 引用符で囲んだ値と囲まない値

`req~attractor-dot-quoted-and-bare-values~1`

Fraktory は、属性の値を、二重引用符で囲んだ形でも囲まない形でも受理し、囲んだ中身と囲まない綴りが同じなら同じ値として読まなければならない。

- 出典: §2.2（`Value`、`BareValue`）、§2.4、§11.1
- EARS の型: 常時
- 補足: 囲まない形は、整数、小数、真偽値、時間、`BareValue` である。仕様の例は `timeout="900s"` のように、型が時間の属性も引用符で囲んで書く。

Status: draft
Needs: impl, utest

### グラフの属性の2つの書き方

`req~attractor-dot-graph-attribute-forms~1`

Fraktory は、グラフの属性を、`graph [ ... ]` のブロックで書いても、トップレベルの `key = value` の宣言で書いても、同じグラフの属性として読まなければならない。

- 出典: §2.2（`GraphAttrStmt`、`GraphAttrDecl`）、§2.5
- EARS の型: 常時

Status: draft
Needs: impl, utest

### グラフの属性の型と既定値

`req~attractor-dot-graph-attributes~1`

Fraktory は、グラフの属性 `goal`、`label`、`model_stylesheet`、`default_max_retries`、`retry_target`、`fallback_retry_target`、`default_fidelity` を §2.5 の型で読み、書かれていない属性には §2.5 の既定値を使わなければならない。

- 出典: §2.5、§11.1、付録 A（Graph Attributes）
- EARS の型: 常時
- 補足: 既定値は、`default_max_retries` が 0、ほかはすべて空の文字列である。`default_fidelity` の空は「設定されていない」を表す。各属性の意味は、§3、§5、§8 の要求に書く。

Status: draft
Needs: impl, utest

### default_max_retry の別名

`req~attractor-dot-default-max-retry-alias~1`

グラフの属性 `default_max_retry` を読むとき、Fraktory は、それを `default_max_retries` の古い別名として扱わなければならない。

- 出典: §2.5（`default_max_retries`）、付録 A
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 子のパイプラインのグラフの属性

`req~attractor-dot-stack-child-attributes~1`

Fraktory は、グラフの属性 `stack.child_dotfile` と `stack.child_workdir` を文字列として読み、`stack.child_dotfile` が書かれていなければ空の文字列を、`stack.child_workdir` が書かれていなければ今の作業ディレクトリを使わなければならない。

- 出典: 付録 A（Graph Attributes）
- EARS の型: 常時
- 補足: §2.5 の表にはなく、付録 A にだけある。属性の意味は §4.11 の要求に書く。

Status: draft
Needs: impl, utest

### ツールの呼び出しのフックのグラフの属性

`req~attractor-dot-tool-hooks-attributes~1`

Fraktory は、グラフの属性 `tool_hooks.pre` と `tool_hooks.post` を文字列として読み、書かれていなければ空の文字列を使わなければならない。

- 出典: 付録 A（Graph Attributes）
- EARS の型: 常時
- 補足: §2.5 の表にはなく、付録 A にだけある。属性の意味は §9.7 の要求に書く。

Status: draft
Needs: impl, utest

### node の属性の型と既定値

`req~attractor-dot-node-attributes~1`

Fraktory は、node の属性 `label`、`shape`、`type`、`prompt`、`max_retries`、`goal_gate`、`retry_target`、`fallback_retry_target`、`fidelity`、`thread_id`、`class`、`timeout`、`auto_status`、`allow_partial` を §2.6 の型で読み、書かれていない属性には §2.6 の既定値を使わなければならない。

- 出典: §2.6、§2.8（形を書かない node は `box`）、§11.1、付録 A（Node Attributes）
- EARS の型: 常時
- 補足: 既定値は、`label` が node の識別子、`shape` が `box`、`goal_gate`、`auto_status`、`allow_partial` が `false`、`timeout` が設定なし、`type`、`prompt`、`retry_target`、`fallback_retry_target`、`class` が空の文字列である。`max_retries` はグラフから受け継ぎ（node の試す回数の既定）、`fidelity` と `thread_id` は §5.4 の要求で決まる。各属性の意味は、§3、§4、§5、§8 の要求に書く。

Status: draft
Needs: impl, utest

### node の試す回数の既定

`req~attractor-dot-max-retries-default~1`

node の試す回数を決めるとき、Fraktory は、node に `max_retries` が書かれていなければ、グラフの `default_max_retries` の値を使わなければならない。

- 出典: §2.5（`default_max_retries`）、§2.6（`max_retries`）
- EARS の型: 事象

Status: draft
Needs: impl, utest

### LLM の node の属性

`req~attractor-dot-llm-attributes~1`

Fraktory は、node の属性 `llm_model`、`llm_provider`、`reasoning_effort` を文字列として読み、`reasoning_effort` が書かれていなければ `high` を使わなければならない。

- 出典: §2.6、付録 A（Node Attributes）
- EARS の型: 常時
- 補足: `reasoning_effort` の綴りは値オブジェクトの要求（推論の度合いの名前）が決める。`llm_model` と `llm_provider` の既定は §8 の要求で決まる。

Status: draft
Needs: impl, utest

### type による handler の上書き

`req~attractor-dot-type-overrides-shape~1`

node の handler の種類を決めるとき、Fraktory は、`type` の属性が空でなければ、`shape` から決まる handler の種類より `type` の値を優先しなければならない。

- 出典: §2.6（`type`）、§2.8
- EARS の型: 事象
- 補足: DOT の属性の名前は `type` とする。内部で別の名前（`node_type` など）を使っても、外から見える振る舞いは変えない。

Status: draft
Needs: impl, utest

### 辺の属性の型と既定値

`req~attractor-dot-edge-attributes~1`

Fraktory は、辺の属性 `label`、`condition`、`weight`、`fidelity`、`thread_id`、`loop_restart` を §2.7 の型で読み、書かれていない属性には §2.7 の既定値を使わなければならない。

- 出典: §2.7、§11.1、付録 A（Edge Attributes）
- EARS の型: 常時
- 補足: 既定値は、`label` と `condition` が空の文字列、`weight` が 0、`loop_restart` が `false`、`fidelity` と `thread_id` が設定なしである。各属性の意味は、§3、§5、§10 の要求に書く。

Status: draft
Needs: impl, utest

### 辺の連鎖

`req~attractor-dot-chained-edges~1`

`A -> B -> C` のように辺をつないで書いた文を読むとき、Fraktory は、隣り合う node の組ごとに1本ずつ辺を作り、文に書いた属性をそのすべての辺に付けなければならない。

- 出典: §2.9、§11.1
- EARS の型: 事象

Status: draft
Needs: impl, utest

### node と辺の既定のブロック

`req~attractor-dot-default-blocks~1`

Fraktory は、`node [ ... ]` と `edge [ ... ]` のブロックの属性を、同じスコープの中でブロックより後に書いた node と辺に付け、node と辺に書いた属性をブロックの属性より優先しなければならない。

- 出典: §2.11、§11.1
- EARS の型: 常時

Status: draft
Needs: impl, utest

### subgraph の中の既定

`req~attractor-dot-subgraph-default-scope~1`

Fraktory は、subgraph の中の `node [ ... ]` のブロックの属性を、その subgraph の中の node にだけ付けなければならない。

- 出典: §2.10
- EARS の型: 常時

Status: draft
Needs: impl, utest

### subgraph を平らにする

`req~attractor-dot-subgraph-flattening~1`

Fraktory は、subgraph の中の node と辺を、subgraph の囲みを除いて、グラフの node と辺として持たなければならない。

- 出典: §2.10、§11.1
- EARS の型: 常時

Status: draft
Needs: impl, utest

### subgraph のラベルから導く class

`req~attractor-dot-subgraph-class~1`

`label` を持つ subgraph を読むとき、Fraktory は、ラベルを小文字にし、空白を `-` に替え、英数字と `-` 以外の文字を除いた名前を、その subgraph の中の node の class に加えなければならない。

- 出典: §2.10
- EARS の型: 事象
- 補足: `label="Loop A"` からは `loop-a` ができる。class を stylesheet でどう使うかは §8 の要求に書く。

Status: draft
Needs: impl, utest

### class の属性

`req~attractor-dot-class-list~1`

Fraktory は、node の `class` の属性を、コンマで区切った class の名前の並びとして読まなければならない。

- 出典: §2.6（`class`）、§2.12
- EARS の型: 常時
- 補足: class を stylesheet でどう使うかは §8 の要求に書く。

Status: draft
Needs: impl, utest

## 条件式（§10）

辺の `condition` に書く条件式の規則です。まだ実装していないので、すべて draft です。条件式の構文の検査（lint）は §7 の要求に、辺の選び方は §3 の要求に書きます。

### 条件式の文法

`req~attractor-condition-grammar~1`

Fraktory は、キーと `=` か `!=` の演算子と値からなる節を `&&` でつないだ条件式を受理しなければならない。

- 出典: §10.1、§10.2、§10.7
- EARS の型: 常時
- 補足: キーは、`outcome`、`preferred_label`、`context.` の後に識別子を `.` でつないだパスを続けたもの、の3通りである。値は、文字列、整数、真偽値、`BareLiteral` のどれかである。§10.7 の `contains`、`matches`、`OR`、`NOT`、大小の比較は、文法と検査の規則を改めるまで足さない。

Status: draft
Needs: impl, utest

### 空の条件式

`req~attractor-condition-empty~1`

空の条件式を評価するとき、Fraktory は、真を返さなければならない。

- 出典: §10.5、§11.9
- EARS の型: 事象
- 補足: 条件式のない辺は、いつでも選べる辺になる。

Status: draft
Needs: impl, utest

### 節の論理積

`req~attractor-condition-conjunction~1`

条件式を評価するとき、Fraktory は、節を左から順に評価し、すべての節が真のときだけ真を返さなければならない。

- 出典: §10.3、§10.5、§11.9
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 等しい、等しくない

`req~attractor-condition-comparison~1`

節を評価するとき、Fraktory は、キーの値と節の値を文字列として大文字小文字まで区別して比べ、`=` では一致すれば真を、`!=` では一致しなければ真を返さなければならない。

- 出典: §10.3、§10.5、§11.9
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 節、キー、値の前後の空白

`req~attractor-condition-whitespace~1`

Fraktory は、条件式の節、キー、値の前後の空白を無視しなければならない。

- 出典: §10.5、§10.6（`outcome=success && context.tests_passed=true`）
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 節の値の読み方

`req~attractor-condition-literal~1`

節の値を読むとき、Fraktory は、二重引用符で囲んだ値は囲みを外してエスケープを戻し、囲まない値は書いた綴りのまま使わなければならない。

- 出典: §10.2（`Literal`）、§10.5（`parse_literal`）
- EARS の型: 事象
- 補足: 整数と真偽値の値も、書いた綴りの文字列として比べる。

Status: draft
Needs: impl, utest

### outcome のキー

`req~attractor-condition-outcome-key~1`

Fraktory は、キー `outcome` の値として、評価している node の結果の状態を、`success`、`partial_success`、`retry`、`fail` の小文字の綴りで返さなければならない。

- 出典: §10.3、§10.4、§11.9
- EARS の型: 常時
- 補足: 綴りは値オブジェクトの要求（段階の結果の名前）にそろえる。

Status: draft
Needs: impl, utest

### preferred_label のキー

`req~attractor-condition-preferred-label-key~1`

Fraktory は、キー `preferred_label` の値として、評価している node の結果の `preferred_label` を返し、結果に `preferred_label` がなければ空の文字列を返さなければならない。

- 出典: §10.3、§10.4、§11.9、付録 C（`preferred_label`）
- EARS の型: 常時

Status: draft
Needs: impl, utest

### context のキー

`req~attractor-condition-context-key~1`

Fraktory は、`context.` で始まるキーの値として、run の文脈の値を文字列にして返し、文脈に値がなければ空の文字列を返さなければならない。

- 出典: §10.3、§10.4、§11.9
- EARS の型: 常時
- 補足: 空の文字列は、空でない値とは等しくならない。

Status: draft
Needs: impl, utest

### context の接頭辞を除いた引き直し

`req~attractor-condition-context-prefix-fallback~1`

`context.` で始まるキーそのままでは文脈に値がないとき、Fraktory は、`context.` を除いたキーで文脈を引き直さなければならない。

- 出典: §10.4（`resolve_key`）
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 修飾のないキー

`req~attractor-condition-unqualified-key~1`

キーが `outcome`、`preferred_label`、`context.` で始まる名前のどれでもないとき、Fraktory は、そのキーで run の文脈を引いた値を文字列にして返し、値がなければ空の文字列を返さなければならない。

- 出典: §10.4（`resolve_key`）
- EARS の型: 事象
- 補足: §10.2 の文法はこのキーを許していない。

Status: draft
Needs: impl, utest

### 演算子のない節

`req~attractor-condition-bare-key~1`

節に `=` も `!=` もないとき、Fraktory は、節をキーとして引いた値が空の文字列でなければ真を返さなければならない。

- 出典: §10.5（`evaluate_clause`）
- EARS の型: 事象
- 補足: §10.2 の文法はこの節を許していない。

Status: draft
Needs: impl, utest

### 空の節

`req~attractor-condition-empty-clause~1`

`&&` で区切った節が空白だけならば、Fraktory は、その節を飛ばして残りの節を評価しなければならない。

- 出典: §10.5（`evaluate_condition`）
- EARS の型: 望まない振る舞い
- 補足: §10.2 の文法はこの節を許していない。

Status: draft
Needs: impl, utest
