//! The translation of top-level definitions, the sum types, and the state.

use alloc::{
  collections::BTreeSet,
  format,
  string::{String, ToString},
  vec,
  vec::Vec,
};

use fraktory_tool_decision::quint_lean::{
  decide_definition_mode, is_generated_name, ModeVerdict, QualifierKind, TranslationMode,
};

use super::{collect_ids, collect_names, Scope, Signature, Translated, Translator, Unsupported};
use crate::{
  ir::{Decl, Def, Ty},
  term::{conjunction, ident, wrap, Kind},
};

impl Translator<'_> {
  /// Translates the definitions reachable from `init`, `step`, and the invariants.
  pub(crate) fn definitions(&mut self, invariants: &[String]) -> Translated<Vec<String>> {
    for required in ["init", "step"] {
      if !self.defs.contains_key(required) {
        return Err(Unsupported {
          construct: format!("`{required}` のないモジュール"),
          location: self.ir.main.clone(),
        });
      }
    }
    // 時相の性質は、どの定義からもたどれなくても、確かめるべき性質なので黙って落とさない。
    let temporal = self
      .ir
      .modules
      .iter()
      .filter(|module| module.name == self.ir.main)
      .flat_map(|module| &module.declarations)
      .find_map(|decl| match decl {
        | Decl::Def(def) if def.qualifier == "temporal" => Some(def),
        | _ => None,
      });
    if let Some(def) = temporal {
      self.current = def.name.clone();
      return Err(self.at(def.id, "時相の性質（temporal）"));
    }
    let mut roots = vec!["init".to_string(), "step".to_string()];
    roots.extend(invariants.iter().cloned());
    let order = self.ordered(&roots)?;
    // 生成するファイルが別に宣言する名前と同じ名前の定義や型があると、Lean が二重の宣言で拒むので、ここで場所を示して止める。
    let statements: Vec<String> = invariants.iter().map(|invariant| format!("{invariant}_stmt")).collect();
    let taken = |name: &str| is_generated_name(name.as_bytes()) || statements.iter().any(|statement| statement == name);
    if let Some(def) = order.iter().find(|def| taken(&def.name)) {
      self.current = def.name.clone();
      return Err(self.at(def.id, &format!("変換器が作る名前 `{}` と同じ名前の定義", def.name)));
    }
    if let Some(sum) = self.sums.iter().find(|sum| taken(&sum.name)) {
      return Err(self.at(sum.id, &format!("変換器が作る名前 `{}` と同じ名前の型", sum.name)));
    }
    if let Some(record) = self.records.iter().find(|record| taken(&record.name)) {
      return Err(self.at(record.id, &format!("変換器が作る名前 `{}` と同じ名前の型", record.name)));
    }
    let init_actions = self.actions_from("init");
    let step_actions = self.actions_from("step");
    let mut blocks = Vec::new();
    for def in order {
      self.current = def.name.clone();
      let mode = match decide_definition_mode(
        QualifierKind::parse_bytes(def.qualifier.as_bytes()),
        init_actions.contains(&def.name),
        step_actions.contains(&def.name),
      ) {
        | ModeVerdict::Accepted(mode) => mode,
        | ModeVerdict::UnsupportedSharedAction => return Err(self.at(def.id, "init と step の両方から使う action")),
        | ModeVerdict::UnsupportedTemporal => return Err(self.at(def.id, "時相の性質（temporal）")),
        | ModeVerdict::UnsupportedRun => return Err(self.at(def.id, "実行（run）")),
        | ModeVerdict::UnsupportedQualifier => {
          return Err(self.at(def.id, &format!("修飾子 `{}` の定義", def.qualifier)))
        },
      };
      blocks.extend(self.definition(def, mode)?);
    }
    self.current.clear();
    Ok(blocks)
  }

  fn actions_from(&self, name: &str) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![name.to_string()];
    while let Some(current) = stack.pop() {
      let Some(def) = self.defs.get(&current) else { continue };
      if def.qualifier != "action" || !seen.insert(current) {
        continue;
      }
      let mut used = Vec::new();
      collect_names(&def.expr, &mut used);
      stack.extend(used);
    }
    seen
  }

  fn definition(&mut self, def: &Def, mode: TranslationMode) -> Translated<Vec<String>> {
    let (params, body) = def.params_and_body();
    let def_ty = self.ty_of(def.id)?.clone();
    let (param_tys, result) = match (&def_ty, params.is_empty()) {
      | (Ty::Oper(args, result), false) => (args.clone(), (**result).clone()),
      | (_, true) => (Vec::new(), def_ty.clone()),
      | _ => return Err(self.at(def.id, "型の分からない演算子")),
    };
    let mut scope = Scope { mode, locals: Vec::new() };
    let mut binders = Vec::new();
    match mode {
      | TranslationMode::Pure => {},
      | TranslationMode::Read => binders.push("(σ : State)".to_string()),
      | TranslationMode::Step => binders.push("(σ σ' : State)".to_string()),
      | TranslationMode::Init => binders.push("(σ' : State)".to_string()),
    }
    // インスタンスの見出しでは、引数を Quint の名前にならない名前（x₀ など）で束縛する。引数と定義が同じ名前だと
    // （`pure def p(p: int): bool`）、`Decidable (p p)` の関数の位置が引数を指してしまうため。
    let mut instance_binders = binders.clone();
    let mut instance_args = Vec::new();
    for (index, (param, ty)) in params.iter().zip(&param_tys).enumerate() {
      let (inner, lean) = scope.with(&param.name, Kind::Value);
      scope = inner;
      let ty = self.lean_ty(ty, def.id)?;
      binders.push(format!("({lean} : {ty})"));
      let instance_arg = format!("x{}", subscript(index));
      instance_binders.push(format!("({instance_arg} : {ty})"));
      instance_args.push(instance_arg);
    }
    let name = ident(&def.name);
    let head = if binders.is_empty() { name.clone() } else { format!("{name} {}", binders.join(" ")) };
    let state_args: Vec<&str> = match mode {
      | TranslationMode::Pure => vec![],
      | TranslationMode::Read => vec!["σ"],
      | TranslationMode::Step => vec!["σ", "σ'"],
      | TranslationMode::Init => vec!["σ'"],
    };
    let applied = {
      let mut parts = vec![name.clone()];
      parts.extend(state_args.iter().map(|state| (*state).to_string()));
      parts.extend(instance_args.iter().cloned());
      parts.join(" ")
    };
    let mut blocks = Vec::new();
    let (text, partial, is_prop) = if mode.is_action() {
      (self.action(body, &scope)?, false, true)
    } else {
      let term = self.expr(body, &scope)?;
      let is_prop = *self.resolve(&result) == Ty::Bool;
      let term = if is_prop { term.into_prop() } else { term.into_value() };
      let partial = !term.defined.is_empty();
      if partial {
        let guard_name = format!("{}_defined", def.name);
        self.reserve(&guard_name, def.id)?;
        let guard_head = head.replacen(&name, &ident(&guard_name), 1);
        blocks.push(format!(
          "/-- `{}` を Quint が実行時のエラーなしに評価できる条件。 -/\ndef {guard_head} : Prop :=\n  {}",
          def.name,
          conjunction(&term.defined)
        ));
        blocks.push(decidable(
          &instance_binders,
          &guard_name,
          &applied.replacen(&name, &ident(&guard_name), 1),
          term.defined.iter().any(|part| part.contains("let ")),
        ));
      }
      (term.text, partial, is_prop)
    };
    let result_ty = if is_prop { "Prop".to_string() } else { self.lean_ty(&result, def.id)? };
    blocks.insert(0, format!("def {head} : {result_ty} :=\n  {text}"));
    if is_prop {
      blocks.insert(1, decidable(&instance_binders, &def.name, &applied, text.contains("let ")));
    }
    self.signatures.insert(def.name.clone(), Signature { mode, params: param_tys, result, partial });
    Ok(blocks)
  }

  fn reserve(&self, name: &str, at: u64) -> Translated<()> {
    if self.defs.contains_key(name) {
      return Err(self.at(at, &format!("変換器が作る名前 `{name}` と同じ名前の定義")));
    }
    Ok(())
  }

  pub(crate) fn signature_partial(&self, name: &str) -> bool {
    self.signatures.get(name).is_some_and(|signature| signature.partial)
  }

  /// The inductive types of the sum types and structures of the record types the definitions and the state use.
  pub(crate) fn types(&self) -> Translated<Vec<String>> {
    let mut used = BTreeSet::new();
    for (_, ty) in &self.vars {
      self.decls_in(ty, &mut used);
    }
    for def in self.defs.values() {
      if self.signatures.contains_key(&def.name) {
        let mut ids = Vec::new();
        collect_ids(&def.expr, &mut ids);
        ids.push(def.id);
        for id in ids {
          if let Some(ty) = self.ir.types.get(&id) {
            self.decls_in(ty, &mut used);
          }
        }
      }
    }
    // payload や欄の型が先に来るように、宣言の順に並べたうえで依存の順に置く。
    let mut emitted: Vec<TypeDecl> = Vec::new();
    let mut pending: Vec<TypeDecl> = (0..self.sums.len())
      .map(TypeDecl::Sum)
      .chain((0..self.records.len()).map(TypeDecl::Record))
      .filter(|decl| used.contains(decl))
      .collect();
    while !pending.is_empty() {
      let before = pending.len();
      pending.retain(|&decl| {
        let mut deps = BTreeSet::new();
        match decl {
          | TypeDecl::Sum(index) => {
            for (_, payload) in &self.sums[index].variants {
              self.decls_in(payload, &mut deps);
            }
          },
          | TypeDecl::Record(index) => {
            for (_, field) in &self.records[index].fields {
              self.decls_in(field, &mut deps);
            }
          },
        }
        deps.remove(&decl);
        if deps.iter().all(|dep| emitted.contains(dep)) {
          emitted.push(decl);
          false
        } else {
          true
        }
      });
      if pending.len() == before {
        let location = match pending[0] {
          | TypeDecl::Sum(index) => self.sums[index].name.clone(),
          | TypeDecl::Record(index) => self.records[index].name.clone(),
        };
        return Err(Unsupported { construct: "互いに参照する型".to_string(), location });
      }
    }
    emitted
      .into_iter()
      .map(|decl| match decl {
        | TypeDecl::Sum(index) => {
          let sum = &self.sums[index];
          let mut lines = vec![format!("inductive {} where", ident(&sum.name))];
          for (label, payload) in &sum.variants {
            if *payload == Ty::Tuple(Vec::new()) {
              lines.push(format!("  | {}", ident(label)));
            } else {
              lines.push(format!(
                "  | {} : {} → {}",
                ident(label),
                wrap(&self.lean_ty(payload, sum.id)?),
                ident(&sum.name)
              ));
            }
          }
          // Repr は導出しない。集合や写像を引数に持つ構成子で、Finset と Finmap に Repr がないため導出が失敗する。
          lines.push("  deriving DecidableEq, Inhabited".to_string());
          Ok(lines.join("\n"))
        },
        | TypeDecl::Record(index) => {
          let record = &self.records[index];
          let mut lines = vec![format!("structure {} where", ident(&record.name))];
          for (field_name, field_ty) in &record.fields {
            lines.push(format!("  {} : {}", ident(field_name), self.lean_ty(field_ty, record.id)?));
          }
          lines.push("  deriving DecidableEq, Inhabited".to_string());
          Ok(lines.join("\n"))
        },
      })
      .collect()
  }

  fn decls_in(&self, ty: &Ty, used: &mut BTreeSet<TypeDecl>) {
    match self.resolve(ty) {
      | ty @ (Ty::Named(_) | Ty::Sum(_)) => {
        if let Ok(index) = self.sum_of(ty, 0) {
          if used.insert(TypeDecl::Sum(index)) {
            for (_, payload) in &self.sums[index].variants.clone() {
              self.decls_in(payload, used);
            }
          }
        } else if let Ok(index) = self.record_of(ty, 0) {
          if used.insert(TypeDecl::Record(index)) {
            for (_, field) in &self.records[index].fields.clone() {
              self.decls_in(field, used);
            }
          }
        }
      },
      | ty @ Ty::Record(_) => {
        if let Ok(index) = self.record_of(ty, 0) {
          if used.insert(TypeDecl::Record(index)) {
            for (_, field) in &self.records[index].fields.clone() {
              self.decls_in(field, used);
            }
          }
        }
      },
      | Ty::Set(inner) | Ty::List(inner) => self.decls_in(inner, used),
      | Ty::Map(key, value) => {
        self.decls_in(key, used);
        self.decls_in(value, used);
      },
      | Ty::Tuple(members) | Ty::Oper(members, _) => {
        for member in members {
          self.decls_in(member, used);
        }
        if let Ty::Oper(_, result) = self.resolve(ty) {
          self.decls_in(result, used);
        }
      },
      | _ => {},
    }
  }

  /// The fields of `structure State`.
  pub(crate) fn state_fields(&self) -> Translated<Vec<String>> {
    self
      .vars
      .iter()
      .map(|(name, ty)| {
        let id = self.var_ids.get(name).copied().unwrap_or(0);
        Ok(format!("  {} : {}", ident(name), self.lean_ty(ty, id)?))
      })
      .collect()
  }

  pub(crate) fn vars(&self) -> &[(String, Ty)] {
    &self.vars
  }

  pub(crate) fn sum_name(&self, ty: &Ty) -> Option<String> {
    self.sum_of(ty, 0).ok().map(|index| self.sums[index].name.clone())
  }

  pub(crate) fn record_fields(&self, ty: &Ty) -> Option<(String, Vec<(String, Ty)>)> {
    self.record_of(ty, 0).ok().map(|index| {
      let record = &self.records[index];
      (record.name.clone(), record.fields.clone())
    })
  }

  pub(crate) fn resolved<'t>(&'t self, ty: &'t Ty) -> &'t Ty {
    self.resolve(ty)
  }

  pub(crate) fn variant_payload(&self, sum: &str, label: &str) -> Option<Ty> {
    let sum = self.sums.iter().find(|candidate| candidate.name == sum)?;
    sum.variants.iter().find(|(l, _)| l == label).map(|(_, payload)| payload.clone())
  }

  pub(crate) fn data_ty(&self, ty: &Ty) -> Translated<String> {
    self.lean_ty(ty, 0)
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum TypeDecl {
  Sum(usize),
  Record(usize),
}

fn decidable(binders: &[String], name: &str, applied: &str, has_let: bool) -> String {
  let binders = if binders.is_empty() { String::new() } else { format!(" {}", binders.join(" ")) };
  let step = if has_let { "dsimp only; " } else { "" };
  format!("instance{binders} : Decidable ({applied}) := by\n  unfold {}; {step}infer_instance", ident(name))
}

// 0 → ₀、12 → ₁₂。
fn subscript(index: usize) -> String {
  index
    .to_string()
    .chars()
    .map(|digit| char::from_u32(0x2080 + digit.to_digit(10).unwrap_or(0)).unwrap_or('₀'))
    .collect()
}
