//! Unit and property-based tests for `fraktory_tool_decision::workflow::thread_fix_commits`.

use fraktory_tool_decision::{
  local_gate::evidence::SinceVerdict,
  workflow::thread_fix_commits::{
    decide_check, decide_merge_group_status, decide_reply, has_effective_unpushed, is_clean_followup_rescue,
    starts_with_fix_word, CheckVerdict, MergeGroupStatusVerdict, ReplyInput, ReplyVerdict,
  },
};
use proptest::prelude::*;

#[test]
fn merge_group_status_requires_all_three_jobs_to_succeed() {
  assert_eq!(decide_merge_group_status(b"success", b"success", b"success"), MergeGroupStatusVerdict::Success);
  assert!(decide_merge_group_status(b"success", b"success", b"success").is_success());

  for bad in [b"failure".as_slice(), b"skipped", b"cancelled", b"", b"SUCCESS"] {
    let pr_bad = decide_merge_group_status(bad, b"success", b"success");
    assert_eq!(pr_bad, MergeGroupStatusVerdict::FailPrResolve);
    assert!(!pr_bad.is_success());

    let review_bad = decide_merge_group_status(b"success", bad, b"success");
    assert_eq!(review_bad, MergeGroupStatusVerdict::FailReview);
    assert!(!review_bad.is_success());

    let fix_bad = decide_merge_group_status(b"success", b"success", bad);
    assert_eq!(fix_bad, MergeGroupStatusVerdict::FailFixCommits);
    assert!(!fix_bad.is_success());
  }
}

#[test]
fn reply_skips_unresolved_bot_and_non_fix_replies() {
  let cases = [
    ReplyInput::new(false, false, true, 0, 1, 0, false, SinceVerdict::Enforce),
    ReplyInput::new(true, true, true, 0, 1, 0, false, SinceVerdict::Enforce),
    ReplyInput::new(true, false, false, 0, 1, 0, false, SinceVerdict::Enforce),
  ];
  for input in cases {
    let verdict = decide_reply(input);
    assert_eq!(verdict, ReplyVerdict::Skip);
    assert!(verdict.allows());
  }
}

#[test]
fn reply_rejects_unpushed_commit_even_before_cutoff_and_allows_followup_rescue() {
  for since in [SinceVerdict::Grandfathered, SinceVerdict::Enforce, SinceVerdict::InvalidTimestamp] {
    let existing = decide_reply(ReplyInput::new(true, false, true, 0, 1, 0, false, since));
    assert_eq!(existing, ReplyVerdict::FailUnpushedCommit);
    assert!(!existing.allows());

    let sole_nonexistent = decide_reply(ReplyInput::new(true, false, true, 0, 0, 1, false, since));
    assert_eq!(sole_nonexistent, ReplyVerdict::FailUnpushedCommit);
    assert!(!sole_nonexistent.allows());

    let rescued = decide_reply(ReplyInput::new(true, false, true, 0, 1, 1, true, since));
    assert_eq!(rescued, ReplyVerdict::Pass);
    assert!(rescued.allows());
  }
}

#[test]
fn citation_reduction_allows_nonexistent_literal_with_pushed_sha_but_rejects_existing_unpushed() {
  assert!(!has_effective_unpushed(1, 0, 2));
  assert!(has_effective_unpushed(1, 1, 0));
  assert!(has_effective_unpushed(0, 0, 1));
  assert!(!has_effective_unpushed(0, 0, 0));

  assert_eq!(
    decide_reply(ReplyInput::new(true, false, true, 1, 0, 2, false, SinceVerdict::Enforce)),
    ReplyVerdict::Pass
  );
  assert_eq!(
    decide_reply(ReplyInput::new(true, false, true, 1, 1, 0, false, SinceVerdict::Enforce)),
    ReplyVerdict::FailUnpushedCommit
  );

  assert!(is_clean_followup_rescue(false, 1, 0));
  assert!(!is_clean_followup_rescue(true, 1, 0));
  assert!(!is_clean_followup_rescue(false, 0, 0));
  assert!(!is_clean_followup_rescue(false, 1, 1));
}

#[test]
fn reply_enforces_missing_sha_only_from_cutoff_and_fails_closed_on_invalid_timestamp() {
  assert_eq!(
    decide_reply(ReplyInput::new(true, false, true, 0, 0, 0, false, SinceVerdict::Grandfathered)),
    ReplyVerdict::Pass
  );
  assert_eq!(
    decide_reply(ReplyInput::new(true, false, true, 0, 0, 0, false, SinceVerdict::Enforce)),
    ReplyVerdict::FailMissingSha
  );
  assert_eq!(
    decide_reply(ReplyInput::new(true, false, true, 0, 0, 0, false, SinceVerdict::InvalidTimestamp)),
    ReplyVerdict::FailInvalidTimestamp
  );
  assert_eq!(
    decide_reply(ReplyInput::new(true, false, true, 1, 0, 0, false, SinceVerdict::Enforce)),
    ReplyVerdict::Pass
  );
}

#[test]
fn check_verdict_is_fail_closed_and_maps_exit_codes() {
  assert_eq!(decide_check(false, 0, 0), CheckVerdict::Pass);
  assert!(decide_check(false, 0, 0).passes());
  assert_eq!(decide_check(false, 0, 0).exit_code(), 0);

  assert_eq!(decide_check(true, 0, 0), CheckVerdict::FailApiError);
  assert_eq!(decide_check(true, 1, 1), CheckVerdict::FailApiError);
  assert_eq!(decide_check(true, 0, 0).exit_code(), 2);

  assert_eq!(decide_check(false, 1, 0), CheckVerdict::FailUnreadReplies);
  assert_eq!(decide_check(false, 1, 2), CheckVerdict::FailUnreadReplies);
  assert_eq!(decide_check(false, 1, 0).exit_code(), 1);

  assert_eq!(decide_check(false, 0, 1), CheckVerdict::FailViolations);
  assert_eq!(decide_check(false, 0, 1).exit_code(), 1);
}

#[test]
fn starts_with_fix_word_matches_all_configured_prefixes_and_leading_whitespace() {
  for body in [
    "対応済み：1f667e72d で修正しました。",
    "  \n\t対応しました（1f667e72d）",
    "\u{3000}対処しました: 1f667e72d",
    "修正済み（1f667e72d）",
    "修正しました（1f667e72d）",
    "直しました（1f667e72d）",
  ] {
    assert!(starts_with_fix_word(body.as_bytes()), "expected match for {body:?}");
  }

  for body in
    ["確認しました（直さない）：既存仕様のため。", "これは対応済みではありません。", "", "   ", "fixed in 1f667e72d"]
  {
    assert!(!starts_with_fix_word(body.as_bytes()), "expected no match for {body:?}");
  }
}

proptest! {
  #[test]
  fn starts_with_fix_word_matches_reference_on_arbitrary_bytes(bytes in prop::collection::vec(any::<u8>(), 0..96)) {
    let mut i = 0;
    while i < bytes.len() {
      let b = bytes[i];
      if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
      } else if i + 2 < bytes.len() && b == 0xE3 && bytes[i + 1] == 0x80 && bytes[i + 2] == 0x80 {
        i += 3;
      } else {
        break;
      }
    }
    let rest = &bytes[i..];
    let expected = ["対応済み", "対応しました", "対処しました", "修正済み", "修正しました", "直しました"]
      .iter()
      .any(|word| rest.starts_with(word.as_bytes()));
    prop_assert_eq!(starts_with_fix_word(&bytes), expected);
  }

  #[test]
  fn starts_with_fix_word_accepts_any_leading_ws_and_rejects_truncated_prefixes(
    ws in prop::collection::vec(
      prop_oneof![
        Just(b" ".as_slice()),
        Just(b"\t".as_slice()),
        Just(b"\r".as_slice()),
        Just(b"\n".as_slice()),
        Just("\u{3000}".as_bytes()),
      ],
      0..8
    ),
    word_idx in 0usize..6,
    suffix in prop::collection::vec(any::<u8>(), 0..32),
  ) {
    let words = ["対応済み", "対応しました", "対処しました", "修正済み", "修正しました", "直しました"];
    let word = words[word_idx].as_bytes();
    let mut full = Vec::new();
    for chunk in &ws {
      full.extend_from_slice(chunk);
    }
    full.extend_from_slice(word);
    full.extend_from_slice(&suffix);
    prop_assert!(starts_with_fix_word(&full));

    for cut in 0..word.len() {
      let mut truncated = Vec::new();
      for chunk in &ws {
        truncated.extend_from_slice(chunk);
      }
      truncated.extend_from_slice(&word[..cut]);
      prop_assert!(!starts_with_fix_word(&truncated));
    }
  }
}
