//! Input facts for judging one reply in a pull request review thread.

use crate::local_gate::evidence::SinceVerdict;

/// Pure observations for one review-thread reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReplyInput {
  /// Whether the enclosing review thread is resolved.
  pub is_resolved: bool,
  /// Whether the reply author is a bot account.
  pub is_bot: bool,
  /// Whether the reply body starts with a fix-claim word.
  pub claims_fix: bool,
  /// Number of cited SHAs confirmed pushed in the PR head history.
  pub pushed_count: u64,
  /// Number of cited SHAs that exist in the repository but are not pushed before the PR head.
  pub existing_unpushed_count: u64,
  /// Number of cited hex tokens that do not name a commit in the repository.
  pub nonexistent_count: u64,
  /// Whether a later non-bot reply in the same thread cleanly rescues this reply.
  pub rescued_by_followup: bool,
  /// Comparison of the reply timestamp against `REQUIRE_SHA_SINCE`.
  pub since_verdict: SinceVerdict,
}

impl ReplyInput {
  /// Constructs a `ReplyInput`.
  #[must_use]
  #[allow(clippy::too_many_arguments)]
  pub const fn new(
    is_resolved: bool,
    is_bot: bool,
    claims_fix: bool,
    pushed_count: u64,
    existing_unpushed_count: u64,
    nonexistent_count: u64,
    rescued_by_followup: bool,
    since_verdict: SinceVerdict,
  ) -> Self {
    Self {
      is_resolved,
      is_bot,
      claims_fix,
      pushed_count,
      existing_unpushed_count,
      nonexistent_count,
      rescued_by_followup,
      since_verdict,
    }
  }
}
