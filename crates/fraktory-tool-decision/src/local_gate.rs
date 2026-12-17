//! Production Rust paths, formal evidence, Lean axiom audits, and Apalache parallelism.
//!
//! The reference model is `models/tooling/local_gate.qnt`, the MBT driver is
//! `crates/fraktory-tool-decision/tests/local_gate_mbt.rs`, and the Lean proofs live in
//! `verification/lean/FraktoryVerification/Tooling/LocalGate.lean`.

pub mod evidence;
pub mod lean_audit;
pub mod mode;
pub mod plan;
