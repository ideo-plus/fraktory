//! The decision of `cargo xtask check-thread-fix-commits` and `cargo xtask merge-group-status`
//! (`.github/workflows/review-thread-resolution.yml`).
//!
//! The reference model is `models/tooling/thread_fix_commits.qnt`.

mod check_verdict;
mod decide;
mod merge_group_status_verdict;
mod reply_input;
mod reply_verdict;

pub use check_verdict::CheckVerdict;
pub use decide::decide_check;
pub use decide::decide_merge_group_status;
pub use decide::decide_reply;
pub use decide::has_effective_unpushed;
pub use decide::is_clean_followup_rescue;
pub use decide::starts_with_fix_word;
pub use merge_group_status_verdict::MergeGroupStatusVerdict;
pub use reply_input::ReplyInput;
pub use reply_verdict::ReplyVerdict;
