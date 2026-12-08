//! Detects Quint `val invariant` declarations that collide with Veil `--proofs` reserved words.

const fn is_ident_byte(byte: u8) -> bool {
  (byte >= b'0' && byte <= b'9') || (byte >= b'a' && byte <= b'z') || (byte >= b'A' && byte <= b'Z') || byte == b'_'
}

const fn is_space(byte: u8) -> bool {
  byte == b' ' || byte == b'\t' || byte == b'\r'
}

const fn match_word(bytes: &[u8], start: usize, end: usize, word: &[u8]) -> bool {
  if start > end || end > bytes.len() || end - start < word.len() {
    return false;
  }
  let mut i = 0;
  while i < word.len() {
    if bytes[start + i] != word[i] {
      return false;
    }
    i += 1;
  }
  true
}

const fn is_boundary_before(bytes: &[u8], start: usize, i: usize) -> bool {
  if i == start {
    return true;
  }
  if is_ident_byte(bytes[i - 1]) {
    return false;
  }
  true
}

const fn line_has_val_invariant(bytes: &[u8], start: usize, end: usize) -> bool {
  // Strip `//` line comment if present.
  let mut code_end = start;
  while code_end < end {
    if code_end + 1 < end && bytes[code_end] == b'/' && bytes[code_end + 1] == b'/' {
      break;
    }
    code_end += 1;
  }

  let mut i = start;
  while code_end - i >= 3 {
    if is_boundary_before(bytes, start, i) && match_word(bytes, i, code_end, b"val") {
      let mut j = i + 3;
      if j < code_end && is_space(bytes[j]) {
        while j < code_end && is_space(bytes[j]) {
          j += 1;
        }
        if match_word(bytes, j, code_end, b"invariant") {
          let after = j + 9;
          if after == code_end || !is_ident_byte(bytes[after]) {
            return true;
          }
        }
      }
    }
    i += 1;
  }
  false
}

/// Returns `true` if `source` declares a Quint value named `invariant` (`val invariant`),
/// which causes a Lean syntax collision when Quint 0.35.0 generates Veil `--proofs` obligations.
#[must_use]
pub const fn has_reserved_val_invariant(source: &[u8]) -> bool {
  let mut start = 0;
  while start < source.len() {
    let mut end = start;
    while end < source.len() && source[end] != b'\n' {
      end += 1;
    }
    if line_has_val_invariant(source, start, end) {
      return true;
    }
    if end >= source.len() {
      break;
    }
    start = end + 1;
  }
  false
}
