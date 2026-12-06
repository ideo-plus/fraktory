//! Runs `req-trace` on small trees written to a temporary directory and checks its exit code and report.

use std::{
  fs,
  path::PathBuf,
  process::{Command, Output},
};

const REQUIREMENTS: &str = "\
# 要求

### 総実行回数

`req~total-attempts~1`

MaxRetries は、総実行回数を返さなければならない。

Needs: impl, utest, qnt, lean
";

const COVERING_FILES: [(&str, &str); 4] = [
  ("crates/a/src/max_retries.rs", "pub fn total_attempts() {}\n// [impl->req~total-attempts~1]\n"),
  ("crates/a/tests/max_retries.rs", "// [utest->req~total-attempts~1]\n#[test]\nfn total() {}\n"),
  ("models/value_rules.qnt", "module m {\n  // [qnt->req~total-attempts~1]\n  val x = 1\n}\n"),
  ("lean/MaxRetries.lean", "-- [lean->req~total-attempts~1]\ntheorem t : True := trivial\n"),
];

/// A tree under the temporary directory, removed when dropped.
struct Tree {
  root: PathBuf,
}

impl Tree {
  fn new(name: &str, files: &[(&str, &str)]) -> Self {
    let root = std::env::temp_dir().join(format!("req-trace-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for (path, text) in files {
      let path = root.join(path);
      fs::create_dir_all(path.parent().expect("a file path has a parent")).expect("create the directory");
      fs::write(path, text).expect("write the file");
    }
    Self { root }
  }

  /// The requirements and the four covering files, changed by `edit`.
  fn covered(name: &str, edit: impl FnOnce(&mut Vec<(&'static str, String)>)) -> Self {
    let mut files: Vec<(&'static str, String)> = vec![("docs/attractor.md", String::from(REQUIREMENTS))];
    files.extend(COVERING_FILES.iter().map(|(path, text)| (*path, String::from(*text))));
    edit(&mut files);
    let borrowed: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
    Self::new(name, &borrowed)
  }

  fn trace(&self) -> Output {
    self.trace_with(&["--spec", "docs", "--src", "crates", "models", "lean"])
  }

  fn trace_with(&self, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_req-trace"))
      .args(arguments)
      .current_dir(&self.root)
      .output()
      .expect("run req-trace")
  }
}

impl Drop for Tree {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.root);
  }
}

fn stdout(output: &Output) -> String {
  String::from_utf8_lossy(&output.stdout).into_owned()
}

fn append(files: &mut [(&'static str, String)], path: &str, line: &str) {
  let (_, text) = files.iter_mut().find(|(name, _)| *name == path).expect("the file is in the tree");
  text.push_str(line);
}

fn remove_line(files: &mut [(&'static str, String)], path: &str, pattern: &str) {
  let (_, text) = files.iter_mut().find(|(name, _)| *name == path).expect("the file is in the tree");
  *text = text.lines().filter(|line| !line.contains(pattern)).map(|line| format!("{line}\n")).collect();
}

#[test]
fn reads_tags_in_rust_quint_and_lean_files() {
  let output = Tree::covered("covered", |_| {}).trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(0), "{report}");
  assert!(report.contains("要求 1 件、すべての種類で覆われた要求 1 件"), "{report}");
  for artifact_type in ["impl", "utest", "qnt", "lean"] {
    assert!(
      report.contains(&format!("{artifact_type}: 必要とする要求 1 件、覆われた要求 1 件、タグ 1 個")),
      "{report}"
    );
  }
  assert!(report.ends_with("OK\n"), "{report}");
}

#[test]
fn a_removed_tag_leaves_its_type_uncovered() {
  for (path, artifact_type) in
    [("crates/a/src/max_retries.rs", "impl"), ("models/value_rules.qnt", "qnt"), ("lean/MaxRetries.lean", "lean")]
  {
    let output = Tree::covered(artifact_type, |files| remove_line(files, path, "req~")).trace();
    let report = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{report}");
    assert!(report.contains(&format!("req~total-attempts~1 を覆う {artifact_type} のタグがない")), "{report}");
    assert!(report.contains("要求 1 件、すべての種類で覆われた要求 0 件"), "{report}");
  }
}

#[test]
fn a_tag_without_a_requirement_is_orphaned() {
  let output = Tree::covered("orphaned", |files| {
    append(files, "crates/a/src/max_retries.rs", "// [impl->req~no-such-requirement~1]\n")
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(
    report.contains("crates/a/src/max_retries.rs:3: [impl->req~no-such-requirement~1] の指す要求がない"),
    "{report}"
  );
}

#[test]
fn a_tag_with_another_revision_is_orphaned() {
  let output = Tree::covered("revision", |files| {
    append(files, "crates/a/src/max_retries.rs", "// [impl->req~total-attempts~2]\n")
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("[impl->req~total-attempts~2] の版が要求と違う（要求の版は 1）"), "{report}");
}

#[test]
fn a_tag_of_a_type_the_requirement_does_not_need_is_unwanted() {
  let output = Tree::covered("unwanted", |files| {
    files[0].1 = REQUIREMENTS.replace("Needs: impl, utest, qnt, lean", "Needs: impl, utest, qnt");
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(
    report.contains("lean/MaxRetries.lean:1: [lean->req~total-attempts~1] の種類 lean を要求の Needs: が挙げていない"),
    "{report}"
  );
}

#[test]
fn a_tag_of_an_unknown_type_fails() {
  let output = Tree::covered("unknown", |files| {
    append(files, "crates/a/src/max_retries.rs", "// [itest->req~total-attempts~1]\n");
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("[itest->req~total-attempts~1] の種類 itest を知らない"), "{report}");
}

#[test]
fn a_tag_in_a_file_its_type_does_not_belong_to_fails() {
  for (tag, placement) in [
    ("[utest->req~total-attempts~1]", "tests/ の下の .rs のファイル"),
    ("[qnt->req~total-attempts~1]", ".qnt のファイル"),
  ] {
    let output =
      Tree::covered("misplaced", |files| append(files, "crates/a/src/max_retries.rs", &format!("// {tag}\n"))).trace();
    let report = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{report}");
    assert!(report.contains(&format!("crates/a/src/max_retries.rs:3: {tag} は {placement}にしか置けない")), "{report}");
  }
}

#[test]
fn text_that_looks_like_a_tag_but_is_not_one_fails() {
  for broken in ["[impl->req~total-attempts]", "[impl-req~total-attempts~1]", "[Impl->req~total-attempts~1]", "req~"] {
    let output =
      Tree::covered("malformed", |files| append(files, "crates/a/src/max_retries.rs", &format!("// {broken}\n")))
        .trace();
    let report = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{broken}: {report}");
    assert!(report.contains("crates/a/src/max_retries.rs:3: タグを読めない"), "{broken}: {report}");
  }
}

#[test]
fn a_requirement_defined_twice_fails() {
  let output = Tree::covered("duplicate", |files| {
    append(files, "docs/attractor.md", "\n`req~total-attempts~2`\n\nNeeds: impl\n");
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("要求の名前 total-attempts が2回定義されている"), "{report}");
}

#[test]
fn a_requirement_without_needs_fails() {
  let output = Tree::covered("no-needs", |files| remove_line(files, "docs/attractor.md", "Needs:")).trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("req~total-attempts~1 に Needs: の行がない"), "{report}");
}

#[test]
fn no_requirement_at_all_fails() {
  let output = Tree::covered("empty", |files| files[0].1 = String::from("# 要求\n")).trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("要求が1件も見つからない"), "{report}");
}

#[test]
fn a_missing_directory_is_an_error() {
  let output = Tree::covered("missing", |_| {}).trace_with(&["--spec", "docs", "--src", "crates", "no-such-directory"]);
  assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
}

#[test]
fn readme_and_hidden_directories_are_skipped() {
  let output = Tree::covered("skipped", |files| {
    files.push(("docs/README.md", String::from("`req~<名前>~<版>`\n")));
    files.push(("lean/.lake/packages/Mathlib.lean", String::from("-- [lean->req~no-such-requirement~1]\n")));
  })
  .trace();
  assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_under_a_directory_is_an_error() {
  let tree = Tree::covered("symlink", |_| {});
  std::os::unix::fs::symlink(tree.root.join("models"), tree.root.join("crates/a/linked")).expect("create the link");
  let output = tree.trace();
  assert_eq!(output.status.code(), Some(2), "{}", stdout(&output));
  assert!(String::from_utf8_lossy(&output.stderr).contains("はシンボリックリンクなので読まない"));
}
