//! The translation of actions: `all`, `any`, assignments, `nondet`, and calls of other actions.

use alloc::{
  collections::BTreeSet,
  format,
  string::{String, ToString},
  vec,
  vec::Vec,
};

use fraktory_tool_decision::quint_lean::{
  decide_action_call, decide_let_binding, ActionCallVerdict, LetBindingVerdict, OpcodeCategory, QualifierKind,
};

use super::{collect_names, Scope, Signature, Translated, Translator};
use crate::{
  ir::{Expr, ExprKind},
  term::{conjunction, disjunction, ident, wrap, Kind},
};

struct ActionClause {
  text: String,
  free: BTreeSet<String>,
}

fn free_locals(e: &Expr, scope: &Scope) -> BTreeSet<String> {
  let mut names = Vec::new();
  collect_names(e, &mut names);
  names.into_iter().filter_map(|name| scope.find(&name).map(|local| local.lean.clone())).collect()
}

fn join_clauses(clauses: &[ActionClause]) -> String {
  let texts: Vec<String> = clauses.iter().map(|clause| clause.text.clone()).collect();
  conjunction(&texts)
}

impl Translator<'_> {
  pub(super) fn action(&mut self, e: &Expr, scope: &Scope) -> Translated<String> {
    if let ExprKind::App(opcode, args) = &e.kind {
      if opcode == "actionAny" {
        let parts = args.iter().map(|arg| self.action(arg, scope)).collect::<Translated<Vec<_>>>()?;
        return Ok(disjunction(&parts));
      }
    }
    let clauses = self.action_clauses(e, scope)?;
    Ok(join_clauses(&clauses))
  }

  fn action_clauses(&mut self, e: &Expr, scope: &Scope) -> Translated<Vec<ActionClause>> {
    match &e.kind {
      | ExprKind::App(opcode, args) if opcode == "actionAll" => {
        let mut out = Vec::new();
        for arg in args {
          out.extend(self.action_clauses(arg, scope)?);
        }
        Ok(out)
      },
      | ExprKind::App(opcode, _) if opcode == "actionAny" => {
        Ok(vec![ActionClause { text: self.action(e, scope)?, free: free_locals(e, scope) }])
      },
      | ExprKind::App(opcode, args) if opcode == "assign" => {
        let [target, value] = args.as_slice() else { return Err(self.at(e.id, "引数の数が違う代入")) };
        let ExprKind::Name(var) = &target.kind else {
          return Err(self.at(e.id, "状態変数でないものへの代入"));
        };
        if !self.vars.iter().any(|(name, _)| name == var) {
          return Err(self.at(e.id, "状態変数でないものへの代入"));
        }
        let free = free_locals(value, scope);
        let value = self.expr(value, scope)?.into_value();
        let mut out: Vec<ActionClause> =
          value.defined.into_iter().map(|text| ActionClause { text, free: free.clone() }).collect();
        out.push(ActionClause { text: format!("σ'.{} = {}", ident(var), wrap(&value.text)), free });
        Ok(out)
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
        Ok(vec![ActionClause {
          text: disjunction(&[conjunction(&positive), conjunction(&negative)]),
          free: free_locals(e, scope),
        }])
      },
      | ExprKind::App(opcode, args) if matches!(self.signatures.get(opcode.as_str()), Some(s) if s.mode.is_action()) =>
      {
        let signature = self.signatures[opcode.as_str()].clone();
        let text = self.action_call(e, opcode, &signature, args, scope)?;
        Ok(vec![ActionClause { text, free: free_locals(e, scope) }])
      },
      | ExprKind::Name(name) if matches!(self.signatures.get(name.as_str()), Some(s) if s.mode.is_action()) => {
        let signature = self.signatures[name.as_str()].clone();
        let text = self.action_call(e, name, &signature, &[], scope)?;
        Ok(vec![ActionClause { text, free: free_locals(e, scope) }])
      },
      | ExprKind::App(opcode, _)
        if OpcodeCategory::classify_bytes(opcode.as_bytes()) == OpcodeCategory::UnsupportedActionOp =>
      {
        Err(self.at(e.id, &format!("action の演算子 `{opcode}`")))
      },
      | ExprKind::Let(def, body) => {
        match decide_let_binding(QualifierKind::parse_bytes(def.qualifier.as_bytes()), true) {
          | LetBindingVerdict::BindNondet => {
            let ExprKind::App(opcode, args) = &def.expr.kind else {
              return Err(self.at(def.id, "oneOf でない nondet"));
            };
            let [set] = args.as_slice() else { return Err(self.at(def.id, "oneOf でない nondet")) };
            if opcode != "oneOf" {
              return Err(self.at(def.id, "oneOf でない nondet"));
            }
            let mut outside_names = Vec::new();
            collect_names(set, &mut outside_names);
            let set_free = free_locals(set, scope);
            let set = self.expr(set, scope)?.into_value();
            let (inner, binder) = scope.bind(&def.name, Kind::Value, &outside_names);
            let body_clauses = self.action_clauses(body, &inner)?;
            let (inside, outside): (Vec<_>, Vec<_>) =
              body_clauses.into_iter().partition(|clause| clause.free.contains(&binder));
            let mut out: Vec<ActionClause> =
              set.defined.into_iter().map(|text| ActionClause { text, free: set_free.clone() }).collect();
            out.extend(outside);
            let mut exists_free = set_free;
            for clause in &inside {
              exists_free.extend(clause.free.iter().filter(|name| *name != &binder).cloned());
            }
            out.push(ActionClause {
              text: format!("∃ {binder} ∈ {}, {}", wrap(&set.text), join_clauses(&inside)),
              free: exists_free,
            });
            Ok(out)
          },
          | LetBindingVerdict::BindVal => {
            let bound_free = free_locals(&def.expr, scope);
            let bound = self.expr(&def.expr, scope)?;
            let (inner, binder) = scope.with(&def.name, bound.kind);
            let body_clauses = self.action_clauses(body, &inner)?;
            let (inside, outside): (Vec<_>, Vec<_>) =
              body_clauses.into_iter().partition(|clause| clause.free.contains(&binder));
            let (pure_on_x, rest): (Vec<_>, Vec<_>) = inside
              .into_iter()
              .partition(|clause| clause.free.iter().all(|name| name == &binder || bound_free.contains(name)));
            let mut out: Vec<ActionClause> =
              bound.defined.into_iter().map(|text| ActionClause { text, free: bound_free.clone() }).collect();
            out.extend(outside);
            if !pure_on_x.is_empty() {
              out.push(ActionClause {
                text: format!("let {binder} := {}; {}", bound.text, join_clauses(&pure_on_x)),
                free: bound_free.clone(),
              });
            }
            if !rest.is_empty() {
              let mut rest_free = bound_free;
              for clause in &rest {
                rest_free.extend(clause.free.iter().filter(|name| *name != &binder).cloned());
              }
              out.push(ActionClause {
                text: format!("let {binder} := {}; {}", bound.text, join_clauses(&rest)),
                free: rest_free,
              });
            }
            Ok(out)
          },
          | LetBindingVerdict::UnsupportedLetOperator | LetBindingVerdict::UnsupportedNondetOutsideAction => {
            Err(self.at(e.id, "let で定義する演算子"))
          },
        }
      },
      | _ => Ok(vec![ActionClause { text: self.expr(e, scope)?.holds(), free: free_locals(e, scope) }]),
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
    let states: &[&str] = match decide_action_call(signature.mode, scope.mode) {
      | ActionCallVerdict::PassCurrentAndNext => &["σ", "σ'"],
      | ActionCallVerdict::PassNextOnly => &["σ'"],
      | ActionCallVerdict::ForbiddenMixedAction => return Err(self.at(e.id, "init と step の両方から使う action")),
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
