//! Classification of a Lean axiom name reported by `CollectAxioms` or `#print axioms`.

/// Category of an axiom observed in a Lean proof module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxiomKind {
  /// Standard Lean foundational axiom (`propext`, `Classical.choice`, `Quot.sound`).
  Standard,
  /// Unproved hole (`sorryAx`).
  Sorry,
  /// Kernel-bypassing compiler trust axiom (`Lean.ofReduceBool`, `Lean.trustCompiler`).
  CompilerTrust,
  /// Any other axiom (hand-written `axiom` or external FFI boundary axiom).
  Custom,
}
