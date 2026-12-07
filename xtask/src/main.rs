//! The tools of the Fraktory repository, run as `cargo xtask <command>`.
//!
//! This crate is the thin outer layer: it reads git, GitHub, and files, runs the checks, and runs the tools. The
//! decisions live in the `fraktory-tool-decision` crate and the Quint to Lean translation in the `quint-lean` crate,
//! which do no I/O. The layering is described in `docs/tooling.md`.

use std::{env, process::ExitCode};

mod command;
mod gate;
mod merge_pr;
mod mutate_model;
mod quint_lean;
mod quint_verify;

const USAGE: &str =
  "usage: cargo xtask <merge-pr [--dry-run] [<PR 番号>] | gate <red|rust|quint|qnt-mutants|lean|mutants> | \
                     mutate-model <変異の定義の JSON>... | mutate-model-changes <イベント名> [<base>] | \
                     quint-lean <命令> | verify-model | quint-verify <quint verify の引数...>>";

fn main() -> ExitCode {
  let mut args = env::args().skip(1);
  match args.next().as_deref() {
    | Some("merge-pr") => merge_pr::run(&args.collect::<Vec<_>>()),
    | Some("gate") => gate::run(&args.collect::<Vec<_>>()),
    | Some("mutate-model") => mutate_model::run(&args.collect::<Vec<_>>()),
    | Some("mutate-model-changes") => mutate_model::run_changes(&args.collect::<Vec<_>>()),
    | Some("quint-lean") => quint_lean::run(&args.collect::<Vec<_>>()),
    | Some("verify-model") => quint_verify::run_verify_model(),
    | Some("quint-verify") => quint_verify::run(&args.collect::<Vec<_>>()),
    | _ => {
      eprintln!("{USAGE}");
      ExitCode::from(2)
    },
  }
}
