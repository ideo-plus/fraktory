//! The events that `cargo xtask workflow-triggers` sends to Review Thread Resolution, and the outcomes it expects.
//!
//! The table, the definition before the fix, and the condition that skips bot reviews without a body are those of
//! `scripts/test-workflow-triggers.mjs` before #83.

use super::payload::Js;

/// What an event should do: no run, a run whose jobs are skipped, or a run that evaluates the review state.
pub(crate) const NO_RUN: &str = "no run";
pub(crate) const SKIPPED: &str = "skipped";
pub(crate) const EVALUATED: &str = "evaluated";

/// An event: its name and its payload.
pub(crate) struct Event {
  pub(crate) name: &'static str,
  pub(crate) payload: Js,
}

/// The definition before the fix, copied as it was. It subscribed to `issue_comment` and
/// `pull_request_review_comment`, had `ready_for_review` in the types of `pull_request`, and its job had no `if:`.
pub(crate) const BEFORE: &str = r#"name: Review Thread Resolution

# Check unresolved comments は HEAD のコミットに付く commit status なので、PR を開いたときと push したときにも
# 走らせ、新しい HEAD に必ず載せる（載らないと scripts/takt/merge-pr.sh が RETRY を返し続ける）。
# 閉じている間の push には synchronize が届かないので reopened も、draft の扱いは共有の workflow 次第なので
# ready_for_review も足す。
on:
  pull_request:
    branches: [main]
    types: [opened, synchronize, reopened, ready_for_review]
  pull_request_review:
    types: [submitted, edited, dismissed]
  pull_request_review_comment:
    types: [created, edited, deleted]
  issue_comment:
    types: [created, edited, deleted]
  schedule:
    - cron: "17 18 * * *"
  workflow_dispatch:
    inputs:
      pr_number:
        description: PR number to refresh. Leave empty to refresh all open main PRs.
        required: false
        type: string
      wait_for_other_checks:
        description: Refresh the review status (true) or fail the run when comments are unresolved (false).
        required: false
        default: true
        type: boolean

jobs:
  refresh:
    uses: j5ik2o/ci/.github/workflows/review-thread-resolution.yml@v2
    permissions:
      contents: read
      statuses: write
      issues: read
      pull-requests: read
    with:
      pr_number: ${{ github.event_name == 'pull_request' && format('{0}', github.event.pull_request.number) || inputs.pr_number }}
      wait_for_other_checks: ${{ (github.event_name != 'workflow_dispatch' || inputs.wait_for_other_checks) && 'true' || 'false' }}
      base_branch: main
      required_context: Check unresolved comments
      extra_ignored_auto_report_author_patterns: |
        coderabbitai	Review limit reached
        cursor	Bugbot couldn't run - usage limit reached
        chatgpt-codex-connector	Codex Review Summary
      ci_ref: v2
"#;

/// The condition that skips bot reviews without a body (the form of ideo-plus/fraktor-rs#1381). In a repository
/// without a merge queue, it misses a review that posts new comments without a body.
pub(crate) const SKIP_BOT_NO_BODY: &str = "!(github.event.sender.type == 'Bot' && github.event_name == 'pull_request_review' && github.event.action == 'submitted' && !github.event.review.body)";

pub(crate) const SUMMARY: &str = "<!-- This is an auto-generated comment: summarize by coderabbit.ai -->\nWalkthrough";

pub(crate) fn sender(login: &str) -> Js {
  Js::object(&[("login", Js::text(login)), ("type", Js::text(if login.ends_with("[bot]") { "Bot" } else { "User" }))])
}

/// `prEvent`: a `pull_request` event on PR 42.
pub(crate) fn pr_event(action: &str, login: &str, base: &str, changes: Option<Js>) -> Event {
  let mut entries = vec![("action", Js::text(action)), ("sender", sender(login))];
  if let Some(changes) = changes {
    entries.push(("changes", changes));
  }
  entries.push((
    "pull_request",
    Js::object(&[("number", Js::Number(42)), ("base", Js::object(&[("ref", Js::text(base))]))]),
  ));
  Event { name: "pull_request", payload: Js::object(&entries) }
}

/// `review`: a `pull_request_review` event. `body` is `None` for a review without a body (`null`).
pub(crate) fn review(action: &str, login: &str, body: Option<&str>) -> Event {
  Event {
    name: "pull_request_review",
    payload: Js::object(&[
      ("action", Js::text(action)),
      ("sender", sender(login)),
      ("pull_request", Js::object(&[("number", Js::Number(42))])),
      ("review", Js::object(&[("body", body.map_or(Js::Null, Js::text))])),
    ]),
  }
}

/// `reviewComment`: a `pull_request_review_comment` event.
pub(crate) fn review_comment(action: &str, login: &str) -> Event {
  Event {
    name: "pull_request_review_comment",
    payload: Js::object(&[
      ("action", Js::text(action)),
      ("sender", sender(login)),
      ("pull_request", Js::object(&[("number", Js::Number(42))])),
      ("comment", Js::object(&[("user", Js::object(&[("login", Js::text(login))])), ("body", Js::text("x"))])),
    ]),
  }
}

/// `comment`: an `issue_comment` event on the pull request.
pub(crate) fn comment(action: &str, login: &str, body: &str) -> Event {
  Event {
    name: "issue_comment",
    payload: Js::object(&[
      ("action", Js::text(action)),
      ("sender", sender(login)),
      ("issue", Js::object(&[("number", Js::Number(42)), ("pull_request", Js::object(&[("url", Js::text("u"))]))])),
      ("comment", Js::object(&[("user", Js::object(&[("login", Js::text(login))])), ("body", Js::text(body))])),
    ]),
  }
}

pub(crate) fn merge_group(action: &str) -> Event {
  Event {
    name: "merge_group",
    payload: Js::object(&[("action", Js::text(action)), ("sender", sender("github-merge-queue[bot]"))]),
  }
}

pub(crate) fn other(name: &'static str, login: &str) -> Event {
  Event { name, payload: Js::object(&[("sender", sender(login))]) }
}

fn changed(key: &str, from: &str) -> Option<Js> {
  Some(Js::object(&[(key, Js::object(&[("from", Js::text(from))]))]))
}

/// The table of `EVENTS`: a name, the event, and what it should do.
pub(crate) fn table() -> Vec<(&'static str, Event, &'static str)> {
  let base_changes = Some(Js::object(&[(
    "base",
    Js::object(&[
      ("ref", Js::object(&[("from", Js::text("feature"))])),
      ("sha", Js::object(&[("from", Js::text("abc"))])),
    ]),
  )]));
  vec![
    ("人の push", pr_event("synchronize", "j5ik2o", "main", None), EVALUATED),
    ("ボットの push", pr_event("synchronize", "renovate[bot]", "main", None), EVALUATED),
    ("PR を開く", pr_event("opened", "j5ik2o", "main", None), EVALUATED),
    ("PR を再び開く", pr_event("reopened", "j5ik2o", "main", None), EVALUATED),
    ("draft を ready にする", pr_event("ready_for_review", "j5ik2o", "main", None), NO_RUN),
    ("PR の本文の編集", pr_event("edited", "j5ik2o", "main", changed("body", "前の本文")), SKIPPED),
    ("PR のタイトルの編集", pr_event("edited", "j5ik2o", "main", changed("title", "前のタイトル")), SKIPPED),
    ("base を main に付け替える", pr_event("edited", "j5ik2o", "main", base_changes), EVALUATED),
    ("main 以外へ向けた PR への push", pr_event("synchronize", "j5ik2o", "feature", None), NO_RUN),
    (
      "ボットの本文のあるレビュー",
      review("submitted", "coderabbitai[bot]", Some("Actionable comments posted: 2")),
      EVALUATED,
    ),
    ("ボットのスレッドへの返信", review("submitted", "coderabbitai[bot]", None), EVALUATED),
    ("ボットの本文を省いた新しい指摘のレビュー", review("submitted", "coderabbitai[bot]", None), EVALUATED),
    ("ボットの本文が空のレビュー", review("submitted", "coderabbitai[bot]", Some("")), EVALUATED),
    ("ボットのスレッドへの返信のコメント", review_comment("created", "coderabbitai[bot]"), NO_RUN),
    ("人のスレッドへの返信のコメント", review_comment("created", "j5ik2o"), NO_RUN),
    ("ボットのレビューの編集", review("edited", "coderabbitai[bot]", Some("Actionable comments posted: 2")), EVALUATED),
    ("ボットの本文の無いレビューの却下", review("dismissed", "coderabbitai[bot]", None), EVALUATED),
    ("人のスレッドへの返信", review("submitted", "j5ik2o", None), EVALUATED),
    ("人のレビューでの対応済み", review("submitted", "j5ik2o", Some("対応済み：直した")), EVALUATED),
    ("人のトップレベルの対応済み", comment("created", "j5ik2o", "対応済み：直した"), NO_RUN),
    ("CodeRabbit の要約の編集", comment("edited", "coderabbitai[bot]", SUMMARY), NO_RUN),
    ("Codex のトップレベルのコメント", comment("created", "chatgpt-codex-connector[bot]", "Codex Review"), NO_RUN),
    ("マージキューの検査", merge_group("checks_requested"), EVALUATED),
    ("毎日の再評価", other("schedule", "j5ik2o"), EVALUATED),
    ("手で流す評価", other("workflow_dispatch", "j5ik2o"), EVALUATED),
  ]
}
