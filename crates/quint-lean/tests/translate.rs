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

const RECORDS_AND_LISTS_IR: &str = r##"{
  "main": "m",
  "modules": [{
    "name": "m",
    "declarations": [
      {"kind":"typedef","id":1,"name":"Box","type":{"kind":"rec","fields":{"kind":"row","fields":[
        {"fieldName":"items","fieldType":{"kind":"list","elem":{"kind":"int"}}},
        {"fieldName":"ok","fieldType":{"kind":"bool"}}
      ],"other":{"kind":"empty"}}}},
      {"kind":"var","id":2,"name":"b","typeAnnotation":{"kind":"const","name":"Box"}},
      {"kind":"def","id":3,"name":"init","qualifier":"action","expr":{"kind":"app","id":4,"opcode":"assign","args":[
        {"kind":"name","id":5,"name":"b"},
        {"kind":"app","id":6,"opcode":"Rec","args":[
          {"kind":"str","id":7,"value":"items"},
          {"kind":"app","id":8,"opcode":"List","args":[{"kind":"int","id":9,"value":1}]},
          {"kind":"str","id":10,"value":"ok"},
          {"kind":"bool","id":11,"value":true}
        ]}
      ]}},
      {"kind":"def","id":12,"name":"step","qualifier":"action","expr":{"kind":"app","id":13,"opcode":"assign","args":[
        {"kind":"name","id":14,"name":"b"},
        {"kind":"name","id":15,"name":"b"}
      ]}},
      {"kind":"def","id":16,"name":"inv","qualifier":"val","expr":{"kind":"app","id":17,"opcode":"and","args":[
        {"kind":"app","id":18,"opcode":"in","args":[
          {"kind":"app","id":19,"opcode":"length","args":[{"kind":"app","id":20,"opcode":"field","args":[{"kind":"name","id":21,"name":"b"},{"kind":"str","id":22,"value":"items"}]}]},
          {"kind":"app","id":23,"opcode":"to","args":[{"kind":"int","id":24,"value":0},{"kind":"int","id":25,"value":5}]}
        ]},
        {"kind":"app","id":26,"opcode":"eq","args":[
          {"kind":"app","id":27,"opcode":"foldl","args":[
            {"kind":"app","id":28,"opcode":"concat","args":[
              {"kind":"app","id":29,"opcode":"field","args":[{"kind":"name","id":30,"name":"b"},{"kind":"str","id":31,"value":"items"}]},
              {"kind":"app","id":32,"opcode":"List","args":[]}
            ]},
            {"kind":"int","id":33,"value":0},
            {"kind":"lambda","id":34,"params":[{"id":35,"name":"acc"},{"id":36,"name":"x"}],"expr":{"kind":"app","id":37,"opcode":"iadd","args":[{"kind":"name","id":38,"name":"acc"},{"kind":"name","id":39,"name":"x"}]}}
          ]},
          {"kind":"app","id":40,"opcode":"nth","args":[
            {"kind":"app","id":41,"opcode":"field","args":[{"kind":"name","id":42,"name":"b"},{"kind":"str","id":43,"value":"items"}]},
            {"kind":"int","id":44,"value":0}
          ]}
        ]}
      ]}}
    ]
  }],
  "types": {
    "3":{"type":{"kind":"bool"}},
    "6":{"type":{"kind":"const","name":"Box"}},
    "8":{"type":{"kind":"list","elem":{"kind":"int"}}},
    "12":{"type":{"kind":"bool"}},
    "16":{"type":{"kind":"bool"}},
    "19":{"type":{"kind":"int"}},
    "20":{"type":{"kind":"list","elem":{"kind":"int"}}},
    "21":{"type":{"kind":"const","name":"Box"}},
    "23":{"type":{"kind":"set","elem":{"kind":"int"}}},
    "27":{"type":{"kind":"int"}},
    "28":{"type":{"kind":"list","elem":{"kind":"int"}}},
    "29":{"type":{"kind":"list","elem":{"kind":"int"}}},
    "30":{"type":{"kind":"const","name":"Box"}},
    "32":{"type":{"kind":"list","elem":{"kind":"int"}}},
    "40":{"type":{"kind":"int"}},
    "41":{"type":{"kind":"list","elem":{"kind":"int"}}},
    "42":{"type":{"kind":"const","name":"Box"}}
  }
}"##;

#[test]
fn records_lists_ranges_and_itf_values_translate() {
  let model = Model::read(RECORDS_AND_LISTS_IR, "{}", target()).expect("valid IR");
  let lean = model.definitions().expect("records, lists, and ranges are supported");
  assert!(
    lean.contains("structure Box where\n  items : List Int\n  ok : Bool\n  deriving DecidableEq, Inhabited"),
    "{lean}"
  );
  assert!(lean.contains("QInt.range (0 : Int) (5 : Int)"), "{lean}");
  assert!(lean.contains("List.foldl (fun acc x => acc + x) (0 : Int)"), "{lean}");
  assert!(lean.contains("QList.nth σ.b.items (0 : Int)"), "{lean}");
  assert!(lean.contains("def inv_defined (σ : State) : Prop :="), "{lean}");
  let trace = Trace {
    label: "種 1".to_string(),
    itf: r##"{"#meta":{},"vars":["b","lean_probe_inv"],"states":[{"#meta":{"index":0},"b":{"items":[{"#bigint":"1"}],"ok":true},"lean_probe_inv":false}]}"##.to_string(),
    invariants_hold_at_end: true,
  };
  let checks = model.itf_checks(&[trace]).expect("ITF supports records and lists");
  assert!(checks.contains("b := ({ items := ([(1 : Int)] : List Int), ok := true } : Box)"), "{checks}");
}

const FOLDL_COMPANION_COLLISION_IR: &str = r##"{
  "main": "m",
  "modules": [{
    "name": "m",
    "declarations": [
      {"kind":"var","id":1,"name":"x","typeAnnotation":{"kind":"int"}},
      {"kind":"def","id":2,"name":"divide","qualifier":"puredef","expr":{"kind":"lambda","id":3,"params":[
        {"id":4,"name":"a"},{"id":5,"name":"b"}
      ],"expr":{"kind":"app","id":6,"opcode":"idiv","args":[
        {"kind":"name","id":7,"name":"a"},{"kind":"name","id":8,"name":"b"}
      ]}}},
      {"kind":"def","id":9,"name":"init","qualifier":"action","expr":{"kind":"app","id":10,"opcode":"assign","args":[
        {"kind":"name","id":11,"name":"x"},{"kind":"int","id":12,"value":10}
      ]}},
      {"kind":"def","id":13,"name":"step","qualifier":"action","expr":{"kind":"app","id":14,"opcode":"assign","args":[
        {"kind":"name","id":15,"name":"x"},{"kind":"name","id":16,"name":"x"}
      ]}},
      {"kind":"def","id":17,"name":"inv","qualifier":"val","expr":{"kind":"app","id":18,"opcode":"eq","args":[
        {"kind":"app","id":19,"opcode":"foldl","args":[
          {"kind":"app","id":20,"opcode":"List","args":[{"kind":"int","id":21,"value":2}]},
          {"kind":"name","id":22,"name":"x"},
          {"kind":"lambda","id":23,"params":[
            {"id":24,"name":"acc"},{"id":25,"name":"divide_defined"}
          ],"expr":{"kind":"app","id":26,"opcode":"divide","args":[
            {"kind":"name","id":27,"name":"acc"},{"kind":"name","id":28,"name":"divide_defined"}
          ]}}
        ]},
        {"kind":"int","id":29,"value":5}
      ]}}
    ]
  }],
  "types": {
    "2":{"type":{"kind":"oper","args":[{"kind":"int"},{"kind":"int"}],"res":{"kind":"int"}}},
    "6":{"type":{"kind":"int"}},
    "9":{"type":{"kind":"bool"}},
    "13":{"type":{"kind":"bool"}},
    "17":{"type":{"kind":"bool"}},
    "19":{"type":{"kind":"int"}},
    "20":{"type":{"kind":"list","elem":{"kind":"int"}}},
    "26":{"type":{"kind":"int"}}
  }
}"##;

#[test]
fn a_foldl_binder_does_not_capture_generated_defined_predicates() {
  let model = Model::read(FOLDL_COMPANION_COLLISION_IR, "{}", target()).expect("valid IR");
  let lean = model.definitions().expect("foldl with companion name translates");
  assert!(lean.contains("fun acc ξ => divide acc ξ"), "{lean}");
  assert!(lean.contains("fun acc ξ => divide_defined acc ξ"), "{lean}");
  assert!(!lean.contains("fun acc divide_defined => divide_defined"), "{lean}");
}
