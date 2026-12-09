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
  /// Number of commit SHAs cited by the reply.
  pub cited_count: u64,
  /// Number of cited SHAs not pushed before the PR head (including force-push history).
  pub unpushed_count: u64,
  /// Comparison of the reply timestamp against `REQUIRE_SHA_SINCE`.
  pub since_verdict: SinceVerdict,
}

impl ReplyInput {
  /// Constructs a `ReplyInput`.
  #[must_use]
  pub const fn new(
    is_resolved: bool,
    is_bot: bool,
    claims_fix: bool,
    cited_count: u64,
    unpushed_count: u64,
    since_verdict: SinceVerdict,
  ) -> Self {
    Self { is_resolved, is_bot, claims_fix, cited_count, unpushed_count, since_verdict }
  }
}
