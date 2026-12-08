//! Which jobs the issue names.

use crate::workflow::equal;

const FAILURE: &[u8] = b"failure";
const CANCELLED: &[u8] = b"cancelled";

/// Whether the issue names a job with this result (`needs.<job>.result`): a job that failed or timed out (`failure`
/// or `cancelled`).
#[must_use]
pub const fn failed(result: &[u8]) -> bool {
  equal(result, FAILURE) || equal(result, CANCELLED)
}
