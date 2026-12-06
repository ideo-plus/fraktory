//! The merge decision of `scripts/takt/merge-pr.sh` (the merge step of the TAKT workflow `fraktory-merge`).
//!
//! [`decide`] looks at what has been observed about a pull request so far and either finishes with a [`Reason`]
//! (whose [`Outcome`] the script prints) or names the next thing to observe ([`Need`]). The caller observes it,
//! records it in [`Observations`], and asks again. Merging is an observation too, so [`decide`] alone decides
//! whether the caller may merge.

mod activity;
mod activity_source;
mod auto_merge;
mod bucket;
mod check_state;
mod commit_id;
mod decide;
mod need;
mod observations;
mod outcome;
mod plain_merge;
mod pull_request;
mod reason;
mod reevaluation;
mod request;
mod required_check;
mod required_checks;
mod review_threads;
mod run_conclusion;
mod step;

pub use activity::Activity;
pub use activity_source::ActivitySource;
pub use auto_merge::AutoMerge;
pub use bucket::Bucket;
pub use check_state::CheckState;
pub use commit_id::CommitId;
pub use decide::decide;
pub use decide::MAX_REVIEW_THREADS;
pub use need::Need;
pub use observations::Observations;
pub use outcome::Outcome;
pub use plain_merge::PlainMerge;
pub use pull_request::PullRequest;
pub use reason::Reason;
pub use reevaluation::Reevaluation;
pub use request::Request;
pub use required_check::RequiredCheck;
pub use required_checks::RequiredChecks;
pub use review_threads::ReviewThreads;
pub use run_conclusion::RunConclusion;
pub use step::Step;
