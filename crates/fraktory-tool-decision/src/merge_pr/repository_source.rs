//! Where the merge step takes the repository from.

use super::{RepositoryMalformation, Segment};

/// The host that `gh` reads `github.com` and every subdomain of it as.
const GITHUB_COM: &[u8] = b"github.com";

/// Where the merge step takes the owner and the name of the repository from, decided by `GH_REPO`.
///
/// TAKT runs the merge step in a working clone and names the repository in `GH_REPO`. The clone may have no remote,
/// or an `origin` that points at another repository (the head of a pull request from a fork). `gh` takes `GH_REPO` as
/// `OWNER/REPO` or `HOST/OWNER/REPO`, but `gh repo view` without an argument ignores it and reads the remotes, so the
/// merge step reads `GH_REPO` itself.
///
/// `gh pr` follows the host in `GH_REPO`, but `gh api` does not, so a host is accepted only when it is `github.com`
/// or a subdomain of it, which `gh` reads as `github.com` (TAKT names `j5ik2o.github.com`, an SSH alias of the
/// `origin` of fraktory). The merge step then sends `gh api` to `github.com` as well.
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
    /// Whether the value names a host. The host is then `github.com` or a subdomain of it.
    on_github_com: bool,
  },
  /// `GH_REPO` is set but names no repository that the merge step can query. The merge step fails instead of falling
  /// back to the remotes.
  Malformed(RepositoryMalformation),
}

impl RepositorySource {
  /// Reads the bytes of `GH_REPO`, given as empty when it is unset.
  ///
  /// The checks run in order: the number of segments, empty segments, the bytes of each segment, and the host.
  #[must_use]
  pub const fn of(gh_repo: &[u8]) -> Self {
    if gh_repo.is_empty() {
      return Self::Remote;
    }
    let first = find_slash(gh_repo, 0);
    if first == gh_repo.len() {
      return Self::Malformed(RepositoryMalformation::SegmentCount);
    }
    let second = find_slash(gh_repo, first + 1);
    let (host, owner, name) = if second == gh_repo.len() {
      (None, Segment { start: 0, end: first }, Segment { start: first + 1, end: gh_repo.len() })
    } else if find_slash(gh_repo, second + 1) == gh_repo.len() {
      (
        Some(Segment { start: 0, end: first }),
        Segment { start: first + 1, end: second },
        Segment { start: second + 1, end: gh_repo.len() },
      )
    } else {
      return Self::Malformed(RepositoryMalformation::SegmentCount);
    };
    let host_empty = match host {
      | Some(host) => host.start == host.end,
      | None => false,
    };
    if host_empty || owner.start == owner.end || name.start == name.end {
      return Self::Malformed(RepositoryMalformation::EmptySegment);
    }
    let host_valid = match host {
      | Some(host) => is_valid(gh_repo, host),
      | None => true,
    };
    if !host_valid || !is_valid(gh_repo, owner) || !is_valid(gh_repo, name) {
      return Self::Malformed(RepositoryMalformation::InvalidSegment);
    }
    match host {
      | Some(host) => {
        if !is_github_com(gh_repo, host) {
          return Self::Malformed(RepositoryMalformation::UnsupportedHost);
        }
        Self::GhRepo { owner, name, on_github_com: true }
      },
      | None => Self::GhRepo { owner, name, on_github_com: false },
    }
  }
}

/// The index of the first `/` in `value[start..]`, or `value.len()` when there is none.
const fn find_slash(value: &[u8], start: usize) -> usize {
  let mut index = start;
  while index < value.len() {
    if value[index] == b'/' {
      return index;
    }
    index += 1;
  }
  value.len()
}

/// Whether `byte` is allowed in a host, owner, or repository name segment.
///
/// The bytes are matched directly because `u8::is_ascii_*` becomes a bodiless declaration (an axiom) in Aeneas.
const fn is_allowed_byte(byte: u8) -> bool {
  matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.')
}

/// Whether every byte in `value[segment.start..segment.end]` is allowed in a segment.
const fn all_allowed_bytes(value: &[u8], segment: Segment) -> bool {
  let mut index = segment.start;
  while index < segment.end {
    if !is_allowed_byte(value[index]) {
      return false;
    }
    index += 1;
  }
  true
}

/// Whether a non-empty segment is neither `.` nor `..` and holds only ASCII letters, digits, `-`, `_` and `.`.
const fn is_valid(value: &[u8], segment: Segment) -> bool {
  let length = segment.end - segment.start;
  if value[segment.start] == b'.' && (length == 1 || (length == 2 && value[segment.start + 1] == b'.')) {
    return false;
  }
  all_allowed_bytes(value, segment)
}

/// Whether `value` holds `lower_pattern` at `at`, comparing ASCII uppercase letters as lowercase.
const fn holds_ascii_lower_at(value: &[u8], at: usize, lower_pattern: &[u8]) -> bool {
  let mut index = 0;
  while index < lower_pattern.len() {
    let byte = value[at + index];
    let lower = match byte {
      | b'A'..=b'Z' => byte + (b'a' - b'A'),
      | _ => byte,
    };
    if lower != lower_pattern[index] {
      return false;
    }
    index += 1;
  }
  true
}

/// Whether a valid host is `github.com` or ends with `.github.com`, ignoring ASCII case as `gh` does.
const fn is_github_com(value: &[u8], host: Segment) -> bool {
  let length = host.end - host.start;
  if length < GITHUB_COM.len() {
    return false;
  }
  let suffix = host.end - GITHUB_COM.len();
  if suffix > host.start && value[suffix - 1] != b'.' {
    return false;
  }
  holds_ascii_lower_at(value, suffix, GITHUB_COM)
}
