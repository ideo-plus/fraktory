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

/// `ci.yml`, step `Verify pull request test merge parents` (with the first-parent chains of #108: the first parent
/// is on main, at or after the event base).
const TEST_MERGE: &str = r#"checkout_sha=$(git rev-parse --verify HEAD)
# The commit header still contains both parent IDs in a shallow checkout.
parents=$(git cat-file commit "$checkout_sha" | awk '
  /^$/ { body = 1 }
  !body && /^parent / { print $2 }
')
printf 'Checkout SHA: %s\nCheckout parents:\n%s\nEvent base SHA: %s\nEvent head SHA: %s\n' \
  "$checkout_sha" "$parents" "$BASE_SHA" "$HEAD_SHA"
first_parents=$(git rev-list --first-parent --skip=1 "$checkout_sha")
main_first_parents=$(git rev-list --first-parent refs/remotes/origin/main)
actual_base=$(head -n 1 <<< "$first_parents")
printf 'Actual base SHA: %s\nMain SHA: %s\n' "$actual_base" "$(head -n 1 <<< "$main_first_parents")"
if [[ -z "$BASE_SHA" || -z "$HEAD_SHA" || -z "$actual_base" || "$parents" != "$actual_base"$'\n'"$HEAD_SHA" ]] \
  || ! grep -qxF -- "$BASE_SHA" <<< "$first_parents" || ! grep -qxF -- "$actual_base" <<< "$main_first_parents"; then
  echo '::error::The checkout is not a test merge of the event head onto main at or after the event base.'
  exit 1
fi
echo "base=$actual_base" >> "$GITHUB_OUTPUT"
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

/// A commit on top of `parent` that adds the file, without moving a branch.
fn commit_file_on(work: &Path, parent: &str, path: &str) -> String {
  git(work, &["checkout", "-q", "--detach", parent]);
  commit_file(work, path, path)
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
  git(&work, &["checkout", "-q", "main"]);
  let advanced = commit_file(&work, "c.txt", "c");
  git(&work, &["update-ref", "refs/remotes/origin/main", &advanced]);
  let merge = commit_with(&work, &[&base, &head]);
  let moved = commit_with(&work, &[&advanced, &head]);
  let swapped = commit_with(&work, &[&head, &base]);
  let octopus = commit_with(&work, &[&base, &head, &merge]);
  let commits = [
    merge.as_str(),
    moved.as_str(),
    swapped.as_str(),
    octopus.as_str(),
    head.as_str(),
    base.as_str(),
    advanced.as_str(),
  ];
  let shas = ["", base.as_str(), head.as_str(), merge.as_str(), advanced.as_str()];
  let mut compared = 0;
  for checkout in commits {
    git(&work, &["checkout", "-q", "--detach", checkout]);
    for event_base in shas {
      for event_head in shas {
        let env = [("BASE_SHA", event_base), ("HEAD_SHA", event_head)];
        assert_eq!(
          new(&dir.0, &work, &["ci-checkout", "pull-request", event_base, event_head, "main"], &env),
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
  assert_eq!(compared, 350);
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

/// Main at `base`, then at `advanced` (`refs/remotes/origin/main`), and a pull request branch from `base` at `head`.
struct MovedMain {
  work: PathBuf,
  base: String,
  advanced: String,
  head: String,
}

fn moved_main(dir: &Path) -> MovedMain {
  let work = repository(dir);
  let base = commit_file(&work, "base.txt", "base");
  git(&work, &["checkout", "-q", "-b", "topic"]);
  let head = commit_file(&work, "topic.txt", "topic");
  git(&work, &["checkout", "-q", "main"]);
  let advanced = commit_file(&work, "main2.txt", "main2");
  git(&work, &["update-ref", "refs/remotes/origin/main", &advanced]);
  MovedMain { work, base, advanced, head }
}

fn pull_request_checkout(dir: &Path, work: &Path, checkout: &str, event_base: &str, event_head: &str) -> Seen {
  git(work, &["checkout", "-q", "--detach", checkout]);
  new(dir, work, &["ci-checkout", "pull-request", event_base, event_head, "main"], &[])
}

/// Issue #108: main moved from the base that the event names to `advanced` before GitHub built the test merge.
#[test]
fn a_test_merge_onto_main_that_moved_after_the_event_base_passes() {
  let dir = Dir::new("test-merge-advanced-main");
  let MovedMain { work, base, advanced, head } = moved_main(&dir.0);
  let moved = commit_with(&work, &[&advanced, &head]);
  let seen = pull_request_checkout(&dir.0, &work, &moved, &base, &head);
  assert!(seen.success, "a test merge onto main after the event base must pass: {seen:?}");
  assert!(seen.stdout.contains(&format!("Actual base SHA: {advanced}\nMain SHA: {advanced}\n")), "{seen:?}");

  let later = commit_file_on(&work, "main", "main3.txt");
  git(&work, &["update-ref", "refs/remotes/origin/main", &later]);
  let seen = pull_request_checkout(&dir.0, &work, &moved, &base, &head);
  assert!(seen.success, "main may move again after GitHub builds the test merge: {seen:?}");

  let seen = pull_request_checkout(&dir.0, &work, &moved, &advanced, &head);
  assert!(seen.success, "the event may name the main that the test merge is on: {seen:?}");
}

#[test]
fn a_test_merge_onto_anything_but_main_at_or_after_the_event_base_fails() {
  let dir = Dir::new("test-merge-negative");
  let MovedMain { work, base, advanced, head } = moved_main(&dir.0);
  let moved = commit_with(&work, &[&advanced, &head]);
  let stale = commit_with(&work, &[&base, &head]);
  let sibling = commit_file_on(&work, &base, "sibling.txt");
  let onto_sibling = commit_with(&work, &[&sibling, &head]);
  git(&work, &["checkout", "-q", "--orphan", "unrelated"]);
  let unrelated = commit_file(&work, "unrelated.txt", "unrelated");
  let onto_unrelated = commit_with(&work, &[&unrelated, &head]);
  let side_merge = commit_with(&work, &[&unrelated, &base]);
  let onto_side_merge = commit_with(&work, &[&side_merge, &head]);
  let other_head = commit_file_on(&work, &head, "topic2.txt");
  let swapped = commit_with(&work, &[&head, &advanced]);
  let octopus = commit_with(&work, &[&advanced, &head, &sibling]);

  let rejected: [(&str, &str, &str, &str); 9] = [
    ("the event head is not the second parent", &moved, &base, &other_head),
    ("main went back: the first parent is before the event base", &stale, &advanced, &head),
    ("the first parent is on a branch that forks from the event base, not on main", &onto_sibling, &base, &head),
    ("the first parent is on a branch that shares no commit with main", &onto_unrelated, &base, &head),
    ("main reaches the event base only through a second parent", &onto_side_merge, &base, &head),
    ("the parents are swapped", &swapped, &base, &head),
    ("one parent", &advanced, &base, &head),
    ("three parents", &octopus, &base, &head),
    ("no parent", &unrelated, &base, &head),
  ];
  for (name, checkout, event_base, event_head) in rejected {
    let main = if checkout == onto_side_merge { &side_merge } else { &advanced };
    git(&work, &["update-ref", "refs/remotes/origin/main", main]);
    let seen = pull_request_checkout(&dir.0, &work, checkout, event_base, event_head);
    assert!(!seen.success, "{name}: must fail closed: {seen:?}");
    assert!(seen.github_output.is_empty(), "{name}: a failed check writes no base: {seen:?}");
    assert!(
      seen.stdout.ends_with(
        "::error::The checkout is not a test merge of the event head onto main at or after the event base.\n"
      ),
      "{name}: {seen:?}"
    );
  }

  git(&work, &["update-ref", "refs/remotes/origin/main", &advanced]);
  assert!(pull_request_checkout(&dir.0, &work, &moved, &base, &head).success, "positive control: main moved");
  assert!(pull_request_checkout(&dir.0, &work, &stale, &base, &head).success, "positive control: main did not move");
}

#[test]
fn a_test_merge_without_the_main_ref_fails_closed() {
  let dir = Dir::new("test-merge-no-main-ref");
  let MovedMain { work, base, advanced, head } = moved_main(&dir.0);
  let moved = commit_with(&work, &[&advanced, &head]);
  git(&work, &["update-ref", "-d", "refs/remotes/origin/main"]);
  let seen = pull_request_checkout(&dir.0, &work, &moved, &base, &head);
  assert!(!seen.success, "without refs/remotes/origin/main the check must fail closed: {seen:?}");
  assert!(seen.stderr.contains("git rev-list --first-parent refs/remotes/origin/main が失敗した"), "{seen:?}");
}

/// The base that `ci-checkout pull-request` wrote to `$GITHUB_OUTPUT`, for the steps after it.
fn checkout_base(seen: &Seen) -> &str {
  seen
    .github_output
    .strip_prefix("base=")
    .and_then(|rest| rest.strip_suffix('\n'))
    .unwrap_or_else(|| panic!("{seen:?}"))
}

/// Main at `base`, a pull request from `base` that changes only `docs/guide.md` at `head`, then main at `advanced`
/// with `advanced.txt` in the change `main_change` makes, and the test merge of `head` onto `advanced` checked out
/// (#173).
fn moved_main_with(dir: &Path, fixture: &[(&str, &str)], main_change: &[(&str, &str)]) -> MovedMain {
  let work = repository(dir);
  for (path, text) in fixture {
    let file = work.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("directories");
    fs::write(&file, text).expect("file is written");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).expect("chmod");
  }
  let base = commit_file(&work, "base.txt", "base");
  git(&work, &["checkout", "-q", "-b", "topic"]);
  let head = commit_file(&work, "docs/guide.md", "guide");
  git(&work, &["checkout", "-q", "main"]);
  for (path, text) in main_change {
    let file = work.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("directories");
    fs::write(&file, text).expect("file is written");
  }
  let advanced = commit_file(&work, "advanced.txt", "advanced");
  git(&work, &["update-ref", "refs/remotes/origin/main", &advanced]);
  git(&work, &["checkout", "-q", "--detach", &advanced]);
  git(&work, &["merge", "-q", "--no-ff", "-m", "test merge", &head]);
  MovedMain { work, base, advanced, head }
}

/// Issue #173: main moved from the event base to `advanced`, which added production Rust that another pull request
/// had answered for in its own body. A pull request that changes only docs passes `formal-evidence` against the first
/// parent that `ci-checkout` verified; against the event base it would answer for the change of main.
#[test]
fn formal_evidence_compares_a_test_merge_with_the_verified_first_parent() {
  let dir = Dir::new("evidence-moved-main");
  let MovedMain { work, base, advanced, head } = moved_main_with(
    &dir.0,
    &[("xtask/Cargo.toml", "[package]\nname = \"xtask\"\n"), ("scripts/verify-lean.sh", "#!/usr/bin/env bash\n")],
    &[("crates/fraktory-demo/src/logic.rs", "pub fn logic() -> u32 { 2 }\n")],
  );
  let checkout = new(&dir.0, &work, &["ci-checkout", "pull-request", &base, &head, "main"], &[]);
  assert!(checkout.success, "{checkout:?}");
  assert_eq!(checkout_base(&checkout), advanced, "the base is the verified first parent: {checkout:?}");

  let body = dir.0.join("body.md");
  fs::write(&body, "docs only\n").expect("body");
  let body = body.to_str().expect("utf-8");
  let evidence =
    new(&dir.0, &work, &["formal-evidence", "--base", checkout_base(&checkout), "--pr-body-file", body], &[]);
  assert!(evidence.success, "a docs-only pull request answers for no Rust: {evidence:?}");

  let stale = new(&dir.0, &work, &["formal-evidence", "--base", &base, "--pr-body-file", body], &[]);
  assert!(!stale.success, "control: the event base takes in the change of main: {stale:?}");
  assert!(
    stale.stderr.contains("crates/fraktory-demo/src/logic.rs")
      || stale.stdout.contains("crates/fraktory-demo/src/logic.rs"),
    "{stale:?}"
  );
}

/// Issue #173: main loosened `scripts/syn-check.sh` and added code that relies on it. `syn-check-guard` runs the
/// script of the first parent that `ci-checkout` verified, not the stricter one of the event base.
#[test]
fn syn_check_guard_compares_a_test_merge_with_the_verified_first_parent() {
  let dir = Dir::new("syn-check-moved-main");
  let strict = "#!/usr/bin/env bash\nif grep -rq LOOSENED \"$1\"; then exit 1; fi\n";
  let MovedMain { work, base, advanced, head } = moved_main_with(
    &dir.0,
    &[("scripts/syn-check.sh", strict), ("crates/demo/src/lib.rs", "pub struct Demo;\n")],
    &[
      ("scripts/syn-check.sh", "#!/usr/bin/env bash\nexit 0\n"),
      ("crates/demo/src/lib.rs", "// LOOSENED\npub struct Demo;\n"),
    ],
  );
  let checkout = new(&dir.0, &work, &["ci-checkout", "pull-request", &base, &head, "main"], &[]);
  assert!(checkout.success, "{checkout:?}");
  assert_eq!(checkout_base(&checkout), advanced, "{checkout:?}");

  let root = work.to_str().expect("utf-8");
  let guard =
    new(&dir.0, &work, &["syn-check-guard", "--root", root, "pull_request", checkout_base(&checkout), "", "", ""], &[]);
  assert!(guard.success, "the rules of the verified first parent hold: {guard:?}");

  let stale = new(&dir.0, &work, &["syn-check-guard", "--root", root, "pull_request", &base, "", "", ""], &[]);
  assert!(!stale.success, "control: the rules of the event base predate the loosening on main: {stale:?}");
}

/// CI checks the test merge only for a pull request into main. Into another branch, the checks compare with the
/// event base, and main need not be readable.
#[test]
fn a_pull_request_into_another_branch_compares_with_the_event_base() {
  let dir = Dir::new("checkout-other-branch");
  let MovedMain { work, base, advanced, head } = moved_main(&dir.0);
  let moved = commit_with(&work, &[&advanced, &head]);
  git(&work, &["update-ref", "-d", "refs/remotes/origin/main"]);
  git(&work, &["checkout", "-q", "--detach", &moved]);
  let seen = new(&dir.0, &work, &["ci-checkout", "pull-request", &base, &head, "release"], &[]);
  assert!(seen.success, "{seen:?}");
  assert_eq!(checkout_base(&seen), base, "{seen:?}");

  let seen = new(&dir.0, &work, &["ci-checkout", "pull-request", &base, &head, "main"], &[]);
  assert!(!seen.success, "control: into main, the test merge is checked: {seen:?}");
  assert!(seen.github_output.is_empty(), "a failed check writes no base: {seen:?}");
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
