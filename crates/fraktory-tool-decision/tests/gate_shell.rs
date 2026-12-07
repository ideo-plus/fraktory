//! Compares the byte decisions of `gate.sh` with the shell commands that `gate.sh` ran before #54.
//!
//! Each property runs the old pipeline (`grep -E`, `sed`, `tail | cut`, `awk`) in the C locale, as TAKT runs the gate
//! with no `LANG`, and checks that the Rust function decides the same on the same input.

use std::{
  io::Write,
  process::{Command, Stdio},
};

use fraktory_tool_decision::gate::{failure_points_at_change, StderrPlan, TargetRule, TranslateDir};
use proptest::prelude::*;

const VERIFY_LEAN: &[u8] = b"  translate crates/fraktory-domain fraktory_domain \"${domain_start_from[@]}\"\n  translate crates/fraktory-tool-decision fraktory_tool_decision \"${tool_decision_start_from[@]}\"\n";

/// Runs `bash -c script` with `input` on standard input in the C locale, and returns standard output and whether it
/// exited with 0.
fn shell(script: &str, args: &[&str], input: &[u8]) -> (Vec<u8>, bool) {
  let mut child = Command::new("bash")
    .arg("-c")
    .arg(script)
    .arg("bash")
    .args(args)
    .env("LC_ALL", "C")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::inherit())
    .spawn()
    .expect("bash starts");
  child.stdin.take().expect("stdin is piped").write_all(input).expect("input is written");
  let output = child.wait_with_output().expect("bash finishes");
  (output.stdout, output.status.success())
}

fn path() -> impl Strategy<Value = String> {
  let component = proptest::sample::select(vec![
    "crates",
    "src",
    "verification",
    "lean",
    "leanx",
    "fraktory-domain",
    "fraktory-domainx",
    "fraktory-tool-decision",
    "x",
    "",
  ]);
  let suffix = proptest::sample::select(vec![".rs", ".qnt", ".rsx", "qnt", ".rs.md", ""]);
  (proptest::collection::vec(component, 1..5), suffix)
    .prop_map(|(parts, suffix)| format!("{}{suffix}", parts.join("/")))
}

fn joined(lines: &[String]) -> Vec<u8> {
  lines.iter().flat_map(|line| line.bytes().chain(*b"\n")).collect()
}

const RULES: [(TargetRule, &str); 4] = [
  (TargetRule::RustOrQuint, r"\.(rs|qnt)$"),
  (TargetRule::Qnt, r"\.qnt$"),
  (TargetRule::VerifiedByLean, "^(crates/fraktory-domain|crates/fraktory-tool-decision|verification/lean)/"),
  (TargetRule::ProductionRust, r"^crates/[^/]+/src/.*\.rs$"),
];

fn script_line() -> impl Strategy<Value = String> {
  proptest::sample::select(vec![
    "  translate crates/a a x",
    "  translate crates/b b",
    "  translate  crates/c c",
    "   translate crates/d d x",
    "translate crates/e e x",
    "  translate crates/f",
    "  translate ",
    "  translate x\ty z",
    "# translate <dir>",
  ])
  .prop_map(str::to_owned)
}

fn compiler_line() -> impl Strategy<Value = Vec<u8>> {
  proptest::sample::select(vec![
    "error: could not compile",
    "error[E0425]: cannot find value",
    "error[]: empty code",
    "error[e1]: lower case",
    "errorx: not a heading",
    "warning: unused",
    "  --> crates/a.rs:1:2",
    " --> crates/b.rs:3",
    "\t--> crates/a.rs:1:2",
    "  -->crates/a.rs",
    "thread 'main' panicked at crates/a.rs:1:1:",
    "panicked at crates/b.rs panicked at crates/a.rs:2",
    "panicked at ",
    "models/value_rules.qnt failed",
  ])
  .prop_map(|line| line.as_bytes().to_vec())
}

// NUL を除く。tail と cut の NUL の扱いは実装ごとに違い、cargo のログには現れない。
fn log_line() -> impl Strategy<Value = Vec<u8>> {
  prop_oneof![
    compiler_line(),
    proptest::collection::vec(any::<u8>().prop_filter("one line", |byte| *byte != b'\n' && *byte != 0), 0..400),
  ]
}

proptest! {
  #![proptest_config(ProptestConfig::with_cases(64))]

  #[test]
  fn target_rules_match_grep(lines in proptest::collection::vec(path(), 0..6)) {
    let changed = joined(&lines);
    for (rule, pattern) in RULES {
      let (_, matched) = shell("grep -qE \"$1\"", &[pattern], &changed);
      prop_assert_eq!(rule.any(&changed, VERIFY_LEAN), matched, "{:?} on {:?}", rule, lines);
    }
  }

  #[test]
  fn translate_dirs_match_sed(lines in proptest::collection::vec(script_line(), 0..5)) {
    let script = joined(&lines);
    let (dirs, _) = shell(r"sed -n 's|^  translate \([^ ]*\) .*|\1|p' | paste -sd'|' -", &[], &script);
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(dir) = TranslateDir::find(&script, from) {
      found.push(String::from_utf8(script[dir.start..dir.end].to_vec()).unwrap());
      from = dir.next;
    }
    let expected = String::from_utf8(dirs).unwrap();
    prop_assert_eq!(found.join("|"), expected.trim_end_matches('\n'));
    prop_assert_eq!(TranslateDir::readable(&script), !expected.trim_end_matches('\n').is_empty());
  }

  #[test]
  fn stderr_tail_matches_tail_and_cut(
    lines in proptest::collection::vec(log_line(), 0..60),
    trailing_newline in any::<bool>(),
  ) {
    let mut log: Vec<u8> = lines.join(&b'\n');
    if trailing_newline && !lines.is_empty() {
      log.push(b'\n');
    }
    let (expected, _) = shell("tail -n 40 | cut -c1-300", &[], &log);
    // gate.sh は空のログには tail を流さなかった（`[[ -s "$log" ]]`）。
    let expected = if log.is_empty() { Vec::new() } else { expected };
    let plan = StderrPlan::new(0, &log);
    let shown: Vec<u8> =
      plan.lines().iter().flat_map(|line| log[line.range()].iter().copied().chain(*b"\n")).collect();
    prop_assert_eq!(shown, expected);
  }

  #[test]
  fn failure_points_match_awk_and_grep(
    lines in proptest::collection::vec(compiler_line(), 0..12),
    changed in proptest::collection::vec(
      proptest::sample::select(vec!["crates/a.rs", "crates/b.rs", "models/value_rules.qnt", "models/x.qnt", "docs/a.md"]),
      0..4,
    ),
  ) {
    let log = lines.join(&b'\n');
    let changed: Vec<String> = changed.into_iter().map(str::to_owned).collect();
    let changed = joined(&changed);
    let dir = ScratchDir::new();
    let log_path = dir.0.join("log");
    std::fs::write(&log_path, &log).unwrap();
    let (_, points) = shell(OLD_FAILURE_POINTS, &[log_path.to_str().unwrap()], &changed);
    prop_assert_eq!(failure_points_at_change(&log, &changed), points);
  }
}

/// A scratch directory, removed when dropped (also when a property fails and returns early).
struct ScratchDir(std::path::PathBuf);

impl ScratchDir {
  fn new() -> Self {
    let dir = std::env::temp_dir().join(format!("fraktory-gate-shell-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    Self(dir)
  }
}

impl Drop for ScratchDir {
  fn drop(&mut self) {
    let _ = std::fs::remove_dir_all(&self.0);
  }
}

/// `failure_files` and `failure_points_at_change` of `gate.sh` before #54, reading the changed files from standard
/// input and the log from `$1`.
const OLD_FAILURE_POINTS: &str = r#"
log=$1
failure_files() {
  awk '/^error(\[[A-Z0-9]+\])?:/ { in_error = 1; next }
       /^warning/ { in_error = 0; next }
       in_error && /^ *--> / { sub(/^ *--> /, ""); print }' "$log"
  grep -o 'panicked at [^ ]*' "$log" | sed 's/^panicked at //' || true
}
failed=$(failure_files | cut -d: -f1 | sort -u)
while IFS= read -r file; do
  case "$file" in
    *.rs) grep -qxF "$file" <<<"$failed" && exit 0 ;;
    *.qnt) grep -qF "$(basename "$file")" "$log" && exit 0 ;;
  esac
done < <(grep -E '\.(rs|qnt)$' || true)
exit 1
"#;
