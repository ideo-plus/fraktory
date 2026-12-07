//! Tests of how the merge step reads `GH_REPO`. The property tests compare `RepositorySource::of` with a model
//! written with the standard library, which the decision library cannot use.

use fraktory_tool_decision::merge_pr::{RepositoryMalformation, RepositorySource, Segment};
use proptest::{collection::vec, prelude::*};

/// The reading of `GH_REPO` that `RepositorySource::of` must agree with, as owner and name instead of segments.
#[derive(Debug, PartialEq, Eq)]
enum Model {
  Remote,
  GhRepo { owner: Vec<u8>, name: Vec<u8>, on_github_com: bool },
  Malformed(RepositoryMalformation),
}

fn model(value: &[u8]) -> Model {
  if value.is_empty() {
    return Model::Remote;
  }
  let segments: Vec<&[u8]> = value.split(|&byte| byte == b'/').collect();
  let (host, owner, name) = match segments[..] {
    | [owner, name] => (None, owner, name),
    | [host, owner, name] => (Some(host), owner, name),
    | _ => return Model::Malformed(RepositoryMalformation::SegmentCount),
  };
  if host.is_some_and(<[u8]>::is_empty) || owner.is_empty() || name.is_empty() {
    return Model::Malformed(RepositoryMalformation::EmptySegment);
  }
  let valid = |segment: &[u8]| {
    segment != b"."
      && segment != b".."
      && segment.iter().all(|&byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
  };
  if !host.is_none_or(valid) || !valid(owner) || !valid(name) {
    return Model::Malformed(RepositoryMalformation::InvalidSegment);
  }
  if let Some(host) = host {
    let host = host.to_ascii_lowercase();
    if host != b"github.com" && !host.ends_with(b".github.com") {
      return Model::Malformed(RepositoryMalformation::UnsupportedHost);
    }
  }
  Model::GhRepo { owner: owner.to_vec(), name: name.to_vec(), on_github_com: host.is_some() }
}

fn read(value: &[u8]) -> Model {
  let slice = |segment: Segment| value[segment.start..segment.end].to_vec();
  match RepositorySource::of(value) {
    | RepositorySource::Remote => Model::Remote,
    | RepositorySource::GhRepo { owner, name, on_github_com } => {
      Model::GhRepo { owner: slice(owner), name: slice(name), on_github_com }
    },
    | RepositorySource::Malformed(malformation) => Model::Malformed(malformation),
  }
}

/// Values made mostly of the bytes that matter (`/`, `.`, `:`, the edges of the allowed ranges), with any byte mixed
/// in.
fn value() -> impl Strategy<Value = Vec<u8>> {
  let byte = prop_oneof![
    4 => Just(b'/'),
    2 => Just(b'.'),
    1 => Just(b':'),
    4 => prop::sample::select(b"aAzZ09-_".to_vec()),
    2 => prop::sample::select(b"@[`{ \t?#%\\".to_vec()),
    1 => any::<u8>(),
  ];
  vec(byte, 0..12)
}

/// Hosts around `github.com`: itself, subdomains, other cases, and names that only look like it.
fn host() -> impl Strategy<Value = Vec<u8>> {
  prop::sample::select(vec![
    &b"github.com"[..],
    b"j5ik2o.github.com",
    b"GitHub.COM",
    b"a.b.github.com",
    b".github.com",
    b"evilgithub.com",
    b"github.com.evil",
    b"ithub.com",
    b"github.co",
    b"ghe.example.com",
    b"github.com:443",
  ])
  .prop_map(<[u8]>::to_vec)
}

fn segment() -> impl Strategy<Value = Vec<u8>> {
  vec(prop::sample::select(b"abcXYZ019-_.".to_vec()), 1..8)
    .prop_filter("not a dot segment", |segment| segment != b"." && segment != b"..")
}

proptest! {
  #[test]
  fn agrees_with_the_model(value in value()) {
    prop_assert_eq!(read(&value), model(&value));
  }

  #[test]
  fn a_set_value_never_falls_back_to_the_remotes(value in value()) {
    prop_assume!(!value.is_empty());
    prop_assert_ne!(RepositorySource::of(&value), RepositorySource::Remote);
  }

  #[test]
  fn agrees_with_the_model_on_hosts(host in host(), rest in value()) {
    let mut value = host;
    value.push(b'/');
    value.extend_from_slice(&rest);
    prop_assert_eq!(read(&value), model(&value));
  }

  #[test]
  fn reads_owner_and_name_without_a_host(owner in segment(), name in segment()) {
    let value = [&owner[..], &b"/"[..], &name[..]].concat();
    prop_assert_eq!(read(&value), Model::GhRepo { owner, name, on_github_com: false });
  }

  #[test]
  fn reads_owner_and_name_under_github_com(
    host in prop::sample::select(vec![&b"github.com"[..], b"j5ik2o.github.com", b"GitHub.COM"]),
    owner in segment(),
    name in segment(),
  ) {
    let value = [host, &b"/"[..], &owner[..], &b"/"[..], &name[..]].concat();
    prop_assert_eq!(read(&value), Model::GhRepo { owner, name, on_github_com: true });
  }
}

fn gh_repo(owner: &[u8], name: &[u8], on_github_com: bool) -> Model {
  Model::GhRepo { owner: owner.to_vec(), name: name.to_vec(), on_github_com }
}

#[test]
fn unset_or_empty_reads_the_remotes() {
  assert_eq!(RepositorySource::of(b""), RepositorySource::Remote);
}

#[test]
fn reads_the_forms_that_gh_takes() {
  assert_eq!(read(b"ideo-plus/fraktory"), gh_repo(b"ideo-plus", b"fraktory", false));
  assert_eq!(read(b"github.com/ideo-plus/fraktory"), gh_repo(b"ideo-plus", b"fraktory", true));
  assert_eq!(read(b"j5ik2o.github.com/ideo-plus/fraktory"), gh_repo(b"ideo-plus", b"fraktory", true));
  assert_eq!(read(b"GITHUB.com/a_b/c.d"), gh_repo(b"a_b", b"c.d", true));
  assert_eq!(read(b"o/.github"), gh_repo(b"o", b".github", false));
  assert_eq!(read(b"o/..."), gh_repo(b"o", b"...", false));
}

#[test]
fn rejects_a_host_other_than_github_com() {
  for value in
    [&b"ghe.example.com/o/n"[..], b"evilgithub.com/o/n", b"github.com.evil/o/n", b"ithub.com/o/n", b"github.co/o/n"]
  {
    assert_eq!(read(value), Model::Malformed(RepositoryMalformation::UnsupportedHost), "{value:?}");
  }
  assert_eq!(read(b"github.com:443/o/n"), Model::Malformed(RepositoryMalformation::InvalidSegment));
}

#[test]
fn needs_two_or_three_segments() {
  for value in [&b"ideo-plus"[..], b"a/b/c/d", b"https://github.com/ideo-plus/fraktory"] {
    assert_eq!(read(value), Model::Malformed(RepositoryMalformation::SegmentCount), "{value:?}");
  }
}

#[test]
fn rejects_an_empty_segment() {
  for value in [&b"/"[..], b"/fraktory", b"ideo-plus/", b"//", b"/ideo-plus/fraktory", b"ideo-plus//fraktory"] {
    assert_eq!(read(value), Model::Malformed(RepositoryMalformation::EmptySegment), "{value:?}");
  }
}

#[test]
fn rejects_a_byte_just_outside_each_allowed_range() {
  for byte in [b'@', b'[', b'`', b'{', b':', b' ', b'?', b'#', 0x80] {
    for value in [[b'o', byte, b'/', b'n'], [b'o', b'/', b'n', byte]] {
      assert_eq!(read(&value), Model::Malformed(RepositoryMalformation::InvalidSegment), "{value:?}");
    }
  }
  assert_eq!(read(b"github@com/o/n"), Model::Malformed(RepositoryMalformation::InvalidSegment));
}

#[test]
fn rejects_dot_segments() {
  for value in [&b"./n"[..], b"o/.", b"../n", b"o/..", b"./o/n", b"../o/n"] {
    assert_eq!(read(value), Model::Malformed(RepositoryMalformation::InvalidSegment), "{value:?}");
  }
}
