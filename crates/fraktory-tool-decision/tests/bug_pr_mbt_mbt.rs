//! Checks the rules of the reference model `models/tooling/bug_pr_mbt.qnt` against
//! `fraktory_tool_decision::workflow::bug_pr_mbt`.

use fraktory_tool_decision::{
  local_gate::evidence::SinceVerdict,
  workflow::bug_pr_mbt::{
    decide_bug_pr, decide_shift_left, decide_triage, next_closing_issue_ref, BugPrOutcome, EventKind, ShiftLeftInput,
    ShiftLeftVerdict, TriageDecision, TriageInput,
  },
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

const REPO: &[u8] = b"ideo-plus/fraktory";

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct BugPrMbtState {
  triage_event: String,
  triage_targets_default: bool,
  triage_has_bug_label: bool,
  triage_closed_bug_count: i64,
  triage_has_decl: bool,
  triage_since_verdict: String,
  triage_api_failed: bool,
  triage_decision: String,
  triage_should_judge: bool,
  triage_exits_cleanly: bool,
  sl_has_heading: bool,
  sl_stage_count: i64,
  sl_stage_valid: bool,
  sl_has_check: bool,
  sl_check_valid: bool,
  sl_has_reason: bool,
  sl_reason_valid: bool,
  sl_verdict: String,
  sl_passes: bool,
  outcome_triage: String,
  outcome_failed_count: i64,
  outcome_name: String,
  outcome_exit_code: i64,
  ref_sample: String,
  ref_extracted: i64,
}

#[derive(Default)]
struct BugPrMbtDriver {
  triage_event: String,
  triage_targets_default: bool,
  triage_has_bug_label: bool,
  triage_closed_bug_count: i64,
  triage_has_decl: bool,
  triage_since_verdict: String,
  triage_api_failed: bool,
  triage_decision: String,
  triage_should_judge: bool,
  triage_exits_cleanly: bool,
  sl_has_heading: bool,
  sl_stage_count: i64,
  sl_stage_valid: bool,
  sl_has_check: bool,
  sl_check_valid: bool,
  sl_has_reason: bool,
  sl_reason_valid: bool,
  sl_verdict: String,
  sl_passes: bool,
  outcome_triage: String,
  outcome_failed_count: i64,
  outcome_name: String,
  outcome_exit_code: i64,
  ref_sample: String,
  ref_extracted: i64,
}

impl State<BugPrMbtDriver> for BugPrMbtState {
  fn from_driver(driver: &BugPrMbtDriver) -> Result<Self> {
    Ok(Self {
      triage_event: driver.triage_event.clone(),
      triage_targets_default: driver.triage_targets_default,
      triage_has_bug_label: driver.triage_has_bug_label,
      triage_closed_bug_count: driver.triage_closed_bug_count,
      triage_has_decl: driver.triage_has_decl,
      triage_since_verdict: driver.triage_since_verdict.clone(),
      triage_api_failed: driver.triage_api_failed,
      triage_decision: driver.triage_decision.clone(),
      triage_should_judge: driver.triage_should_judge,
      triage_exits_cleanly: driver.triage_exits_cleanly,
      sl_has_heading: driver.sl_has_heading,
      sl_stage_count: driver.sl_stage_count,
      sl_stage_valid: driver.sl_stage_valid,
      sl_has_check: driver.sl_has_check,
      sl_check_valid: driver.sl_check_valid,
      sl_has_reason: driver.sl_has_reason,
      sl_reason_valid: driver.sl_reason_valid,
      sl_verdict: driver.sl_verdict.clone(),
      sl_passes: driver.sl_passes,
      outcome_triage: driver.outcome_triage.clone(),
      outcome_failed_count: driver.outcome_failed_count,
      outcome_name: driver.outcome_name.clone(),
      outcome_exit_code: driver.outcome_exit_code,
      ref_sample: driver.ref_sample.clone(),
      ref_extracted: driver.ref_extracted,
    })
  }
}

fn parse_since(name: &str) -> Result<SinceVerdict> {
  match name {
    | "Enforce" => Ok(SinceVerdict::Enforce),
    | "Grandfathered" => Ok(SinceVerdict::Grandfathered),
    | "InvalidTimestamp" => Ok(SinceVerdict::InvalidTimestamp),
    | other => Err(anyhow::anyhow!("unknown SinceVerdict: {other}")),
  }
}

fn parse_triage(name: &str) -> Result<TriageDecision> {
  match name {
    | "Judge" => Ok(TriageDecision::Judge),
    | "SkipNonBug" => Ok(TriageDecision::SkipNonBug),
    | "SkipGrandfathered" => Ok(TriageDecision::SkipGrandfathered),
    | "SkipUnsupportedEvent" => Ok(TriageDecision::SkipUnsupportedEvent),
    | "FailInvalidTimestamp" => Ok(TriageDecision::FailInvalidTimestamp),
    | "FailApiError" => Ok(TriageDecision::FailApiError),
    | other => Err(anyhow::anyhow!("unknown TriageDecision: {other}")),
  }
}

const fn triage_name(decision: TriageDecision) -> &'static str {
  match decision {
    | TriageDecision::Judge => "Judge",
    | TriageDecision::SkipNonBug => "SkipNonBug",
    | TriageDecision::SkipGrandfathered => "SkipGrandfathered",
    | TriageDecision::SkipUnsupportedEvent => "SkipUnsupportedEvent",
    | TriageDecision::FailInvalidTimestamp => "FailInvalidTimestamp",
    | TriageDecision::FailApiError => "FailApiError",
  }
}

const fn shift_left_name(verdict: ShiftLeftVerdict) -> &'static str {
  match verdict {
    | ShiftLeftVerdict::PassWithCheck => "PassWithCheck",
    | ShiftLeftVerdict::PassWithReason => "PassWithReason",
    | ShiftLeftVerdict::FailMissingHeading => "FailMissingHeading",
    | ShiftLeftVerdict::FailMissingStage => "FailMissingStage",
    | ShiftLeftVerdict::FailDuplicateStage => "FailDuplicateStage",
    | ShiftLeftVerdict::FailInvalidStage => "FailInvalidStage",
    | ShiftLeftVerdict::FailConflictingCheckAndReason => "FailConflictingCheckAndReason",
    | ShiftLeftVerdict::FailMissingCheckAndReason => "FailMissingCheckAndReason",
    | ShiftLeftVerdict::FailInvalidCheckEvidence => "FailInvalidCheckEvidence",
    | ShiftLeftVerdict::FailInvalidReason => "FailInvalidReason",
  }
}

const fn outcome_name(outcome: BugPrOutcome) -> &'static str {
  match outcome {
    | BugPrOutcome::Pass => "Pass",
    | BugPrOutcome::Skip => "Skip",
    | BugPrOutcome::FailShiftLeft => "FailShiftLeft",
    | BugPrOutcome::FailInvalidTimestamp => "FailInvalidTimestamp",
    | BugPrOutcome::FailApiError => "FailApiError",
  }
}

fn sample_body(name: &str) -> Result<&'static str> {
  match name {
    | "closes_hash" => Ok("Fixes bug.\nCloses #135"),
    | "full_url_same_repo" => Ok("Closes https://github.com/ideo-plus/fraktory/issues/123"),
    | "full_url_other_repo" => Ok("Closes https://github.com/ideo-plus/fraktor-rs/issues/924"),
    | "inline_backtick" => Ok("Example: `Closes #123` should be ignored."),
    | "fenced_code_block" => Ok("```markdown\nCloses #123\n```"),
    | "html_comment" => Ok("<!-- Closes #123 -->"),
    | other => Err(anyhow::anyhow!("unknown issue ref sample: {other}")),
  }
}

impl Driver for BugPrMbtDriver {
  type State = BugPrMbtState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => {
        *self = Self::default();
      },
      checkTriage(
        ev: String,
        targets_def: bool,
        has_bug: bool,
        closed_cnt: i64,
        has_decl: bool,
        since_v: String,
        api_fail: bool
      ) => {
        let count = u32::try_from(closed_cnt).map_err(|error| {
          anyhow::anyhow!("driver parse failed: action=checkTriage closed_cnt={closed_cnt}: {error}")
        })?;
        let input = TriageInput::new(
          EventKind::parse(ev.as_bytes()),
          targets_def,
          has_bug,
          count,
          has_decl,
          parse_since(&since_v)?,
          api_fail,
        );
        let decision = decide_triage(input);
        self.triage_event = ev;
        self.triage_targets_default = targets_def;
        self.triage_has_bug_label = has_bug;
        self.triage_closed_bug_count = closed_cnt;
        self.triage_has_decl = has_decl;
        self.triage_since_verdict = since_v;
        self.triage_api_failed = api_fail;
        self.triage_decision = triage_name(decision).to_owned();
        self.triage_should_judge = decision.should_judge();
        self.triage_exits_cleanly = decision.exits_cleanly();
      },
      checkShiftLeft(
        heading: bool,
        st_cnt: i64,
        st_valid: bool,
        has_chk: bool,
        chk_valid: bool,
        has_rsn: bool,
        rsn_valid: bool
      ) => {
        let count = u32::try_from(st_cnt)?;
        let input = ShiftLeftInput::new(heading, count, st_valid, has_chk, chk_valid, has_rsn, rsn_valid);
        let verdict = decide_shift_left(input);
        self.sl_has_heading = heading;
        self.sl_stage_count = st_cnt;
        self.sl_stage_valid = st_valid;
        self.sl_has_check = has_chk;
        self.sl_check_valid = chk_valid;
        self.sl_has_reason = has_rsn;
        self.sl_reason_valid = rsn_valid;
        self.sl_verdict = shift_left_name(verdict).to_owned();
        self.sl_passes = verdict.passes();
      },
      checkOutcome(tri: String, failed_cnt: i64) => {
        let count = u32::try_from(failed_cnt)?;
        let outcome = decide_bug_pr(parse_triage(&tri)?, count);
        self.outcome_triage = tri;
        self.outcome_failed_count = failed_cnt;
        self.outcome_name = outcome_name(outcome).to_owned();
        self.outcome_exit_code = i64::from(outcome.exit_code());
      },
      checkIssueRef(sample: String) => {
        let body = sample_body(&sample)?;
        let extracted = next_closing_issue_ref(body.as_bytes(), REPO, 0).map_or(0, |m| m.issue_number);
        self.ref_sample = sample;
        self.ref_extracted = i64::try_from(extracted)?;
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/bug_pr_mbt.qnt", max_samples = 32, max_steps = 32, seed = "42")]
fn bug_pr_mbt_matches_model() -> impl Driver {
  BugPrMbtDriver::default()
}

#[quint_run(spec = "../../models/tooling/bug_pr_mbt.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn bug_pr_mbt_matches_model_with_random_seed() -> impl Driver {
  BugPrMbtDriver::default()
}
