//! Whether a `utest` tag sits on a test that runs: a `#[test]` function (a proptest function included), or an action
//! branch of an MBT driver that a `#[quint_run]` test drives, in a file that a test target compiles.
//!
//! The check reads lines, not the Rust syntax: a tag is a comment, and the body of `proptest!` is not Rust items.

use std::{
  collections::BTreeMap,
  path::{Component, Path, PathBuf},
};

/// Where the tag on line `index` (from 0) of `lines` sits.
pub fn tag_is_on_running_test(lines: &[&str], index: usize) -> bool {
  let (attributes, next) = attributes_after(lines, index + 1);
  let Some(code) = next.map(|next| lines[next].trim()) else {
    return false;
  };
  if is_function(code) {
    return attributes.iter().any(|attribute| is_test_attribute(attribute)) && !is_ignored(&attributes);
  }
  is_driver_branch(code) && lines[..index].iter().any(|line| line.contains("switch!(")) && runs_quint_test(lines)
}

/// The attributes from line `start` on, skipping comments, and the line of the code after them.
fn attributes_after(lines: &[&str], start: usize) -> (Vec<String>, Option<usize>) {
  let mut attributes = Vec::new();
  let mut line = start;
  while line < lines.len() {
    let text = lines[line].trim();
    if text.starts_with("//") {
      line += 1;
    } else if text.starts_with("#[") {
      let mut attribute = String::from(text);
      while !attribute.ends_with(']') && line + 1 < lines.len() {
        line += 1;
        attribute.push_str(lines[line].trim());
      }
      attributes.push(attribute);
      line += 1;
    } else {
      return (attributes, Some(line));
    }
  }
  (attributes, None)
}

fn is_function(code: &str) -> bool {
  let mut rest = code;
  for qualifier in ["pub(crate) ", "pub ", "const ", "async ", "unsafe "] {
    rest = rest.strip_prefix(qualifier).unwrap_or(rest);
  }
  rest.starts_with("fn ")
}

fn is_test_attribute(attribute: &str) -> bool {
  attribute == "#[test]" || attribute.starts_with("#[quint_run(")
}

fn is_ignored(attributes: &[String]) -> bool {
  attributes.iter().any(|attribute| attribute.starts_with("#[ignore"))
}

/// A branch of `switch!` in a driver: `<action> => ...` or `<action>(<parameters>) => ...`.
fn is_driver_branch(code: &str) -> bool {
  let Some((pattern, _)) = code.split_once("=>") else {
    return false;
  };
  let pattern = pattern.trim();
  let action = match pattern.split_once('(') {
    | Some((action, _)) if pattern.ends_with(')') => action,
    | Some(_) => return false,
    | None => pattern,
  };
  action.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
    && action.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether the file has a `#[quint_run]` function that is not ignored, so that its driver runs.
fn runs_quint_test(lines: &[&str]) -> bool {
  (0..lines.len()).any(|line| {
    let (attributes, next) = attributes_after(lines, line);
    let starts_attributes =
      lines[line].trim().starts_with("#[") && (line == 0 || !lines[line - 1].trim().starts_with("#["));
    starts_attributes
      && next.is_some_and(|next| is_function(lines[next].trim()))
      && attributes.iter().any(|attribute| attribute.starts_with("#[quint_run("))
      && !is_ignored(&attributes)
  })
}

/// Whether a test target compiles the file: a file right under a `tests` directory, the `main.rs` of a directory
/// under it, or a file that such a `main.rs` declares with `mod`. `sources` holds every source file that was read.
pub fn is_compiled_by_test_target(path: &Path, sources: &BTreeMap<PathBuf, String>) -> bool {
  let components: Vec<Component<'_>> = path.components().collect();
  let Some(tests) = components.iter().rposition(|component| component.as_os_str() == "tests") else {
    return false;
  };
  match &components[tests + 1..] {
    | [_] => true,
    | [_, file] if file.as_os_str() == "main.rs" => true,
    | [directory, file] => {
      let main: PathBuf = components[..=tests].iter().collect::<PathBuf>().join(directory).join("main.rs");
      let Some(module) = Path::new(file.as_os_str()).file_stem().and_then(|stem| stem.to_str()) else {
        return false;
      };
      sources.get(&main).is_some_and(|text| text.lines().any(|line| declares_module(line.trim(), module)))
    },
    | _ => false,
  }
}

fn declares_module(line: &str, module: &str) -> bool {
  let mut rest = line;
  for visibility in ["pub(crate) ", "pub "] {
    rest = rest.strip_prefix(visibility).unwrap_or(rest);
  }
  rest == format!("mod {module};")
}
