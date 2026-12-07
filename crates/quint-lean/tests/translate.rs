//! Tests of the translation on `fixtures/small.qnt`, which uses constructs that `value_rules.qnt` does not.

use quint_lean::{Model, Target, Trace};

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
  assert!(lean.contains("def axiom_defined (n : Int) (d : Int) : Prop :=\n  d ≠ 0"), "{lean}");
  assert!(lean.contains("def «axiom» (n : Int) (d : Int) : Int :=\n  Int.tdiv n d"), "{lean}");
  assert!(lean.contains("axiom_defined (QMap.get LIMITS key) «opaque»"), "{lean}");
  assert!(lean.contains("key ∈ QMap.keys LIMITS"), "{lean}");
}

#[test]
fn every_boolean_val_of_the_main_module_is_an_invariant_with_a_statement() {
  let model = small();
  // 並びは中間表現の宣言の順で、.qnt に書いた順とは限らないので、集まりで比べる。
  let mut invariants = model.invariants();
  invariants.sort();
  assert_eq!(invariants, ["allPositive", "kIsSmall", "limitIsBounded", "onlyRedWhenOff", "seenIsCounted"]);
  let lean = definitions();
  assert!(lean.contains("def onlyRedWhenOff_stmt : Prop :=\n  ∀ σ, Reachable σ → onlyRedWhenOff σ"), "{lean}");
  assert!(lean.contains("def Init_exists_stmt : Prop :=\n  ∃ σ, Init σ"), "{lean}");
}

#[test]
fn the_obligations_name_every_statement() {
  let obligations = small().obligations().expect("small.qnt uses only supported constructs");
  assert!(obligations.contains("#check_quint_proofs [Quint.Small.Gen.Init_exists_stmt, "), "{obligations}");
  for invariant in ["allPositive", "kIsSmall", "limitIsBounded", "onlyRedWhenOff", "seenIsCounted"] {
    assert!(obligations.contains(&format!("Quint.Small.Gen.{invariant}_stmt")), "{obligations}");
  }
}

#[test]
fn the_probe_records_every_invariant_of_the_state_before() {
  let probe = small().probe("./small").expect("no name of small.qnt starts with lean_probe_");
  let mut variables = probe.variables.clone();
  variables.sort();
  assert_eq!(
    variables,
    [
      "lean_probe_allPositive",
      "lean_probe_kIsSmall",
      "lean_probe_limitIsBounded",
      "lean_probe_onlyRedWhenOff",
      "lean_probe_seenIsCounted"
    ]
  );
  for invariant in ["allPositive", "kIsSmall", "limitIsBounded", "onlyRedWhenOff", "seenIsCounted"] {
    assert!(probe.text.contains(&format!("lean_probe_{invariant}' = {invariant}")), "{}", probe.text);
    assert!(probe.text.contains(&format!("lean_probe_{invariant}' = false")), "{}", probe.text);
  }
}

const TRACE: &str = r##"{
  "#meta": {},
  "vars": ["light", "limit", "on", "lean_probe_onlyRedWhenOff", "lean_probe_limitIsBounded", "lean_probe_allPositive",
    "lean_probe_kIsSmall", "lean_probe_seenIsCounted", "seen", "table"],
  "states": [
    { "#meta": { "index": 0 }, "light": { "tag": "Red", "value": { "#tup": [] } }, "limit": { "#bigint": "0" },
      "on": false, "lean_probe_onlyRedWhenOff": false, "lean_probe_limitIsBounded": false,
      "lean_probe_allPositive": false, "lean_probe_kIsSmall": false, "lean_probe_seenIsCounted": false,
      "seen": { "#set": [] }, "table": { "#map": [] } },
    { "#meta": { "index": 1 }, "light": { "tag": "Blinking", "value": { "#bigint": "18446744073709551616" } },
      "limit": { "#bigint": "9223372036854775808" }, "on": true, "lean_probe_onlyRedWhenOff": true,
      "lean_probe_limitIsBounded": false, "lean_probe_allPositive": true, "lean_probe_kIsSmall": true,
      "lean_probe_seenIsCounted": true, "seen": { "#set": [{ "#bigint": "0" }] },
      "table": { "#map": [["b", { "#bigint": "9223372036854775808" }]] } }
  ]
}"##;

#[test]
fn a_trace_becomes_states_and_the_propositions_each_state_and_step_must_satisfy() {
  let trace = Trace { label: "種 1".to_string(), itf: TRACE.to_string(), invariants_hold_at_end: false };
  let checks = small().itf_checks(&[trace]).expect("the trace is ITF of the probe");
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

#[test]
fn the_last_state_is_checked_when_quint_found_every_invariant_true() {
  let trace = Trace { label: "種 1".to_string(), itf: TRACE.to_string(), invariants_hold_at_end: true };
  let checks = small().itf_checks(&[trace]).expect("the trace is ITF of the probe");
  assert!(checks.contains("theorem t0_s1_onlyRedWhenOff : onlyRedWhenOff t0_s1 := by decide"), "{checks}");
  assert!(checks.contains("theorem t0_s1_limitIsBounded : limitIsBounded t0_s1 := by decide"), "{checks}");
}

#[test]
fn lean_keywords_are_quoted_where_they_are_declared_and_used() {
  let lean = definitions();
  assert!(lean.contains("def «axiom» (n : Int) (d : Int) : Int :="), "{lean}");
  assert!(lean.contains("def «opaque» : Int :="), "{lean}");
  assert!(lean.contains("«axiom» (QMap.get LIMITS key) «opaque»"), "{lean}");
}

#[test]
fn a_binder_hides_neither_the_predicate_nor_the_collection() {
  let lean = definitions();
  assert!(lean.contains("∀ ξ ∈ "), "{lean}");
  assert!(lean.contains(", x ξ"), "{lean}");
  // `k.forall(k => k < 3)`: the binder is renamed so that it does not capture the set `k`.
  assert!(lean.contains("∀ ξ ∈ k, ξ < (3 : Int)"), "{lean}");
}

#[test]
fn a_duplicate_map_key_keeps_the_last_value_as_quint_does() {
  assert!(definitions().contains("List.toFinmap (entries.reverse.map fun entry => ⟨entry.1, entry.2⟩)"));
}

#[test]
fn a_parameter_named_like_its_definition_is_not_recursion() {
  assert!(definitions().contains("def succ (succ : Int) : Int :="));
}

#[test]
fn a_state_and_a_sum_type_with_sets_and_maps_derive_no_repr() {
  let lean = definitions();
  // 欄の並びは中間表現の状態変数の順。
  assert!(lean.contains("  seen : Finset Int\n"), "{lean}");
  assert!(lean.contains("  table : QMap String Int\n"), "{lean}");
  let state = &lean[lean.find("structure State where").expect("the state is declared")..];
  assert!(state.contains("  deriving DecidableEq\n\n"), "{state}");
  assert!(
    lean.contains("  | Hold : (Finset Int) → Holder\n  | Nothing\n  deriving DecidableEq, Inhabited\n"),
    "{lean}"
  );
}

#[test]
fn a_parameter_named_like_its_predicate_does_not_hide_it_in_the_instance() {
  let lean = definitions();
  assert!(lean.contains("def x (x : Int) : Prop :=\n  x > (0 : Int)"), "{lean}");
  assert!(lean.contains("instance (x₀ : Int) : Decidable (x x₀) := by"), "{lean}");
}
