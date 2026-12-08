//! Unit and property-based tests for `fraktory_tool_decision::local_gate`.

use fraktory_tool_decision::local_gate::{
  evidence::{
    self, has_reserved_val_invariant, parse_exemption_line, EvidenceInput, EvidenceOutcome, ExemptionKind,
    ExemptionParse, ExemptionRecord,
  },
  mode::{self, ExecutionMode, ModeInput, RejectReason},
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
