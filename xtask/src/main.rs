//! The tools of the Fraktory repository, run as `cargo xtask <command>`.
//!
//! This crate is the thin outer layer: it reads git, GitHub, and files, and runs the tools. The decisions live in the
//! `fraktory-tool-decision` crate and the Quint to Lean translation in the `quint-lean` crate, which do no I/O. The
//! layering is described in `docs/tooling.md`.

use std::{env, process::ExitCode};

mod command;
mod merge_pr;
mod quint_lean;

const USAGE: &str = "usage: cargo xtask <merge-pr [--dry-run] [<PR 番号>] | quint-lean <命令>>";

fn main() -> ExitCode {
  let mut args = env::args().skip(1);
  match args.next().as_deref() {
    | Some("merge-pr") => merge_pr::run(&args.collect::<Vec<_>>()),
    | Some("quint-lean") => quint_lean::run(&args.collect::<Vec<_>>()),
    | _ => {
      eprintln!("{USAGE}");
      ExitCode::from(2)
    },
  }
}
