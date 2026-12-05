//! Attractor 仕様（strongdm/attractor の `attractor-spec.md`）のドメインモデル。

mod built_in_handler_type;
mod custom_handler_type;
mod decimal;
mod edge_weight;
mod fidelity_mode;
mod handler_type;
mod max_retries;
mod node_id;
mod reasoning_effort;
mod shape;
mod stage_status;
mod timeout;

pub use built_in_handler_type::{BuiltInHandlerType, ParseBuiltInHandlerTypeError};
pub use custom_handler_type::{CustomHandlerType, ParseCustomHandlerTypeError};
pub use edge_weight::{EdgeWeight, ParseEdgeWeightError};
pub use fidelity_mode::{FidelityMode, ParseFidelityModeError};
pub use handler_type::{HandlerType, ParseHandlerTypeError};
pub use max_retries::{MaxRetries, ParseMaxRetriesError};
pub use node_id::{NodeId, ParseNodeIdError};
pub use reasoning_effort::{ParseReasoningEffortError, ReasoningEffort};
pub use shape::{ParseShapeError, Shape};
pub use stage_status::{ParseStageStatusError, StageStatus};
pub use timeout::{ParseTimeoutError, Timeout};
