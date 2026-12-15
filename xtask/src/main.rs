//! The tools of the Fraktory repository, run as `cargo xtask <command>`.
//!
//! This crate is the thin outer layer: it reads git, GitHub, and files, runs the checks, and runs the tools. The
//! decisions live in the `fraktory-tool-decision` crate and the Quint to Lean translation in the `quint-lean` crate,
//! which do no I/O. The layering is described in `docs/tooling.md`.

use std::{env, process::ExitCode};

mod bug_pr_mbt;
mod check;
mod ci;
mod command;
mod evidence;
mod gate;
mod ignored_tests;
mod lean_audit;
mod lean_lock;
mod merge_group_sweep;
mod merge_pr;
mod mutate_model;
mod quint_lean;
mod quint_verify;
mod requirements_trace_daily;
mod thread_fix_commits;
mod trivy;
mod weekly;
mod workflow_triggers;

const USAGE: &str = "usage: cargo xtask <check | \
                     formal-evidence [--base <ref>] [--pr-body-file <path>] [--since <ts> --created-at <ts>] | \
                     formal-evidence --merge-group-base <sha> | check-qnt-reserved [<dir>] | \
                     lean-audit [--file <path> | --controls] | lean-lock <コマンド> [<引数>...] | \
                     merge-pr [--dry-run] [<PR 番号>] | \
                     gate <red|rust|quint|qnt-mutants|lean|mutants> | \
                     mutate-model [--check-definitions] <変異の定義の JSON>... | \
                     mutate-model-changes <イベント名> [<base>] | \
                     quint-lean <命令> | verify-model | quint-verify <quint verify の引数...> | workflow-triggers | \
                     ci-checkout <pull-request|merge-group> <base> <head> | \
                     syn-check-guard [--root <ディレクトリ>] <イベント名> <PR の base> <マージキューの base> <push の前のコミット> <dispatch の base> | \
                     ci-time-margin <ジョブ名> <開始UNIX秒> <制限分数> [--now <現在UNIX秒>] | \
                     lean-changes <イベント名> <PR の base> <マージキューの base> <push の前のコミット> | \
                     veil-changes <イベント名> <PR の base> <マージキューの base> <push の前のコミット> | \
                     ci-gate <event> <workflow> <tests> <quint> <veil> <aislop> <lean> <qnt-mutants> | merge-group-pr <head ref> | \
                     merge-group-status <PR 解決の結果> <再評価の結果> <fix-commits の結果> <PR 番号> <head の SHA> <run の URL> | \
                     check-thread-fix-commits [--repo <owner/name>] --pr <PR番号> [--head <SHA>] [--require-sha-since <RFC3339-UTC>] | \
                     merge-group-sweep | \
                     check-ignored-tests [--root <ディレクトリ>] [--repo <owner/name>] [--allowlist <TSV>] [--annotate] | \
                     requirements-trace-daily [--root <ディレクトリ>] [--repo <owner/name>] [--run-url <URL>] [--dry-run] | \
                     bug-pr-mbt <triage|judge> --repo <owner/name> --since <RFC3339-UTC> [...] | \
                     trivy-summary <Trivy の JSON> <スキャンの名前> | \
                     trivy-summary --scan <スキャンの名前> <Trivy の JSON> <ステップ結果>... | \
                     weekly-changes <イベント名> <workflow の ref> <コミット> | \
                     veil-check <Quint の仕様> <不変条件> | weekly-issue>";

fn main() -> ExitCode {
  let mut args = env::args().skip(1);
  match args.next().as_deref() {
    | Some("check") => check::run(&args.collect::<Vec<_>>()),
    | Some("formal-evidence") => evidence::run_evidence(&args.collect::<Vec<_>>()),
    | Some("check-qnt-reserved") => evidence::run_check_reserved(&args.collect::<Vec<_>>()),
    | Some("lean-audit") => lean_audit::run(&args.collect::<Vec<_>>()),
    | Some("lean-lock") => lean_lock::run(&args.collect::<Vec<_>>()),
    | Some("merge-pr") => merge_pr::run(&args.collect::<Vec<_>>()),
    | Some("gate") => gate::run(&args.collect::<Vec<_>>()),
    | Some("mutate-model") => mutate_model::run(&args.collect::<Vec<_>>()),
    | Some("mutate-model-changes") => mutate_model::run_changes(&args.collect::<Vec<_>>()),
    | Some("quint-lean") => quint_lean::run(&args.collect::<Vec<_>>()),
    | Some("verify-model") => quint_verify::run_verify_model(),
    | Some("quint-verify") => quint_verify::run(&args.collect::<Vec<_>>()),
    | Some("workflow-triggers") => workflow_triggers::run(&args.collect::<Vec<_>>()),
    | Some("ci-checkout") => ci::run_checkout(&args.collect::<Vec<_>>()),
    | Some("syn-check-guard") => ci::run_syn_check_guard(&args.collect::<Vec<_>>()),
    | Some("ci-time-margin") => ci::run_time_margin(&args.collect::<Vec<_>>()),
    | Some("lean-changes") => ci::run_lean_changes(&args.collect::<Vec<_>>()),
    | Some("veil-changes") => ci::run_veil_changes(&args.collect::<Vec<_>>()),
    | Some("ci-gate") => ci::run_gate(&args.collect::<Vec<_>>()),
    | Some("merge-group-pr") => ci::run_queue_pr(&args.collect::<Vec<_>>()),
    | Some("merge-group-status") => ci::run_status(&args.collect::<Vec<_>>()),
    | Some("check-thread-fix-commits") => thread_fix_commits::run(&args.collect::<Vec<_>>()),
    | Some("merge-group-sweep") => merge_group_sweep::run(&args.collect::<Vec<_>>()),
    | Some("check-ignored-tests") => ignored_tests::run(&args.collect::<Vec<_>>()),
    | Some("requirements-trace-daily") => requirements_trace_daily::run(&args.collect::<Vec<_>>()),
    | Some("bug-pr-mbt") => bug_pr_mbt::run(&args.collect::<Vec<_>>()),
    | Some("trivy-summary") => trivy::run(&args.collect::<Vec<_>>()),
    | Some("weekly-changes") => weekly::run_changes(&args.collect::<Vec<_>>()),
    | Some("veil-check") => weekly::run_veil(&args.collect::<Vec<_>>()),
    | Some("weekly-issue") => weekly::run_issue(&args.collect::<Vec<_>>()),
    | _ => {
      eprintln!("{USAGE}");
      ExitCode::from(2)
    },
  }
}
