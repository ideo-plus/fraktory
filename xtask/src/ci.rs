//! The commands that the `run:` steps of the GitHub Actions workflows call.
//!
//! Each keeps what the step printed, wrote to `$GITHUB_OUTPUT`, and exited with before #83. `fraktory-tool-decision`
//! makes the decisions (`workflow`); these functions only read git and the arguments, and render.
//!
//! - `ci-checkout pull-request <base> <head> <base ref>` and `ci-checkout merge-group <base> <head>`: whether the
//!   checkout is the commit that the event names (`ci.yml`, job `Rust checks`). A pull request writes `base=<sha>`,
//!   the commit that `syn-check-guard` and `formal-evidence` compare it with.
//! - `lean-changes <event> <PR base> <merge group base> <commit before the push>`: whether the job `Lean proofs`
//!   runs the Lean checks; writes `changed=true` or `changed=false` (`ci.yml`).
//! - `veil-changes <event> <PR base> <merge group base> <commit before the push>`: whether the job
//!   `Veil full-state check` runs the Veil full-state check (within sample constants and reachable states); writes
//!   `changed=true` or `changed=false` (`ci.yml`).
//! - `ci-gate <event> <workflow> <tests> <quint> <veil> <aislop> <lean> <qnt-mutants>`: whether `Fraktory CI Gate`
//!   passes (`main-pr-ci.yml`).
//! - `merge-group-pr <head ref>`: the pull request of a merge group; writes `number=<n>`
//!   (`review-thread-resolution.yml`).
//! - `merge-group-status <pr result> <review result> <fix-commits result> <PR number> <head SHA> <run URL>`:
//!   publishes `Check unresolved comments` on the head of the merge group; writes `published=true` once GitHub took it
//!   (`review-thread-resolution.yml`).

use std::{
  env,
  fs::{self, OpenOptions},
  io::Write,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, ExitCode, Stdio},
  time::{SystemTime, UNIX_EPOCH},
};

use fraktory_tool_decision::workflow::{
  all_succeeded,
  ci_check::{
    decide_syn_check_base, decide_syn_check_guard, elapsed_seconds, exceeds_time_margin, has_syn_check_suppression,
    SynCheckBasePlan, SynCheckGuardVerdict,
  },
  lean_changes::{any_relevant, decide, relevant, BaseSource, Need, Observations, Reason, Step},
  merge_group_first_parent, merge_group_head, pull_request_base, queue_pr_number, test_merge,
  thread_fix_commits::{decide_merge_group_status, MergeGroupStatusVerdict},
  veil_changes::{any_relevant as veil_any_relevant, decide as veil_decide, relevant as veil_relevant, VeilBaseSource},
  PullRequestBase,
};

use crate::command;

const CHECKOUT_USAGE: &str =
  "使い方: cargo xtask ci-checkout pull-request <base> <head> <base ref> | merge-group <base> <head>";
const LEAN_USAGE: &str =
  "使い方: cargo xtask lean-changes <イベント名> <PR の base> <マージキューの base> <push の前のコミット>";
const VEIL_CHANGES_USAGE: &str =
  "使い方: cargo xtask veil-changes <イベント名> <PR の base> <マージキューの base> <push の前のコミット>";
const GATE_USAGE: &str =
  "使い方: cargo xtask ci-gate <event> <workflow> <tests> <quint> <veil> <aislop> <lean> <qnt-mutants>";
const QUEUE_USAGE: &str = "使い方: cargo xtask merge-group-pr <head ref>";
const STATUS_USAGE: &str =
  "使い方: cargo xtask merge-group-status <PR 解決の結果> <再評価の結果> <fix-commits の結果> <PR 番号> <head の SHA> <run の URL>";
const SYN_CHECK_GUARD_USAGE: &str =
  "使い方: cargo xtask syn-check-guard [--root <ディレクトリ>] <イベント名> <PR の base> <マージキューの base> <push の前のコミット> <dispatch の base>";
const TIME_MARGIN_USAGE: &str =
  "使い方: cargo xtask ci-time-margin <ジョブ名> <開始UNIX秒> <制限分数> [--now <現在UNIX秒>]";
const REQUIRED_CONTEXT: &str = "Check unresolved comments";
/// Main as `actions/checkout` fetches it with `fetch-depth: 0` (`+refs/heads/*:refs/remotes/origin/*`).
const MAIN_REF: &str = "refs/remotes/origin/main";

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
  match args {
    | [kind, base, head, base_ref] if kind == "pull-request" => exit(pull_request_checkout(base, head, base_ref)),
    | [kind, base, head] if kind == "merge-group" => exit(merge_group_checkout(base, head)),
    | _ => {
      eprintln!("{CHECKOUT_USAGE}");
      ExitCode::from(2)
    },
  }
}

/// The checkout and its header, after printing them with the event base and head.
fn checkout_header(base: &str, head: &str) -> Result<(String, String), String> {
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
  Ok((sha.text, header.text))
}

fn pull_request_checkout(base: &str, head: &str, base_ref: &str) -> Result<bool, String> {
  if pull_request_base(base_ref.as_bytes()) == PullRequestBase::EventBase {
    println!("Base ref {base_ref} is not main: the test merge is not checked, and the checks compare with the event base {base}.");
    output("base", base)?;
    return Ok(true);
  }
  let (sha, header) = checkout_header(base, head)?;
  let first_parents = first_parents(&sha)?;
  let main_first_parents = command::stdout("git", &["rev-list", "--first-parent", MAIN_REF]);
  if !main_first_parents.success {
    return Err(format!(
      "git rev-list --first-parent {MAIN_REF} が失敗した。main の第 1 親鎖が無いと、テストマージを確かめられない"
    ));
  }
  let actual_base = first_parents.first_line();
  println!("Actual base SHA: {actual_base}\nMain SHA: {}", main_first_parents.first_line());
  if !test_merge(
    header.as_bytes(),
    base.as_bytes(),
    head.as_bytes(),
    actual_base.as_bytes(),
    first_parents.text.as_bytes(),
    main_first_parents.text.as_bytes(),
  ) {
    println!("::error::The checkout is not a test merge of the event head onto main at or after the event base.");
    return Ok(false);
  }
  output("base", actual_base)?;
  Ok(true)
}

fn merge_group_checkout(base: &str, head: &str) -> Result<bool, String> {
  let (sha, _) = checkout_header(base, head)?;
  if !merge_group_head(sha.as_bytes(), head.as_bytes()) {
    println!("::error::The checkout is not the merge group head.");
    return Ok(false);
  }
  let first_parents = first_parents(&sha)?;
  println!("First parent: {}", first_parents.first_line());
  if merge_group_first_parent(sha.as_bytes(), base.as_bytes(), head.as_bytes(), first_parents.text.as_bytes()) {
    return Ok(true);
  }
  println!("::error::The merge group base is not on the first-parent chain of the merge group head.");
  Ok(false)
}

/// The first-parent chain of the commit without the commit: its first parent, then the first parent of that, and so
/// on.
fn first_parents(sha: &str) -> Result<command::Output, String> {
  let first_parents = command::stdout("git", &["rev-list", "--first-parent", "--skip=1", sha]);
  if first_parents.success {
    Ok(first_parents)
  } else {
    Err(format!("git rev-list --first-parent --skip=1 {sha} が失敗した"))
  }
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

/// `veil-changes`.
pub(crate) fn run_veil_changes(args: &[String]) -> ExitCode {
  let [event, pr_base, merge_group_base, _push_before] = args else {
    eprintln!("{VEIL_CHANGES_USAGE}");
    return ExitCode::from(2);
  };
  let base = match VeilBaseSource::of(event.as_bytes()) {
    | VeilBaseSource::PullRequest => pr_base.as_str(),
    | VeilBaseSource::MergeGroup => merge_group_base.as_str(),
    | VeilBaseSource::None => "",
  };
  exit(veil_changes_run(event, base))
}

fn veil_changes_run(event: &str, base: &str) -> Result<bool, String> {
  let mut observations = Observations::NONE;
  let mut changed = Vec::new();
  let reason = loop {
    match veil_decide(base.as_bytes(), &observations) {
      | Step::Finish(reason) => break reason,
      | Step::Observe(Need::BaseIsCommit) => observations.base_is_commit = Some(is_commit(base)),
      | Step::Observe(Need::RelevantChange) => {
        let listing = changed_paths(base)?;
        observations.relevant_change = Some(veil_any_relevant(&listing));
        changed = listing;
      },
    }
  };
  match reason {
    | Reason::NoBase => {
      println!(
        "No comparable base for {event}; running the Veil full-state check (within sample constants and reachable states)."
      );
    },
    | Reason::Changed | Reason::Unchanged => {
      let files: Vec<String> = changed
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty() && veil_relevant(path, 0, path.len()))
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect();
      let files = if files.is_empty() { "<none>".to_owned() } else { files.join("\n") };
      println!("Veil-relevant changed files since {base}:\n{files}");
    },
  }
  output("changed", if reason.runs() { "true" } else { "false" })?;
  Ok(true)
}

/// `ci-gate`.
pub(crate) fn run_gate(args: &[String]) -> ExitCode {
  let [event, ci, check, quint, veil, aislop, lean, qnt_mutants] = args else {
    eprintln!("{GATE_USAGE}");
    return ExitCode::from(2);
  };
  if all_succeeded(
    event.as_bytes(),
    ci.as_bytes(),
    check.as_bytes(),
    quint.as_bytes(),
    veil.as_bytes(),
    aislop.as_bytes(),
    lean.as_bytes(),
    qnt_mutants.as_bytes(),
  ) {
    return ExitCode::SUCCESS;
  }
  eprintln!(
    "Required CI returned event={}, workflow={}, tests={}, quint={}, veil={}, aislop={}, lean={}, qnt-mutants={}",
    or_missing(event),
    or_missing(ci),
    or_missing(check),
    or_missing(quint),
    or_missing(veil),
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

/// `syn-check-guard`: forbids `syn-check:` suppression comments and verifies `crates/` against both the current
/// `scripts/syn-check.sh` and the base commit's `scripts/syn-check.sh` across all 4 CI events.
pub(crate) fn run_syn_check_guard(args: &[String]) -> ExitCode {
  let (root, rest) = match args {
    | [flag, dir, tail @ ..] if flag == "--root" && !dir.is_empty() => (PathBuf::from(dir), tail),
    | _ => (PathBuf::from("."), args),
  };
  let [event, pr_base, merge_group_base, push_before, dispatch_base] = rest else {
    eprintln!("{SYN_CHECK_GUARD_USAGE}");
    return ExitCode::from(2);
  };
  exit(syn_check_guard(&root, event, pr_base, merge_group_base, push_before, dispatch_base))
}

fn syn_check_guard(
  root: &Path,
  event: &str,
  pr_base: &str,
  merge_group_base: &str,
  push_before: &str,
  dispatch_base: &str,
) -> Result<bool, String> {
  let crates_dir = root.join("crates");
  let mut rs_files = Vec::new();
  collect_rs_files(&crates_dir, &mut rs_files)?;
  rs_files.sort();
  if rs_files.is_empty() {
    return Err(format!("crates 配下に .rs ファイルが見つからない: {}", crates_dir.display()));
  }

  let mut suppression_hits = Vec::new();
  for path in &rs_files {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if has_syn_check_suppression(&bytes) {
      let rel = path.strip_prefix(root).unwrap_or(path);
      suppression_hits.push(rel.display().to_string());
    }
  }
  let has_suppression = !suppression_hits.is_empty();
  if has_suppression {
    for hit in &suppression_hits {
      println!("::error file={hit}::syn-check suppression comments are forbidden. Fix the structure the rule checks.");
    }
  }

  let head_script = root.join("scripts/syn-check.sh");
  let head_violations = u32::from(!has_suppression && !run_syn_check_script(&head_script, &crates_dir)?);

  let base_plan = decide_syn_check_base(
    event.as_bytes(),
    pr_base.as_bytes(),
    merge_group_base.as_bytes(),
    push_before.as_bytes(),
    dispatch_base.as_bytes(),
  );
  let base_sha = match base_plan {
    | SynCheckBasePlan::ComparePullRequest => pr_base,
    | SynCheckBasePlan::CompareMergeGroup => merge_group_base,
    | SynCheckBasePlan::ComparePushBefore => push_before,
    | SynCheckBasePlan::CompareDispatchBase => dispatch_base,
    | SynCheckBasePlan::SkipBaseDiff | SynCheckBasePlan::MissingBase => "",
  };

  let mut base_commit_exists = false;
  let mut base_script_exists = false;
  let mut base_violations = 0;

  if !has_suppression && head_violations == 0 && base_plan.requires_base_comparison() {
    base_commit_exists = is_commit_in(root, base_sha);
    if base_commit_exists {
      if let Some(script_bytes) = git_show_file(root, base_sha, "scripts/syn-check.sh")? {
        base_script_exists = true;
        let temp_script = env::temp_dir().join(format!("xtask-syn-check-base-{}.sh", std::process::id()));
        fs::write(&temp_script, &script_bytes).map_err(|error| format!("{}: {error}", temp_script.display()))?;
        fs::set_permissions(&temp_script, fs::Permissions::from_mode(0o700))
          .map_err(|error| format!("chmod {}: {error}", temp_script.display()))?;
        let passed = run_syn_check_script(&temp_script, &crates_dir);
        let _ = fs::remove_file(&temp_script);
        if !passed? {
          base_violations = 1;
        }
      }
    }
  }

  let verdict = decide_syn_check_guard(
    has_suppression,
    base_plan,
    base_commit_exists,
    base_script_exists,
    base_violations,
    head_violations,
  );
  match verdict {
    | SynCheckGuardVerdict::Pass => {
      println!("syn-check-guard OK ({event}, base={base_sha}): suppression=0, head=0, base_rules=0.");
      Ok(true)
    },
    | SynCheckGuardVerdict::PassSkippedBase => {
      println!("syn-check-guard OK ({event}): suppression=0, head=0, base comparison skipped.");
      Ok(true)
    },
    | SynCheckGuardVerdict::SuppressionForbidden => {
      eprintln!("syn-check-guard FAILED: syn-check: suppression comment detected.");
      Ok(false)
    },
    | SynCheckGuardVerdict::HeadViolations => {
      eprintln!("syn-check-guard FAILED: current scripts/syn-check.sh reported violations.");
      Ok(false)
    },
    | SynCheckGuardVerdict::MissingBase => {
      println!("::error::syn-check-guard requires a valid base SHA for {event}.");
      Ok(false)
    },
    | SynCheckGuardVerdict::MissingBaseCommit => {
      println!("::error::syn-check-guard could not resolve base commit {base_sha}.");
      Ok(false)
    },
    | SynCheckGuardVerdict::MissingBaseScript => {
      println!("::error::Base commit {base_sha} has no scripts/syn-check.sh.");
      Ok(false)
    },
    | SynCheckGuardVerdict::BaseRuleViolations => {
      println!("::error::crates/ failed scripts/syn-check.sh from base commit {base_sha}.");
      Ok(false)
    },
  }
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
  let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
  for entry in entries {
    let entry = entry.map_err(|error| format!("{}: {error}", dir.display()))?;
    let path = entry.path();
    let file_type = entry.file_type().map_err(|error| format!("{}: {error}", path.display()))?;
    if file_type.is_dir() {
      collect_rs_files(&path, out)?;
    } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
      out.push(path);
    }
  }
  Ok(())
}

fn is_commit_in(root: &Path, base: &str) -> bool {
  Command::new("git")
    .arg("-C")
    .arg(root)
    .args(["cat-file", "-e", &format!("{base}^{{commit}}")])
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .is_ok_and(|status| status.success())
}

fn git_show_file(root: &Path, rev: &str, rel_path: &str) -> Result<Option<Vec<u8>>, String> {
  let spec = format!("{rev}:{rel_path}");
  let output = Command::new("git")
    .arg("-C")
    .arg(root)
    .args(["show", &spec])
    .output()
    .map_err(|error| format!("git show {spec}: {error}"))?;
  if output.status.success() {
    Ok(Some(output.stdout))
  } else {
    Ok(None)
  }
}

fn run_syn_check_script(script: &Path, crates_dir: &Path) -> Result<bool, String> {
  let status = Command::new("bash")
    .arg(script)
    .arg(crates_dir)
    .status()
    .map_err(|error| format!("bash {}: {error}", script.display()))?;
  Ok(status.success())
}

/// `ci-time-margin`: warns via `::warning::` when a CI job exceeds 80% of its `timeout-minutes` budget.
pub(crate) fn run_time_margin(args: &[String]) -> ExitCode {
  let (job_name, started_str, timeout_str, now_override) = match args {
    | [job, started, timeout] => (job.as_str(), started.as_str(), timeout.as_str(), None),
    | [job, started, timeout, flag, now] if flag == "--now" => {
      (job.as_str(), started.as_str(), timeout.as_str(), Some(now.as_str()))
    },
    | _ => {
      eprintln!("{TIME_MARGIN_USAGE}");
      return ExitCode::from(2);
    },
  };
  let Ok(started_at) = started_str.parse::<u64>() else {
    eprintln!("ci-time-margin: 開始UNIX秒が不正: {started_str}");
    return ExitCode::from(2);
  };
  let Ok(timeout_minutes) = timeout_str.parse::<u64>() else {
    eprintln!("ci-time-margin: 制限分数が不正: {timeout_str}");
    return ExitCode::from(2);
  };
  let now = match now_override {
    | Some(raw) => match raw.parse::<u64>() {
      | Ok(epoch) => epoch,
      | Err(_) => {
        eprintln!("ci-time-margin: 現在UNIX秒が不正: {raw}");
        return ExitCode::from(2);
      },
    },
    | None => SystemTime::now().duration_since(UNIX_EPOCH).map_or(started_at, |d| d.as_secs()),
  };
  let elapsed = elapsed_seconds(started_at, now);
  let threshold = timeout_minutes.saturating_mul(48);
  println!("{job_name} took {elapsed}s ({}m) of {timeout_minutes}m limit (80% threshold: {threshold}s).", elapsed / 60);
  if exceeds_time_margin(elapsed, timeout_minutes) {
    println!(
      "::warning::{job_name} took {elapsed}s ({}m), exceeding 80% ({threshold}s) of its {timeout_minutes}-minute limit.",
      elapsed / 60
    );
  }
  ExitCode::SUCCESS
}
