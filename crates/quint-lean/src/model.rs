//! A Quint model read from its IR, and the Lean files made from it.

use alloc::{
  format,
  string::{String, ToString},
  vec,
  vec::Vec,
};

use crate::{
  error::Error,
  ir::Ir,
  itf,
  json::Json,
  probe::Probe,
  source_map::SourceMap,
  target::Target,
  term::ident,
  trace::Trace,
  translate::{invariants, Translator, Unsupported},
};

/// A Quint model: the IR of `quint compile` and the source map of `quint parse --source-map`.
#[derive(Clone, Debug)]
pub struct Model {
  ir: Ir,
  source_map: SourceMap,
  target: Target,
}

fn json(what: &str, text: &str) -> Result<Json, Error> {
  Json::read(what, text)
}

impl From<Unsupported> for Error {
  fn from(unsupported: Unsupported) -> Error {
    Error::Unsupported { construct: unsupported.construct, location: unsupported.location }
  }
}

// 生成したファイルの先頭の注記。版の行は同期の検査が比べる。
fn header(target: &Target, what: &str) -> String {
  format!(
    "-- 生成物。手で直さない。{what}\n-- 翻訳元: {}\n-- 生成: {}\n-- quint {}\n",
    target.source, target.command, target.quint_version
  )
}

impl Model {
  /// Reads the IR (`quint compile --target json`) and the source map (`quint parse --source-map`).
  ///
  /// # Errors
  ///
  /// Returns [`Error::Json`] or [`Error::Shape`] when an input is not what Quint writes.
  pub fn read(ir: &str, source_map: &str, target: Target) -> Result<Model, Error> {
    let ir = Ir::decode(&json("中間表現", ir)?).map_err(|error| Error::Shape(error.0))?;
    let source_map = SourceMap::read(&json("source map", source_map)?);
    Ok(Model { ir, source_map, target })
  }

  /// The invariants: the `val`s of type `bool` in the main module, in the order of the IR.
  #[must_use]
  pub fn invariants(&self) -> Vec<String> {
    invariants(&self.ir)
  }

  fn translator(&self) -> Result<(Translator<'_>, Vec<String>), Error> {
    let mut translator = Translator::new(&self.ir, &self.source_map)?;
    let blocks = translator.definitions(&self.invariants())?;
    Ok((translator, blocks))
  }

  /// The Lean file of the definitions, `Init`, `Next`, `Reachable`, and one statement per invariant.
  ///
  /// # Errors
  ///
  /// Returns [`Error::Unsupported`] for the first construct outside the translation table.
  pub fn definitions(&self) -> Result<String, Error> {
    let (translator, blocks) = self.translator()?;
    let namespace = format!("{}.Gen", self.target.namespace);
    let mut out = header(&self.target, "Quint の定義と、証明する命題。");
    // mathlib はモジュールシステム向けなので、Aeneas の生成物と同じく module にし、定義の中身を公開する。
    out.push_str("module\n");
    out.push_str(PRELUDE_IMPORTS);
    // 生成した定義は、状態を読まない不変条件にも状態を引数で渡すので、使わない変数の警告を止める。
    out.push_str(&format!(
      "\n@[expose] public section\n\nset_option linter.unusedVariables false\nset_option linter.dupNamespace false\nset_option synthInstance.maxSize 512\n\nnamespace {namespace}\n\n{PRELUDE}\n"
    ));
    for block in translator.types()? {
      out.push_str(&format!("\n{block}\n"));
    }
    out.push_str("\n/-- Quint の状態変数。 -/\nstructure State where\n");
    for field in translator.state_fields()? {
      out.push_str(&format!("{field}\n"));
    }
    // Repr は導出しない。mathlib の Finset と Finmap には Repr がなく、集合や写像を持つ状態で導出が失敗する。
    out.push_str("  deriving DecidableEq\n");
    for block in blocks {
      out.push_str(&format!("\n{block}\n"));
    }
    out.push_str(TRANSITIONS);
    for invariant in self.invariants() {
      let holds = if translator.signature_partial(&invariant) {
        format!("{} σ ∧ {} σ", ident(&format!("{invariant}_defined")), ident(&invariant))
      } else {
        format!("{} σ", ident(&invariant))
      };
      out.push_str(&format!(
        "\n/-- 不変条件 `{invariant}` は、到達できるどの状態でも成り立つ。 -/\ndef {} : Prop :=\n  ∀ σ, Reachable σ → {holds}\n",
        ident(&format!("{invariant}_stmt"))
      ));
    }
    out.push_str(&format!("\nend {namespace}\n"));
    Ok(out)
  }

  /// The Lean file that checks that every statement of [`Model::definitions`] has a proof without `sorry` or extra
  /// axioms.
  ///
  /// # Errors
  ///
  /// Returns [`Error::Unsupported`] when [`Model::definitions`] does.
  pub fn obligations(&self) -> Result<String, Error> {
    self.translator()?;
    let namespace = format!("{}.Gen", self.target.namespace);
    let mut statements = vec![format!("{namespace}.Init_exists_stmt")];
    for invariant in self.invariants() {
      statements.push(format!("{namespace}.{}", ident(&format!("{invariant}_stmt"))));
    }
    Ok(format!(
      "{}import {}\nimport {}\n\n#check_quint_proofs [{}]\n",
      header(&self.target, "証明する命題のどれにも証明があることの検査。"),
      self.target.proofs_module,
      self.target.checker_module,
      statements.join(", ")
    ))
  }

  /// The Quint module that records the invariants along a simulation. `import_from` is the path of the model as the
  /// module's `import` names it.
  ///
  /// # Errors
  ///
  /// Returns [`Error::Unsupported`] when a recording variable would take the name of a definition.
  pub fn probe(&self, import_from: &str) -> Result<Probe, Error> {
    let invariants = self.invariants();
    let names: Vec<String> = invariants.iter().map(|invariant| format!("lean_probe_{invariant}")).collect();
    let module = format!("{}_lean_probe", self.ir.main);
    for name in names.iter().chain([&"lean_probe_init".to_string(), &"lean_probe_step".to_string(), &module]) {
      let taken = self.ir.modules.iter().any(|m| {
        m.name == *name
          || m.declarations.iter().any(|decl| {
            matches!(decl, crate::ir::Decl::Def(def) if def.name == *name)
              || matches!(decl, crate::ir::Decl::Var { name: var, .. } if var == name)
          })
      });
      if taken {
        return Err(Error::Unsupported {
          construct: format!("記録に使う名前 `{name}` と同じ名前の定義"),
          location: self.ir.main.clone(),
        });
      }
    }
    let mut text = format!("// quint-lean が作った、不変条件の値を記録するモジュール。\nmodule {module} {{\n  import {}.* from \"{import_from}\"\n", self.ir.main);
    for name in &names {
      text.push_str(&format!("  var {name}: bool\n"));
    }
    let initial: Vec<String> = names.iter().map(|name| format!("{name}' = false")).collect();
    let recorded: Vec<String> =
      names.iter().zip(&invariants).map(|(name, invariant)| format!("{name}' = {invariant}")).collect();
    text.push_str(&format!("  action lean_probe_init = all {{ init, {} }}\n", initial.join(", ")));
    text.push_str(&format!("  action lean_probe_step = all {{ step, {} }}\n}}\n", recorded.join(", ")));
    Ok(Probe {
      module,
      init: "lean_probe_init".to_string(),
      step: "lean_probe_step".to_string(),
      variables: names,
      text,
    })
  }

  /// The Lean file that checks the traces of [`Model::probe`] against the definitions: the first state satisfies
  /// `Init`, every step satisfies `Next`, and every invariant has in Lean the value Quint recorded. When Quint found
  /// every invariant true along a trace, the last state is checked too.
  ///
  /// # Errors
  ///
  /// Returns [`Error::Json`] or [`Error::Shape`] for a trace that is not ITF of the probe, and
  /// [`Error::Unsupported`] when [`Model::definitions`] does.
  pub fn itf_checks(&self, traces: &[Trace]) -> Result<String, Error> {
    let (translator, _) = self.translator()?;
    let invariants = self.invariants();
    let mut out = header(&self.target, "quint run の実行記録で、訳が Quint と同じ意味かを確かめる。");
    out.push_str(&format!(
      "import {}\n\nnamespace {}.Itf\nopen {}.Gen\n",
      self.target.definitions_module, self.target.namespace, self.target.namespace
    ));
    for (index, trace) in traces.iter().enumerate() {
      let json = json(&format!("実行記録 {}", trace.label), &trace.itf)?;
      out.push_str(
        &itf::checks(&translator, &invariants, index, &trace.label, &json, trace.invariants_hold_at_end)
          .map_err(Error::Shape)?,
      );
    }
    out.push_str(&format!("\nend {}.Itf\n", self.target.namespace));
    Ok(out)
  }
}

const PRELUDE_IMPORTS: &str =
  "public import Mathlib.Data.Finmap\npublic import Mathlib.Data.Finset.Card\npublic import Mathlib.Data.Finset.Image\n";

// Quint の Map の表し方。等しさが鍵と値の組の集まりで決まるように、mathlib の Finmap を使う。
const PRELUDE: &str = "/-- Quint の Map。鍵と値の組の集まりが同じなら等しい。 -/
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
  decidable_of_iff (a ≤ x ∧ x ≤ b) QInt.mem_range.symm";

const TRANSITIONS: &str = "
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
";
