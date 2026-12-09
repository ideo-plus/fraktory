//! Pure requirement-tracing decisions used by `tools/req-trace`.
//!
//! The reference model is `models/tooling/req_trace.qnt`.

mod artifact_kind;
mod bytes;
mod decide;
mod ears_report;
mod ears_type;
mod requirement_coverage_verdict;
mod requirement_id_span;
mod requirement_status;
mod section_coverage_verdict;
mod section_handling;
mod tag_site_input;
mod tag_site_verdict;
mod tag_span;
mod tag_target_input;
mod tag_target_verdict;
mod test_attributes_input;

pub use artifact_kind::ArtifactKind;
pub use decide::check_ears_statement;
pub use decide::decide_requirement_coverage;
pub use decide::decide_section_coverage;
pub use decide::decide_section_row_reason_ok;
pub use decide::decide_tag_site;
pub use decide::decide_tag_target;
pub use decide::is_running_test;
pub use decide::is_valid_section_id;
pub use decide::opens_as_ears;
pub use ears_report::EarsReport;
pub use ears_type::EarsType;
pub use requirement_coverage_verdict::RequirementCoverageVerdict;
pub use requirement_id_span::RequirementIdSpan;
pub use requirement_status::RequirementStatus;
pub use section_coverage_verdict::SectionCoverageVerdict;
pub use section_handling::SectionHandling;
pub use tag_site_input::TagSiteInput;
pub use tag_site_verdict::TagSiteVerdict;
pub use tag_span::TagSpan;
pub use tag_target_input::TagTargetInput;
pub use tag_target_verdict::TagTargetVerdict;
pub use test_attributes_input::TestAttributesInput;
