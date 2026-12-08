//! Pure classification and allowlist check for Lean axiom names.

use super::AxiomKind;

const fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
  if a.len() != b.len() {
    return false;
  }
  let mut i = 0;
  while i < a.len() {
    if a[i] != b[i] {
      return false;
    }
    i += 1;
  }
  true
}

/// Classifies a Lean axiom name into standard, `sorryAx`, compiler-trust, or custom.
#[must_use]
pub const fn classify_axiom(name: &[u8]) -> AxiomKind {
  if bytes_eq(name, b"propext") || bytes_eq(name, b"Classical.choice") || bytes_eq(name, b"Quot.sound") {
    AxiomKind::Standard
  } else if bytes_eq(name, b"sorryAx") {
    AxiomKind::Sorry
  } else if bytes_eq(name, b"Lean.ofReduceBool") || bytes_eq(name, b"Lean.trustCompiler") {
    AxiomKind::CompilerTrust
  } else {
    AxiomKind::Custom
  }
}

/// Whether an axiom of `kind` is permitted. Only `Standard` and explicitly allowlisted `Custom` axioms are allowed.
#[must_use]
pub const fn is_axiom_allowed(kind: AxiomKind, allowlisted: bool) -> bool {
  match kind {
    | AxiomKind::Standard => true,
    | AxiomKind::Sorry | AxiomKind::CompilerTrust => false,
    | AxiomKind::Custom => allowlisted,
  }
}
