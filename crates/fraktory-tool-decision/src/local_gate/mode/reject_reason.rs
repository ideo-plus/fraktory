//! Fail-closed rejection reasons (all map to exit code 2).

/// Reason why the local gate refused to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
  /// `CI` was set locally without `GITHUB_ACTIONS=true`.
  SpoofedCi,
  /// An internal guard or bypass environment variable was manually set locally.
  SpoofedGuardEnv,
  /// Full orchestrated `check` was invoked while already holding a `heavy-queue` ticket.
  NestedHeavyQueue,
  /// `heavy-queue` is absent on a non-CI local machine.
  MissingHeavyQueue,
  /// A formal verification tool required by the planned phases is absent.
  MissingFormalTools,
}
