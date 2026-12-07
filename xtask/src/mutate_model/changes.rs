//! `cargo xtask mutate-model-changes <イベント名> [<base のコミット>]`: whether CI runs the mutation testing.
//!
//! `scripts/mutate-model-changes.sh` runs this command from the repository it checks, and keeps its contract:
//! standard output gets `true` (run) or `false` (skip) and a newline, standard error gets why, with the relevant
//! files that changed, and the exit code is 0. A missing event name exits with 1, and so does a failing `git diff`.
//!
//! `fraktory-tool-decision` makes the decision (`mutate_model::changes`). This file only asks git what the decision
//! needs and renders the reason.

use std::process::{Command, ExitCode, Stdio};

use fraktory_tool_decision::mutate_model::changes::{any_relevant, decide, relevant, Need, Observations, Reason, Step};

const USAGE: &str = "usage: mutate-model-changes.sh <event> [<base>]";

/// Runs the command with the arguments after `mutate-model-changes`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let event = match args.first() {
    | Some(event) if !event.is_empty() => event.as_str(),
    | _ => {
      eprintln!("{USAGE}");
      return ExitCode::FAILURE;
    },
  };
  let base = args.get(1).map_or("", String::as_str);
  let mut observations = Observations::NONE;
  let mut changed = Vec::new();
  loop {
    match decide(event.as_bytes(), base.as_bytes(), &observations) {
      | Step::Finish(reason) => {
        report(reason, event, base, &changed);
        println!("{}", reason.runs());
        return ExitCode::SUCCESS;
      },
      | Step::Observe(Need::BaseIsCommit) => observations.base_is_commit = Some(is_commit(base)),
      | Step::Observe(Need::RelevantChange) => {
        let Some(listing) = changed_paths(base) else {
          return ExitCode::FAILURE;
        };
        observations.relevant_change = Some(any_relevant(&listing));
        changed = listing;
      },
    }
  }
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
/// out of a relevant directory still shows its old path, as the pathspecs of the former script showed it.
fn changed_paths(base: &str) -> Option<Vec<u8>> {
  let output = match Command::new("git")
    .args(["diff", "--name-only", "--no-renames", "-z", base, "HEAD", "--"])
    .stderr(Stdio::inherit())
    .output()
  {
    | Ok(output) => output,
    | Err(error) => {
      eprintln!("git: {error}");
      return None;
    },
  };
  output.status.success().then_some(output.stdout)
}

fn report(reason: Reason, event: &str, base: &str, changed: &[u8]) {
  match reason {
    | Reason::EventAlwaysRuns => eprintln!("{event} では変更に関係なく走らせる"),
    | Reason::NoBase => eprintln!("{event} に比べられる base がないので走らせる"),
    | Reason::Changed | Reason::Unchanged => {
      let mut lines = Vec::new();
      let mut start = 0;
      for (end, byte) in changed.iter().enumerate() {
        if *byte == 0 {
          if relevant(changed, start, end) {
            lines.push(String::from_utf8_lossy(&changed[start..end]).into_owned());
          }
          start = end + 1;
        }
      }
      let files = if lines.is_empty() { "<none>".to_owned() } else { lines.join("\n") };
      eprintln!("Changed files since {base}:\n{files}");
    },
  }
}
