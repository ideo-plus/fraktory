//! The Quint module that records the value of every invariant along a simulation.

use alloc::{string::String, vec::Vec};

/// A Quint module that wraps the model and records, in each state, the value every invariant had in the state
/// before it.
///
/// `quint run` with [`Probe::init`] and [`Probe::step`] produces traces whose states carry the Boolean variables
/// [`Probe::variables`]. The trace check compares them with the Lean invariants, so the expected value of an
/// invariant comes from the Quint evaluator, not from the translation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
  /// The name of the wrapping module.
  pub module: String,
  /// The name of its initializer action.
  pub init: String,
  /// The name of its step action.
  pub step: String,
  /// The recording variables, one per invariant, in the order of the invariants.
  pub variables: Vec<String>,
  /// The text of the module.
  pub text: String,
}
