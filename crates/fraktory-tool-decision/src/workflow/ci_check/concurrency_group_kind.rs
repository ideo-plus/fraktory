//! Concurrency group classification for `ci.yml` and `main-pr-ci.yml`.

/// Which concurrency group a GitHub Actions workflow run belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcurrencyGroupKind {
  /// `main-pr-ci.yml` `merge_group` run isolated by `head_sha` and `run_attempt`.
  MainPrCiMergeGroup,
  /// `main-pr-ci.yml` first-attempt `pull_request` run keyed by pull request number.
  MainPrCiPullRequest,
  /// `main-pr-ci.yml` isolated run (re-run or other event) keyed by `run_id` and `run_attempt`.
  MainPrCiIsolatedRun,
  /// `ci.yml` first-attempt `push` to `refs/heads/main` serialized in `ci-push-main`.
  CiPushMain,
  /// `ci.yml` first-attempt `pull_request` run keyed by pull request number.
  CiPullRequest,
  /// `ci.yml` isolated run (`workflow_call`, `workflow_dispatch`, re-run, or other branch push).
  CiIsolatedRun,
}
