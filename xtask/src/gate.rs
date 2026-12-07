//! `cargo xtask gate <red|rust|quint|qnt-mutants|lean|mutants>`: the check gates of the TAKT workflow
//! `fraktory-domain-vo`.
//!
//! `scripts/takt/gate.sh` calls this command from the root of the repository it checks, and keeps its contract:
//! standard output gets only the outcome word (`SUCCESS`, `PARTIAL_SUCCESS`, `RETRY`, `FAIL`, `SKIPPED`) without a
//! newline, the output of the checks goes to `.takt/gate-logs/<gate>.log`, standard error gets the reason and the end
//! of the log, and the exit code is 0. A usage error exits with 2, and a gate that cannot decide (no base, or no
//! crates to translate to Lean) exits with 1, both without an outcome.
//!
//! `fraktory-tool-decision` makes every decision. This file only runs the checks that `decide` asks for, reads git and
//! the files, and renders the reason.

use std::{
  env,
  fs::{self, File, OpenOptions},
  io::{self, Write},
  os::unix::process::ExitStatusExt,
  path::{Path, PathBuf},
  process::{Command, ExitCode, ExitStatus, Stdio},
};

use fraktory_tool_decision::gate::{
  decide, failure_points_at_change, BaseChoice, Check, GateKind, Need, Observations, Outcome, Reason, Run, StderrPlan,
  Step, TargetRule, TranslateDir, CANDIDATE_KINDS,
};

use crate::command;

const USAGE: &str = "使い方: scripts/takt/gate.sh <red|rust|quint|qnt-mutants|lean|mutants>";
const VERIFY_LEAN: &str = "scripts/verify-lean.sh";

/// A gate that stopped without an outcome, with the exit code to stop with.
struct Stop(u8);

/// Runs the command with the arguments after `gate`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let name = args.first().map_or("", String::as_str);
  let Some(gate) = parse_gate(name) else {
    eprintln!("{USAGE}");
    return ExitCode::from(2);
  };
  match run_gate(gate, name) {
    | Ok(outcome) => {
      print!("{}", word(outcome));
      match io::stdout().flush() {
        | Ok(()) => ExitCode::SUCCESS,
        | Err(_) => ExitCode::FAILURE,
      }
    },
    | Err(Stop(code)) => ExitCode::from(code),
  }
}

fn parse_gate(name: &str) -> Option<GateKind> {
  Some(match name {
    | "red" => GateKind::Red,
    | "rust" => GateKind::Rust,
    | "quint" => GateKind::Quint,
    | "qnt-mutants" => GateKind::QntMutants,
    | "lean" => GateKind::Lean,
    | "mutants" => GateKind::Mutants,
    | _ => return None,
  })
}

const fn word(outcome: Outcome) -> &'static str {
  match outcome {
    | Outcome::Success => "SUCCESS",
    | Outcome::PartialSuccess => "PARTIAL_SUCCESS",
    | Outcome::Retry => "RETRY",
    | Outcome::Fail => "FAIL",
    | Outcome::Skipped => "SKIPPED",
  }
}

/// What one run of a gate reads and writes.
struct Gate {
  name: String,
  log_dir: PathBuf,
  log: PathBuf,
  base: String,
  /// The crate directories of `scripts/verify-lean.sh`, read only by the lean gate.
  verify_lean: Vec<u8>,
}

fn run_gate(gate: GateKind, name: &str) -> Result<Outcome, Stop> {
  let root = env::current_dir().map_err(|error| fail(&format!("作業ディレクトリを読めない: {error}")))?;
  let log_dir = root.join(".takt/gate-logs");
  fs::create_dir_all(&log_dir).map_err(|error| fail(&format!("{}: {error}", log_dir.display())))?;
  let log = log_dir.join(format!("{name}.log"));
  File::create(&log).map_err(|error| fail(&format!("{}: {error}", log.display())))?;
  let base = base_commit()?;
  let trust = Command::new("mise")
    .args(["trust", "--quiet"])
    .arg(root.join("mise.toml"))
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .map_err(|_| Stop(127))?;
  if !trust.success() {
    return Err(Stop(exit_code(trust)));
  }
  let mut run = Gate { name: name.to_owned(), log_dir, log, base, verify_lean: Vec::new() };
  if gate == GateKind::Lean {
    run.verify_lean = fs::read(VERIFY_LEAN).map_err(|error| fail(&format!("{VERIFY_LEAN}: {error}")))?;
    if !TranslateDir::readable(&run.verify_lean) {
      return Err(fail(&format!("{VERIFY_LEAN} から変換する crate を読めない")));
    }
  }
  let mut observations = Observations::NONE;
  loop {
    match decide(gate, &observations) {
      | Step::Finish(reason) => return run.finish(reason),
      | Step::Observe(need) => run.observe(need, &mut observations)?,
    }
  }
}

/// Prints the message to standard error and stops with exit code 1.
fn fail(message: &str) -> Stop {
  eprintln!("{message}");
  Stop(1)
}

/// The exit code that bash gives `$?`: the code, or 128 plus the signal that ended the process.
fn exit_code(status: ExitStatus) -> u8 {
  match (status.code(), status.signal()) {
    | (Some(code), _) => u8::try_from(code & 0xff).unwrap_or(1),
    | (None, Some(signal)) => u8::try_from((128 + signal) & 0xff).unwrap_or(1),
    | (None, None) => 1,
  }
}

/// The base of the diff: the merge base of `HEAD` and the one candidate ref of the first kind that has one.
fn base_commit() -> Result<String, Stop> {
  // TAKT はタスクを origin を外した複製で動かし、基点のブランチを、複製元から fetch したときは refs/takt/base/<基点> に、
  // しなかったときは clone --branch で写した refs/heads/<基点> に置く。ゴールのタスクの基点はゴールのブランチ
  // （takt/<日時>-goal-<ゴールの ID の先頭8桁>）で、その複製に main は無い。基点の名前は固定コマンドに渡らないので、ref から決める。
  let hex = "[0-9a-f]";
  let goal = format!("refs/heads/takt/*-goal-{}", hex.repeat(8));
  let candidates: [Vec<String>; CANDIDATE_KINDS] = [
    matching_refs("refs/takt/base/"),
    exact_ref("refs/remotes/origin/main"),
    exact_ref("refs/heads/main"),
    matching_refs(&goal),
  ];
  let counts = candidates.each_ref().map(Vec::len);
  match BaseChoice::of(counts) {
    | BaseChoice::Use(kind) => {
      let output = Command::new("git")
        .args(["merge-base", "HEAD", &candidates[kind][0]])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| fail(&format!("git: {error}")))?;
      if !output.status.success() {
        return Err(Stop(exit_code(output.status)));
      }
      Ok(String::from_utf8_lossy(&output.stdout).trim_end_matches('\n').to_owned())
    },
    | BaseChoice::Ambiguous(kind) => Err(fail(&format!("base の候補が複数ある: {}", candidates[kind].join(" ")))),
    | BaseChoice::NotFound => {
      Err(fail("base（refs/takt/base/*、origin/main、main、takt/*-goal-<ID の8桁>）が見つからない"))
    },
  }
}

/// The refs that `git for-each-ref` matches with the pattern.
fn matching_refs(pattern: &str) -> Vec<String> {
  let output = command::stdout("git", &["for-each-ref", "--format=%(refname)", pattern]);
  output.text.lines().filter(|line| !line.is_empty()).map(str::to_owned).collect()
}

/// The ref itself when it exists. `for-each-ref` would also match `refs/heads/main/topic` for `refs/heads/main`.
fn exact_ref(name: &str) -> Vec<String> {
  let exists = Command::new("git")
    .args(["show-ref", "--verify", "--quiet", name])
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .is_ok_and(|status| status.success());
  if exists {
    vec![name.to_owned()]
  } else {
    Vec::new()
  }
}

impl Gate {
  fn observe(&self, need: Need, observations: &mut Observations) -> Result<(), Stop> {
    match need {
      | Need::Targets(rule) => observations.targets = Some(self.targets(rule)?),
      | Need::Run(check) => {
        let run = if self.run_logged(&check_command(check)) { Run::Passed } else { Run::Failed };
        let slot = match check {
          | Check::RedTests => &mut observations.red_tests,
          | Check::Fmt => &mut observations.fmt,
          | Check::Clippy => &mut observations.clippy,
          | Check::Tests => &mut observations.tests,
          | Check::VerifyModel => &mut observations.verify_model,
          | Check::TestModel => &mut observations.test_model,
          | Check::MutateModel => &mut observations.mutate_model,
          | Check::VerifyLean => &mut observations.verify_lean,
        };
        *slot = Some(run);
      },
      | Need::FailurePointsAtChange => {
        let log = fs::read(&self.log).unwrap_or_default();
        observations.failure_points_at_change = Some(failure_points_at_change(&log, &self.changed_files()?));
      },
      | Need::MutateModelTask => observations.mutate_model_task = Some(has_mise_task("mutate-model")),
      | Need::Mutants => observations.mutants = Some(self.run_mutants()?),
      | Need::MissedMutants => {
        let missed = self.log_dir.join("mutants.out/missed.txt");
        observations.missed_mutants = Some(fs::metadata(missed).is_ok_and(|metadata| metadata.len() > 0));
      },
    }
    Ok(())
  }

  /// Whether a changed file matches the rule.
  fn targets(&self, rule: TargetRule) -> Result<bool, Stop> {
    Ok(rule.any(&self.changed_files()?, &self.verify_lean))
  }

  /// The paths that differ from the base, including uncommitted changes and untracked files, one per line.
  fn changed_files(&self) -> Result<Vec<u8>, Stop> {
    let mut changed = git_stdout(&["diff", "--name-only", &self.base])?;
    changed.extend(git_stdout(&["ls-files", "--others", "--exclude-standard"])?);
    Ok(changed)
  }

  /// Appends `$ <command>` and the output of the command to the log, and reports whether it exited with 0.
  fn run_logged(&self, args: &[String]) -> bool {
    self.run_logged_status(args).is_some_and(|status| status.success())
  }

  fn run_logged_status(&self, args: &[String]) -> Option<ExitStatus> {
    let mut log = OpenOptions::new().append(true).create(true).open(&self.log).ok()?;
    writeln!(log, "$ {}", args.join(" ")).ok()?;
    let stderr = log.try_clone().ok()?;
    match Command::new(&args[0]).args(&args[1..]).stdout(log).stderr(stderr).status() {
      | Ok(status) => Some(status),
      | Err(error) => {
        let mut log = OpenOptions::new().append(true).open(&self.log).ok()?;
        let _ = writeln!(log, "{}: {error}", args[0]);
        None
      },
    }
  }

  /// Runs `cargo-mutants` on the diff and returns its exit code.
  fn run_mutants(&self) -> Result<u32, Stop> {
    let patch = self.log_dir.join("in-diff.patch");
    write_diff(&self.base, &patch)?;
    let out = self.log_dir.join("mutants.out");
    if out.exists() {
      fs::remove_dir_all(&out).map_err(|error| fail(&format!("{}: {error}", out.display())))?;
    }
    let args = [
      "mise".to_owned(),
      "run".to_owned(),
      "mutants-diff".to_owned(),
      "--output".to_owned(),
      self.log_dir.display().to_string(),
      "--in-diff".to_owned(),
      patch.display().to_string(),
    ];
    Ok(self.run_logged_status(&args).map_or(127, |status| u32::from(exit_code(status))))
  }

  /// Writes what the gate says to standard error and `last-failure.txt`, and returns the outcome.
  ///
  /// A `FAIL` whose `last-failure.txt` cannot be written stops without an outcome, as `set -e` stopped `gate.sh`: the
  /// fix step would otherwise read an older file that names another gate.
  fn finish(&self, reason: Reason) -> Result<Outcome, Stop> {
    let outcome = reason.outcome();
    let message = self.describe(reason);
    let header = format!("{}: {message}", self.name);
    let log = fs::read(&self.log).unwrap_or_default();
    let plan = StderrPlan::new(header.len(), &log);
    let mut stderr = Vec::with_capacity(plan.written());
    stderr.extend_from_slice(&header.as_bytes()[..plan.header_len()]);
    stderr.push(b'\n');
    for line in plan.lines() {
      stderr.extend_from_slice(&log[line.range()]);
      stderr.push(b'\n');
    }
    let _ = io::stderr().write_all(&stderr);
    if outcome == Outcome::Fail {
      let failure = format!("{}\n{}\n{message}\n", self.name, self.log.display());
      let marker = self.log_dir.join("last-failure.txt");
      fs::write(&marker, failure).map_err(|error| fail(&format!("{}: {error}", marker.display())))?;
    }
    Ok(outcome)
  }

  /// The message of `gate.sh` for the reason.
  fn describe(&self, reason: Reason) -> String {
    let log_dir = self.log_dir.display();
    match reason {
      | Reason::NoTestChange => "テストの変更がない".to_owned(),
      | Reason::PassedBeforeImplementation => {
        "実装の前からテストが通った。テストが何も確かめていない疑いがある".to_owned()
      },
      | Reason::FailureUnrelatedToChange => {
        "テストは失敗したが、失敗の場所が変更したファイルを指していない。変更と関係のない理由で落ちている".to_owned()
      },
      | Reason::Red => "変更したテストが失敗した（RED）".to_owned(),
      | Reason::FormattingDiffers => "cargo fmt の差分がある".to_owned(),
      | Reason::ClippyWarned => "clippy の指摘がある".to_owned(),
      | Reason::TestsFailed => "テストが失敗した".to_owned(),
      | Reason::RustPassed => "fmt、clippy、テストが通った".to_owned(),
      | Reason::NoRustOrQuintChange => "Rust と Quint の変更がない".to_owned(),
      | Reason::ModelCheckFailed => "Quint の型検査か不変条件の検査が失敗した".to_owned(),
      | Reason::ModelConformanceFailed => "Quint のモデルと Rust の照合が失敗した".to_owned(),
      | Reason::QuintPassed => "Quint の検査と照合が通った".to_owned(),
      | Reason::NoQntChange => ".qnt の変更がない".to_owned(),
      | Reason::MutateModelTaskMissing => {
        ".qnt が変わったが、変異検査のタスク mutate-model が mise.toml にない".to_owned()
      },
      | Reason::QntMutantSurvived => ".qnt の変異を、宣言した action と項目で拒否できなかった".to_owned(),
      | Reason::QntMutantsRejected => ".qnt の変異をすべて拒否した".to_owned(),
      | Reason::NoLeanChange => {
        format!("Lean の検証対象（{} と verification/lean）の変更がない", self.lean_dirs().join("、"))
      },
      | Reason::LeanFailed => "Lean の変換か証明の検査が失敗した".to_owned(),
      | Reason::LeanPassed => "Lean の証明が通った".to_owned(),
      | Reason::NoProductionChange => "本番コードの変更がない".to_owned(),
      | Reason::AllMutantsCaught => "差分の変異をすべて見分けた".to_owned(),
      | Reason::MutantsTimedOut => {
        format!("見逃しはないが、時間切れの変異がある（{log_dir}/mutants.out/timeout.txt）")
      },
      | Reason::MutantsMissed => format!("テストが見分けられない変異がある（{log_dir}/mutants.out/missed.txt）"),
      | Reason::BaselineFailed => "変異させる前のテストが失敗した".to_owned(),
      | Reason::MutantsExited(status) => format!("cargo-mutants が終了コード {status} で終わった"),
    }
  }

  /// The crate directories that `scripts/verify-lean.sh` translates, in order.
  fn lean_dirs(&self) -> Vec<String> {
    let mut dirs = Vec::new();
    let mut from = 0;
    while let Some(dir) = TranslateDir::find(&self.verify_lean, from) {
      dirs.push(String::from_utf8_lossy(&self.verify_lean[dir.start..dir.end]).into_owned());
      from = dir.next;
    }
    dirs
  }
}

/// The command that runs the check.
fn check_command(check: Check) -> Vec<String> {
  let args: &[&str] = match check {
    | Check::RedTests => &["mise", "exec", "--", "cargo", "test", "--workspace", "--locked", "--no-fail-fast"],
    | Check::Fmt => &["cargo", "fmt", "--all", "--check"],
    | Check::Clippy => &["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
    | Check::Tests => &["mise", "exec", "--", "cargo", "test", "--workspace", "--locked"],
    | Check::VerifyModel => &["mise", "run", "verify-model"],
    | Check::TestModel => &["mise", "run", "test-model"],
    | Check::MutateModel => &["mise", "run", "mutate-model"],
    | Check::VerifyLean => &["mise", "run", "verify-lean"],
  };
  args.iter().map(|arg| (*arg).to_owned()).collect()
}

/// What git prints on standard output. Its standard error goes to ours, as `$(git ...)` does in a shell.
///
/// A git that cannot start or exits with anything but 0 stops the gate without an outcome. Without the changed files
/// the gate cannot tell whether it has anything to check; `gate.sh` before #54 read an empty list and returned
/// `SKIPPED`.
fn git_stdout(args: &[&str]) -> Result<Vec<u8>, Stop> {
  let output =
    Command::new("git").args(args).stderr(Stdio::inherit()).output().map_err(|error| fail(&format!("git: {error}")))?;
  if !output.status.success() {
    eprintln!("git {} が終了コード {} で失敗した", args.join(" "), exit_code(output.status));
    return Err(Stop(1));
  }
  Ok(output.stdout)
}

/// Whether `mise tasks ls` lists the task.
fn has_mise_task(name: &str) -> bool {
  let Ok(output) = Command::new("mise").args(["tasks", "ls", "--no-header"]).stderr(Stdio::null()).output() else {
    return false;
  };
  output.status.success()
    && String::from_utf8_lossy(&output.stdout).lines().any(|line| line.split_whitespace().next() == Some(name))
}

/// Writes the diff from the base, with every untracked file as an added file, for `cargo mutants --in-diff`.
fn write_diff(base: &str, patch: &Path) -> Result<(), Stop> {
  let mut diff = Command::new("git").args(["diff", base]).stderr(Stdio::inherit()).output().map_err(|_| Stop(1))?;
  if !diff.status.success() {
    return Err(Stop(exit_code(diff.status)));
  }
  for file in String::from_utf8_lossy(&git_stdout(&["ls-files", "--others", "--exclude-standard"])?).lines() {
    if let Ok(added) =
      Command::new("git").args(["diff", "--no-index", "/dev/null", file]).stderr(Stdio::inherit()).output()
    {
      diff.stdout.extend(added.stdout);
    }
  }
  fs::write(patch, diff.stdout).map_err(|error| fail(&format!("{}: {error}", patch.display())))
}
