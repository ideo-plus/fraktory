//! The subscriptions and the entry jobs of a workflow, read as `scripts/test-workflow-triggers.mjs` read them.
//!
//! The reader knows only the fixed shape of the workflows of this repository: `on:` at the start of a line, each event
//! two spaces in with its settings four spaces in, `types: [...]` and `branches: [...]` on one line, and the jobs two
//! spaces in under `jobs:`. An entry job is a job without `needs:`; its `if:` is on one line or folded with `>-`, and
//! a job without `if:` runs (`${{ true }}`).

use std::collections::HashMap;

/// The `types:` and `branches:` of one event under `on:`. `None` when the event does not write the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Filter {
  pub(crate) types: Option<Vec<String>>,
  pub(crate) branches: Option<Vec<String>>,
}

/// What the triggers of a workflow are made of.
#[derive(Debug, Clone)]
pub(crate) struct Definition {
  pub(crate) triggers: HashMap<String, Filter>,
  pub(crate) entry_job_ifs: Vec<String>,
}

/// The lines of `text`, each with the `\n` that ends it. A last line without `\n` is left out, as the patterns of the
/// mjs needed the `\n`.
fn ended_lines(text: &str) -> Vec<&str> {
  let mut lines = Vec::new();
  let mut start = 0;
  while let Some(offset) = text[start..].find('\n') {
    lines.push(&text[start..start + offset]);
    start += offset + 1;
  }
  lines
}

fn spaces_then(line: &str, count: usize) -> Option<&str> {
  let rest = line.get(count..)?;
  line[..count].bytes().all(|byte| byte == b' ').then_some(rest)
}

/// `^ {count}(name):` with nothing after the colon, where the name is made of the given characters.
fn heading(line: &str, count: usize, allowed: fn(char) -> bool) -> Option<&str> {
  let name = spaces_then(line, count)?.strip_suffix(':')?;
  (!name.is_empty() && name.chars().all(allowed)).then_some(name)
}

/// The lines after `index` that start with `count` spaces (and, when `blank` holds, the empty lines).
fn block<'a>(lines: &[&'a str], index: usize, count: usize, blank: bool) -> Vec<&'a str> {
  lines[index + 1..]
    .iter()
    .take_while(|line| spaces_then(line, count).is_some() || (blank && line.is_empty()))
    .copied()
    .collect()
}

/// `^    key: \[(.*)\]$` split at the commas.
fn flow_list(block: &[&str], key: &str) -> Option<Vec<String>> {
  block.iter().find_map(|line| {
    let inner = spaces_then(line, 4)?.strip_prefix(key)?.strip_prefix(": [")?.strip_suffix(']')?;
    Some(inner.split(',').map(|item| item.trim().to_owned()).collect())
  })
}

fn read_job_if(block: &[&str]) -> String {
  for (index, line) in block.iter().enumerate() {
    if *line == "    if: >-" {
      let folded: Vec<&str> =
        block[index + 1..].iter().take_while(|line| spaces_then(line, 6).is_some()).copied().collect();
      if !folded.is_empty() {
        return folded.iter().map(|line| line.trim()).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ");
      }
    }
  }
  block
    .iter()
    .find_map(|line| {
      let rest = line.strip_prefix("    if: ")?;
      (!rest.starts_with(">-") && !rest.is_empty()).then(|| rest.to_owned())
    })
    .unwrap_or_else(|| "${{ true }}".to_owned())
}

/// Reads the subscriptions under `on:` and the `if:` of the entry jobs.
pub(crate) fn read(text: &str) -> Result<Definition, String> {
  let lines = ended_lines(text);
  let on = lines.iter().position(|line| *line == "on:").ok_or("on: が無い")?;
  let on_block: Vec<&str> =
    lines[on + 1..].iter().take_while(|line| line.is_empty() || line.starts_with([' ', '#'])).copied().collect();
  let mut triggers = HashMap::new();
  for (index, line) in on_block.iter().enumerate() {
    if let Some(name) = heading(line, 2, |c| c.is_ascii_lowercase() || c == '_') {
      let settings = block(&on_block, index, 4, false);
      triggers.insert(
        name.to_owned(),
        Filter { types: flow_list(&settings, "types"), branches: flow_list(&settings, "branches") },
      );
    }
  }
  let jobs = lines.iter().position(|line| *line == "jobs:").ok_or("jobs: が無い")?;
  let jobs_block = &lines[jobs + 1..];
  let mut entry_job_ifs = Vec::new();
  for (index, line) in jobs_block.iter().enumerate() {
    if heading(line, 2, |c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-').is_some() {
      let job = block(jobs_block, index, 4, true);
      if !job.iter().any(|line| line.starts_with("    needs:")) {
        entry_job_ifs.push(read_job_if(&job));
      }
    }
  }
  Ok(Definition { triggers, entry_job_ifs })
}
