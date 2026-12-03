//! Aeneas による Lean での形式検証の導入確認用 crate。
//!
//! ここにある型は、`fraktory-domain` に検証できる型ができるまでのダミーの検証対象である。
//! Charon、Aeneas、Lean の流れが通ることだけを確かめる。証明は `verification/lean` にある。
//! 本体の型ができたら、検証対象をそちらへ移し、この crate は消す。
#![deny(missing_docs)]
#![deny(unreachable_pub)]
#![deny(clippy::missing_const_for_fn)]
#![deny(clippy::must_use_candidate)]

/// 上限つきのカウンター（ダミーの検証対象）。値は常に `0..=limit` に収まる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundedCounter {
  count: u32,
  limit: u32,
}

impl BoundedCounter {
  /// 値が 0 で、上限が `limit` のカウンターを作る。
  #[must_use]
  pub const fn new(limit: u32) -> Self {
    Self { count: 0, limit }
  }

  /// 現在の値。
  #[must_use]
  pub const fn count(&self) -> u32 {
    self.count
  }

  /// 上限。
  #[must_use]
  pub const fn limit(&self) -> u32 {
    self.limit
  }

  /// 値に `delta` を加えて `true` を返す。上限を超える場合は値を変えずに `false` を返す。
  pub const fn add(&mut self, delta: u32) -> bool {
    if delta <= self.limit - self.count {
      self.count += delta;
      true
    } else {
      false
    }
  }

  /// 値を 0 に戻す。
  pub const fn reset(&mut self) {
    self.count = 0;
  }
}
