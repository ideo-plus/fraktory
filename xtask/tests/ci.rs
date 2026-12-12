//! Compares the commands that the `run:` steps call with the `run:` scripts they replaced (main at 444fa33).
//!
//! Each test runs the former script with `bash --noprofile --norc -eo pipefail`, as GitHub Actions runs a `run:`
//! step, and the command on the same inputs, and compares what they print, write to `$GITHUB_OUTPUT`, and exit with.
//! The failure branches, which a green run of CI never takes, are among the inputs.

use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

/// `ci.yml`, step `Verify pull request test merge parents` (with first-parent advance tolerance for Issue #108).
const TEST_MERGE: &str = r#"checkout_sha=$(git rev-parse --verify HEAD)
# The commit header still contains both parent IDs in a shallow checkout.
parents=$(git cat-file commit "$checkout_sha" | awk '
  /^$/ { body = 1 }
  !body && /^parent / { print $2 }
')
printf 'Checkout SHA: %s\nCheckout parents:\n%s\nEvent base SHA: %s\nEvent head SHA: %s\n' \
  "$checkout_sha" "$parents" "$BASE_SHA" "$HEAD_SHA"
actual_base=$(head -n 1 <<< "$parents")
parent_count=$(printf '%s\n' "$parents" | awk 'NF { n++ } END { print n + 0 }')
actual_head=$(sed -n '2p' <<< "$parents")
base_ok=false
if [[ -n "$BASE_SHA" && -n "$actual_base" ]]; then
  if [[ "$actual_base" == "$BASE_SHA" ]]; then
    base_ok=true
  elif base_first_parents=$(git rev-list --first-parent "$actual_base" 2>/dev/null) \
    && grep -qx "$BASE_SHA" <<< "$base_first_parents"; then
    base_ok=true
  fi
fi
if [[ -z "$BASE_SHA" || -z "$HEAD_SHA" || "$parent_count" -ne 2 || "$actual_head" != "$HEAD_SHA" || "$base_ok" != true ]]; then
  printf '::error::The checkout is not a test merge of the event base and head (actual_base=%s, event_base=%s, event_head=%s).\n' \
    "${actual_base:-<missing>}" "${BASE_SHA:-<missing>}" "${HEAD_SHA:-<missing>}"
  exit 1
fi
"#;

/// `ci.yml`, step `Verify merge group head` (with first-parent chain verification).
const GROUP_HEAD: &str = r#"checkout_sha=$(git rev-parse --verify HEAD)
parents=$(git cat-file commit "$checkout_sha" | awk '
  /^$/ { body = 1 }
  !body && /^parent / { print $2 }
')
printf 'Checkout SHA: %s\nCheckout parents:\n%s\nEvent base SHA: %s\nEvent head SHA: %s\n' \
  "$checkout_sha" "$parents" "$BASE_SHA" "$HEAD_SHA"
if [[ -z "$HEAD_SHA" || "$checkout_sha" != "$HEAD_SHA" ]]; then
  echo '::error::The checkout is not the merge group head.'
  exit 1
fi
first_parents=$(git rev-list --first-parent --skip=1 "$checkout_sha")
printf 'First parent: %s\n' "$(head -n 1 <<< "$first_parents")"
if [[ -z "$BASE_SHA" ]] || ! grep -qx "$BASE_SHA" <<< "$first_parents"; then
  echo '::error::The merge group base is not on the first-parent chain of the merge group head.'
  exit 1
fi
"#;

/// `ci.yml`, step `Detect changes to the verified code and tools`.
const LEAN_CHANGES: &str = r#"case "$EVENT_NAME" in
  pull_request) base=$PR_BASE ;;
  merge_group) base=$MERGE_GROUP_BASE ;;
  push) base=$PUSH_BEFORE ;;
  *) base= ;;
esac
if [[ -z "$base" || "$base" =~ ^0+$ ]] || ! git cat-file -e "$base^{commit}" 2>/dev/null; then
  echo "No comparable base for $EVENT_NAME; running the Lean checks."
  changed=true
else
  files=$(git diff --name-only "$base" HEAD -- \
    crates/fraktory-domain/src crates/fraktory-domain/Cargo.toml \
    crates/fraktory-tool-decision/src crates/fraktory-tool-decision/Cargo.toml \
    verification/lean mise.toml scripts/verify-lean.sh \
    models crates/quint-lean xtask .github/actions/quint-evaluator \
    .github/workflows/ci.yml .github/workflows/main-pr-ci.yml)
  printf 'Changed files since %s:\n%s\n' "$base" "${files:-<none>}"
  if [[ -n "$files" ]]; then changed=true; else changed=false; fi
fi
printf 'changed=%s\n' "$changed" >> "$GITHUB_OUTPUT"
"#;

/// `main-pr-ci.yml`, step `Require CI success`.
const GATE: &str = r#"qnt_ok=false
if [[ "$QNT_MUTANTS_RESULT" == success ]] || [[ "$EVENT_NAME" == merge_group && -z "$QNT_MUTANTS_RESULT" ]]; then
  qnt_ok=true
fi
if [[ "$CI_RESULT" != success || "$CHECK_RESULT" != success || "$QUINT_RESULT" != success \
  || "$VEIL_RESULT" != success || "$AISLOP_RESULT" != success || "$LEAN_RESULT" != success || "$qnt_ok" != true ]]; then
  printf 'Required CI returned event=%s, workflow=%s, tests=%s, quint=%s, veil=%s, aislop=%s, lean=%s, qnt-mutants=%s\n' \
    "${EVENT_NAME:-<missing>}" "${CI_RESULT:-<missing>}" "${CHECK_RESULT:-<missing>}" \
    "${QUINT_RESULT:-<missing>}" "${VEIL_RESULT:-<missing>}" \
    "${AISLOP_RESULT:-<missing>}" "${LEAN_RESULT:-<missing>}" "${QNT_MUTANTS_RESULT:-<missing>}" >&2
  exit 1
fi
"#;

/// `review-thread-resolution.yml`, step `Parse PR number from the merge group ref`.
const QUEUE_PR: &str = r#"if [[ ! "$HEAD_REF" =~ ^refs/heads/gh-readonly-queue/main/pr-([0-9]+)-[0-9a-f]+$ ]]; then
  printf '::error::Unexpected merge group ref: %s\n' "$HEAD_REF"
  exit 1
fi
echo "number=${BASH_REMATCH[1]}" >> "$GITHUB_OUTPUT"
"#;

/// `review-thread-resolution.yml`, step `Publish Check unresolved comments on the merge group head`.
const STATUS: &str = r#"if [[ "$PR_RESULT" == success && "$REVIEW_RESULT" == success && "$FIX_COMMITS_RESULT" == success ]]; then
  state=success
  description="PR #${PR_NUMBER} has no unresolved review state."
elif [[ "$PR_RESULT" != success ]]; then
  state=failure
  description="PR #${PR_NUMBER:-?} merge-group PR resolution returned ${PR_RESULT:-<missing>}."
elif [[ "$REVIEW_RESULT" != success ]]; then
  state=failure
  description="PR #${PR_NUMBER:-?} review-state check returned ${REVIEW_RESULT:-<missing>}."
else
  state=failure
  description="PR #${PR_NUMBER:-?} resolved threads cite fixes not pushed before the head: ${FIX_COMMITS_RESULT:-<missing>}."
fi
gh api --method POST "repos/$GITHUB_REPOSITORY/statuses/$HEAD_SHA" \
  -f state="$state" \
  -f context='Check unresolved comments' \
  -f description="$description" \
  -f target_url="$RUN_URL" >/dev/null
printf 'Published %s on %s\n' "$state" "$HEAD_SHA"
"#;

/// A `gh` that records its arguments, one per line, and fails when `GH_FAIL` is set.
const GH: &str = "#!/bin/sh\nprintf '%s\\n' \"$@\" >> \"$GH_LOG\"\n[ -z \"$GH_FAIL\" ]\n";

struct Dir(PathBuf);

impl Dir {
  fn new(name: &str) -> Self {
    let dir = std::env::temp_dir().join(format!("xtask-ci-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temporary directory");
    Self(dir)
  }
}

impl Drop for Dir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

/// What a run printed and wrote: standard output, standard error, `$GITHUB_OUTPUT`, the arguments of `gh`, and
/// whether it succeeded.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
  stdout: String,
  stderr: String,
  github_output: String,
  gh: String,
  success: bool,
}

fn seen(dir: &Path, output: &Output) -> Seen {
  let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap_or_default();
  let seen = Seen {
    stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
    stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    github_output: read("github_output"),
    gh: read("gh.log"),
    success: output.status.success(),
  };
  let _ = fs::remove_file(dir.join("github_output"));
  let _ = fs::remove_file(dir.join("gh.log"));
  seen
}

fn prepare(command: &mut Command, dir: &Path, work: &Path, env: &[(&str, &str)]) {
  let bin = dir.join("bin");
  command
    .current_dir(work)
    .env("GITHUB_OUTPUT", dir.join("github_output"))
    .env("GH_LOG", dir.join("gh.log"))
    .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
  for (key, value) in env {
    command.env(key, value);
  }
}

fn old(dir: &Path, work: &Path, script: &str, env: &[(&str, &str)]) -> Seen {
  let mut command = Command::new("bash");
  command.args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script]);
  prepare(&mut command, dir, work, env);
  let output = command.output().expect("bash runs");
  seen(dir, &output)
}

fn new(dir: &Path, work: &Path, args: &[&str], env: &[(&str, &str)]) -> Seen {
  let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
  command.args(args);
  prepare(&mut command, dir, work, env);
  let output = command.output().expect("xtask runs");
  seen(dir, &output)
}

fn install_gh(dir: &Path) {
  let bin = dir.join("bin");
  fs::create_dir_all(&bin).expect("bin");
  fs::write(bin.join("gh"), GH).expect("gh is written");
  fs::set_permissions(bin.join("gh"), fs::Permissions::from_mode(0o755)).expect("gh is executable");
}

fn git(work: &Path, args: &[&str]) -> String {
  let output = Command::new("git").args(args).current_dir(work).output().expect("git runs");
  assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
  String::from_utf8_lossy(&output.stdout).trim_end().to_owned()
}

fn repository(dir: &Path) -> PathBuf {
  let work = dir.join("work");
  fs::create_dir_all(&work).expect("work");
  git(&work, &["init", "-q", "-b", "main"]);
  git(&work, &["config", "user.email", "test@example.com"]);
  git(&work, &["config", "user.name", "test"]);
  git(&work, &["config", "commit.gpgsign", "false"]);
  work
}

fn commit_file(work: &Path, path: &str, text: &str) -> String {
  let file = work.join(path);
  fs::create_dir_all(file.parent().expect("parent")).expect("directories");
  fs::write(&file, text).expect("file is written");
  git(work, &["add", "-A"]);
  git(work, &["commit", "-q", "-m", path]);
  git(work, &["rev-parse", "HEAD"])
}

/// A commit with the given parents and the tree of the first.
fn commit_with(work: &Path, parents: &[&str]) -> String {
  let mut args = vec!["commit-tree".to_owned(), format!("{}^{{tree}}", parents[0])];
  for parent in parents {
    args.extend(["-p".to_owned(), (*parent).to_owned()]);
  }
  args.extend(["-m".to_owned(), "merge\n\nparent X".to_owned()]);
  git(work, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn the_checkout_checks_decide_and_print_as_before() {
  let dir = Dir::new("checkout");
  let work = repository(&dir.0);
  let base = commit_file(&work, "a.txt", "a");
  git(&work, &["checkout", "-q", "-b", "topic"]);
  let head = commit_file(&work, "b.txt", "b");
  let merge = commit_with(&work, &[&base, &head]);
  let swapped = commit_with(&work, &[&head, &base]);
  let octopus = commit_with(&work, &[&base, &head, &merge]);
  let commits = [merge.as_str(), swapped.as_str(), octopus.as_str(), head.as_str(), base.as_str()];
  let shas = ["", base.as_str(), head.as_str(), merge.as_str()];
  let mut compared = 0;
  for checkout in commits {
    git(&work, &["checkout", "-q", "--detach", checkout]);
    for event_base in shas {
      for event_head in shas {
        let env = [("BASE_SHA", event_base), ("HEAD_SHA", event_head)];
        assert_eq!(
          new(&dir.0, &work, &["ci-checkout", "pull-request", event_base, event_head], &env),
          old(&dir.0, &work, TEST_MERGE, &env),
          "pull request: checkout {checkout} base {event_base:?} head {event_head:?}"
        );
        assert_eq!(
          new(&dir.0, &work, &["ci-checkout", "merge-group", event_base, event_head], &env),
          old(&dir.0, &work, GROUP_HEAD, &env),
          "merge group: checkout {checkout} base {event_base:?} head {event_head:?}"
        );
        compared += 2;
      }
    }
  }
  assert_eq!(compared, 160);
}

#[test]
fn the_lean_change_detection_decides_and_prints_as_before() {
  let dir = Dir::new("lean");
  let work = repository(&dir.0);
  for path in ["docs/a.md", "crates/fraktory-domain/src/lib.rs", "crates/fraktory-domain/tests/t.rs", "models/m.qnt"] {
    commit_file(&work, path, "base");
  }
  let base = git(&work, &["rev-parse", "HEAD"]);
  let changes: [&[&str]; 5] = [
    &[],
    &["docs/a.md", "crates/fraktory-domain/tests/t.rs", "verification/leanx/a.lean", "mise.tomlx"],
    &["crates/fraktory-domain/src/lib.rs"],
    &["xtask/src/main.rs", "docs/b.md", ".github/workflows/main-pr-ci.yml"],
    &["verification/lean/A.lean"],
  ];
  let zeros = "0000000000000000000000000000000000000000";
  let missing = "1111111111111111111111111111111111111111";
  let mut compared = 0;
  for change in changes {
    git(&work, &["checkout", "-q", "--detach", &base]);
    for path in change {
      commit_file(&work, path, "changed");
    }
    for event in ["pull_request", "merge_group", "push", "schedule", "workflow_dispatch"] {
      for event_base in ["", zeros, missing, base.as_str()] {
        let env = [
          ("EVENT_NAME", event),
          ("PR_BASE", if event == "pull_request" { event_base } else { "" }),
          ("MERGE_GROUP_BASE", if event == "merge_group" { event_base } else { "" }),
          ("PUSH_BEFORE", if event == "push" { event_base } else { "" }),
        ];
        let args = ["lean-changes", env[0].1, env[1].1, env[2].1, env[3].1];
        assert_eq!(
          new(&dir.0, &work, &args, &env),
          old(&dir.0, &work, LEAN_CHANGES, &env),
          "{event} base {event_base:?} changes {change:?}"
        );
        compared += 1;
      }
    }
  }
  assert_eq!(compared, 100);
}

#[test]
fn new_crates_tools_and_manifests_trigger_lean_checks() {
  let dir = Dir::new("lean-coverage");
  let work = repository(&dir.0);
  commit_file(&work, "docs/a.md", "base");
  let base = git(&work, &["rev-parse", "HEAD"]);

  for relevant_path in [
    "crates/new-crate/src/lib.rs",
    "crates/new-crate/Cargo.toml",
    "tools/req-trace/src/main.rs",
    "tools/req-trace/Cargo.toml",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "docs/lean-allowlist.tsv",
  ] {
    git(&work, &["checkout", "-q", "--detach", &base]);
    commit_file(&work, relevant_path, "changed");
    let seen = new(&dir.0, &work, &["lean-changes", "pull_request", &base, "", ""], &[]);
    assert!(seen.success, "{relevant_path}: {}", seen.stderr);
    assert_eq!(seen.github_output, "changed=true\n", "{relevant_path} should trigger Lean checks");
  }

  for irrelevant_path in ["crates/new-crate/tests/it.rs", "tools/req-trace/tests/it.rs", "docs/tooling.md"] {
    git(&work, &["checkout", "-q", "--detach", &base]);
    commit_file(&work, irrelevant_path, "changed");
    let seen = new(&dir.0, &work, &["lean-changes", "pull_request", &base, "", ""], &[]);
    assert!(seen.success, "{irrelevant_path}: {}", seen.stderr);
    assert_eq!(seen.github_output, "changed=false\n", "{irrelevant_path} should not trigger Lean checks");
  }
}

#[test]
fn a_file_moved_out_of_a_relevant_directory_still_runs_the_lean_checks() {
  let dir = Dir::new("rename");
  let work = repository(&dir.0);
  commit_file(&work, "docs/a.md", "a");
  let base = commit_file(&work, "models/m.qnt", "base");
  git(&work, &["mv", "models/m.qnt", "docs/m.qnt"]);
  git(&work, &["commit", "-q", "-m", "move"]);
  let env = [("EVENT_NAME", "pull_request"), ("PR_BASE", base.as_str()), ("MERGE_GROUP_BASE", ""), ("PUSH_BEFORE", "")];
  let before = old(&dir.0, &work, LEAN_CHANGES, &env);
  let after = new(&dir.0, &work, &["lean-changes", "pull_request", &base, "", ""], &env);
  assert_eq!(before.github_output, "changed=true\n");
  assert_eq!(after, before);
}

#[test]
fn the_gate_decides_and_prints_as_before() {
  let dir = Dir::new("gate");
  let results = ["success", "failure", "cancelled", "skipped", ""];
  let mut compared = 0;
  for event in ["pull_request", "merge_group"] {
    for (index, ci) in results.iter().enumerate() {
      for check in results {
        for aislop in results {
          let quint = results[(index + 2) % results.len()];
          let veil = results[(index + 3) % results.len()];
          let lean = results[(index + 1) % results.len()];
          for qnt_mutants in ["success", results[index]] {
            let env = [
              ("EVENT_NAME", event),
              ("CI_RESULT", *ci),
              ("CHECK_RESULT", check),
              ("QUINT_RESULT", quint),
              ("VEIL_RESULT", veil),
              ("AISLOP_RESULT", aislop),
              ("LEAN_RESULT", lean),
              ("QNT_MUTANTS_RESULT", qnt_mutants),
            ];
            let args = ["ci-gate", event, ci, check, quint, veil, aislop, lean, qnt_mutants];
            assert_eq!(new(&dir.0, &dir.0, &args, &env), old(&dir.0, &dir.0, GATE, &env), "{env:?}");
            compared += 1;
          }
        }
      }
    }
  }
  assert_eq!(compared, 500);

  let pr_all = [
    ("EVENT_NAME", "pull_request"),
    ("CI_RESULT", "success"),
    ("CHECK_RESULT", "success"),
    ("QUINT_RESULT", "success"),
    ("VEIL_RESULT", "success"),
    ("AISLOP_RESULT", "success"),
    ("LEAN_RESULT", "success"),
    ("QNT_MUTANTS_RESULT", "success"),
  ];
  let passed = new(
    &dir.0,
    &dir.0,
    &["ci-gate", "pull_request", "success", "success", "success", "success", "success", "success", "success"],
    &pr_all,
  );
  assert_eq!(passed, old(&dir.0, &dir.0, GATE, &pr_all));
  assert!(passed.success);

  // pull_request で qnt-mutants が空（未起動）は必ず拒否する。
  let pr_missing_qnt = new(
    &dir.0,
    &dir.0,
    &["ci-gate", "pull_request", "success", "success", "success", "success", "success", "success", ""],
    &[],
  );
  assert!(!pr_missing_qnt.success);
  assert_eq!(
    pr_missing_qnt.stderr,
    "Required CI returned event=pull_request, workflow=success, tests=success, quint=success, veil=success, aislop=success, lean=success, qnt-mutants=<missing>\n"
  );

  // merge_group で qnt-mutants が空（未起動）のときだけ許容し、skipped・failure・cancelled は拒否する。
  let mg_empty_qnt = new(
    &dir.0,
    &dir.0,
    &["ci-gate", "merge_group", "success", "success", "success", "success", "success", "success", ""],
    &[],
  );
  assert!(mg_empty_qnt.success);
  assert!(mg_empty_qnt.stderr.is_empty());

  for bad in ["skipped", "failure", "cancelled"] {
    let rejected = new(
      &dir.0,
      &dir.0,
      &["ci-gate", "merge_group", "success", "success", "success", "success", "success", "success", bad],
      &[],
    );
    assert!(!rejected.success, "merge_group should reject qnt-mutants={bad}");
  }

  // merge_group でも先頭 6 件のいずれかが非 success なら拒否する。
  for args in [
    ["ci-gate", "merge_group", "failure", "success", "success", "success", "success", "success", ""],
    ["ci-gate", "merge_group", "success", "", "success", "success", "success", "success", ""],
    ["ci-gate", "merge_group", "success", "success", "failure", "success", "success", "success", ""],
    ["ci-gate", "merge_group", "success", "success", "success", "skipped", "success", "success", ""],
    ["ci-gate", "merge_group", "success", "success", "success", "success", "skipped", "success", ""],
    ["ci-gate", "merge_group", "success", "success", "success", "success", "success", "cancelled", ""],
  ] {
    assert!(!new(&dir.0, &dir.0, &args, &[]).success, "merge_group should reject {args:?}");
  }
}

#[test]
fn veil_changes_runs_on_relevant_or_missing_base_and_skips_unrelated_pr() {
  let dir = Dir::new("veil-changes");
  let work = repository(&dir.0);
  let put = |rel: &str, body: &str| {
    let full = work.join(rel);
    if let Some(parent) = full.parent() {
      fs::create_dir_all(parent).expect("parent dir");
    }
    fs::write(full, body).expect("write file");
  };
  put("docs/tooling.md", "v1\n");
  put("models/attractor/value_rules.qnt", "module v {}\n");
  git(&work, &["add", "."]);
  git(&work, &["commit", "-m", "base"]);
  let base = git(&work, &["rev-parse", "HEAD"]);

  // Unrelated docs change on pull_request -> changed=false.
  put("docs/tooling.md", "v2\n");
  git(&work, &["add", "docs/tooling.md"]);
  git(&work, &["commit", "-m", "docs only"]);
  let pr_docs = new(&dir.0, &work, &["veil-changes", "pull_request", &base, "", ""], &[]);
  assert!(pr_docs.success);
  assert_eq!(pr_docs.github_output, "changed=false\n");

  // Push and workflow_dispatch fail closed -> changed=true even for docs-only change.
  let push_run = new(&dir.0, &work, &["veil-changes", "push", "", "", &base], &[]);
  assert!(push_run.success);
  assert_eq!(push_run.github_output, "changed=true\n");
  let dispatch_run = new(&dir.0, &work, &["veil-changes", "workflow_dispatch", "", "", ""], &[]);
  assert!(dispatch_run.success);
  assert_eq!(dispatch_run.github_output, "changed=true\n");

  // Missing base on pull_request fails closed -> changed=true.
  let missing_base = new(&dir.0, &work, &["veil-changes", "pull_request", "", "", ""], &[]);
  assert!(missing_base.success);
  assert_eq!(missing_base.github_output, "changed=true\n");

  // Relevant model change on pull_request and merge_group -> changed=true.
  put("models/attractor/value_rules.qnt", "module v { val x = 1 }\n");
  git(&work, &["add", "models/attractor/value_rules.qnt"]);
  git(&work, &["commit", "-m", "touch value_rules"]);
  let pr_model = new(&dir.0, &work, &["veil-changes", "pull_request", &base, "", ""], &[]);
  assert!(pr_model.success);
  assert_eq!(pr_model.github_output, "changed=true\n");
  let mg_model = new(&dir.0, &work, &["veil-changes", "merge_group", "", &base, ""], &[]);
  assert!(mg_model.success);
  assert_eq!(mg_model.github_output, "changed=true\n");
}

#[test]
fn the_merge_group_ref_is_read_as_before() {
  let dir = Dir::new("queue");
  for head_ref in [
    "refs/heads/gh-readonly-queue/main/pr-85-0123abcdef",
    "refs/heads/gh-readonly-queue/main/pr-007-f",
    "refs/heads/gh-readonly-queue/main/pr-85-0123ABCD",
    "refs/heads/gh-readonly-queue/main/pr--abc",
    "refs/heads/gh-readonly-queue/main/pr-85-",
    "refs/heads/gh-readonly-queue/main/pr-85",
    "refs/heads/gh-readonly-queue/main/pr-1-2-3",
    "refs/heads/gh-readonly-queue/dev/pr-85-abc",
    "xrefs/heads/gh-readonly-queue/main/pr-85-abc",
    "refs/heads/gh-readonly-queue/main/pr-85-abc ",
    "",
  ] {
    let env = [("HEAD_REF", head_ref)];
    assert_eq!(
      new(&dir.0, &dir.0, &["merge-group-pr", head_ref], &env),
      old(&dir.0, &dir.0, QUEUE_PR, &env),
      "{head_ref:?}"
    );
  }
}

#[test]
fn the_merge_group_status_is_published_as_before() {
  let dir = Dir::new("status");
  install_gh(&dir.0);
  for pr_result in ["success", "failure", "skipped", "cancelled", ""] {
    for review_result in ["success", "failure", "skipped", "cancelled", ""] {
      for fix_commits_result in ["success", "failure", "skipped", "cancelled", ""] {
        for number in ["85", ""] {
          let env = [
            ("PR_RESULT", pr_result),
            ("REVIEW_RESULT", review_result),
            ("FIX_COMMITS_RESULT", fix_commits_result),
            ("PR_NUMBER", number),
            ("HEAD_SHA", "abc123"),
            ("RUN_URL", "https://github.com/o/r/actions/runs/1"),
            ("GITHUB_REPOSITORY", "o/r"),
            ("GH_FAIL", ""),
          ];
          let mut after = new(
            &dir.0,
            &dir.0,
            &[
              "merge-group-status",
              pr_result,
              review_result,
              fix_commits_result,
              number,
              "abc123",
              "https://github.com/o/r/actions/runs/1",
            ],
            &env,
          );
          let before = old(&dir.0, &dir.0, STATUS, &env);
          assert_eq!(after.github_output, "published=true\n", "{env:?}");
          after.github_output.clear();
          assert_eq!(after, before, "{env:?}");
        }
      }
    }
  }

  let fail_env = [
    ("PR_RESULT", "success"),
    ("REVIEW_RESULT", "success"),
    ("FIX_COMMITS_RESULT", "success"),
    ("PR_NUMBER", "85"),
    ("HEAD_SHA", "abc123"),
    ("RUN_URL", "https://github.com/o/r/actions/runs/1"),
    ("GITHUB_REPOSITORY", "o/r"),
    ("GH_FAIL", "1"),
  ];
  let mut failed = new(
    &dir.0,
    &dir.0,
    &["merge-group-status", "success", "success", "success", "85", "abc123", "https://github.com/o/r/actions/runs/1"],
    &fail_env,
  );
  let before = old(&dir.0, &dir.0, STATUS, &fail_env);
  assert!(failed.github_output.is_empty());
  failed.github_output.clear();
  assert_eq!(failed, before);
}

#[test]
fn merge_group_first_parent_rejects_second_parent_and_accepts_ancestor_chain() {
  let dir = Dir::new("merge-group-first-parent");
  let work = repository(&dir.0);
  let base = commit_file(&work, "base.txt", "base");
  git(&work, &["checkout", "-q", "-b", "topic"]);
  let topic = commit_file(&work, "topic.txt", "topic");
  // Advance main so base2 is NOT an ancestor of topic.
  git(&work, &["checkout", "-q", "main"]);
  let base2 = commit_file(&work, "main2.txt", "main2");
  // Queue entry 1 on top of base2, queue entry 2 on top of entry 1.
  let entry1 = commit_with(&work, &[&base2, &topic]);
  let entry2 = commit_with(&work, &[&entry1, &topic]);
  // Swapped merge where base2 is the second parent (NOT on the first-parent chain topic -> base).
  let swapped = commit_with(&work, &[&topic, &base2]);
  let _ = base;

  // Multi-commit first-parent chain: base2 -> entry1 -> entry2 passes.
  git(&work, &["checkout", "-q", "--detach", &entry2]);
  let ok = new(&dir.0, &work, &["ci-checkout", "merge-group", &base2, &entry2], &[]);
  assert!(ok.success, "ancestor on first-parent chain should pass: {ok:?}");

  // Negative control: base2 is only a second parent, NOT on the first-parent chain -> must fail!
  git(&work, &["checkout", "-q", "--detach", &swapped]);
  let bad = new(&dir.0, &work, &["ci-checkout", "merge-group", &base2, &swapped], &[]);
  assert!(!bad.success, "non-first-parent base must fail closed");
  assert!(bad.stdout.contains("not on the first-parent chain"), "unexpected output: {bad:?}");
}

#[test]
fn pull_request_test_merge_accepts_base_first_parent_advance_and_rejects_invalid_parents() {
  let dir = Dir::new("pr-test-merge-base-advance");
  let work = repository(&dir.0);
  let old_base = commit_file(&work, "base0.txt", "base0");
  let event_base = commit_file(&work, "base1.txt", "base1");

  // Create PR branch off event_base.
  git(&work, &["checkout", "-q", "-b", "pr-topic"]);
  let pr_head = commit_file(&work, "pr.txt", "pr");
  let other_head = commit_file(&work, "other-pr.txt", "other-pr");

  // Advance main continuously past event_base (Issue #108 race: 24bbbbda -> 346efc9d).
  git(&work, &["checkout", "-q", "main"]);
  let main_mid = commit_file(&work, "main2.txt", "main2");
  let new_main = commit_file(&work, "main3.txt", "main3");
  let _ = main_mid;

  // Diverged unrelated branch starting from old_base (does not have event_base on its first-parent chain).
  git(&work, &["checkout", "-q", "-b", "unrelated", &old_base]);
  let unrelated_tip = commit_file(&work, "unrelated.txt", "unrelated");
  // Merge where event_base is only a 2nd parent (NOT on first-parent chain of fake_main).
  let fake_main = commit_with(&work, &[&unrelated_tip, &event_base]);

  // 1. Issue #108 reproduction: synthetic test merge has parents [new_main, pr_head], event has stale event_base.
  let advanced_merge = commit_with(&work, &[&new_main, &pr_head]);
  git(&work, &["checkout", "-q", "--detach", &advanced_merge]);
  let ok_advanced = new(&dir.0, &work, &["ci-checkout", "pull-request", &event_base, &pr_head], &[]);
  assert!(ok_advanced.success, "Issue #108 base first-parent advance must pass: {ok_advanced:?}");

  // 2. Normal case: exact match [event_base, pr_head].
  let exact_merge = commit_with(&work, &[&event_base, &pr_head]);
  git(&work, &["checkout", "-q", "--detach", &exact_merge]);
  let ok_exact = new(&dir.0, &work, &["ci-checkout", "pull-request", &event_base, &pr_head], &[]);
  assert!(ok_exact.success, "exact [event_base, pr_head] must pass: {ok_exact:?}");

  // 3. Negative control: PR head mismatch must fail closed even when base advanced validly.
  git(&work, &["checkout", "-q", "--detach", &advanced_merge]);
  let bad_head = new(&dir.0, &work, &["ci-checkout", "pull-request", &event_base, &other_head], &[]);
  assert!(!bad_head.success, "mismatched PR head must fail closed: {bad_head:?}");
  assert!(
    bad_head.stdout.contains(&format!("actual_base={new_main}"))
      && bad_head.stdout.contains(&format!("event_base={event_base}"))
      && bad_head.stdout.contains(&format!("event_head={other_head}")),
    "diagnostic must include actual_base, event_base, event_head: {bad_head:?}"
  );

  // 4. Negative control: regression to older main (old_base is ancestor of event_base, not descendant).
  let regressed_merge = commit_with(&work, &[&old_base, &pr_head]);
  git(&work, &["checkout", "-q", "--detach", &regressed_merge]);
  let bad_regressed = new(&dir.0, &work, &["ci-checkout", "pull-request", &event_base, &pr_head], &[]);
  assert!(!bad_regressed.success, "regressed base must fail closed: {bad_regressed:?}");

  // 5. Negative control: unrelated branch as 1st parent.
  let unrelated_merge = commit_with(&work, &[&unrelated_tip, &pr_head]);
  git(&work, &["checkout", "-q", "--detach", &unrelated_merge]);
  let bad_unrelated = new(&dir.0, &work, &["ci-checkout", "pull-request", &event_base, &pr_head], &[]);
  assert!(!bad_unrelated.success, "unrelated 1st parent must fail closed: {bad_unrelated:?}");

  // 6. Negative control: event_base only reachable via 2nd parent of actual_base (not first-parent chain).
  let second_parent_base_merge = commit_with(&work, &[&fake_main, &pr_head]);
  git(&work, &["checkout", "-q", "--detach", &second_parent_base_merge]);
  let bad_second_parent = new(&dir.0, &work, &["ci-checkout", "pull-request", &event_base, &pr_head], &[]);
  assert!(!bad_second_parent.success, "base only on 2nd-parent chain must fail closed: {bad_second_parent:?}");

  // 7. Negative control: 1 parent (non-merge) and 3 parents (octopus merge) must both fail closed.
  git(&work, &["checkout", "-q", "--detach", &pr_head]);
  let bad_single = new(&dir.0, &work, &["ci-checkout", "pull-request", &event_base, &pr_head], &[]);
  assert!(!bad_single.success, "1-parent commit must fail closed: {bad_single:?}");

  let octopus = commit_with(&work, &[&new_main, &pr_head, &other_head]);
  git(&work, &["checkout", "-q", "--detach", &octopus]);
  let bad_octopus = new(&dir.0, &work, &["ci-checkout", "pull-request", &event_base, &pr_head], &[]);
  assert!(!bad_octopus.success, "3-parent octopus commit must fail closed: {bad_octopus:?}");
}

#[test]
fn syn_check_guard_handles_four_events_and_negative_controls() {
  let dir = Dir::new("syn-check-guard");
  let work = repository(&dir.0);
  // Install a lightweight stub scripts/syn-check.sh that fails when any file contains "FORBIDDEN_RULE_VIOLATION".
  let strict_script = "#!/usr/bin/env bash\nset -euo pipefail\nif grep -rn 'FORBIDDEN_RULE_VIOLATION' \"$1\" >/dev/null 2>&1; then\n  echo 'rule violation'\n  exit 1\nfi\n";
  let loose_script = "#!/usr/bin/env bash\nset -euo pipefail\nexit 0\n";
  fs::create_dir_all(work.join("scripts")).expect("scripts dir");
  let _ = commit_file(&work, "scripts/syn-check.sh", strict_script);
  fs::set_permissions(work.join("scripts/syn-check.sh"), fs::Permissions::from_mode(0o755)).expect("chmod");
  let base = commit_file(&work, "crates/demo/src/lib.rs", "// Clean Rust file.\npub struct Demo;\n");
  let zero = "0000000000000000000000000000000000000000";

  // 1. All 4 events pass cleanly on valid inputs and legitimate skip boundaries.
  for args in [
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "pull_request", &base, "", "", ""],
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "merge_group", "", &base, "", ""],
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "push", "", "", &base, ""],
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "push", "", "", zero, ""],
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "workflow_dispatch", "", "", "", ""],
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "workflow_dispatch", "", "", "", &base],
  ] {
    let seen = new(&dir.0, &work, &args, &[]);
    assert!(seen.success, "expected success for {args:?}: {seen:?}");
  }

  // 2. Negative control: missing/zero base on pull_request and merge_group fails closed.
  for args in [
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "pull_request", "", "", "", ""],
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "pull_request", zero, "", "", ""],
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "merge_group", "", "", "", ""],
    vec!["syn-check-guard", "--root", work.to_str().unwrap(), "merge_group", "", zero, "", ""],
  ] {
    let seen = new(&dir.0, &work, &args, &[]);
    assert!(!seen.success, "missing base must fail closed for {args:?}");
    assert!(seen.stdout.contains("requires a valid base SHA"), "unexpected output: {seen:?}");
  }

  // 3a. String literal containing comment-like text must NOT trigger a false positive.
  fs::write(
    work.join("crates/demo/src/lib.rs"),
    concat!("pub const MSG: &str = \"// ", "syn-check", ": allow(type-per-file)\";\n"),
  )
  .expect("write string literal");
  let string_ok = new(
    &dir.0,
    &work,
    &["syn-check-guard", "--root", work.to_str().unwrap(), "workflow_dispatch", "", "", "", ""],
    &[],
  );
  assert!(string_ok.success, "string literal must not trigger false positive: {string_ok:?}");

  // 3b. Negative control: syn-check: suppression comments (including /***) fail immediately.
  for comment in [
    concat!("// ", "syn-check", ": allow(type-per-file)\npub struct Demo;\n"),
    concat!("/*** ", "syn-check", ": allow(type-per-file) */\npub struct Demo;\n"),
  ] {
    fs::write(work.join("crates/demo/src/lib.rs"), comment).expect("write suppression");
    let suppressed = new(
      &dir.0,
      &work,
      &["syn-check-guard", "--root", work.to_str().unwrap(), "workflow_dispatch", "", "", "", ""],
      &[],
    );
    assert!(!suppressed.success, "suppression comment must fail: {comment:?}");
    assert!(
      suppressed.stdout.contains("syn-check suppression comments are forbidden"),
      "unexpected output: {suppressed:?}"
    );
  }

  // 4. Negative control: loosening scripts/syn-check.sh in HEAD while introducing a violation fails via base script.
  fs::write(work.join("scripts/syn-check.sh"), loose_script).expect("write loose script");
  fs::write(work.join("crates/demo/src/lib.rs"), "pub struct FORBIDDEN_RULE_VIOLATION;\n").expect("write violation");
  let loosened =
    new(&dir.0, &work, &["syn-check-guard", "--root", work.to_str().unwrap(), "pull_request", &base, "", "", ""], &[]);
  assert!(!loosened.success, "loosening syn-check.sh in the same PR must be caught by base script");
  assert!(loosened.stdout.contains("failed scripts/syn-check.sh from base commit"), "unexpected output: {loosened:?}");
}

#[test]
fn ci_time_margin_warns_only_above_eighty_percent() {
  let dir = Dir::new("ci-time-margin");
  let at_threshold = new(&dir.0, &dir.0, &["ci-time-margin", "check", "1000", "25", "--now", "2200"], &[]);
  assert!(at_threshold.success);
  assert!(!at_threshold.stdout.contains("::warning::"), "exactly 80% (1200s) must not warn: {at_threshold:?}");

  let over_threshold = new(&dir.0, &dir.0, &["ci-time-margin", "check", "1000", "25", "--now", "2201"], &[]);
  assert!(over_threshold.success);
  assert!(over_threshold.stdout.contains("::warning::"), "over 80% (1201s) must emit warning: {over_threshold:?}");
}
