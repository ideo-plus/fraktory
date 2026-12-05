//! `EdgeWeight`、`MaxRetries`、`Timeout` が共有する10進数の読み取り。
//!
//! Aeneas が変換できる形にするため、イテレーターではなく添字の `while` ループで書く。

/// 先頭から続く ASCII の数字のバイト数。
pub(super) const fn leading_digit_count(bytes: &[u8]) -> usize {
  let mut count = 0;
  while count < bytes.len() && bytes[count].is_ascii_digit() {
    count += 1;
  }
  count
}

/// 数字の並び `digits` を10進数として読む。数字でないバイトがあるか、値が `u64::MAX` を超えれば `None`。
///
/// 呼び出し側は構文（数字だけか）を先に確かめる。数字でないバイトで `None` を返すのは、どの入力でもパニックしないため。
pub(super) fn decimal_value(digits: &[u8]) -> Option<u64> {
  let mut value: u64 = 0;
  let mut index = 0;
  while index < digits.len() {
    let byte = digits[index];
    if !byte.is_ascii_digit() {
      return None;
    }
    // 数字と確かめた後なので、引き算はあふれない。
    let digit = u64::from(byte - b'0');
    value = match value.checked_mul(10) {
      | Some(shifted) => match shifted.checked_add(digit) {
        | Some(next) => next,
        | None => return None,
      },
      | None => return None,
    };
    index += 1;
  }
  Some(value)
}
