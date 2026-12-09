//! Generators of raw byte slices, including invalid UTF-8, NUL, control characters, whitespace, and long inputs.

use crate::name_mutation::mutated_name;
use proptest::prelude::*;
use proptest::sample::{select, Index};

/// A short byte sequence that is never valid UTF-8 on its own or at the boundary of valid ASCII text.
fn invalid_utf8_fragment() -> impl Strategy<Value = Vec<u8>> {
  prop_oneof![
    Just(vec![0xff]),
    Just(vec![0xfe]),
    Just(vec![0xc0, 0xaf]),
    Just(vec![0xc1, 0xbf]),
    Just(vec![0xf5, 0x80, 0x80, 0x80]),
    Just(vec![0xed, 0xa0, 0x80]),
    Just(vec![0x80]),
    Just(vec![0xc2]),
    Just(vec![0xe0, 0xa0]),
    Just(vec![0xf0, 0x90, 0x80]),
  ]
}

fn control_or_whitespace_byte() -> impl Strategy<Value = u8> {
  prop_oneof![Just(0x00), Just(0x01), Just(b'\t'), Just(b'\n'), Just(b'\r'), Just(b' '), Just(0x7f),]
}

/// Raw byte sequences that are guaranteed to fail `core::str::from_utf8`, including valid names corrupted with
/// non-UTF-8 bytes and long inputs.
pub fn invalid_utf8_bytes(names: &'static [&'static str]) -> impl Strategy<Value = Vec<u8>> {
  let surrounding_random = (
    proptest::collection::vec(any::<u8>(), 0..=32),
    invalid_utf8_fragment(),
    proptest::collection::vec(any::<u8>(), 0..=32),
  )
    .prop_map(|(mut prefix, fragment, suffix)| {
      prefix.extend_from_slice(&fragment);
      prefix.extend_from_slice(&suffix);
      prefix
    });

  let corrupted_name = (select(names), invalid_utf8_fragment(), any::<Index>()).prop_map(|(name, fragment, index)| {
    let mut bytes = name.as_bytes().to_vec();
    let at = index.index(bytes.len() + 1);
    bytes.splice(at..at, fragment);
    bytes
  });

  let long_invalid =
    (proptest::collection::vec(any::<u8>(), 128..=1024), invalid_utf8_fragment()).prop_map(|(mut prefix, fragment)| {
      prefix.extend_from_slice(&fragment);
      prefix
    });

  prop_oneof![surrounding_random, corrupted_name, long_invalid]
    .prop_filter("偶然に有効な UTF-8 になった", |bytes| core::str::from_utf8(bytes).is_err())
}

/// Arbitrary byte sequences mixed with valid names, mutated names, NUL/control/whitespace-padded names, long inputs,
/// and invalid UTF-8 sequences.
pub fn any_byte_input(names: &'static [&'static str]) -> impl Strategy<Value = Vec<u8>> {
  let padded_name = (select(names), control_or_whitespace_byte(), any::<bool>()).prop_map(|(name, byte, at_start)| {
    let mut bytes = name.as_bytes().to_vec();
    if at_start {
      bytes.insert(0, byte);
    } else {
      bytes.push(byte);
    }
    bytes
  });

  prop_oneof![
    Just(Vec::new()),
    proptest::collection::vec(any::<u8>(), 0..=64),
    proptest::collection::vec(any::<u8>(), 128..=1024),
    select(names).prop_map(|name| name.as_bytes().to_vec()),
    mutated_name(names).prop_map(String::into_bytes),
    padded_name,
    invalid_utf8_bytes(names),
  ]
}
