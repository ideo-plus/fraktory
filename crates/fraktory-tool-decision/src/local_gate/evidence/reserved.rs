//! Detects Quint `val invariant` declarations that collide with Veil `--proofs` reserved words.

const fn is_ident_byte(byte: u8) -> bool {
  (byte >= b'0' && byte <= b'9') || (byte >= b'a' && byte <= b'z') || (byte >= b'A' && byte <= b'Z') || byte == b'_'
}

const fn is_ws(byte: u8) -> bool {
  byte == b' ' || byte == b'\t' || byte == b'\r' || byte == b'\n'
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

const fn is_boundary_before(bytes: &[u8], i: usize) -> bool {
  if i == 0 {
    return true;
  }
  if is_ident_byte(bytes[i - 1]) {
    return false;
  }
  true
}

const fn skip_ws(bytes: &[u8], mut i: usize) -> usize {
  while i < bytes.len() && is_ws(bytes[i]) {
    i += 1;
  }
  i
}

const fn skip_line_comment(bytes: &[u8], mut i: usize) -> usize {
  while i < bytes.len() {
    if bytes[i] == b'\n' {
      return i + 1;
    }
    i += 1;
  }
  i
}

const fn skip_block_comment(bytes: &[u8], mut i: usize) -> usize {
  while i < bytes.len() {
    if bytes.len() - i >= 2 && bytes[i] == b'*' && bytes[i + 1] == b'/' {
      return i + 2;
    }
    i += 1;
  }
  i
}

const fn skip_string(bytes: &[u8], mut i: usize) -> usize {
  while i < bytes.len() {
    if bytes[i] == b'\\' {
      if bytes.len() - i >= 2 {
        i += 2;
      } else {
        return bytes.len();
      }
    } else if bytes[i] == b'"' {
      return i + 1;
    } else {
      i += 1;
    }
  }
  i
}

const fn matches_val_invariant_at(source: &[u8], i: usize) -> bool {
  if !is_boundary_before(source, i) {
    return false;
  }
  if !match_word(source, i, source.len(), b"val") {
    return false;
  }
  let after_val = i + 3;
  if after_val >= source.len() || !is_ws(source[after_val]) {
    return false;
  }
  let j = skip_ws(source, after_val);
  if !match_word(source, j, source.len(), b"invariant") {
    return false;
  }
  let after_inv = j + 9;
  after_inv == source.len() || !is_ident_byte(source[after_inv])
}

/// Returns `true` if `source` declares a Quint value named `invariant` (`val invariant`),
/// ignoring `//` line comments, `/* ... */` block comments, and `"..."` string literals,
/// and handling whitespace including newlines between `val` and `invariant`.
#[must_use]
pub const fn has_reserved_val_invariant(source: &[u8]) -> bool {
  let mut i = 0;
  while i < source.len() {
    if source.len() - i >= 2 && source[i] == b'/' && source[i + 1] == b'/' {
      i = skip_line_comment(source, i + 2);
    } else if source.len() - i >= 2 && source[i] == b'/' && source[i + 1] == b'*' {
      i = skip_block_comment(source, i + 2);
    } else if source[i] == b'"' {
      i = skip_string(source, i + 1);
    } else if matches_val_invariant_at(source, i) {
      return true;
    } else {
      i += 1;
    }
  }
  false
}
