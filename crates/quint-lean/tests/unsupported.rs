//! A construct outside the translation table stops the translation with the construct and its place in the source.

use quint_lean::{Error, Model, Target};

fn target(source: &str) -> Target {
  Target {
    source: source.to_string(),
    quint_version: "0.32.0".to_string(),
    command: "test".to_string(),
    namespace: "Quint.Unsupported".to_string(),
    definitions_module: "Unsupported.Gen".to_string(),
    proofs_module: "Unsupported.Proofs".to_string(),
    checker_module: "Unsupported.Checker".to_string(),
  }
}

#[test]
fn a_set_fold_is_named_with_its_place() {
  let model = Model::read(
    include_str!("fixtures/unsupported_fold.ir.json"),
    include_str!("fixtures/unsupported_fold.map.json"),
    target("unsupported_fold.qnt"),
  )
  .expect("the fixture is the IR of quint compile");
  let error = model.definitions().expect_err("fold is outside the table");
  assert_eq!(
    error,
    Error::Unsupported {
      construct: "集合の fold".to_string(),
      location: "crates/quint-lean/tests/fixtures/unsupported_fold.qnt:7:26（定義 `step` の中）".to_string(),
    }
  );
  assert_eq!(
    error.to_string(),
    "crates/quint-lean/tests/fixtures/unsupported_fold.qnt:7:26（定義 `step` の中）: 変換器が対応しない構文: 集合の fold"
  );
}

#[test]
fn a_record_update_is_named_with_its_place() {
  let model = Model::read(
    include_str!("fixtures/unsupported_record.ir.json"),
    include_str!("fixtures/unsupported_record.map.json"),
    target("unsupported_record.qnt"),
  )
  .expect("the fixture is the IR of quint compile");
  let Error::Unsupported { construct, location } = model.definitions().expect_err("record update is outside the table")
  else {
    panic!("not an unsupported construct");
  };
  assert_eq!(construct, "レコードの更新（with）・fieldNames");
  assert!(location.starts_with("crates/quint-lean/tests/fixtures/unsupported_record.qnt:"), "{location}");
}

#[test]
fn input_that_is_not_json_is_named() {
  let error = Model::read("{", "{}", target("x.qnt")).expect_err("not JSON");
  assert!(matches!(error, Error::Json { ref what, .. } if what == "中間表現"), "{error:?}");
}

// 宣言が x、init、step と、壊した式を本体に持つ不変条件 broken だけの、最小の中間表現。
fn broken(expr: &str) -> String {
  format!(
    r#"{{"main":"m","modules":[{{"name":"m","declarations":[
      {{"kind":"var","id":1,"name":"x","typeAnnotation":{{"kind":"int"}}}},
      {{"kind":"def","id":2,"name":"init","qualifier":"action","expr":{{"kind":"app","id":3,"opcode":"assign",
        "args":[{{"kind":"name","id":4,"name":"x"}},{{"kind":"int","id":5,"value":0}}]}}}},
      {{"kind":"def","id":6,"name":"step","qualifier":"action","expr":{{"kind":"app","id":7,"opcode":"assign",
        "args":[{{"kind":"name","id":8,"name":"x"}},{{"kind":"name","id":9,"name":"x"}}]}}}},
      {{"kind":"def","id":10,"name":"broken","qualifier":"val","expr":{expr}}}
    ]}}],"types":{{"2":{{"type":{{"kind":"bool"}}}},"6":{{"type":{{"kind":"bool"}}}},"10":{{"type":{{"kind":"bool"}}}}}}}}"#
  )
}

#[test]
fn an_operator_with_missing_arguments_is_named_instead_of_panicking() {
  let cases = [
    r#"{"kind":"app","id":11,"opcode":"eq","args":[]}"#,
    r#"{"kind":"app","id":11,"opcode":"get","args":[{"kind":"name","id":12,"name":"x"}]}"#,
    r#"{"kind":"app","id":11,"opcode":"put","args":[{"kind":"name","id":12,"name":"x"},{"kind":"int","id":13,"value":1}]}"#,
  ];
  for expr in cases {
    let model = Model::read(&broken(expr), "{}", target("broken.qnt")).expect("the IR is well-formed JSON");
    let error = model.definitions().expect_err("the operator lacks arguments");
    assert_eq!(
      error,
      Error::Unsupported {
        construct: "引数の数が違う演算".to_string(), location: "定義 `broken` の中".to_string()
      },
      "{expr}"
    );
  }
}

#[test]
fn an_unsupported_payload_type_is_named_at_its_type_declaration() {
  let model = Model::read(
    include_str!("fixtures/unsupported_payload.ir.json"),
    include_str!("fixtures/unsupported_payload.map.json"),
    target("unsupported_payload.qnt"),
  )
  .expect("the fixture is the IR of quint compile");
  let Error::Unsupported { construct, location } =
    model.definitions().expect_err("undeclared records are outside the table")
  else {
    panic!("not an unsupported construct");
  };
  assert_eq!(construct, "型の宣言のないレコード");
  assert!(location.starts_with("crates/quint-lean/tests/fixtures/unsupported_payload.qnt:3:"), "{location}");
}
