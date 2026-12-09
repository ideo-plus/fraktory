//! The translation of a Quint module into Lean definitions and the statements to prove.
//!
//! The table of what becomes what is in `docs/quint-lean.md`. Every construct outside the table stops the
//! translation with [`Unsupported`], which names the construct and where it is.

use alloc::{
  collections::{BTreeMap, BTreeSet},
  format,
  string::{String, ToString},
  vec,
  vec::Vec,
};

mod action;
mod collection;
mod declaration;

use fraktory_tool_decision::quint_lean::{
  decide_let_binding, decide_record_match, decide_state_arg, decide_tuple_arity, decide_var_access, is_generated_name,
  is_invariant_definition, is_valid_tuple_item_index, LetBindingVerdict, OpcodeCategory, QualifierKind,
  RecordMatchVerdict, StateArgVerdict, TranslationMode, TupleSupportVerdict,
};

use crate::{
  ir::{Decl, Def, Expr, ExprKind, Ir, Ty},
  source_map::SourceMap,
  term::{conjunction, disjunction, ident, int_literal, string_literal, wrap, Kind, Term},
};

/// A construct the translation does not handle, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Unsupported {
  pub(crate) construct: String,
  pub(crate) location: String,
}

pub(crate) type Translated<T> = Result<T, Unsupported>;

#[derive(Clone, Debug)]
struct Local {
  quint: String,
  lean: String,
  kind: Kind,
}

#[derive(Clone, Debug)]
struct Scope {
  mode: TranslationMode,
  locals: Vec<Local>,
}

impl Scope {
  fn find(&self, name: &str) -> Option<&Local> {
    self.locals.iter().rev().find(|local| local.quint == name)
  }

  fn with(&self, quint: &str, kind: Kind) -> (Scope, String) {
    let lean = if quint.starts_with('ξ') { quint.to_string() } else { ident(quint) };
    let mut scope = self.clone();
    scope.locals.push(Local { quint: quint.to_string(), lean: lean.clone(), kind });
    (scope, lean)
  }

  /// A binder that no Quint name can take (Quint names are ASCII), so it neither hides nor is hidden by a Quint name.
  fn fresh(&self) -> String {
    let mut index = 0usize;
    loop {
      let name = if index == 0 { "ξ".to_string() } else { format!("ξ{index}") };
      if !self.locals.iter().any(|local| local.lean == name) {
        return name;
      }
      index += 1;
    }
  }

  /// Binds a Quint name. When the name collides with a generated Lean name or occurs free in `outside` (the
  /// collection the binder ranges over, which Lean puts under the binder), the Lean binder takes a fresh name so that
  /// it does not capture it.
  pub(crate) fn bind(&self, quint: &str, kind: Kind, outside: &[String]) -> (Scope, String) {
    let lean = if is_generated_name(quint.as_bytes()) || outside.iter().any(|name| name == quint) {
      self.fresh()
    } else {
      ident(quint)
    };
    let mut scope = self.clone();
    scope.locals.push(Local { quint: quint.to_string(), lean: lean.clone(), kind });
    (scope, lean)
  }
}

/// A sum type: its name and its constructors with their payload types (`Tuple([])` for none).
#[derive(Clone, Debug)]
struct SumType {
  id: u64,
  name: String,
  variants: Vec<(String, Ty)>,
}

/// A record type: its name and its fields with their types.
#[derive(Clone, Debug)]
struct RecordType {
  id: u64,
  name: String,
  fields: Vec<(String, Ty)>,
}

/// How a top-level definition is used in Lean.
#[derive(Clone, Debug)]
struct Signature {
  mode: TranslationMode,
  params: Vec<Ty>,
  result: Ty,
  /// Whether the definition has a `_defined` companion (its body can fail at run time).
  partial: bool,
}

/// The invariants of the main module: its `val`s of type `bool`.
pub(crate) fn invariants(ir: &Ir) -> Vec<String> {
  ir.modules
    .iter()
    .flat_map(|module| {
      let in_main = module.name == ir.main;
      module.declarations.iter().filter_map(move |decl| match decl {
        | Decl::Def(def)
          if is_invariant_definition(
            in_main,
            QualifierKind::parse_bytes(def.qualifier.as_bytes()),
            ir.types.get(&def.id) == Some(&Ty::Bool),
          ) =>
        {
          Some(def.name.clone())
        },
        | _ => None,
      })
    })
    .collect()
}

pub(crate) struct Translator<'a> {
  ir: &'a Ir,
  source_map: &'a SourceMap,
  defs: BTreeMap<String, &'a Def>,
  vars: Vec<(String, Ty)>,
  /// The declaration of every state variable, for the location of an unsupported type.
  var_ids: BTreeMap<String, u64>,
  aliases: BTreeMap<String, Ty>,
  sums: Vec<SumType>,
  records: Vec<RecordType>,
  /// Constructor definitions: the name of the definition to (sum type index, label).
  constructors: BTreeMap<String, (usize, String)>,
  signatures: BTreeMap<String, Signature>,
  /// The definition being translated, for the location of an unsupported construct.
  current: String,
}

impl<'a> Translator<'a> {
  pub(crate) fn new(ir: &'a Ir, source_map: &'a SourceMap) -> Translated<Translator<'a>> {
    let mut translator = Translator {
      ir,
      source_map,
      defs: BTreeMap::new(),
      vars: Vec::new(),
      var_ids: BTreeMap::new(),
      aliases: BTreeMap::new(),
      sums: Vec::new(),
      records: Vec::new(),
      constructors: BTreeMap::new(),
      signatures: BTreeMap::new(),
      current: String::new(),
    };
    for module in &ir.modules {
      let main = module.name == ir.main;
      for decl in &module.declarations {
        match decl {
          | Decl::Def(def) if def.name.starts_with("q::") => {},
          | Decl::Def(def) => {
            if translator.defs.insert(def.name.clone(), def).is_some() {
              return Err(translator.at(def.id, &format!("同じ名前の定義 `{}` が2つある", def.name)));
            }
          },
          | Decl::Var { id, name, ty } if main => {
            translator.vars.push((name.clone(), ty.clone()));
            translator.var_ids.insert(name.clone(), *id);
          },
          | Decl::Var { id, .. } => return Err(translator.at(*id, "取り込んだモジュールの状態変数")),
          | Decl::TypeDef { id, name, ty: Some(Ty::Sum(variants)) } => {
            translator.sums.push(SumType { id: *id, name: name.clone(), variants: variants.clone() })
          },
          | Decl::TypeDef { id, name, ty: Some(Ty::Record(fields)) } => {
            translator.records.push(RecordType { id: *id, name: name.clone(), fields: fields.clone() })
          },
          | Decl::TypeDef { name, ty: Some(ty), .. } => {
            translator.aliases.insert(name.clone(), ty.clone());
          },
          | Decl::TypeDef { id, .. } => return Err(translator.at(*id, "中身のない型の宣言")),
          | Decl::Const { id, .. } => return Err(translator.at(*id, "定数の宣言（const）")),
          | Decl::Other { kind, .. } if kind == "import" || kind == "export" => {},
          | Decl::Other { id, kind } => return Err(translator.at(*id, &format!("宣言 `{kind}`"))),
        }
      }
    }
    for (index, sum) in translator.sums.iter().enumerate() {
      for (label, _) in &sum.variants {
        translator.constructors.insert(label.clone(), (index, label.clone()));
      }
    }
    // 構成子の定義（`Mdiamond` や `BuiltIn`）は、型の宣言の構成子と同じ名前で、本体が variant である。
    let mut stray = Vec::new();
    for (name, def) in &translator.defs {
      let (_, body) = def.params_and_body();
      if matches!(&body.kind, ExprKind::App(opcode, _) if opcode == "variant")
        && !translator.constructors.contains_key(name)
      {
        stray.push(def.id);
      }
    }
    if let Some(id) = stray.first() {
      return Err(translator.at(*id, "型の宣言の外の variant"));
    }
    Ok(translator)
  }

  fn at(&self, id: u64, construct: &str) -> Unsupported {
    let location = match self.source_map.locate(id) {
      | Some(place) if self.current.is_empty() => place,
      | Some(place) => format!("{place}（定義 `{}` の中）", self.current),
      | None if self.current.is_empty() => "場所の分からない宣言".to_string(),
      | None => format!("定義 `{}` の中", self.current),
    };
    Unsupported { construct: construct.to_string(), location }
  }

  fn ty_of(&self, id: u64) -> Translated<&'a Ty> {
    self.ir.types.get(&id).ok_or_else(|| self.at(id, "型の表にない式"))
  }

  fn resolve<'t>(&'t self, ty: &'t Ty) -> &'t Ty {
    let mut current = ty;
    while let Ty::Named(name) = current {
      match self.aliases.get(name) {
        | Some(target) => current = target,
        | None => break,
      }
    }
    current
  }

  fn sum_of(&self, ty: &Ty, at: u64) -> Translated<usize> {
    match self.resolve(ty) {
      | Ty::Named(name) => {
        self.sums.iter().position(|sum| &sum.name == name).ok_or_else(|| self.at(at, &format!("型 `{name}`")))
      },
      | Ty::Sum(variants) => {
        let labels: BTreeSet<&str> = variants.iter().map(|(label, _)| label.as_str()).collect();
        self
          .sums
          .iter()
          .position(|sum| sum.variants.iter().map(|(label, _)| label.as_str()).collect::<BTreeSet<_>>() == labels)
          .ok_or_else(|| self.at(at, "型の宣言のない和型"))
      },
      | _ => Err(self.at(at, "和型でない値の match")),
    }
  }

  fn record_of(&self, ty: &Ty, at: u64) -> Translated<usize> {
    match self.resolve(ty) {
      | Ty::Named(name) => {
        self.records.iter().position(|record| &record.name == name).ok_or_else(|| self.at(at, &format!("型 `{name}`")))
      },
      | Ty::Record(fields) => {
        let mut matches = self.records.iter().enumerate().filter(|(_, record)| {
          record.fields.len() == fields.len()
            && record.fields.iter().all(|(name, expected)| {
              fields.iter().any(|(actual_name, actual)| actual_name == name && self.ty_equiv(expected, actual))
            })
        });
        let (first, count) = match (matches.next(), matches.next()) {
          | (None, _) => (None, 0),
          | (Some((index, _)), None) => (Some(index), 1),
          | (Some(_), Some(_)) => (None, 2),
        };
        match decide_record_match(count) {
          | RecordMatchVerdict::Unique => match first {
            | Some(index) => Ok(index),
            | None => Err(self.at(at, "型の宣言のないレコード")),
          },
          | RecordMatchVerdict::Ambiguous => Err(self.at(at, "同じ欄のレコード型が複数ある")),
          | RecordMatchVerdict::Undeclared => Err(self.at(at, "型の宣言のないレコード")),
        }
      },
      | _ => Err(self.at(at, "レコードでない値の欄の参照")),
    }
  }

  fn ty_equiv(&self, a: &Ty, b: &Ty) -> bool {
    match (self.resolve(a), self.resolve(b)) {
      | (Ty::Int, Ty::Int) | (Ty::Bool, Ty::Bool) | (Ty::Str, Ty::Str) => true,
      | (Ty::Set(x), Ty::Set(y)) | (Ty::List(x), Ty::List(y)) => self.ty_equiv(x, y),
      | (Ty::Map(k1, v1), Ty::Map(k2, v2)) => self.ty_equiv(k1, k2) && self.ty_equiv(v1, v2),
      | (Ty::Tuple(xs), Ty::Tuple(ys)) => xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| self.ty_equiv(x, y)),
      | (x @ (Ty::Named(_) | Ty::Sum(_)), y @ (Ty::Named(_) | Ty::Sum(_))) => {
        if let (Ok(i), Ok(j)) = (self.sum_of(x, 0), self.sum_of(y, 0)) {
          return i == j;
        }
        matches!((x, y), (Ty::Named(n1), Ty::Named(n2)) if n1 == n2)
      },
      | (Ty::Named(name), Ty::Record(fields)) | (Ty::Record(fields), Ty::Named(name)) => {
        self.records.iter().find(|record| &record.name == name).is_some_and(|record| {
          record.fields.len() == fields.len()
            && record.fields.iter().all(|(f, t)| fields.iter().any(|(af, at)| af == f && self.ty_equiv(t, at)))
        })
      },
      | (Ty::Record(xs), Ty::Record(ys)) => {
        xs.len() == ys.len() && xs.iter().all(|(f, t)| ys.iter().any(|(yf, yt)| yf == f && self.ty_equiv(t, yt)))
      },
      | _ => false,
    }
  }

  /// The Lean type of a Quint type used as data.
  fn lean_ty(&self, ty: &Ty, at: u64) -> Translated<String> {
    Ok(match self.resolve(ty) {
      | Ty::Int => "Int".to_string(),
      | Ty::Bool => "Bool".to_string(),
      | Ty::Str => "String".to_string(),
      | Ty::Named(name) => {
        if let Some(sum) = self.sums.iter().find(|sum| &sum.name == name) {
          ident(&sum.name)
        } else if let Some(record) = self.records.iter().find(|record| &record.name == name) {
          ident(&record.name)
        } else {
          return Err(self.at(at, &format!("型 `{name}`")));
        }
      },
      | Ty::Sum(_) => ident(&self.sums[self.sum_of(ty, at)?].name),
      | Ty::Record(_) => ident(&self.records[self.record_of(ty, at)?].name),
      | Ty::Set(elem) => format!("Finset {}", wrap(&self.lean_ty(elem, at)?)),
      | Ty::List(elem) => format!("List {}", wrap(&self.lean_ty(elem, at)?)),
      | Ty::Map(key, value) => format!("QMap {} {}", wrap(&self.lean_ty(key, at)?), wrap(&self.lean_ty(value, at)?)),
      | Ty::Tuple(members) => match decide_tuple_arity(members.len()) {
        | TupleSupportVerdict::Unit => "Unit".to_string(),
        | TupleSupportVerdict::Product => {
          let members = members
            .iter()
            .map(|member| self.lean_ty(member, at).map(|ty| wrap(&ty)))
            .collect::<Translated<Vec<_>>>()?;
          format!("({})", members.join(" × "))
        },
        | TupleSupportVerdict::UnsupportedSingleton => return Err(self.at(at, "要素が1つのタプル")),
      },
      | Ty::Oper(..) => return Err(self.at(at, "演算子を値として使うこと")),
      | Ty::Var(_) => return Err(self.at(at, "多相の型（型変数）")),
    })
  }

  /// The definitions reachable from the roots, each after every definition it uses.
  fn ordered(&self, roots: &[String]) -> Translated<Vec<&'a Def>> {
    let mut done = BTreeSet::new();
    let mut visiting = BTreeSet::new();
    let mut order = Vec::new();
    for root in roots {
      self.visit(root, &mut done, &mut visiting, &mut order)?;
    }
    Ok(order)
  }

  fn visit(
    &self,
    name: &str,
    done: &mut BTreeSet<String>,
    visiting: &mut BTreeSet<String>,
    order: &mut Vec<&'a Def>,
  ) -> Translated<()> {
    if done.contains(name) || self.constructors.contains_key(name) {
      return Ok(());
    }
    let Some(def) = self.defs.get(name) else { return Ok(()) };
    if !visiting.insert(name.to_string()) {
      return Err(self.at(def.id, &format!("再帰する定義 `{name}`")));
    }
    let mut used = Vec::new();
    collect_names(&def.expr, &mut used);
    for callee in used {
      self.visit(&callee, done, visiting, order)?;
    }
    visiting.remove(name);
    done.insert(name.to_string());
    order.push(def);
    Ok(())
  }

  fn expr(&mut self, e: &Expr, scope: &Scope) -> Translated<Term> {
    match &e.kind {
      | ExprKind::Int(digits) => Ok(Term::value(int_literal(digits))),
      | ExprKind::Bool(true) => Ok(Term::prop("True".to_string())),
      | ExprKind::Bool(false) => Ok(Term::prop("False".to_string())),
      | ExprKind::Str(text) => Ok(Term::value(string_literal(text))),
      | ExprKind::Name(name) => self.name(e, name, scope),
      | ExprKind::App(opcode, args) => self.app(e, opcode, args, scope),
      | ExprKind::Lambda(..) => Err(self.at(e.id, "集合の演算の引数の外の lambda")),
      | ExprKind::Let(def, body) => {
        self.let_in(e, def, body, scope, |translator, body, scope| translator.expr(body, scope))
      },
    }
  }

  fn name(&mut self, e: &Expr, name: &str, scope: &Scope) -> Translated<Term> {
    if let Some(local) = scope.find(name) {
      return Ok(Term { text: local.lean.clone(), defined: Vec::new(), kind: local.kind });
    }
    if let Some((index, label)) = self.constructors.get(name) {
      if self.sums[*index].variants.iter().any(|(l, payload)| l == label && *payload != Ty::Tuple(Vec::new())) {
        return Err(self.at(e.id, "引数を取る構成子を値として使うこと"));
      }
      return Ok(Term::value(format!("{}.{}", ident(&self.sums[*index].name), ident(label))));
    }
    if let Some((_, ty)) = self.vars.iter().find(|(var, _)| var == name) {
      let state = match decide_var_access(scope.mode) {
        | StateArgVerdict::PassCurrentState => "σ",
        | StateArgVerdict::ForbiddenReadInPure => return Err(self.at(e.id, "pure の定義の中の状態変数")),
        | StateArgVerdict::ForbiddenReadInInit => return Err(self.at(e.id, "init の中で今の状態を読むこと")),
        | StateArgVerdict::NoState | StateArgVerdict::ForbiddenActionAsExpr => {
          return Err(self.at(e.id, "pure の定義の中の状態変数"));
        },
      };
      let _ = ty;
      return Ok(Term::value(format!("{state}.{}", ident(name))));
    }
    let Some(signature) = self.signatures.get(name).cloned() else {
      return Err(self.at(e.id, &format!("名前 `{name}`")));
    };
    if signature.mode.is_action() {
      return Err(self.at(e.id, "action を式として使うこと"));
    }
    if !signature.params.is_empty() {
      return Err(self.at(e.id, "引数を取る定義を値として使うこと"));
    }
    let state = self.state_arg(signature.mode, scope.mode, e.id)?;
    self.call(name, &signature, state, Vec::new())
  }

  fn state_arg(&self, callee: TranslationMode, caller: TranslationMode, at: u64) -> Translated<Option<&'static str>> {
    match decide_state_arg(callee, caller) {
      | StateArgVerdict::NoState => Ok(None),
      | StateArgVerdict::PassCurrentState => Ok(Some("σ")),
      | StateArgVerdict::ForbiddenReadInPure => Err(self.at(at, "pure の定義から状態を読む定義を呼ぶこと")),
      | StateArgVerdict::ForbiddenReadInInit => Err(self.at(at, "init の中で今の状態を読むこと")),
      | StateArgVerdict::ForbiddenActionAsExpr => Err(self.at(at, "action を式として使うこと")),
    }
  }

  fn call(&self, name: &str, signature: &Signature, state: Option<&str>, args: Vec<Term>) -> Translated<Term> {
    let mut parts = vec![ident(name)];
    parts.extend(state.map(str::to_string));
    let mut defined = Vec::new();
    let mut arg_texts = Vec::new();
    for arg in args {
      let arg = arg.into_value();
      defined.extend(arg.defined);
      arg_texts.push(wrap(&arg.text));
    }
    parts.extend(arg_texts.iter().cloned());
    if signature.partial {
      let mut guard = vec![ident(&format!("{name}_defined"))];
      guard.extend(state.map(str::to_string));
      guard.extend(arg_texts);
      defined.push(guard.join(" "));
    }
    let text = parts.join(" ");
    Ok(if *self.resolve(&signature.result) == Ty::Bool {
      Term::prop(text).with_defined(defined)
    } else {
      Term::value(text).with_defined(defined)
    })
  }

  fn values(&mut self, args: &[Expr], scope: &Scope) -> Translated<Vec<Term>> {
    args.iter().map(|arg| self.expr(arg, scope).map(Term::into_value)).collect()
  }

  fn props(&mut self, args: &[Expr], scope: &Scope) -> Translated<Vec<Term>> {
    args.iter().map(|arg| self.expr(arg, scope).map(Term::into_prop)).collect()
  }

  fn binary(&mut self, e: &Expr, args: &[Expr], scope: &Scope, op: &str, kind: Kind) -> Translated<Term> {
    let terms = self.values(args, scope)?;
    let [left, right] = <[Term; 2]>::try_from(terms).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
    let text = format!("{} {op} {}", wrap(&left.text), wrap(&right.text));
    let defined = [left.defined, right.defined].concat();
    Ok(Term { text, defined, kind })
  }

  fn app(&mut self, e: &Expr, opcode: &str, args: &[Expr], scope: &Scope) -> Translated<Term> {
    match opcode {
      | "iadd" => self.binary(e, args, scope, "+", Kind::Value),
      | "isub" => self.binary(e, args, scope, "-", Kind::Value),
      | "imul" => self.binary(e, args, scope, "*", Kind::Value),
      | "idiv" | "imod" => {
        let terms = self.values(args, scope)?;
        let [dividend, divisor] = <[Term; 2]>::try_from(terms).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        // Quint のシミュレーターも Apalache も 0 の方向へ切り捨てるので、Lean の `/`（Euclid の割り算）でなく tdiv を使う。
        let function = if opcode == "idiv" { "Int.tdiv" } else { "Int.tmod" };
        let text = format!("{function} {} {}", wrap(&dividend.text), wrap(&divisor.text));
        let mut defined = [dividend.defined, divisor.defined].concat();
        defined.push(format!("{} ≠ 0", wrap(&divisor.text)));
        Ok(Term::value(text).with_defined(defined))
      },
      | "iuminus" => {
        let [operand] =
          <[Term; 1]>::try_from(self.values(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        Ok(Term::value(format!("(-{})", wrap(&operand.text))).with_defined(operand.defined))
      },
      | "ilt" => self.binary(e, args, scope, "<", Kind::Prop),
      | "ilte" => self.binary(e, args, scope, "≤", Kind::Prop),
      | "igt" => self.binary(e, args, scope, ">", Kind::Prop),
      | "igte" => self.binary(e, args, scope, "≥", Kind::Prop),
      | "eq" | "neq" => {
        let [first, _] = args else { return Err(self.at(e.id, "引数の数が違う演算")) };
        let operand = self.ty_of(first.id)?;
        if *self.resolve(operand) == Ty::Bool {
          let [left, right] =
            <[Term; 2]>::try_from(self.props(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
          let iff = format!("{} ↔ {}", wrap(&left.text), wrap(&right.text));
          let text = if opcode == "eq" { iff } else { format!("¬{}", wrap(&iff)) };
          Ok(Term::prop(text).with_defined([left.defined, right.defined].concat()))
        } else {
          self.binary(e, args, scope, if opcode == "eq" { "=" } else { "≠" }, Kind::Prop)
        }
      },
      | "and" | "or" | "implies" | "iff" => self.logic(e, opcode, args, scope),
      | "not" => {
        let [operand] =
          <[Term; 1]>::try_from(self.props(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        Ok(Term::prop(format!("¬{}", wrap(&operand.text))).with_defined(operand.defined))
      },
      | "ite" => self.ite(e, args, scope),
      | _ => match OpcodeCategory::classify_bytes(opcode.as_bytes()) {
        | OpcodeCategory::Collection => self.collection(e, opcode, args, scope),
        | OpcodeCategory::MatchVariant => self.match_variant(e, args, scope),
        | OpcodeCategory::UnsupportedRecordOp => Err(self.at(e.id, "レコードの更新（with）・fieldNames")),
        | OpcodeCategory::UnsupportedListOp => Err(self.at(e.id, &format!("リストの演算子 `{opcode}`"))),
        | OpcodeCategory::UnsupportedVariant => Err(self.at(e.id, "型の宣言の外の variant")),
        | OpcodeCategory::UnsupportedOneOf => Err(self.at(e.id, "nondet の外の oneOf")),
        | OpcodeCategory::UnsupportedSetFold => Err(self.at(e.id, "集合の fold")),
        | OpcodeCategory::Arithmetic
        | OpcodeCategory::PartialArithmetic
        | OpcodeCategory::Comparison
        | OpcodeCategory::Logic
        | OpcodeCategory::Conditional
        | OpcodeCategory::UnsupportedActionOp
        | OpcodeCategory::UserDefined => {
          if let Some((index, label)) = self.constructors.get(opcode).cloned() {
            let [payload] =
              <[Term; 1]>::try_from(self.values(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う構成子"))?;
            let text = format!("{}.{} {}", ident(&self.sums[index].name), ident(&label), wrap(&payload.text));
            Ok(Term::value(text).with_defined(payload.defined))
          } else {
            match self.signatures.get(opcode).cloned() {
              | Some(signature) if !signature.mode.is_action() => {
                let state = self.state_arg(signature.mode, scope.mode, e.id)?;
                let args = self.values(args, scope)?;
                self.call(opcode, &signature, state, args)
              },
              | Some(_) => Err(self.at(e.id, "action を式として使うこと")),
              | None => Err(self.at(e.id, &format!("演算子 `{opcode}`"))),
            }
          }
        },
      },
    }
  }

  // and、or、implies、iff。Quint は左から評価し、結果が決まれば右を評価しない。定義されている条件もそれに合わせる。
  fn logic(&mut self, e: &Expr, opcode: &str, args: &[Expr], scope: &Scope) -> Translated<Term> {
    let terms = self.props(args, scope)?;
    if opcode == "iff" {
      let [left, right] = <[Term; 2]>::try_from(terms).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
      return Ok(
        Term::prop(format!("{} ↔ {}", wrap(&left.text), wrap(&right.text)))
          .with_defined([left.defined, right.defined].concat()),
      );
    }
    let mut defined = Vec::new();
    let mut before: Vec<String> = Vec::new();
    for term in &terms {
      if !term.defined.is_empty() {
        let guard = conjunction(&term.defined);
        defined.push(if before.is_empty() {
          guard
        } else {
          format!("{} → {}", wrap(&conjunction(&before)), wrap(&guard))
        });
      }
      before.push(match opcode {
        | "or" => format!("¬{}", wrap(&term.text)),
        | _ => term.text.clone(),
      });
    }
    let texts: Vec<String> = terms.into_iter().map(|term| term.text).collect();
    let text = match opcode {
      | "and" => conjunction(&texts),
      | "or" => disjunction(&texts),
      | _ => {
        let [premise, conclusion] = <[String; 2]>::try_from(texts).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        format!("{} → {}", wrap(&premise), wrap(&conclusion))
      },
    };
    Ok(Term::prop(text).with_defined(defined))
  }

  fn ite(&mut self, e: &Expr, args: &[Expr], scope: &Scope) -> Translated<Term> {
    let [condition, then, otherwise] = args else { return Err(self.at(e.id, "引数の数が違う if")) };
    let condition = self.expr(condition, scope)?.into_prop();
    let boolean = *self.resolve(self.ty_of(e.id)?) == Ty::Bool;
    let (then, otherwise) = if boolean {
      (self.expr(then, scope)?.into_prop(), self.expr(otherwise, scope)?.into_prop())
    } else {
      (self.expr(then, scope)?.into_value(), self.expr(otherwise, scope)?.into_value())
    };
    let c = wrap(&condition.text);
    let mut defined = condition.defined.clone();
    if !then.defined.is_empty() {
      defined.push(format!("{c} → {}", wrap(&conjunction(&then.defined))));
    }
    if !otherwise.defined.is_empty() {
      defined.push(format!("¬{c} → {}", wrap(&conjunction(&otherwise.defined))));
    }
    Ok(if boolean {
      Term::prop(format!("({c} → {}) ∧ (¬{c} → {})", wrap(&then.text), wrap(&otherwise.text))).with_defined(defined)
    } else {
      Term::value(format!("if {} then {} else {}", condition.text, then.text, otherwise.text)).with_defined(defined)
    })
  }

  // 集合の map、filter、forall、exists。引数の演算子は lambda か、引数を1つ取る定義の名前。
  fn set_operator(&mut self, e: &Expr, opcode: &str, args: &[Expr], scope: &Scope) -> Translated<Term> {
    let [set_expr, operator] = args else { return Err(self.at(e.id, "引数の数が違う集合の演算")) };
    let set = self.expr(set_expr, scope)?.into_value();
    let mut outside = Vec::new();
    collect_names(set_expr, &mut outside);
    let (binder, body) = self.unary_operator(operator, scope, &outside)?;
    let body = if opcode == "map" { body.into_value() } else { body.into_prop() };
    let s = wrap(&set.text);
    let mut defined = set.defined.clone();
    if !body.defined.is_empty() {
      defined.push(format!("∀ {binder} ∈ {s}, {}", conjunction(&body.defined)));
    }
    let (text, kind) = match opcode {
      | "map" => (format!("Finset.image (fun {binder} => {}) {s}", body.text), Kind::Value),
      | "filter" => (format!("Finset.filter (fun {binder} => {}) {s}", body.text), Kind::Value),
      | "forall" => (format!("∀ {binder} ∈ {s}, {}", body.text), Kind::Prop),
      | _ => (format!("∃ {binder} ∈ {s}, {}", body.text), Kind::Prop),
    };
    Ok(Term { text, defined, kind })
  }

  fn reserved_binders(&self, outside: &[String]) -> Vec<String> {
    let mut reserved = outside.to_vec();
    for (name, signature) in &self.signatures {
      if signature.partial {
        reserved.push(format!("{name}_defined"));
      }
    }
    reserved
  }

  fn unary_operator(&mut self, operator: &Expr, scope: &Scope, outside: &[String]) -> Translated<(String, Term)> {
    match &operator.kind {
      | ExprKind::Lambda(params, body) => {
        let [param] = params.as_slice() else { return Err(self.at(operator.id, "引数が1つでない lambda")) };
        let reserved = self.reserved_binders(outside);
        let (inner, binder) = scope.bind(&param.name, Kind::Value, &reserved);
        let binder = if param.name == "_" { "_".to_string() } else { binder };
        Ok((binder, self.expr(body, &inner)?))
      },
      | ExprKind::Name(name) => {
        // eta 展開の束縛変数は Quint の名前と重ならない名前にし、述語も集合も隠さない。
        let binder = scope.fresh();
        let (inner, lean) = scope.with(&binder, Kind::Value);
        let argument = Expr { id: operator.id, kind: ExprKind::Name(binder) };
        let call = Expr { id: operator.id, kind: ExprKind::App(name.clone(), vec![argument]) };
        Ok((lean, self.expr(&call, &inner)?))
      },
      | _ => Err(self.at(operator.id, "lambda でも定義の名前でもない集合の演算の引数")),
    }
  }

  fn binary_operator(
    &mut self,
    operator: &Expr,
    scope: &Scope,
    outside: &[String],
  ) -> Translated<(String, String, Term)> {
    match &operator.kind {
      | ExprKind::Lambda(params, body) => {
        let [first, second] = params.as_slice() else {
          return Err(self.at(operator.id, "引数が2つでない lambda"));
        };
        let reserved = self.reserved_binders(outside);
        let (inner1, acc) = scope.bind(&first.name, Kind::Value, &reserved);
        let acc = if first.name == "_" { "_".to_string() } else { acc };
        let (inner2, elem) = inner1.bind(&second.name, Kind::Value, &reserved);
        let elem = if second.name == "_" { "_".to_string() } else { elem };
        Ok((acc, elem, self.expr(body, &inner2)?))
      },
      | ExprKind::Name(name) => {
        let first = scope.fresh();
        let (inner1, acc) = scope.with(&first, Kind::Value);
        let second = inner1.fresh();
        let (inner2, elem) = inner1.with(&second, Kind::Value);
        let arg1 = Expr { id: operator.id, kind: ExprKind::Name(first) };
        let arg2 = Expr { id: operator.id, kind: ExprKind::Name(second) };
        let call = Expr { id: operator.id, kind: ExprKind::App(name.clone(), vec![arg1, arg2]) };
        Ok((acc, elem, self.expr(&call, &inner2)?))
      },
      | _ => Err(self.at(operator.id, "lambda でも定義の名前でもない foldl の引数")),
    }
  }

  fn item(&mut self, e: &Expr, args: &[Expr], scope: &Scope) -> Translated<Term> {
    let [tuple, index] = args else { return Err(self.at(e.id, "引数の数が違う item")) };
    let ExprKind::Int(index) = &index.kind else { return Err(self.at(e.id, "添字が整数の字句でない item")) };
    let Ty::Tuple(members) = self.resolve(self.ty_of(tuple.id)?).clone() else {
      return Err(self.at(e.id, "タプルでない値の item"));
    };
    let index: usize = index.parse().map_err(|_| self.at(e.id, "範囲の外の item"))?;
    if !is_valid_tuple_item_index(index, members.len()) {
      return Err(self.at(e.id, "範囲の外の item"));
    }
    let tuple = self.expr(tuple, scope)?.into_value();
    // Lean の積は右に入れ子になる。(a, b, c) は (a, (b, c)) なので、i 番目は .2 を i-1 回たどって .1 を取る（最後は .1 を取らない）。
    let mut path = String::new();
    for _ in 1..index {
      path.push_str(".2");
    }
    if index < members.len() {
      path.push_str(".1");
    }
    Ok(Term::value(format!("{}{path}", wrap(&tuple.text))).with_defined(tuple.defined))
  }

  fn match_variant(&mut self, e: &Expr, args: &[Expr], scope: &Scope) -> Translated<Term> {
    let Some((scrutinee, cases)) = args.split_first() else { return Err(self.at(e.id, "引数のない match")) };
    let index = self.sum_of(self.ty_of(scrutinee.id)?, scrutinee.id)?;
    let sum = self.sums[index].clone();
    let scrutinee = self.expr(scrutinee, scope)?.into_value();
    let mut arms = Vec::new();
    let mut guards = Vec::new();
    let mut partial = false;
    for case in cases.chunks(2) {
      let [label, handler] = case else { return Err(self.at(e.id, "形の崩れた match")) };
      let ExprKind::Str(label) = &label.kind else { return Err(self.at(e.id, "形の崩れた match")) };
      let ExprKind::Lambda(params, body) = &handler.kind else { return Err(self.at(e.id, "形の崩れた match")) };
      let [param] = params.as_slice() else { return Err(self.at(e.id, "形の崩れた match")) };
      let (pattern, inner) = if label == "_" {
        ("_".to_string(), scope.clone())
      } else {
        let Some((_, payload)) = sum.variants.iter().find(|(l, _)| l == label) else {
          return Err(self.at(e.id, &format!("型 `{}` にない構成子 `{label}`", sum.name)));
        };
        let constructor = format!("{}.{}", ident(&sum.name), ident(label));
        if *payload == Ty::Tuple(Vec::new()) || param.name == "_" {
          let pattern = if *payload == Ty::Tuple(Vec::new()) { constructor } else { format!("{constructor} _") };
          (pattern, scope.clone())
        } else {
          let (inner, binder) = scope.with(&param.name, Kind::Value);
          (format!("{constructor} {binder}"), inner)
        }
      };
      let body = self.expr(body, &inner)?.into_value();
      partial |= !body.defined.is_empty();
      guards.push(format!("| {pattern} => decide {}", wrap(&conjunction(&body.defined))));
      arms.push(format!("| {pattern} => {}", wrap(&body.text)));
    }
    let mut defined = scrutinee.defined.clone();
    if partial {
      // Prop を返す match は決定可能性を推論できないので、Bool を返す match にして true と比べる。
      defined.push(format!("(match {} with {}) = true", scrutinee.text, guards.join(" ")));
    }
    Ok(Term::value(format!("match {} with {}", scrutinee.text, arms.join(" "))).with_defined(defined))
  }

  fn let_in(
    &mut self,
    e: &Expr,
    def: &Def,
    body: &Expr,
    scope: &Scope,
    translate_body: impl FnOnce(&mut Self, &Expr, &Scope) -> Translated<Term>,
  ) -> Translated<Term> {
    match decide_let_binding(QualifierKind::parse_bytes(def.qualifier.as_bytes()), false) {
      | LetBindingVerdict::BindVal => {
        let bound = self.expr(&def.expr, scope)?;
        let (inner, binder) = scope.with(&def.name, bound.kind);
        let body = translate_body(self, body, &inner)?;
        let mut defined = bound.defined.clone();
        if !body.defined.is_empty() {
          defined.push(format!("let {binder} := {}; {}", bound.text, conjunction(&body.defined)));
        }
        Ok(Term { text: format!("let {binder} := {}; {}", bound.text, body.text), defined, kind: body.kind })
      },
      | LetBindingVerdict::UnsupportedNondetOutsideAction | LetBindingVerdict::BindNondet => {
        Err(self.at(e.id, "action の外の nondet"))
      },
      | LetBindingVerdict::UnsupportedLetOperator => Err(self.at(e.id, "let で定義する演算子")),
    }
  }
}

fn collect_names(e: &Expr, out: &mut Vec<String>) {
  collect_free_names(e, &mut Vec::new(), out);
}

// lambda の引数と let で束縛した名前は、その中では大域の定義を指さないので集めない。
fn collect_free_names(e: &Expr, bound: &mut Vec<String>, out: &mut Vec<String>) {
  match &e.kind {
    | ExprKind::Name(name) if !bound.contains(name) => out.push(name.clone()),
    | ExprKind::App(opcode, args) => {
      if !bound.contains(opcode) {
        out.push(opcode.clone());
      }
      for arg in args {
        collect_free_names(arg, bound, out);
      }
    },
    | ExprKind::Lambda(params, body) => {
      let depth = bound.len();
      bound.extend(params.iter().map(|param| param.name.clone()));
      collect_free_names(body, bound, out);
      bound.truncate(depth);
    },
    | ExprKind::Let(def, body) => {
      collect_free_names(&def.expr, bound, out);
      bound.push(def.name.clone());
      collect_free_names(body, bound, out);
      bound.pop();
    },
    | _ => {},
  }
}

fn collect_ids(e: &Expr, out: &mut Vec<u64>) {
  out.push(e.id);
  match &e.kind {
    | ExprKind::App(_, args) => {
      for arg in args {
        collect_ids(arg, out);
      }
    },
    | ExprKind::Lambda(params, body) => {
      out.extend(params.iter().map(|param| param.id));
      collect_ids(body, out);
    },
    | ExprKind::Let(def, body) => {
      out.push(def.id);
      collect_ids(&def.expr, out);
      collect_ids(body, out);
    },
    | _ => {},
  }
}
