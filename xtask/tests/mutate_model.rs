//! Integration tests of `xtask mutate-model` with `quint` and `cargo` replaced by stubs on `PATH`.
//!
//! Each test makes a repository whose model holds slots (`SLOT1`, ...) that the mutants replace with words the stubs
//! read: `VIOLATE-<invariant>` makes `quint verify` report a violation, and `MBT-DIVERGE-<action>-<field>`,
//! `MBT-PARSE-<action>`, `MBT-UNREADABLE`, and `MBT-PASS` decide what the stub of `cargo test` prints. The stubs print
//! the headings that quint-connect 0.1.2 and the drivers print, so the command reads them as it reads the real ones.

use std::{
  collections::HashSet,
  env, fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

const QUINT: &str = r#"#!/bin/sh
cmd=$1; shift
case "$cmd" in
  run)
    out=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --out-itf) out=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    file=$(printf '%s' "$out" | sed 's/{seq}/0/')
    states=$(for a in $(sed -n 's/^ACTIONS \(.*\)$/\1/p' "$spec"); do printf '{"mbt::actionTaken":"%s"},' "$a"; done)
    printf '{"states":[%s]}' "${states%,}" >"$file" ;;
  typecheck)
    grep -q "TYPECHECK-FAIL" "$1" && { echo "[error] typecheck failed"; exit 1; }
    exit 0 ;;
  verify)
    inv=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --invariant) inv=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    grep -q "VIOLATE-$inv\b" "$spec" && { echo "[violation] Found an issue"; exit 1; }
    echo "[ok] No violation found" ;;
  *) echo "unknown quint call: $cmd" >&2; exit 2 ;;
esac
"#;

const CARGO: &str = r#"#!/bin/sh
word=$(grep -o 'MBT-[A-Za-z0-9_-]*' models/m.qnt | head -1)
case "$word" in
  ""|MBT-PASS) echo "test result: ok"; exit 0 ;;
  MBT-UNREADABLE) echo "thread panicked"; exit 101 ;;
  MBT-PARSE-*) echo "Error: driver parse failed: action=${word#MBT-PARSE-} Thing::parse(x)" >&2; exit 101 ;;
  MBT-VERBOSE-PARSE-*)
    printf '   [Step 2]\n   Action taken: b\n   Nondet picks:\n   + output: List("Specification and implementation states diverge", "-    f2: 1,")\n   Next state:\n   + f1: 0\n'
    printf '   [Step 3]\n   Action taken: %s\n   Nondet picks:\n   + kind: "timed_out"\n   Next state:\n' "${word#MBT-VERBOSE-PARSE-}"
    printf 'driver parse failed: action=%s unknown kind "timed_out"\n' "${word#MBT-VERBOSE-PARSE-}" >&2
    exit 101 ;;
  MBT-VERBOSE-DIVERGE-*)
    rest=${word#MBT-VERBOSE-DIVERGE-}
    printf '   [Step 2]\n   Action taken: b\n   Nondet picks:\n   + output: List("Specification and implementation states diverge", "-    f2: 1,")\n   Next state:\n   + f1: 0\n'
    printf '   [Step 3]\n   Action taken: %s\n   Nondet picks:\n   + x: 1\n   Next state:\n' "${rest%%-*}"
    printf 'Specification and implementation states diverge\n State {\n-    %s: 1,\n+    %s: 2,\n }\n' "${rest#*-}" "${rest#*-}" >&2
    exit 101 ;;
  MBT-DIVERGE-*)
    rest=${word#MBT-DIVERGE-}
    printf 'Action taken: init\nAction taken: %s\n' "${rest%%-*}"
    printf 'Specification and implementation states diverge\n State {\n-    %s: 1,\n+    %s: 2,\n }\n' "${rest#*-}" "${rest#*-}" >&2
    exit 101 ;;
esac
"#;

const SPEC: &str = "ACTIONS init a b\nSLOT1\nSLOT2\nSLOT3\nmatch match\n";

/// A repository to run the command in, with the stubs in `bin`.
struct Repo {
  dir: PathBuf,
}

impl Drop for Repo {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

fn mutant(slot: u8, to: &str, invariants: &[&str], action: &str, item: &str) -> String {
  let invariants: Vec<String> = invariants.iter().map(|name| format!("\"{name}\"")).collect();
  format!(
    r#"{{"id": "m{slot}", "replace": {{"from": "SLOT{slot}", "to": "{to}"}},
        "expect": {{"violated_invariants": [{}], "mbt": {{"action": "{action}", "item": "{item}"}}}}}}"#,
    invariants.join(", ")
  )
}

fn definition(mutants: &[String]) -> String {
  format!(
    r#"{{"spec": "models/m.qnt", "test": "t", "package": "p", "actions": ["init", "a", "b"],
        "invariants": ["i1", "i2"], "state_fields": ["f1", "f2"], "mutants": [{}]}}"#,
    mutants.join(", ")
  )
}

fn rejected_mutants() -> Vec<String> {
  vec![
    mutant(1, "VIOLATE-i1 MBT-DIVERGE-a-f1", &["i1"], "a", "f1"),
    mutant(2, "VIOLATE-i1 VIOLATE-i2 MBT-DIVERGE-b-f2", &["i1", "i2"], "b", "f2"),
    mutant(3, "MBT-PARSE-a", &[], "a", "parse"),
  ]
}

impl Repo {
  fn new(name: &str, spec: &str, definition: &str) -> Repo {
    let dir = env::temp_dir().join(format!("xtask-mutate-model-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for sub in ["models", "xtask", "bin"] {
      fs::create_dir_all(dir.join(sub)).expect("the directories are made");
    }
    fs::write(dir.join("models/m.qnt"), spec).expect("the model is written");
    fs::write(dir.join("xtask/Cargo.toml"), "").expect("the marker of the root is written");
    fs::write(dir.join("def.json"), definition).expect("the definition is written");
    for (stub, text) in [("quint", QUINT), ("cargo", CARGO)] {
      let path = dir.join("bin").join(stub);
      fs::write(&path, text).expect("the stub is written");
      fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("the stub is executable");
    }
    let git = Command::new("git").args(["init", "-q"]).current_dir(&dir).status().expect("git starts");
    assert!(git.success());
    Repo { dir }
  }

  fn cmd(&self, args: &[&str]) -> Command {
    let path = format!("{}:{}", self.dir.join("bin").display(), env::var("PATH").unwrap_or_default());
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xtask"));
    cmd
      .args(args)
      .current_dir(&self.dir)
      .env("PATH", path)
      .env_remove("CI")
      .env_remove("GITHUB_ACTIONS")
      .env_remove("FRAKTORY_HEAVY_QUEUE")
      .env_remove("HEAVY_QUEUE_HELD")
      .env_remove("FRAKTORY_APALACHE_SLOT")
      .env_remove("QUINT_VERIFY_TIMEOUT_SECS")
      .env_remove("QUINT_VERIFY_JOBS")
      .env_remove("QUINT_HOME")
      .env_remove("JVM_ARGS");
    cmd
  }

  fn run(&self, args: &[&str]) -> Output {
    let mut cmd = self.cmd(args);
    cmd.env("GITHUB_ACTIONS", "true");
    cmd.output().expect("xtask runs")
  }

  fn write_quint_stub(&self, body: &str) {
    let path = self.dir.join("bin/quint");
    fs::write(&path, body).expect("custom quint stub is written");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("custom quint stub is executable");
  }

  fn create_cached_home(&self) -> PathBuf {
    let home = self.dir.join("cached-home");
    let apalache_bin = home.join(".quint/apalache-dist-test/apalache/bin/apalache-mc");
    fs::create_dir_all(apalache_bin.parent().expect("parent")).expect("apalache dir created");
    fs::write(&apalache_bin, "#!/bin/sh\nexit 0\n").expect("apalache-mc created");
    fs::set_permissions(&apalache_bin, fs::Permissions::from_mode(0o755)).expect("apalache-mc executable");
    home
  }
}

fn text(bytes: &[u8]) -> String {
  String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn mutants_rejected_at_the_declared_invariants_and_divergence_pass() {
  let repo = Repo::new("rejected", SPEC, &definition(&rejected_mutants()));
  let expected_prefix = "action の出現回数（seed 42、32 本 × 16 手）:\n  init: 1\n  a: 1\n  b: 1\n\
     拒否できた: m1（違反 [i1]、MBT の食い違い a/f1）\n\
     拒否できた: m2（違反 [i1, i2]、MBT の食い違い b/f2）\n\
     拒否できた: m3（違反 []、MBT の食い違い a/parse）\n\
     自己検査: 対照1、1b、2、3、4 はどれも期待どおり「拒否できない」か「定義の誤り」と判定された\n";

  // Serial mode (QUINT_VERIFY_JOBS=1) preserves exact line-for-line output.
  let mut serial_cmd = repo.cmd(&["mutate-model", "def.json"]);
  serial_cmd.env("GITHUB_ACTIONS", "true").env("QUINT_VERIFY_JOBS", "1");
  let serial_output = serial_cmd.output().expect("xtask runs");
  assert_eq!(serial_output.status.code(), Some(0), "{}", text(&serial_output.stderr));
  assert_eq!(text(&serial_output.stdout), expected_prefix);

  // Parallel CI mode (default 3 jobs) preserves deterministic definition order and appends the summary line.
  let output = repo.run(&["mutate-model", "def.json"]);
  assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
  let stdout = text(&output.stdout);
  let rest = stdout.strip_prefix(expected_prefix).unwrap_or_else(|| panic!("unexpected stdout:\n{stdout}"));
  assert!(
    rest.starts_with("mutate-model: 並列数 3、変異 3 件・不変条件検査 6 件（") && rest.ends_with("s）\n"),
    "unexpected summary line: {rest:?}"
  );
}

#[test]
fn mutants_caught_for_another_reason_are_not_rejected() {
  let mutants = vec![
    mutant(1, "VIOLATE-i1 MBT-DIVERGE-a-f1", &["i1"], "a", "f2"),
    mutant(2, "VIOLATE-i1 VIOLATE-i2 MBT-DIVERGE-b-f2", &["i2", "i1", "i1"], "b", "f2"),
    mutant(3, "VIOLATE-i2 MBT-UNREADABLE", &["i2"], "a", "parse"),
  ];
  let repo = Repo::new("survivors", SPEC, &definition(&mutants));
  let output = repo.run(&["mutate-model", "def.json"]);
  assert_eq!(output.status.code(), Some(1));
  let stdout = text(&output.stdout);
  assert!(stdout.contains("拒否できない: m1（違反 [i1]、MBT の食い違い a/f1）\n"), "{stdout}");
  assert!(stdout.contains("拒否できない: m2（違反 [i1, i2]、MBT の食い違い b/f2）\n"), "{stdout}");
  assert!(stdout.contains("拒否できない: m3（違反 [i2]、MBT の食い違い なし）\n"), "{stdout}");
  assert_eq!(
    text(&output.stderr),
    "  MBT が a/f1 で食い違った（宣言は a/f2）\n\
     \x20 違反した不変条件 [i1, i2] が宣言 [i2, i1, i1] と一致しない\n\
     \x20 MBT は失敗したが、食い違った action と項目を出力から取り出せない\n\
     thread panicked\n\n\
     自己検査の失敗: 対照1（項目だけを替える）: 宣言を替えても「拒否できた」と判定された\n"
  );
}

#[test]
fn a_definition_without_a_parse_mutant_fails_the_self_check() {
  let repo = Repo::new("no-parse", SPEC, &definition(&rejected_mutants()[..2]));
  let output = repo.run(&["mutate-model", "def.json"]);
  assert_eq!(output.status.code(), Some(1));
  assert_eq!(text(&output.stderr), "自己検査の失敗: 対照1b: 項目 parse を宣言した変異がない\n");
}

#[test]
fn a_replacement_that_does_not_hit_once_is_a_wrong_definition() {
  let mut mutants = rejected_mutants();
  mutants[1] = mutants[1].replace("\"from\": \"SLOT2\"", "\"from\": \"match\"");
  let repo = Repo::new("twice", SPEC, &definition(&mutants));
  let output = repo.run(&["mutate-model", "def.json"]);
  assert_eq!(output.status.code(), Some(1));
  assert_eq!(text(&output.stdout), "");
  assert_eq!(
    text(&output.stderr),
    "変異の定義の誤り: replace.from \"match\" が 2 か所に当たる（ちょうど1か所でなければならない）\n"
  );
}

#[test]
fn an_item_outside_the_state_fields_is_a_wrong_definition() {
  let mut mutants = rejected_mutants();
  mutants[0] = mutants[0].replace("\"item\": \"f1\"", "\"item\": \"f9\"");
  let repo = Repo::new("item", SPEC, &definition(&mutants));
  let output = repo.run(&["mutate-model", "def.json"]);
  assert_eq!(output.status.code(), Some(1));
  assert_eq!(text(&output.stderr), "変異の定義の誤り: m1: 項目 f9 は state_fields にも parse にもない\n");
}

#[test]
fn usage_errors_exit_with_their_codes() {
  let repo = Repo::new("usage", SPEC, "{}");
  assert_eq!(repo.run(&["mutate-model"]).status.code(), Some(2));
  assert_eq!(repo.run(&["mutate-model-changes"]).status.code(), Some(1));
  assert_eq!(repo.run(&["mutate-model-changes", ""]).status.code(), Some(1));
}

#[test]
fn mutate_model_wraps_quint_verify_with_heavy_queue_when_local() {
  let repo = Repo::new("hq-wrap", SPEC, &definition(&rejected_mutants()));
  fs::write(repo.dir.join("def2.json"), definition(&rejected_mutants())).expect("second definition is written");
  let log = repo.dir.join("hq.log");
  let hq = repo.dir.join("bin/heavy-queue");
  fs::write(
    &hq,
    "#!/bin/sh\n\
     if [ -n \"${HEAVY_QUEUE_HELD:-}\" ]; then\n\
       printf 'held:%s\\n' \"$*\" >> \"$HQ_LOG\"\n\
     else\n\
       printf 'new:%s\\n' \"$*\" >> \"$HQ_LOG\"\n\
       export HEAVY_QUEUE_HELD=\"stub-apalache-ticket\"\n\
     fi\n\
     while [ $# -gt 0 ]; do\n\
       if [ \"$1\" = \"--\" ]; then shift; break; fi\n\
       shift\n\
     done\n\
     exec \"$@\"\n",
  )
  .expect("heavy-queue stub is written");
  fs::set_permissions(&hq, fs::Permissions::from_mode(0o755)).expect("heavy-queue stub is executable");
  let timeout_stub = repo.dir.join("bin/timeout");
  fs::write(&timeout_stub, "#!/bin/sh\nshift\nexec \"$@\"\n").expect("timeout stub is written");
  fs::set_permissions(&timeout_stub, fs::Permissions::from_mode(0o755)).expect("timeout stub is executable");

  // Use relative PATH and relative FRAKTORY_HEAVY_QUEUE to verify resolution before current_dir(copy).
  let path = format!("bin:{}", env::var("PATH").unwrap_or_default());
  let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
    .args(["mutate-model", "def.json", "def2.json"])
    .current_dir(&repo.dir)
    .env("PATH", path)
    .env("FRAKTORY_HEAVY_QUEUE", "bin/heavy-queue")
    .env("HQ_LOG", &log)
    .env_remove("CI")
    .env_remove("GITHUB_ACTIONS")
    .env_remove("HEAVY_QUEUE_HELD")
    .env_remove("FRAKTORY_APALACHE_SLOT")
    .env_remove("QUINT_VERIFY_TIMEOUT_SECS")
    .output()
    .expect("xtask runs");
  assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
  let calls = fs::read_to_string(&log).expect("hq log is written");
  let new_lines: Vec<&str> = calls.lines().filter(|line| line.starts_with("new:")).collect();
  let held_lines: Vec<&str> = calls.lines().filter(|line| line.starts_with("held:")).collect();
  assert_eq!(new_lines.len(), 1, "expected exactly 1 outer apalache ticket:\n{calls}");
  assert!(new_lines[0].starts_with("new:run --kind apalache -- "), "unexpected outer call: {}", new_lines[0]);
  assert_eq!(held_lines.len(), 12, "2 definitions x 3 mutants x 2 invariants:\n{calls}");
  for line in held_lines {
    assert!(line.starts_with("held:run --kind apalache -- "), "unexpected heavy-queue call: {line}");
    assert!(line.contains("quint verify --max-steps 5 --invariant "), "missing quint verify: {line}");
  }
}

#[test]
fn mutate_model_reports_timeout_reason_on_exit_code_124() {
  let repo = Repo::new("timeout-124", SPEC, &definition(&rejected_mutants()));
  let hq = repo.dir.join("bin/heavy-queue");
  fs::write(
    &hq,
    "#!/bin/sh\n\
     export HEAVY_QUEUE_HELD=\"stub-apalache-ticket\"\n\
     while [ $# -gt 0 ]; do\n\
       if [ \"$1\" = \"--\" ]; then shift; break; fi\n\
       shift\n\
     done\n\
     exec \"$@\"\n",
  )
  .expect("heavy-queue stub is written");
  fs::set_permissions(&hq, fs::Permissions::from_mode(0o755)).expect("heavy-queue stub is executable");
  let timeout_stub = repo.dir.join("bin/timeout");
  fs::write(&timeout_stub, "#!/bin/sh\nexit 124\n").expect("timeout stub is written");
  fs::set_permissions(&timeout_stub, fs::Permissions::from_mode(0o755)).expect("timeout stub is executable");

  let path = format!("{}:{}", repo.dir.join("bin").display(), env::var("PATH").unwrap_or_default());
  let output = Command::new(env!("CARGO_BIN_EXE_xtask"))
    .args(["mutate-model", "def.json"])
    .current_dir(&repo.dir)
    .env("PATH", path)
    .env("FRAKTORY_HEAVY_QUEUE", &hq)
    .env_remove("CI")
    .env_remove("GITHUB_ACTIONS")
    .env_remove("HEAVY_QUEUE_HELD")
    .env_remove("FRAKTORY_APALACHE_SLOT")
    .env_remove("QUINT_VERIFY_TIMEOUT_SECS")
    .output()
    .expect("xtask runs");
  assert_eq!(output.status.code(), Some(1));
  let stderr = text(&output.stderr);
  assert!(stderr.contains("300 秒の上限で時間切れになった（終了コード 124）"), "stderr: {stderr}");
}

#[test]
fn check_definitions_passes_valid_and_rejects_broken_from_or_typecheck() {
  // 1. Valid definition passes without invoking Apalache or MBT.
  let repo = Repo::new("check-def-ok", SPEC, &definition(&rejected_mutants()));
  let ok = repo.run(&["mutate-model", "--check-definitions", "def.json"]);
  assert_eq!(ok.status.code(), Some(0), "stderr: {}", text(&ok.stderr));
  assert!(text(&ok.stdout).contains("定義整合 OK: def.json（変異 3 件、quint typecheck 通過）"));

  // 2. replace.from matching 0 times is rejected.
  let zero_match = definition(&[r#"{"id": "m0", "replace": {"from": "NONEXISTENT_TOKEN", "to": "X"},
        "expect": {"violated_invariants": ["i1", "i2"], "mbt": {"action": "a", "item": "f1"}}}"#
    .to_owned()]);
  let repo_zero = Repo::new("check-def-zero", SPEC, &zero_match);
  let out_zero = repo_zero.run(&["mutate-model", "--check-definitions", "def.json"]);
  assert_ne!(out_zero.status.code(), Some(0));
  assert!(text(&out_zero.stderr).contains("0 か所に当たる"), "expected 0-match error, got: {}", text(&out_zero.stderr));

  // 3. replace.from matching 2+ times is rejected.
  let multi_match = definition(&[r#"{"id": "m2", "replace": {"from": "match", "to": "X"},
        "expect": {"violated_invariants": ["i1", "i2"], "mbt": {"action": "a", "item": "f1"}}}"#
    .to_owned()]);
  let repo_multi = Repo::new("check-def-multi", SPEC, &multi_match);
  let out_multi = repo_multi.run(&["mutate-model", "--check-definitions", "def.json"]);
  assert_ne!(out_multi.status.code(), Some(0));
  assert!(
    text(&out_multi.stderr).contains("2 か所に当たる"),
    "expected multi-match error, got: {}",
    text(&out_multi.stderr)
  );

  // 4. Mutant causing quint typecheck failure is rejected.
  let bad_type = definition(&[mutant(1, "TYPECHECK-FAIL", &["i1", "i2"], "a", "f1")]);
  let repo_type = Repo::new("check-def-type", SPEC, &bad_type);
  let out_type = repo_type.run(&["mutate-model", "--check-definitions", "def.json"]);
  assert_ne!(out_type.status.code(), Some(0));
  assert!(
    text(&out_type.stderr).contains("変異の写しが型検査に通らない"),
    "expected typecheck failure error, got: {}",
    text(&out_type.stderr)
  );
}

#[test]
fn check_definitions_auto_discovers_all_mutants_json_and_fails_on_broken_or_empty() {
  // 1. Empty models/ (no *.mutants.json) fails closed.
  let empty_repo = Repo::new("check-def-empty", SPEC, &definition(&rejected_mutants()));
  let out_empty = empty_repo.run(&["mutate-model", "--check-definitions"]);
  assert_ne!(out_empty.status.code(), Some(0));
  assert!(
    text(&out_empty.stderr).contains("models/ 配下に *.mutants.json が見つからない"),
    "expected fail-closed empty error, got: {}",
    text(&out_empty.stderr)
  );

  // 2. Valid *.mutants.json under models/ is auto-discovered and passes.
  let ok_repo = Repo::new("check-def-discover", SPEC, &definition(&rejected_mutants()));
  fs::write(ok_repo.dir.join("models/m.mutants.json"), definition(&rejected_mutants())).expect("write m.mutants.json");
  let out_ok = ok_repo.run(&["mutate-model", "--check-definitions"]);
  assert_eq!(out_ok.status.code(), Some(0), "stderr: {}", text(&out_ok.stderr));
  assert!(text(&out_ok.stdout).contains("定義整合 OK: models/m.mutants.json"));

  // 3. A newly added broken *.mutants.json in a nested directory is auto-discovered and rejected.
  fs::create_dir_all(ok_repo.dir.join("models/nested")).expect("mkdir nested");
  let broken = definition(&[mutant(1, "TYPECHECK-FAIL", &["i1", "i2"], "a", "f1")]);
  fs::write(ok_repo.dir.join("models/nested/new.mutants.json"), broken).expect("write broken");
  let out_broken = ok_repo.run(&["mutate-model", "--check-definitions"]);
  assert_ne!(out_broken.status.code(), Some(0));
  assert!(
    text(&out_broken.stderr).contains("変異の写しが型検査に通らない"),
    "expected auto-discovered broken file to fail, got: {}",
    text(&out_broken.stderr)
  );
}

#[test]
fn verify_max_steps_rejects_non_positive_and_accepts_positive_integer() {
  let valid = definition(&rejected_mutants()).replacen('{', "{\"verify_max_steps\": 1,", 1);
  let repo_ok = Repo::new("verify-max-steps-ok", SPEC, &valid);
  let out_ok = repo_ok.run(&["mutate-model", "--check-definitions", "def.json"]);
  assert_eq!(out_ok.status.code(), Some(0), "stderr: {}", text(&out_ok.stderr));

  for bad_value in ["0", "-1", "\"1\""] {
    let invalid = definition(&rejected_mutants()).replacen('{', &format!("{{\"verify_max_steps\": {bad_value},"), 1);
    let repo_bad = Repo::new("verify-max-steps-bad", SPEC, &invalid);
    let out_bad = repo_bad.run(&["mutate-model", "--check-definitions", "def.json"]);
    assert_ne!(out_bad.status.code(), Some(0));
    assert!(
      text(&out_bad.stderr).contains("verify_max_steps が正の整数でない"),
      "expected verify_max_steps error for {bad_value}, got: {}",
      text(&out_bad.stderr)
    );
  }
}

#[test]
fn nondet_picks_containing_markers_do_not_shadow_real_mbt_failure() {
  let mutants = vec![
    mutant(1, "VIOLATE-i1 VIOLATE-i2 MBT-VERBOSE-DIVERGE-a-f1", &["i1", "i2"], "a", "f1"),
    mutant(2, "VIOLATE-i1 MBT-VERBOSE-PARSE-a", &["i1"], "a", "parse"),
  ];
  let repo = Repo::new("nondet-picks-shadow", SPEC, &definition(&mutants));
  let output = repo.run(&["mutate-model", "def.json"]);
  assert_eq!(output.status.code(), Some(0), "stdout: {}\nstderr: {}", text(&output.stdout), text(&output.stderr));
  let stdout = text(&output.stdout);
  assert!(stdout.contains("拒否できた: m1（違反 [i1, i2]、MBT の食い違い a/f1）"), "stdout:\n{stdout}");
  assert!(stdout.contains("拒否できた: m2（違反 [i1]、MBT の食い違い a/parse）"), "stdout:\n{stdout}");
}

#[test]
fn github_actions_parallel_fails_when_one_mutant_survives_among_passing_mutants() {
  let mutants = vec![
    mutant(1, "VIOLATE-i1 MBT-DIVERGE-a-f1", &["i1"], "a", "f1"),
    // m2 declares i1 and i2, but only violates i1 (survived / mis-passed).
    mutant(2, "VIOLATE-i1 MBT-DIVERGE-b-f2", &["i1", "i2"], "b", "f2"),
    mutant(3, "MBT-PARSE-a", &[], "a", "parse"),
  ];
  let repo = Repo::new("ci-parallel-one-survivor", SPEC, &definition(&mutants));
  let home = repo.create_cached_home();
  let mut cmd = repo.cmd(&["mutate-model", "def.json"]);
  cmd.env("GITHUB_ACTIONS", "true").env("HOME", &home);
  let output = cmd.output().expect("xtask runs");
  assert_eq!(output.status.code(), Some(1), "stderr: {}", text(&output.stderr));
  let stdout = text(&output.stdout);
  let m1 = stdout.find("拒否できた: m1（違反 [i1]、MBT の食い違い a/f1）").expect("m1 line");
  let m2 = stdout.find("拒否できない: m2（違反 [i1]、MBT の食い違い b/f2）").expect("m2 line");
  let m3 = stdout.find("拒否できた: m3（違反 []、MBT の食い違い a/parse）").expect("m3 line");
  assert!(m1 < m2 && m2 < m3, "output must stay in deterministic definition order:\n{stdout}");
  let stderr = text(&output.stderr);
  assert!(stderr.contains("違反した不変条件 [i1] が宣言 [i1, i2] と一致しない"), "stderr:\n{stderr}");
}

#[test]
fn github_actions_parallel_fails_on_process_crash_signal_and_timeout_even_when_others_succeed() {
  let cases = [
    ("crash", "CRASH", "違反の報告なしに失敗した（終了コード 1）"),
    ("timeout", "TIMEOUT", "時間切れになった（終了コード 124）"),
    ("signal", "SIGNAL", "シグナル 9 で異常終了した"),
  ];

  for (name, mode, expected_err) in cases {
    let repo = Repo::new(&format!("ci-parallel-{name}"), SPEC, &definition(&rejected_mutants()));
    let home = repo.create_cached_home();
    repo.write_quint_stub(
      r#"#!/bin/sh
cmd=$1; shift
case "$cmd" in
  run)
    out=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --out-itf) out=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    file=$(printf '%s' "$out" | sed 's/{seq}/0/')
    states=$(for a in $(sed -n 's/^ACTIONS \(.*\)$/\1/p' "$spec"); do printf '{"mbt::actionTaken":"%s"},' "$a"; done)
    printf '{"states":[%s]}' "${states%,}" >"$file" ;;
  typecheck)
    exit 0 ;;
  verify)
    inv=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --invariant) inv=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    if grep -q "MBT-DIVERGE-b-f2" "$spec" && [ "$inv" = "i2" ]; then
      case "$FAIL_MODE" in
        CRASH) echo "unexpected apalache crash" >&2; exit 1 ;;
        TIMEOUT) echo "timed out" >&2; exit 124 ;;
        SIGNAL) echo "[violation] partial output before OOM"; kill -9 $$ ;;
      esac
    fi
    grep -q "VIOLATE-$inv\b" "$spec" && { echo "[violation] Found an issue"; exit 1; }
    echo "[ok] No violation found" ;;
  *) exit 2 ;;
esac
"#,
    );

    let mut cmd = repo.cmd(&["mutate-model", "def.json"]);
    cmd.env("GITHUB_ACTIONS", "true").env("HOME", &home).env("FAIL_MODE", mode);
    let output = cmd.output().expect("xtask runs");
    assert_eq!(output.status.code(), Some(1), "case {name} stderr: {}", text(&output.stderr));
    let stderr = text(&output.stderr);
    assert!(stderr.contains("m2: quint verify --invariant i2"), "case {name} stderr missing task id:\n{stderr}");
    assert!(stderr.contains(expected_err), "case {name} stderr missing {expected_err:?}:\n{stderr}");

    if mode == "SIGNAL" {
      let mut serial_cmd = repo.cmd(&["mutate-model", "def.json"]);
      serial_cmd.env("GITHUB_ACTIONS", "true").env("QUINT_VERIFY_JOBS", "1").env("HOME", &home).env("FAIL_MODE", mode);
      let serial_out = serial_cmd.output().expect("xtask runs");
      assert_eq!(serial_out.status.code(), Some(1), "serial signal stderr: {}", text(&serial_out.stderr));
      let serial_stderr = text(&serial_out.stderr);
      assert!(serial_stderr.contains(expected_err), "serial signal stderr missing {expected_err:?}:\n{serial_stderr}");
    }
  }
}

#[test]
fn local_environment_stays_serial_and_rejects_spoofed_ci_or_invalid_jobs() {
  let repo = Repo::new("local-serial-and-reject", SPEC, &definition(&rejected_mutants()));
  let log = repo.dir.join("hq.log");
  let hq = repo.dir.join("bin/heavy-queue");
  fs::write(
    &hq,
    "#!/bin/sh\n\
     if [ -n \"${HEAVY_QUEUE_HELD:-}\" ]; then\n\
       printf 'held:%s\\n' \"$*\" >> \"$HQ_LOG\"\n\
     else\n\
       printf 'new:%s\\n' \"$*\" >> \"$HQ_LOG\"\n\
       export HEAVY_QUEUE_HELD=\"stub-apalache-ticket\"\n\
     fi\n\
     while [ $# -gt 0 ]; do\n\
       if [ \"$1\" = \"--\" ]; then shift; break; fi\n\
       shift\n\
     done\n\
     exec \"$@\"\n",
  )
  .expect("heavy-queue stub");
  fs::set_permissions(&hq, fs::Permissions::from_mode(0o755)).expect("heavy-queue exec");
  let timeout_stub = repo.dir.join("bin/timeout");
  fs::write(&timeout_stub, "#!/bin/sh\nshift\nexec \"$@\"\n").expect("timeout stub");
  fs::set_permissions(&timeout_stub, fs::Permissions::from_mode(0o755)).expect("timeout exec");

  // 1. Local with QUINT_VERIFY_JOBS=3 must stay serial (1 outer ticket, no --server-endpoint).
  let mut local_cmd = repo.cmd(&["mutate-model", "def.json"]);
  local_cmd.env("FRAKTORY_HEAVY_QUEUE", &hq).env("HQ_LOG", &log).env("QUINT_VERIFY_JOBS", "3");
  let local_out = local_cmd.output().expect("xtask runs");
  assert_eq!(local_out.status.code(), Some(0), "stderr: {}", text(&local_out.stderr));
  let calls = fs::read_to_string(&log).expect("hq log");
  assert_eq!(calls.lines().filter(|l| l.starts_with("new:")).count(), 1, "log:\n{calls}");
  assert_eq!(calls.lines().filter(|l| l.starts_with("held:")).count(), 6, "log:\n{calls}");
  assert!(!calls.contains("--server-endpoint"), "local serial path must not use parallel endpoints:\n{calls}");

  // 2. Spoofed CI=1 or GITHUB_ACTIONS=false + CI=true must fail closed with exit code 2 without invoking heavy-queue.
  let _ = fs::remove_file(&log);
  for (ga, ci) in [(None, "1"), (Some("false"), "true")] {
    let mut spoof_cmd = repo.cmd(&["mutate-model", "def.json"]);
    spoof_cmd.env("FRAKTORY_HEAVY_QUEUE", &hq).env("HQ_LOG", &log).env("CI", ci).env("QUINT_VERIFY_JOBS", "3");
    if let Some(ga_val) = ga {
      spoof_cmd.env("GITHUB_ACTIONS", ga_val);
    }
    let spoof_out = spoof_cmd.output().expect("xtask runs");
    assert_eq!(spoof_out.status.code(), Some(2), "stderr: {}", text(&spoof_out.stderr));
    assert!(!log.exists(), "spoofed CI must not invoke heavy-queue");
  }

  // 3. Invalid QUINT_VERIFY_JOBS fails closed with exit code 2 both locally and in CI.
  for bad in ["0", "-1", "abc"] {
    let mut ci_cmd = repo.cmd(&["mutate-model", "def.json"]);
    ci_cmd.env("GITHUB_ACTIONS", "true").env("QUINT_VERIFY_JOBS", bad);
    assert_eq!(ci_cmd.output().expect("xtask runs").status.code(), Some(2), "bad CI jobs={bad}");

    let mut loc_cmd = repo.cmd(&["mutate-model", "def.json"]);
    loc_cmd.env("FRAKTORY_HEAVY_QUEUE", &hq).env("QUINT_VERIFY_JOBS", bad);
    assert_eq!(loc_cmd.output().expect("xtask runs").status.code(), Some(2), "bad local jobs={bad}");
  }
}

#[test]
fn github_actions_cache_miss_warms_up_serially_and_fails_closed_on_first_failure() {
  // 1. Cache miss success: task 0 (m1, i1) finishes before any other task starts.
  let miss_repo = Repo::new("ci-cache-miss-ok", SPEC, &definition(&rejected_mutants()));
  let empty_home = miss_repo.dir.join("empty-home");
  fs::create_dir_all(&empty_home).expect("empty home");
  let timeline = miss_repo.dir.join("timeline.log");
  miss_repo.write_quint_stub(
    r#"#!/bin/sh
cmd=$1; shift
case "$cmd" in
  run)
    out=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --out-itf) out=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    file=$(printf '%s' "$out" | sed 's/{seq}/0/')
    states=$(for a in $(sed -n 's/^ACTIONS \(.*\)$/\1/p' "$spec"); do printf '{"mbt::actionTaken":"%s"},' "$a"; done)
    printf '{"states":[%s]}' "${states%,}" >"$file" ;;
  typecheck) exit 0 ;;
  verify)
    inv=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --invariant) inv=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    tag="other"
    if grep -q "MBT-DIVERGE-a-f1" "$spec"; then tag="m1-$inv"; fi
    printf 'START:%s\n' "$tag" >> "$TIMELINE"
    if [ "$tag" = "m1-i1" ]; then sleep 0.2; fi
    printf 'END:%s\n' "$tag" >> "$TIMELINE"
    grep -q "VIOLATE-$inv\b" "$spec" && { echo "[violation] Found an issue"; exit 1; }
    echo "[ok] No violation found" ;;
  *) exit 2 ;;
esac
"#,
  );

  let mut miss_cmd = miss_repo.cmd(&["mutate-model", "def.json"]);
  miss_cmd.env("GITHUB_ACTIONS", "true").env("HOME", &empty_home).env("TIMELINE", &timeline);
  let miss_out = miss_cmd.output().expect("xtask runs");
  assert_eq!(miss_out.status.code(), Some(0), "stderr: {}", text(&miss_out.stderr));
  let log = fs::read_to_string(&timeline).expect("read timeline");
  let lines: Vec<&str> = log.lines().collect();
  assert_eq!(lines.first().copied(), Some("START:m1-i1"), "timeline:\n{log}");
  assert_eq!(lines.get(1).copied(), Some("END:m1-i1"), "first task must finish before fan-out:\n{log}");

  // 2. Cache miss first-task failure: Fail Closed immediately without launching subsequent tasks.
  let fail_repo = Repo::new("ci-cache-miss-fail", SPEC, &definition(&rejected_mutants()));
  let fail_home = fail_repo.dir.join("empty-home");
  fs::create_dir_all(&fail_home).expect("empty home");
  let calls_log = fail_repo.dir.join("verify-calls.log");
  fail_repo.write_quint_stub(
    r#"#!/bin/sh
cmd=$1; shift
case "$cmd" in
  run)
    out=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --out-itf) out=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    file=$(printf '%s' "$out" | sed 's/{seq}/0/')
    states=$(for a in $(sed -n 's/^ACTIONS \(.*\)$/\1/p' "$spec"); do printf '{"mbt::actionTaken":"%s"},' "$a"; done)
    printf '{"states":[%s]}' "${states%,}" >"$file" ;;
  typecheck) exit 0 ;;
  verify)
    printf 'verify-call\n' >> "$CALLS_LOG"
    echo "jar download failed" >&2
    exit 1 ;;
  *) exit 2 ;;
esac
"#,
  );

  let mut fail_cmd = fail_repo.cmd(&["mutate-model", "def.json"]);
  fail_cmd.env("GITHUB_ACTIONS", "true").env("HOME", &fail_home).env("CALLS_LOG", &calls_log);
  let fail_out = fail_cmd.output().expect("xtask runs");
  assert_eq!(fail_out.status.code(), Some(1), "stderr: {}", text(&fail_out.stderr));
  let verify_calls = fs::read_to_string(&calls_log).expect("read calls log").lines().count();
  assert_eq!(verify_calls, 1, "cache-miss warmup failure must not launch any subsequent verify tasks");

  // 3. Cache hit: tasks launch concurrently (>= 2 active simultaneously).
  let hit_repo = Repo::new("ci-cache-hit-parallel", SPEC, &definition(&rejected_mutants()));
  let cached_home = hit_repo.create_cached_home();
  let active_dir = hit_repo.dir.join("active");
  let max_file = hit_repo.dir.join("max-active.log");
  fs::create_dir_all(&active_dir).expect("active dir");
  hit_repo.write_quint_stub(
    r#"#!/bin/sh
cmd=$1; shift
case "$cmd" in
  run)
    out=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --out-itf) out=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    file=$(printf '%s' "$out" | sed 's/{seq}/0/')
    states=$(for a in $(sed -n 's/^ACTIONS \(.*\)$/\1/p' "$spec"); do printf '{"mbt::actionTaken":"%s"},' "$a"; done)
    printf '{"states":[%s]}' "${states%,}" >"$file" ;;
  typecheck) exit 0 ;;
  verify)
    inv=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --invariant) inv=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    slot="$ACTIVE_DIR/$$"
    mkdir "$slot"
    count=$(ls -1 "$ACTIVE_DIR" | wc -l | tr -d ' ')
    printf '%s\n' "$count" >> "$MAX_FILE"
    sleep 0.2
    rmdir "$slot"
    grep -q "VIOLATE-$inv\b" "$spec" && { echo "[violation] Found an issue"; exit 1; }
    echo "[ok] No violation found" ;;
  *) exit 2 ;;
esac
"#,
  );

  let mut hit_cmd = hit_repo.cmd(&["mutate-model", "def.json"]);
  hit_cmd
    .env("GITHUB_ACTIONS", "true")
    .env("HOME", &cached_home)
    .env("ACTIVE_DIR", &active_dir)
    .env("MAX_FILE", &max_file);
  let hit_out = hit_cmd.output().expect("xtask runs");
  assert_eq!(hit_out.status.code(), Some(0), "stderr: {}", text(&hit_out.stderr));
  let max_log = fs::read_to_string(&max_file).expect("read max-active");
  let max_concurrent = max_log.lines().filter_map(|line| line.trim().parse::<usize>().ok()).max().unwrap_or(0);
  assert!(
    max_concurrent >= 2,
    "expected concurrent execution (>=2) on cache hit, observed max={max_concurrent}\n{max_log}"
  );
}

#[test]
fn github_actions_parallel_isolates_ports_scratch_jvm_args_and_resolves_relative_quint_home() {
  let repo = Repo::new("ci-parallel-isolation", SPEC, &definition(&rejected_mutants()));
  let empty_home = repo.dir.join("empty-home");
  fs::create_dir_all(&empty_home).expect("empty home");
  let rel_cache = ".quint-cache";
  let apalache_bin = repo.dir.join(rel_cache).join("apalache-dist-test/apalache/bin/apalache-mc");
  fs::create_dir_all(apalache_bin.parent().expect("parent")).expect("apalache dir");
  fs::write(&apalache_bin, "#!/bin/sh\nexit 0\n").expect("apalache-mc");
  fs::set_permissions(&apalache_bin, fs::Permissions::from_mode(0o755)).expect("apalache-mc exec");

  let records_dir = repo.dir.join("records");
  fs::create_dir_all(&records_dir).expect("records dir");
  repo.write_quint_stub(
    r#"#!/bin/sh
set -eu
cmd=$1; shift
case "$cmd" in
  run)
    out=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in --out-itf) out=$2; shift 2 ;; --*) shift 2 ;; *) spec=$1; shift ;; esac
    done
    file=$(printf '%s' "$out" | sed 's/{seq}/0/')
    states=$(for a in $(sed -n 's/^ACTIONS \(.*\)$/\1/p' "$spec"); do printf '{"mbt::actionTaken":"%s"},' "$a"; done)
    printf '{"states":[%s]}' "${states%,}" >"$file" ;;
  typecheck) exit 0 ;;
  verify)
    inv=; endpoint=; spec=
    while [ $# -gt 0 ]; do
      case "$1" in
        --invariant) inv=$2; shift 2 ;;
        --server-endpoint) endpoint=$2; shift 2 ;;
        --*) shift 2 ;;
        *) spec=$1; shift ;;
      esac
    done
    mkdir -p _apalache-out
    printf 'artifact' > _apalache-out/run.txt
    printf 'tmp' > "$TMPDIR/run.txt"
    dir_name="${PWD##*/}"
    rec="$RECORDS_DIR/${dir_name}.record"
    printf 'PWD=%s\nTMPDIR=%s\nENDPOINT=%s\nJVM_ARGS=%s\nQUINT_HOME=%s\nSPEC=%s\n' \
      "$PWD" "$TMPDIR" "$endpoint" "${JVM_ARGS:-}" "${QUINT_HOME:-}" "$spec" > "$rec"
    grep -q "VIOLATE-$inv\b" "$spec" && { echo "[violation] Found an issue"; exit 1; }
    echo "[ok] No violation found" ;;
  *) exit 2 ;;
esac
"#,
  );

  let mut cmd = repo.cmd(&["mutate-model", "def.json"]);
  cmd
    .env("GITHUB_ACTIONS", "true")
    .env("HOME", &empty_home)
    .env("QUINT_HOME", rel_cache)
    .env("RECORDS_DIR", &records_dir);
  let out = cmd.output().expect("xtask runs");
  assert_eq!(out.status.code(), Some(0), "stderr: {}", text(&out.stderr));

  let expected_qh = repo.dir.join(rel_cache);
  let expected_qh_str = expected_qh.to_string_lossy();
  let expected_qh_norm = expected_qh_str.strip_prefix("/private").unwrap_or(&expected_qh_str);

  let mut pwds = HashSet::new();
  let mut tmpdirs = HashSet::new();
  let mut endpoints = HashSet::new();
  let mut specs = HashSet::new();
  let mut count = 0usize;

  for entry in fs::read_dir(&records_dir).expect("read records") {
    let content = fs::read_to_string(entry.expect("entry").path()).expect("read record");
    count += 1;
    let mut pwd = String::new();
    let mut tmpdir = String::new();
    let mut endpoint = String::new();
    let mut jvm_args = String::new();
    let mut quint_home = String::new();
    let mut spec = String::new();
    for line in content.lines() {
      if let Some(v) = line.strip_prefix("PWD=") {
        pwd = v.to_owned();
      } else if let Some(v) = line.strip_prefix("TMPDIR=") {
        tmpdir = v.to_owned();
      } else if let Some(v) = line.strip_prefix("ENDPOINT=") {
        endpoint = v.to_owned();
      } else if let Some(v) = line.strip_prefix("JVM_ARGS=") {
        jvm_args = v.to_owned();
      } else if let Some(v) = line.strip_prefix("QUINT_HOME=") {
        quint_home = v.to_owned();
      } else if let Some(v) = line.strip_prefix("SPEC=") {
        spec = v.to_owned();
      }
    }
    assert!(!pwd.is_empty() && Path::new(&pwd) != repo.dir, "PWD must be isolated scratch: {pwd}");
    assert!(!Path::new(&pwd).exists(), "scratch dir must be cleaned up after exit: {pwd}");
    let norm_pwd = pwd.strip_prefix("/private").unwrap_or(&pwd);
    let norm_tmpdir = tmpdir.strip_prefix("/private").unwrap_or(&tmpdir);
    assert_eq!(Path::new(norm_tmpdir), Path::new(norm_pwd).join("tmp"), "TMPDIR must be <scratch>/tmp");
    assert!(endpoint.starts_with("127.0.0.1:"), "expected 127.0.0.1:<port>, got {endpoint}");
    assert!(jvm_args.contains("-Xmx2560m"), "expected -Xmx2560m in JVM_ARGS, got {jvm_args:?}");
    assert!(Path::new(&quint_home).is_absolute(), "QUINT_HOME must be absolute, got {quint_home}");
    let norm_qh = quint_home.strip_prefix("/private").unwrap_or(&quint_home);
    assert_eq!(norm_qh, expected_qh_norm, "QUINT_HOME must resolve relative to launch cwd");
    assert!(Path::new(&spec).is_absolute(), "spec path must be absolute, got {spec}");
    assert!(!Path::new(&spec).exists(), "mutated repo copy spec must be cleaned up after exit: {spec}");
    pwds.insert(pwd);
    tmpdirs.insert(tmpdir);
    endpoints.insert(endpoint);
    specs.insert(spec);
  }

  assert_eq!(count, 6, "expected 6 verify tasks (3 mutants x 2 invariants)");
  assert_eq!(pwds.len(), 6, "all 6 tasks must have distinct PWDs");
  assert_eq!(tmpdirs.len(), 6, "all 6 tasks must have distinct TMPDIRs");
  assert_eq!(endpoints.len(), 6, "all 6 tasks must have distinct ports, got {endpoints:?}");
  assert_eq!(specs.len(), 3, "all 3 mutants must use distinct mutated .qnt paths, got {specs:?}");
  assert!(!repo.dir.join("_apalache-out").exists(), "repo root must not contain _apalache-out");

  // Existing JVM_ARGS with -Xmx must be respected.
  let _ = fs::remove_dir_all(&records_dir);
  fs::create_dir_all(&records_dir).expect("recreate records dir");
  let mut custom_jvm_cmd = repo.cmd(&["mutate-model", "def.json"]);
  custom_jvm_cmd
    .env("GITHUB_ACTIONS", "true")
    .env("HOME", &empty_home)
    .env("QUINT_HOME", rel_cache)
    .env("JVM_ARGS", "-Xmx4096m")
    .env("RECORDS_DIR", &records_dir);
  let custom_out = custom_jvm_cmd.output().expect("xtask runs");
  assert_eq!(custom_out.status.code(), Some(0), "stderr: {}", text(&custom_out.stderr));
  for entry in fs::read_dir(&records_dir).expect("read records") {
    let content = fs::read_to_string(entry.expect("entry").path()).expect("read record");
    assert!(content.contains("JVM_ARGS=-Xmx4096m\n"), "existing JVM_ARGS -Xmx must be respected:\n{content}");
  }
}
