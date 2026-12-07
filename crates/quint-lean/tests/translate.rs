//! Tests of the translation on `fixtures/small.qnt`, which uses constructs that `value_rules.qnt` does not.

use quint_lean::{Model, Target};

fn target() -> Target {
  Target {
    source: "crates/quint-lean/tests/fixtures/small.qnt".to_string(),
    quint_version: "0.32.0".to_string(),
    command: "test".to_string(),
    namespace: "Quint.Small".to_string(),
    definitions_module: "Small.Gen".to_string(),
    proofs_module: "Small.Proofs".to_string(),
    checker_module: "Small.Checker".to_string(),
  }
}

fn small() -> Model {
  Model::read(include_str!("fixtures/small.ir.json"), include_str!("fixtures/small.map.json"), target())
    .expect("the fixture is the IR of quint compile")
}

fn definitions() -> String {
  small().definitions().expect("small.qnt uses only supported constructs")
}

#[test]
fn integers_beyond_u64_keep_every_digit() {
  assert!(definitions().contains("(18446744073709551616 : Int)"));
}

#[test]
fn a_constructor_with_a_payload_becomes_a_constructor_with_an_argument() {
  let lean = definitions();
  assert!(lean.contains("inductive Light where\n  | Red\n  | Green\n  | Blinking : Int → Light\n"), "{lean}");
}

#[test]
fn a_boolean_state_variable_is_bool_data() {
  let lean = definitions();
  assert!(lean.contains("  on : Bool\n"), "{lean}");
  assert!(lean.contains("σ'.on = (decide (¬(σ.on = true)))"), "{lean}");
}

#[test]
fn a_map_lookup_and_a_division_carry_the_condition_that_quint_raises_no_error() {
  let lean = definitions();
  assert!(lean.contains("def half_defined (n : Int) (d : Int) : Prop :=\n  d ≠ 0"), "{lean}");
  assert!(lean.contains("key ∈ QMap.keys LIMITS"), "{lean}");
}

#[test]
fn every_boolean_val_of_the_main_module_is_an_invariant_with_a_statement() {
  let model = small();
  // 中間表現の宣言の順（.qnt に書いた順とは限らない）。
  assert_eq!(model.invariants(), ["limitIsBounded", "onlyRedWhenOff"]);
  let lean = definitions();
  assert!(lean.contains("def onlyRedWhenOff_stmt : Prop :=\n  ∀ σ, Reachable σ → onlyRedWhenOff σ"), "{lean}");
  assert!(lean.contains("def Init_exists_stmt : Prop :=\n  ∃ σ, Init σ"), "{lean}");
}

#[test]
fn the_obligations_name_every_statement() {
  let obligations = small().obligations().expect("small.qnt uses only supported constructs");
  assert!(obligations.contains(
    "#check_quint_proofs [Quint.Small.Gen.Init_exists_stmt, Quint.Small.Gen.limitIsBounded_stmt, \
     Quint.Small.Gen.onlyRedWhenOff_stmt]"
  ));
}

#[test]
fn the_probe_records_every_invariant_of_the_state_before() {
  let probe = small().probe("./small").expect("no name of small.qnt starts with lean_probe_");
  assert_eq!(probe.variables, ["lean_probe_limitIsBounded", "lean_probe_onlyRedWhenOff"]);
  assert!(probe.text.contains(
    "action lean_probe_step = all { step, lean_probe_limitIsBounded' = limitIsBounded, \
     lean_probe_onlyRedWhenOff' = onlyRedWhenOff }"
  ));
}

const TRACE: &str = r##"{
  "#meta": {},
  "vars": ["light", "limit", "on", "lean_probe_onlyRedWhenOff", "lean_probe_limitIsBounded"],
  "states": [
    { "#meta": { "index": 0 }, "light": { "tag": "Red", "value": { "#tup": [] } }, "limit": { "#bigint": "0" },
      "on": false, "lean_probe_onlyRedWhenOff": false, "lean_probe_limitIsBounded": false },
    { "#meta": { "index": 1 }, "light": { "tag": "Blinking", "value": { "#bigint": "18446744073709551616" } },
      "limit": { "#bigint": "9223372036854775808" }, "on": true, "lean_probe_onlyRedWhenOff": true,
      "lean_probe_limitIsBounded": false }
  ]
}"##;

#[test]
fn a_trace_becomes_states_and_the_propositions_each_state_and_step_must_satisfy() {
  let checks = small().itf_checks(&[("種 1".to_string(), TRACE.to_string())]).expect("the trace is ITF of the probe");
  let state = checks.lines().find(|line| line.starts_with("def t0_s1 : State := {")).expect("state 1 is defined");
  for field in
    ["light := (Light.Blinking (18446744073709551616 : Int))", "on := true", "limit := (9223372036854775808 : Int)"]
  {
    assert!(state.contains(field), "{state}");
  }
  assert!(checks.contains("theorem t0_init : Init t0_s0 := by decide"));
  assert!(checks.contains("theorem t0_step1 : Next t0_s0 t0_s1 := by decide"));
  // 状態 0 の値は、状態 1 の記録にある。
  assert!(checks.contains("theorem t0_s0_onlyRedWhenOff : onlyRedWhenOff t0_s0 := by decide"));
  assert!(checks.contains("theorem t0_s0_limitIsBounded : ¬limitIsBounded t0_s0 := by decide"));
  assert!(!checks.contains("t0_s1_onlyRedWhenOff"), "the last state has no recorded value");
}
