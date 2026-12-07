//! Checks the rules of the reference model `models/tooling/security_weekly.qnt` against the decisions of
//! `security.yml` and `verification-weekly.yml`.
//!
//! - Which findings of a Trivy report count, and how many there are of each rule ID: `trivy::decide`,
//!   `trivy::occurrences`, `trivy::Finding`
//! - Whether a scheduled run goes on: `weekly::decide`
//! - What the summary of the Veil check reads from its log, and how it splits the time: `weekly::checker_ms`,
//!   `weekly::explored_states`, `weekly::explore_ms`, `weekly::starts_checker`, `weekly::Durations::of`
//! - Which jobs the issue of a failed scheduled run names: `weekly::failed`
//!
//! The model keeps the lines of the Veil log as kinds and numbers; the driver writes each as the line Veil and Quint
//! print, so that the decisions read real text.

use fraktory_tool_decision::workflow::{
  trivy::{self, Finding, Section, Verdict},
  weekly::{self, Durations, Reason, Step},
};
use quint_connect::{quint_run, switch, Driver, Result, State, Step as QuintStep};
use serde::Deserialize;

/// A finding of the model (`Finding`).
#[derive(Debug, Clone, Deserialize)]
struct ModelFinding {
  section: String,
  status: String,
  id: i64,
}

/// Seconds of the model (`Secs`).
#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
struct Secs {
  known: bool,
  secs: i64,
}

/// The model state that the driver reproduces. The model also holds the inputs of the last decisions
/// (`trivy_findings`, `changes_event`, `veil_lines`, ...) for its invariants; they are not compared.
#[derive(Debug, Deserialize, PartialEq, Eq)]
struct SecurityWeeklyState {
  trivy_verdict: String,
  trivy_counts: Vec<i64>,
  changes_asked: bool,
  changes_reason: String,
  changes_run: bool,
  veil_ok: i64,
  veil_explored: i64,
  veil_elapsed: i64,
  veil_marker: bool,
  veil_total: Secs,
  veil_build: Secs,
  veil_check: Secs,
  report_failed: Vec<i64>,
}

#[derive(Default)]
struct SecurityWeeklyDriver {
  trivy_verdict: String,
  trivy_counts: Vec<i64>,
  changes_asked: bool,
  changes_reason: String,
  changes_run: bool,
  veil_ok: i64,
  veil_explored: i64,
  veil_elapsed: i64,
  veil_marker: bool,
  veil_total: Secs,
  veil_build: Secs,
  veil_check: Secs,
  report_failed: Vec<i64>,
}

impl State<SecurityWeeklyDriver> for SecurityWeeklyState {
  fn from_driver(driver: &SecurityWeeklyDriver) -> Result<Self> {
    Ok(Self {
      trivy_verdict: driver.trivy_verdict.clone(),
      trivy_counts: driver.trivy_counts.clone(),
      changes_asked: driver.changes_asked,
      changes_reason: driver.changes_reason.clone(),
      changes_run: driver.changes_run,
      veil_ok: driver.veil_ok,
      veil_explored: driver.veil_explored,
      veil_elapsed: driver.veil_elapsed,
      veil_marker: driver.veil_marker,
      veil_total: driver.veil_total,
      veil_build: driver.veil_build,
      veil_check: driver.veil_check,
      report_failed: driver.report_failed.clone(),
    })
  }
}

const IDS: [u32; 3] = [1, 2, 3];

fn section(name: &str) -> Result<Section> {
  Ok(match name {
    | "Vulnerabilities" => Section::Vulnerability,
    | "Misconfigurations" => Section::Misconfiguration,
    | "Secrets" => Section::Secret,
    | other => return Err(anyhow::anyhow!("unknown section {other:?}")),
  })
}

const fn verdict_name(verdict: Verdict) -> &'static str {
  match verdict {
    | Verdict::MissingReport => "MissingReport",
    | Verdict::Clean => "Clean",
    | Verdict::Found => "Found",
  }
}

const fn reason_name(reason: Reason) -> &'static str {
  match reason {
    | Reason::NotScheduled => "NotScheduled",
    | Reason::Unchanged => "Unchanged",
    | Reason::Moved => "Moved",
  }
}

/// The findings of `trivyFindings` of the model.
fn model_findings(shape: &str, id: i64, status: &str, picks: Vec<ModelFinding>, len: i64) -> Result<Vec<ModelFinding>> {
  Ok(match shape {
    | "one-pass" => vec![ModelFinding {
      section: "Misconfigurations".to_owned(),
      status: if status == "FAIL" { "PASS".to_owned() } else { status.to_owned() },
      id,
    }],
    | "one" => vec![ModelFinding { section: "Misconfigurations".to_owned(), status: "FAIL".to_owned(), id }],
    | "any" => picks.into_iter().take(usize::try_from(len)?).collect(),
    | other => return Err(anyhow::anyhow!("unknown trivy shape {other:?}")),
  })
}

/// The line that the model's line kind stands for.
fn line_text(kind: &str, n: i64) -> Result<String> {
  Ok(match kind {
    | "ok" => format!("[ok] No violation found ({n}ms)."),
    | "okInline" => format!("  ✓ [ok] No violation found ({n}ms) — done"),
    | "okNoDigits" => "[ok] No violation found (ms).".to_owned(),
    | "explored" => format!("[Veil] Explored {n} states."),
    | "exploredNoDot" => format!("[Veil] Explored {n} states"),
    | "elapsed" => format!("{{\"elapsedMs\":{n}}}"),
    | "elapsedTwice" => format!("{{\"elapsedMs\":0,\"other\":1,\"elapsedMs\":{n}}}"),
    | "elapsedSpace" => format!("{{\"elapsedMs\": {n}}}"),
    | "marker" => "[Veil] Running Veil's model checker...".to_owned(),
    | "other" => "Selected lake: /home/runner/.elan/bin/lake (Lake version 5.0.0)".to_owned(),
    | other => return Err(anyhow::anyhow!("unknown line kind {other:?}")),
  })
}

/// The number in the range that a decision read, or `-1` when it read none.
fn number(log: &[u8], range: Option<(usize, usize)>) -> Result<i64> {
  match range {
    | Some((start, end)) => Ok(core::str::from_utf8(&log[start..end])?.parse()?),
    | None => Ok(-1),
  }
}

const fn secs(value: Option<i64>) -> Secs {
  match value {
    | Some(secs) => Secs { known: true, secs },
    | None => Secs { known: false, secs: 0 },
  }
}

/// The five results of `reportResults` of the model: all `success`, all `success` but a `cancelled` at `at`, or the
/// picks.
fn report_results(shape: &str, at: i64, picks: [String; 5]) -> Result<[String; 5]> {
  Ok(match shape {
    | "all" => core::array::from_fn(|_| "success".to_owned()),
    | "one-cancelled" => {
      let at = usize::try_from(at)?;
      core::array::from_fn(|index| if index == at { "cancelled".to_owned() } else { "success".to_owned() })
    },
    | "any" => picks,
    | other => return Err(anyhow::anyhow!("unknown report shape {other:?}")),
  })
}

/// The inputs of `summarizeTrivy`.
struct Summarized {
  nonempty: bool,
  shape: String,
  id: i64,
  status: String,
  picks: Vec<ModelFinding>,
  len: i64,
}

/// The inputs of `readVeil`.
struct Read {
  kinds: [String; 4],
  numbers: [i64; 4],
  line_count: i64,
  start: i64,
  build_end: i64,
  end: i64,
}

impl SecurityWeeklyDriver {
  fn summarize_trivy(&mut self, summarized: Summarized) -> Result {
    let model = model_findings(&summarized.shape, summarized.id, &summarized.status, summarized.picks, summarized.len)?;
    let findings = model
      .iter()
      .map(|finding| {
        Ok(Finding::new(section(&finding.section)?, finding.status.as_bytes(), u32::try_from(finding.id)?))
      })
      .collect::<Result<Vec<_>>>()?;
    let verdict = trivy::decide(summarized.nonempty, &findings);
    self.trivy_verdict = verdict_name(verdict).to_owned();
    self.trivy_counts = IDS
      .iter()
      .map(|id| if summarized.nonempty { Ok(i64::try_from(trivy::occurrences(&findings, *id))?) } else { Ok(0) })
      .collect::<Result<Vec<_>>>()?;
    Ok(())
  }

  fn compare_changes(&mut self, event: &str, current: &str, previous: &str) -> Result {
    self.changes_asked = false;
    let mut observed = None;
    // 観測の項目は1つなので、それより多く求められたら判断が止まっていない。
    for _ in 0..3 {
      match weekly::decide(event.as_bytes(), current.as_bytes(), observed) {
        | Step::Finish(reason) => {
          self.changes_reason = reason_name(reason).to_owned();
          self.changes_run = reason.runs();
          return Ok(());
        },
        | Step::ObservePrevious => {
          if self.changes_asked {
            return Err(anyhow::anyhow!("decide asked for the previous run twice"));
          }
          self.changes_asked = true;
          observed = Some(previous.as_bytes());
        },
      }
    }
    Err(anyhow::anyhow!("decide did not finish for {event:?}"))
  }

  fn read_veil(&mut self, read: &Read) -> Result {
    let count = usize::try_from(read.line_count)?;
    let lines = read
      .kinds
      .iter()
      .zip(read.numbers)
      .take(count)
      .map(|(kind, n)| line_text(kind, n))
      .collect::<Result<Vec<_>>>()?;
    let log: Vec<u8> = lines.iter().flat_map(|line| line.bytes().chain(*b"\n")).collect();
    self.veil_ok = number(&log, weekly::checker_ms(&log))?;
    self.veil_explored = number(&log, weekly::explored_states(&log))?;
    self.veil_elapsed = number(&log, weekly::explore_ms(&log))?;
    self.veil_marker = lines.iter().any(|line| weekly::starts_checker(line.as_bytes()));
    let durations = Durations::of(read.start, self.veil_marker.then_some(read.build_end), read.end);
    self.veil_total = secs(durations.total);
    self.veil_build = secs(durations.build);
    self.veil_check = secs(durations.check);
    Ok(())
  }

  fn report_failures(&mut self, results: &[String; 5]) -> Result {
    self.report_failed = results
      .iter()
      .enumerate()
      .filter(|(_, result)| weekly::failed(result.as_bytes()))
      .map(|(index, _)| Ok(i64::try_from(index)?))
      .collect::<Result<Vec<_>>>()?;
    Ok(())
  }
}

impl Driver for SecurityWeeklyDriver {
  type State = SecurityWeeklyState;

  fn step(&mut self, step: &QuintStep) -> Result {
    switch!(step {
      init => {
        *self = Self {
          trivy_counts: vec![0, 0, 0],
          changes_run: true,
          veil_ok: -1,
          veil_explored: -1,
          veil_elapsed: -1,
          ..Self::default()
        };
      },
      summarizeTrivy(
        nonempty: bool,
        trivy_shape: String,
        trivy_id: i64,
        trivy_status: String,
        f0: ModelFinding,
        f1: ModelFinding,
        f2: ModelFinding,
        f3: ModelFinding,
        len: i64
      ) => {
        let summarized = Summarized {
          nonempty,
          shape: trivy_shape,
          id: trivy_id,
          status: trivy_status,
          picks: vec![f0, f1, f2, f3],
          len,
        };
        self.summarize_trivy(summarized)?;
      },
      compareChanges(event: String, current: String, previous: String) => {
        self.compare_changes(&event, &current, &previous)?;
      },
      readVeil(
        k0: String,
        k1: String,
        k2: String,
        k3: String,
        n0: i64,
        n1: i64,
        n2: i64,
        n3: i64,
        line_count: i64,
        start: i64,
        build_end: i64,
        end: i64
      ) => {
        let read = Read { kinds: [k0, k1, k2, k3], numbers: [n0, n1, n2, n3], line_count, start, build_end, end };
        self.read_veil(&read)?;
      },
      reportFailures(
        report_shape: String,
        report_at: i64,
        r0: String,
        r1: String,
        r2: String,
        r3: String,
        r4: String
      ) => {
        let results = report_results(&report_shape, report_at, [r0, r1, r2, r3, r4])?;
        self.report_failures(&results)?;
      },
    })
  }
}

#[quint_run(spec = "../../models/tooling/security_weekly.qnt", max_samples = 32, max_steps = 32, seed = "42")]
fn security_weekly_matches_model() -> impl Driver {
  SecurityWeeklyDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "../../models/tooling/security_weekly.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn security_weekly_matches_model_with_random_seed() -> impl Driver {
  SecurityWeeklyDriver::default()
}
