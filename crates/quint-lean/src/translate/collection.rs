//! The translation of sets, lists, records, tuples, and maps.

use alloc::{
  collections::BTreeMap,
  format,
  string::{String, ToString},
  vec::Vec,
};

use fraktory_tool_decision::quint_lean::{decide_tuple_arity, TupleSupportVerdict};

use super::{collect_names, Scope, Translated, Translator};
use crate::{
  ir::{Expr, ExprKind},
  term::{conjunction, ident, wrap, Kind, Term},
};

impl Translator<'_> {
  pub(super) fn collection(&mut self, e: &Expr, opcode: &str, args: &[Expr], scope: &Scope) -> Translated<Term> {
    match opcode {
      | "Set" => {
        let ty = self.lean_ty(self.ty_of(e.id)?, e.id)?;
        let members = self.values(args, scope)?;
        let defined = members.iter().flat_map(|member| member.defined.clone()).collect();
        let text = if members.is_empty() {
          format!("(∅ : {ty})")
        } else {
          format!("({{{}}} : {ty})", members.iter().map(|member| member.text.clone()).collect::<Vec<_>>().join(", "))
        };
        Ok(Term::value(text).with_defined(defined))
      },
      | "contains" | "in" => {
        let mut terms = self.values(args, scope)?;
        if opcode == "contains" {
          terms.reverse();
        }
        let [member, set] = <[Term; 2]>::try_from(terms).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        Ok(
          Term::prop(format!("{} ∈ {}", wrap(&member.text), wrap(&set.text)))
            .with_defined([member.defined, set.defined].concat()),
        )
      },
      | "subseteq" => self.binary(e, args, scope, "⊆", Kind::Prop),
      | "union" => self.binary(e, args, scope, "∪", Kind::Value),
      | "intersect" => self.binary(e, args, scope, "∩", Kind::Value),
      | "exclude" => self.binary(e, args, scope, "\\", Kind::Value),
      | "size" => {
        let [set] =
          <[Term; 1]>::try_from(self.values(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        Ok(Term::value(format!("(({}).card : Int)", set.text)).with_defined(set.defined))
      },
      | "map" | "filter" | "forall" | "exists" => self.set_operator(e, opcode, args, scope),
      | "to" => {
        let terms = self.values(args, scope)?;
        let [low, high] = <[Term; 2]>::try_from(terms).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        Ok(
          Term::value(format!("QInt.range {} {}", wrap(&low.text), wrap(&high.text)))
            .with_defined([low.defined, high.defined].concat()),
        )
      },
      | "List" => {
        let ty = self.lean_ty(self.ty_of(e.id)?, e.id)?;
        let members = self.values(args, scope)?;
        let defined = members.iter().flat_map(|member| member.defined.clone()).collect();
        let list = members.iter().map(|member| member.text.clone()).collect::<Vec<_>>().join(", ");
        Ok(Term::value(format!("([{list}] : {ty})")).with_defined(defined))
      },
      | "length" => {
        let [list] =
          <[Term; 1]>::try_from(self.values(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        Ok(Term::value(format!("(({}).length : Int)", list.text)).with_defined(list.defined))
      },
      | "concat" => self.binary(e, args, scope, "++", Kind::Value),
      | "nth" => {
        let [list, index] =
          <[Term; 2]>::try_from(self.values(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        let mut defined = [list.defined, index.defined].concat();
        let idx = wrap(&index.text);
        defined.push(format!("(0 : Int) ≤ {idx}"));
        defined.push(format!("{idx} < (({}).length : Int)", list.text));
        Ok(Term::value(format!("QList.nth {} {idx}", wrap(&list.text))).with_defined(defined))
      },
      | "indices" => {
        let [list] =
          <[Term; 1]>::try_from(self.values(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        Ok(Term::value(format!("QList.indices {}", wrap(&list.text))).with_defined(list.defined))
      },
      | "foldl" => self.foldl(e, args, scope),
      | "Rec" => self.record(e, args, scope),
      | "field" => self.field(e, args, scope),
      | "Tup" => {
        let members = self.values(args, scope)?;
        let defined = members.iter().flat_map(|member| member.defined.clone()).collect();
        match decide_tuple_arity(members.len()) {
          | TupleSupportVerdict::Unit => Ok(Term::value("()".to_string())),
          | TupleSupportVerdict::UnsupportedSingleton => Err(self.at(e.id, "要素が1つのタプル")),
          | TupleSupportVerdict::Product => Ok(
            Term::value(format!("({})", members.iter().map(|m| m.text.clone()).collect::<Vec<_>>().join(", ")))
              .with_defined(defined),
          ),
        }
      },
      | "item" => self.item(e, args, scope),
      | "Map" => {
        let ty = self.lean_ty(self.ty_of(e.id)?, e.id)?;
        let pairs = self.values(args, scope)?;
        let defined = pairs.iter().flat_map(|pair| pair.defined.clone()).collect();
        let list = pairs.iter().map(|pair| pair.text.clone()).collect::<Vec<_>>().join(", ");
        Ok(Term::value(format!("(QMap.ofList [{list}] : {ty})")).with_defined(defined))
      },
      | "keys" => {
        let [map] =
          <[Term; 1]>::try_from(self.values(args, scope)?).map_err(|_| self.at(e.id, "引数の数が違う演算"))?;
        Ok(Term::value(format!("QMap.keys {}", wrap(&map.text))).with_defined(map.defined))
      },
      | "get" | "set" | "put" => {
        let arity = if opcode == "get" { 2 } else { 3 };
        if args.len() != arity {
          return Err(self.at(e.id, "引数の数が違う演算"));
        }
        let terms = self.values(args, scope)?;
        let mut defined: Vec<String> = terms.iter().flat_map(|term| term.defined.clone()).collect();
        let texts: Vec<String> = terms.iter().map(|term| wrap(&term.text)).collect();
        if let (true, [map, key, ..]) = (opcode != "put", texts.as_slice()) {
          defined.push(format!("{key} ∈ QMap.keys {map}"));
        }
        let function = if opcode == "get" { "QMap.get" } else { "QMap.put" };
        Ok(Term::value(format!("{function} {}", texts.join(" "))).with_defined(defined))
      },
      | _ => Err(self.at(e.id, &format!("演算子 `{opcode}`"))),
    }
  }

  fn foldl(&mut self, e: &Expr, args: &[Expr], scope: &Scope) -> Translated<Term> {
    let [list_expr, init_expr, operator] = args else { return Err(self.at(e.id, "引数の数が違う演算")) };
    let list = self.expr(list_expr, scope)?.into_value();
    let init = self.expr(init_expr, scope)?.into_value();
    let mut outside = Vec::new();
    collect_names(list_expr, &mut outside);
    collect_names(init_expr, &mut outside);
    let (acc, elem, body) = self.binary_operator(operator, scope, &outside)?;
    let body = body.into_value();
    let mut defined = [list.defined, init.defined].concat();
    if !body.defined.is_empty() {
      defined.push(format!(
        "QList.foldlDefined {} {} (fun {acc} {elem} => {}) (fun {acc} {elem} => {})",
        wrap(&list.text),
        wrap(&init.text),
        body.text,
        conjunction(&body.defined)
      ));
    }
    let text = format!("List.foldl (fun {acc} {elem} => {}) {} {}", body.text, wrap(&init.text), wrap(&list.text));
    Ok(Term::value(text).with_defined(defined))
  }

  fn record(&mut self, e: &Expr, args: &[Expr], scope: &Scope) -> Translated<Term> {
    let index = self.record_of(self.ty_of(e.id)?, e.id)?;
    let record = self.records[index].clone();
    if !args.len().is_multiple_of(2) {
      return Err(self.at(e.id, "形の崩れたレコード"));
    }
    let mut values: BTreeMap<String, Term> = BTreeMap::new();
    let mut defined = Vec::new();
    for pair in args.chunks(2) {
      let [name, value] = pair else { return Err(self.at(e.id, "形の崩れたレコード")) };
      let ExprKind::Str(field_name) = &name.kind else { return Err(self.at(e.id, "形の崩れたレコード")) };
      let value = self.expr(value, scope)?.into_value();
      defined.extend(value.defined.clone());
      values.insert(field_name.clone(), value);
    }
    if values.len() != record.fields.len() {
      return Err(self.at(e.id, "欄の数が違うレコード"));
    }
    let mut fields = Vec::new();
    for (field_name, _) in &record.fields {
      let Some(value) = values.get(field_name) else {
        return Err(self.at(e.id, &format!("型 `{}` の欄 `{field_name}` がないレコード", record.name)));
      };
      fields.push(format!("{} := {}", ident(field_name), value.text));
    }
    Ok(Term::value(format!("({{ {} }} : {})", fields.join(", "), ident(&record.name))).with_defined(defined))
  }

  fn field(&mut self, e: &Expr, args: &[Expr], scope: &Scope) -> Translated<Term> {
    let [rec_expr, field_name] = args else { return Err(self.at(e.id, "引数の数が違う演算")) };
    let ExprKind::Str(field_name) = &field_name.kind else {
      return Err(self.at(e.id, "欄の名前が文字列でない field"));
    };
    let index = self.record_of(self.ty_of(rec_expr.id)?, rec_expr.id)?;
    if !self.records[index].fields.iter().any(|(name, _)| name == field_name) {
      return Err(self.at(e.id, &format!("型 `{}` にない欄 `{field_name}`", self.records[index].name)));
    }
    let rec = self.expr(rec_expr, scope)?.into_value();
    Ok(Term::value(format!("{}.{}", wrap(&rec.text), ident(field_name))).with_defined(rec.defined))
  }
}
