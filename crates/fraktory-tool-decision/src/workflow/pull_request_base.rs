//! The commit that the checks of a pull request which diff against a base compare with.

/// Which commit `syn-check-guard` and `formal-evidence` compare a pull request with, as
/// `cargo xtask ci-checkout pull-request` writes it to `base` in `$GITHUB_OUTPUT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullRequestBase {
  /// The first parent of the test merge, once [`super::test_merge`] passed: main as GitHub merged the head onto it.
  /// The base of the event can predate it when main moves just before the event (#173).
  TestMergeFirstParent,
  /// The base that the event names: CI checks the test merge only for a pull request into main.
  EventBase,
}
