//! Production Rust path recognition.

use crate::mutate_model::changes::under;

/// Whether `path[start..end]` starts with `prefix`.
const fn starts_with(path: &[u8], start: usize, end: usize, prefix: &[u8]) -> bool {
  if start > end || end > path.len() || end - start < prefix.len() {
    return false;
  }
  let mut i = 0;
  while i < prefix.len() {
    if path[start + i] != prefix[i] {
      return false;
    }
    i += 1;
  }
  true
}

/// Whether `path[start..end]` is a production Rust path under `crates/<name>/src` or `tools/<name>/src`.
#[must_use]
pub const fn is_prod_rust(path: &[u8], start: usize, end: usize) -> bool {
  if start > end || end > path.len() {
    return false;
  }
  let after_root = if starts_with(path, start, end, b"crates/") {
    start + 7
  } else if starts_with(path, start, end, b"tools/") {
    start + 6
  } else {
    return false;
  };
  let mut slash = after_root;
  while slash < end && path[slash] != b'/' {
    slash += 1;
  }
  if slash == after_root || slash >= end {
    return false;
  }
  let after_pkg = slash + 1;
  under(path, after_pkg, end, b"src")
}
