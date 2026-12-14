//! Base SHA resolution plan for `cargo xtask syn-check-guard`.

/// How `syn-check-guard` resolves the base commit for a GitHub Actions event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynCheckBasePlan {
  /// `pull_request`: compare against the base that `ci-checkout pull-request` wrote (`pull_request_base`).
  ComparePullRequest,
  /// `merge_group`: compare against `github.event.merge_group.base_sha`.
  CompareMergeGroup,
  /// `push`: compare against `github.event.before` (non-empty and not all zeros).
  ComparePushBefore,
  /// `workflow_dispatch`: compare against explicit `inputs.syn-check-base`.
  CompareDispatchBase,
  /// Legitimate skip boundary (initial `push` with all-zero `before`, `workflow_dispatch` without base, or other).
  SkipBaseDiff,
  /// Fail-closed error: `pull_request` or `merge_group` lacked a valid base SHA.
  MissingBase,
}

impl SynCheckBasePlan {
  /// Whether this plan requires running base-commit `syn-check` comparison.
  #[must_use]
  pub const fn requires_base_comparison(self) -> bool {
    matches!(
      self,
      Self::ComparePullRequest | Self::CompareMergeGroup | Self::ComparePushBefore | Self::CompareDispatchBase
    )
  }

  /// Whether this plan is a fail-closed error before running `syn-check`.
  #[must_use]
  pub const fn is_error(self) -> bool {
    matches!(self, Self::MissingBase)
  }
}
