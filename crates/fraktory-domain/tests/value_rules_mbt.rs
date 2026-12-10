//! Checks the rules of the reference model `models/attractor/value_rules.qnt` against the production functions.
//!
//! - Shape to HandlerType: `Shape::parse`, `Shape::handler_type`, `Display`
//! - Node `type` attribute overriding `shape`: `Shape::parse`, `HandlerType::resolve_str`, `Display`
//! - MaxRetries to the total number of attempts: `MaxRetries::parse`, `MaxRetries::total_attempts`
//! - Timeout amount times unit in milliseconds (Err at the limit): `Timeout::parse`, `Timeout::millis`
//! - EdgeWeight ordering: `EdgeWeight::parse`, `Ord::cmp`

use core::cmp::Ordering;

use fraktory_domain::attractor::{
  BuiltInHandlerType, EdgeWeight, HandlerType, MaxRetries, ParseTimeoutError, Shape, Timeout,
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

/// The model state. The field order is the order in which mutate-model picks "the first field that differs".
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct ValueRulesState {
  shape_text: String,
  handler_text: String,
  total_attempts: i64,
  timeout_millis_low: i64,
  timeout_millis_high: i64,
  edge_order: String,
  node_type_text: String,
  resolved_node_handler: String,
}

/// The Timeout resolved last. The model's overflow (-1) is a normal result that corresponds to `Err(Overflow)` from
/// `Timeout::parse`.
#[derive(Debug, Clone, Copy)]
enum TimeoutResolution {
  Unresolved,
  Resolved(Timeout),
  Overflow,
}

struct ValueRulesDriver {
  resolved: Option<(Shape, BuiltInHandlerType)>,
  max_retries: Option<MaxRetries>,
  timeout: TimeoutResolution,
  edge_order: Option<Ordering>,
  node_handler: Option<(String, HandlerType)>,
}

impl ValueRulesDriver {
  // init の前の状態を Default で作らず、モデルの「まだ解決していない」に合わせる。
  const fn unresolved() -> Self {
    Self {
      resolved: None,
      max_retries: None,
      timeout: TimeoutResolution::Unresolved,
      edge_order: None,
      node_handler: None,
    }
  }
}

// quint-connect が i64 を超える整数を戻せるかが未確認なため、モデルはミリ秒を下位と上位の32ビットに分けて持つ。
const WORD_BITS: u32 = 32;
const LOW_MASK: u64 = (1 << WORD_BITS) - 1;

fn timeout_millis_words(timeout: TimeoutResolution) -> Result<(i64, i64)> {
  Ok(match timeout {
    | TimeoutResolution::Unresolved => (0, 0),
    | TimeoutResolution::Overflow => (-1, -1),
    | TimeoutResolution::Resolved(timeout) => {
      let millis = timeout.millis().get();
      (i64::try_from(millis & LOW_MASK)?, i64::try_from(millis >> WORD_BITS)?)
    },
  })
}

const fn edge_order_name(order: Option<Ordering>) -> &'static str {
  match order {
    | None => "",
    | Some(Ordering::Less) => "less",
    | Some(Ordering::Equal) => "equal",
    | Some(Ordering::Greater) => "greater",
  }
}

impl State<ValueRulesDriver> for ValueRulesState {
  fn from_driver(driver: &ValueRulesDriver) -> Result<Self> {
    let (shape_text, handler_text) = match driver.resolved {
      | None => (String::new(), String::new()),
      | Some((shape, handler)) => (shape.to_string(), handler.to_string()),
    };
    let total_attempts = match driver.max_retries {
      | None => -1,
      | Some(retries) => i64::try_from(retries.total_attempts())?,
    };
    let (timeout_millis_low, timeout_millis_high) = timeout_millis_words(driver.timeout)?;
    let (node_type_text, resolved_node_handler) = match &driver.node_handler {
      | None => (String::new(), String::new()),
      | Some((type_text, handler)) => (type_text.clone(), handler.to_string()),
    };
    Ok(Self {
      shape_text,
      handler_text,
      total_attempts,
      timeout_millis_low,
      timeout_millis_high,
      edge_order: edge_order_name(driver.edge_order).to_owned(),
      node_type_text,
      resolved_node_handler,
    })
  }
}

// mutate-model の照合器は、エラーの文の目印 `driver parse failed: action=<action>` で、driver の変換の失敗（項目 parse）と
// action を見分ける。
fn parse_edge_weight(text: &str) -> Result<EdgeWeight> {
  EdgeWeight::parse(text).map_err(|error| {
    anyhow::anyhow!("driver parse failed: action=compareEdgeWeights EdgeWeight::parse({text:?}) -> {error:?}")
  })
}

impl Driver for ValueRulesDriver {
  type State = ValueRulesState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => *self = Self::unresolved(),
      // [utest->req~attractor-shape-handler-type~1]
      resolveShape(name: String) => {
        let shape = Shape::parse(&name).map_err(|error| {
          anyhow::anyhow!("driver parse failed: action=resolveShape Shape::parse({name:?}) -> {error:?}")
        })?;
        self.resolved = Some((shape, shape.handler_type()));
      },
      // [utest->req~attractor-max-retries-total-attempts~1]
      resolveMaxRetries(retries_text: String) => {
        let retries = MaxRetries::parse(&retries_text).map_err(|error| {
          anyhow::anyhow!(
            "driver parse failed: action=resolveMaxRetries MaxRetries::parse({retries_text:?}) -> {error:?}"
          )
        })?;
        self.max_retries = Some(retries);
      },
      // [utest->req~attractor-timeout-overflow~1]
      // [utest->req~attractor-timeout-millis~1]
      resolveTimeout(timeout_text: String) => {
        self.timeout = match Timeout::parse(&timeout_text) {
          | Ok(timeout) => TimeoutResolution::Resolved(timeout),
          | Err(ParseTimeoutError::Overflow) => TimeoutResolution::Overflow,
          | Err(error) => {
            return Err(anyhow::anyhow!(
              "driver parse failed: action=resolveTimeout Timeout::parse({timeout_text:?}) -> {error:?}"
            ));
          },
        };
      },
      // [utest->req~attractor-edge-weight-order~1]
      compareEdgeWeights(left_text: String, right_text: String) => {
        let left = parse_edge_weight(&left_text)?;
        let right = parse_edge_weight(&right_text)?;
        self.edge_order = Some(left.cmp(&right));
      },
      // [utest->req~attractor-dot-type-overrides-shape~1]
      resolveNodeHandler(type_text: String, shape_name: String) => {
        let shape = Shape::parse(&shape_name).map_err(|error| {
          anyhow::anyhow!("driver parse failed: action=resolveNodeHandler Shape::parse({shape_name:?}) -> {error:?}")
        })?;
        let resolved = HandlerType::resolve_str(&type_text, shape);
        self.node_handler = Some((type_text, resolved));
      },
    })
  }
}

#[quint_run(spec = "../../models/attractor/value_rules.qnt", max_samples = 32, max_steps = 16, seed = "42")]
fn value_rules_match_model() -> impl Driver {
  ValueRulesDriver::unresolved()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/attractor/value_rules.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn value_rules_match_model_with_random_seed() -> impl Driver {
  ValueRulesDriver::unresolved()
}
