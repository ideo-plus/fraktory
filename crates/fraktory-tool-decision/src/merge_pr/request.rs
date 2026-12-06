//! How `merge-pr.sh` was called.

/// How `merge-pr.sh` was called.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
  /// `--dry-run`: stop before the merge and report what the checks found.
  pub dry_run: bool,
  /// A pull request number was given. Without one, the pull request of the current branch is merged only when its
  /// head equals the local `HEAD`.
  pub number_given: bool,
}
