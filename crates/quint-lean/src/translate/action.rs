//! The translation of actions: `all`, `any`, assignments, `nondet`, and calls of other actions.

use alloc::{
  format,
  string::{String, ToString},
  vec,
  vec::Vec,
};

use super::{collect_names, Mode, Scope, Signature, Translated, Translator};
use crate::{
  ir::{Expr, ExprKind},
  term::{conjunction, disjunction, ident, wrap, Kind, Term},
};

impl Translator<'_> {
  pub(super) fn action(&mut self, e: &Expr, scope: &Scope) -> Translated<String> {
    match &e.kind {
      | ExprKind::App(opcode, args) if opcode == "actionAll" => {
        let parts = args.iter().map(|arg| self.action(arg, scope)).collect::<Translated<Vec<_>>>()?;
        Ok(conjunction(&parts))
      },
      | ExprKind::App(opcode, args) if opcode == "actionAny" => {
        let parts = args.iter().map(|arg| self.action(arg, scope)).collect::<Translated<Vec<_>>>()?;
        Ok(disjunction(&parts))
      },
      | ExprKind::App(opcode, args) if opcode == "assign" => {
        let [target, value] = args.as_slice() else { return Err(self.at(e.id, "引数の数が違う代入")) };
        let ExprKind::Name(var) = &target.kind else {
          return Err(self.at(e.id, "状態変数でないものへの代入"));
        };
        if !self.vars.iter().any(|(name, _)| name == var) {
          return Err(self.at(e.id, "状態変数でないものへの代入"));
        }
        let value = self.expr(value, scope)?.into_value();
        let mut parts = value.defined;
        parts.push(format!("σ'.{} = {}", ident(var), wrap(&value.text)));
        Ok(conjunction(&parts))
      },
      | ExprKind::App(opcode, args) if opcode == "ite" => {
        let [condition, then, otherwise] = args.as_slice() else {
          return Err(self.at(e.id, "引数の数が違う if"));
        };
        let condition = self.expr(condition, scope)?.into_prop();
        let then = self.action(then, scope)?;
        let otherwise = self.action(otherwise, scope)?;
        let mut positive = condition.defined.clone();
        positive.push(condition.text.clone());
        positive.push(then);
        let mut negative = condition.defined;
        negative.push(format!("¬{}", wrap(&condition.text)));
        negative.push(otherwise);
        Ok(disjunction(&[conjunction(&positive), conjunction(&negative)]))
      },
      | ExprKind::App(opcode, args) if matches!(self.signatures.get(opcode.as_str()), Some(s) if s.mode == Mode::Step || s.mode == Mode::Init) =>
      {
        let signature = self.signatures[opcode.as_str()].clone();
        self.action_call(e, opcode, &signature, args, scope)
      },
      | ExprKind::Name(name) if matches!(self.signatures.get(name.as_str()), Some(s) if s.mode == Mode::Step || s.mode == Mode::Init) =>
      {
        let signature = self.signatures[name.as_str()].clone();
        self.action_call(e, name, &signature, &[], scope)
      },
      | ExprKind::App(opcode, _)
        if matches!(opcode.as_str(), "then" | "reps" | "expect" | "fail" | "assert" | "next") =>
      {
        Err(self.at(e.id, &format!("action の演算子 `{opcode}`")))
      },
      | ExprKind::Let(def, body) if def.qualifier == "nondet" => {
        let ExprKind::App(opcode, args) = &def.expr.kind else { return Err(self.at(def.id, "oneOf でない nondet")) };
        let [set] = args.as_slice() else { return Err(self.at(def.id, "oneOf でない nondet")) };
        if opcode != "oneOf" {
          return Err(self.at(def.id, "oneOf でない nondet"));
        }
        let mut outside = Vec::new();
        collect_names(set, &mut outside);
        let set = self.expr(set, scope)?.into_value();
        let (inner, binder) = scope.bind(&def.name, Kind::Value, &outside);
        let body = self.action(body, &inner)?;
        let mut parts = set.defined;
        parts.push(format!("∃ {binder} ∈ {}, {body}", wrap(&set.text)));
        Ok(conjunction(&parts))
      },
      | ExprKind::Let(def, body) => {
        let term =
          self.let_in(e, def, body, scope, |translator, body, scope| translator.action(body, scope).map(Term::prop))?;
        Ok(term.holds())
      },
      | _ => Ok(self.expr(e, scope)?.holds()),
    }
  }

  fn action_call(
    &mut self,
    e: &Expr,
    name: &str,
    signature: &Signature,
    args: &[Expr],
    scope: &Scope,
  ) -> Translated<String> {
    let states: &[&str] = match (signature.mode, scope.mode) {
      | (Mode::Step, Mode::Step) => &["σ", "σ'"],
      | (Mode::Init, Mode::Init) => &["σ'"],
      | _ => return Err(self.at(e.id, "init と step の両方から使う action")),
    };
    let args = self.values(args, scope)?;
    let mut parts = Vec::new();
    let mut call = vec![ident(name)];
    call.extend(states.iter().map(|state| (*state).to_string()));
    for arg in args {
      parts.extend(arg.defined);
      call.push(wrap(&arg.text));
    }
    parts.push(call.join(" "));
    Ok(conjunction(&parts))
  }
}
