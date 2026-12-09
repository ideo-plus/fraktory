//! Pure Quint-to-Lean translation decisions used by `crates/quint-lean`.
//!
//! The reference model is `models/tooling/quint_lean.qnt`.

mod action_call_verdict;
mod bytes;
mod decide;
mod itf_invariant_verdict;
mod let_binding_verdict;
mod mode_verdict;
mod opcode_category;
mod qualifier_kind;
mod record_match_verdict;
mod state_arg_verdict;
mod translation_mode;
mod tuple_support_verdict;

pub use action_call_verdict::ActionCallVerdict;
pub use decide::decide_action_call;
pub use decide::decide_definition_mode;
pub use decide::decide_itf_invariant;
pub use decide::decide_let_binding;
pub use decide::decide_record_match;
pub use decide::decide_state_arg;
pub use decide::decide_tuple_arity;
pub use decide::decide_var_access;
pub use decide::is_atomic_term;
pub use decide::is_generated_name;
pub use decide::is_invariant_definition;
pub use decide::is_lean_keyword;
pub use decide::is_plain_ascii_ident;
pub use decide::is_valid_tuple_item_index;
pub use decide::needs_lean_quoting;
pub use itf_invariant_verdict::ItfInvariantVerdict;
pub use let_binding_verdict::LetBindingVerdict;
pub use mode_verdict::ModeVerdict;
pub use opcode_category::OpcodeCategory;
pub use qualifier_kind::QualifierKind;
pub use record_match_verdict::RecordMatchVerdict;
pub use state_arg_verdict::StateArgVerdict;
pub use translation_mode::TranslationMode;
pub use tuple_support_verdict::TupleSupportVerdict;
