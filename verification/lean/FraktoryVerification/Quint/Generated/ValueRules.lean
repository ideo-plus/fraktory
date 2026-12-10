-- 生成物。手で直さない。Quint の定義と、証明する命題。
-- 翻訳元: models/attractor/value_rules.qnt
-- 生成: cargo xtask quint-lean generate
-- quint 0.35.0
module
public import Mathlib.Data.Finmap
public import Mathlib.Data.Finset.Card
public import Mathlib.Data.Finset.Image

@[expose] public section

set_option linter.unusedVariables false
set_option linter.dupNamespace false
set_option synthInstance.maxSize 512

namespace Quint.ValueRules.Gen

/-- Quint の Map。鍵と値の組の集まりが同じなら等しい。 -/
abbrev QMap (K V : Type) := Finmap (fun _ : K => V)

/-- `Map(k1 -> v1, ...)`。同じ鍵が2回あれば、Quint と同じく後の値を取る（`List.toFinmap` は前の値を取るので、逆順に渡す）。 -/
def QMap.ofList {K V : Type} [DecidableEq K] (entries : List (K × V)) : QMap K V :=
  List.toFinmap (entries.reverse.map fun entry => ⟨entry.1, entry.2⟩)

/-- `m.keys()`。 -/
def QMap.keys {K V : Type} (m : QMap K V) : Finset K :=
  Finmap.keys m

/-- `m.get(k)`。鍵がないときの値は使わない。使う式には、鍵があることを `_defined` の条件で付ける。 -/
def QMap.get {K V : Type} [DecidableEq K] [Inhabited V] (m : QMap K V) (k : K) : V :=
  (Finmap.lookup k m).getD default

/-- `m.put(k, v)` と `m.set(k, v)`。`set` は鍵があることを `_defined` の条件で付ける。 -/
def QMap.put {K V : Type} [DecidableEq K] (m : QMap K V) (k : K) (v : V) : QMap K V :=
  Finmap.insert k v m

/-- `l[i]`。範囲外のときの値は使わない。使う式には `0 ≤ i ∧ i < (l.length : Int)` を `_defined` の条件で付ける。 -/
def QList.nth {α : Type} [Inhabited α] (l : List α) (i : Int) : α :=
  l.getD i.toNat default

/-- `l.indices()`。`0` から `l.length - 1` までの整数の集合。 -/
def QList.indices {α : Type} (l : List α) : Finset Int :=
  ((List.range l.length).map fun n : Nat => (n : Int)).toFinset

/-- `l.foldl(init, f)` の各要素で定義条件 `p acc x` が成り立つこと。 -/
def QList.foldlDefined {α β : Type} (l : List α) (init : β) (f : β → α → β) (p : β → α → Prop) : Prop :=
  match l with
  | [] => True
  | x :: xs => p init x ∧ QList.foldlDefined xs (f init x) f p

instance {α β : Type} (l : List α) (init : β) (f : β → α → β) (p : β → α → Prop)
    [∀ acc x, Decidable (p acc x)] : Decidable (QList.foldlDefined l init f p) := by
  induction l generalizing init with
  | nil => unfold QList.foldlDefined; infer_instance
  | cons x xs ih => unfold QList.foldlDefined; infer_instance

/-- `a.to(b)`。`a` 以上 `b` 以下の整数の集合。 -/
def QInt.range (a b : Int) : Finset Int :=
  if a ≤ b then ((List.range ((b - a).toNat + 1)).map fun n : Nat => a + (n : Int)).toFinset else ∅

theorem QInt.mem_range {x a b : Int} : x ∈ QInt.range a b ↔ a ≤ x ∧ x ≤ b := by
  unfold QInt.range
  split
  · rename_i hab
    rw [List.mem_toFinset, List.mem_map]
    constructor
    · rintro ⟨n, hn, rfl⟩
      rw [List.mem_range] at hn
      have hsub : (0 : Int) ≤ b - a := Int.sub_nonneg.mpr hab
      have hle : (n : Int) ≤ b - a := by
        have h1 : n ≤ (b - a).toNat := Nat.le_of_lt_succ hn
        have h2 : (n : Int) ≤ ((b - a).toNat : Int) := Int.ofNat_le.mpr h1
        rw [Int.toNat_of_nonneg hsub] at h2
        exact h2
      exact ⟨Int.le_add_of_nonneg_right (Int.natCast_nonneg n), Int.add_le_of_le_sub_left hle⟩
    · rintro ⟨hax, hxb⟩
      refine ⟨(x - a).toNat, ?_, ?_⟩
      · rw [List.mem_range]
        have h1 : x - a ≤ b - a := Int.sub_le_sub_right hxb a
        have h2 : (x - a).toNat ≤ (b - a).toNat := Int.toNat_le_toNat h1
        exact Nat.lt_succ_of_le h2
      · rw [Int.toNat_of_nonneg (Int.sub_nonneg.mpr hax), Int.add_comm, Int.sub_add_cancel]
  · rename_i hab
    constructor
    · intro hx
      exact False.elim (Finset.notMem_empty x hx)
    · rintro ⟨hax, hxb⟩
      exact False.elim (hab (Int.le_trans hax hxb))

instance (x a b : Int) : Decidable (x ∈ QInt.range a b) :=
  decidable_of_iff (a ≤ x ∧ x ≤ b) QInt.mem_range.symm

inductive Shape where
  | Mdiamond
  | Msquare
  | Box
  | Hexagon
  | Diamond
  | Component
  | Tripleoctagon
  | Parallelogram
  | House
  deriving DecidableEq, Inhabited

inductive BuiltInHandlerType where
  | Start
  | Exit
  | Codergen
  | WaitHuman
  | Conditional
  | Parallel
  | ParallelFanIn
  | Tool
  | StackManagerLoop
  deriving DecidableEq, Inhabited

inductive TimeUnit where
  | Millisecond
  | Second
  | Minute
  | Hour
  | Day
  deriving DecidableEq, Inhabited

inductive EdgeOrder where
  | Less
  | Equal
  | Greater
  deriving DecidableEq, Inhabited

/-- Quint の状態変数。 -/
structure State where
  shape_text : String
  handler_text : String
  total_attempts : Int
  timeout_millis_low : Int
  timeout_millis_high : Int
  edge_order : String
  node_type_text : String
  resolved_node_handler : String
  deriving DecidableEq

def init (σ' : State) : Prop :=
  (σ'.shape_text = "") ∧ (σ'.handler_text = "") ∧ (σ'.total_attempts = (-(1 : Int))) ∧ (σ'.timeout_millis_low = (0 : Int)) ∧ (σ'.timeout_millis_high = (0 : Int)) ∧ (σ'.edge_order = "") ∧ (σ'.node_type_text = "") ∧ (σ'.resolved_node_handler = "")

instance (σ' : State) : Decidable (init σ') := by
  unfold init; infer_instance

def SHAPES : Finset Shape :=
  ({Shape.Mdiamond, Shape.Msquare, Shape.Box, Shape.Hexagon, Shape.Diamond, Shape.Component, Shape.Tripleoctagon, Shape.Parallelogram, Shape.House} : Finset Shape)

def shapeName (s : Shape) : String :=
  match s with | Shape.Mdiamond => "Mdiamond" | Shape.Msquare => "Msquare" | Shape.Box => "box" | Shape.Hexagon => "hexagon" | Shape.Diamond => "diamond" | Shape.Component => "component" | Shape.Tripleoctagon => "tripleoctagon" | Shape.Parallelogram => "parallelogram" | Shape.House => "house"

def builtInHandlerName (h : BuiltInHandlerType) : String :=
  match h with | BuiltInHandlerType.Start => "start" | BuiltInHandlerType.Exit => "exit" | BuiltInHandlerType.Codergen => "codergen" | BuiltInHandlerType.WaitHuman => "wait.human" | BuiltInHandlerType.Conditional => "conditional" | BuiltInHandlerType.Parallel => "parallel" | BuiltInHandlerType.ParallelFanIn => "parallel.fan_in" | BuiltInHandlerType.Tool => "tool" | BuiltInHandlerType.StackManagerLoop => "stack.manager_loop"

def handlerTypeOfShape (s : Shape) : BuiltInHandlerType :=
  match s with | Shape.Mdiamond => BuiltInHandlerType.Start | Shape.Msquare => BuiltInHandlerType.Exit | Shape.Box => BuiltInHandlerType.Codergen | Shape.Hexagon => BuiltInHandlerType.WaitHuman | Shape.Diamond => BuiltInHandlerType.Conditional | Shape.Component => BuiltInHandlerType.Parallel | Shape.Tripleoctagon => BuiltInHandlerType.ParallelFanIn | Shape.Parallelogram => BuiltInHandlerType.Tool | Shape.House => BuiltInHandlerType.StackManagerLoop

def resolveShape (σ σ' : State) : Prop :=
  (σ'.total_attempts = σ.total_attempts) ∧ (σ'.timeout_millis_low = σ.timeout_millis_low) ∧ (σ'.timeout_millis_high = σ.timeout_millis_high) ∧ (σ'.edge_order = σ.edge_order) ∧ (σ'.node_type_text = σ.node_type_text) ∧ (σ'.resolved_node_handler = σ.resolved_node_handler) ∧ (∃ name ∈ (Finset.image (fun ξ => shapeName ξ) SHAPES), (σ'.shape_text = name) ∧ (∃ s ∈ (Finset.filter (fun candidate => (shapeName candidate) = name) SHAPES), σ'.handler_text = (builtInHandlerName (handlerTypeOfShape s))))

instance (σ σ' : State) : Decidable (resolveShape σ σ') := by
  unfold resolveShape; infer_instance

def MAX_RETRIES_SAMPLES : QMap String Int :=
  (QMap.ofList [("0", (0 : Int)), ("1", (1 : Int)), ("2", (2 : Int)), ("3", (3 : Int)), ("4294967294", (4294967294 : Int)), ("4294967295", (4294967295 : Int))] : QMap String Int)

def totalAttempts (retries : Int) : Int :=
  retries + (1 : Int)

def resolveMaxRetries (σ σ' : State) : Prop :=
  (σ'.shape_text = σ.shape_text) ∧ (σ'.handler_text = σ.handler_text) ∧ (σ'.timeout_millis_low = σ.timeout_millis_low) ∧ (σ'.timeout_millis_high = σ.timeout_millis_high) ∧ (σ'.edge_order = σ.edge_order) ∧ (σ'.node_type_text = σ.node_type_text) ∧ (σ'.resolved_node_handler = σ.resolved_node_handler) ∧ (∃ retries_text ∈ (QMap.keys MAX_RETRIES_SAMPLES), (retries_text ∈ QMap.keys MAX_RETRIES_SAMPLES) ∧ (σ'.total_attempts = (totalAttempts (QMap.get MAX_RETRIES_SAMPLES retries_text))))

instance (σ σ' : State) : Decidable (resolveMaxRetries σ σ') := by
  unfold resolveMaxRetries; infer_instance

def TIMEOUT_SAMPLES : QMap String (Int × Int × TimeUnit) :=
  (QMap.ofList [("1ms", ((0 : Int), (1 : Int), TimeUnit.Millisecond)), ("1000ms", ((0 : Int), (1000 : Int), TimeUnit.Millisecond)), ("18446744073709551615ms", ((4294967295 : Int), (4294967295 : Int), TimeUnit.Millisecond)), ("18446744073709551616ms", ((4294967296 : Int), (0 : Int), TimeUnit.Millisecond)), ("1s", ((0 : Int), (1 : Int), TimeUnit.Second)), ("60s", ((0 : Int), (60 : Int), TimeUnit.Second)), ("18446744073709551s", ((4294967 : Int), (1271310319 : Int), TimeUnit.Second)), ("18446744073709552s", ((4294967 : Int), (1271310320 : Int), TimeUnit.Second)), ("1m", ((0 : Int), (1 : Int), TimeUnit.Minute)), ("307445734561825m", ((71582 : Int), (3385579553 : Int), TimeUnit.Minute)), ("307445734561826m", ((71582 : Int), (3385579554 : Int), TimeUnit.Minute)), ("1h", ((0 : Int), (1 : Int), TimeUnit.Hour)), ("24h", ((0 : Int), (24 : Int), TimeUnit.Hour)), ("5124095576030h", ((1193 : Int), (199591902 : Int), TimeUnit.Hour)), ("5124095576031h", ((1193 : Int), (199591903 : Int), TimeUnit.Hour)), ("1d", ((0 : Int), (1 : Int), TimeUnit.Day)), ("213503982334d", ((49 : Int), (3050584830 : Int), TimeUnit.Day)), ("213503982335d", ((49 : Int), (3050584831 : Int), TimeUnit.Day))] : QMap String (Int × Int × TimeUnit))

def unitMillis (u : TimeUnit) : Int :=
  match u with | TimeUnit.Millisecond => (1 : Int) | TimeUnit.Second => (1000 : Int) | TimeUnit.Minute => (60000 : Int) | TimeUnit.Hour => (3600000 : Int) | TimeUnit.Day => (86400000 : Int)

def WORD : Int :=
  (4294967296 : Int)

def millisWords (amountHigh : Int) (amountLow : Int) (u : TimeUnit) : (Int × Int) :=
  let lowProduct := amountLow * (unitMillis u); ((amountHigh * (unitMillis u)) + (Int.tdiv lowProduct WORD), Int.tmod lowProduct WORD)

/-- `millisWords` を Quint が実行時のエラーなしに評価できる条件。 -/
def millisWords_defined (amountHigh : Int) (amountLow : Int) (u : TimeUnit) : Prop :=
  let lowProduct := amountLow * (unitMillis u); WORD ≠ 0

instance (x₀ : Int) (x₁ : Int) (x₂ : TimeUnit) : Decidable (millisWords_defined x₀ x₁ x₂) := by
  unfold millisWords_defined; dsimp only; infer_instance

def U32_MAX : Int :=
  (4294967295 : Int)

def timeoutFits (millisHigh : Int) : Prop :=
  millisHigh ≤ U32_MAX

instance (x₀ : Int) : Decidable (timeoutFits x₀) := by
  unfold timeoutFits; infer_instance

def resolveTimeout (σ σ' : State) : Prop :=
  (σ'.shape_text = σ.shape_text) ∧ (σ'.handler_text = σ.handler_text) ∧ (σ'.total_attempts = σ.total_attempts) ∧ (σ'.edge_order = σ.edge_order) ∧ (σ'.node_type_text = σ.node_type_text) ∧ (σ'.resolved_node_handler = σ.resolved_node_handler) ∧ (∃ timeout_text ∈ (QMap.keys TIMEOUT_SAMPLES), (timeout_text ∈ QMap.keys TIMEOUT_SAMPLES) ∧ (let sample := QMap.get TIMEOUT_SAMPLES timeout_text; (millisWords_defined sample.1 sample.2.1 sample.2.2) ∧ (let millis := millisWords sample.1 sample.2.1 sample.2.2; ((timeoutFits millis.1) ∧ ((σ'.timeout_millis_low = millis.2) ∧ (σ'.timeout_millis_high = millis.1))) ∨ ((¬(timeoutFits millis.1)) ∧ ((σ'.timeout_millis_low = (-(1 : Int))) ∧ (σ'.timeout_millis_high = (-(1 : Int))))))))

instance (σ σ' : State) : Decidable (resolveTimeout σ σ') := by
  unfold resolveTimeout; dsimp only; infer_instance

def I64_MIN : Int :=
  (-(9223372036854775807 : Int)) - (1 : Int)

def EDGE_WEIGHT_SAMPLES : QMap String Int :=
  (QMap.ofList [("-9223372036854775808", I64_MIN), ("-1", (-(1 : Int))), ("0", (0 : Int)), ("1", (1 : Int)), ("42", (42 : Int)), ("9223372036854775807", (9223372036854775807 : Int))] : QMap String Int)

def edgeOrderName (o : EdgeOrder) : String :=
  match o with | EdgeOrder.Less => "less" | EdgeOrder.Equal => "equal" | EdgeOrder.Greater => "greater"

def compareWeights (left : Int) (right : Int) : EdgeOrder :=
  if left < right then EdgeOrder.Less else if left > right then EdgeOrder.Greater else EdgeOrder.Equal

def compareEdgeWeights (σ σ' : State) : Prop :=
  (σ'.shape_text = σ.shape_text) ∧ (σ'.handler_text = σ.handler_text) ∧ (σ'.total_attempts = σ.total_attempts) ∧ (σ'.timeout_millis_low = σ.timeout_millis_low) ∧ (σ'.timeout_millis_high = σ.timeout_millis_high) ∧ (σ'.node_type_text = σ.node_type_text) ∧ (σ'.resolved_node_handler = σ.resolved_node_handler) ∧ (∃ left_text ∈ (QMap.keys EDGE_WEIGHT_SAMPLES), ∃ right_text ∈ (QMap.keys EDGE_WEIGHT_SAMPLES), (left_text ∈ QMap.keys EDGE_WEIGHT_SAMPLES) ∧ (right_text ∈ QMap.keys EDGE_WEIGHT_SAMPLES) ∧ (σ'.edge_order = (edgeOrderName (compareWeights (QMap.get EDGE_WEIGHT_SAMPLES left_text) (QMap.get EDGE_WEIGHT_SAMPLES right_text)))))

instance (σ σ' : State) : Decidable (compareEdgeWeights σ σ') := by
  unfold compareEdgeWeights; infer_instance

def NODE_TYPE_SAMPLES : Finset String :=
  ({"", "tool", "custom.handler", " "} : Finset String)

def NODE_SHAPE_SAMPLES : QMap String Shape :=
  (QMap.ofList [("box", Shape.Box), ("diamond", Shape.Diamond), ("hexagon", Shape.Hexagon)] : QMap String Shape)

def resolveNodeHandlerName (nodeType : String) (s : Shape) : String :=
  if nodeType ≠ "" then nodeType else builtInHandlerName (handlerTypeOfShape s)

def resolveNodeHandler (σ σ' : State) : Prop :=
  (σ'.shape_text = σ.shape_text) ∧ (σ'.handler_text = σ.handler_text) ∧ (σ'.total_attempts = σ.total_attempts) ∧ (σ'.timeout_millis_low = σ.timeout_millis_low) ∧ (σ'.timeout_millis_high = σ.timeout_millis_high) ∧ (σ'.edge_order = σ.edge_order) ∧ (∃ type_text ∈ NODE_TYPE_SAMPLES, (σ'.node_type_text = type_text) ∧ (∃ shape_name ∈ (QMap.keys NODE_SHAPE_SAMPLES), (shape_name ∈ QMap.keys NODE_SHAPE_SAMPLES) ∧ (σ'.resolved_node_handler = (resolveNodeHandlerName type_text (QMap.get NODE_SHAPE_SAMPLES shape_name)))))

instance (σ σ' : State) : Decidable (resolveNodeHandler σ σ') := by
  unfold resolveNodeHandler; infer_instance

def step (σ σ' : State) : Prop :=
  (resolveShape σ σ') ∨ (resolveMaxRetries σ σ') ∨ (resolveTimeout σ σ') ∨ (compareEdgeWeights σ σ') ∨ (resolveNodeHandler σ σ')

instance (σ σ' : State) : Decidable (step σ σ') := by
  unfold step; infer_instance

def terminalHandlersComeFromTerminalShapes (σ : State) : Prop :=
  ((σ.handler_text = "start") ↔ (σ.shape_text = "Mdiamond")) ∧ ((σ.handler_text = "exit") ↔ (σ.shape_text = "Msquare"))

instance (σ : State) : Decidable (terminalHandlersComeFromTerminalShapes σ) := by
  unfold terminalHandlersComeFromTerminalShapes; infer_instance

def totalAttemptsIncludeFirstRun (σ : State) : Prop :=
  (σ.total_attempts = (-(1 : Int))) ∨ (σ.total_attempts ≥ (1 : Int))

instance (σ : State) : Decidable (totalAttemptsIncludeFirstRun σ) := by
  unfold totalAttemptsIncludeFirstRun; infer_instance

def totalAttemptsAtMostTwoPow32 (σ : State) : Prop :=
  σ.total_attempts ≤ WORD

instance (σ : State) : Decidable (totalAttemptsAtMostTwoPow32 σ) := by
  unfold totalAttemptsAtMostTwoPow32; infer_instance

def timeoutMillisFitInU64 (σ : State) : Prop :=
  ((σ.timeout_millis_low = (0 : Int)) ∧ (σ.timeout_millis_high = (0 : Int))) ∨ ((σ.timeout_millis_low = (-(1 : Int))) ∧ (σ.timeout_millis_high = (-(1 : Int)))) ∨ (((0 : Int) ≤ σ.timeout_millis_low) ∧ (σ.timeout_millis_low < WORD) ∧ ((0 : Int) ≤ σ.timeout_millis_high) ∧ (σ.timeout_millis_high < WORD) ∧ ((σ.timeout_millis_high > (0 : Int)) ∨ (σ.timeout_millis_low > (0 : Int))))

instance (σ : State) : Decidable (timeoutMillisFitInU64 σ) := by
  unfold timeoutMillisFitInU64; infer_instance

def shapeMappingIsBijective (σ : State) : Prop :=
  ((Finset.image (fun ξ => handlerTypeOfShape ξ) SHAPES).card : Int) = ((SHAPES).card : Int)

instance (σ : State) : Decidable (shapeMappingIsBijective σ) := by
  unfold shapeMappingIsBijective; infer_instance

def BUILT_IN_HANDLER_TYPES : Finset BuiltInHandlerType :=
  ({BuiltInHandlerType.Start, BuiltInHandlerType.Exit, BuiltInHandlerType.Codergen, BuiltInHandlerType.WaitHuman, BuiltInHandlerType.Conditional, BuiltInHandlerType.Parallel, BuiltInHandlerType.ParallelFanIn, BuiltInHandlerType.Tool, BuiltInHandlerType.StackManagerLoop} : Finset BuiltInHandlerType)

def namesAreDistinct (σ : State) : Prop :=
  (((Finset.image (fun ξ => shapeName ξ) SHAPES).card : Int) = (9 : Int)) ∧ (((Finset.image (fun ξ => builtInHandlerName ξ) BUILT_IN_HANDLER_TYPES).card : Int) = (9 : Int))

instance (σ : State) : Decidable (namesAreDistinct σ) := by
  unfold namesAreDistinct; infer_instance

def timeUnitsAreConsistent (σ : State) : Prop :=
  ((unitMillis TimeUnit.Millisecond) = (1 : Int)) ∧ ((unitMillis TimeUnit.Second) = ((1000 : Int) * (unitMillis TimeUnit.Millisecond))) ∧ ((unitMillis TimeUnit.Minute) = ((60 : Int) * (unitMillis TimeUnit.Second))) ∧ ((unitMillis TimeUnit.Hour) = ((60 : Int) * (unitMillis TimeUnit.Minute))) ∧ ((unitMillis TimeUnit.Day) = ((24 : Int) * (unitMillis TimeUnit.Hour)))

instance (σ : State) : Decidable (timeUnitsAreConsistent σ) := by
  unfold timeUnitsAreConsistent; infer_instance

def I64_MAX : Int :=
  (9223372036854775807 : Int)

def edgeOrderIsAscending (σ : State) : Prop :=
  ((compareWeights I64_MIN I64_MAX) = EdgeOrder.Less) ∧ ((compareWeights (-(1 : Int)) (0 : Int)) = EdgeOrder.Less)

instance (σ : State) : Decidable (edgeOrderIsAscending σ) := by
  unfold edgeOrderIsAscending; infer_instance

def EDGE_WEIGHTS : Finset Int :=
  Finset.image (fun text => QMap.get EDGE_WEIGHT_SAMPLES text) (QMap.keys EDGE_WEIGHT_SAMPLES)

/-- `EDGE_WEIGHTS` を Quint が実行時のエラーなしに評価できる条件。 -/
def EDGE_WEIGHTS_defined : Prop :=
  ∀ text ∈ (QMap.keys EDGE_WEIGHT_SAMPLES), text ∈ QMap.keys EDGE_WEIGHT_SAMPLES

instance : Decidable (EDGE_WEIGHTS_defined) := by
  unfold EDGE_WEIGHTS_defined; infer_instance

def edgeOrderIsTotal (σ : State) : Prop :=
  ∀ a ∈ EDGE_WEIGHTS, ∀ b ∈ EDGE_WEIGHTS, (((compareWeights a b) = EdgeOrder.Equal) ↔ (a = b)) ∧ (((compareWeights a b) = EdgeOrder.Less) ↔ ((compareWeights b a) = EdgeOrder.Greater)) ∧ (∀ c ∈ EDGE_WEIGHTS, (((compareWeights a b) = EdgeOrder.Less) ∧ ((compareWeights b c) = EdgeOrder.Less)) → ((compareWeights a c) = EdgeOrder.Less))

instance (σ : State) : Decidable (edgeOrderIsTotal σ) := by
  unfold edgeOrderIsTotal; infer_instance

/-- `edgeOrderIsTotal` を Quint が実行時のエラーなしに評価できる条件。 -/
def edgeOrderIsTotal_defined (σ : State) : Prop :=
  EDGE_WEIGHTS_defined ∧ (∀ a ∈ EDGE_WEIGHTS, EDGE_WEIGHTS_defined ∧ (∀ b ∈ EDGE_WEIGHTS, ((((compareWeights a b) = EdgeOrder.Equal) ↔ (a = b)) ∧ (((compareWeights a b) = EdgeOrder.Less) ↔ ((compareWeights b a) = EdgeOrder.Greater))) → EDGE_WEIGHTS_defined))

instance (σ : State) : Decidable (edgeOrderIsTotal_defined σ) := by
  unfold edgeOrderIsTotal_defined; infer_instance

def nodeTypeOverridesShape (σ : State) : Prop :=
  (∀ s ∈ SHAPES, ∀ t ∈ NODE_TYPE_SAMPLES, ((t ≠ "") → ((resolveNodeHandlerName t s) = t)) ∧ (¬(t ≠ "") → ((resolveNodeHandlerName t s) = (builtInHandlerName (handlerTypeOfShape s))))) ∧ ((σ.node_type_text ≠ "") → (σ.resolved_node_handler = σ.node_type_text)) ∧ (((σ.node_type_text = "") ∧ (σ.resolved_node_handler ≠ "")) → (σ.resolved_node_handler ∈ (Finset.image (fun ξ => builtInHandlerName ξ) BUILT_IN_HANDLER_TYPES)))

instance (σ : State) : Decidable (nodeTypeOverridesShape σ) := by
  unfold nodeTypeOverridesShape; infer_instance

def valueRulesInvariant (σ : State) : Prop :=
  (shapeMappingIsBijective σ) ∧ (namesAreDistinct σ) ∧ (terminalHandlersComeFromTerminalShapes σ) ∧ (totalAttemptsIncludeFirstRun σ) ∧ (totalAttemptsAtMostTwoPow32 σ) ∧ (timeUnitsAreConsistent σ) ∧ (timeoutMillisFitInU64 σ) ∧ (edgeOrderIsTotal σ) ∧ (edgeOrderIsAscending σ) ∧ (nodeTypeOverridesShape σ)

instance (σ : State) : Decidable (valueRulesInvariant σ) := by
  unfold valueRulesInvariant; infer_instance

/-- `valueRulesInvariant` を Quint が実行時のエラーなしに評価できる条件。 -/
def valueRulesInvariant_defined (σ : State) : Prop :=
  ((shapeMappingIsBijective σ) ∧ (namesAreDistinct σ) ∧ (terminalHandlersComeFromTerminalShapes σ) ∧ (totalAttemptsIncludeFirstRun σ) ∧ (totalAttemptsAtMostTwoPow32 σ) ∧ (timeUnitsAreConsistent σ) ∧ (timeoutMillisFitInU64 σ)) → (edgeOrderIsTotal_defined σ)

instance (σ : State) : Decidable (valueRulesInvariant_defined σ) := by
  unfold valueRulesInvariant_defined; infer_instance

/-- 初期状態（Quint の `init`）。 -/
def Init (σ : State) : Prop :=
  init σ

instance (σ : State) : Decidable (Init σ) := by
  unfold Init; infer_instance

/-- 遷移（Quint の `step`）。 -/
def Next (σ σ' : State) : Prop :=
  step σ σ'

instance (σ σ' : State) : Decidable (Next σ σ') := by
  unfold Next; infer_instance

/-- 初期状態から何手かで到達できる状態。手数に上限はない。 -/
inductive Reachable : State → Prop
  | init {σ : State} : Init σ → Reachable σ
  | step {σ σ' : State} : Reachable σ → Next σ σ' → Reachable σ'

/-- 初期状態がある。これがないと到達できる状態がなく、どの不変条件の命題も中身なしに成り立ってしまう。 -/
def Init_exists_stmt : Prop :=
  ∃ σ, Init σ

/-- 不変条件 `terminalHandlersComeFromTerminalShapes` は、到達できるどの状態でも成り立つ。 -/
def terminalHandlersComeFromTerminalShapes_stmt : Prop :=
  ∀ σ, Reachable σ → terminalHandlersComeFromTerminalShapes σ

/-- 不変条件 `totalAttemptsIncludeFirstRun` は、到達できるどの状態でも成り立つ。 -/
def totalAttemptsIncludeFirstRun_stmt : Prop :=
  ∀ σ, Reachable σ → totalAttemptsIncludeFirstRun σ

/-- 不変条件 `totalAttemptsAtMostTwoPow32` は、到達できるどの状態でも成り立つ。 -/
def totalAttemptsAtMostTwoPow32_stmt : Prop :=
  ∀ σ, Reachable σ → totalAttemptsAtMostTwoPow32 σ

/-- 不変条件 `timeoutMillisFitInU64` は、到達できるどの状態でも成り立つ。 -/
def timeoutMillisFitInU64_stmt : Prop :=
  ∀ σ, Reachable σ → timeoutMillisFitInU64 σ

/-- 不変条件 `shapeMappingIsBijective` は、到達できるどの状態でも成り立つ。 -/
def shapeMappingIsBijective_stmt : Prop :=
  ∀ σ, Reachable σ → shapeMappingIsBijective σ

/-- 不変条件 `namesAreDistinct` は、到達できるどの状態でも成り立つ。 -/
def namesAreDistinct_stmt : Prop :=
  ∀ σ, Reachable σ → namesAreDistinct σ

/-- 不変条件 `timeUnitsAreConsistent` は、到達できるどの状態でも成り立つ。 -/
def timeUnitsAreConsistent_stmt : Prop :=
  ∀ σ, Reachable σ → timeUnitsAreConsistent σ

/-- 不変条件 `edgeOrderIsAscending` は、到達できるどの状態でも成り立つ。 -/
def edgeOrderIsAscending_stmt : Prop :=
  ∀ σ, Reachable σ → edgeOrderIsAscending σ

/-- 不変条件 `edgeOrderIsTotal` は、到達できるどの状態でも成り立つ。 -/
def edgeOrderIsTotal_stmt : Prop :=
  ∀ σ, Reachable σ → edgeOrderIsTotal_defined σ ∧ edgeOrderIsTotal σ

/-- 不変条件 `nodeTypeOverridesShape` は、到達できるどの状態でも成り立つ。 -/
def nodeTypeOverridesShape_stmt : Prop :=
  ∀ σ, Reachable σ → nodeTypeOverridesShape σ

/-- 不変条件 `valueRulesInvariant` は、到達できるどの状態でも成り立つ。 -/
def valueRulesInvariant_stmt : Prop :=
  ∀ σ, Reachable σ → valueRulesInvariant_defined σ ∧ valueRulesInvariant σ

end Quint.ValueRules.Gen
