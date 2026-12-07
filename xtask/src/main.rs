//! The tools of the Fraktory repository, run as `cargo xtask <command>`.
//!
//! This crate is the thin outer layer: it reads git, GitHub, and files, runs the checks, and acts on them. The decisions live in the
//! `fraktory-tool-decision` crate, which does no I/O. The layering is described in `docs/tooling.md`.

use std::{env, process::ExitCode};

mod command;
mod gate;
mod merge_pr;

const USAGE: &str =
  "usage: cargo xtask merge-pr [--dry-run] [<PR 番号>] | cargo xtask gate <red|rust|quint|qnt-mutants|lean|mutants>";

fn main() -> ExitCode {
  let mut args = env::args().skip(1);
  match args.next().as_deref() {
    | Some("merge-pr") => merge_pr::run(&args.collect::<Vec<_>>()),
    | Some("gate") => gate::run(&args.collect::<Vec<_>>()),
    | _ => {
      eprintln!("{USAGE}");
      ExitCode::from(2)
    },
  }
}
