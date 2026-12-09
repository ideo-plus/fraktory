//! Checks `models/tooling/thread_fix_commits.qnt` against `fraktory_tool_decision::workflow::thread_fix_commits`.

use fraktory_tool_decision::{
  local_gate::evidence::SinceVerdict,
  workflow::thread_fix_commits::{
    decide_check, decide_merge_group_status, decide_reply, starts_with_fix_word, CheckVerdict, MergeGroupStatusVerdict,
    ReplyInput, ReplyVerdict,
  },
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct ThreadFixCommitsState {
  status_verdict: String,
  status_is_success: bool,
  reply_verdict: String,
  reply_allows: bool,
  check_verdict: String,
  check_passes: bool,
  check_exit_code: i64,
  fix_word_matches: bool,
}

#[derive(Default)]
struct ThreadFixCommitsDriver {
  status_verdict: String,
  status_is_success: bool,
  reply_verdict: String,
  reply_allows: bool,
  check_verdict: String,
  check_passes: bool,
  check_exit_code: i64,
  fix_word_matches: bool,
}

impl State<ThreadFixCommitsDriver> for ThreadFixCommitsState {
  fn from_driver(driver: &ThreadFixCommitsDriver) -> Result<Self> {
    Ok(Self {
      status_verdict: driver.status_verdict.clone(),
      status_is_success: driver.status_is_success,
      reply_verdict: driver.reply_verdict.clone(),
      reply_allows: driver.reply_allows,
      check_verdict: driver.check_verdict.clone(),
      check_passes: driver.check_passes,
      check_exit_code: driver.check_exit_code,
      fix_word_matches: driver.fix_word_matches,
    })
  }
}

const fn status_verdict_name(verdict: MergeGroupStatusVerdict) -> &'static str {
  match verdict {
    | MergeGroupStatusVerdict::Success => "Success",
    | MergeGroupStatusVerdict::FailPrResolve => "FailPrResolve",
    | MergeGroupStatusVerdict::FailReview => "FailReview",
    | MergeGroupStatusVerdict::FailFixCommits => "FailFixCommits",
  }
}

fn since_verdict_of(name: &str) -> Result<SinceVerdict> {
  Ok(match name {
    | "Grandfathered" => SinceVerdict::Grandfathered,
    | "Enforce" => SinceVerdict::Enforce,
    | "InvalidTimestamp" => SinceVerdict::InvalidTimestamp,
    | other => return Err(anyhow::anyhow!("unknown since verdict {other:?}")),
  })
}

const fn reply_verdict_name(verdict: ReplyVerdict) -> &'static str {
  match verdict {
    | ReplyVerdict::Skip => "Skip",
    | ReplyVerdict::Pass => "Pass",
    | ReplyVerdict::FailUnpushedCommit => "FailUnpushedCommit",
    | ReplyVerdict::FailMissingSha => "FailMissingSha",
    | ReplyVerdict::FailInvalidTimestamp => "FailInvalidTimestamp",
  }
}

const fn check_verdict_name(verdict: CheckVerdict) -> &'static str {
  match verdict {
    | CheckVerdict::Pass => "Pass",
    | CheckVerdict::FailUnreadReplies => "FailUnreadReplies",
    | CheckVerdict::FailViolations => "FailViolations",
    | CheckVerdict::FailApiError => "FailApiError",
  }
}

fn fix_word_sample_bytes(sample: &str) -> Result<&'static [u8]> {
  Ok(match sample {
    | "taiou_zumi" => "対応済み：1f667e72d".as_bytes(),
    | "taiou_shimashita" => "対応しました（1f667e72d）".as_bytes(),
    | "taisho_shimashita" => "対処しました: 1f667e72d".as_bytes(),
    | "shusei_zumi" => "修正済み（1f667e72d）".as_bytes(),
    | "shusei_shimashita" => "修正しました（1f667e72d）".as_bytes(),
    | "naoshimashita" => "直しました（1f667e72d）".as_bytes(),
    | "ws_then_taiou_zumi" => "  \t\u{3000}対応済み（1f667e72d）".as_bytes(),
    | "explain_kakunin" => "確認しました（直さない）：理由".as_bytes(),
    | "mid_sentence_fix_word" => "これは対応済みではありません".as_bytes(),
    | "empty" => b"",
    | other => return Err(anyhow::anyhow!("unknown fix word sample {other:?}")),
  })
}

impl Driver for ThreadFixCommitsDriver {
  type State = ThreadFixCommitsState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => *self = Self::default(),
      checkMergeGroupStatus(pr_result: String, review_result: String, fix_commits_result: String) => {
        let verdict = decide_merge_group_status(
          pr_result.as_bytes(),
          review_result.as_bytes(),
          fix_commits_result.as_bytes(),
        );
        self.status_verdict = status_verdict_name(verdict).to_owned();
        self.status_is_success = verdict.is_success();
      },
      checkReply(
        is_resolved: bool,
        is_bot: bool,
        claims_fix: bool,
        cited_count: i64,
        unpushed_count: i64,
        since_verdict: String
      ) => {
        let input = ReplyInput::new(
          is_resolved,
          is_bot,
          claims_fix,
          u64::try_from(cited_count)?,
          u64::try_from(unpushed_count)?,
          since_verdict_of(&since_verdict)?,
        );
        let verdict = decide_reply(input);
        self.reply_verdict = reply_verdict_name(verdict).to_owned();
        self.reply_allows = verdict.allows();
      },
      checkOverall(api_failed: bool, unread_threads: i64, violation_count: i64) => {
        let unread = u64::try_from(unread_threads).map_err(|error| {
          anyhow::anyhow!("driver parse failed: action=checkOverall unread_threads={unread_threads}: {error}")
        })?;
        let violations = u64::try_from(violation_count).map_err(|error| {
          anyhow::anyhow!("driver parse failed: action=checkOverall violation_count={violation_count}: {error}")
        })?;
        let verdict = decide_check(api_failed, unread, violations);
        self.check_verdict = check_verdict_name(verdict).to_owned();
        self.check_passes = verdict.passes();
        self.check_exit_code = i64::from(verdict.exit_code());
      },
      checkFixWord(sample: String) => {
        self.fix_word_matches = starts_with_fix_word(fix_word_sample_bytes(&sample)?);
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/thread_fix_commits.qnt", max_samples = 32, max_steps = 32, seed = "42")]
fn thread_fix_commits_matches_model() -> impl Driver {
  ThreadFixCommitsDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/tooling/thread_fix_commits.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn thread_fix_commits_matches_model_with_random_seed() -> impl Driver {
  ThreadFixCommitsDriver::default()
}
