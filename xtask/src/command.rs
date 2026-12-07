//! Running `gh` and `git`.

use std::process::{Command, Stdio};

/// What a finished command wrote, and whether it succeeded.
pub(crate) struct Output {
  pub(crate) success: bool,
  pub(crate) text: String,
}

impl Output {
  /// The first line of the text, as `head -n 1` prints it.
  pub(crate) fn first_line(&self) -> &str {
    self.text.lines().next().unwrap_or("")
  }
}

/// Runs the program and captures its standard output. Its standard error goes to ours, as `$(...)` does in a shell.
pub(crate) fn stdout(program: &str, args: &[&str]) -> Output {
  match Command::new(program).args(args).stderr(Stdio::inherit()).output() {
    | Ok(output) => Output { success: output.status.success(), text: trim_newline(&output.stdout) },
    | Err(error) => {
      eprintln!("{program}: {error}");
      Output { success: false, text: String::new() }
    },
  }
}

/// Runs the program and captures its standard output followed by its standard error, as `$(... 2>&1)` does.
pub(crate) fn combined(program: &str, args: &[&str]) -> Output {
  match Command::new(program).args(args).output() {
    | Ok(output) => {
      let mut bytes = output.stdout;
      bytes.extend_from_slice(&output.stderr);
      Output { success: output.status.success(), text: trim_newline(&bytes) }
    },
    | Err(error) => Output { success: false, text: format!("{program}: {error}") },
  }
}

/// What a finished command wrote to its standard output and its standard error, kept apart.
pub(crate) struct Separate {
  pub(crate) success: bool,
  pub(crate) text: String,
  pub(crate) error: String,
}

/// Runs the program and captures its standard output and its standard error apart, so that a failure can be reported
/// without its message reaching our standard error on every retry.
pub(crate) fn separate(program: &str, args: &[&str]) -> Separate {
  match Command::new(program).args(args).output() {
    | Ok(output) => Separate {
      success: output.status.success(),
      text: trim_newline(&output.stdout),
      error: trim_newline(&output.stderr),
    },
    | Err(error) => Separate { success: false, text: String::new(), error: format!("{program}: {error}") },
  }
}

/// Decodes the output and drops the trailing newlines, as `$(...)` does.
fn trim_newline(bytes: &[u8]) -> String {
  String::from_utf8_lossy(bytes).trim_end_matches('\n').to_owned()
}
