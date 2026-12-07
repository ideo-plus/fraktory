//! Translates a Quint model into Lean: the definitions, the initial and the step relations, and one statement per
//! invariant that says the invariant holds in every reachable state.
//!
//! The input is the IR of `quint compile` and the source map of `quint parse --source-map`. The crate does no I/O:
//! the caller runs Quint, reads and writes the files, and runs Lean. The translation table and the checks around it
//! are described in `docs/quint-lean.md`.
#![deny(missing_docs)]
#![deny(unreachable_pub)]
#![deny(clippy::missing_errors_doc)]
#![deny(clippy::missing_panics_doc)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::expect_used))]
#![deny(clippy::todo)]
#![deny(clippy::unimplemented)]
#![deny(clippy::print_stdout)]
#![deny(clippy::dbg_macro)]
#![deny(clippy::must_use_candidate)]
#![no_std]

extern crate alloc;

mod error;
mod ir;
mod itf;
mod json;
mod model;
mod probe;
mod source_map;
mod target;
mod term;
mod trace;
mod translate;

pub use error::Error;
pub use json::Json;
pub use model::Model;
pub use probe::Probe;
pub use target::Target;
pub use trace::Trace;
