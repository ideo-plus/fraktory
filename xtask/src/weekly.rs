//! The commands of the `run:` steps of `verification-weekly.yml`. `fraktory-tool-decision` (`workflow::weekly`) makes
//! the decisions; these functions read GitHub, the clock, and the output of the Veil check, and render.
//!
//! - `weekly-changes <event> <workflow ref> <commit>`: whether the run goes on; writes `run=true` or `run=false`
//!   (job `changes`).
//! - `veil-check <spec> <invariant>`: runs the Veil check, and writes its summary (job `veil`).
//! - `weekly-issue`: opens the issue of a failed scheduled run (job `report`).

use std::{
  env,
  io::{self, Read, Write},
  os::unix::process::ExitStatusExt,
  path::PathBuf,
  process::{Command, ExitCode, Stdio},
  time::{SystemTime, UNIX_EPOCH},
};

use fraktory_tool_decision::workflow::weekly::{
  checker_ms, decide, explore_ms, explored_states, failed, starts_checker, Durations, Step,
};
use quint_lean::Json;

use crate::{
  ci::{exit, output, step_summary},
  lean_lock,
  quint_verify::{find_on_path, is_executable},
};

const CHANGES_USAGE: &str = "使い方: cargo xtask weekly-changes <イベント名> <workflow の ref> <コミット>";
const VEIL_USAGE: &str = "使い方: cargo xtask veil-check <Quint の仕様> <不変条件>";
const ISSUE_USAGE: &str = "使い方: cargo xtask weekly-issue（NEEDS_JSON、RUN_URL、GITHUB_REPOSITORY を読む）";

/// The command that `veil-check` runs under `mise exec`.
/// Prepends the resolved `ELAN_BIN_DIR` so elan's `lake` (Lean v4.35.0 for Veil) is selected instead of mise's v4.36.0.
const VEIL_SCRIPT: &str = r#"
export PATH="$ELAN_BIN_DIR:$PATH"
printf "Selected lake: %s (%s)\n" "$(which lake)" "$(lake --version)"
exec quint verify "$1" --backend veil --invariants "$2" --verbosity 4
"#;

/// `weekly-changes`.
pub(crate) fn run_changes(args: &[String]) -> ExitCode {
  let [event, workflow_ref, current] = args else {
    eprintln!("{CHANGES_USAGE}");
    return ExitCode::from(2);
  };
  exit(changes(event, workflow_ref, current))
}

fn changes(event: &str, workflow_ref: &str, current: &str) -> Result<bool, String> {
  let mut previous: Option<String> = None;
  let reason = loop {
    match decide(event.as_bytes(), current.as_bytes(), previous.as_deref().map(str::as_bytes)) {
      | Step::Finish(reason) => break reason,
      | Step::ObservePrevious => {
        if previous.is_some() {
          return Err("前回の schedule の run を2回求められた".to_owned());
        }
        previous = Some(previous_head(workflow_ref)?);
      },
    }
  };
  if let Some(previous) = &previous {
    let shown = if previous.is_empty() { "<none>" } else { previous.as_str() };
    println!("Previous scheduled run: {shown}\nCurrent main: {current}");
  }
  output("run", if reason.runs() { "true" } else { "false" })?;
  Ok(true)
}

/// The file name of the workflow, as `basename "${WORKFLOW_REF%@*}"` made it.
fn workflow_file(workflow_ref: &str) -> &str {
  let path = workflow_ref.rfind('@').map_or(workflow_ref, |at| &workflow_ref[..at]);
  let trimmed = path.trim_end_matches('/');
  if trimmed.is_empty() {
    return if path.is_empty() { "" } else { "/" };
  }
  trimmed.rsplit('/').next().unwrap_or(trimmed)
}

/// The head commit of the latest completed scheduled run of the workflow, or the empty string when there is none.
fn previous_head(workflow_ref: &str) -> Result<String, String> {
  let repository = env::var("GITHUB_REPOSITORY").map_err(|_| "GITHUB_REPOSITORY が無い".to_owned())?;
  let file = workflow_file(workflow_ref);
  let endpoint = format!("repos/{repository}/actions/workflows/{file}/runs?event=schedule&status=completed&per_page=1");
  let read = Command::new("gh")
    .args(["api", &endpoint, "--jq", ".workflow_runs[0].head_sha // \"\""])
    .stderr(Stdio::inherit())
    .output()
    .map_err(|error| format!("gh: {error}"))?;
  if !read.status.success() {
    return Err(format!("gh api {endpoint} が失敗した"));
  }
  let text = String::from_utf8(read.stdout).map_err(|_| "gh api の出力が UTF-8 でない".to_owned())?;
  Ok(text.trim_end_matches('\n').to_owned())
}

/// `veil-check`.
pub(crate) fn run_veil(args: &[String]) -> ExitCode {
  let [spec, invariant] = args else {
    eprintln!("{VEIL_USAGE}");
    return ExitCode::from(2);
  };
  let _lean_lock = match lean_lock::acquire() {
    | Ok(lock) => lock,
    | Err(code) => return code,
  };
  let Some(elan_bin_dir) = resolve_elan_bin_dir() else {
    eprintln!(
      "Fail Closed: elan が見つかりません（PATH または $HOME/.elan/bin）。Veil 用の Lean v4.35.0 を選択できないため中止します。"
    );
    return ExitCode::from(2);
  };
  match veil(spec, invariant, &elan_bin_dir) {
    | Ok(status) => ExitCode::from(status),
    | Err(message) => {
      eprintln!("{message}");
      ExitCode::FAILURE
    },
  }
}

/// Resolves the directory containing the `elan` executable (`$HOME/.elan/bin` first, then `PATH`).
pub(crate) fn resolve_elan_bin_dir() -> Option<PathBuf> {
  if let Some(home) = env::var_os("HOME") {
    let dir = PathBuf::from(home).join(".elan/bin");
    if is_executable(&dir.join("elan")) {
      return Some(dir);
    }
  }
  if let Some(elan) = find_on_path("elan") {
    if let Some(parent) = elan.parent() {
      return Some(parent.to_path_buf());
    }
  }
  None
}

fn now() -> Result<i64, String> {
  let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|error| format!("時計: {error}"))?.as_secs();
  i64::try_from(seconds).map_err(|_| "時計の秒が i64 に収まらない".to_owned())
}

/// What the check printed: the log, and the second at which it said the model checker started.
struct Run {
  log: Vec<u8>,
  checker_start: Option<i64>,
  status: u8,
}

fn veil(spec: &str, invariant: &str, elan_bin_dir: &std::path::Path) -> Result<u8, String> {
  let start = now()?;
  let run = run_check(spec, invariant, elan_bin_dir)?;
  let end = now()?;
  let durations = Durations::of(start, run.checker_start, end);
  let text = |range: Option<(usize, usize)>| {
    range
      .map_or_else(|| "unknown".to_owned(), |(start, end)| String::from_utf8_lossy(&run.log[start..end]).into_owned())
  };
  let seconds = |value: Option<i64>| value.map_or_else(|| "n/a".to_owned(), |value| value.to_string());
  let variable = |name: &str| env::var(name).unwrap_or_default();
  let cache_hit = env::var("CACHE_HIT").ok().filter(|value| !value.is_empty()).unwrap_or_else(|| "false".to_owned());
  let summary = format!(
    "## Veil 全状態の検査\n\n\
     - **対象**: Quint の仕様 `{spec}`（参照先の `models/attractor/types.qnt` を含む、コミット `{sha}`）、不変条件 \
     `{invariant}`\n\
     - **道具**: Quint `{quint}`、Veil（Lean `v4.35.0`・mathlib なし）、キャッシュヒット: `{cache_hit}`\n\
     - **結果**: 終了コード `{status}`、到達状態数 `{explored}`\n\
     - **所要時間**:\n  \
     - 合計（壁時計）: {total}s\n  \
     - Veil ワークスペース構築（開始〜チェッカー起動前）: {build}s\n  \
     - チェッカー構築と探索（チェッカー起動〜終了）: {check}s（Veil 報告: {checker}ms、探索本体: {explore}ms）\n\
     - **信頼の前提**: Quint のパーサと型検査、Veil の取り込み（`Embed.lean`・`Builtins.lean`）、Veil のモデル検査器の実装\
     （`#model_check compiled`）、Lean のコンパイラと実行時を信頼した上で成り立つ。これは仕様に書いた標本の定数と到達する状態の範囲を\
     残らずたどった検査であって、Lean のカーネルが検査した証明ではない。Rust 実装が仕様どおりに動くことは MBT（`quint-connect`）と \
     Aeneas＋Lean で別途検証する。",
    sha = variable("GITHUB_SHA"),
    quint = variable("QUINT_VERSION"),
    status = run.status,
    explored = text(explored_states(&run.log)),
    total = seconds(durations.total),
    build = seconds(durations.build),
    check = seconds(durations.check),
    checker = text(checker_ms(&run.log)),
    explore = text(explore_ms(&run.log)),
  );
  println!("\n{summary}");
  step_summary(&format!("{summary}\n"))?;
  Ok(run.status)
}

/// Runs the check with its standard error joined to its standard output, echoes each line, and keeps it in the log.
/// As the former `while IFS= read -r line` did, a last line without a newline is neither echoed nor kept, and NUL
/// bytes are dropped.
fn run_check(spec: &str, invariant: &str, elan_bin_dir: &std::path::Path) -> Result<Run, String> {
  let elan_dir_str = elan_bin_dir.to_string_lossy();
  let path = format!("{elan_dir_str}:{}", env::var("PATH").unwrap_or_default());
  let (mut reader, writer) = io::pipe().map_err(|error| format!("pipe: {error}"))?;
  let error_writer = writer.try_clone().map_err(|error| format!("pipe: {error}"))?;
  let child = Command::new("mise")
    .args(["exec", "--", "bash", "-c", VEIL_SCRIPT, "_", spec, invariant])
    .env("PATH", path)
    .env("ELAN_BIN_DIR", elan_bin_dir)
    .env_remove("CI")
    .stdout(writer)
    .stderr(error_writer)
    .spawn();
  let mut child = match child {
    | Ok(child) => child,
    | Err(error) => {
      eprintln!("Fail Closed: mise を起動できない: {error}");
      return Ok(Run { log: Vec::new(), checker_start: None, status: 2 });
    },
  };
  let mut log = Vec::new();
  let mut checker_start = None;
  let mut pending = Vec::new();
  let mut buffer = [0u8; 8192];
  let stdout = io::stdout();
  loop {
    let read = reader.read(&mut buffer).map_err(|error| format!("検査の出力を読めない: {error}"))?;
    if read == 0 {
      break;
    }
    pending.extend_from_slice(&buffer[..read]);
    while let Some(newline) = pending.iter().position(|byte| *byte == b'\n') {
      let line: Vec<u8> = pending.drain(..=newline).filter(|byte| *byte != 0 && *byte != b'\n').collect();
      let mut out = stdout.lock();
      out.write_all(&line).and_then(|()| out.write_all(b"\n")).and_then(|()| out.flush()).map_err(|e| e.to_string())?;
      log.extend_from_slice(&line);
      log.push(b'\n');
      if checker_start.is_none() && starts_checker(&line) {
        checker_start = Some(now()?);
      }
    }
  }
  let status = child.wait().map_err(|error| format!("検査を待てない: {error}"))?;
  let status = match (status.code(), status.signal()) {
    | (Some(code), _) => u8::try_from(code & 0xff).unwrap_or(1),
    | (None, Some(signal)) => u8::try_from((128 + signal) & 0xff).unwrap_or(1),
    | (None, None) => 1,
  };
  Ok(Run { log, checker_start, status })
}

/// `weekly-issue`.
pub(crate) fn run_issue(args: &[String]) -> ExitCode {
  if !args.is_empty() {
    eprintln!("{ISSUE_USAGE}");
    return ExitCode::from(2);
  }
  exit(issue())
}

/// The jobs that failed or timed out, as `- <job>: <result>` lines in the order of `needs`.
fn failed_jobs(needs: &str) -> Result<String, String> {
  let json = Json::read("NEEDS_JSON", needs).map_err(|error| error.to_string())?;
  let members = json.as_object().ok_or_else(|| "NEEDS_JSON が object でない".to_owned())?;
  let mut lines = Vec::new();
  for (job, value) in members {
    let result = match value {
      | Json::Object(fields) => fields.iter().rev().find(|(name, _)| name == "result").map(|(_, value)| value),
      | Json::Null => None,
      | _ => return Err(format!("NEEDS_JSON の {job} が object でも null でもない")),
    };
    if let Some(Json::String(result)) = result {
      if failed(result.as_bytes()) {
        lines.push(format!("- {job}: {result}"));
      }
    }
  }
  Ok(lines.join("\n"))
}

/// The UTC date of the epoch seconds, as `date -u +%Y-%m-%d` prints it.
fn utc_date(seconds: i64) -> String {
  // Howard Hinnant の days_from_civil の逆。
  let days = seconds.div_euclid(86_400);
  let shifted = days + 719_468;
  let era = shifted.div_euclid(146_097);
  let day_of_era = shifted.rem_euclid(146_097);
  let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
  let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
  let month_index = (5 * day_of_year + 2) / 153;
  let day = day_of_year - (153 * month_index + 2) / 5 + 1;
  let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
  let year = year_of_era + era * 400 + i64::from(month <= 2);
  format!("{year:04}-{month:02}-{day:02}")
}

fn issue() -> Result<bool, String> {
  let needs = env::var("NEEDS_JSON").map_err(|_| "NEEDS_JSON が無い".to_owned())?;
  let run_url = env::var("RUN_URL").unwrap_or_default();
  let repository = env::var("GITHUB_REPOSITORY").map_err(|_| "GITHUB_REPOSITORY が無い".to_owned())?;
  let jobs = failed_jobs(&needs)?;
  let title = format!("週1回の検証が失敗または時間切れになりました（{}）", utc_date(now()?));
  let body = format!(
    "Verification Weekly で次のジョブが失敗または時間切れになりました。\n\n{jobs}\n\nログを確認してください: {}",
    run_url.trim_end_matches('\n')
  );
  let status = Command::new("gh")
    .args(["issue", "create", "--repo", &repository, "--title", &title, "--body", &body])
    .status()
    .map_err(|error| format!("gh: {error}"))?;
  Ok(status.success())
}

#[cfg(test)]
mod tests {
  use super::{utc_date, workflow_file};

  #[test]
  fn the_date_is_the_utc_calendar_date() {
    for (seconds, date) in [
      (0, "1970-01-01"),
      (-1, "1969-12-31"),
      (951_782_400, "2000-02-29"),
      (1_709_164_800, "2024-02-29"),
      (1_798_675_199, "2026-12-30"),
      (1_798_675_200, "2026-12-31"),
      (4_102_444_800, "2100-01-01"),
      (253_402_300_799, "9999-12-31"),
    ] {
      assert_eq!(utc_date(seconds), date, "{seconds}");
    }
  }

  #[test]
  fn the_workflow_file_is_the_basename_before_the_last_at() {
    assert_eq!(
      workflow_file("o/r/.github/workflows/verification-weekly.yml@refs/heads/main"),
      "verification-weekly.yml"
    );
    assert_eq!(workflow_file("o/r/.github/workflows/a@b.yml@refs/heads/x@y"), "x");
    assert_eq!(workflow_file("weekly.yml"), "weekly.yml");
    assert_eq!(workflow_file("a/b/"), "b");
    assert_eq!(workflow_file("///"), "/");
    assert_eq!(workflow_file(""), "");
  }
}
