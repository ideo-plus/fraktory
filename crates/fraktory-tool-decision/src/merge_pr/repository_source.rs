//! Where the merge step takes the repository from.

use super::{RepositoryMalformation, Segment};

/// Where the merge step takes the owner and the name of the repository from, decided by `GH_REPO`.
///
/// TAKT runs the merge step in a working clone and names the repository in `GH_REPO`. The clone may have no remote,
/// or an `origin` that points at another repository (the head of a pull request from a fork). `gh` takes `GH_REPO` as
/// `OWNER/REPO` or `HOST/OWNER/REPO`, but `gh repo view` without an argument ignores it and reads the remotes, so the
/// merge step reads `GH_REPO` itself. The host is not kept: `gh api` sends every query to its default host whatever
/// `GH_REPO` names, and gh reads a host such as `j5ik2o.github.com` (an SSH alias that TAKT derives from `origin`)
/// as `github.com`, which `gh api --hostname` does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositorySource {
  /// `GH_REPO` is unset or empty, which `gh` treats alike: the repository comes from the remotes of the working tree.
  Remote,
  /// `GH_REPO` names the repository whose owner and name are these segments of the value.
  GhRepo {
    /// The owner.
    owner: Segment,
    /// The name.
    name: Segment,
  },
  /// `GH_REPO` is set but names no repository. The merge step fails instead of falling back to the remotes.
  Malformed(RepositoryMalformation),
}

impl RepositorySource {
  /// Reads the bytes of `GH_REPO`, given as empty when it is unset.
  ///
  /// The checks run in order: the number of segments, then empty segments, then the bytes of each segment.
  #[must_use]
  pub const fn of(gh_repo: &[u8]) -> Self {
    if gh_repo.is_empty() {
      return Self::Remote;
    }
    let mut slashes: usize = 0;
    let mut first = 0;
    let mut second = 0;
    let mut index = 0;
    while index < gh_repo.len() {
      if gh_repo[index] == b'/' {
        if slashes == 0 {
          first = index;
        } else if slashes == 1 {
          second = index;
        }
        slashes += 1;
      }
      index += 1;
    }
    let (host, owner, name) = match slashes {
      | 1 => (None, Segment { start: 0, end: first }, Segment { start: first + 1, end: gh_repo.len() }),
      | 2 => (
        Some(Segment { start: 0, end: first }),
        Segment { start: first + 1, end: second },
        Segment { start: second + 1, end: gh_repo.len() },
      ),
      | _ => return Self::Malformed(RepositoryMalformation::SegmentCount),
    };
    let host_empty = match host {
      | Some(host) => host.start == host.end,
      | None => false,
    };
    if host_empty || owner.start == owner.end || name.start == name.end {
      return Self::Malformed(RepositoryMalformation::EmptySegment);
    }
    let host_valid = match host {
      | Some(host) => is_valid(gh_repo, host, true),
      | None => true,
    };
    if !host_valid || !is_valid(gh_repo, owner, false) || !is_valid(gh_repo, name, false) {
      return Self::Malformed(RepositoryMalformation::InvalidSegment);
    }
    Self::GhRepo { owner, name }
  }
}

/// Whether a non-empty segment is neither `.` nor `..` and holds only the bytes a segment may hold.
///
/// The bytes are matched one by one in a `while` loop, because `is_ascii_*` becomes a bodiless declaration (an axiom)
/// in Aeneas.
const fn is_valid(value: &[u8], segment: Segment, host: bool) -> bool {
  let length = segment.end - segment.start;
  if value[segment.start] == b'.' && (length == 1 || (length == 2 && value[segment.start + 1] == b'.')) {
    return false;
  }
  let mut index = segment.start;
  while index < segment.end {
    let allowed = match value[index] {
      | b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => true,
      | b':' => host,
      | _ => false,
    };
    if !allowed {
      return false;
    }
    index += 1;
  }
  true
}
