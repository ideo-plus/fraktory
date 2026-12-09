//! Tests for the value objects that accept names from a table.
//!
//! They share one test crate so that they can share the generator of names broken at one place (`name_mutation`).

mod built_in_handler_type;
mod byte_inputs;
mod custom_handler_type;
mod fidelity_mode;
mod handler_type;
mod name_mutation;
mod reasoning_effort;
mod shape;
mod stage_status;
