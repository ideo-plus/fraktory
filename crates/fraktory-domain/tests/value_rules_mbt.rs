//! 参照モデル `models/attractor/value_rules.qnt` の Shape→HandlerType の対応を、本番の
//! `Shape::parse`、`Shape::handler_type`、`Display` と照合する。

use fraktory_domain::attractor::{BuiltInHandlerType, Shape};
use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct ValueRulesState {
  shape_text: String,
  handler_text: String,
}

struct ValueRulesDriver {
  resolved: Option<(Shape, BuiltInHandlerType)>,
}

impl ValueRulesDriver {
  // init の前の状態を Default で作らず、モデルの「まだ解決していない」に合わせる。
  const fn unresolved() -> Self {
    Self { resolved: None }
  }
}

impl State<ValueRulesDriver> for ValueRulesState {
  fn from_driver(driver: &ValueRulesDriver) -> Result<Self> {
    Ok(match driver.resolved {
      | None => Self { shape_text: String::new(), handler_text: String::new() },
      | Some((shape, handler)) => Self { shape_text: shape.to_string(), handler_text: handler.to_string() },
    })
  }
}

impl Driver for ValueRulesDriver {
  type State = ValueRulesState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => self.resolved = None,
      resolveShape(name: String) => {
        // mutate-model の照合器はこの目印で、driver の変換の失敗（項目 parse）と action を見分ける。
        let shape = Shape::parse(&name).map_err(|error| {
          anyhow::anyhow!("driver parse failed: action=resolveShape Shape::parse({name:?}) -> {error:?}")
        })?;
        self.resolved = Some((shape, shape.handler_type()));
      },
    })
  }
}

#[quint_run(spec = "../../models/attractor/value_rules.qnt", max_samples = 8, max_steps = 16, seed = "42")]
fn shape_handler_mapping_matches_model() -> impl Driver {
  ValueRulesDriver::unresolved()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/attractor/value_rules.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn shape_handler_mapping_matches_model_with_random_seed() -> impl Driver {
  ValueRulesDriver::unresolved()
}
