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

Needs: impl, utest, qnt, lean

## HandlerType

### 組み込みの handler の名前

`req~attractor-built-in-handler-type-names~2`

BuiltInHandlerType は、`start`、`exit`、`codergen`、`wait.human`、`conditional`、`parallel`、`parallel.fan_in`、`tool`、`stack.manager_loop` のどれかと一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §2.8、§4.2
- EARS の型: 常時

Needs: impl, utest, lean

### 独自の handler の名前

`req~attractor-custom-handler-type~2`

CustomHandlerType は、空でなく組み込みの handler の名前のどれとも一致しない文字列だけを、空白だけの文字列も含めて受理し、受理した文字列をそのまま書き戻さなければならない。

- 出典: §4.12
- EARS の型: 常時
- 補足: 組み込みの名前を渡されたときは、重なった組み込みの handler を示して拒否する。
- 仕様との違い: 仕様は独自の handler を名前で登録するだけで、組み込みの名前と重ならないことは求めていない。§4.2 では、登録済みの名前で登録すると前の handler を置き換える。重なりを許さないことは [attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) で決めた。

Needs: impl, utest, lean

### handler の名前の振り分け

`req~attractor-handler-type-classification~2`

handler の名前を読むとき、HandlerType は、組み込みの名前を BuiltIn に、それ以外の空でない名前を Custom に振り分けなければならない。

- 出典: §2.6（`type`）、§4.2、§4.12
- EARS の型: 事象

Needs: impl, utest, lean

## StageStatus

### 段階の結果の名前

`req~attractor-stage-status-names~2`

StageStatus は、`success`、`partial_success`、`retry`、`fail`、`skipped` のどれかと一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §5.2、付録 C
- EARS の型: 常時
- 仕様との違い: §5.2 は大文字（`SUCCESS` など）で書き、付録 C の `status.json` は小文字で書くが `skipped` を挙げていない。綴りは小文字にそろえ、5種類を受理する（[attractor-vo-enums.md](../design/attractor-vo-enums.md)）。

Needs: impl, utest, lean

## FidelityMode

### 文脈の忠実度の名前

`req~attractor-fidelity-mode-names~2`

FidelityMode は、`full`、`truncate`、`compact`、`summary:low`、`summary:medium`、`summary:high` のどれかと一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §5.4
- EARS の型: 常時

Needs: impl, utest, lean

## ReasoningEffort

### 推論の度合いの名前

`req~attractor-reasoning-effort-names~2`

ReasoningEffort は、`low`、`medium`、`high` のどれかと一致する文字列だけを受理し、受理した綴りで書き戻さなければならない。

- 出典: §2.6（`reasoning_effort`）
- EARS の型: 常時

Needs: impl, utest, lean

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

`req~attractor-timeout-syntax~2`

Timeout は、1以上の10進数の量の直後に `ms`、`s`、`m`、`h`、`d` のどれか1つの単位が続く文字列だけを受理しなければならない。

- 出典: §2.2（`Duration`）、§2.4（`Duration`）、§2.6（`timeout`）
- EARS の型: 常時
- 仕様との違い: 仕様の `Duration` は `Integer` に単位を付けるので符号と0を書けるが、符号も量の0も受理しない（[attractor-vo-numbers.md](../design/attractor-vo-numbers.md)）。

Needs: impl, utest, lean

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

`req~attractor-timeout-display~2`

Timeout を書き戻すとき、Timeout は、ミリ秒を割り切れる単位のうち一番大きい単位で書かなければならない。

- 出典: §2.4（`Duration` の例）
- EARS の型: 事象
- 補足: 書き戻しの形は仕様になく、[attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) で決めた。

Needs: impl, utest, lean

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

Fraktory は、node の属性 `llm_model`、`llm_provider`、`reasoning_effort` を文字列として読み、`reasoning_effort` がどこからも決まらなければ `high` を使わなければならない。

- 出典: §2.6、付録 A（Node Attributes）
- EARS の型: 常時
- 補足: `reasoning_effort` の綴りは値オブジェクトの要求（推論の度合いの名前）が決める。3つの属性は、node の属性、stylesheet、グラフの既定の属性、handler とシステムの既定の順で決まる（§8 の要求「LLM の属性の決め方」）。`high` は、handler の既定も含めて、そのどれもが決めないときに使う。

Status: draft
Needs: impl, utest

### type による handler の上書き

`req~attractor-dot-type-overrides-shape~1`

node の handler を決めるとき、Fraktory は、`type` の属性が空でなければ、`shape` から決まる handler の種類より先に、`type` の値で handler を探さなければならない。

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

## 実行エンジン（§3）

グラフをたどって node を実行し、辺を選ぶ規則です。まだ実装していないので、すべて draft です。条件式の評価は §10 の要求に、handler の振る舞いは §4 の要求に書きます。

### run の段階

`req~attractor-engine-lifecycle-phases~1`

Fraktory は、run を、DOT の読み取り、変換、検査、初期化、実行、終了の順に進めなければならない。

- 出典: §3.1
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 検査で誤りのあるグラフ

`req~attractor-engine-reject-invalid-graph~1`

検査の段階でグラフに誤りが見つかったならば、Fraktory は、実行を始めずにそのグラフを拒否しなければならない。

- 出典: §3.1
- EARS の型: 望まない振る舞い
- 補足: どの規則を誤りとし、どの規則を警告とするかは §7 の要求に書く。

Status: draft
Needs: impl, utest

### run の初期化

`req~attractor-engine-initialize-run~1`

run を初期化するとき、Fraktory は、run のディレクトリ、最初の文脈、最初のチェックポイントを作らなければならない。

- 出典: §3.1、§3.2
- EARS の型: 事象

Status: draft
Needs: impl, utest

### run の終了

`req~attractor-engine-finalize-run~1`

run を終えるとき、Fraktory は、最後のチェックポイントを書き、完了のイベントを出し、セッションとファイルを閉じなければならない。

- 出典: §3.1
- EARS の型: 事象
- 補足: イベントの種類は §9.6 の要求に書く。

Status: draft
Needs: impl, utest

### 開始の node

`req~attractor-engine-start-node~1`

run を始めるとき、Fraktory は、形が `Mdiamond` の node を、それがなければ識別子が `start` か `Start` の node を、最初に実行する node としなければならない。

- 出典: §3.2（`find_start_node`）、§11.3
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 開始の node がない

`req~attractor-engine-missing-start-node~1`

開始の node が見つからないならば、Fraktory は、run を誤りとして止めなければならない。

- 出典: §3.2（`find_start_node`）
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### 終端の node

`req~attractor-engine-terminal-node~1`

終端の node に着いたとき、Fraktory は、その node の handler を実行せずに goal gate を確かめなければならない。

- 出典: §3.2、§3.4、§11.3
- EARS の型: 事象
- 補足: 終端の node は、形が `Msquare` の node で、それがなければ識別子が `exit` か `end` の node である（node の handler の要求「exit の node の識別子」）。goal gate の確かめ方は「goal gate の確かめ」にある。

Status: draft
Needs: impl, utest

### node の実行

`req~attractor-engine-execute-with-retry~1`

終端でない node に着いたとき、Fraktory は、その node の再試行の方針に従って handler を実行しなければならない。

- 出典: §3.2、§3.5、§11.3
- EARS の型: 事象
- 補足: handler には node、文脈、グラフ、`logs_root` を渡し、handler は結果を返す。

Status: draft
Needs: impl, utest

### node の結果の記録

`req~attractor-engine-record-outcome~1`

node の結果が `skipped` 以外に決まったとき、Fraktory は、node を完了した node の並びに加え、その結果を node ごとに記録しなければならない。

- 出典: §3.2
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 結果を文脈に反映する

`req~attractor-engine-apply-outcome-to-context~1`

node の結果を記録したとき、Fraktory は、結果の `context_updates` を文脈に書き、文脈の `outcome` に結果の状態を書き、結果の `preferred_label` が空でなければ文脈の `preferred_label` に書かなければならない。

- 出典: §3.2、§5.1、§11.7
- EARS の型: 事象

Status: draft
Needs: impl, utest

### node の状態のファイル

`req~attractor-engine-status-file~1`

node の結果を記録したとき、Fraktory は、その結果を `{logs_root}/{node_id}/status.json` に書かなければならない。

- 出典: §5.6、§11.3
- EARS の型: 事象
- 補足: ファイルの形は付録 C の要求に書く。

Status: draft
Needs: impl, utest

### node ごとのチェックポイント

`req~attractor-engine-checkpoint-after-node~1`

node の結果を文脈に反映したとき、Fraktory は、チェックポイントを作って保存しなければならない。

- 出典: §3.2、§5.3、§11.7
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 次の node へ進む

`req~attractor-engine-advance~1`

辺を選んだとき、Fraktory は、その辺の行き先の node へ進まなければならない。

- 出典: §3.2、§11.3
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 次の辺がない

`req~attractor-engine-no-next-edge~1`

次の辺が選べず、node の結果が失敗でないとき、Fraktory は、run を成功で終えなければならない。

- 出典: §3.2
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 辺の loop_restart

`req~attractor-engine-loop-restart~1`

選んだ辺の `loop_restart` が真のとき、Fraktory は、今の run を終え、新しいログのディレクトリで、辺の行き先の node から run をやり直さなければならない。

- 出典: §2.7（`loop_restart`）、§3.2
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 条件の合う辺を先に選ぶ

`req~attractor-engine-edge-condition-first~1`

辺を選ぶとき、Fraktory は、条件式が真になる辺があれば、その中から重みと行き先の識別子の順で1本を選ばなければならない。

- 出典: §3.3、§11.3
- EARS の型: 事象
- 補足: 条件式のない辺は、この段では選ばない。node の結果が失敗のときも同じで、`outcome=fail` の条件式の辺も、ほかの真の条件式の辺と重みで比べる。

Status: draft
Needs: impl, utest

### preferred_label で辺を選ぶ

`req~attractor-engine-edge-preferred-label~1`

条件式が真になる辺がなく、結果に `preferred_label` があるとき、Fraktory は、正規化したラベルが一致する最初の条件式のない辺を選ばなければならない。

- 出典: §3.3
- EARS の型: 事象

Status: draft
Needs: impl, utest

### ラベルの正規化

`req~attractor-engine-edge-label-normalization~1`

ラベルを比べるとき、Fraktory は、小文字にし、前後の空白を除き、`[Y] `、`Y) `、`Y - ` のような接頭辞を除いてから比べなければならない。

- 出典: §3.3
- EARS の型: 事象

Status: draft
Needs: impl, utest

### suggested_next_ids で辺を選ぶ

`req~attractor-engine-edge-suggested-next-ids~1`

ラベルで辺が決まらず、結果に `suggested_next_ids` があるとき、Fraktory は、その並びの順に、行き先が一致する最初の条件式のない辺を選ばなければならない。

- 出典: §3.3、付録 C（`suggested_next_ids`）
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 重みと識別子の順で辺を選ぶ

`req~attractor-engine-edge-weight-then-lexical~1`

ここまでで辺が決まらないとき、Fraktory は、条件式のない辺のうち重みが最も大きい辺を、重みが同じなら行き先の node の識別子が辞書順で最も前の辺を選ばなければならない。

- 出典: §3.3、§11.3
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 選べる辺がない

`req~attractor-engine-edge-none~1`

node から出る辺がないか、条件式が偽の辺しかないとき、Fraktory は、次の辺なしとしなければならない。

- 出典: §3.3
- EARS の型: 事象

Status: draft
Needs: impl, utest

### goal gate の確かめ

`req~attractor-engine-goal-gate-check~1`

終端の node に着いたとき、Fraktory は、それまでに実行した node のうち、`goal_gate` が真で、結果が成功でも部分的な成功でもない node を探さなければならない。

- 出典: §3.4、§11.4
- EARS の型: 事象
- 補足: §3.4 は実行した node だけを確かめる。§2.6 の `goal_gate` と §11.3 は、すべての goal gate の node が成功に届くことを求めるように読めるので、通らなかった goal gate の扱いは決める必要がある。

Status: draft
Needs: impl, utest

### goal gate が満たされないときの行き先

`req~attractor-engine-goal-gate-retry-target~1`

満たされない goal gate があるとき、Fraktory は、その node の `retry_target`、その node の `fallback_retry_target`、グラフの `retry_target`、グラフの `fallback_retry_target` の順で、最初に設定された node へ進まなければならない。

- 出典: §3.4、§11.4
- EARS の型: 事象

Status: draft
Needs: impl, utest

### goal gate が満たされず行き先もない

`req~attractor-engine-goal-gate-fail~1`

満たされない goal gate があり、どの段の行き先も設定されていないならば、Fraktory は、run を失敗で終えなければならない。

- 出典: §3.4、§11.3、§11.4
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### goal gate がすべて満たされている

`req~attractor-engine-goal-gate-success~1`

終端の node で満たされない goal gate がないとき、Fraktory は、run を成功で終えなければならない。

- 出典: §3.2、§3.4、§11.3
- EARS の型: 事象

Status: draft
Needs: impl, utest

### retry の結果で再実行する

`req~attractor-engine-retry-on-retry-status~1`

handler が `retry` を返し、試した回数が総実行回数に届いていないとき、Fraktory は、node の再試行の回数を1つ増やし、待ち時間だけ待ってから handler をもう一度実行しなければならない。

- 出典: §3.5、§11.5
- EARS の型: 事象

Status: draft
Needs: impl, utest

### retry のまま回数が尽きる

`req~attractor-engine-retry-exhausted~1`

handler が `retry` を返し、試した回数が総実行回数に届いたとき、Fraktory は、node の `allow_partial` が真なら部分的な成功を、そうでなければ失敗を node の結果としなければならない。

- 出典: §2.6（`allow_partial`）、§3.5、§11.5
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 成功で再試行の回数を戻す

`req~attractor-engine-retry-success-resets~1`

handler が成功か部分的な成功を返したとき、Fraktory は、node の再試行の回数を 0 に戻し、その結果を node の結果としなければならない。

- 出典: §3.5、§5.2
- EARS の型: 事象

Status: draft
Needs: impl, utest

### handler の誤りで再実行する

`req~attractor-engine-retry-on-error~1`

handler の実行が誤りで終わったとき、Fraktory は、再試行の方針がその誤りを再試行の対象とし、試した回数が総実行回数に届いていなければ待ってから再実行し、そうでなければ誤りを理由とした失敗を node の結果としなければならない。

- 出典: §3.5
- EARS の型: 事象

Status: draft
Needs: impl, utest

### fail の結果は再実行しない

`req~attractor-engine-fail-status-not-retried~1`

handler が `fail` を返したとき、Fraktory は、再実行せずにその結果を node の結果としなければならない。

- 出典: §3.5
- EARS の型: 事象
- 補足: §11.5 は、`max_retries` が 0 より大きい node を `retry` でも `fail` でも再試行するとしている。

Status: draft
Needs: impl, utest

### 再試行の待ち時間

`req~attractor-engine-backoff-delay~1`

再試行の前に待つとき、Fraktory は、最初の待ち時間に倍率を試行の番号より1少ない回数だけ掛け、上限を超えるなら上限にした時間を待たなければならない。

- 出典: §3.6、§11.5
- EARS の型: 事象
- 補足: 試行の番号は、最初の再試行を 1 とする。

Status: draft
Needs: impl, utest

### 待ち時間の揺らぎ

`req~attractor-engine-backoff-jitter~1`

揺らぎを有効にした設定の間、Fraktory は、待ち時間に 0.5 から 1.5 の一様な乱数を掛けなければならない。

- 出典: §3.6、§11.5
- EARS の型: 状態

Status: draft
Needs: impl, utest

### 待ち時間の既定値

`req~attractor-engine-backoff-defaults~1`

Fraktory は、待ち時間の設定の既定値として、最初の待ち時間に 200 ミリ秒、倍率に 2.0、上限に 60000 ミリ秒を使い、揺らぎを有効にしなければならない。

- 出典: §3.6
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 再試行の方針の名前

`req~attractor-engine-retry-presets~1`

Fraktory は、再試行の方針の名前 `none`、`standard`、`aggressive`、`linear`、`patient` を、§3.6 の表の総実行回数、最初の待ち時間、倍率に対応させなければならない。

- 出典: §3.6
- EARS の型: 常時
- 補足: 方針を名前でどこから選ぶかは、仕様に書かれていない。

Status: draft
Needs: impl, utest

### 既定の再試行の判定

`req~attractor-engine-default-should-retry~1`

既定の再試行の判定で誤りを調べるとき、Fraktory は、ネットワークの誤り、HTTP 429、HTTP 5xx、提供元が一時的と報告した失敗を再試行の対象とし、HTTP 400、401、403、検証の誤り、設定の誤りを対象外としなければならない。

- 出典: §3.6
- EARS の型: 事象
- 補足: 誤りの分類は付録 D の要求に書く。

Status: draft
Needs: impl, utest

### 失敗の行き先

`req~attractor-engine-failure-routing~1`

node の結果が失敗で、辺の選び方で次の辺が選べないとき、Fraktory は、node の `retry_target`、node の `fallback_retry_target` の順で、最初に設定された node へ進まなければならない。

- 出典: §3.7
- EARS の型: 事象
- 補足: §3.7 は失敗の行き先を、`outcome=fail` の辺、`retry_target`、`fallback_retry_target` の順で探す。`outcome=fail` の辺は条件の合う辺として先に選ばれるので、この要求は辺が選べないときの残りの2つを決める。§3.2 の擬似コードは、辺が選べないときに `retry_target` へ進まずに run を終える。
- 仕様との違い: §3.7 の順では、失敗のときに条件式のない辺を選ばない。この要求は §3.3 の擬似コードに合わせ、失敗でも条件式のない辺があればそれを選ぶので、`retry_target` へ進むのは辺が1本も選べないときだけになる。どちらを採るかは決める必要がある。

Status: draft
Needs: impl, utest

### 失敗の行き先がない

`req~attractor-engine-failure-terminates~1`

node の結果が失敗で、失敗の行き先が見つからないならば、Fraktory は、その node の失敗の理由で run を失敗で終えなければならない。

- 出典: §3.7
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### 一度に1つの node

`req~attractor-engine-single-threaded-traversal~1`

Fraktory は、最上位のグラフでは、一度に1つの node だけを実行しなければならない。

- 出典: §3.8
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 並列の枝の文脈

`req~attractor-engine-parallel-branch-isolation~1`

並列の枝を実行するとき、Fraktory は、各枝に文脈の複製を渡し、枝での文脈の変更を親の文脈に戻さず、handler の結果とその `context_updates` だけを親に反映しなければならない。

- 出典: §3.8、§5.1（`clone`）
- EARS の型: 事象

Status: draft
Needs: impl, utest

## 状態と文脈（§5）

run の文脈、結果、チェックポイント、文脈の忠実度、成果物、run のディレクトリの規則です。まだ実装していないので、すべて draft です。結果の状態の綴りは値オブジェクトの要求（段階の結果の名前）に、忠実度の名前は値オブジェクトの要求（文脈の忠実度の名前）にあります。

### 文脈

`req~attractor-state-context-store~1`

Fraktory は、run の文脈を、すべての handler が読み書きできるキーと値の表として持たなければならない。

- 出典: §5.1、§11.7
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 文脈の並行の読み書き

`req~attractor-state-context-concurrent-access~1`

並列の枝を実行する処理の間、Fraktory は、文脈の読み書きを排他して、書きかけの値を読ませないようにしなければならない。

- 出典: §5.1
- EARS の型: 状態

Status: draft
Needs: impl, utest

### 文脈の値を文字列で読む

`req~attractor-state-context-get-string~1`

文脈の値を文字列として読むとき、Fraktory は、値がなければ渡された既定値を、あれば値を文字列にしたものを返さなければならない。

- 出典: §5.1（`get_string`）
- EARS の型: 事象

Status: draft
Needs: impl, utest

### run のログ

`req~attractor-state-context-log~1`

Fraktory は、run のログを、追記だけができる並びとして文脈に持たなければならない。

- 出典: §5.1（`append_log`）
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 文脈の写し

`req~attractor-state-context-snapshot~1`

文脈の写しを取るとき、Fraktory は、すべての値を深く複製した、直列化できる表を返さなければならない。

- 出典: §5.1（`snapshot`）
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 文脈の複製

`req~attractor-state-context-clone~1`

文脈を複製するとき、Fraktory は、値を深く複製し、ログを複製した、元と独立した文脈を作らなければならない。

- 出典: §5.1（`clone`）
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 文脈への更新の反映

`req~attractor-state-context-apply-updates~1`

更新の表を文脈に反映するとき、Fraktory は、表のキーごとに文脈の値をその値で置き換えなければならない。

- 出典: §5.1（`apply_updates`）、§11.7
- EARS の型: 事象

Status: draft
Needs: impl, utest

### グラフの属性を文脈に写す

`req~attractor-state-graph-attributes-mirror~1`

run を初期化するとき、Fraktory は、グラフの属性を `graph.` で始まるキーで文脈に写し、グラフの `goal` を `graph.goal` に書かなければならない。

- 出典: §2.5（`goal`）、§3.1、§5.1
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 文脈の current_node

`req~attractor-state-current-node-key~1`

node を実行するとき、Fraktory は、文脈の `current_node` にその node の識別子を書かなければならない。

- 出典: §5.1
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 文脈の再試行の回数

`req~attractor-state-retry-count-key~1`

node の再試行の回数を変えたとき、Fraktory は、文脈の `internal.retry_count.<node_id>` にその回数を書かなければならない。

- 出典: §5.1
- EARS の型: 事象

Status: draft
Needs: impl, utest

### engine の管理の値のキー

`req~attractor-state-engine-key-namespace~1`

Fraktory は、engine の管理のための値を、`internal.` で始まるキーで文脈に書かなければならない。

- 出典: §5.1
- EARS の型: 常時
- 補足: ほかの接頭辞（`context.`、`parallel.`、`stack.`、`human.gate.`、`work.`）の使い方は、それを書く handler の要求に書く。

Status: draft
Needs: impl, utest

### 結果の項目

`req~attractor-state-outcome-fields~1`

Fraktory は、handler の結果を、状態、`preferred_label`、`suggested_next_ids`、`context_updates`、`notes`、`failure_reason` を持つ値として扱わなければならない。

- 出典: §5.2、付録 C
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 失敗の理由

`req~attractor-state-failure-reason~1`

結果を失敗か再試行として作るとき、Fraktory は、結果の `failure_reason` に理由を書かなければならない。

- 出典: §3.5、§5.2
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 部分的な成功

`req~attractor-state-partial-success-as-success~1`

Fraktory は、部分的な成功を、goal gate の確かめと再試行の終わりでは成功と同じに扱い、条件式のキー `outcome` では `partial_success` として比べなければならない。

- 出典: §3.4、§3.5、§5.2、§10.3
- EARS の型: 常時
- 補足: §5.2 は部分的な成功を辺の選び方でも成功と同じに扱うとしているが、§10.3 の `outcome` は状態の綴りをそのまま比べるので、`outcome=success` の辺は部分的な成功では選ばれない。

Status: draft
Needs: impl, utest

### skipped の結果

`req~attractor-state-skipped-outcome~1`

handler が `skipped` を返したとき、Fraktory は、node の結果を記録せずに先へ進まなければならない。

- 出典: §5.2
- EARS の型: 事象
- 補足: 記録しないときに、辺をどの結果で選ぶかと、`skipped` の node の後にチェックポイントを保存するかは、仕様に書かれていない。保存しないなら、その後で止まって再開したときに `skipped` の node をもう一度実行する。

Status: draft
Needs: impl, utest

### チェックポイントの保存

`req~attractor-state-checkpoint-save~1`

チェックポイントを保存するとき、Fraktory は、作った時刻、最後に完了した node、完了した node の並び、node ごとの再試行の回数、文脈の写し、ログを、JSON として `{logs_root}/checkpoint.json` に書かなければならない。

- 出典: §5.3、§5.6、§11.7
- EARS の型: 事象

Status: draft
Needs: impl, utest

### チェックポイントからの再開

`req~attractor-state-checkpoint-resume~1`

チェックポイントから再開するとき、Fraktory は、文脈、完了した node の並び、再試行の回数を戻し、`current_node` の次の node から実行を続けなければならない。

- 出典: §5.3、§11.7
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 再開した run の結果

`req~attractor-state-resume-same-result~1`

Fraktory は、LLM のセッションを再利用しない run では、チェックポイントから再開した run を、止めずに進めた run と同じ結果で終えなければならない。

- 出典: §5.3、§11.12
- EARS の型: 常時
- 補足: メモリの中の LLM のセッションは直列化できないので、チェックポイントより前に使ったセッションを、再開した後の node で同じスレッドのキーから使い直すことはできない。前の node が `full` のときの扱いは「再開した最初の node の忠実度」にあるが、離れた node が同じスレッドを使うときの扱いは仕様にない。

Status: draft
Needs: impl, utest

### 再開した最初の node の忠実度

`req~attractor-state-resume-fidelity-degrade~1`

再開した最初の node の前の node が `full` の忠実度を使い、最初の node の忠実度も `full` に決まったとき、Fraktory は、その最初の node だけを `summary:high` の忠実度で実行しなければならない。

- 出典: §5.3
- EARS の型: 事象
- 補足: メモリの中の LLM のセッションは直列化できないからである。最初の node の忠実度が「忠実度の決め方」で `full` 以外に決まるときは、その忠実度を使う。2つ目の node からは `full` に戻してよい。

Status: draft
Needs: impl, utest

### 忠実度の決め方

`req~attractor-state-fidelity-resolution~1`

node の忠実度を決めるとき、Fraktory は、入ってきた辺の `fidelity`、node の `fidelity`、グラフの `default_fidelity`、`compact` の順で、最初に設定されたものを使わなければならない。

- 出典: §2.5（`default_fidelity`）、§2.7（`fidelity`）、§5.4
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 忠実度ごとのセッションと文脈

`req~attractor-state-fidelity-modes~1`

node の LLM のセッションを用意するとき、Fraktory は、忠実度が `full` ならセッションを再利用し、それ以外なら新しいセッションに §5.4 の表の量の文脈を持ち込まなければならない。

- 出典: §5.4
- EARS の型: 事象

Status: draft
Needs: impl, utest

### スレッドのキーの決め方

`req~attractor-state-thread-resolution~1`

忠実度が `full` に決まったとき、Fraktory は、node の `thread_id`、辺の `thread_id`、グラフの既定のスレッド、囲む subgraph から導いた class、前の node の識別子の順で、最初に決まるものをスレッドのキーとしなければならない。

- 出典: §2.6（`thread_id`）、§2.7（`thread_id`）、§5.4
- EARS の型: 事象
- 補足: グラフの既定のスレッドを決める属性は、§2.5 にない。

Status: draft
Needs: impl, utest

### スレッドのキーとセッション

`req~attractor-state-thread-session-reuse~1`

Fraktory は、スレッドのキーが同じ node どうしでは同じ LLM のセッションを使い、キーが違う node では新しいセッションを始めなければならない。

- 出典: §5.4
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 成果物の保存

`req~attractor-state-artifact-store~1`

成果物を保存するとき、Fraktory は、大きさが閾値を超え、基準のディレクトリがあれば `{base_dir}/artifacts/{artifact_id}.json` に書き、そうでなければメモリに持たなければならない。

- 出典: §5.5、§5.6
- EARS の型: 事象
- 補足: 閾値の既定値は 100KB である。

Status: draft
Needs: impl, utest

### 成果物の取り出し

`req~attractor-state-artifact-retrieve~1`

ファイルに置いた成果物を取り出すとき、Fraktory は、そのファイルを読んで中身を返さなければならない。

- 出典: §5.5
- EARS の型: 事象

Status: draft
Needs: impl, utest

### ない成果物

`req~attractor-state-artifact-not-found~1`

保存していない成果物を取り出そうとしたならば、Fraktory は、誤りを返さなければならない。

- 出典: §5.5
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### 成果物の一覧と削除

`req~attractor-state-artifact-operations~1`

Fraktory は、成果物の有無の確認、一覧、1つの削除、すべての削除を行えなければならない。

- 出典: §5.5
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 成果物の情報

`req~attractor-state-artifact-info~1`

Fraktory は、成果物ごとに、識別子、名前、バイトの大きさ、保存した時刻、ファイルに置いたかどうかを持たなければならない。

- 出典: §5.5
- EARS の型: 常時

Status: draft
Needs: impl, utest

### run のディレクトリ

`req~attractor-state-run-directory~1`

Fraktory は、run ごとに、`{logs_root}` の下に、`checkpoint.json`、`manifest.json`、node ごとのディレクトリ、`artifacts` のディレクトリを作らなければならない。

- 出典: §5.6
- EARS の型: 常時
- 補足: node ごとのディレクトリの `prompt.md` と `response.md` は、§4.5 の要求に書く。

Status: draft
Needs: impl, utest

### run の情報のファイル

`req~attractor-state-manifest~1`

run を始めるとき、Fraktory は、`manifest.json` に、パイプラインの名前、goal、開始の時刻を書かなければならない。

- 出典: §5.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

## node の handler（§4）

node の種類ごとの handler の振る舞いと、handler の登録の規則です。まだ実装していないので、すべて draft です。handler の種類の名前と形との対応は値オブジェクトの要求に、engine が handler を呼ぶ順序と再試行は §3 の要求にあります。

### handler の呼び方

`req~attractor-handler-interface~1`

Fraktory は、すべての handler を、node、文脈、グラフ、`logs_root` を受け取って結果を返す同じ形で呼ばなければならない。

- 出典: §4.1、§11.3
- EARS の型: 常時

Status: draft
Needs: impl, utest

### handler の登録

`req~attractor-handler-registry-register~1`

handler を種類の名前で登録するとき、Fraktory は、同じ名前で登録済みの handler があればそれを置き換えなければならない。

- 出典: §4.2、§4.12
- EARS の型: 事象
- 補足: 独自の handler の名前は組み込みの名前と重ならない（値オブジェクトの「独自の handler の名前」）。

Status: draft
Needs: impl, utest

### handler の決め方

`req~attractor-handler-registry-resolve~1`

node の handler を決めるとき、Fraktory は、node の `type` が空でなく登録済みならその handler を、そうでなければ形から決まる種類の登録済みの handler を、それもなければ既定の handler を使わなければならない。

- 出典: §4.1、§4.2、§11.3
- EARS の型: 事象
- 補足: `type` が登録されていない名前なら、形から決まる handler を使う。DOT の要求の「type による handler の上書き」は、`type` を先に探すことを決める。

Status: draft
Needs: impl, utest

### 既定の handler

`req~attractor-handler-default-is-codergen~1`

Fraktory は、既定の handler を codergen の handler としなければならない。

- 出典: §2.8、§4.2、§4.5
- EARS の型: 常時

Status: draft
Needs: impl, utest

### start の handler

`req~attractor-handler-start-no-op~1`

start の handler を実行するとき、Fraktory は、何もせずに成功を返さなければならない。

- 出典: §4.3、§11.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### exit の handler

`req~attractor-handler-exit-no-op~1`

exit の handler を実行するとき、Fraktory は、何もせずに成功を返さなければならない。

- 出典: §4.4、§11.6
- EARS の型: 事象
- 補足: goal gate は engine が確かめる（実行エンジンの「goal gate の確かめ」）。

Status: draft
Needs: impl, utest

### exit の node の識別子

`req~attractor-handler-exit-node-by-id~1`

形が `Msquare` の node がないとき、Fraktory は、識別子が `exit` か `end` の node を終端の node としなければならない。

- 出典: §4.4
- EARS の型: 事象
- 補足: グラフに start と exit の node がちょうど1つずつあることは、§7 の要求に書く。

Status: draft
Needs: impl, utest

### codergen のプロンプト

`req~attractor-handler-codergen-prompt~1`

codergen の handler を実行するとき、Fraktory は、node の `prompt` を、空なら `label` を、変数を展開してプロンプトとしなければならない。

- 出典: §2.6（`prompt`）、§4.5
- EARS の型: 事象

Status: draft
Needs: impl, utest

### $goal の展開

`req~attractor-handler-codergen-goal-expansion~1`

プロンプトの変数を展開するとき、Fraktory は、受け取ったプロンプトにあるすべての `$goal` を、1回の走査でグラフの `goal` の値に文字列として置き換えなければならない。

- 出典: §2.5（`goal`）、§4.5、§11.6、§11.12
- EARS の型: 事象
- 補足: 組み込みの変数は `$goal` だけで、テンプレートの仕組みは使わない。同じ走査で置き換えて入った文の中の `$goal` は展開し直さない。独自の変換が足した `$goal` も、ここで展開する。変数の展開の変換（§9.2 の要求）が先に展開しているので、`goal` の値に `$goal` が含まれると、変換で入ったその `$goal` がここでもう一度展開される。この場合の扱いは仕様に書かれていない。

Status: draft
Needs: impl, utest

### プロンプトのファイル

`req~attractor-handler-codergen-prompt-file~1`

codergen の handler がプロンプトを作ったとき、Fraktory は、それを `{logs_root}/{node_id}/prompt.md` に書かなければならない。

- 出典: §4.5、§5.6、§11.6、§11.7
- EARS の型: 事象

Status: draft
Needs: impl, utest

### codergen のバックエンドの呼び出し

`req~attractor-handler-codergen-backend-call~1`

LLM のバックエンドを持つ場合、Fraktory は、node、プロンプト、文脈を渡してバックエンドを呼ばなければならない。

- 出典: §4.5、§11.6
- EARS の型: 任意の機能
- 補足: バックエンドは文字列か結果を返す。

Status: draft
Needs: impl, utest

### バックエンドが結果を返す

`req~attractor-handler-codergen-backend-outcome~1`

バックエンドが結果を返したとき、Fraktory は、その結果を node の状態のファイルに書き、そのまま node の結果としなければならない。

- 出典: §4.5
- EARS の型: 事象

Status: draft
Needs: impl, utest

### バックエンドの誤り

`req~attractor-handler-codergen-backend-error~1`

バックエンドの呼び出しが誤りで終わったならば、Fraktory は、誤りを理由とした失敗を返さなければならない。

- 出典: §4.5
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### バックエンドのない模擬の動作

`req~attractor-handler-codergen-simulation~1`

バックエンドのない模擬の動作の間、Fraktory は、`[Simulated] Response for stage: ` に node の識別子を続けた文を応答としなければならない。

- 出典: §4.5
- EARS の型: 状態

Status: draft
Needs: impl, utest

### codergen の応答

`req~attractor-handler-codergen-response~1`

codergen の handler が応答の文を得たとき、Fraktory は、それを `response.md` に書き、文脈の更新の `last_stage` に node の識別子を、`last_response` に応答の先頭の 200 文字を入れた成功を返さなければならない。

- 出典: §4.5、§5.1、§11.6、§11.7
- EARS の型: 事象
- 補足: 200 が文字の数かバイトの数かは、仕様に書かれていない。

Status: draft
Needs: impl, utest

### wait.human の選択肢

`req~attractor-handler-human-choices~1`

wait.human の handler を実行するとき、Fraktory は、node から出る辺ごとに、辺のラベルを、なければ行き先の識別子をラベルとし、ラベルから取り出した近道のキーを持つ選択肢を作らなければならない。

- 出典: §4.6、§11.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 近道のキー

`req~attractor-handler-human-accelerator-key~1`

ラベルから近道のキーを取り出すとき、Fraktory は、`[K] `、`K) `、`K - ` の形ならその K を、どれでもなければ最初の文字をキーとしなければならない。

- 出典: §4.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### wait.human に辺がない

`req~attractor-handler-human-no-edges~1`

wait.human の node から出る辺がないならば、Fraktory は、`No outgoing edges for human gate` を理由とした失敗を返さなければならない。

- 出典: §4.6
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### wait.human の問い

`req~attractor-handler-human-question~1`

選択肢を作ったとき、Fraktory は、node の `label` を、なければ `Select an option:` を文とし、選択肢を持つ複数選択の問いを interviewer に渡して答えを待たなければならない。

- 出典: §4.6、§6.1
- EARS の型: 事象

Status: draft
Needs: impl, utest

### wait.human の時間切れ

`req~attractor-handler-human-timeout~1`

答えが時間切れのとき、Fraktory は、node に `human.default_choice` があればそれが示す選択肢を選び、なければ再試行の結果を返さなければならない。

- 出典: §4.6、§6.5
- EARS の型: 事象

Status: draft
Needs: impl, utest

### wait.human で答えが飛ばされた

`req~attractor-handler-human-skipped~1`

答えが飛ばされたとき、Fraktory は、`human skipped interaction` を理由とした失敗を返さなければならない。

- 出典: §4.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 選択肢に合わない答え

`req~attractor-handler-human-unmatched-answer~1`

`TIMEOUT` でも `SKIPPED` でもない答えがどの選択肢にも合わないとき、Fraktory は、最初の選択肢を選ばなければならない。

- 出典: §4.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### wait.human の結果

`req~attractor-handler-human-outcome~1`

選択肢が決まったとき、Fraktory は、`suggested_next_ids` に選んだ辺の行き先を入れ、文脈の更新の `human.gate.selected` にキーを、`human.gate.label` にラベルを入れた成功を返さなければならない。

- 出典: §4.6、§5.1
- EARS の型: 事象
- 補足: §11.6 は、選んだラベルを `preferred_label` として返すとしている。選択肢には条件式のある辺も入るので、実行エンジンの辺の選び方では、人が選んだ辺より条件式が真の辺が先に選ばれることがある。選択肢を条件式のない辺に限るか、人の選んだ辺を先にするかは、仕様に書かれていない。

Status: draft
Needs: impl, utest

### conditional の handler

`req~attractor-handler-conditional-no-op~1`

conditional の handler を実行するとき、Fraktory は、何もせずに成功を返さなければならない。

- 出典: §4.7、§11.6
- EARS の型: 事象
- 補足: 辺の条件式は engine が辺を選ぶときに評価する。

Status: draft
Needs: impl, utest

### parallel の枝

`req~attractor-handler-parallel-fan-out~1`

parallel の handler を実行するとき、Fraktory は、node から出る辺ごとに、文脈の複製を渡して、辺の行き先の node から枝を実行しなければならない。

- 出典: §3.8、§4.8、§11.6、§11.12
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 同時に実行する枝の数

`req~attractor-handler-parallel-bound~1`

枝を実行するとき、Fraktory は、同時に実行する枝の数を node の `max_parallel` 以下にしなければならない。

- 出典: §4.8
- EARS の型: 事象
- 補足: `max_parallel` の既定値は 4 である。

Status: draft
Needs: impl, utest

### 枝の結果を文脈に置く

`req~attractor-handler-parallel-results~1`

枝が終わったとき、Fraktory は、枝の結果を、parallel の handler の結果の文脈の更新の `parallel.results` に入れなければならない。

- 出典: §3.8、§4.8、§4.9
- EARS の型: 事象
- 補足: §4.8 の擬似コードは文脈に直に書くが、§3.8 は handler の結果と `context_updates` だけを親に反映するとしているので、文脈の更新で渡す形にした。

Status: draft
Needs: impl, utest

### wait_all の結合

`req~attractor-handler-parallel-wait-all~1`

`join_policy` が `wait_all` の node ですべての枝が終わったとき、Fraktory は、失敗した枝がなければ成功を、あれば部分的な成功を返さなければならない。

- 出典: §4.8
- EARS の型: 事象
- 補足: `join_policy` の既定値は `wait_all` である。

Status: draft
Needs: impl, utest

### first_success の結合

`req~attractor-handler-parallel-first-success~1`

`join_policy` が `first_success` の node で枝を実行するとき、Fraktory は、成功した枝があれば成功を、なければ失敗を返さなければならない。

- 出典: §4.8
- EARS の型: 事象
- 補足: 1つの枝が成功したら、ほかの枝は取り消してよい。

Status: draft
Needs: impl, utest

### fan-in に結果がない

`req~attractor-handler-fan-in-no-results~1`

文脈の `parallel.results` が空ならば、Fraktory は、fan-in の handler で `No parallel results to evaluate` を理由とした失敗を返さなければならない。

- 出典: §4.9
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### fan-in の候補の選び方

`req~attractor-handler-fan-in-heuristic~1`

`prompt` が空の fan-in の node で候補を選ぶとき、Fraktory は、成功、部分的な成功、再試行、失敗の順に、同じなら点数の高い順に、それも同じなら識別子の順に並べた最初の候補を選ばなければならない。

- 出典: §4.9
- EARS の型: 事象

Status: draft
Needs: impl, utest

### fan-in を LLM で選ぶ

`req~attractor-handler-fan-in-llm~1`

`prompt` が空でない fan-in の node で候補を選ぶとき、Fraktory は、そのプロンプトで LLM に失敗でない候補を順位付けさせ、最良の候補を選ばなければならない。

- 出典: §4.9
- EARS の型: 事象

Status: draft
Needs: impl, utest

### fan-in の結果

`req~attractor-handler-fan-in-outcome~1`

失敗でない候補があり、その中から最良の候補を選んだとき、Fraktory は、文脈の更新の `parallel.fan_in.best_id` に候補の識別子を、`parallel.fan_in.best_outcome` に候補の結果を入れた成功を返さなければならない。

- 出典: §4.9、§5.1
- EARS の型: 事象

Status: draft
Needs: impl, utest

### fan-in の候補がすべて失敗

`req~attractor-handler-fan-in-all-failed~1`

fan-in の候補がすべて失敗ならば、Fraktory は、失敗を返さなければならない。

- 出典: §4.9
- EARS の型: 望まない振る舞い
- 補足: §4.9 の擬似コードは、候補がすべて失敗でも最良の候補を選んで成功を返す。

Status: draft
Needs: impl, utest

### tool_command がない

`req~attractor-handler-tool-missing-command~1`

tool の node の `tool_command` が空ならば、Fraktory は、`No tool_command specified` を理由とした失敗を返さなければならない。

- 出典: §4.10
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### tool の実行

`req~attractor-handler-tool-run~1`

`tool_command` が空でない tool の node を実行するとき、Fraktory は、`tool_command` を、node の `timeout` を上限としてシェルで実行しなければならない。

- 出典: §4.10、§11.6
- EARS の型: 事象
- 補足: 起動できないときと上限の時間を超えたときは、「tool の実行の誤り」に当たる。

Status: draft
Needs: impl, utest

### tool の実行の完了

`req~attractor-handler-tool-completed~1`

`tool_command` の実行が最後まで終わったとき、Fraktory は、標準出力を文脈の更新の `tool.output` に入れた成功を返さなければならない。

- 出典: §4.10、§11.6
- EARS の型: 事象
- 補足: 終了コードが 0 でないときに成功とするかは、仕様に書かれていない。

Status: draft
Needs: impl, utest

### tool の実行の誤り

`req~attractor-handler-tool-error~1`

コマンドを起動できないか、実行が上限の時間を超えるか、実行が誤りで終わったならば、Fraktory は、誤りを理由とした失敗を返さなければならない。

- 出典: §4.10
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### manager_loop の属性

`req~attractor-handler-manager-attributes~1`

manager_loop の handler を実行するとき、Fraktory は、node の `manager.poll_interval`、`manager.max_cycles`、`manager.stop_condition`、`manager.actions`、`stack.child_autostart` と、グラフの `stack.child_dotfile` を読まなければならない。

- 出典: §4.11、付録 A
- EARS の型: 事象
- 補足: 既定値は、`manager.poll_interval` が 45s、`manager.max_cycles` が 1000、`manager.stop_condition` が空、`manager.actions` が `observe,wait`、`stack.child_autostart` が `true` である。

Status: draft
Needs: impl, utest

### 子のパイプラインを始める

`req~attractor-handler-manager-autostart~1`

`stack.child_autostart` が `true` のとき、Fraktory は、`stack.child_dotfile` の子のパイプラインを始めなければならない。

- 出典: §4.11
- EARS の型: 事象

Status: draft
Needs: impl, utest

### manager_loop の周期

`req~attractor-handler-manager-cycle~1`

manager_loop の周期ごとに、Fraktory は、`manager.actions` に `observe` があれば子の様子を文脈に取り込み、`steer` があり介入の間隔が過ぎていれば子に介入し、`wait` があれば `manager.poll_interval` だけ待たなければならない。

- 出典: §4.11
- EARS の型: 常時
- 補足: 介入は、子の実行中の段のディレクトリに指示を書くことである。

Status: draft
Needs: impl, utest

### 子のパイプラインの終わり

`req~attractor-handler-manager-child-finished~1`

子の状態が `completed` で結果が `success` になったとき、Fraktory は、成功を返し、子の状態が `failed` になったときは失敗を返さなければならない。

- 出典: §4.11
- EARS の型: 事象
- 補足: 子の状態と結果は、文脈の `context.stack.child.status` と `context.stack.child.outcome` から読む。

Status: draft
Needs: impl, utest

### manager_loop の止める条件

`req~attractor-handler-manager-stop-condition~1`

`manager.stop_condition` が空でなく真になったとき、Fraktory は、成功を返さなければならない。

- 出典: §4.11
- EARS の型: 事象

Status: draft
Needs: impl, utest

### manager_loop の周期の上限

`req~attractor-handler-manager-max-cycles~1`

`manager.max_cycles` の周期を終えても止まらないならば、Fraktory は、`Max cycles exceeded` を理由とした失敗を返さなければならない。

- 出典: §4.11
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### 独自の handler の登録

`req~attractor-handler-custom-registration~1`

Fraktory は、handler の形を実装した独自の handler を、種類の名前で登録して node から使えなければならない。

- 出典: §4.12、§11.6、§11.12
- EARS の型: 常時

Status: draft
Needs: impl, utest

### handler の panic と例外

`req~attractor-handler-panic-to-fail~1`

handler の実行が panic か例外で終わったならば、Fraktory は、それを捕まえ、run を止めずに handler の誤りとして扱わなければならない。

- 出典: §4.12
- EARS の型: 望まない振る舞い
- 補足: 誤りを再試行するか失敗の結果にするかは、実行エンジンの「handler の誤りで再実行する」にある。§4.12 は失敗の結果に変えるとだけ書いている。

Status: draft
Needs: impl, utest

### handler の共有する状態

`req~attractor-handler-shared-state~1`

Fraktory の handler は、状態を持たないか、共有する可変の状態を同期で守らなければならない。

- 出典: §4.12
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 提供元に固有の処理

`req~attractor-handler-no-provider-logic~1`

Fraktory の handler は、LLM の提供元に固有の処理を持たず、LLM の呼び出しを統合した SDK に任せなければならない。

- 出典: §4.12
- EARS の型: 常時

Status: draft
Needs: impl, utest

## 人の介在（§6）

interviewer の形と、問いと答えの規則です。まだ実装していないので、すべて draft です。wait.human の handler の振る舞いは §4 の要求にあります。

### interviewer の形

`req~attractor-human-interviewer-interface~1`

Fraktory は、人とのやりとりを、問いを渡して答えを受け取る `ask`、複数の問いを渡す `ask_multiple`、知らせるだけの `inform` を持つ interviewer の形で行わなければならない。

- 出典: §6.1、§11.8
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 問いの項目

`req~attractor-human-question-model~1`

Fraktory は、問いに、文、種類、選択肢、既定の答え、待ち時間の上限、元の段、任意のメタデータを持たせなければならない。

- 出典: §6.2
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 問いの種類

`req~attractor-human-question-types~1`

Fraktory は、問いの種類として、`YES_NO`、`MULTIPLE_CHOICE`、`FREEFORM`、`CONFIRMATION` を扱わなければならない。

- 出典: §6.2、§11.8
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 選択肢の項目

`req~attractor-human-option-model~1`

Fraktory は、選択肢に、近道のキーと表示の文を持たせなければならない。

- 出典: §6.2
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 答えの項目

`req~attractor-human-answer-model~1`

Fraktory は、答えに、選んだ値、複数選択で選んだ選択肢、自由記述の文を持たせ、値として `YES`、`NO`、`SKIPPED`、`TIMEOUT` を扱わなければならない。

- 出典: §6.3
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 自動で承認する interviewer

`req~attractor-human-auto-approve~1`

自動で承認する interviewer に問いを渡したとき、Fraktory は、`YES_NO` と `CONFIRMATION` には `YES` を、選択肢のある `MULTIPLE_CHOICE` には最初の選択肢を、それ以外には `auto-approved` を答えとしなければならない。

- 出典: §6.4、§11.8
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 端末の interviewer

`req~attractor-human-console~1`

端末の interviewer に問いを渡したとき、Fraktory は、問いの文と、選択肢ごとのキーと表示の文を表示し、標準入力から答えを読まなければならない。

- 出典: §6.4、§11.8
- EARS の型: 事象
- 補足: `YES_NO` は `y` を `YES`、それ以外を `NO` とし、`FREEFORM` は読んだ文を答えとする。待ち時間の上限は、止まらない読み出しで扱う。

Status: draft
Needs: impl, utest

### コールバックの interviewer

`req~attractor-human-callback~1`

コールバックの interviewer に問いを渡したとき、Fraktory は、渡された関数が返した答えを返さなければならない。

- 出典: §6.4、§11.8
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 待ち行列の interviewer

`req~attractor-human-queue~1`

待ち行列の interviewer に問いを渡したとき、Fraktory は、行列に答えがあれば先頭の答えを取り出して返し、なければ `SKIPPED` を返さなければならない。

- 出典: §6.4、§11.8
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 記録する interviewer

`req~attractor-human-recording~1`

記録する interviewer に問いを渡したとき、Fraktory は、内側の interviewer の答えを返し、問いと答えの組を記録しなければならない。

- 出典: §6.4
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 人の答えの時間切れ

`req~attractor-human-timeout~1`

人が待ち時間の上限までに答えないとき、Fraktory は、問いに既定の答えがあればそれを、なければ `TIMEOUT` を答えとしなければならない。

- 出典: §6.5
- EARS の型: 事象
- 補足: 時間切れをどう扱うかは、問いを出した handler が決める。wait.human の扱いは「wait.human の時間切れ」にある。

Status: draft
Needs: impl, utest

## 検査と lint（§7）

グラフを実行の前に検査する規則です。まだ実装していないので、すべて draft です。

### 診断

`req~attractor-lint-diagnostic~1`

Fraktory は、検査の結果を、規則の名前、重さ、文、関係する node の識別子、関係する辺、直し方の案を持つ診断の並びとして返さなければならない。

- 出典: §7.1、§11.2
- EARS の型: 常時
- 補足: 関係する node、辺、直し方の案は、ないこともある。辺は行き元と行き先の node の識別子の組で表す。

Status: draft
Needs: impl, utest

### 診断の重さ

`req~attractor-lint-severity~1`

Fraktory は、診断の重さとして、実行を止める `ERROR`、実行はするが振る舞いに注意が要る `WARNING`、知らせるだけの `INFO` を扱わなければならない。

- 出典: §7.1
- EARS の型: 常時

Status: draft
Needs: impl, utest

### ERROR の診断のあるパイプライン

`req~attractor-lint-refuse-errors~1`

`ERROR` の診断があるならば、Fraktory は、そのパイプラインの実行を拒否しなければならない。

- 出典: §7.1
- EARS の型: 望まない振る舞い
- 補足: 実行エンジンの「検査で誤りのあるグラフ」と同じことを、診断の側から決める。

Status: draft
Needs: impl, utest

### start_node の規則

`req~attractor-lint-rule-start-node~1`

開始の node がちょうど1つでないならば、Fraktory は、`start_node` の `ERROR` の診断を出さなければならない。

- 出典: §4.3、§7.2、§11.2、§11.12
- EARS の型: 望まない振る舞い
- 補足: 開始の node は、形が `Mdiamond` か、識別子が `start` か `Start` の node である。

Status: draft
Needs: impl, utest

### terminal_node の規則

`req~attractor-lint-rule-terminal-node~1`

終端の node がちょうど1つでないならば、Fraktory は、`terminal_node` の `ERROR` の診断を出さなければならない。

- 出典: §2.8、§4.4、§7.2、§11.2、§11.12
- EARS の型: 望まない振る舞い
- 補足: 終端の node は、形が `Msquare` か、識別子が `exit` か `end` の node である。

Status: draft
Needs: impl, utest

### reachability の規則

`req~attractor-lint-rule-reachability~1`

開始の node から辺をたどって着けない node があるならば、Fraktory は、`reachability` の `ERROR` の診断を出さなければならない。

- 出典: §7.2、§11.2
- EARS の型: 望まない振る舞い
- 補足: §11.12 は、たどれない node を警告としている。

Status: draft
Needs: impl, utest

### edge_target_exists の規則

`req~attractor-lint-rule-edge-target-exists~1`

辺の行き先がグラフにない node の識別子を指すならば、Fraktory は、`edge_target_exists` の `ERROR` の診断を出さなければならない。

- 出典: §7.2、§11.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### start_no_incoming の規則

`req~attractor-lint-rule-start-no-incoming~1`

開始の node に入る辺があるならば、Fraktory は、`start_no_incoming` の `ERROR` の診断を出さなければならない。

- 出典: §7.2、§11.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### exit_no_outgoing の規則

`req~attractor-lint-rule-exit-no-outgoing~1`

終端の node から出る辺があるならば、Fraktory は、`exit_no_outgoing` の `ERROR` の診断を出さなければならない。

- 出典: §7.2、§11.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### condition_syntax の規則

`req~attractor-lint-rule-condition-syntax~1`

空でない辺の条件式が条件式の文法で読めないならば、Fraktory は、`condition_syntax` の `ERROR` の診断を出さなければならない。

- 出典: §7.2、§10.2、§11.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### stylesheet_syntax の規則

`req~attractor-lint-rule-stylesheet-syntax~1`

空でないグラフの `model_stylesheet` が stylesheet の文法で読めないならば、Fraktory は、`stylesheet_syntax` の `ERROR` の診断を出さなければならない。

- 出典: §7.2、§8.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### type_known の規則

`req~attractor-lint-rule-type-known~1`

node の `type` が handler の登録にない名前であるならば、Fraktory は、`type_known` の `WARNING` の診断を出さなければならない。

- 出典: §7.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### fidelity_valid の規則

`req~attractor-lint-rule-fidelity-valid~1`

node や辺の `fidelity` が6つの忠実度の名前のどれでもないならば、Fraktory は、`fidelity_valid` の `WARNING` の診断を出さなければならない。

- 出典: §7.2
- EARS の型: 望まない振る舞い
- 補足: 名前は値オブジェクトの要求「文脈の忠実度の名前」にある。

Status: draft
Needs: impl, utest

### retry_target_exists の規則

`req~attractor-lint-rule-retry-target-exists~1`

`retry_target` か `fallback_retry_target` がグラフにない node を指すならば、Fraktory は、`retry_target_exists` の `WARNING` の診断を出さなければならない。

- 出典: §7.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### goal_gate_has_retry の規則

`req~attractor-lint-rule-goal-gate-has-retry~1`

`goal_gate` が真の node に `retry_target` も `fallback_retry_target` もないならば、Fraktory は、`goal_gate_has_retry` の `WARNING` の診断を出さなければならない。

- 出典: §7.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### prompt_on_llm_nodes の規則

`req~attractor-lint-rule-prompt-on-llm-nodes~1`

codergen の handler に決まる node に `prompt` も `label` もないならば、Fraktory は、`prompt_on_llm_nodes` の `WARNING` の診断を出さなければならない。

- 出典: §7.2、§11.2
- EARS の型: 望まない振る舞い
- 補足: §11.2 は `prompt` が空なら警告としているが、§7.2 は `label` があればよいとしている。

Status: draft
Needs: impl, utest

### 検査の手順

`req~attractor-lint-validate~1`

グラフを検査するとき、Fraktory は、組み込みの規則と追加の規則をすべて当てて、出た診断をまとめて返さなければならない。

- 出典: §7.3
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 誤りで止める検査

`req~attractor-lint-validate-or-raise~1`

誤りで止める検査で `ERROR` の診断が出たならば、Fraktory は、その診断の文を持つ検査の誤りを返さなければならない。

- 出典: §7.3、§11.2
- EARS の型: 望まない振る舞い

Status: draft
Needs: impl, utest

### 独自の検査の規則

`req~attractor-lint-custom-rules~1`

Fraktory は、名前を持ちグラフから診断を返す独自の規則を登録でき、組み込みの規則の後に当てなければならない。

- 出典: §7.4
- EARS の型: 常時

Status: draft
Needs: impl, utest

## モデルの stylesheet（§8）

グラフの `model_stylesheet` で node の LLM の属性を決める規則です。まだ実装していないので、すべて draft です。

### stylesheet の読み取り

`req~attractor-stylesheet-parse~1`

Fraktory は、グラフの `model_stylesheet` を、選択子と宣言の並びからなる規則の並びとして読まなければならない。

- 出典: §8.1、§8.2、§11.10
- EARS の型: 常時
- 補足: 宣言は `;` で区切り、最後の `;` は省いてもよい。値は文字列か引用符のない値である。

Status: draft
Needs: impl, utest

### stylesheet の属性

`req~attractor-stylesheet-properties~1`

Fraktory は、stylesheet の宣言の属性として、`llm_model`、`llm_provider`、`reasoning_effort` だけを受け付けなければならない。

- 出典: §8.2、§8.4
- EARS の型: 常時
- 補足: `reasoning_effort` の値は値オブジェクトの要求「推論の度合いの名前」に従う。

Status: draft
Needs: impl, utest

### 選択子

`req~attractor-stylesheet-selectors~1`

規則を node に当てるとき、Fraktory は、`*` をすべての node に、形の名前をその形の node に、`.` に続く名前をその class を持つ node に、`#` に続く識別子をその node に合わせなければならない。

- 出典: §8.2、§8.3、§11.10
- EARS の型: 事象
- 補足: node の class は、`class` の属性と、囲む subgraph のラベルから導いた class の両方である。

Status: draft
Needs: impl, utest

### 規則の強さ

`req~attractor-stylesheet-specificity~1`

1つの node の1つの属性を設定する規則が複数合うとき、Fraktory は、その属性について、識別子、class、形、`*` の順に強い規則を使い、強さが同じなら後に書いた規則を使わなければならない。

- 出典: §8.3、§8.6、§11.10
- EARS の型: 事象

Status: draft
Needs: impl, utest

### node に明示した属性

`req~attractor-stylesheet-explicit-wins~1`

stylesheet を当てるとき、Fraktory は、node に明示されていない属性だけを設定しなければならない。

- 出典: §8.3、§8.5、§11.10
- EARS の型: 事象

Status: draft
Needs: impl, utest

### LLM の属性の決め方

`req~attractor-stylesheet-resolution-order~1`

node の LLM の属性を決めるとき、Fraktory は、属性ごとに、node の属性、その属性を設定する合う規則のうち最も強い規則、グラフの既定の属性、handler とシステムの既定の順で、最初に決まる値を使わなければならない。

- 出典: §8.5
- EARS の型: 事象
- 補足: グラフの既定の LLM の属性を決める属性は、§2.5 にない。

Status: draft
Needs: impl, utest

### stylesheet を当てる時期

`req~attractor-stylesheet-transform-timing~1`

Fraktory は、stylesheet を、DOT を読んだ後、検査の前に、変換として当てなければならない。

- 出典: §8.5、§9.2
- EARS の型: 常時

Status: draft
Needs: impl, utest

## 変換と拡張（§9）

グラフの変換、HTTP のサーバー、イベント、ツールの呼び出しのフックの規則です。まだ実装していないので、すべて draft です。

### 変換の形

`req~attractor-transform-interface~1`

Fraktory は、変換を、グラフを受け取ってグラフを返し、受け取ったグラフを変えない関数として扱わなければならない。

- 出典: §9.1、§11.11
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 変換を当てる順

`req~attractor-transform-order~1`

パイプラインを用意するとき、Fraktory は、DOT を読んだ後に変換を決めた順にすべて当て、その後で検査しなければならない。

- 出典: §3.1、§9.1、§11.11
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 変数の展開の変換

`req~attractor-transform-variable-expansion~1`

変数の展開の変換を当てるとき、Fraktory は、node の `prompt` にあるすべての `$goal` を、1回の走査でグラフの `goal` の値に置き換えなければならない。

- 出典: §9.2、§11.11
- EARS の型: 事象
- 補足: 同じ走査で置き換えて入った文の中の `$goal` は展開し直さない。この変換は独自の変換より先に当てるので、独自の変換が足した `$goal` は codergen の handler が展開する（§4.5 の要求「$goal の展開」）。

Status: draft
Needs: impl, utest

### 前置きの変換

`req~attractor-transform-preamble~1`

`full` 以外の忠実度で node を実行するとき、Fraktory は、実行時の状態から、それまでの文脈を受け継ぐ前置きの文を作らなければならない。

- 出典: §9.2
- EARS の型: 事象
- 補足: この変換は DOT を読むときではなく実行時に当てる。

Status: draft
Needs: impl, utest

### 独自の変換

`req~attractor-transform-custom~1`

Fraktory は、独自の変換を登録でき、組み込みの変換の後に、登録した順で当てなければならない。

- 出典: §9.3、§11.11
- EARS の型: 常時

Status: draft
Needs: impl, utest

### sub-pipeline の node

`req~attractor-transform-sub-pipeline~1`

Fraktory は、別のグラフ全体を node の handler の中で実行できなければならない。

- 出典: §9.4
- EARS の型: 常時
- 補足: manager_loop の handler（§4.11）がこの形である。

Status: draft
Needs: impl, utest

### グラフの結合

`req~attractor-transform-graph-merge~1`

Fraktory は、ほかのグラフの node と辺を取り込む独自の変換で、グラフを結合できなければならない。

- 出典: §9.4
- EARS の型: 常時

Status: draft
Needs: impl, utest

### HTTP のサーバーのエンドポイント

`req~attractor-server-endpoints~1`

HTTP のサーバーの動作を持つ場合、Fraktory は、§9.5 の表のエンドポイントで、パイプラインの開始、状態、イベント、取り消し、グラフの図、人への問いと答え、チェックポイント、文脈を提供しなければならない。

- 出典: §9.5、§11.11
- EARS の型: 任意の機能
- 補足: §11.11 は `POST /run`、`GET /status`、`POST /answer` を挙げていて、§9.5 の表と食い違う。

Status: draft
Needs: impl, utest

### サーバーのイベントの流れ

`req~attractor-server-event-stream~1`

HTTP のサーバーの動作を持つ場合、Fraktory は、パイプラインのイベントを SSE で流さなければならない。

- 出典: §9.5
- EARS の型: 任意の機能

Status: draft
Needs: impl, utest

### web からの人の介在

`req~attractor-server-human-gate-web~1`

HTTP のサーバーの動作を持つ場合、Fraktory は、wait.human の問いに、端末だけでなく web からも答えられるようにしなければならない。

- 出典: §9.5
- EARS の型: 任意の機能

Status: draft
Needs: impl, utest

### パイプラインのイベント

`req~attractor-event-pipeline~1`

パイプラインが始まったとき、成功したとき、失敗したとき、Fraktory は、それぞれ `PipelineStarted`、`PipelineCompleted`、`PipelineFailed` のイベントを出さなければならない。

- 出典: §9.6
- EARS の型: 事象
- 補足: 各イベントが持つ値は §9.6 にある。

Status: draft
Needs: impl, utest

### 段のイベント

`req~attractor-event-stage~1`

段が始まったとき、成功したとき、失敗したとき、再試行するとき、Fraktory は、それぞれ `StageStarted`、`StageCompleted`、`StageFailed`、`StageRetrying` のイベントを出さなければならない。

- 出典: §9.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 並列の実行のイベント

`req~attractor-event-parallel~1`

並列の実行と各枝が始まったときと終わったとき、Fraktory は、`ParallelStarted`、`ParallelBranchStarted`、`ParallelBranchCompleted`、`ParallelCompleted` のイベントを出さなければならない。

- 出典: §9.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 人のやりとりのイベント

`req~attractor-event-interview~1`

人に問いを出したとき、答えを受けたとき、時間切れになったとき、Fraktory は、それぞれ `InterviewStarted`、`InterviewCompleted`、`InterviewTimeout` のイベントを出さなければならない。

- 出典: §9.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### チェックポイントのイベント

`req~attractor-event-checkpoint~1`

チェックポイントを書いたとき、Fraktory は、node の識別子を持つ `CheckpointSaved` のイベントを出さなければならない。

- 出典: §9.6
- EARS の型: 事象

Status: draft
Needs: impl, utest

### イベントの受け取り方

`req~attractor-event-consumption~1`

Fraktory は、イベントを、登録した関数を呼ぶ形と、非同期の流れとして読む形のどちらでも受け取れるようにしなければならない。

- 出典: §9.6
- EARS の型: 常時

Status: draft
Needs: impl, utest

### ツールの呼び出しの前のフック

`req~attractor-hook-pre~1`

LLM がツールを呼ぶ前に、Fraktory は、`tool_hooks.pre` のシェルのコマンドを、ツールの情報を環境変数と標準入力の JSON で渡して実行し、終了コードが 0 でなければその呼び出しを飛ばして段のログに記録しなければならない。

- 出典: §9.7
- EARS の型: 常時
- 補足: フックの属性は、§9.7 ではグラフと node のどちらにも書けるが、付録 A ではグラフの属性にだけある。

Status: draft
Needs: impl, utest

### ツールの呼び出しの後のフック

`req~attractor-hook-post~1`

LLM がツールを呼んだ後に、Fraktory は、`tool_hooks.post` のシェルのコマンドを、ツールの情報と結果を渡して実行し、失敗しても呼び出しを止めずに段のログに記録しなければならない。

- 出典: §9.7
- EARS の型: 常時

Status: draft
Needs: impl, utest

## 状態のファイル（付録 C）

node が書く `status.json` の約束です。まだ実装していないので、すべて draft です。ファイルを書く場所は §3 と §5 の要求にあります。

### status.json の項目

`req~attractor-status-file-fields~1`

Fraktory は、node の `status.json` を、必須の `outcome` と、省ける `preferred_label`、`suggested_next_ids`、`context_updates`、`notes` を持つ JSON として読み書きしなければならない。

- 出典: 付録 C
- EARS の型: 常時
- 補足: `outcome` の綴りは値オブジェクトの要求「段階の結果の名前」に従う。付録 C は `skipped` を挙げていない。

Status: draft
Needs: impl, utest

### status.json で辺を選ぶ

`req~attractor-status-file-drives-routing~1`

終端でない node の `status.json` を読んだとき、Fraktory は、その `outcome`、`preferred_label`、`suggested_next_ids` で辺を選び、`context_updates` を文脈に反映しなければならない。

- 出典: §4.5、付録 C
- EARS の型: 事象
- 補足: 外のツールやエージェントも `status.json` を書いて結果を伝えられる。どの時点で読むかは仕様に書かれていない。

Status: draft
Needs: impl, utest

### auto_status

`req~attractor-status-file-auto-status~1`

node の `auto_status` が真で、handler が成功を返し、`status.json` を書かなかったとき、Fraktory は、返された結果の `notes` が空なら `auto-status: handler completed without writing status` を入れてから、その結果を node の結果としなければならない。

- 出典: §2.6（`auto_status`）、付録 C
- EARS の型: 事象
- 補足: 付録 C は、handler が状態を書かなければ成功を作るとしている。handler は必ず結果を返す（§4.1 の要求「handler の呼び方」）ので、返した失敗や `skipped` を成功に変えないよう、成功を返したときに限った。`preferred_label` などの辺を選ぶ項目は返された結果のまま残る。`notes` を入れた結果が、実行エンジンの「node の結果の記録」と「node の状態のファイル」で記録され、`status.json` に書かれる。

Status: draft
Needs: impl, utest

## 誤りの分類（付録 D）

実行中の誤りの分け方と、分けた誤りの扱いです。まだ実装していないので、すべて draft です。

### 誤りの分類

`req~attractor-error-categories~1`

Fraktory は、実行中のすべての誤りを、再試行できる誤り、終わりの誤り、パイプラインの誤りの3つのどれかに分けなければならない。

- 出典: 付録 D
- EARS の型: 常時

Status: draft
Needs: impl, utest

### 再試行できる誤り

`req~attractor-error-retryable~1`

LLM の流量の制限、ネットワークの時間切れ、サービスの一時的な停止のような再試行できる誤りが起きたとき、Fraktory は、node の再試行の方針に従って自動で再試行しなければならない。

- 出典: §3.6、付録 D
- EARS の型: 事象

Status: draft
Needs: impl, utest

### 終わりの誤り

`req~attractor-error-terminal~1`

不正なプロンプト、必要な文脈の欠け、認証の失敗のような終わりの誤りが起きたとき、Fraktory は、再試行せずに失敗の行き先へ進まなければならない。

- 出典: §3.7、付録 D
- EARS の型: 事象

Status: draft
Needs: impl, utest

### パイプラインの誤り

`req~attractor-error-pipeline~1`

開始の node がない、たどれない node がある、条件式が不正のようなパイプラインの誤りが実行中に見つかったならば、Fraktory は、直ちに run を止めなければならない。

- 出典: 付録 D
- EARS の型: 望まない振る舞い
- 補足: パイプラインの誤りは、できるだけ実行の前の検査で見つける（§7 の要求）。

Status: draft
Needs: impl, utest
