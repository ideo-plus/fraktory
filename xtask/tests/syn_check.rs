//! Integration tests for `scripts/syn-check.sh` covering all 14 negative-control cases.
//!
//! Each test copies `crates/` into an isolated temporary directory, injects a single rule
//! violation (or passes an invalid path), and verifies the exit code, the exact sorted set of
//! `(rule, path, line)` violations, and `0 parse failures`.
//!
//! All tests are marked `#[ignore = "requires syn-check"]` so `cargo test --workspace` succeeds
//! in environments without `syn-check` (such as the Spark check container), while
//! `scripts/test-syn-check.sh` runs them explicitly via `-- --ignored`.

use std::{
  env, fs,
  path::{Path, PathBuf},
  process::{Command, Output},
  sync::atomic::{AtomicUsize, Ordering},
};

const DOMAIN: &str = "crates/fraktory-domain";
static NEXT_SANDBOX_ID: AtomicUsize = AtomicUsize::new(0);

fn repo_root() -> PathBuf {
  Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("workspace root").to_path_buf()
}

fn copy_dir_all(src: &Path, dst: &Path) {
  fs::create_dir_all(dst).expect("create destination directory");
  for entry in fs::read_dir(src).expect("read source directory") {
    let entry = entry.expect("read directory entry");
    let src_path = entry.path();
    let dst_path = dst.join(entry.file_name());
    if entry.file_type().expect("read file type").is_dir() {
      copy_dir_all(&src_path, &dst_path);
    } else {
      fs::copy(&src_path, &dst_path).expect("copy file");
    }
  }
}

struct Sandbox {
  dir: PathBuf,
}

impl Drop for Sandbox {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

impl Sandbox {
  fn new() -> Self {
    let id = NEXT_SANDBOX_ID.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("xtask-syn-check-{}-{id}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create sandbox directory");
    copy_dir_all(&repo_root().join("crates"), &dir.join("crates"));
    Self { dir }
  }

  fn append_line(&self, rel: &str, text: &str) -> usize {
    let path = self.dir.join(rel);
    let mut content = fs::read_to_string(&path).expect("read target file");
    content.push_str(text);
    content.push('\n');
    fs::write(&path, &content).expect("write target file");
    content.bytes().filter(|&b| b == b'\n').count()
  }

  fn append_lines(&self, rel: &str, lines: &[&str]) {
    let path = self.dir.join(rel);
    let mut content = fs::read_to_string(&path).expect("read target file");
    for line in lines {
      content.push_str(line);
      content.push('\n');
    }
    fs::write(&path, &content).expect("write target file");
  }

  fn insert_after(&self, rel: &str, after: usize, text: &str) -> usize {
    let path = self.dir.join(rel);
    let content = fs::read_to_string(&path).expect("read target file");
    let mut out = String::with_capacity(content.len() + text.len() + 1);
    let mut inserted = false;
    for (index, line) in content.lines().enumerate() {
      out.push_str(line);
      out.push('\n');
      if index + 1 == after {
        out.push_str(text);
        out.push('\n');
        inserted = true;
      }
    }
    assert!(inserted, "line {after} does not exist in {rel}");
    fs::write(&path, out).expect("write target file");
    after + 1
  }

  fn write_file(&self, rel: &str, lines: &[&str]) {
    let path = self.dir.join(rel);
    if let Some(parent) = path.parent() {
      fs::create_dir_all(parent).expect("create parent directory");
    }
    let mut content = String::new();
    for line in lines {
      content.push_str(line);
      content.push('\n');
    }
    fs::write(&path, content).expect("write file");
  }

  fn run_syn_check(&self, args: &[&str]) -> Output {
    Command::new("bash")
      .arg(repo_root().join("scripts/syn-check.sh"))
      .args(args)
      .current_dir(&self.dir)
      .output()
      .expect("run scripts/syn-check.sh")
  }

  fn assert_crates(&self, want_status: i32, expected: &[(&str, String, usize)]) {
    let output = self.run_syn_check(&["crates"]);
    let combined = combine_output(&output);
    let mut got: Vec<(String, String, usize)> = combined
      .lines()
      .filter_map(parse_violation)
      .map(|(rule, path, line)| (rule.to_owned(), path.to_owned(), line))
      .collect();
    got.sort();

    let mut want: Vec<(String, String, usize)> =
      expected.iter().map(|(rule, path, line)| ((*rule).to_owned(), path.clone(), *line)).collect();
    want.sort();

    let summary = combined.lines().last().unwrap_or("");
    assert_eq!(
      output.status.code(),
      Some(want_status),
      "unexpected exit status\nexpected violations: {want:?}\nactual violations: {got:?}\noutput:\n{combined}"
    );
    assert_eq!(got, want, "violation mismatch\noutput:\n{combined}");
    assert!(
      summary.contains(" 0 parse failures,"),
      "expected summary with ' 0 parse failures,', got: {summary:?}\noutput:\n{combined}"
    );
  }
}

fn combine_output(output: &Output) -> String {
  let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
  let stderr = String::from_utf8_lossy(&output.stderr);
  if !stderr.is_empty() {
    if !combined.is_empty() && !combined.ends_with('\n') {
      combined.push('\n');
    }
    combined.push_str(&stderr);
  }
  combined
}

/// Parses `<path>:<line>:<col>: <rule>: <message>` into `(rule, path, line)`.
fn parse_violation(line: &str) -> Option<(&str, &str, usize)> {
  let (path, rest) = line.split_once(':')?;
  if path.is_empty() {
    return None;
  }
  let (line_str, rest) = rest.split_once(':')?;
  if line_str.is_empty() || !line_str.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  let (col_str, rest) = rest.split_once(": ")?;
  if col_str.is_empty() || !col_str.bytes().all(|b| b.is_ascii_digit()) {
    return None;
  }
  let (rule, _msg) = rest.split_once(": ")?;
  if rule.is_empty() || !rule.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
    return None;
  }
  let line_num = line_str.parse::<usize>().ok()?;
  Some((rule, path, line_num))
}

#[test]
#[ignore = "requires syn-check"]
fn clean_crates_passes() {
  let sb = Sandbox::new();
  sb.assert_crates(0, &[]);
}

#[test]
#[ignore = "requires syn-check"]
fn module_wiring_rejects_external_pub_use() {
  let sb = Sandbox::new();
  let file = format!("{DOMAIN}/src/attractor.rs");
  let line = sb.append_line(&file, "pub use alloc::string::String;");
  sb.assert_crates(1, &[("module-wiring", file, line)]);
}

#[test]
#[ignore = "requires syn-check"]
fn module_wiring_rejects_grandchild_reexport() {
  let sb = Sandbox::new();
  let file = format!("{DOMAIN}/src/lib.rs");
  let line = sb.append_line(&file, "pub use attractor::NodeId;");
  sb.assert_crates(1, &[("module-wiring", file, line)]);
}

#[test]
#[ignore = "requires syn-check"]
fn module_wiring_rejects_super_pub_use_from_leaf() {
  let sb = Sandbox::new();
  let file = format!("{DOMAIN}/src/attractor/timeout.rs");
  let line = sb.insert_after(&file, 1, "pub use super::node_id::NodeId;");
  sb.assert_crates(1, &[("module-wiring", file, line)]);
}

#[test]
#[ignore = "requires syn-check"]
fn module_wiring_rejects_prelude_reexport() {
  let sb = Sandbox::new();
  let lib = format!("{DOMAIN}/src/lib.rs");
  let prelude = format!("{DOMAIN}/src/prelude.rs");
  let line = sb.append_line(&lib, "pub mod prelude;");
  sb.write_file(&prelude, &["pub use crate::attractor::NodeId;"]);
  sb.assert_crates(1, &[("module-wiring", lib, line), ("module-wiring", prelude, 1)]);
}

#[test]
#[ignore = "requires syn-check"]
fn module_wiring_inspects_modules_under_target_directory() {
  let sb = Sandbox::new();
  sb.append_line(&format!("{DOMAIN}/src/lib.rs"), "mod target;");
  sb.write_file(&format!("{DOMAIN}/src/target.rs"), &["mod value;", "", "pub use value::Value;"]);
  let value = format!("{DOMAIN}/src/target/value.rs");
  sb.write_file(&value, &["pub use alloc::string::String;", "", "pub struct Value;"]);
  sb.assert_crates(1, &[("module-wiring", value, 1)]);
}

#[test]
#[ignore = "requires syn-check"]
fn rustdoc_rejects_japanese_doc_comment() {
  let sb = Sandbox::new();
  let file = format!("{DOMAIN}/src/attractor/decimal.rs");
  sb.append_line(&file, "");
  let line = sb.append_line(&file, "/// 日本語の説明。");
  sb.append_line(&file, "pub(super) const fn probe() {}");
  sb.assert_crates(1, &[("rustdoc", file, line)]);
}

#[test]
#[ignore = "requires syn-check"]
fn type_per_file_rejects_second_public_type() {
  let sb = Sandbox::new();
  let file = format!("{DOMAIN}/src/attractor/shape.rs");
  sb.append_line(&file, "");
  sb.append_line(&file, "/// A second public type.");
  let line = sb.append_line(&file, "pub struct Extra;");
  sb.assert_crates(1, &[("type-per-file", file, line)]);
}

#[test]
#[ignore = "requires syn-check"]
fn tests_location_rejects_inline_test_module() {
  let sb = Sandbox::new();
  let file = format!("{DOMAIN}/src/attractor/node_id.rs");
  sb.append_line(&file, "");
  sb.append_line(&file, "#[cfg(test)]");
  let line = sb.append_line(&file, "mod tests {}");
  sb.assert_crates(1, &[("tests-location", file, line)]);
}

#[test]
#[ignore = "requires syn-check"]
fn module_examples_rejects_example_binary() {
  let sb = Sandbox::new();
  let file = format!("{DOMAIN}/examples/demo.rs");
  sb.write_file(&file, &["fn main() {}"]);
  sb.assert_crates(1, &[("module-examples", file, 1)]);
}

#[test]
#[ignore = "requires syn-check"]
fn cfg_std_forbid_rejects_use_std_in_kernel() {
  let sb = Sandbox::new();
  sb.append_line(&format!("{DOMAIN}/src/lib.rs"), "mod kernel;");
  let file = format!("{DOMAIN}/src/kernel.rs");
  sb.write_file(&file, &["use std::vec::Vec;"]);
  sb.assert_crates(1, &[("cfg-std-forbid", file, 1)]);
}

#[test]
#[ignore = "requires syn-check"]
fn port_adaptor_boundary_rejects_kernel_api_in_adaptor() {
  let sb = Sandbox::new();
  sb.append_line(&format!("{DOMAIN}/src/lib.rs"), "mod adaptor;");
  sb.write_file(&format!("{DOMAIN}/src/adaptor.rs"), &["mod store;", "", "pub use store::Store;"]);
  let file = format!("{DOMAIN}/src/adaptor/store.rs");
  sb.write_file(
    &file,
    &["use crate::kernel::RegistryApi;", "", "/// Probe.", "pub struct Store {", "  registry: RegistryApi,", "}"],
  );
  sb.assert_crates(1, &[("port-adaptor-boundary", file, 5)]);
}

#[test]
#[ignore = "requires syn-check"]
fn lock_callback_rejects_callback_while_holding_guard() {
  let sb = Sandbox::new();
  let file = format!("{DOMAIN}/src/attractor/timeout.rs");
  let start = sb.append_line(&file, "");
  sb.append_lines(
    &file,
    &[
      "struct Guarded<T> {",
      "  inner: spin::Mutex<T>,",
      "}",
      "",
      "impl<T> Guarded<T> {",
      "  fn with(&self, f: impl Fn(&T)) {",
      "    let guard = self.inner.lock();",
      "    f(&guard);",
      "  }",
      "}",
    ],
  );
  sb.assert_crates(1, &[("lock-callback", file, start + 8)]);
}

#[test]
#[ignore = "requires syn-check"]
fn missing_path_fails_even_when_other_paths_have_rs_files() {
  let sb = Sandbox::new();
  let output = sb.run_syn_check(&["crates", "missing-directory"]);
  assert!(
    !output.status.success(),
    "expected non-zero exit status for missing path\noutput:\n{}",
    combine_output(&output)
  );
}
