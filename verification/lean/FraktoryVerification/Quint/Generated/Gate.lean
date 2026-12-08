-- 生成物。手で直さない。Quint の定義と、証明する命題。
-- 翻訳元: models/tooling/gate.qnt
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

namespace Quint.Gate.Gen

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

inductive Outcome where
  | Success
  | PartialSuccess
  | Retry
  | Fail
  | Skipped
  deriving DecidableEq, Inhabited

inductive TargetRule where
  | RustOrQuint
  | Qnt
  | VerifiedByLean
  | ProductionRust
  deriving DecidableEq, Inhabited

inductive Gate where
  | Red
  | Rust
  | Quint
  | QntMutants
  | Lean
  | Mutants
  deriving DecidableEq, Inhabited

inductive Suffix where
  | RsFile
  | QntFile
  | OtherFile
  deriving DecidableEq, Inhabited

structure Observed where
  red_tests : Bool
  failure_points_at_change : Bool
  fmt : Bool
  clippy : Bool
  tests : Bool
  verify_model : Bool
  test_model : Bool
  mutate_model_task : Bool
  mutate_model : Bool
  verify_lean : Bool
  mutants_status : Int
  missed_mutants : Bool
  deriving DecidableEq, Inhabited

structure Path where
  dirs : List String
  suffix : Suffix
  deriving DecidableEq, Inhabited

/-- Quint の状態変数。 -/
structure State where
  check_failed : Bool
  every_check_passed : Bool
  gate_name : String
  has_target : Bool
  outcome : String
  reason : String
  stderr_bytes : Int
  last_gate : Gate
  deriving DecidableEq

def init (σ' : State) : Prop :=
  (σ'.last_gate = Gate.Rust) ∧ (σ'.check_failed = (decide False)) ∧ (σ'.every_check_passed = (decide False)) ∧ (σ'.gate_name = "") ∧ (σ'.has_target = (decide False)) ∧ (σ'.outcome = "") ∧ (σ'.reason = "") ∧ (σ'.stderr_bytes = (0 : Int))

instance (σ' : State) : Decidable (init σ') := by
  unfold init; infer_instance

def GATES : Finset Gate :=
  ({Gate.Red, Gate.Rust, Gate.Quint, Gate.QntMutants, Gate.Lean, Gate.Mutants} : Finset Gate)

def gateName (g : Gate) : String :=
  match g with | Gate.Red => "red" | Gate.Rust => "rust" | Gate.Quint => "quint" | Gate.QntMutants => "qnt-mutants" | Gate.Lean => "lean" | Gate.Mutants => "mutants"

def CHANGE_SETS : Finset (Finset String) :=
  ({(∅ : Finset String), ({"models/attractor/value_rules.qnt.md", "scripts/qnt"} : Finset String), ({"crates/fraktory-domain/Cargo.toml"} : Finset String), ({"verification/lean/FraktoryVerification/Tooling/Gate.lean"} : Finset String), ({"verification/lean", "verification/leanx/a.lean"} : Finset String), ({"crates/fraktory-domain/tests/node_id.rs"} : Finset String), ({"crates/fraktory-domain/src/attractor.rs"} : Finset String), ({"crates/fraktory-domain/src.rs", "crates/src/lib.rs"} : Finset String), ({"crates/fraktory-domainx/src/lib.rs"} : Finset String), ({"crates/fraktory-domain/src/attractor/node_id.rs", "models/tooling/gate.qnt"} : Finset String), ({"models/tooling/gate.qnt"} : Finset String), ({"xtask/src/gate.rs", "crates/fraktory-tool-decision/src/gate.rs"} : Finset String)} : Finset (Finset String))

def SCRIPTS : Finset (List String) :=
  ({(["# translate <crate のディレクトリ>", "  translate crates/fraktory-domain fraktory_domain x", "  translate crates/fraktory-tool-decision fraktory_tool_decision x"] : List String), (["  translate crates/fraktory-tool-decision fraktory_tool_decision x"] : List String), ([] : List String), (["translate crates/fraktory-domainx y", "  translate crates/fraktory-domainx"] : List String), (["  translate  crates/fraktory-domainx y"] : List String), (["  translate  crates/fraktory-domainx y", "  translate crates/fraktory-domain fraktory_domain x"] : List String), (["   translate crates/fraktory-domainx y", "  translate crates/fraktory-tool-decision fraktory_tool_decision x"] : List String)} : Finset (List String))

def MUTANTS_STATUSES : Finset Int :=
  ({(0 : Int), (1 : Int), (2 : Int), (3 : Int), (4 : Int), (101 : Int)} : Finset Int)

def isPrefix («prefix» : List String) (l : List String) : Prop :=
  (((«prefix»).length : Int) ≤ ((l).length : Int)) ∧ (∀ i ∈ (QList.indices «prefix»), (QList.nth «prefix» i) = (QList.nth l i))

instance (x₀ : List String) (x₁ : List String) : Decidable (isPrefix x₀ x₁) := by
  unfold isPrefix; infer_instance

/-- `isPrefix` を Quint が実行時のエラーなしに評価できる条件。 -/
def isPrefix_defined («prefix» : List String) (l : List String) : Prop :=
  (((«prefix»).length : Int) ≤ ((l).length : Int)) → (∀ i ∈ (QList.indices «prefix»), ((0 : Int) ≤ i) ∧ (i < ((«prefix»).length : Int)) ∧ (i < ((l).length : Int)))

instance (x₀ : List String) (x₁ : List String) : Decidable (isPrefix_defined x₀ x₁) := by
  unfold isPrefix_defined; infer_instance

def SCRIPT_LINES : QMap String (List (List String)) :=
  (QMap.ofList [("  translate crates/fraktory-domain fraktory_domain x", ([(["crates", "fraktory-domain"] : List String)] : List (List String))), ("  translate crates/fraktory-tool-decision fraktory_tool_decision x", ([(["crates", "fraktory-tool-decision"] : List String)] : List (List String))), ("  translate  crates/fraktory-domainx y", ([([""] : List String)] : List (List String))), ("   translate crates/fraktory-domainx y", ([] : List (List String))), ("translate crates/fraktory-domainx y", ([] : List (List String))), ("  translate crates/fraktory-domainx", ([] : List (List String))), ("# translate <crate のディレクトリ>", ([] : List (List String)))] : QMap String (List (List String)))

def leanDirs (script : List String) : List (List String) :=
  List.foldl (fun dirs line => dirs ++ (QMap.get SCRIPT_LINES line)) ([] : List (List String)) script

/-- `leanDirs` を Quint が実行時のエラーなしに評価できる条件。 -/
def leanDirs_defined (script : List String) : Prop :=
  QList.foldlDefined script ([] : List (List String)) (fun dirs line => dirs ++ (QMap.get SCRIPT_LINES line)) (fun dirs line => line ∈ QMap.keys SCRIPT_LINES)

instance (x₀ : List String) : Decidable (leanDirs_defined x₀) := by
  unfold leanDirs_defined; infer_instance

def isTarget (rule : TargetRule) (p : Path) (script : List String) : Prop :=
  (match rule with | TargetRule.RustOrQuint => (decide ((p.suffix = Suffix.RsFile) ∨ (p.suffix = Suffix.QntFile))) | TargetRule.Qnt => (decide (p.suffix = Suffix.QntFile)) | TargetRule.VerifiedByLean => (decide ((isPrefix (["verification", "lean"] : List String) p.dirs) ∨ ((List.foldl (fun found d => decide ((found = true) ∨ (isPrefix d p.dirs))) (decide False) (leanDirs script)) = true))) | TargetRule.ProductionRust => (decide ((((p.dirs).length : Int) ≥ (3 : Int)) ∧ ((QList.nth p.dirs (0 : Int)) = "crates") ∧ ((QList.nth p.dirs (1 : Int)) ≠ "") ∧ ((QList.nth p.dirs (2 : Int)) = "src") ∧ (p.suffix = Suffix.RsFile)))) = true

instance (x₀ : TargetRule) (x₁ : Path) (x₂ : List String) : Decidable (isTarget x₀ x₁ x₂) := by
  unfold isTarget; infer_instance

/-- `isTarget` を Quint が実行時のエラーなしに評価できる条件。 -/
def isTarget_defined (rule : TargetRule) (p : Path) (script : List String) : Prop :=
  (match rule with | TargetRule.RustOrQuint => decide True | TargetRule.Qnt => decide True | TargetRule.VerifiedByLean => decide ((isPrefix_defined (["verification", "lean"] : List String) p.dirs) ∧ ((¬(isPrefix (["verification", "lean"] : List String) p.dirs)) → ((leanDirs_defined script) ∧ (QList.foldlDefined (leanDirs script) (decide False) (fun found d => decide ((found = true) ∨ (isPrefix d p.dirs))) (fun found d => (¬(found = true)) → (isPrefix_defined d p.dirs)))))) | TargetRule.ProductionRust => decide (((((p.dirs).length : Int) ≥ (3 : Int)) → (((0 : Int) ≤ (0 : Int)) ∧ ((0 : Int) < ((p.dirs).length : Int)))) ∧ (((((p.dirs).length : Int) ≥ (3 : Int)) ∧ ((QList.nth p.dirs (0 : Int)) = "crates")) → (((0 : Int) ≤ (1 : Int)) ∧ ((1 : Int) < ((p.dirs).length : Int)))) ∧ (((((p.dirs).length : Int) ≥ (3 : Int)) ∧ ((QList.nth p.dirs (0 : Int)) = "crates") ∧ ((QList.nth p.dirs (1 : Int)) ≠ "")) → (((0 : Int) ≤ (2 : Int)) ∧ ((2 : Int) < ((p.dirs).length : Int)))))) = true

instance (x₀ : TargetRule) (x₁ : Path) (x₂ : List String) : Decidable (isTarget_defined x₀ x₁ x₂) := by
  unfold isTarget_defined; infer_instance

def targetRule (g : Gate) : TargetRule :=
  match g with | Gate.Red => TargetRule.RustOrQuint | Gate.Rust => TargetRule.RustOrQuint | Gate.Quint => TargetRule.RustOrQuint | Gate.QntMutants => TargetRule.Qnt | Gate.Lean => TargetRule.VerifiedByLean | Gate.Mutants => TargetRule.ProductionRust

def PATHS : QMap String Path :=
  (QMap.ofList [("crates/fraktory-domain/src/attractor.rs", ({ dirs := (["crates", "fraktory-domain", "src"] : List String), suffix := Suffix.RsFile } : Path)), ("crates/fraktory-domain/src/attractor/node_id.rs", ({ dirs := (["crates", "fraktory-domain", "src", "attractor"] : List String), suffix := Suffix.RsFile } : Path)), ("crates/fraktory-domain/tests/node_id.rs", ({ dirs := (["crates", "fraktory-domain", "tests"] : List String), suffix := Suffix.RsFile } : Path)), ("crates/fraktory-domain/src.rs", ({ dirs := (["crates", "fraktory-domain"] : List String), suffix := Suffix.RsFile } : Path)), ("crates/fraktory-domain/Cargo.toml", ({ dirs := (["crates", "fraktory-domain"] : List String), suffix := Suffix.OtherFile } : Path)), ("crates/fraktory-domainx/src/lib.rs", ({ dirs := (["crates", "fraktory-domainx", "src"] : List String), suffix := Suffix.RsFile } : Path)), ("crates/fraktory-tool-decision/src/gate.rs", ({ dirs := (["crates", "fraktory-tool-decision", "src"] : List String), suffix := Suffix.RsFile } : Path)), ("crates/src/lib.rs", ({ dirs := (["crates", "src"] : List String), suffix := Suffix.RsFile } : Path)), ("xtask/src/gate.rs", ({ dirs := (["xtask", "src"] : List String), suffix := Suffix.RsFile } : Path)), ("models/tooling/gate.qnt", ({ dirs := (["models", "tooling"] : List String), suffix := Suffix.QntFile } : Path)), ("models/attractor/value_rules.qnt.md", ({ dirs := (["models", "attractor"] : List String), suffix := Suffix.OtherFile } : Path)), ("scripts/qnt", ({ dirs := (["scripts"] : List String), suffix := Suffix.OtherFile } : Path)), ("verification/lean/FraktoryVerification/Tooling/Gate.lean", ({ dirs := (["verification", "lean", "FraktoryVerification", "Tooling"] : List String), suffix := Suffix.OtherFile } : Path)), ("verification/lean", ({ dirs := (["verification"] : List String), suffix := Suffix.OtherFile } : Path)), ("verification/leanx/a.lean", ({ dirs := (["verification", "leanx"] : List String), suffix := Suffix.OtherFile } : Path))] : QMap String Path)

def hasTarget (g : Gate) (changed : Finset String) (script : List String) : Prop :=
  (g ≠ Gate.Rust) ∧ (∃ path ∈ changed, isTarget (targetRule g) (QMap.get PATHS path) script)

instance (x₀ : Gate) (x₁ : Finset String) (x₂ : List String) : Decidable (hasTarget x₀ x₁ x₂) := by
  unfold hasTarget; infer_instance

/-- `hasTarget` を Quint が実行時のエラーなしに評価できる条件。 -/
def hasTarget_defined (g : Gate) (changed : Finset String) (script : List String) : Prop :=
  (g ≠ Gate.Rust) → (∀ path ∈ changed, (path ∈ QMap.keys PATHS) ∧ (isTarget_defined (targetRule g) (QMap.get PATHS path) script))

instance (x₀ : Gate) (x₁ : Finset String) (x₂ : List String) : Decidable (hasTarget_defined x₀ x₁ x₂) := by
  unfold hasTarget_defined; infer_instance

def decision (g : Gate) (targets : Bool) (o : Observed) : (Outcome × String) :=
  match g with | Gate.Red => (if ¬(targets = true) then (Outcome.Retry, "NoTestChange") else if o.red_tests = true then (Outcome.Retry, "PassedBeforeImplementation") else if ¬(o.failure_points_at_change = true) then (Outcome.Retry, "FailureUnrelatedToChange") else (Outcome.Success, "Red")) | Gate.Rust => (if ¬(o.fmt = true) then (Outcome.Fail, "FormattingDiffers") else if ¬(o.clippy = true) then (Outcome.Fail, "ClippyWarned") else if ¬(o.tests = true) then (Outcome.Fail, "TestsFailed") else (Outcome.Success, "RustPassed")) | Gate.Quint => (if ¬(targets = true) then (Outcome.Skipped, "NoRustOrQuintChange") else if ¬(o.verify_model = true) then (Outcome.Fail, "ModelCheckFailed") else if ¬(o.test_model = true) then (Outcome.Fail, "ModelConformanceFailed") else (Outcome.Success, "QuintPassed")) | Gate.QntMutants => (if ¬(targets = true) then (Outcome.Skipped, "NoQntChange") else if ¬(o.mutate_model_task = true) then (Outcome.Fail, "MutateModelTaskMissing") else if ¬(o.mutate_model = true) then (Outcome.Fail, "QntMutantSurvived") else (Outcome.Success, "QntMutantsRejected")) | Gate.Lean => (if ¬(targets = true) then (Outcome.Skipped, "NoLeanChange") else if ¬(o.verify_lean = true) then (Outcome.Fail, "LeanFailed") else (Outcome.Success, "LeanPassed")) | Gate.Mutants => (let status := if (o.mutants_status = (3 : Int)) ∧ (o.missed_mutants = true) then (2 : Int) else o.mutants_status; if ¬(targets = true) then (Outcome.Skipped, "NoProductionChange") else if status = (0 : Int) then (Outcome.Success, "AllMutantsCaught") else if status = (3 : Int) then (Outcome.PartialSuccess, "MutantsTimedOut") else if status = (2 : Int) then (Outcome.Fail, "MutantsMissed") else if status = (4 : Int) then (Outcome.Fail, "BaselineFailed") else (Outcome.Fail, "MutantsExited"))

def leanDirsReadable (script : List String) : Prop :=
  let dirs := leanDirs script; (((dirs).length : Int) ≥ (2 : Int)) ∨ ((((dirs).length : Int) = (1 : Int)) ∧ ((QList.nth dirs (0 : Int)) ≠ ([""] : List String)))

instance (x₀ : List String) : Decidable (leanDirsReadable x₀) := by
  unfold leanDirsReadable; dsimp only; infer_instance

/-- `leanDirsReadable` を Quint が実行時のエラーなしに評価できる条件。 -/
def leanDirsReadable_defined (script : List String) : Prop :=
  (leanDirs_defined script) ∧ (let dirs := leanDirs script; (¬(((dirs).length : Int) ≥ (2 : Int))) → ((((dirs).length : Int) = (1 : Int)) → (((0 : Int) ≤ (0 : Int)) ∧ ((0 : Int) < ((dirs).length : Int)))))

instance (x₀ : List String) : Decidable (leanDirsReadable_defined x₀) := by
  unfold leanDirsReadable_defined; dsimp only; infer_instance

def checkFailed (g : Gate) (targets : Bool) (o : Observed) : Prop :=
  (match g with | Gate.Red => (decide ((targets = true) ∧ ((o.red_tests = true) ∨ (¬(o.failure_points_at_change = true))))) | Gate.Rust => (decide (¬(((o.fmt = true) ∧ (o.clippy = true)) ∧ (o.tests = true)))) | Gate.Quint => (decide ((targets = true) ∧ (¬((o.verify_model = true) ∧ (o.test_model = true))))) | Gate.QntMutants => (decide ((targets = true) ∧ (¬((o.mutate_model_task = true) ∧ (o.mutate_model = true))))) | Gate.Lean => (decide ((targets = true) ∧ (¬(o.verify_lean = true)))) | Gate.Mutants => (decide ((targets = true) ∧ (((o.mutants_status ≠ (0 : Int)) ∧ (o.mutants_status ≠ (3 : Int))) ∨ ((o.mutants_status = (3 : Int)) ∧ (o.missed_mutants = true)))))) = true

instance (x₀ : Gate) (x₁ : Bool) (x₂ : Observed) : Decidable (checkFailed x₀ x₁ x₂) := by
  unfold checkFailed; infer_instance

def everyCheckPassed (g : Gate) (targets : Bool) (o : Observed) : Prop :=
  (match g with | Gate.Red => (decide (((targets = true) ∧ (¬(o.red_tests = true))) ∧ (o.failure_points_at_change = true))) | Gate.Rust => (decide (((o.fmt = true) ∧ (o.clippy = true)) ∧ (o.tests = true))) | Gate.Quint => (decide (((targets = true) ∧ (o.verify_model = true)) ∧ (o.test_model = true))) | Gate.QntMutants => (decide (((targets = true) ∧ (o.mutate_model_task = true)) ∧ (o.mutate_model = true))) | Gate.Lean => (decide ((targets = true) ∧ (o.verify_lean = true))) | Gate.Mutants => (decide ((targets = true) ∧ (o.mutants_status = (0 : Int))))) = true

instance (x₀ : Gate) (x₁ : Bool) (x₂ : Observed) : Decidable (everyCheckPassed x₀ x₁ x₂) := by
  unfold everyCheckPassed; infer_instance

def outcomeName (o : Outcome) : String :=
  match o with | Outcome.Success => "SUCCESS" | Outcome.PartialSuccess => "PARTIAL_SUCCESS" | Outcome.Retry => "RETRY" | Outcome.Fail => "FAIL" | Outcome.Skipped => "SKIPPED"

def runGate (σ σ' : State) : Prop :=
  (σ'.stderr_bytes = σ.stderr_bytes) ∧ (∃ gate_text ∈ (Finset.image (fun ξ => gateName ξ) GATES), (σ'.gate_name = gate_text) ∧ (∃ g ∈ (Finset.filter (fun candidate => (gateName candidate) = gate_text) GATES), (σ'.last_gate = g) ∧ (∃ changed ∈ CHANGE_SETS, ∃ script ∈ SCRIPTS, (hasTarget_defined g changed script) ∧ ((g = Gate.Lean) → (leanDirsReadable_defined script)) ∧ (let targets := hasTarget g changed script; σ'.has_target = (decide targets)) ∧ (∃ red_tests ∈ ({decide True, decide False} : Finset Bool), ∃ failure_points_at_change ∈ ({decide True, decide False} : Finset Bool), ∃ fmt ∈ ({decide True, decide False} : Finset Bool), ∃ clippy ∈ ({decide True, decide False} : Finset Bool), ∃ tests ∈ ({decide True, decide False} : Finset Bool), ∃ verify_model ∈ ({decide True, decide False} : Finset Bool), ∃ test_model ∈ ({decide True, decide False} : Finset Bool), ∃ mutate_model_task ∈ ({decide True, decide False} : Finset Bool), ∃ mutate_model ∈ ({decide True, decide False} : Finset Bool), ∃ verify_lean ∈ ({decide True, decide False} : Finset Bool), ∃ mutants_status ∈ MUTANTS_STATUSES, ∃ missed_mutants ∈ ({decide True, decide False} : Finset Bool), let o := ({ red_tests := red_tests, failure_points_at_change := failure_points_at_change, fmt := fmt, clippy := clippy, tests := tests, verify_model := verify_model, test_model := test_model, mutate_model_task := mutate_model_task, mutate_model := mutate_model, verify_lean := verify_lean, mutants_status := mutants_status, missed_mutants := missed_mutants } : Observed); let targets := hasTarget g changed script; (σ'.check_failed = (decide (checkFailed g (decide targets) o))) ∧ (σ'.every_check_passed = (decide (everyCheckPassed g (decide targets) o))) ∧ (let result := decision g (decide targets) o; let stopped := (g = Gate.Lean) ∧ (¬(leanDirsReadable script)); (σ'.outcome = (if stopped then "" else outcomeName result.1)) ∧ (σ'.reason = (if stopped then "LeanCratesUnreadable" else result.2)))))))

instance (σ σ' : State) : Decidable (runGate σ σ') := by
  unfold runGate; dsimp only; infer_instance

def HEADER_LENS : Finset Int :=
  ({(0 : Int), (1 : Int), (300 : Int), (9799 : Int), (9800 : Int), (70000 : Int)} : Finset Int)

def LINE_COUNTS : Finset Int :=
  ({(0 : Int), (1 : Int), (39 : Int), (40 : Int), (41 : Int), (200 : Int)} : Finset Int)

def LINE_LENS : Finset Int :=
  ({(0 : Int), (1 : Int), (299 : Int), (300 : Int), (301 : Int), (5000 : Int)} : Finset Int)

def min (a : Int) (b : Int) : Int :=
  if a < b then a else b

def STDERR_LIMIT : Int :=
  (21840 : Int)

def TAIL_LINES : Int :=
  (40 : Int)

def LINE_BYTES : Int :=
  (300 : Int)

def HEADER_LIMIT : Int :=
  (STDERR_LIMIT - (1 : Int)) - (TAIL_LINES * (LINE_BYTES + (1 : Int)))

def stderrBytes (headerLen : Int) (lineCount : Int) (lineLen : Int) : Int :=
  ((min headerLen HEADER_LIMIT) + (1 : Int)) + ((min lineCount TAIL_LINES) * ((min lineLen LINE_BYTES) + (1 : Int)))

def planStderr (σ σ' : State) : Prop :=
  (σ'.last_gate = σ.last_gate) ∧ (σ'.check_failed = σ.check_failed) ∧ (σ'.every_check_passed = σ.every_check_passed) ∧ (σ'.gate_name = σ.gate_name) ∧ (σ'.has_target = σ.has_target) ∧ (σ'.outcome = σ.outcome) ∧ (σ'.reason = σ.reason) ∧ (∃ trailing_newline ∈ ({decide True, decide False} : Finset Bool), True) ∧ (∃ header_len ∈ HEADER_LENS, ∃ line_count ∈ LINE_COUNTS, ∃ line_len ∈ LINE_LENS, σ'.stderr_bytes = (stderrBytes header_len line_count line_len))

instance (σ σ' : State) : Decidable (planStderr σ σ') := by
  unfold planStderr; infer_instance

def step (σ σ' : State) : Prop :=
  (runGate σ σ') ∨ (planStderr σ σ')

instance (σ σ' : State) : Decidable (step σ σ') := by
  unfold step; infer_instance

def failedCheckNeverSucceeds (σ : State) : Prop :=
  ((σ.gate_name ≠ "") ∧ (σ.check_failed = true)) → (¬((σ.outcome = "SUCCESS") ∨ (σ.outcome = "PARTIAL_SUCCESS")))

instance (σ : State) : Decidable (failedCheckNeverSucceeds σ) := by
  unfold failedCheckNeverSucceeds; infer_instance

def successNeedsEveryCheck (σ : State) : Prop :=
  (σ.outcome = "SUCCESS") → (σ.every_check_passed = true)

instance (σ : State) : Decidable (successNeedsEveryCheck σ) := by
  unfold successNeedsEveryCheck; infer_instance

def LONGEST_WORD : Int :=
  (15 : Int)

def TAKT_OUTPUT_LIMIT : Int :=
  (65536 : Int)

def stderrWithinLimit (σ : State) : Prop :=
  (((3 : Int) * σ.stderr_bytes) + LONGEST_WORD) ≤ TAKT_OUTPUT_LIMIT

instance (σ : State) : Decidable (stderrWithinLimit σ) := by
  unfold stderrWithinLimit; infer_instance

def noTargetIsSkipped (σ : State) : Prop :=
  ((((σ.gate_name ≠ "") ∧ (σ.last_gate ≠ Gate.Rust)) ∧ (¬(σ.has_target = true))) ∧ (σ.outcome ≠ "")) → (σ.outcome = (if σ.last_gate = Gate.Red then "RETRY" else "SKIPPED"))

instance (σ : State) : Decidable (noTargetIsSkipped σ) := by
  unfold noTargetIsSkipped; infer_instance

def gateInvariant (σ : State) : Prop :=
  (noTargetIsSkipped σ) ∧ (failedCheckNeverSucceeds σ) ∧ (successNeedsEveryCheck σ) ∧ (stderrWithinLimit σ)

instance (σ : State) : Decidable (gateInvariant σ) := by
  unfold gateInvariant; infer_instance

def OUTCOME_WORDS : Finset String :=
  ({"", "SUCCESS", "PARTIAL_SUCCESS", "RETRY", "FAIL", "SKIPPED"} : Finset String)

def REASONS : Finset String :=
  ({"", "LeanCratesUnreadable", "NoTestChange", "PassedBeforeImplementation", "FailureUnrelatedToChange", "Red", "FormattingDiffers", "ClippyWarned", "TestsFailed", "RustPassed", "NoRustOrQuintChange", "ModelCheckFailed", "ModelConformanceFailed", "QuintPassed", "NoQntChange", "MutateModelTaskMissing", "QntMutantSurvived", "QntMutantsRejected", "NoLeanChange", "LeanFailed", "LeanPassed", "NoProductionChange", "AllMutantsCaught", "MutantsTimedOut", "MutantsMissed", "BaselineFailed", "MutantsExited"} : Finset String)

def gateInductive (σ : State) : Prop :=
  (σ.last_gate ∈ GATES) ∧ (σ.gate_name ∈ ((Finset.image (fun ξ => gateName ξ) GATES) ∪ ({""} : Finset String))) ∧ (σ.has_target ∈ ({decide True, decide False} : Finset Bool)) ∧ (σ.check_failed ∈ ({decide True, decide False} : Finset Bool)) ∧ (σ.every_check_passed ∈ ({decide True, decide False} : Finset Bool)) ∧ (σ.outcome ∈ OUTCOME_WORDS) ∧ (σ.reason ∈ REASONS) ∧ (σ.stderr_bytes ∈ (QInt.range (0 : Int) STDERR_LIMIT)) ∧ (gateInvariant σ)

instance (σ : State) : Decidable (gateInductive σ) := by
  unfold gateInductive; infer_instance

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

/-- 不変条件 `failedCheckNeverSucceeds` は、到達できるどの状態でも成り立つ。 -/
def failedCheckNeverSucceeds_stmt : Prop :=
  ∀ σ, Reachable σ → failedCheckNeverSucceeds σ

/-- 不変条件 `successNeedsEveryCheck` は、到達できるどの状態でも成り立つ。 -/
def successNeedsEveryCheck_stmt : Prop :=
  ∀ σ, Reachable σ → successNeedsEveryCheck σ

/-- 不変条件 `stderrWithinLimit` は、到達できるどの状態でも成り立つ。 -/
def stderrWithinLimit_stmt : Prop :=
  ∀ σ, Reachable σ → stderrWithinLimit σ

/-- 不変条件 `noTargetIsSkipped` は、到達できるどの状態でも成り立つ。 -/
def noTargetIsSkipped_stmt : Prop :=
  ∀ σ, Reachable σ → noTargetIsSkipped σ

/-- 不変条件 `gateInvariant` は、到達できるどの状態でも成り立つ。 -/
def gateInvariant_stmt : Prop :=
  ∀ σ, Reachable σ → gateInvariant σ

/-- 不変条件 `gateInductive` は、到達できるどの状態でも成り立つ。 -/
def gateInductive_stmt : Prop :=
  ∀ σ, Reachable σ → gateInductive σ

end Quint.Gate.Gen
