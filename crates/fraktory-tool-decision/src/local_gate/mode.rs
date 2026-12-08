//! Fail-closed execution mode decisions for `cargo xtask check`.

mod decide;
mod execution_mode;
mod input;
mod reject_reason;

pub use decide::decide;
pub use execution_mode::ExecutionMode;
pub use input::ModeInput;
pub use reject_reason::RejectReason;
