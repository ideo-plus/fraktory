//! The translation of sets, tuples, and maps.

use alloc::{
  format,
  string::{String, ToString},
  vec::Vec,
};

use super::{Scope, Translated, Translator};
use crate::{
  ir::Expr,
  term::{wrap, Kind, Term},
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
      | "Tup" => {
        let members = self.values(args, scope)?;
        let defined = members.iter().flat_map(|member| member.defined.clone()).collect();
        match members.len() {
          | 0 => Ok(Term::value("()".to_string())),
          | 1 => Err(self.at(e.id, "要素が1つのタプル")),
          | _ => Ok(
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
}
