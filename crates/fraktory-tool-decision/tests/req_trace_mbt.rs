//! Checks `models/tooling/req_trace.qnt` against `fraktory_tool_decision::req_trace`.

use fraktory_tool_decision::req_trace::{
  decide_requirement_coverage, decide_section_coverage, decide_section_row_reason_ok, decide_tag_site,
  decide_tag_target, is_running_test, ArtifactKind, RequirementCoverageVerdict, RequirementStatus,
  SectionCoverageVerdict, SectionHandling, TagSiteInput, TagSiteVerdict, TagTargetInput, TagTargetVerdict,
  TestAttributesInput,
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct ReqTraceState {
  tag_site_verdict: String,
  tag_site_is_valid: bool,
  tag_target_verdict: String,
  tag_target_covers: bool,
  req_cov_verdict: String,
  req_cov_is_defect: bool,
  sec_cov_verdict: String,
  sec_cov_is_defect: bool,
  sec_reason_ok: bool,
  test_runs: bool,
}

#[derive(Default)]
struct ReqTraceDriver {
  tag_site_verdict: String,
  tag_site_is_valid: bool,
  tag_target_verdict: String,
  tag_target_covers: bool,
  req_cov_verdict: String,
  req_cov_is_defect: bool,
  sec_cov_verdict: String,
  sec_cov_is_defect: bool,
  sec_reason_ok: bool,
  test_runs: bool,
}

impl State<ReqTraceDriver> for ReqTraceState {
  fn from_driver(driver: &ReqTraceDriver) -> Result<Self> {
    Ok(Self {
      tag_site_verdict: driver.tag_site_verdict.clone(),
      tag_site_is_valid: driver.tag_site_is_valid,
      tag_target_verdict: driver.tag_target_verdict.clone(),
      tag_target_covers: driver.tag_target_covers,
      req_cov_verdict: driver.req_cov_verdict.clone(),
      req_cov_is_defect: driver.req_cov_is_defect,
      sec_cov_verdict: driver.sec_cov_verdict.clone(),
      sec_cov_is_defect: driver.sec_cov_is_defect,
      sec_reason_ok: driver.sec_reason_ok,
      test_runs: driver.test_runs,
    })
  }
}

const fn tag_site_verdict_name(verdict: TagSiteVerdict) -> &'static str {
  match verdict {
    | TagSiteVerdict::Valid => "Valid",
    | TagSiteVerdict::UnknownType => "UnknownType",
    | TagSiteVerdict::Misplaced => "Misplaced",
    | TagSiteVerdict::NotInComment => "NotInComment",
    | TagSiteVerdict::NotOnRunningTest => "NotOnRunningTest",
    | TagSiteVerdict::NotCompiledByTestTarget => "NotCompiledByTestTarget",
  }
}

const fn tag_target_verdict_name(verdict: TagTargetVerdict) -> &'static str {
  match verdict {
    | TagTargetVerdict::Covers => "Covers",
    | TagTargetVerdict::OrphanedMissing => "OrphanedMissing",
    | TagTargetVerdict::OrphanedRevisionMismatch => "OrphanedRevisionMismatch",
    | TagTargetVerdict::Unwanted => "Unwanted",
    | TagTargetVerdict::DraftTarget => "DraftTarget",
  }
}

const fn req_cov_verdict_name(verdict: RequirementCoverageVerdict) -> &'static str {
  match verdict {
    | RequirementCoverageVerdict::Covered => "Covered",
    | RequirementCoverageVerdict::DraftSkipped => "DraftSkipped",
    | RequirementCoverageVerdict::Uncovered => "Uncovered",
  }
}

const fn sec_cov_verdict_name(verdict: SectionCoverageVerdict) -> &'static str {
  match verdict {
    | SectionCoverageVerdict::Ok => "Ok",
    | SectionCoverageVerdict::UncitedRequired => "UncitedRequired",
    | SectionCoverageVerdict::Pending => "Pending",
  }
}

fn status_of(action: &str, name: &str) -> Result<RequirementStatus> {
  Ok(match name {
    | "Approved" => RequirementStatus::Approved,
    | "Draft" => RequirementStatus::Draft,
    | other => return Err(anyhow::anyhow!("driver parse failed: action={action} status={other:?}")),
  })
}

fn handling_of(action: &str, name: &str) -> Result<SectionHandling> {
  Ok(match name {
    | "Required" => SectionHandling::Required,
    | "Excluded" => SectionHandling::Excluded,
    | "Pending" => SectionHandling::Pending,
    | other => return Err(anyhow::anyhow!("driver parse failed: action={action} handling={other:?}")),
  })
}

impl Driver for ReqTraceDriver {
  type State = ReqTraceState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => {
        *self = Self { sec_reason_ok: true, ..Self::default() };
      },
      checkTagSite(
        artifact: String,
        path_admitted: bool,
        in_comment: bool,
        on_running_test: bool,
        compiled_by_test_target: bool,
      ) => {
        let kind = ArtifactKind::parse_bytes(artifact.as_bytes());
        let verdict = decide_tag_site(TagSiteInput::new(
          kind,
          path_admitted,
          in_comment,
          on_running_test,
          compiled_by_test_target,
        ));
        self.tag_site_verdict = tag_site_verdict_name(verdict).to_owned();
        self.tag_site_is_valid = verdict.is_valid();
      },
      checkTagTarget(
        req_found: bool,
        req_rev: i64,
        tag_rev: i64,
        req_needs: bool,
        req_status: String,
      ) => {
        let req_rev_u32 = u32::try_from(req_rev)
          .map_err(|_| anyhow::anyhow!("driver parse failed: action=checkTagTarget req_rev={req_rev}"))?;
        let tag_rev_u32 = u32::try_from(tag_rev)
          .map_err(|_| anyhow::anyhow!("driver parse failed: action=checkTagTarget tag_rev={tag_rev}"))?;
        let status = status_of("checkTagTarget", &req_status)?;
        let verdict = decide_tag_target(TagTargetInput::new(req_found, req_rev_u32, tag_rev_u32, req_needs, status));
        self.tag_target_verdict = tag_target_verdict_name(verdict).to_owned();
        self.tag_target_covers = verdict.covers();
      },
      checkRequirementCoverage(status: String, needed: bool, covered: bool) => {
        let status = status_of("checkRequirementCoverage", &status)?;
        let verdict = decide_requirement_coverage(status, needed, covered);
        self.req_cov_verdict = req_cov_verdict_name(verdict).to_owned();
        self.req_cov_is_defect = verdict.is_defect();
      },
      checkSection(handling: String, is_cited: bool, reason_empty: bool) => {
        let handling = handling_of("checkSection", &handling)?;
        let verdict = decide_section_coverage(handling, is_cited);
        self.sec_cov_verdict = sec_cov_verdict_name(verdict).to_owned();
        self.sec_cov_is_defect = verdict.is_defect();
        self.sec_reason_ok = decide_section_row_reason_ok(handling, reason_empty);
      },
      checkRunningTest(
        conditional: bool,
        has_test_attr: bool,
        has_ignore: bool,
        has_cfg: bool,
        has_cfg_attr: bool,
      ) => {
        self.test_runs = is_running_test(TestAttributesInput::new(
          conditional,
          has_test_attr,
          has_ignore,
          has_cfg,
          has_cfg_attr,
        ));
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/req_trace.qnt", max_samples = 40, max_steps = 25, seed = "0x11206")]
fn req_trace_model_matches_decision() -> impl Driver {
  ReqTraceDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/tooling/req_trace.qnt", max_samples = 200, max_steps = 30)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn req_trace_model_matches_decision_random() -> impl Driver {
  ReqTraceDriver::default()
}
