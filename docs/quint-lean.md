# Quint から Lean への翻訳

Quint のモデルを振る舞いの正本にし、モデルの不変条件と遷移関係を、Lean で証明する命題へ機械で翻訳します（#52）。#29 の「要求から検証までの鎖」のうち、Quint から Lean の定理の文へ渡す部分です。命題を人が書き写すと、`.qnt` を直しても Lean が古いまま残ったり、写し間違えて別の性質を証明したりします。そこで翻訳を機械に任せ、次の3つを CI で確かめます。

| 検査 | 確かめること | 欠けたときに起きること |
| --- | --- | --- |
| 同期 | 生成し直した Lean のファイルが、コミット済みのものと一致する | `.qnt` を変えたのに Lean の命題が古いまま残る |
| 訳の正しさ | `quint run` の実行記録の各状態を Lean に流し込み、最初の状態が `Init` を満たし、各手が `Next` を満たし、各不変条件の真偽が Quint と一致する | 変換器のバグで命題が Quint と違う意味になり、違うものを証明する |
| 証明 | 生成したどの命題にも、その命題を型に持つ定理があり、決めた公理のほかに頼らない | 命題を生成しただけで証明がない、または `sorry` や余計な公理で通る |

対象は今のところ `models/attractor/value_rules.qnt`（と、それが取り込む `types.qnt`）だけです。

## 構成

[tooling.md](tooling.md) の3層の組み方に従います。

| 層 | 置き場所 | 置くもの |
| --- | --- | --- |
| 入口 | `mise.toml` の `quint-lean`、`test-quint-lean`、`quint-lean-mutants` | `cargo xtask quint-lean <命令>` の1行 |
| xtask | `xtask/src/quint_lean.rs`、`xtask/src/quint_lean/checks.rs` | `quint` と `lake` の呼び出し、ファイルの読み書き、対象のモデルの一覧（`SPECS`）、実行記録の種と手数、負の対照と変異の検査 |
| 翻訳の本体 | `crates/quint-lean`（crate 名 `quint-lean`） | 中間表現の読み取り、Lean への訳、実行記録から照合の Lean を作る処理。入出力を持たない |

`quint-lean` は外部の crate には依存せず、Aeneas / Lean 4 で証明された純粋判定のみを `no_std` の `fraktory-tool-decision` crate から参照します（`crates/quint-lean/Cargo.toml` 参照）。JSON も自前で読みます。Quint の整数は上限がないので、数を `f64` や `i64` に通さず、字句のまま Lean に渡すためです。

Lean の側のファイルは次のとおりです。

| ファイル | 中身 | 手で直すか |
| --- | --- | --- |
| `verification/lean/FraktoryVerification/Quint/Generated/ValueRules.lean` | 型、定義、`State`、`Init`、`Next`、`Reachable`、不変条件ごとの命題 `<名前>_stmt`、`Init_exists_stmt` | 直さない（生成物） |
| `verification/lean/FraktoryVerification/Quint/Generated/ValueRulesObligations.lean` | 証明の検査。中間表現の不変条件の一覧から作った `#check_quint_proofs [...]` | 直さない（生成物） |
| `verification/lean/FraktoryVerification/Quint/ValueRules.lean` | 証明。`theorem … : Gen.<名前>_stmt` の形で、生成した命題を名前で指す | 手で書く |
| `verification/lean/FraktoryVerification/Quint/Obligation.lean` | `#check_quint_proofs` の定義 | 手で書く |

Aeneas の生成物（`FraktoryVerification/Generated/`）とは置き場所を分けています。`scripts/verify-lean.sh generate` は Aeneas の置き場所を消してから作り直すので、同じ場所に置くと Quint の生成物まで消えます。

## 翻訳の表

変換器は `quint compile` が出す型検査済みの JSON（中間表現）と、`quint parse --source-map` が出す source map を読みます。source map は、対応しない構文の場所を示すためだけに使います。

| Quint | Lean |
| --- | --- |
| 状態変数（`var`） | `structure State` の欄 |
| `int` | `Int`（上限なし） |
| `str` | `String` |
| `bool` | 論理の位置（`and` の引数、条件、不変条件、action）では `Prop`、データの位置（状態変数、タプルの要素、引数、集合の要素）では `Bool`。境目で `decide p` と `b = true` に変える |
| タプル | `Prod`（`(a, b, c)` は `a × b × c`）。要素のないタプルは `Unit` |
| 和型と構成子 | `inductive`。引数を取る構成子は引数を1つ取る構成子 |
| 型の別名（`type EdgeWeight = int`） | 元の型 |
| `Set[T]` | mathlib の `Finset T` |
| `a -> b`（Map） | mathlib の `Finmap` を包んだ `QMap a b`（生成物の先頭で定義）。字句に同じ鍵が2回あれば、Quint と同じく後の値を取る |
| `pure val`、`pure def` | `def`（状態を取らない） |
| `val`、`def` | `def`（最初の引数に今の状態 `σ` を取る） |
| action | `def … (σ σ' : State) : Prop`。`init` からたどれる action は `(σ' : State)` だけを取る |
| `init` | `Init : State → Prop` |
| `step` | `Next : State → State → Prop` |
| `all { }`、`any { }` | `∧`、`∨` |
| `x' = e` | `σ'.x = e` |
| `nondet v = S.oneOf()` | `∃ v ∈ S, …` |
| action の中の `if c A else B` | `(c ∧ A) ∨ (¬c ∧ B)` |
| `match` | `match`。真偽値を返す `match` は `Bool` を返す `match` にして、`= true` と比べる。`Prop` を返す `match` は、Lean が決定可能性を推論できないため |
| `S.map(f)`、`S.filter(p)`、`S.forall(p)`、`S.exists(p)` | `Finset.image`、`Finset.filter`、`∀ x ∈ S, …`、`∃ x ∈ S, …` |
| `S.size()` | `(S.card : Int)` |
| `a / b`、`a % b` | `Int.tdiv a b`、`Int.tmod a b`（0 の方向へ切り捨てる。`b ≠ 0` を定義されている条件にする） |
| `Map(k -> v, …)`、`m.keys()`、`m.get(k)`、`m.put(k, v)`、`m.set(k, v)` | `QMap.ofList […]`、`QMap.keys m`、`QMap.get m k`、`QMap.put m k v` |
| 不変条件（主モジュールの `bool` 型の `val`） | `def <名前> (σ : State) : Prop` と命題 `<名前>_stmt : Prop := ∀ σ, Reachable σ → <名前> σ` |

集合の演算と `nondet` の束縛変数は、Quint の名前をそのまま使います。ただし、束縛変数と同じ名前が集合の式に出てくるときは、Lean の `∀ x ∈ S, …` では `S` が束縛の内側に入るので、束縛変数を `ξ` などの Quint の名前にならない名前に替えます。定義の名前を集合の演算に渡したとき（`S.forall(p)`）も、`∀ ξ ∈ S, p ξ` と訳します。

`Reachable` は、初期状態から何手進んでも成り立つ形で、手数の上限を持ちません。

```lean
inductive Reachable : State → Prop
  | init {σ : State} : Init σ → Reachable σ
  | step {σ σ' : State} : Reachable σ → Next σ σ' → Reachable σ'
```

不変条件は、主モジュールの `val` のうち型が `bool` のもの全部です。中間表現から取るので、`.qnt` に不変条件を足せば命題も増え、証明がなければ証明の検査が落ちます。補助の真偽値を `val` で書くと不変条件に数えられるので、補助は `def` か `pure val` で書きます。

生成する名前は Quint の名前をそのまま使います（Lean の予約語は `«»` で囲む）。変換器が足す名前は `State`、`Init`、`Next`、`Reachable`、`QMap`、`<名前>_stmt`、`<名前>_defined`、`Init_exists_stmt` で、中間表現の id は名前に使いません。`.qnt` の別の場所を直しても、変わらない定義の名前と形は変わりません。定義は、使う定義が先に来るように並べ直します（中間表現の宣言の順は依存の順ではないため）。

### 集合と写像の表し方

集合は `Finset`、写像は `Finmap` に決めました。試作は次の3つのファイルで、どれも `lake env lean` で通しました。

- `Finset` と、写像を鍵と値の組のリストで表した形で、`EDGE_WEIGHTS`（写像の鍵の集合を値に写した集合）の全順序の性質を `decide` で確かめた。
- `Finset` と `Finmap` で、同じ全順序の性質と、並びの違う2つの写像が等しいことを `decide` で確かめ、`Finmap` を欄に持つ構造体に `DecidableEq` を導出した。ファイル全体の検査は約10秒だった。
- 写像を使わない小さなモデルで、`Next`（`∃ x ∈ Finset.filter …` を含む）が `decide` で判定できることと、`Reachable` の帰納法の証明を確かめた。

どの試作でも、公理は Lean の標準の3つだけでした。そのうえで、候補を次のように比べました。集合も写像も `List` の上に自前で作る案は、試作せず、等しさの意味から外しました。

| 候補 | 結果 |
| --- | --- |
| 集合も写像も `List` の上に自前で作る | 等しさが並びで決まり、Quint の集合や写像の等しさ（要素の集まりが同じなら等しい）と合わない。等しさを別に定義すると、`decide` と証明の補題を自前で揃えることになる |
| 集合は `Finset`、写像は鍵と値の組の `List` | 全順序の性質は `decide` で通った。ただし写像の等しさが並びで決まるので、状態に写像を持つモデルで `σ'.m = e` が Quint と違う意味になる |
| 集合は `Finset`、写像は `Finmap`（採用） | どちらも等しさが要素の集まりで決まり、Quint と同じ意味になる。`decide` がカーネルの計算で通る。mathlib はすでに Aeneas の依存として入っている |

### 部分関数と、定義されている条件（`_defined`）

Quint では、写像にない鍵の `get` や 0 での割り算は実行時のエラーになります。Lean の `QMap.get` は鍵がないときに既定の値を返す全域の関数ですが、そのまま使うと、Quint ではエラーになる式についての命題まで成り立ってしまいます。

そこで変換器は、式ごとに「Quint がエラーなしに評価できる条件」も作ります。

- `m.get(k)` と `m.set(k, v)` は `k ∈ QMap.keys m`、`a / b` と `a % b` は `b ≠ 0` を条件にします。
- 条件は、`and`、`or`、`implies`、`if` では Quint の評価の順に合わせます。`a and b` の `b` の条件は、`a` が成り立つときだけ要ります。集合の演算では、集合のどの要素についても要ります。Quint の評価器は、`forall` と `exists` を結果の決まった要素で打ち切りますが、要素を評価する順は決まっていないので、どの順でもエラーにならない条件にしています。そのため、ある要素でだけエラーになる述語を量化すると、Lean の条件は Quint より厳しくなり、Quint が実行した遷移が `Next` に入らないことがあります。そのときは実行記録の照合が `Next` の検査で落ちるので、黙って意味が変わることはありません。
- action では、条件をその場で `∧` に入れます。条件が成り立たない遷移は `Next` に入りません。
- 条件のある定義には、同じ引数を取る `<名前>_defined` を生成し、使う側の条件に入れます。
- 条件のある不変条件の命題は `∀ σ, Reachable σ → <名前>_defined σ ∧ <名前> σ` になります。`value_rules.qnt` では `edgeOrderIsTotal` と `valueRulesInvariant` が当たります（`EDGE_WEIGHTS` が `get` を使うため）。

実行記録の照合でも、記録した値が真なら `<名前>_defined σ ∧ <名前> σ`、偽なら `<名前>_defined σ ∧ ¬<名前> σ` を確かめます。

### 整数

整数は上限のない `Int` にし、Apalache（`quint verify`）の意味に合わせます。割り算と余りは、0 の方向へ切り捨てる `Int.tdiv` と `Int.tmod` に訳します。Lean の `Int` の `/` と `%` は Euclid の割り算（余りは常に 0 以上）で、負の数で結果が違うためです。

Quint 0.32.0 で、`-3 / 2 == -2`（Euclid）と `-3 / 2 == -1`（切り捨て）を不変条件にして確かめたところ、`quint verify` は前者で違反を見つけ、後者で違反を見つけませんでした。`quint run` も前者で違反を見つけました。シミュレーターも Apalache も切り捨てです。`value_rules.qnt` は負の数を割りません。

### 定数（`const`）の扱い

`const` は値を固定して訳すことにし、宣言だけの `const` を持つモジュールは対応しない構文として拒みます。値を固定したモジュール（`import M(N = 3).*` など）を対象にすれば、Quint の flatten が定数を値の定義に置き換えるので、そのまま訳せます。

∀ で受ける形にしないのは、Quint の検査（シミュレーション、Apalache、実行記録の照合）が、どれも決めた値の定数でしか動かないためです。小さい定数で有界に検査したモデルの不変条件を ∀ で受けると、Quint が確かめていない値まで含む、より強い命題になり、成り立たないことがあります。値を固定すれば、Lean の命題は Quint が確かめたものと同じ範囲の主張になります。どの値でも成り立つことを示したいときは、生成した命題とは別に、定数を引数に取る定理を手で書きます。

`value_rules.qnt` には `const` がありません。`SHAPES`、`MAX_RETRIES_SAMPLES` などの表は `pure val` で、値の決まった定義としてそのまま訳します。

上限のない `Int` と上限のない手数で訳すので、Quint が `--max-steps` の範囲でしか確かめていない不変条件は、Lean では証明できないことがあります。そのときは、モデルの側で不変条件が手数によらずに成り立つように直します。

### 対応しない構文

変換器は、表にない構文に出会うと、黙って訳さずに、構文と場所（`ファイル:行:列（定義 X の中）`）を示して失敗します。試験は `crates/quint-lean/tests/unsupported.rs` にあります。

| 構文 | 理由 |
| --- | --- |
| 集合の `fold` | 順番によらない演算であることの証明が要る。対象の `.qnt` で使っていない |
| 時相の性質（`temporal`） | Lean で実行の列の意味論を組む必要がある |
| レコード、リスト（`List`、`foldl` など） | 対象の `.qnt` で使っていない。次に対応する（後述） |
| 宣言だけの `const` | 値を固定して訳す（前の節） |
| 多相の定義（型変数）、要素が1つのタプル、`ipow` | 対象の `.qnt` で使っていない |
| 集合の演算の引数の外の `lambda`、`let` で定義する演算子、再帰する定義 | Lean の項にそのまま写せない |
| action の `then`、`reps`、`expect`、`fail`、`assert`、`next` | テストの記述で、遷移関係ではない |
| `init` と `step` の両方から使う action、`init` の中で今の状態を読むこと | `Init` と `Next` の形に分けられない |

`init`、`step`、不変条件のどれからもたどれない定義は訳しません。テストの `run` もこれに当たります。時相の性質だけは、たどれなくても確かめるべき性質なので、主モジュールにあれば失敗します。

fraktor-rs の `.qnt` での使用頻度から、対応する順番の目安は、レコード、`Set` と `nondet`/`oneOf`、リストと `foldl`、`Map`、和型と `match`、集合の `fold` です。この PR では `value_rules.qnt` が使う `Set`、`nondet`/`oneOf`、`Map`、和型と `match` に対応しました。

## 3つの検査の動かし方

```sh
mise run quint-lean generate   # 生成物を書き直す
mise run quint-lean check      # 同期の検査
mise run lean-build            # 証明の検査（Lean のライブラリ全体のビルドに含まれる）
mise run quint-lean itf        # 訳の正しさの検査（先に lean-build が要る）
```

### 同期

`check` は、`quint compile` と `quint parse` を流して生成し直し、コミット済みの生成物と1文字でも違えば失敗します。生成物の先頭の `-- quint <版>` の行には、生成に使った Quint の版を書きます。Quint の版は `mise.toml` で固定しています。実行環境の `quint` の版が生成物の版と違うときは、版が違うと名指しで失敗します。中間表現の形は Quint の版で変わりうるので、版を上げたら生成し直して差分を確かめます。

### 訳の正しさ

`itf` は、モデルを包む記録用のモジュールを作り、`quint run` で実行記録（ITF）を書き出します。記録用のモジュールは、各手で `step` を実行しながら、各不変条件の手の前の値を、真偽値の状態変数 `lean_probe_<名前>` に記録します。不変条件の期待する真偽は、こうして Quint の評価器から取ります。変換器の訳からは取りません。

実行記録の各状態は、変換器と同じ表（`crates/quint-lean/src/itf.rs`）で Lean の値にします。整数（`{"#bigint": "…"}`）は `Int`、文字列は `String`、真偽値は `Bool`、集合（`#set`）は `Finset`、写像（`#map`）は `QMap.ofList`、タプル（`#tup`）は `Prod`、和型（`tag` と `value`）は構成子です。そのうえで、次を `decide` で確かめる Lean のファイルを `target/quint-lean/ValueRules/ValueRulesItf.lean` に書き、`lake env lean` に通します。

- 最初の状態が `Init` を満たす（`Init` が満たせないと、不変条件の証明は何でも通るため）
- 各手が `Next` を満たす
- 各状態の各不変条件の真偽が、Quint の記録と一致する。最後の状態の値は記録にないので、`quint run` に `--invariants` で全部の不変条件を渡し、Quint が全部の状態で成り立つと確かめた実行でだけ、最後の状態でも Lean の不変条件が真であることを確かめる

種は 1〜5 の5つで、手数は 12 です（`xtask/src/quint_lean.rs` の `SEEDS` と `MAX_STEPS`）。実行記録は5本、状態は65、Lean の検査は715件（`Init` 5、`Next` 60、不変条件の真偽 650）になり、手元で約30秒かかりました。`quint run` が実行時のエラーで止まっても、そこまでの実行記録が書かれていれば照合します。#52 で、`resolveMaxRetries` の `get` を写像にない鍵に替えた写しで確かめたところ、Quint はエラーの手前の状態までの実行記録を書き、照合はそれで通りました。Lean の `Next` は、鍵があることを条件にしているので、その遷移を含みません。

### 証明

`lake build` が `Generated/ValueRulesObligations.lean` を検査します。`#check_quint_proofs` は、一覧のどの命題にも、その命題を型に持つ定理があることと、その定理が `propext`、`Classical.choice`、`Quot.sound` のほかの公理に頼らないことを確かめます。`sorry` は公理 `sorryAx` になるので、これで落ちます。一覧は中間表現の不変条件から生成するので、`.qnt` に不変条件を足して証明を書かなければ、「`<名前>_stmt` を型に持つ定理がない」で落ちます。

一覧には、不変条件の命題のほかに `Init_exists_stmt`（初期状態がある）も入ります。初期状態がなければ到達できる状態もなく、不変条件の命題はどれも中身なしに成り立つためです。

`value_rules.qnt` で証明した命題は次のとおりです。

| 命題 | 定理 | 証明の方法 |
| --- | --- | --- |
| `Init_exists_stmt` | `init_exists` | `init` の代入どおりの状態を作り、`decide` |
| `shapeMappingIsBijective_stmt` | `shapeMappingIsBijective_holds` | 状態を読まないので、定義を開いて `decide` |
| `namesAreDistinct_stmt` | `namesAreDistinct_holds` | 同上 |
| `timeUnitsAreConsistent_stmt` | `timeUnitsAreConsistent_holds` | 同上 |
| `edgeOrderIsTotal_stmt` | `edgeOrderIsTotal_holds` | 同上（定義されている条件も `decide`） |
| `edgeOrderIsAscending_stmt` | `edgeOrderIsAscending_holds` | 同上 |
| `terminalHandlersComeFromTerminalShapes_stmt` | `terminalHandlersComeFromTerminalShapes_holds` | `Reachable` の帰納法。`resolveShape` は選んだ Shape ごとに `decide`、ほかの action は綴りと handler を書かない |
| `totalAttemptsIncludeFirstRun_stmt` | `totalAttemptsIncludeFirstRun_holds` | 帰納法。`resolveMaxRetries` が書く値を、表の鍵についての `∀ k ∈ 鍵の集合` にして `decide` |
| `totalAttemptsAtMostTwoPow32_stmt` | `totalAttemptsAtMostTwoPow32_holds` | 同上 |
| `timeoutMillisFitInU64_stmt` | `timeoutMillisFitInU64_holds` | 帰納法。`resolveTimeout` が書く値を、表の鍵についての `∀ k ∈ 鍵の集合` にして `decide` |
| `nodeTypeOverridesShape_stmt` | `nodeTypeOverridesShape_holds` | 純粋規則は全 9 種の `Shape` × 標本を `decide`、状態部は帰納法で `resolveNodeHandler` の `type_text` 非空／空を場合分け |
| `valueRulesInvariant_stmt` | `valueRulesInvariant_holds` | 構成要素の証明をまとめる |

### 帰納的な強化

証明の途中で、より強い帰納的な不変条件が要るときは、Lean にだけ書かず、`.qnt` に不変条件として書き、`quint verify --inductive-invariant <名前>` で帰納的であることを確かめてから Lean に持ち込みます。振る舞いの正本を Quint に保つためです。足した不変条件は、ほかの不変条件と同じく命題が生成され、証明の検査の一覧に入ります。

`value_rules.qnt` では強化は要りませんでした。どの不変条件も、そのままで帰納的でした。各 action が書く欄は表の値から決まり、書かない欄は前の状態のままだからです。なお、`quint verify --inductive-invariant valueRulesInvariant` は、Apalache が「`handler_text` を代入の前に使った」と止まり、確かめられませんでした。Apalache は帰納的な不変条件を初期状態としても使うので、すべての状態変数を `x == e` か `x.in(S)` の形で先に縛る必要があり、`valueRulesInvariant` はそうなっていないためです。強化が要るモデルでは、状態変数を縛る条件も含めて不変条件を書きます。

## 証明の書き方

証明の書き方は [aeneas-guide.md](aeneas-guide.md) の決まりに従います。冒頭に翻訳元の `.qnt` を書くこと、`omega` と `simp_all` を避けること、生成物の名前を並べた大きな `simp only` を書かないことなども、そこで決めています。Quint から生成した命題に特有のことは次のとおりです。

有限の表や集合の性質は、`∀ k ∈ 鍵の集合, …` の形に直して `decide` で確かめます。ゴールに状態の変数が残っていると `decide` は使えないので、代入の等式で書き換え、状態に依存する仮説を `clear` してから `revert` します。

## 負の対照

3つの検査が落とすべきものを落とすことは、次で確かめます。リポジトリの写しを1か所ずつ壊し、検査が期待した理由で落ちることを見ます。issue の完了条件の4つに、Quint の版の食い違いを足しています。壊さない写しで3つとも通ることも先に確かめます。

```sh
mise run lean-build        # Lean の依存を用意する
mise run test-quint-lean   # cargo xtask quint-lean controls
```

| 壊し方 | 落ちる検査と理由 |
| --- | --- |
| 生成物を手で書き換える（`totalAttempts` の `+ 1` を `+ 2` に） | 同期。「.qnt と同期していない」 |
| 生成物の `-- quint <版>` の行を別の版にする | 同期。「quint 0.0.1 で生成されているが、今の quint は …」 |
| 変換器の訳を崩す（`any` を `∧` と訳す） | 訳の正しさ。実行記録の最初の手 `Next t0_s0 t0_s1` が偽になる |
| 証明の1つ（`namesAreDistinct_holds`）を `sorry` にする | 証明。「決めた公理の外のものに頼る: [sorryAx]」 |
| `.qnt` に不変条件を1つ足し、証明を書かない | 証明。「`totalAttemptsAreNotZero_stmt` を型に持つ定理がない」 |

写しは `.lake` を持たないので、写しの Lean は `cargo xtask quint-lean standalone` と同じ処理で1つのファイルにまとめ、リポジトリの `verification/lean` で `lake env lean` に通します。`Proved.lean` は定義、証明、証明の検査をまとめたもので、`Itf.lean` は定義と実行記録の照合をまとめたものです。訳を崩す対照だけは、崩した変換器で訳す必要があるので、写しの xtask をビルドして動かします（ビルドの置き場所は `target/quint-lean-controls`）。

## 変異の検査

`.qnt` の変異（`models/attractor/value_rules.mutants.json`。`mise run mutate-model` と同じ一覧）を1つずつ当て、Lean に訳し直して、証明か実行記録の照合のどちらかが落ちるかを確かめます。

```sh
mise run lean-build
mise run quint-lean-mutants
```

週1回の検査（`verification-weekly.yml` の `Lean from scratch`）で動きます。手元で5〜7分かかり、毎回の CI の `Lean proofs`（Lean の検査が動いた main の run で約5分）より長いので、毎回の CI には載せていません。

変異を当てると Lean の定義も生成し直すので、実行記録の照合は変異したモデルどうしで比べることになり、ふつうは通ります。不変条件を壊す変異は証明で捕まります。不変条件を壊さない変異（`violated_invariants` が空のもの）は Lean の側では捕まらなくてよく、MBT が捕まえます。不変条件を壊す変異が証明も照合も通ったときだけ失敗にします。

#52 で流したときは、11の変異のうち、不変条件を壊す9つがすべて、壊した不変条件の証明で落ちました（`house-maps-to-tool` は `shapeMappingIsBijective_holds`、`timeout-overflow-ignored` は `timeoutMillisFitInU64_holds` など）。不変条件を壊さない `parallelogram-capitalized` と `timeout-fits-exclusive` は、証明も照合も通りました。実行記録の照合で落ちた変異はありません。

## 新しい .qnt を対象に足す手順

1. `.qnt` が、表にある構文だけを使っていることを確かめます。`xtask/src/quint_lean.rs` の `SPECS` に、`.qnt` のパスと Lean の名前（`ValueRules` など）を足します。
2. `mise run quint-lean generate` で生成物を作ります。対応しない構文があれば、構文と場所が出ます。モデルを書き換えるか、変換器を広げます。
3. `verification/lean/FraktoryVerification/Quint/<名前>.lean` に証明を書きます。冒頭に翻訳元の `.qnt` を書き、`Gen.<不変条件>_stmt` と `Gen.Init_exists_stmt` を型に持つ定理を置きます。
4. `verification/lean/FraktoryVerification.lean` に `import FraktoryVerification.Quint.Generated.<名前>Obligations` を足します。
5. `mise run lean-build` と `mise run quint-lean itf` が通ることを確かめます。
6. 変異の一覧があれば、`cargo xtask quint-lean mutants <一覧>` を一覧ごとに1回ずつ流すように、`mise.toml` の `quint-lean-mutants` タスクの `run` に行を足します。1回の実行が読む一覧は1つだけです。
7. CI の `Lean proofs` のジョブの変更の判定（`.github/workflows/ci.yml`）が、その `.qnt` の置き場所を見ていることを確かめます。

## CI

検査は `ci.yml` の `Lean proofs` のジョブで動き、`Fraktory CI Gate` の必須の検査に含まれます。ジョブは、`models/`、`crates/quint-lean/`、`xtask/`、`.github/actions/quint-evaluator/` が変わったときにも動くようにしました（ほかの置き場所は [lean-verification.md](lean-verification.md) の「CI」）。順番は、同期の検査、Aeneas の生成物の検査、`lake build`（証明の検査を含む）、訳の正しさの検査です。Quint と Quint の Rust の評価器は、このジョブで入れます。

負の対照と変異の検査は、時間がかかるので毎回の CI には載せていません。

## 次の段: 実装との合流

この PR は Quint の命題への翻訳までです。次の段では、Aeneas が Rust から生成した実装のモデルが、生成した命題を満たすことを示します。そのとき、実装の状態から Quint の `State` への写像（抽象化の関数）が要ります。置き場所と書き方は次の方針にします（まだ実装していません）。

- 抽象化の関数は、Lean で手で書き、実装ごとに `verification/lean/FraktoryVerification/Refinement/<名前>.lean` に置きます。生成物（Quint の `Gen` と Aeneas の `Generated`）のどちらにも書き足しません。どちらも生成し直すと消えるためです。
- 形は `abs : <Aeneas が生成した実装の状態の型> → Quint.<名前>.Gen.State` の全域の関数にします。実装の値が Quint の状態に対応しないことがあるなら、対応する条件を別の述語に分け、`abs` の前提にします。
- 示す性質は、`Init` と `Next` に沿った模倣です。実装の初期化が `Ok s` を返すなら `Init (abs s)`、実装の1手が `Ok t` を返すなら `Next (abs s) (abs t)` が成り立つこと、と書きます。不変条件は、生成した命題の証明を `abs` で引き戻して使います。
- 実装の関数と Quint の action の対応（どの関数がどの action に当たるか）は、証明のファイルの冒頭に表で書きます。
