# fraktory のアーキテクチャ

builtin のアーキテクチャ知識に、fraktory の構成を足す。

## crate の役割

| crate | 役割 |
|-------|------|
| `fraktory-domain` | Attractor のドメインモデルだけを持つ。fraktor-rs のアクター基盤に載せる予定で、アクターに載せる型だけを置く。`no_std` |
| `fraktory-tool-decision` | 開発のツールの判断だけを持つ（マージの判断など）。入出力を持たず、`no_std` で依存の crate なし。組み方は `docs/tooling.md` |
| `xtask` | 開発のツールの外側。gh と git を読み、判断のライブラリに渡す。`cargo xtask <命令>` で動かす |

直列化、DOT の読み込み、I/O は `fraktory-domain` の外の層が持つ。外の層は DTO を持ち、ドメインの型とは `parse`/`new` と `Display` で相互変換する。

## Domain Primitive の形

値を1つ包み、値の規則を入口で確かめる。存在する値は常に正しい。等価は値で決まる。

エラーの enum は、型と別のファイルに置く（syn-check の type-per-file）。

```rust
// src/attractor/parse_max_retries_error.rs
/// Why `MaxRetries::parse` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseMaxRetriesError {
  /// The input was empty.
  Empty,
  /// The input is not made of ASCII digits only.
  NotDecimal,
  /// The value exceeds the u32 maximum.
  Overflow,
}
```

```rust
// src/attractor/max_retries.rs
use core::fmt;

use super::ParseMaxRetriesError;

/// The number of retries after the first attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxRetries(u32);

impl MaxRetries {
  #[must_use]
  pub const fn new(value: u32) -> Self {
    Self(value)
  }

  pub fn parse(text: &str) -> Result<Self, ParseMaxRetriesError> {
    if text.is_empty() {
      return Err(ParseMaxRetriesError::Empty);
    }
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
      return Err(ParseMaxRetriesError::NotDecimal);
    }
    text.parse::<u32>().map(Self).map_err(|_| ParseMaxRetriesError::Overflow)
  }
}

impl fmt::Display for MaxRetries {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}", self.0)
  }
}
```

閉じた集合は enum にし、`parse` は名前の表から引く。`Display` は同じ表から書き戻すので、往復が崩れない。

## モジュール配置

| 配置 | 子を持つモジュール | 葉 |
|------|-------------------|----|
| 使う | `src/attractor.rs` | `src/attractor/node_id.rs` |
| 使わない | `src/attractor/mod.rs` | - |

`lib.rs` は名前を変えない。`#[cfg(test)]` のモジュールはテストコードとして扱う。

{extends: architecture}
