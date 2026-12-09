//! Checks `models/tooling/quint_lean.qnt` against `fraktory_tool_decision::quint_lean`.

use fraktory_tool_decision::quint_lean::{
  decide_action_call, decide_definition_mode, decide_itf_invariant, decide_let_binding, decide_record_match,
  decide_state_arg, decide_tuple_arity, decide_var_access, is_invariant_definition, is_valid_tuple_item_index,
  ActionCallVerdict, ItfInvariantVerdict, LetBindingVerdict, ModeVerdict, QualifierKind, RecordMatchVerdict,
  StateArgVerdict, TranslationMode, TupleSupportVerdict,
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct QuintLeanState {
  mode_verdict: String,
  mode_is_accepted: bool,
  is_invariant: bool,
  let_verdict: String,
  let_is_supported: bool,
  var_verdict: String,
  state_arg_verdict: String,
  state_arg_allowed: bool,
  action_call_verdict: String,
  action_call_allowed: bool,
  tuple_verdict: String,
  tuple_is_supported: bool,
  item_index_valid: bool,
  record_verdict: String,
  record_is_unique: bool,
  itf_verdict: String,
  itf_emits_check: bool,
}

#[derive(Default)]
struct QuintLeanDriver {
  mode_verdict: String,
  mode_is_accepted: bool,
  is_invariant: bool,
  let_verdict: String,
  let_is_supported: bool,
  var_verdict: String,
  state_arg_verdict: String,
  state_arg_allowed: bool,
  action_call_verdict: String,
  action_call_allowed: bool,
  tuple_verdict: String,
  tuple_is_supported: bool,
  item_index_valid: bool,
  record_verdict: String,
  record_is_unique: bool,
  itf_verdict: String,
  itf_emits_check: bool,
}

impl State<QuintLeanDriver> for QuintLeanState {
  fn from_driver(driver: &QuintLeanDriver) -> Result<Self> {
    Ok(Self {
      mode_verdict: driver.mode_verdict.clone(),
      mode_is_accepted: driver.mode_is_accepted,
      is_invariant: driver.is_invariant,
      let_verdict: driver.let_verdict.clone(),
      let_is_supported: driver.let_is_supported,
      var_verdict: driver.var_verdict.clone(),
      state_arg_verdict: driver.state_arg_verdict.clone(),
      state_arg_allowed: driver.state_arg_allowed,
      action_call_verdict: driver.action_call_verdict.clone(),
      action_call_allowed: driver.action_call_allowed,
      tuple_verdict: driver.tuple_verdict.clone(),
      tuple_is_supported: driver.tuple_is_supported,
      item_index_valid: driver.item_index_valid,
      record_verdict: driver.record_verdict.clone(),
      record_is_unique: driver.record_is_unique,
      itf_verdict: driver.itf_verdict.clone(),
      itf_emits_check: driver.itf_emits_check,
    })
  }
}

const fn mode_verdict_name(verdict: ModeVerdict) -> &'static str {
  match verdict {
    | ModeVerdict::Accepted(TranslationMode::Pure) => "Pure",
    | ModeVerdict::Accepted(TranslationMode::Read) => "Read",
    | ModeVerdict::Accepted(TranslationMode::Init) => "Init",
    | ModeVerdict::Accepted(TranslationMode::Step) => "Step",
    | ModeVerdict::UnsupportedSharedAction => "UnsupportedSharedAction",
    | ModeVerdict::UnsupportedTemporal => "UnsupportedTemporal",
    | ModeVerdict::UnsupportedRun => "UnsupportedRun",
    | ModeVerdict::UnsupportedQualifier => "UnsupportedQualifier",
  }
}

const fn let_verdict_name(verdict: LetBindingVerdict) -> &'static str {
  match verdict {
    | LetBindingVerdict::BindVal => "BindVal",
    | LetBindingVerdict::BindNondet => "BindNondet",
    | LetBindingVerdict::UnsupportedNondetOutsideAction => "UnsupportedNondetOutsideAction",
    | LetBindingVerdict::UnsupportedLetOperator => "UnsupportedLetOperator",
  }
}

const fn state_arg_verdict_name(verdict: StateArgVerdict) -> &'static str {
  match verdict {
    | StateArgVerdict::NoState => "NoState",
    | StateArgVerdict::PassCurrentState => "PassCurrentState",
    | StateArgVerdict::ForbiddenReadInPure => "ForbiddenReadInPure",
    | StateArgVerdict::ForbiddenReadInInit => "ForbiddenReadInInit",
    | StateArgVerdict::ForbiddenActionAsExpr => "ForbiddenActionAsExpr",
  }
}

const fn action_call_verdict_name(verdict: ActionCallVerdict) -> &'static str {
  match verdict {
    | ActionCallVerdict::PassCurrentAndNext => "PassCurrentAndNext",
    | ActionCallVerdict::PassNextOnly => "PassNextOnly",
    | ActionCallVerdict::ForbiddenMixedAction => "ForbiddenMixedAction",
  }
}

const fn tuple_verdict_name(verdict: TupleSupportVerdict) -> &'static str {
  match verdict {
    | TupleSupportVerdict::Unit => "Unit",
    | TupleSupportVerdict::Product => "Product",
    | TupleSupportVerdict::UnsupportedSingleton => "UnsupportedSingleton",
  }
}

const fn record_verdict_name(verdict: RecordMatchVerdict) -> &'static str {
  match verdict {
    | RecordMatchVerdict::Unique => "Unique",
    | RecordMatchVerdict::Undeclared => "Undeclared",
    | RecordMatchVerdict::Ambiguous => "Ambiguous",
  }
}

const fn itf_verdict_name(verdict: ItfInvariantVerdict) -> &'static str {
  match verdict {
    | ItfInvariantVerdict::ExpectTrue => "ExpectTrue",
    | ItfInvariantVerdict::ExpectFalse => "ExpectFalse",
    | ItfInvariantVerdict::MissingRecorder => "MissingRecorder",
    | ItfInvariantVerdict::SkipLastState => "SkipLastState",
  }
}

fn mode_of(action: &str, name: &str) -> Result<TranslationMode> {
  Ok(match name {
    | "Pure" => TranslationMode::Pure,
    | "Read" => TranslationMode::Read,
    | "Step" => TranslationMode::Step,
    | "Init" => TranslationMode::Init,
    | other => return Err(anyhow::anyhow!("driver parse failed: action={action} mode={other:?}")),
  })
}

impl Driver for QuintLeanDriver {
  type State = QuintLeanState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => {
        *self = Self::default();
      },
      checkDefinitionMode(
        qualifier: String,
        in_init: bool,
        in_step: bool,
        in_main: bool,
        is_bool: bool,
      ) => {
        let q = QualifierKind::parse_bytes(qualifier.as_bytes());
        let verdict = decide_definition_mode(q, in_init, in_step);
        self.mode_verdict = mode_verdict_name(verdict).to_owned();
        self.mode_is_accepted = verdict.is_accepted();
        self.is_invariant = is_invariant_definition(in_main, q, is_bool);
      },
      checkLetBinding(qualifier: String, in_action: bool) => {
        let q = QualifierKind::parse_bytes(qualifier.as_bytes());
        let verdict = decide_let_binding(q, in_action);
        self.let_verdict = let_verdict_name(verdict).to_owned();
        self.let_is_supported = verdict.is_supported();
      },
      checkStateAndActionCall(callee: String, caller: String) => {
        let callee_m = mode_of("checkStateAndActionCall", &callee)?;
        let caller_m = mode_of("checkStateAndActionCall", &caller)?;
        let var_v = decide_var_access(caller_m);
        let state_v = decide_state_arg(callee_m, caller_m);
        let action_v = decide_action_call(callee_m, caller_m);
        self.var_verdict = state_arg_verdict_name(var_v).to_owned();
        self.state_arg_verdict = state_arg_verdict_name(state_v).to_owned();
        self.state_arg_allowed = state_v.is_allowed();
        self.action_call_verdict = action_call_verdict_name(action_v).to_owned();
        self.action_call_allowed = action_v.is_allowed();
      },
      checkTupleAndRecord(len: i64, idx: i64, matches_count: i64) => {
        let len_u = usize::try_from(len)
          .map_err(|_| anyhow::anyhow!("driver parse failed: action=checkTupleAndRecord len={len}"))?;
        let idx_u = usize::try_from(idx)
          .map_err(|_| anyhow::anyhow!("driver parse failed: action=checkTupleAndRecord idx={idx}"))?;
        let matches_u = usize::try_from(matches_count)
          .map_err(|_| anyhow::anyhow!("driver parse failed: action=checkTupleAndRecord matches={matches_count}"))?;
        let t_verdict = decide_tuple_arity(len_u);
        let r_verdict = decide_record_match(matches_u);
        self.tuple_verdict = tuple_verdict_name(t_verdict).to_owned();
        self.tuple_is_supported = t_verdict.is_supported();
        self.item_index_valid = is_valid_tuple_item_index(idx_u, len_u);
        self.record_verdict = record_verdict_name(r_verdict).to_owned();
        self.record_is_unique = r_verdict.is_unique();
      },
      checkItfInvariant(
        has_next: bool,
        recorder_present: bool,
        recorder_value: bool,
        hold_at_end: bool,
      ) => {
        let verdict = decide_itf_invariant(has_next, recorder_present, recorder_value, hold_at_end);
        self.itf_verdict = itf_verdict_name(verdict).to_owned();
        self.itf_emits_check = verdict.emits_check();
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/quint_lean.qnt", max_samples = 40, max_steps = 25, seed = "0x11207")]
fn quint_lean_model_matches_decision() -> impl Driver {
  QuintLeanDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/tooling/quint_lean.qnt", max_samples = 200, max_steps = 30)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn quint_lean_model_matches_decision_random() -> impl Driver {
  QuintLeanDriver::default()
}
