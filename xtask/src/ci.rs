//! The commands that the `run:` steps of the GitHub Actions workflows call.
//!
//! Each keeps what the step printed, wrote to `$GITHUB_OUTPUT`, and exited with before #83. `fraktory-tool-decision`
//! makes the decisions (`workflow`); these functions only read git and the arguments, and render.
//!
//! - `ci-checkout pull-request <base> <head>` and `ci-checkout merge-group <base> <head>`: whether the checkout is
//!   the commit that the event names (`ci.yml`, job `Rust and Quint`).
//! - `lean-changes <event> <PR base> <merge group base> <commit before the push>`: whether the job `Lean proofs`
//!   runs the Lean checks; writes `changed=true` or `changed=false` (`ci.yml`).
//! - `ci-gate <event> <workflow> <tests> <aislop> <lean> <qnt-mutants>`: whether `Fraktory CI Gate` passes (`main-pr-ci.yml`).
//! - `merge-group-pr <head ref>`: the pull request of a merge group; writes `number=<n>`
//!   (`review-thread-resolution.yml`).
//! - `merge-group-status <pr result> <review result> <fix-commits result> <PR number> <head SHA> <run URL>`:
//!   publishes `Check unresolved comments` on the head of the merge group; writes `published=true` once GitHub took it
//!   (`review-thread-resolution.yml`).

use std::{
  env,
  fs::OpenOptions,
  io::Write,
  process::{Command, ExitCode, Stdio},
};

use fraktory_tool_decision::workflow::{
  all_succeeded,
  lean_changes::{any_relevant, decide, relevant, BaseSource, Need, Observations, Reason, Step},
  merge_group_head, queue_pr_number, test_merge,
  thread_fix_commits::{decide_merge_group_status, MergeGroupStatusVerdict},
};

use crate::command;

const CHECKOUT_USAGE: &str = "使い方: cargo xtask ci-checkout <pull-request|merge-group> <base> <head>";
const LEAN_USAGE: &str =
  "使い方: cargo xtask lean-changes <イベント名> <PR の base> <マージキューの base> <push の前のコミット>";
const GATE_USAGE: &str = "使い方: cargo xtask ci-gate <event> <workflow> <tests> <aislop> <lean> <qnt-mutants>";
const QUEUE_USAGE: &str = "使い方: cargo xtask merge-group-pr <head ref>";
const STATUS_USAGE: &str =
  "使い方: cargo xtask merge-group-status <PR 解決の結果> <再評価の結果> <fix-commits の結果> <PR 番号> <head の SHA> <run の URL>";
const REQUIRED_CONTEXT: &str = "Check unresolved comments";

/// Appends `key=value` to `$GITHUB_OUTPUT`, or prints it when the variable is not set (outside Actions).
pub(crate) fn output(key: &str, value: &str) -> Result<(), String> {
  match env::var_os("GITHUB_OUTPUT") {
    | Some(path) => OpenOptions::new()
      .append(true)
      .create(true)
      .open(&path)
      .and_then(|mut file| writeln!(file, "{key}={value}"))
      .map_err(|error| format!("GITHUB_OUTPUT: {error}")),
    | None => {
      println!("{key}={value}");
      Ok(())
    },
  }
}

/// Appends the text to `$GITHUB_STEP_SUMMARY`, or prints it when the variable is not set (outside Actions).
pub(crate) fn step_summary(text: &str) -> Result<(), String> {
  match env::var_os("GITHUB_STEP_SUMMARY") {
    | Some(path) => OpenOptions::new()
      .append(true)
      .create(true)
      .open(&path)
      .and_then(|mut file| file.write_all(text.as_bytes()))
      .map_err(|error| format!("GITHUB_STEP_SUMMARY: {error}")),
    | None => {
      print!("{text}");
      Ok(())
    },
  }
}

pub(crate) fn exit(result: Result<bool, String>) -> ExitCode {
  match result {
    | Ok(true) => ExitCode::SUCCESS,
    | Ok(false) => ExitCode::FAILURE,
    | Err(message) => {
      eprintln!("{message}");
      ExitCode::FAILURE
    },
  }
}

fn or_missing(value: &str) -> &str {
  if value.is_empty() {
    "<missing>"
  } else {
    value
  }
}

/// `ci-checkout`.
pub(crate) fn run_checkout(args: &[String]) -> ExitCode {
  let [kind, base, head] = args else {
    eprintln!("{CHECKOUT_USAGE}");
    return ExitCode::from(2);
  };
  if kind != "pull-request" && kind != "merge-group" {
    eprintln!("{CHECKOUT_USAGE}");
    return ExitCode::from(2);
  }
  exit(checkout(kind == "pull-request", base, head))
}

fn checkout(pull_request: bool, base: &str, head: &str) -> Result<bool, String> {
  let sha = command::stdout("git", &["rev-parse", "--verify", "HEAD"]);
  if !sha.success {
    return Err("git rev-parse --verify HEAD が失敗した".to_owned());
  }
  let header = command::stdout("git", &["cat-file", "commit", &sha.text]);
  if !header.success {
    return Err(format!("git cat-file commit {} が失敗した", sha.text));
  }
  // The commit header still contains both parent IDs in a shallow checkout.
  let parents = parents(&header.text);
  println!("Checkout SHA: {}\nCheckout parents:\n{parents}\nEvent base SHA: {base}\nEvent head SHA: {head}", sha.text);
  if pull_request {
    if test_merge(header.text.as_bytes(), base.as_bytes(), head.as_bytes()) {
      return Ok(true);
    }
    println!("::error::The checkout is not a test merge of the event base and head.");
  } else {
    // Parents depend on the merge method and on queue grouping, so only log them.
    if merge_group_head(sha.text.as_bytes(), head.as_bytes()) {
      return Ok(true);
    }
    println!("::error::The checkout is not the merge group head.");
  }
  Ok(false)
}

/// The parents for the log, as `awk '/^$/ { body = 1 } !body && /^parent / { print $2 }'` printed them.
fn parents(header: &str) -> String {
  header
    .split('\n')
    .take_while(|line| !line.is_empty())
    .filter(|line| line.starts_with("parent "))
    .map(|line| line.split([' ', '\t']).filter(|field| !field.is_empty()).nth(1).unwrap_or(""))
    .collect::<Vec<_>>()
    .join("\n")
    .trim_end_matches('\n')
    .to_owned()
}

/// `lean-changes`.
pub(crate) fn run_lean_changes(args: &[String]) -> ExitCode {
  let [event, pr_base, merge_group_base, push_before] = args else {
    eprintln!("{LEAN_USAGE}");
    return ExitCode::from(2);
  };
  let base = match BaseSource::of(event.as_bytes()) {
    | BaseSource::PullRequest => pr_base.as_str(),
    | BaseSource::MergeGroup => merge_group_base.as_str(),
    | BaseSource::Push => push_before.as_str(),
    | BaseSource::None => "",
  };
  exit(lean_changes(event, base))
}

fn lean_changes(event: &str, base: &str) -> Result<bool, String> {
  let mut observations = Observations::NONE;
  let mut changed = Vec::new();
  let reason = loop {
    match decide(base.as_bytes(), &observations) {
      | Step::Finish(reason) => break reason,
      | Step::Observe(Need::BaseIsCommit) => observations.base_is_commit = Some(is_commit(base)),
      | Step::Observe(Need::RelevantChange) => {
        let listing = changed_paths(base)?;
        observations.relevant_change = Some(any_relevant(&listing));
        changed = listing;
      },
    }
  };
  match reason {
    | Reason::NoBase => println!("No comparable base for {event}; running the Lean checks."),
    | Reason::Changed | Reason::Unchanged => {
      let files: Vec<String> = changed
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty() && relevant(path, 0, path.len()))
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect();
      let files = if files.is_empty() { "<none>".to_owned() } else { files.join("\n") };
      println!("Changed files since {base}:\n{files}");
    },
  }
  output("changed", if reason.runs() { "true" } else { "false" })?;
  Ok(true)
}

fn is_commit(base: &str) -> bool {
  Command::new("git")
    .args(["cat-file", "-e", &format!("{base}^{{commit}}")])
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .is_ok_and(|status| status.success())
}

/// The paths that differ from the base to `HEAD`, each ended by a NUL byte. Without rename detection, a file moved
/// out of a relevant directory still shows its old path, as the pathspecs of the former step showed it.
fn changed_paths(base: &str) -> Result<Vec<u8>, String> {
  let output = Command::new("git")
    .args(["diff", "--name-only", "--no-renames", "-z", base, "HEAD", "--"])
    .stderr(Stdio::inherit())
    .output()
    .map_err(|error| format!("git: {error}"))?;
  if output.status.success() {
    Ok(output.stdout)
  } else {
    Err(format!("git diff --name-only {base} HEAD が失敗した"))
  }
}

/// `ci-gate`.
pub(crate) fn run_gate(args: &[String]) -> ExitCode {
  let [event, ci, check, aislop, lean, qnt_mutants] = args else {
    eprintln!("{GATE_USAGE}");
    return ExitCode::from(2);
  };
  if all_succeeded(
    event.as_bytes(),
    ci.as_bytes(),
    check.as_bytes(),
    aislop.as_bytes(),
    lean.as_bytes(),
    qnt_mutants.as_bytes(),
  ) {
    return ExitCode::SUCCESS;
  }
  eprintln!(
    "Required CI returned event={}, workflow={}, tests={}, aislop={}, lean={}, qnt-mutants={}",
    or_missing(event),
    or_missing(ci),
    or_missing(check),
    or_missing(aislop),
    or_missing(lean),
    or_missing(qnt_mutants)
  );
  ExitCode::FAILURE
}

/// `merge-group-pr`.
pub(crate) fn run_queue_pr(args: &[String]) -> ExitCode {
  let [head_ref] = args else {
    eprintln!("{QUEUE_USAGE}");
    return ExitCode::from(2);
  };
  match queue_pr_number(head_ref.as_bytes()) {
    | Some((start, end)) => exit(output("number", &head_ref[start..end]).map(|()| true)),
    | None => {
      println!("::error::Unexpected merge group ref: {head_ref}");
      ExitCode::FAILURE
    },
  }
}

/// `merge-group-status`.
pub(crate) fn run_status(args: &[String]) -> ExitCode {
  let [pr_result, review_result, fix_commits_result, number, head_sha, run_url] = args else {
    eprintln!("{STATUS_USAGE}");
    return ExitCode::from(2);
  };
  let pr_label = if number.is_empty() { "?" } else { number.as_str() };
  let (state, description) =
    match decide_merge_group_status(pr_result.as_bytes(), review_result.as_bytes(), fix_commits_result.as_bytes()) {
      | MergeGroupStatusVerdict::Success => ("success", format!("PR #{number} has no unresolved review state.")),
      | MergeGroupStatusVerdict::FailPrResolve => {
        ("failure", format!("PR #{pr_label} merge-group PR resolution returned {}.", or_missing(pr_result)))
      },
      | MergeGroupStatusVerdict::FailReview => {
        ("failure", format!("PR #{pr_label} review-state check returned {}.", or_missing(review_result)))
      },
      | MergeGroupStatusVerdict::FailFixCommits => (
        "failure",
        format!(
          "PR #{pr_label} resolved threads cite fixes not pushed before the head: {}.",
          or_missing(fix_commits_result)
        ),
      ),
    };
  exit(publish(state, &description, head_sha, run_url))
}

fn publish(state: &str, description: &str, head_sha: &str, run_url: &str) -> Result<bool, String> {
  let repository = env::var("GITHUB_REPOSITORY").map_err(|_| "GITHUB_REPOSITORY が無い".to_owned())?;
  let status = Command::new("gh")
    .args(["api", "--method", "POST", &format!("repos/{repository}/statuses/{head_sha}")])
    .args(["-f", &format!("state={state}"), "-f", &format!("context={REQUIRED_CONTEXT}")])
    .args(["-f", &format!("description={description}"), "-f", &format!("target_url={run_url}")])
    .stdout(Stdio::null())
    .status()
    .map_err(|error| format!("gh: {error}"))?;
  if !status.success() {
    return Ok(false);
  }
  output("published", "true")?;
  println!("Published {state} on {head_sha}");
  Ok(true)
}
