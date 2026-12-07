//! One simulation of the probe module, as the trace check reads it.

use alloc::string::String;

/// A trace of [`crate::Probe`] written by `quint run --out-itf`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trace {
  /// A label for the comments of the generated checks, such as the seed.
  pub label: String,
  /// The ITF JSON.
  pub itf: String,
  /// Whether `quint run --invariants` found every invariant true in every state of the trace, the last one included.
  /// The probe records the value of an invariant only in the state after it, so this is the only source of the
  /// expected values in the last state.
  pub invariants_hold_at_end: bool,
}
