//! `cargo xtask merge-group-sweep`: cancels unfinished `merge_group` workflow runs whose `gh-readonly-queue/` branch
//! has already been deleted by regrouping or completion (`.github/workflows/merge-group-sweep.yml`).
//!
//! All cancellation decisions live in `fraktory_tool_decision::workflow::sweep::decide`. This module is the thin I/O
//! shell: it queries GitHub via `gh api`, re-checks each candidate's branch immediately before cancellation, and
//! reports cancelled runs to stdout and `$GITHUB_STEP_SUMMARY`. Because this workflow is non-required, any GitHub API
//! or parsing failure cancels nothing, logs the reason, and exits 0.

use std::{
  collections::{BTreeMap, BTreeSet},
  env,
  process::ExitCode,
};

use fraktory_tool_decision::workflow::sweep::{self, BranchStatus, RunMeta};
use quint_lean::Json;

use crate::{ci::step_summary, command};

const USAGE: &str = "使い方: cargo xtask merge-group-sweep（GITHUB_REPOSITORY、GITHUB_RUN_ID を読む）";
const QUEUE_PREFIX: &str = "gh-readonly-queue/";
const REFS_HEADS_PREFIX: &str = "refs/heads/";
const UNFINISHED_STATUSES: &[&str] = &["queued", "in_progress", "waiting", "pending", "requested"];

/// Metadata of a workflow run parsed from GitHub Actions REST API JSON.
#[derive(Debug, Clone)]
struct RunRecord {
  id: u64,
  name: String,
  event: String,
  status: String,
  head_branch: String,
  head_sha: String,
  created_at: u64,
}

/// Runs `cargo xtask merge-group-sweep`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  if !args.is_empty() {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  }
  let lines = match read_env() {
    | Ok(config) => sweep(&config),
    | Err(reason) => vec![format!("環境変数を読めなかったので、何も止めない（{reason}）。")],
  };
  let mut text = String::from("## 消えた merge group の run の取り消し（#117）\n\n");
  for line in &lines {
    text.push_str(line);
    text.push('\n');
  }
  print!("{text}");
  if env::var_os("GITHUB_STEP_SUMMARY").is_some() {
    if let Err(error) = step_summary(&text) {
      eprintln!("{error}");
    }
  }
  ExitCode::SUCCESS
}

struct SweepConfig {
  repo: String,
  own_run_id: u64,
  default_branch: String,
  event_head_branch: Option<String>,
}

fn read_env() -> Result<SweepConfig, String> {
  let repo = env::var("GITHUB_REPOSITORY").map_err(|_| "GITHUB_REPOSITORY が無い".to_owned())?;
  if repo.is_empty() {
    return Err("GITHUB_REPOSITORY が空".to_owned());
  }
  let own_run_id_raw = env::var("GITHUB_RUN_ID").map_err(|_| "GITHUB_RUN_ID が無い".to_owned())?;
  let own_run_id =
    own_run_id_raw.parse::<u64>().map_err(|_| format!("GITHUB_RUN_ID が数値でない: {own_run_id_raw}"))?;
  let default_branch =
    env::var("DEFAULT_BRANCH").ok().filter(|value| !value.is_empty()).unwrap_or_else(|| "main".to_owned());
  let event_head_branch = env::var("MERGE_GROUP_HEAD_REF")
    .ok()
    .filter(|value| !value.is_empty())
    .map(|value| value.strip_prefix(REFS_HEADS_PREFIX).unwrap_or(&value).to_owned());
  Ok(SweepConfig { repo, own_run_id, default_branch, event_head_branch })
}

fn sweep(config: &SweepConfig) -> Vec<String> {
  let own = match fetch_run(&config.repo, config.own_run_id) {
    | Ok(run) => run,
    | Err(reason) => return vec![format!("GitHub を読めなかったので、何も止めない（{reason}）。")],
  };
  let live_branches = match fetch_queue_branches(&config.repo) {
    | Ok(branches) => branches,
    | Err(reason) => return vec![format!("GitHub を読めなかったので、何も止めない（{reason}）。")],
  };
  let runs = match fetch_unfinished_merge_group_runs(&config.repo) {
    | Ok(runs) => runs,
    | Err(reason) => return vec![format!("GitHub を読めなかったので、何も止めない（{reason}）。")],
  };

  let own_branch_live = !own.head_branch.is_empty() && live_branches.contains(&own.head_branch);
  if !own_branch_live {
    return vec![format!(
      "ref の一覧（{} 本）にこの run の `{}` が無いので、何も止めない。",
      live_branches.len(),
      own.head_branch
    )];
  }

  let mut lines = vec!["| run | workflow | head_branch | 判定 | 結果 |".to_owned(), "|---|---|---|---|---|".to_owned()];

  for run in runs.values() {
    if config.event_head_branch.as_deref().is_some_and(|protected| protected == run.head_branch) {
      continue;
    }

    let initial_status = if live_branches.contains(&run.head_branch) { BranchStatus::Live } else { BranchStatus::Gone };
    let initial_meta = RunMeta {
      run_id: run.id,
      own_run_id: own.id,
      created_at: run.created_at,
      own_created_at: own.created_at,
      own_branch_live,
      branch_status: initial_status,
    };
    if !sweep::decide(
      initial_meta,
      run.event.as_bytes(),
      run.status.as_bytes(),
      run.head_branch.as_bytes(),
      own.head_branch.as_bytes(),
    )
    .cancels()
    {
      continue;
    }

    let recheck_status = recheck_branch(&config.repo, &run.head_branch);
    let final_meta = RunMeta { branch_status: recheck_status, ..initial_meta };
    if !sweep::decide(
      final_meta,
      run.event.as_bytes(),
      run.status.as_bytes(),
      run.head_branch.as_bytes(),
      own.head_branch.as_bytes(),
    )
    .cancels()
    {
      let reason = match recheck_status {
        | BranchStatus::Live => "ref を取り直すとあった",
        | BranchStatus::Unknown => "ref を取り直せなかった",
        | BranchStatus::Gone => "判定条件を満たさない",
      };
      lines.push(format!("| {} | {} | `{}` | {reason} | 止めない |", run.id, run.name, run.head_branch));
      continue;
    }

    let reason = match is_merged(&config.repo, &run.head_sha, &config.default_branch) {
      | Ok(true) => "マージ済みのグループ",
      | Ok(false) => "消えたグループ",
      | Err(_) => "ref が無い（マージ済みかは読めなかった）",
    };
    let result = match cancel_run(&config.repo, run.id) {
      | Ok(()) => "止めた".to_owned(),
      | Err(error) => {
        let brief: String = error.trim().chars().take(80).collect();
        format!("止められなかった（{brief}）")
      },
    };
    lines.push(format!("| {} | {} | `{}` | {reason} | {result} |", run.id, run.name, run.head_branch));
  }

  if lines.len() == 2 {
    return vec![format!(
      "止める run は無い（ref {} 本、まだ終わっていない merge_group の run {} 本）。",
      live_branches.len(),
      runs.len()
    )];
  }
  lines
}

fn gh_api_json(repo: &str, path: &str, extra_args: &[&str]) -> Result<Json, String> {
  let endpoint = format!("repos/{repo}/{path}");
  let mut args = vec!["api", endpoint.as_str()];
  args.extend_from_slice(extra_args);
  let output = command::separate("gh", &args);
  if !output.success {
    return Err(format!("gh api {endpoint}: {}", first_nonempty(&output.error, &output.text)));
  }
  Json::read(&endpoint, &output.text).map_err(|error| format!("{endpoint}: {error}"))
}

fn fetch_run(repo: &str, run_id: u64) -> Result<RunRecord, String> {
  let json = gh_api_json(repo, &format!("actions/runs/{run_id}"), &[])?;
  parse_run(&json)
}

fn fetch_queue_branches(repo: &str) -> Result<BTreeSet<String>, String> {
  let json = gh_api_json(repo, &format!("git/matching-refs/heads/{QUEUE_PREFIX}"), &["--paginate", "--slurp"])?;
  let Json::Array(pages) = json else {
    return Err("git/matching-refs の応答が配列でない".to_owned());
  };
  let mut branches = BTreeSet::new();
  for page in pages {
    let Json::Array(refs) = page else {
      return Err("git/matching-refs のページが配列でない".to_owned());
    };
    for item in refs {
      let ref_name =
        item.get("ref").and_then(Json::as_str).ok_or_else(|| "ref 項目に文字列の ref が無い".to_owned())?;
      let branch = ref_name.strip_prefix(REFS_HEADS_PREFIX).unwrap_or(ref_name);
      branches.insert(branch.to_owned());
    }
  }
  Ok(branches)
}

fn fetch_unfinished_merge_group_runs(repo: &str) -> Result<BTreeMap<u64, RunRecord>, String> {
  let mut runs = BTreeMap::new();
  for status in UNFINISHED_STATUSES {
    let path = format!("actions/runs?event=merge_group&status={status}&per_page=100");
    let json = gh_api_json(repo, &path, &["--paginate", "--slurp"])?;
    let Json::Array(pages) = json else {
      return Err(format!("{path} の応答が配列でない"));
    };
    for page in pages {
      let Some(Json::Array(workflow_runs)) = page.get("workflow_runs") else {
        return Err(format!("{path} のページに workflow_runs 配列が無い"));
      };
      for raw in workflow_runs {
        let record = parse_run(raw)?;
        runs.insert(record.id, record);
      }
    }
  }
  Ok(runs)
}

fn recheck_branch(repo: &str, branch: &str) -> BranchStatus {
  let endpoint = format!("repos/{repo}/git/ref/heads/{branch}");
  let output = command::separate("gh", &["api", &endpoint]);
  if output.success {
    return BranchStatus::Live;
  }
  if is_http_404(&output.error) {
    return BranchStatus::Gone;
  }
  BranchStatus::Unknown
}

fn is_http_404(stderr: &str) -> bool {
  stderr.contains("HTTP 404") || stderr.contains("404 Not Found")
}

fn is_merged(repo: &str, sha: &str, default_branch: &str) -> Result<bool, String> {
  if sha.is_empty() {
    return Err("head_sha が空".to_owned());
  }
  let json = gh_api_json(repo, &format!("compare/{sha}...{default_branch}"), &[])?;
  let status = json.get("status").and_then(Json::as_str).ok_or_else(|| "compare 応答に status が無い".to_owned())?;
  Ok(status == "ahead" || status == "identical")
}

fn cancel_run(repo: &str, run_id: u64) -> Result<(), String> {
  let endpoint = format!("repos/{repo}/actions/runs/{run_id}/cancel");
  let output = command::separate("gh", &["api", &endpoint, "-X", "POST"]);
  if output.success {
    Ok(())
  } else {
    Err(first_nonempty(&output.error, &output.text).to_owned())
  }
}

fn parse_run(raw: &Json) -> Result<RunRecord, String> {
  let id = parse_u64(raw.get("id")).ok_or_else(|| "run.id が数値でない".to_owned())?;
  let name = raw.get("name").and_then(Json::as_str).unwrap_or("").to_owned();
  let event = raw.get("event").and_then(Json::as_str).ok_or_else(|| format!("run {id} に event が無い"))?.to_owned();
  let status = raw.get("status").and_then(Json::as_str).ok_or_else(|| format!("run {id} に status が無い"))?.to_owned();
  let head_branch = raw.get("head_branch").and_then(Json::as_str).unwrap_or("").to_owned();
  let head_sha = raw.get("head_sha").and_then(Json::as_str).unwrap_or("").to_owned();
  let created_at_raw =
    raw.get("created_at").and_then(Json::as_str).ok_or_else(|| format!("run {id} に created_at が無い"))?;
  let created_at = parse_iso8601_utc(created_at_raw)
    .ok_or_else(|| format!("run {id} の created_at を解釈できない: {created_at_raw}"))?;
  Ok(RunRecord { id, name, event, status, head_branch, head_sha, created_at })
}

fn parse_u64(value: Option<&Json>) -> Option<u64> {
  match value {
    | Some(Json::Number(text)) => text.parse::<u64>().ok(),
    | _ => None,
  }
}

/// Parses an ISO-8601 UTC timestamp (`YYYY-MM-DDTHH:MM:SSZ` or `YYYY-MM-DDTHH:MM:SS.sssZ`) into seconds since Unix
/// epoch.
fn parse_iso8601_utc(text: &str) -> Option<u64> {
  let trimmed = text.strip_suffix('Z')?;
  let base = trimmed.split('.').next()?;
  let bytes = base.as_bytes();
  if bytes.len() != 19
    || bytes[4] != b'-'
    || bytes[7] != b'-'
    || bytes[10] != b'T'
    || bytes[13] != b':'
    || bytes[16] != b':'
  {
    return None;
  }
  let year: i64 = base[0..4].parse().ok()?;
  let month: u32 = base[5..7].parse().ok()?;
  let day: u32 = base[8..10].parse().ok()?;
  let hour: u64 = base[11..13].parse().ok()?;
  let minute: u64 = base[14..16].parse().ok()?;
  let second: u64 = base[17..19].parse().ok()?;
  if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 60 {
    return None;
  }
  let days = days_from_civil(year, month, day)?;
  let secs = u64::try_from(days).ok()?.checked_mul(86_400)?;
  secs.checked_add(hour * 3_600 + minute * 60 + second)
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(year: i64, month: u32, day: u32) -> Option<i64> {
  let y = if month <= 2 { year - 1 } else { year };
  let era = y.div_euclid(400);
  let yoe = u64::try_from(y - era * 400).ok()?;
  let m = u64::from(month);
  let d = u64::from(day);
  let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
  let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
  let doe_i64 = i64::try_from(doe).ok()?;
  Some(era * 146_097 + doe_i64 - 719_468)
}

fn first_nonempty<'a>(primary: &'a str, fallback: &'a str) -> &'a str {
  let p = primary.trim();
  if !p.is_empty() {
    p
  } else {
    fallback.trim()
  }
}
