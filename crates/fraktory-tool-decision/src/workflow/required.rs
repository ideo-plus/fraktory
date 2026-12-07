//! Whether the jobs that a required check needs succeeded.

use super::equal;

const SUCCESS: &[u8] = b"success";

/// Whether a job or step result (`needs.<job>.result`, `steps.<step>.outcome`) is exactly `success`. A missing result
/// (the empty string) and every other result (`failure`, `cancelled`, `skipped`) is not.
#[must_use]
pub const fn succeeded(result: &[u8]) -> bool {
  equal(result, SUCCESS)
}

/// Whether `Fraktory CI Gate` passes: the reusable CI workflow, its workspace tests, Aislop, the Lean checks, and the
/// mutation testing of the `.qnt` models all succeeded.
#[must_use]
pub const fn all_succeeded(ci: &[u8], check: &[u8], aislop: &[u8], lean: &[u8], qnt_mutants: &[u8]) -> bool {
  succeeded(ci)
    && succeeded(check)
    && succeeded(aislop)
    && (succeeded(lean) || succeeded(check))
    && succeeded(qnt_mutants)
}
