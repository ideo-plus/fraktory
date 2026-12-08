//! Integration tests of `xtask mutate-model` with `quint` and `cargo` replaced by stubs on `PATH`.
//!
//! Each test makes a repository whose model holds slots (`SLOT1`, ...) that the mutants replace with words the stubs
//! read: `VIOLATE-<invariant>` makes `quint verify` report a violation, and `MBT-DIVERGE-<action>-<field>`,
//! `MBT-PARSE-<action>`, `MBT-UNREADABLE`, and `MBT-PASS` decide what the stub of `cargo test` prints. The stubs print
//! the headings that quint-connect 0.1.2 and the drivers print, so the command reads them as it reads the real ones.

use std::{
  env, fs,
  os::unix::fs::PermissionsExt,
  path::PathBuf,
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

  fn run(&self, args: &[&str]) -> Output {
    let path = format!("{}:{}", self.dir.join("bin").display(), env::var("PATH").unwrap_or_default());
    Command::new(env!("CARGO_BIN_EXE_xtask"))
      .args(args)
      .current_dir(&self.dir)
      .env("PATH", path)
      .env("GITHUB_ACTIONS", "true")
      .env_remove("FRAKTORY_HEAVY_QUEUE")
      .output()
      .expect("xtask runs")
  }
}

fn text(bytes: &[u8]) -> String {
  String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn mutants_rejected_at_the_declared_invariants_and_divergence_pass() {
  let repo = Repo::new("rejected", SPEC, &definition(&rejected_mutants()));
  let output = repo.run(&["mutate-model", "def.json"]);
  assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
  assert_eq!(
    text(&output.stdout),
    "action の出現回数（seed 42、32 本 × 16 手）:\n  init: 1\n  a: 1\n  b: 1\n\
     拒否できた: m1（違反 [i1]、MBT の食い違い a/f1）\n\
     拒否できた: m2（違反 [i1, i2]、MBT の食い違い b/f2）\n\
     拒否できた: m3（違反 []、MBT の食い違い a/parse）\n\
     自己検査: 対照1、1b、2、3、4 はどれも期待どおり「拒否できない」か「定義の誤り」と判定された\n"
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
