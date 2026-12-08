//! Unit and property-based tests for `fraktory_tool_decision::local_gate`.

use fraktory_tool_decision::local_gate::{
  evidence::{
    self, has_reserved_val_invariant, parse_exemption_line, EvidenceInput, EvidenceOutcome, ExemptionKind,
    ExemptionParse, ExemptionRecord,
  },
  mode::{
    self, decide_apalache_jobs, ExecutionMode, ModeInput, ParallelismDecision, RejectReason, DEFAULT_CI_APALACHE_JOBS,
    MAX_CI_APALACHE_JOBS,
  },
  plan::{self, is_prod_rust},
};
use proptest::prelude::*;

#[test]
fn prod_rust_detects_new_crates_and_tools() {
  assert!(is_prod_rust(b"crates/fraktory-new/src/lib.rs", 0, 30));
  assert!(is_prod_rust(b"tools/req-trace/src/ears.rs", 0, 27));
  assert!(!is_prod_rust(b"crates/fraktory-domain/tests/shape.rs", 0, 37));
  assert!(!is_prod_rust(b"crates/fraktory-domain/Cargo.toml", 0, 33));
  assert!(!is_prod_rust(b"docs/tooling.md", 0, 15));
}

#[test]
fn parse_exemption_accepts_strict_four_categories_and_rejects_aeneas_unsupported() {
  let valid_cases = [
    (
      "Lean 対象外: concurrency-async | `crates/fraktory-new/src/actor.rs:12` | async mailbox | 代替検証: `models/tooling/local_gate.qnt`",
      ExemptionKind::ConcurrencyAsync,
      "crates/fraktory-new/src/actor.rs",
      "models/tooling/local_gate.qnt",
    ),
    (
      "- Lean 対象外: ffi-unsafe-io | `tools/req-trace/src/cli.rs:42` | OS file I/O | 代替検証: `xtask/tests/local_gate.rs`",
      ExemptionKind::FfiUnsafeIo,
      "tools/req-trace/src/cli.rs",
      "xtask/tests/local_gate.rs",
    ),
    (
      "Lean 対象外: ci-docs-non-decider | `tools/req-trace/src/main.rs:5` | CLI glue | 代替検証: `scripts/test-trace-requirements.sh`",
      ExemptionKind::CiDocsNonDecider,
      "tools/req-trace/src/main.rs",
      "scripts/test-trace-requirements.sh",
    ),
    (
      "Lean 対象外: thin-delegation-only | `crates/fraktory-domain/src/lib.rs:1` | thin wrapper | 代替検証: `crates/fraktory-domain/tests/value_rules_mbt.rs`",
      ExemptionKind::ThinDelegationOnly,
      "crates/fraktory-domain/src/lib.rs",
      "crates/fraktory-domain/tests/value_rules_mbt.rs",
    ),
  ];

  for (line, expected_kind, expected_path, expected_alt) in valid_cases {
    let parsed = parse_exemption_line(line.as_bytes());
    let ExemptionParse::Valid(ExemptionRecord { kind, path_start, path_end, alt_start, alt_end }) = parsed else {
      panic!("expected valid exemption for {line:?}, got {parsed:?}");
    };
    assert_eq!(kind, expected_kind);
    assert_eq!(&line[path_start..path_end], expected_path);
    assert_eq!(&line[alt_start..alt_end], expected_alt);
  }

  let aeneas_line = "Lean 対象外: aeneas-unsupported | `crates/fraktory-domain/src/attractor/timeout.rs:10` | NonZeroU64 | 代替検証: `crates/fraktory-domain/tests/timeout.rs`";
  assert_eq!(parse_exemption_line(aeneas_line.as_bytes()), ExemptionParse::RejectedAeneasUnsupported);

  let bad_cat = "Lean 対象外: refactor-no-logic-change | `crates/fraktory-domain/src/lib.rs:1` | rename | 代替検証: `xtask/tests/check.rs`";
  assert_eq!(parse_exemption_line(bad_cat.as_bytes()), ExemptionParse::InvalidCategory);

  let bad_loc =
    "Lean 対象外: ffi-unsafe-io | `crates/fraktory-domain/src/lib.rs:0` | I/O | 代替検証: `xtask/tests/check.rs`";
  assert_eq!(parse_exemption_line(bad_loc.as_bytes()), ExemptionParse::InvalidLocation);

  let empty_reason =
    "Lean 対象外: ffi-unsafe-io | `crates/fraktory-domain/src/lib.rs:1` | なし | 代替検証: `xtask/tests/check.rs`";
  assert_eq!(parse_exemption_line(empty_reason.as_bytes()), ExemptionParse::EmptyReason);

  let bad_async_alt =
    "Lean 対象外: concurrency-async | `crates/fraktory-new/src/actor.rs:12` | async | 代替検証: `docs/tooling.md`";
  assert_eq!(parse_exemption_line(bad_async_alt.as_bytes()), ExemptionParse::InvalidAltVerification);

  assert_eq!(parse_exemption_line(b"normal comment line"), ExemptionParse::NotDeclaration);
}

#[test]
fn detects_reserved_val_invariant_and_ignores_comments_and_other_names() {
  assert!(has_reserved_val_invariant(b"module m {\n  val invariant = true\n}\n"));
  assert!(has_reserved_val_invariant(b"  pure val   invariant: bool = true\n"));
  assert!(has_reserved_val_invariant(b"  val\n  invariant = true\n"));
  assert!(!has_reserved_val_invariant(b"  // val invariant = true\n  val localGateInvariant = true\n"));
  assert!(!has_reserved_val_invariant(b"  /* val invariant = true */\n  val localGateInvariant = true\n"));
  assert!(!has_reserved_val_invariant(b"  val msg = \"val invariant\"\n"));
  assert!(!has_reserved_val_invariant(b"  val invariantCheck = true\n"));
  assert!(!has_reserved_val_invariant(b"  val my_val invariant = true\n"));
  assert!(has_reserved_val_invariant(b"  val slash = \"\\\"\n  val invariant = true\n"));
}

proptest! {
  #[test]
  fn spoofed_ci_is_always_rejected_when_not_github_actions(
    guard_env_spoofed in any::<bool>(),
    hqrc_local in any::<bool>(),
    phase1_only in any::<bool>(),
    heavy_queue_held in any::<bool>(),
    has_remote_check in any::<bool>(),
    has_heavy_queue in any::<bool>(),
    needs_formal_tools in any::<bool>(),
    has_required_tools in any::<bool>(),
  ) {
    let input = ModeInput {
      github_actions: false,
      ci_env_set: true,
      guard_env_spoofed,
      hqrc_local,
      phase1_only,
      heavy_queue_held,
      has_remote_check,
      has_heavy_queue,
      needs_formal_tools,
      has_required_tools,
    };
    prop_assert_eq!(mode::decide(&input), ExecutionMode::Reject(RejectReason::SpoofedCi));
  }

  #[test]
  fn pre_push_never_enables_heavy_phases(changed in prop::collection::vec("[a-z0-9_./-]{1,40}", 0..8), run_all in any::<bool>()) {
    let listing: Vec<u8> = changed.iter().flat_map(|p| p.bytes().chain([0])).collect();
    let planned = plan::decide(&listing, run_all, true);
    prop_assert!(!planned.rust_fast);
    prop_assert!(!planned.quint_verify);
    prop_assert!(!planned.lean_build);
    prop_assert!(!planned.veil);
  }

  #[test]
  fn invalid_exemption_always_rejects_evidence(
    prod_rust_changed in any::<bool>(),
    covered_by_verification in any::<bool>(),
    has_valid_exemption in any::<bool>(),
  ) {
    let input = EvidenceInput {
      prod_rust_changed,
      covered_by_verification,
      has_valid_exemption,
      has_invalid_exemption: true,
    };
    prop_assert_eq!(evidence::decide(&input), EvidenceOutcome::RejectedInvalidExemption);
  }
}

#[test]
fn check_since_compares_valid_utc_timestamps_and_fails_closed() {
  use fraktory_tool_decision::local_gate::evidence::{check_since, SinceVerdict};

  let cutoff = b"2026-12-08T07:00:00Z";
  assert_eq!(check_since(b"2026-12-08T06:59:59Z", cutoff), SinceVerdict::Grandfathered);
  assert_eq!(check_since(b"2026-12-08T07:00:00Z", cutoff), SinceVerdict::Enforce);
  assert_eq!(check_since(b"2026-12-08T07:00:01Z", cutoff), SinceVerdict::Enforce);
  // Valid leap days (2028, 2000) and non-existent calendar dates (Nov 31, non-leap Feb 29, 1900 Feb 29).
  assert_eq!(check_since(b"2028-02-29T00:00:00Z", cutoff), SinceVerdict::Enforce);
  assert_eq!(check_since(b"2000-02-29T23:59:59Z", cutoff), SinceVerdict::Grandfathered);
  assert_eq!(check_since(b"2026-11-31T00:00:00Z", cutoff), SinceVerdict::InvalidTimestamp);
  assert_eq!(check_since(b"2026-02-29T00:00:00Z", cutoff), SinceVerdict::InvalidTimestamp);
  assert_eq!(check_since(b"1900-02-29T00:00:00Z", cutoff), SinceVerdict::InvalidTimestamp);
  assert_eq!(check_since(b"2026-13-08T07:00:00Z", cutoff), SinceVerdict::InvalidTimestamp);
  assert_eq!(check_since(b"not-a-timestamp", cutoff), SinceVerdict::InvalidTimestamp);
  assert_eq!(check_since(cutoff, b"bad-cutoff"), SinceVerdict::InvalidTimestamp);
}

#[test]
fn lean_audit_classification_and_decision_are_fail_closed() {
  use fraktory_tool_decision::local_gate::lean_audit::{
    classify_axiom, decide, is_axiom_allowed, AxiomKind, LeanAuditInput, LeanAuditOutcome,
  };

  assert_eq!(classify_axiom(b"propext"), AxiomKind::Standard);
  assert_eq!(classify_axiom(b"Classical.choice"), AxiomKind::Standard);
  assert_eq!(classify_axiom(b"Quot.sound"), AxiomKind::Standard);
  assert_eq!(classify_axiom(b"sorryAx"), AxiomKind::Sorry);
  assert_eq!(classify_axiom(b"Lean.ofReduceBool"), AxiomKind::CompilerTrust);
  assert_eq!(classify_axiom(b"Lean.trustCompiler"), AxiomKind::CompilerTrust);
  assert_eq!(classify_axiom(b"customAxiom"), AxiomKind::Custom);

  assert!(is_axiom_allowed(AxiomKind::Standard, false));
  assert!(!is_axiom_allowed(AxiomKind::Sorry, true));
  assert!(!is_axiom_allowed(AxiomKind::CompilerTrust, true));
  assert!(is_axiom_allowed(AxiomKind::Custom, true));
  assert!(!is_axiom_allowed(AxiomKind::Custom, false));

  let base = LeanAuditInput {
    checked_theorems: 10,
    sorry_count: 0,
    compiler_trust_count: 0,
    disallowed_custom_count: 0,
    parse_error: false,
  };
  assert_eq!(decide(&base), LeanAuditOutcome::Passed);
  assert_eq!(decide(&LeanAuditInput { parse_error: true, ..base }), LeanAuditOutcome::RejectedParseError);
  assert_eq!(decide(&LeanAuditInput { checked_theorems: 0, ..base }), LeanAuditOutcome::RejectedNoTheorems);
  assert_eq!(decide(&LeanAuditInput { sorry_count: 1, ..base }), LeanAuditOutcome::RejectedSorry);
  assert_eq!(decide(&LeanAuditInput { compiler_trust_count: 1, ..base }), LeanAuditOutcome::RejectedCompilerTrust);
  assert_eq!(decide(&LeanAuditInput { disallowed_custom_count: 1, ..base }), LeanAuditOutcome::RejectedCustomAxiom);
}

#[test]
fn decide_apalache_jobs_enforces_local_serial_and_ci_bounds() {
  assert_eq!(DEFAULT_CI_APALACHE_JOBS, 3);
  assert_eq!(MAX_CI_APALACHE_JOBS, 3);

  // Local runs never parallelize, even when requested_jobs > 1.
  for req in [0u8, 1, 2, 3, 4, 255] {
    assert_eq!(decide_apalache_jobs(false, false, false, req), ParallelismDecision::Jobs(1));
    assert_eq!(decide_apalache_jobs(false, true, false, req), ParallelismDecision::Reject(RejectReason::SpoofedCi));
    assert_eq!(decide_apalache_jobs(false, true, true, req), ParallelismDecision::Reject(RejectReason::SpoofedCi));
    assert_eq!(
      decide_apalache_jobs(false, false, true, req),
      ParallelismDecision::Reject(RejectReason::SpoofedGuardEnv)
    );
  }

  // Genuine GitHub Actions defaults to 3 and clamps to 1..=3.
  assert_eq!(decide_apalache_jobs(true, true, false, 0), ParallelismDecision::Jobs(3));
  assert_eq!(decide_apalache_jobs(true, false, false, 1), ParallelismDecision::Jobs(1));
  assert_eq!(decide_apalache_jobs(true, true, true, 2), ParallelismDecision::Jobs(2));
  assert_eq!(decide_apalache_jobs(true, true, false, 3), ParallelismDecision::Jobs(3));
  assert_eq!(decide_apalache_jobs(true, true, false, 4), ParallelismDecision::Jobs(3));
  assert_eq!(decide_apalache_jobs(true, true, false, 255), ParallelismDecision::Jobs(3));
}

proptest! {
  #[test]
  fn local_apalache_jobs_never_exceeds_one(
    ci_env_set in any::<bool>(),
    guard_env_spoofed in any::<bool>(),
    requested_jobs in any::<u8>(),
  ) {
    match decide_apalache_jobs(false, ci_env_set, guard_env_spoofed, requested_jobs) {
      | ParallelismDecision::Jobs(jobs) => {
        prop_assert_eq!(jobs, 1);
        prop_assert!(!ci_env_set);
        prop_assert!(!guard_env_spoofed);
      },
      | ParallelismDecision::Reject(RejectReason::SpoofedCi) => prop_assert!(ci_env_set),
      | ParallelismDecision::Reject(RejectReason::SpoofedGuardEnv) => {
        prop_assert!(!ci_env_set);
        prop_assert!(guard_env_spoofed);
      },
      | other => prop_assert!(false, "unexpected decision: {other:?}"),
    }
  }

  #[test]
  fn ci_apalache_jobs_always_within_bounds(
    ci_env_set in any::<bool>(),
    guard_env_spoofed in any::<bool>(),
    requested_jobs in any::<u8>(),
  ) {
    match decide_apalache_jobs(true, ci_env_set, guard_env_spoofed, requested_jobs) {
      | ParallelismDecision::Jobs(jobs) => {
        prop_assert!((1..=MAX_CI_APALACHE_JOBS).contains(&jobs));
      },
      | other => prop_assert!(false, "CI should always yield bounded Jobs, got {other:?}"),
    }
  }
}
