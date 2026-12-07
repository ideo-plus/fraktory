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
fn a_record_is_named_with_its_place() {
  let model = Model::read(
    include_str!("fixtures/unsupported_record.ir.json"),
    include_str!("fixtures/unsupported_record.map.json"),
    target("unsupported_record.qnt"),
  )
  .expect("the fixture is the IR of quint compile");
  let Error::Unsupported { construct, location } = model.definitions().expect_err("records are outside the table")
  else {
    panic!("not an unsupported construct");
  };
  assert_eq!(construct, "レコード");
  assert!(location.starts_with("crates/quint-lean/tests/fixtures/unsupported_record.qnt:"), "{location}");
}

#[test]
fn input_that_is_not_json_is_named() {
  let error = Model::read("{", "{}", target("x.qnt")).expect_err("not JSON");
  assert!(matches!(error, Error::Json { ref what, .. } if what == "中間表現"), "{error:?}");
}
