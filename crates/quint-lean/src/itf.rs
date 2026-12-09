//! The trace check: states of an ITF trace as Lean values, and the propositions each state and step must satisfy.

use alloc::{
  format,
  string::{String, ToString},
  vec::Vec,
};

use fraktory_tool_decision::quint_lean::{decide_itf_invariant, ItfInvariantVerdict};

use crate::{
  ir::Ty,
  json::Json,
  term::{ident, int_literal, string_literal},
  translate::Translator,
};

/// The Lean checks of one trace: `Init` on the first state, `Next` on every step, the recorded value of every
/// invariant on every state but the last (its value is recorded in the state after it), and every invariant true on
/// the last state when Quint found them true along the whole trace.
pub(crate) fn checks(
  translator: &Translator<'_>,
  invariants: &[String],
  index: usize,
  label: &str,
  trace: &Json,
  invariants_hold_at_end: bool,
) -> Result<String, String> {
  let states = trace.get("states").and_then(Json::as_array).ok_or_else(|| format!("{label} に states がない"))?;
  if states.is_empty() {
    return Err(format!("{label} に状態がない"));
  }
  let mut out = format!("\n-- 実行記録 {label}（{} 状態）\n", states.len());
  let name = |state: usize| format!("t{index}_s{state}");
  for (position, state) in states.iter().enumerate() {
    let mut fields = Vec::new();
    for (var, ty) in translator.vars() {
      let value = state.get(var).ok_or_else(|| format!("{label} の状態 {position} に {var} がない"))?;
      fields.push(format!(
        "{} := {}",
        ident(var),
        lean_value(translator, value, ty).map_err(|error| format!("{label} の状態 {position} の {var}: {error}"))?
      ));
    }
    out.push_str(&format!("def {} : State := {{ {} }}\n", name(position), fields.join(", ")));
  }
  out.push_str(&format!("theorem t{index}_init : Init {} := by decide\n", name(0)));
  for position in 1..states.len() {
    out.push_str(&format!(
      "theorem t{index}_step{position} : Next {} {} := by decide\n",
      name(position - 1),
      name(position)
    ));
  }
  for position in 0..states.len() {
    for invariant in invariants {
      let recorder = format!("lean_probe_{invariant}");
      // 状態の値は次の状態の記録にある。最後の状態は記録がないので、Quint が全部の状態で不変条件を確かめた実行でだけ真と見る。
      let next_state = states.get(position + 1);
      let (has_next_state, recorder_present, recorder_value) = match next_state {
        | Some(next) => match next.get(&recorder) {
          | Some(Json::Bool(value)) => (true, true, *value),
          | _ => (true, false, false),
        },
        | None => (false, false, false),
      };
      let holds = match decide_itf_invariant(has_next_state, recorder_present, recorder_value, invariants_hold_at_end) {
        | ItfInvariantVerdict::ExpectTrue => true,
        | ItfInvariantVerdict::ExpectFalse => false,
        | ItfInvariantVerdict::MissingRecorder => {
          return Err(format!("{label} の状態 {} に記録 {recorder} がない", position + 1));
        },
        | ItfInvariantVerdict::SkipLastState => continue,
      };
      let state = name(position);
      let value =
        if holds { format!("{} {state}", ident(invariant)) } else { format!("¬{} {state}", ident(invariant)) };
      let proposition = if translator.signature_partial(invariant) {
        format!("{} {state} ∧ {value}", ident(&format!("{invariant}_defined")))
      } else {
        value
      };
      out.push_str(&format!("theorem {state}_{invariant} : {proposition} := by decide\n"));
    }
  }
  Ok(out)
}

// ITF の値を、状態変数の型に従って Lean の値にする。型ごとの形は docs/quint-lean.md の表のとおり。
fn lean_value(translator: &Translator<'_>, value: &Json, ty: &Ty) -> Result<String, String> {
  let data_ty = |ty: &Ty| translator.data_ty(ty).map_err(|unsupported| unsupported.construct);
  match translator.resolved(ty) {
    | Ty::Int => match value {
      | Json::Number(digits) => Ok(int_literal(digits)),
      | _ => match value.get("#bigint") {
        | Some(Json::String(digits)) => Ok(int_literal(digits)),
        | _ => Err("整数でない値".to_string()),
      },
    },
    | Ty::Bool => match value {
      | Json::Bool(true) => Ok("true".to_string()),
      | Json::Bool(false) => Ok("false".to_string()),
      | _ => Err("Boolean でない値".to_string()),
    },
    | Ty::Str => value.as_str().map(string_literal).ok_or_else(|| "文字列でない値".to_string()),
    | Ty::Set(elem) => {
      let members = value.get("#set").and_then(Json::as_array).ok_or_else(|| "集合でない値".to_string())?;
      let members = members.iter().map(|member| lean_value(translator, member, elem)).collect::<Result<Vec<_>, _>>()?;
      let ty = data_ty(&Ty::Set(elem.clone()))?;
      Ok(if members.is_empty() { format!("(∅ : {ty})") } else { format!("({{{}}} : {ty})", members.join(", ")) })
    },
    | Ty::List(elem) => {
      let members = value.as_array().ok_or_else(|| "リストでない値".to_string())?;
      let members = members.iter().map(|member| lean_value(translator, member, elem)).collect::<Result<Vec<_>, _>>()?;
      let ty = data_ty(&Ty::List(elem.clone()))?;
      Ok(format!("([{}] : {ty})", members.join(", ")))
    },
    | Ty::Map(key, item) => {
      let pairs = value.get("#map").and_then(Json::as_array).ok_or_else(|| "写像でない値".to_string())?;
      let pairs = pairs
        .iter()
        .map(|pair| match pair.as_array() {
          | Some([k, v]) => Ok(format!("({}, {})", lean_value(translator, k, key)?, lean_value(translator, v, item)?)),
          | _ => Err("鍵と値の組でない写像の要素".to_string()),
        })
        .collect::<Result<Vec<_>, _>>()?;
      Ok(format!("(QMap.ofList [{}] : {})", pairs.join(", "), data_ty(&Ty::Map(key.clone(), item.clone()))?))
    },
    | Ty::Tuple(members) => {
      let values = value.get("#tup").and_then(Json::as_array).ok_or_else(|| "タプルでない値".to_string())?;
      if values.len() != members.len() {
        return Err("要素の数が型と違うタプル".to_string());
      }
      let values =
        values.iter().zip(members).map(|(v, ty)| lean_value(translator, v, ty)).collect::<Result<Vec<_>, _>>()?;
      Ok(format!("({})", values.join(", ")))
    },
    | resolved @ (Ty::Named(_) | Ty::Sum(_) | Ty::Record(_)) => {
      if let Some(sum) = translator.sum_name(resolved) {
        let tag = value.get("tag").and_then(Json::as_str).ok_or_else(|| "tag のない和型の値".to_string())?;
        let payload_ty = translator.variant_payload(&sum, tag).ok_or_else(|| format!("型 {sum} にない構成子 {tag}"))?;
        if payload_ty == Ty::Tuple(Vec::new()) {
          Ok(format!("{}.{}", ident(&sum), ident(tag)))
        } else {
          let payload = value.get("value").ok_or_else(|| "value のない和型の値".to_string())?;
          Ok(format!("({}.{} {})", ident(&sum), ident(tag), lean_value(translator, payload, &payload_ty)?))
        }
      } else if let Some((record_name, fields)) = translator.record_fields(resolved) {
        let mut rendered = Vec::new();
        for (field_name, field_ty) in &fields {
          let field_value =
            value.get(field_name).ok_or_else(|| format!("レコード {record_name} に欄 {field_name} がない"))?;
          rendered.push(format!("{} := {}", ident(field_name), lean_value(translator, field_value, field_ty)?));
        }
        Ok(format!("({{ {} }} : {})", rendered.join(", "), ident(&record_name)))
      } else {
        Err("和型でもレコードでもない値".to_string())
      }
    },
    | _ => data_ty(ty).map(|_| String::new()).and(Err("対応しない型の値".to_string())),
  }
}
