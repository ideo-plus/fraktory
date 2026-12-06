# Attractor の要求（第1段: 値オブジェクト）

Attractor 仕様（[strongdm/attractor](https://github.com/strongdm/attractor) の `attractor-spec.md`）のうち、`fraktory_domain::attractor` に実装済みの値オブジェクトの規則を要求として書きます。書き方の規則は [README.md](README.md) にあります。

各要求の「出典」は仕様の節です。仕様と実装の扱いが違うところは「仕様との違い」に書き、その違いを決めた設計の文書を挙げます。違いは仕様の誤りではなく、[attractor-vo-design](../../.takt/facets/knowledge/attractor-vo-design.md) と各設計の文書で決めた扱いです。

## NodeId

### node の識別子

`req~attractor-node-id~1`

NodeId は、`[A-Za-z_][A-Za-z0-9_]*`（ASCII）に合う文字列だけを受理し、受理した文字列をそのまま書き戻さなければならない。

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

EdgeWeight は、中の i64 の大小と同じ向きの全順序で比べなければならない（重みが大きいほど優先される）。

- 出典: §2.7（`weight`）、§3.3
- EARS の型: 常時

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
