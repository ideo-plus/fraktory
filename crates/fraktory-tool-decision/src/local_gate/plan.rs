//! Phase selection from changed file paths and invocation flags.

mod decide;
mod flags;

pub use decide::{decide, is_lean_relevant, is_prod_rust, is_quint_relevant, is_veil_relevant};
pub use flags::Plan;
