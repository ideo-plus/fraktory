//! Checks the rules of the reference model `models/tooling/workflow.qnt` against workflow trigger decisions.
//!
//! - Whether an event makes a run and a job: `trigger::subscribed`, `trigger::evaluate`, `trigger::decide`
//!
//! The model also sends events to its own copy of Review Thread Resolution (`fireReviewThreadResolution`). The driver
//! does not compare it: `cargo xtask workflow-triggers` checks the same rules on the real workflow for every
//! combination of the events.
//!
//! Operational workflow decisions live in `workflow_ops_mbt`, CI execution control decisions live in
//! `workflow_ci_mbt`, and Wave 7 Gate/Veil/CI-job decisions live in `workflow_gate_veil_mbt`.

use fraktory_tool_decision::workflow::trigger::{decide, evaluate, subscribed, Node, Outcome, Value};
use quint_connect::{quint_run, switch, Driver, Result, State, Step as QuintStep};
use serde::Deserialize;

/// A value of the model (`Val`).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
struct Val {
  kind: Kind,
  id: i64,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
  Undefined,
  Null,
  Bool,
  Number,
  Text,
  Object,
}

/// A node of the model (`Node`).
#[derive(Debug, Clone, Deserialize)]
struct ModelNode {
  op: String,
  leaf: Val,
  left: i64,
  right: i64,
}

/// A list of names of the model (`NameList`).
#[derive(Debug, Clone, Deserialize)]
struct NameList {
  listed: bool,
  names: Vec<i64>,
}

/// A name of the model (`Name`).
#[derive(Debug, Clone, Copy, Deserialize)]
struct Name {
  present: bool,
  id: i64,
}

/// The model state that the driver reproduces. The model also holds the inputs of the last decision
/// (`trigger_nodes`, `trigger_entries`, ...) for its invariants, and the outcomes of its copy of Review
/// Thread Resolution; they are not compared.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct WorkflowState {
  trigger_subscribed: bool,
  trigger_values: Vec<Val>,
  trigger_outcome: String,
}

#[derive(Default)]
struct WorkflowDriver {
  trigger_subscribed: bool,
  trigger_values: Vec<Val>,
  trigger_outcome: String,
}

impl State<WorkflowDriver> for WorkflowState {
  fn from_driver(driver: &WorkflowDriver) -> Result<Self> {
    Ok(Self {
      trigger_subscribed: driver.trigger_subscribed,
      trigger_values: driver.trigger_values.clone(),
      trigger_outcome: driver.trigger_outcome.clone(),
    })
  }
}

fn value_of(val: Val) -> Result<Value> {
  Ok(match val.kind {
    | Kind::Undefined => Value::Undefined,
    | Kind::Null => Value::Null,
    | Kind::Bool => Value::Boolean(val.id != 0),
    | Kind::Number => Value::Number(u64::try_from(val.id)?),
    | Kind::Text => Value::Text(u32::try_from(val.id)?),
    | Kind::Object => Value::Object(u32::try_from(val.id)?),
  })
}

fn val_of(value: Value) -> Val {
  match value {
    | Value::Undefined => Val { kind: Kind::Undefined, id: 0 },
    | Value::Null => Val { kind: Kind::Null, id: 0 },
    | Value::Boolean(value) => Val { kind: Kind::Bool, id: i64::from(value) },
    | Value::Number(value) => Val { kind: Kind::Number, id: i64::try_from(value).expect("the model's numbers fit") },
    | Value::Text(id) => Val { kind: Kind::Text, id: i64::from(id) },
    | Value::Object(id) => Val { kind: Kind::Object, id: i64::from(id) },
  }
}

fn index(value: i64) -> Result<usize> {
  Ok(usize::try_from(value)?)
}

/// The nodes of the shape with its slots filled, as `fill` of the model makes them.
fn nodes(shape: &[ModelNode], slots: [Val; 3]) -> Result<Vec<Node>> {
  shape
    .iter()
    .map(|node| {
      Ok(match node.op.as_str() {
        | "slot" => Node::Leaf(value_of(slots[index(node.left)?])?),
        | "leaf" => Node::Leaf(value_of(node.leaf)?),
        | "not" => Node::Not(index(node.left)?),
        | "and" => Node::And(index(node.left)?, index(node.right)?),
        | "or" => Node::Or(index(node.left)?, index(node.right)?),
        | "eq" => Node::Equal(index(node.left)?, index(node.right)?),
        | "ne" => Node::NotEqual(index(node.left)?, index(node.right)?),
        | other => return Err(anyhow::anyhow!("unknown op {other:?}")),
      })
    })
    .collect()
}

/// The entries of `entriesOf`. The model's `-1` (the last node of an empty arena) is no node of the arena.
fn entries(kind: &str, len: usize) -> Result<Vec<usize>> {
  Ok(match kind {
    | "last" => vec![len.checked_sub(1).unwrap_or(usize::MAX)],
    | "first-and-last" => vec![0, len.checked_sub(1).unwrap_or(usize::MAX)],
    | "none" => vec![],
    | "outside" => vec![len],
    | other => return Err(anyhow::anyhow!("unknown entry kind {other:?}")),
  })
}

fn names(list: &NameList) -> Result<Option<Vec<u32>>> {
  if !list.listed {
    return Ok(None);
  }
  Ok(Some(list.names.iter().map(|name| u32::try_from(*name)).collect::<core::result::Result<_, _>>()?))
}

fn name(name: Name) -> Result<Option<u32>> {
  Ok(if name.present { Some(u32::try_from(name.id)?) } else { None })
}

const fn outcome_name(outcome: Option<Outcome>) -> &'static str {
  match outcome {
    | Some(Outcome::NoRun) => "NoRun",
    | Some(Outcome::Skipped) => "Skipped",
    | Some(Outcome::Evaluated) => "Evaluated",
    | None => "Invalid",
  }
}

/// The event that the model sent: the shape and the values of the `if:` expressions, the entries, and the
/// subscription.
struct Fired {
  shape: Vec<ModelNode>,
  slots: [Val; 3],
  entry_kind: String,
  listed: bool,
  types: NameList,
  action: Name,
  branches: NameList,
  base: Name,
}

impl WorkflowDriver {
  fn fire_trigger(&mut self, fired: &Fired) -> Result {
    let nodes = nodes(&fired.shape, fired.slots)?;
    let entries = entries(&fired.entry_kind, nodes.len())?;
    let types = names(&fired.types)?;
    let branches = names(&fired.branches)?;
    self.trigger_subscribed =
      subscribed(fired.listed, types.as_deref(), name(fired.action)?, branches.as_deref(), name(fired.base)?);
    self.trigger_values = match evaluate(&nodes) {
      | Some(values) => values[..nodes.len()].iter().copied().map(val_of).collect(),
      | None => Vec::new(),
    };
    self.trigger_outcome = outcome_name(decide(self.trigger_subscribed, &nodes, &entries)).to_owned();
    Ok(())
  }
}

impl Driver for WorkflowDriver {
  type State = WorkflowState;

  fn step(&mut self, step: &QuintStep) -> Result {
    switch!(step {
      init => *self = Self::default(),
      fireTrigger(
        shape: Vec<ModelNode>,
        v0: Val,
        v1: Val,
        v2: Val,
        entry_kind: String,
        listed: bool,
        types: NameList,
        event_action: Name,
        branches: NameList,
        base: Name
      ) => {
        let fired = Fired { shape, slots: [v0, v1, v2], entry_kind, listed, types, action: event_action, branches, base };
        self.fire_trigger(&fired)?;
      },
      fireReviewThreadResolution => {},
    })
  }
}

#[quint_run(spec = "../../models/tooling/workflow.qnt", max_samples = 32, max_steps = 16, seed = "42")]
fn workflow_matches_model() -> impl Driver {
  WorkflowDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/tooling/workflow.qnt", max_samples = 200, max_steps = 16)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn workflow_matches_model_with_random_seed() -> impl Driver {
  WorkflowDriver::default()
}
