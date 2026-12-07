//! Runs `req-trace` on small trees written to a temporary directory and checks its exit code and report.

use std::{
  fs,
  path::PathBuf,
  process::{Command, Output},
  sync::atomic::{AtomicUsize, Ordering},
};

static NEXT_TREE_ID: AtomicUsize = AtomicUsize::new(0);

const REQUIREMENTS: &str = "\
# 要求

### 総実行回数

`req~total-attempts~1`

MaxRetries は、総実行回数を返さなければならない。

- 出典: §2.6
- EARS の型: 常時

Needs: impl, utest, qnt, lean
";

const SECTIONS: &str = "\
# commit: 0000000
§2\tDOT DSL Schema\t対象外\t見出しだけ
§2.6\tNode Attributes\t要求\t
§2.13\tMinimal Examples\t対象外\t例
§3.5\tRetry Logic\t対象外\t別の文書で扱う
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
    let id = NEXT_TREE_ID.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("req-trace-{}-{id}-{name}", std::process::id()));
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
    let mut files: Vec<(&'static str, String)> =
      vec![("docs/attractor.md", String::from(REQUIREMENTS)), ("docs/attractor.sections.tsv", String::from(SECTIONS))];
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
    append(
      files,
      "docs/attractor.md",
      "\n`req~total-attempts~2`\n\nX は、Y しなければならない。\n\n- 出典: §2.6\n- EARS の型: 常時\n\nNeeds: impl\n",
    );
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

const DRAFT_REQUIREMENT: &str = "\n### 未実装\n\n`req~not-yet~1`\n\nFraktory は、まだ実装していない規則を守らなければならない。\n\n- 出典: §2.6\n- EARS の型: 常時\n\nStatus: draft\nNeeds: impl, utest\n";

#[test]
fn an_uncovered_draft_requirement_passes_and_is_counted_apart() {
  let output = Tree::covered("draft", |files| append(files, "docs/attractor.md", DRAFT_REQUIREMENT)).trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(0), "{report}");
  assert!(report.contains("draft の要求 1 件"), "{report}");
  assert!(report.contains("draft でない要求 1 件、すべての種類で覆われた要求 1 件"), "{report}");
  for artifact_type in ["impl", "utest"] {
    assert!(
      report.contains(&format!("{artifact_type}: 必要とする要求 1 件、覆われた要求 1 件、タグ 1 個")),
      "{report}"
    );
  }
}

#[test]
fn a_tag_pointing_to_a_draft_requirement_fails() {
  let output = Tree::covered("draft-tag", |files| {
    append(files, "docs/attractor.md", DRAFT_REQUIREMENT);
    append(files, "crates/a/src/max_retries.rs", "// [impl->req~not-yet~1]\n");
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(
    report.contains(
      "crates/a/src/max_retries.rs:3: [impl->req~not-yet~1] の指す要求は draft（draft を外してからタグを付ける）"
    ),
    "{report}"
  );
  assert!(report.contains("draft でない要求 1 件、すべての種類で覆われた要求 1 件"), "{report}");
}

#[test]
fn a_tag_on_a_draft_reports_the_tag_defect_before_the_draft() {
  let output = Tree::covered("draft-tag-revision", |files| {
    append(files, "docs/attractor.md", DRAFT_REQUIREMENT);
    append(files, "crates/a/src/max_retries.rs", "// [impl->req~not-yet~2]\n");
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("[impl->req~not-yet~2] の版が要求と違う（要求の版は 1）"), "{report}");
  assert!(!report.contains("draft を外してから"), "{report}");
}

#[test]
fn a_requirement_without_its_status_line_is_checked_as_before() {
  let output = Tree::covered("undrafted", |files| {
    append(files, "docs/attractor.md", &DRAFT_REQUIREMENT.replace("Status: draft\n", ""))
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("req~not-yet~1 を覆う impl のタグがない"), "{report}");
  assert!(report.contains("req~not-yet~1 を覆う utest のタグがない"), "{report}");
  assert!(report.contains("draft の要求 0 件"), "{report}");
  assert!(report.contains("draft でない要求 2 件、すべての種類で覆われた要求 1 件"), "{report}");
}

#[test]
fn a_draft_requirement_still_needs_a_needs_line() {
  let output = Tree::covered("draft-no-needs", |files| {
    append(files, "docs/attractor.md", &DRAFT_REQUIREMENT.replace("Needs: impl, utest\n", ""))
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("req~not-yet~1 に Needs: の行がない"), "{report}");
}

#[test]
fn a_status_line_that_does_not_mark_one_requirement_as_draft_fails() {
  for (label, requirements) in [
    ("approved", DRAFT_REQUIREMENT.replace("Status: draft", "Status: approved")),
    ("capitalized", DRAFT_REQUIREMENT.replace("Status: draft", "Status: Draft")),
    ("twice", DRAFT_REQUIREMENT.replace("Status: draft\n", "Status: draft\nStatus: draft\n")),
    (
      "after-needs",
      DRAFT_REQUIREMENT.replace("Status: draft\nNeeds: impl, utest\n", "Needs: impl, utest\nStatus: draft\n"),
    ),
  ] {
    let output = Tree::covered(label, |files| append(files, "docs/attractor.md", &requirements)).trace();
    let report = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{label}: {report}");
    assert!(report.contains("Status: の行を読めない"), "{label}: {report}");
  }
  let output = Tree::covered("before-any", |files| files[0].1 = format!("Status: draft\n{REQUIREMENTS}")).trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("docs/attractor.md:1: Status: の行を読めない"), "{report}");
}

/// A draft requirement with `statement`, `ears` and `source` lines, so that only the requirement form is checked.
fn probe(statement: &str, ears: Option<&str>, source: Option<&str>) -> String {
  let mut text = format!("\n### 仮の要求\n\n`req~probe~1`\n\n{statement}\n\n");
  if let Some(source) = source {
    text.push_str(&format!("- 出典: {source}\n"));
  }
  if let Some(ears) = ears {
    text.push_str(&format!("- EARS の型: {ears}\n"));
  }
  text.push_str("\nStatus: draft\nNeeds: impl\n");
  text
}

fn trace_probe(name: &str, statement: &str, ears: Option<&str>, source: Option<&str>) -> (Option<i32>, String) {
  let output = Tree::covered(name, |files| append(files, "docs/attractor.md", &probe(statement, ears, source))).trace();
  (output.status.code(), stdout(&output))
}

#[test]
fn a_statement_in_each_ears_form_passes() {
  for (ears, statement) in [
    ("常時", "Fraktory は、値を返さなければならない。"),
    ("事象", "キーが `a`、`b` のどれでもないとき、Fraktory は、空を返さなければならない。"),
    ("状態", "読み込みの間、Fraktory は、待たなければならない。"),
    ("任意の機能", "フックを持つ場合、Fraktory は、フックを呼ばなければならない。"),
    ("望まない振る舞い", "値が壊れているならば、Fraktory は、拒否しなければならない。"),
    ("常時", "Fraktory は、`f(x)。` を返さなければならない。"),
  ] {
    let (code, report) = trace_probe("ears-ok", statement, Some(ears), Some("§2.6"));
    assert_eq!(code, Some(0), "{ears}: {statement}: {report}");
  }
}

#[test]
fn a_statement_that_breaks_the_ears_form_fails() {
  for (ears, statement, defect) in [
    ("常時", "X は、A しなければならない。B しなければならない。", "の文が1文でない（「。」が 2 個ある）"),
    ("常時", "X は、A しなければならない", "の文が1文でない（「。」が 0 個ある）"),
    ("常時", "X は、A する。", "の文が「なければならない。」で終わらない"),
    ("常時", "X は、A（B）しなければならない。", "の文に括弧の補足がある"),
    ("常時", "X は、A (B) しなければならない。", "の文に括弧の補足がある"),
    ("事象", "X は、A しなければならない。", "の文の書き出しが EARS の型（事象）と合わない"),
    ("状態", "空でない間、X は、A しなければならない。", "の文の書き出しが EARS の型（状態）と合わない"),
    ("常時", "A のとき、X は、B しなければならない。", "の文の書き出しが EARS の型（常時）と合わない"),
    (
      "望まない振る舞い",
      "A とき、X は、B しなければならない。",
      "の文の書き出しが EARS の型（望まない振る舞い）と合わない",
    ),
    ("事象", "A しなければならない。", "の文の書き出しが EARS の型（事象）と合わない"),
  ] {
    let (code, report) = trace_probe("ears-ng", statement, Some(ears), Some("§2.6"));
    assert_eq!(code, Some(1), "{statement}: {report}");
    assert!(report.contains(&format!("docs/attractor.md:{}: req~probe~1 {defect}", 16)), "{statement}: {report}");
  }
}

#[test]
fn a_requirement_without_a_statement_or_an_ears_type_fails() {
  let (code, report) = trace_probe("no-ears", "X は、A しなければならない。", None, Some("§2.6"));
  assert_eq!(code, Some(1), "{report}");
  assert!(report.contains("req~probe~1 に EARS の型の行がない"), "{report}");
  let (code, report) = trace_probe("bad-ears", "X は、A しなければならない。", Some("いつも"), Some("§2.6"));
  assert_eq!(code, Some(1), "{report}");
  assert!(report.contains("EARS の型を読めない: - EARS の型: いつも"), "{report}");
  let output = Tree::covered("no-statement", |files| {
    append(
      files,
      "docs/attractor.md",
      &probe("X は、A しなければならない。", Some("常時"), Some("§2.6")).replace("X は、A しなければならない。\n", ""),
    )
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("req~probe~1 に要求の文がない"), "{report}");
}

#[test]
fn a_source_that_is_not_a_section_of_the_pinned_spec_fails() {
  let (code, report) =
    trace_probe("no-section", "X は、A しなければならない。", Some("常時"), Some("§2.99（`x`）、付録 Z"));
  assert_eq!(code, Some(1), "{report}");
  assert!(report.contains("docs/attractor.md:20: 出典の §2.99 が仕様の節の一覧にない"), "{report}");
  assert!(report.contains("docs/attractor.md:20: 出典の 付録 Z が仕様の節の一覧にない"), "{report}");
  let (code, report) = trace_probe("no-source", "X は、A しなければならない。", Some("常時"), None);
  assert_eq!(code, Some(1), "{report}");
  assert!(report.contains("req~probe~1 に出典の行がない"), "{report}");
  let (code, report) = trace_probe("empty-source", "X は、A しなければならない。", Some("常時"), Some("仕様にない"));
  assert_eq!(code, Some(1), "{report}");
  assert!(report.contains("出典の行に節がない: - 出典: 仕様にない"), "{report}");
}

#[test]
fn a_section_the_requirements_must_cover_without_a_requirement_fails() {
  let output = Tree::covered("uncited", |files| {
    files[1].1 = SECTIONS.replace("§2.13\tMinimal Examples\t対象外\t例", "§2.13\tMinimal Examples\t要求\t");
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("docs/attractor.sections.tsv:4: §2.13 を出典にした要求がない（扱いは 要求）"), "{report}");
}

#[test]
fn the_section_list_is_reported_by_its_handling() {
  let output = Tree::covered("sections", |_| {}).trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(0), "{report}");
  assert!(report.contains("仕様の節 4 個のうち、要求で扱う節 1 個、対象外 3 個、未着手 0 個"), "{report}");
}

#[test]
fn a_broken_section_list_fails() {
  for (label, sections, defect) in [
    (
      "no-reason",
      SECTIONS.replace("\t対象外\t例", "\t対象外\t"),
      "docs/attractor.sections.tsv:4: 節の一覧の行を読めない（対象外と未着手には理由が要る）",
    ),
    (
      "bad-kind",
      SECTIONS.replace("\t対象外\t別の", "\tあとで\t別の"),
      "docs/attractor.sections.tsv:5: 節の一覧の行を読めない",
    ),
    ("bad-section", SECTIONS.replace("§2.13\t", "2.13\t"), "docs/attractor.sections.tsv:4: 節の一覧の行を読めない"),
    (
      "twice",
      format!("{SECTIONS}§2.6\tNode Attributes\t要求\t\n"),
      "docs/attractor.sections.tsv:6: 節の一覧の行を読めない（§2.6 が2回ある）",
    ),
  ] {
    let output = Tree::covered(label, |files| files[1].1 = sections.clone()).trace();
    let report = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{label}: {report}");
    assert!(report.contains(defect), "{label}: {report}");
  }
  let output = Tree::covered("no-list", |files| files.retain(|(path, _)| !path.ends_with(".tsv"))).trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(report.contains("docs/attractor.sections.tsv がない（docs/attractor.md の出典の節の一覧）"), "{report}");
}

const NOT_ON_A_TEST: &str = "が走るテストの関数か MBT の driver の分岐の直前にない";

#[test]
fn a_utest_tag_on_a_running_test_passes() {
  for (path, text) in [
    ("crates/a/tests/max_retries.rs", "// [utest->req~total-attempts~1]\n/// Doc.\n#[test]\n#[allow(clippy::x)]\nfn total() {}\n"),
    ("crates/a/tests/max_retries.rs", "// [utest->req~total-attempts~1]\n#[test] // regression\nfn total() {}\n"),
    ("crates/a/tests/max_retries.rs", "//// [utest->req~total-attempts~1]\n#[test]\nfn total() {}\n"),
    (
      "crates/a/tests/max_retries.rs",
      "impl Driver for D {\n  fn step(&mut self, step: &Step) -> Result {\n    match false {\n      #[cfg(any())]\n      true => Ok(()),\n      _ => {\n        switch!(step {\n          // [utest->req~total-attempts~1]\n          resolve(text: String) => {},\n        })\n      }\n    }\n  }\n}\n\n#[quint_run(spec = \"m.qnt\")]\nfn run() -> impl Driver {}\n",
    ),
    ("crates/a/tests/max_retries.rs", "mod enabled {\n  // [utest->req~total-attempts~1]\n  #[test]\n  fn total() {}\n}\n"),
    ("crates/a/tests/max_retries.rs", "// [utest->req~total-attempts~1]\n#[test]\n#[doc = \"values[i]//suffix\"\n]\nfn total() {}\n"),
    ("crates/a/tests/max_retries.rs", "// [utest->req~total-attempts~1]\n#[test]\n#[doc = \"See:\nhttp://example.test/\"]\nfn total() {}\n"),
    ("crates/a/tests/max_retries.rs", "// [utest->req~total-attempts~1]\n#[test]\n#[doc = r#\"Example: \"//suffix\"#]\nfn total() {}\n"),
    (
      "crates/a/tests/max_retries.rs",
      "#![allow(dead_code)]\n#[quint_run(spec = \"m.qnt\")]\nfn run() -> impl Driver {}\n\nimpl Driver for D {\n  fn step(&mut self, step: &Step) -> Result {\n    switch!(step {\n      // [utest->req~total-attempts~1]\n      resolve(text: String) => {},\n    })\n  }\n}\n",
    ),
    ("crates/a/tests/max_retries.rs", "proptest! {\n  // [utest->req~total-attempts~1]\n  /// Doc.\n  #[test]\n  fn total(x in 0_u32..) {}\n}\n"),
    (
      "crates/a/tests/max_retries.rs",
      "impl Driver for D {\n  fn step(&mut self, step: &Step) -> Result {\n    switch!(step {\n      init => {},\n      // [utest->req~total-attempts~1]\n      resolve(text: String) => {},\n    })\n  }\n}\n\n#[quint_run(spec = \"m.qnt\")]\nfn run() -> impl Driver {}\n",
    ),
    ("crates/a/tests/names/main.rs", "mod total;\n"),
  ] {
    let output = Tree::covered("utest-ok", |files| {
      files.retain(|(name, _)| *name != "crates/a/tests/max_retries.rs");
      files.push((path, String::from(text)));
      if path.ends_with("main.rs") {
        files.push(("crates/a/tests/names/total.rs", String::from("// [utest->req~total-attempts~1]\n#[test]\nfn total() {}\n")));
      }
    })
    .trace();
    assert_eq!(output.status.code(), Some(0), "{text}: {}", stdout(&output));
  }
}

#[test]
fn a_utest_tag_that_is_not_on_a_running_test_fails() {
  for (label, text) in [
    ("helper", "// [utest->req~total-attempts~1]\nfn helper() {}\n#[test]\nfn total() {}\n"),
    ("ignored", "// [utest->req~total-attempts~1]\n#[test]\n#[ignore = \"weekly\"]\nfn total() {}\n"),
    ("cfg", "// [utest->req~total-attempts~1]\n#[cfg(any())]\n#[test]\nfn total() {}\n"),
    ("cfg-module", "#[cfg(any())]\nmod disabled {\n  // [utest->req~total-attempts~1]\n  #[test]\n  fn total() {}\n}\n"),
    ("cfg-attr", "// [utest->req~total-attempts~1]\n#[test]\n#[cfg_attr(not(feature = \"x\"), ignore)]\nfn total() {}\n"),
    ("in-body", "#[test]\nfn total() {\n  // [utest->req~total-attempts~1]\n  check();\n}\n"),
    (
      "ignored-driver",
      "impl Driver for D {\n  fn step(&mut self, step: &Step) -> Result {\n    switch!(step {\n      // [utest->req~total-attempts~1]\n      resolve(text: String) => {},\n    })\n  }\n}\n\n#[quint_run(spec = \"m.qnt\")]\n#[ignore = \"weekly\"]\nfn run() -> impl Driver {}\n",
    ),
    (
      "ignored-driver-with-comment",
      "impl Driver for D {\n  fn step(&mut self, step: &Step) -> Result {\n    switch!(step {\n      // [utest->req~total-attempts~1]\n      resolve(text: String) => {},\n    })\n  }\n}\n\n#[ignore = \"weekly\"]\n// Runs only in the weekly job.\n#[quint_run(spec = \"m.qnt\")]\nfn run() -> impl Driver {}\n",
    ),
  ] {
    let output = Tree::covered(label, |files| {
      files.retain(|(name, _)| *name != "crates/a/tests/max_retries.rs");
      files.push(("crates/a/tests/max_retries.rs", String::from(text)));
    })
    .trace();
    let report = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{label}: {report}");
    assert!(report.contains(&format!("[utest->req~total-attempts~1] {NOT_ON_A_TEST}")), "{label}: {report}");
  }
}

#[test]
fn a_utest_tag_in_a_file_no_test_target_reads_fails() {
  for (label, main) in
    [("no-main", None), ("not-declared", Some("mod other;\n")), ("commented-out", Some("// mod total;\n"))]
  {
    let output = Tree::covered(label, |files| {
      files.retain(|(name, _)| *name != "crates/a/tests/max_retries.rs");
      files.push((
        "crates/a/tests/names/total.rs",
        String::from("// [utest->req~total-attempts~1]\n#[test]\nfn total() {}\n"),
      ));
      if let Some(main) = main {
        files.push(("crates/a/tests/names/main.rs", String::from(main)));
      }
    })
    .trace();
    let report = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{label}: {report}");
    assert!(
      report.contains(
        "crates/a/tests/names/total.rs:1: [utest->req~total-attempts~1] のファイルはテストのターゲットから読まれない"
      ),
      "{label}: {report}"
    );
  }
}

#[test]
fn a_test_module_is_found_when_src_names_only_the_module_file() {
  let tree = Tree::covered("module-file", |files| {
    files.retain(|(name, _)| *name != "crates/a/tests/max_retries.rs");
    files.push(("crates/a/tests/names/main.rs", String::from("mod total;\n")));
    files.push((
      "crates/a/tests/names/total.rs",
      String::from("// [utest->req~total-attempts~1]\n#[test]\nfn total() {}\n"),
    ));
  });
  let output =
    tree.trace_with(&["--spec", "docs", "--src", "crates/a/src", "crates/a/tests/names/total.rs", "models", "lean"]);
  assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
}

#[test]
fn a_tag_inside_a_literal_is_not_a_tag_comment() {
  for (label, path, text) in [
    (
      "raw-doc",
      "crates/a/tests/max_retries.rs",
      "#[doc = r#\"\n// [utest->req~total-attempts~1]\n\"#]\n#[test]\nfn unrelated() {}\n",
    ),
    (
      "string",
      "crates/a/src/max_retries.rs",
      "pub fn total_attempts() {}\nconst S: &str = \"// [impl->req~total-attempts~1]\";\n",
    ),
    ("doc-comment", "crates/a/src/max_retries.rs", "/// [impl->req~total-attempts~1]\npub fn total_attempts() {}\n"),
    (
      "block-comment",
      "crates/a/tests/max_retries.rs",
      "/*\n// [utest->req~total-attempts~1]\n*/\n#[test]\nfn total() {}\n",
    ),
  ] {
    let output = Tree::covered(label, |files| {
      files.retain(|(name, _)| *name != path);
      files.push((path, String::from(text)));
    })
    .trace();
    let report = stdout(&output);
    assert_eq!(output.status.code(), Some(1), "{label}: {report}");
    assert!(report.contains("が行コメントの中にない"), "{label}: {report}");
  }
}

#[test]
fn a_section_left_pending_fails() {
  let output = Tree::covered("pending", |files| {
    files[1].1 = SECTIONS.replace("§3.5\tRetry Logic\t対象外\t別の文書で扱う", "§3.5\tRetry Logic\t未着手\t後で書く");
  })
  .trace();
  let report = stdout(&output);
  assert_eq!(output.status.code(), Some(1), "{report}");
  assert!(
    report.contains("docs/attractor.sections.tsv:5: §3.5 が未着手のまま（要求を書くか、理由を付けて対象外にする）"),
    "{report}"
  );
  assert!(report.contains("未着手 1 個"), "{report}");
}
