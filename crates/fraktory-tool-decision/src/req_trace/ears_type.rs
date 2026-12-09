//! EARS template classification for Japanese requirement statements.

use super::bytes::equal;

// 常時
const NAME_UBIQUITOUS: &[u8] = &[0xE5, 0xB8, 0xB8, 0xE6, 0x99, 0x82];
// 事象
const NAME_EVENT_DRIVEN: &[u8] = &[0xE4, 0xBA, 0x8B, 0xE8, 0xB1, 0xA1];
// 状態
const NAME_STATE_DRIVEN: &[u8] = &[0xE7, 0x8A, 0xB6, 0xE6, 0x85, 0x8B];
// 任意の機能
const NAME_OPTIONAL: &[u8] =
  &[0xE4, 0xBB, 0xBB, 0xE6, 0x84, 0x8F, 0xE3, 0x81, 0xAE, 0xE6, 0xA9, 0x9F, 0xE8, 0x83, 0xBD];
// 望まない振る舞い
const NAME_UNWANTED: &[u8] = &[
  0xE6, 0x9C, 0x9B, 0xE3, 0x81, 0xBE, 0xE3, 0x81, 0xAA, 0xE3, 0x81, 0x84, 0xE6, 0x8C, 0xAF, 0xE3, 0x82, 0x8B, 0xE8,
  0x88, 0x9E, 0xE3, 0x81, 0x84,
];

/// EARS template named in a requirement's EARS type line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EarsType {
  /// Ubiquitous requirement.
  Ubiquitous,
  /// Event-driven requirement.
  EventDriven,
  /// State-driven requirement.
  StateDriven,
  /// Optional feature requirement.
  Optional,
  /// Unwanted behavior requirement.
  Unwanted,
}

impl EarsType {
  /// Parses a Japanese EARS template name from UTF-8 bytes.
  #[must_use]
  pub const fn parse_bytes(bytes: &[u8]) -> Option<Self> {
    if equal(bytes, NAME_UBIQUITOUS) {
      Some(Self::Ubiquitous)
    } else if equal(bytes, NAME_EVENT_DRIVEN) {
      Some(Self::EventDriven)
    } else if equal(bytes, NAME_STATE_DRIVEN) {
      Some(Self::StateDriven)
    } else if equal(bytes, NAME_OPTIONAL) {
      Some(Self::Optional)
    } else if equal(bytes, NAME_UNWANTED) {
      Some(Self::Unwanted)
    } else {
      None
    }
  }
}
