//! Traces requirements written in the OpenFastTrace Markdown notation to the coverage tags in the code, the tests,
//! the Quint models, and the Lean proofs.
//!
//! OpenFastTrace itself does not read tags in `.qnt` and `.lean` files, so this tool reads the same notation for
//! those files too. The rules are in `docs/requirements/README.md`.
//!
//! Usage: `req-trace --spec <file or dir>... --src <file or dir>...`. A directory given to `--spec` is read for every
//! Markdown file except `README.md`, and a directory given to `--src` for every `.rs`, `.qnt`, and `.lean` file.
//! Hidden files and directories (such as `.lake`) are skipped, and a symbolic link under a directory is an error.
//!
//! Exits with 0 when every requirement is covered by every artifact type it needs and every tag points to a
//! requirement that needs its type, with 1 when there is a defect, and with 2 on a usage or I/O error.

use std::{
  collections::{BTreeMap, BTreeSet},
  fmt, fs,
  path::{Path, PathBuf},
  process::ExitCode,
};

/// The file extensions whose comments may hold coverage tags.
const SOURCE_EXTENSIONS: [&str; 3] = ["rs", "qnt", "lean"];

/// Where a tag of each artifact type may sit. A tag in another kind of file would claim coverage that the file cannot
/// give, such as a test tag in the production code.
#[derive(Debug)]
struct Placement {
  artifact_type: &'static str,
  extension: &'static str,
  /// A directory that must appear somewhere in the path.
  directory: Option<&'static str>,
}

static PLACEMENTS: [Placement; 4] = [
  Placement { artifact_type: "impl", extension: "rs", directory: Some("src") },
  Placement { artifact_type: "utest", extension: "rs", directory: Some("tests") },
  Placement { artifact_type: "qnt", extension: "qnt", directory: None },
  Placement { artifact_type: "lean", extension: "lean", directory: None },
];

impl Placement {
  fn of(artifact_type: &str) -> Option<&'static Self> {
    PLACEMENTS.iter().find(|placement| placement.artifact_type == artifact_type)
  }

  fn admits(&self, path: &Path) -> bool {
    has_extension(path, &[self.extension])
      && self.directory.is_none_or(|directory| path.components().any(|component| component.as_os_str() == directory))
  }
}

impl fmt::Display for Placement {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self.directory {
      | Some(directory) => write!(f, "{directory}/ の下の .{} のファイル", self.extension),
      | None => write!(f, ".{} のファイル", self.extension),
    }
  }
}

/// The marker that starts the requirement part of an id, both in a requirement and in a tag.
const REQUIREMENT_MARKER: &str = "req~";

/// A place in a file.
#[derive(Debug, Clone)]
struct Location {
  path: PathBuf,
  line: usize,
}

impl fmt::Display for Location {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}:{}", self.path.display(), self.line)
  }
}

/// The id of a requirement: `req~<name>~<revision>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct RequirementId {
  name: String,
  revision: u32,
}

impl RequirementId {
  /// Parses `req~<name>~<revision>` with nothing before or after it.
  fn parse(text: &str) -> Option<Self> {
    let rest = text.strip_prefix(REQUIREMENT_MARKER)?;
    let (name, revision) = rest.split_once('~')?;
    let valid_name = name.starts_with(|c: char| c.is_ascii_lowercase())
      && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let valid_revision = !revision.is_empty() && revision.bytes().all(|b| b.is_ascii_digit());
    if !valid_name || !valid_revision {
      return None;
    }
    Some(Self { name: name.to_owned(), revision: revision.parse().ok()? })
  }
}

impl fmt::Display for RequirementId {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{REQUIREMENT_MARKER}{}~{}", self.name, self.revision)
  }
}

/// A requirement and the artifact types that must cover it.
#[derive(Debug)]
struct Requirement {
  id: RequirementId,
  needs: BTreeSet<String>,
  location: Location,
}

/// A coverage tag `[<artifact type>->req~<name>~<revision>]` found in a source file.
#[derive(Debug)]
struct CoverageTag {
  artifact_type: String,
  target: RequirementId,
  location: Location,
}

impl fmt::Display for CoverageTag {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "[{}->{}]", self.artifact_type, self.target)
  }
}

/// A reason the trace fails.
#[derive(Debug)]
enum Defect {
  NoRequirements,
  DuplicateRequirement { name: String, first: Location, second: Location },
  MissingNeeds { id: RequirementId, location: Location },
  MalformedNeeds { location: Location, line: String },
  MalformedRequirement { location: Location, line: String },
  MalformedTag { location: Location, line: String },
  Uncovered { id: RequirementId, artifact_type: String, location: Location },
  Orphaned { tag: CoverageTag, known_revision: Option<u32> },
  Unwanted { tag: CoverageTag },
  UnknownType { tag: CoverageTag },
  Misplaced { tag: CoverageTag, placement: &'static Placement },
}

impl fmt::Display for Defect {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      | Self::NoRequirements => write!(f, "要求が1件も見つからない"),
      | Self::DuplicateRequirement { name, first, second } => {
        write!(f, "要求の名前 {name} が2回定義されている: {first} と {second}")
      },
      | Self::MissingNeeds { id, location } => write!(f, "{location}: {id} に Needs: の行がない"),
      | Self::MalformedNeeds { location, line } => write!(f, "{location}: Needs: の行を読めない: {line}"),
      | Self::MalformedRequirement { location, line } => write!(f, "{location}: 要求の識別子を読めない: {line}"),
      | Self::MalformedTag { location, line } => write!(f, "{location}: タグを読めない: {line}"),
      | Self::Uncovered { id, artifact_type, location } => {
        write!(f, "{location}: {id} を覆う {artifact_type} のタグがない")
      },
      | Self::Orphaned { tag, known_revision: Some(revision) } => {
        write!(f, "{}: {tag} の版が要求と違う（要求の版は {revision}）", tag.location)
      },
      | Self::Orphaned { tag, known_revision: None } => {
        write!(f, "{}: {tag} の指す要求がない", tag.location)
      },
      | Self::Unwanted { tag } => {
        write!(f, "{}: {tag} の種類 {} を要求の Needs: が挙げていない", tag.location, tag.artifact_type)
      },
      | Self::UnknownType { tag } => {
        let known: Vec<&str> = PLACEMENTS.iter().map(|placement| placement.artifact_type).collect();
        write!(
          f,
          "{}: {tag} の種類 {} を知らない（使える種類は {}）",
          tag.location,
          tag.artifact_type,
          known.join("、")
        )
      },
      | Self::Misplaced { tag, placement } => {
        write!(f, "{}: {tag} は {placement}にしか置けない", tag.location)
      },
    }
  }
}

/// The command line: requirement files and source directories.
struct Arguments {
  specs: Vec<PathBuf>,
  sources: Vec<PathBuf>,
}

impl Arguments {
  fn parse(arguments: impl Iterator<Item = String>) -> Result<Self, String> {
    let mut specs = Vec::new();
    let mut sources = Vec::new();
    let mut target: Option<&mut Vec<PathBuf>> = None;
    for argument in arguments {
      match argument.as_str() {
        | "--spec" => target = Some(&mut specs),
        | "--src" => target = Some(&mut sources),
        | _ => match target.as_deref_mut() {
          | Some(paths) => paths.push(PathBuf::from(argument)),
          | None => return Err(format!("--spec か --src の前に引数がある: {argument}")),
        },
      }
    }
    if specs.is_empty() || sources.is_empty() {
      return Err(String::from(
        "使い方: req-trace --spec <ファイルかディレクトリ>... --src <ファイルかディレクトリ>...",
      ));
    }
    Ok(Self { specs, sources })
  }
}

fn main() -> ExitCode {
  let arguments = match Arguments::parse(std::env::args().skip(1)) {
    | Ok(arguments) => arguments,
    | Err(message) => {
      eprintln!("{message}");
      return ExitCode::from(2);
    },
  };
  match run(&arguments) {
    | Ok(true) => ExitCode::SUCCESS,
    | Ok(false) => ExitCode::from(1),
    | Err(message) => {
      eprintln!("{message}");
      ExitCode::from(2)
    },
  }
}

/// Reads every file, prints the trace, and returns whether it has no defect.
fn run(arguments: &Arguments) -> Result<bool, String> {
  let mut defects = Vec::new();
  let mut requirements = Vec::new();
  for root in &arguments.specs {
    for file in files_under(root, is_requirements_file)? {
      let text = read(&file)?;
      requirements.extend(read_requirements(&file, &text, &mut defects));
    }
  }
  let mut tags = Vec::new();
  for root in &arguments.sources {
    for file in files_under(root, is_source_file)? {
      let text = read(&file)?;
      tags.extend(read_tags(&file, &text, &mut defects));
    }
  }
  let tag_counts = check(&requirements, tags, &mut defects);
  print_summary(&requirements, &tag_counts, &defects);
  Ok(defects.is_empty())
}

fn read(path: &Path) -> Result<String, String> {
  fs::read_to_string(path).map_err(|error| format!("{} を読めない: {error}", path.display()))
}

/// Reads requirements in the OpenFastTrace Markdown notation: a line that is only `req~<name>~<revision>` (backticks
/// around it are allowed) starts a requirement, and a `Needs:` line lists the artifact types that must cover it.
fn read_requirements(path: &Path, text: &str, defects: &mut Vec<Defect>) -> Vec<Requirement> {
  let mut requirements: Vec<Requirement> = Vec::new();
  for (index, line) in text.lines().enumerate() {
    let location = Location { path: path.to_owned(), line: index + 1 };
    let trimmed = line.trim();
    if let Some(list) = trimmed.strip_prefix("Needs:") {
      let needs: BTreeSet<String> = list.split(',').map(|item| item.trim().to_owned()).collect();
      let readable = needs.iter().all(|item| Placement::of(item).is_some());
      match requirements.last_mut() {
        | Some(requirement) if readable && requirement.needs.is_empty() => requirement.needs = needs,
        | _ => defects.push(Defect::MalformedNeeds { location, line: line.to_owned() }),
      }
    } else if trimmed.contains(REQUIREMENT_MARKER) {
      match RequirementId::parse(trimmed.trim_matches('`')) {
        | Some(id) => requirements.push(Requirement { id, needs: BTreeSet::new(), location }),
        | None => defects.push(Defect::MalformedRequirement { location, line: line.to_owned() }),
      }
    }
  }
  requirements
}

fn is_artifact_type(text: &str) -> bool {
  text.starts_with(|c: char| c.is_ascii_lowercase())
    && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// Whether the file holds requirements: a Markdown file other than the `README.md` that explains the notation.
fn is_requirements_file(path: &Path) -> bool {
  has_extension(path, &["md"]) && path.file_name().is_some_and(|name| name != "README.md")
}

/// Whether the file may hold coverage tags.
fn is_source_file(path: &Path) -> bool {
  has_extension(path, &SOURCE_EXTENSIONS)
}

fn has_extension(path: &Path, extensions: &[&str]) -> bool {
  path.extension().and_then(|extension| extension.to_str()).is_some_and(|extension| extensions.contains(&extension))
}

/// `root` itself when it is a file, or every file under it that `wanted` accepts, in a stable order. Hidden files and
/// directories are skipped. A missing root and a symbolic link under it are errors, so that a typo in the command line
/// cannot pass the trace by reading nothing, and a link cannot bring in files from outside the root.
fn files_under(root: &Path, wanted: fn(&Path) -> bool) -> Result<Vec<PathBuf>, String> {
  if root.is_file() {
    return Ok(vec![root.to_owned()]);
  }
  let mut files = Vec::new();
  let mut pending = vec![root.to_owned()];
  while let Some(directory) = pending.pop() {
    let entries = fs::read_dir(&directory).map_err(|error| format!("{} を読めない: {error}", directory.display()))?;
    for entry in entries {
      let entry = entry.map_err(|error| format!("{} を読めない: {error}", directory.display()))?;
      let path = entry.path();
      if entry.file_name().to_string_lossy().starts_with('.') {
        continue;
      }
      let file_type = entry.file_type().map_err(|error| format!("{} を読めない: {error}", path.display()))?;
      if file_type.is_symlink() {
        return Err(format!("{} はシンボリックリンクなので読まない（走査する場所の外を読まないため）", path.display()));
      }
      if file_type.is_dir() {
        pending.push(path);
      } else if wanted(&path) {
        files.push(path);
      }
    }
  }
  files.sort();
  Ok(files)
}

/// Reads the coverage tags in a source file. Every `req~` in a source file must be part of a tag, so that a broken tag
/// fails the trace instead of being skipped.
fn read_tags(path: &Path, text: &str, defects: &mut Vec<Defect>) -> Vec<CoverageTag> {
  let mut tags = Vec::new();
  for (index, line) in text.lines().enumerate() {
    let location = Location { path: path.to_owned(), line: index + 1 };
    for (start, _) in line.match_indices(REQUIREMENT_MARKER) {
      match parse_tag(line, start) {
        | Some((artifact_type, target)) => tags.push(CoverageTag { artifact_type, target, location: location.clone() }),
        | None => defects.push(Defect::MalformedTag { location: location.clone(), line: line.trim().to_owned() }),
      }
    }
  }
  tags
}

/// Parses the tag `[<artifact type>->req~<name>~<revision>]` around the `req~` that starts at `marker`.
fn parse_tag(line: &str, marker: usize) -> Option<(String, RequirementId)> {
  let before = line[..marker].strip_suffix("->")?;
  let open = before.rfind('[')?;
  let artifact_type = &before[open + 1..];
  let close = marker + line[marker..].find(']')?;
  let target = RequirementId::parse(&line[marker..close])?;
  is_artifact_type(artifact_type).then(|| (artifact_type.to_owned(), target))
}

/// Matches the tags to the requirements, and returns the number of tags that cover a requirement, by artifact type.
fn check(requirements: &[Requirement], tags: Vec<CoverageTag>, defects: &mut Vec<Defect>) -> BTreeMap<String, usize> {
  if requirements.is_empty() {
    defects.push(Defect::NoRequirements);
  }
  let mut by_name: BTreeMap<&str, &Requirement> = BTreeMap::new();
  for requirement in requirements {
    match by_name.get(requirement.id.name.as_str()) {
      | Some(first) => defects.push(Defect::DuplicateRequirement {
        name: requirement.id.name.clone(),
        first: first.location.clone(),
        second: requirement.location.clone(),
      }),
      | None => {
        by_name.insert(&requirement.id.name, requirement);
      },
    }
    if requirement.needs.is_empty() {
      defects.push(Defect::MissingNeeds { id: requirement.id.clone(), location: requirement.location.clone() });
    }
  }
  let mut covered: BTreeSet<(&RequirementId, String)> = BTreeSet::new();
  let mut tag_counts: BTreeMap<String, usize> = BTreeMap::new();
  for tag in tags {
    match Placement::of(&tag.artifact_type) {
      | None => {
        defects.push(Defect::UnknownType { tag });
        continue;
      },
      | Some(placement) if !placement.admits(&tag.location.path) => {
        defects.push(Defect::Misplaced { tag, placement });
        continue;
      },
      | Some(_) => {},
    }
    match by_name.get(tag.target.name.as_str()) {
      | None => defects.push(Defect::Orphaned { tag, known_revision: None }),
      | Some(requirement) if requirement.id.revision != tag.target.revision => {
        defects.push(Defect::Orphaned { tag, known_revision: Some(requirement.id.revision) })
      },
      | Some(requirement) if !requirement.needs.contains(&tag.artifact_type) => defects.push(Defect::Unwanted { tag }),
      | Some(requirement) => {
        *tag_counts.entry(tag.artifact_type.clone()).or_default() += 1;
        covered.insert((&requirement.id, tag.artifact_type));
      },
    }
  }
  for requirement in requirements {
    for artifact_type in &requirement.needs {
      if !covered.contains(&(&requirement.id, artifact_type.clone())) {
        defects.push(Defect::Uncovered {
          id: requirement.id.clone(),
          artifact_type: artifact_type.clone(),
          location: requirement.location.clone(),
        });
      }
    }
  }
  tag_counts
}

/// Prints the defects, then the number of requirements, how many are covered, and the breakdown by artifact type.
/// The tag counts leave out the tags that are defects.
fn print_summary(requirements: &[Requirement], tag_counts: &BTreeMap<String, usize>, defects: &[Defect]) {
  for defect in defects {
    println!("NG {defect}");
  }
  let uncovered: BTreeSet<&RequirementId> = defects
    .iter()
    .filter_map(|defect| match defect {
      | Defect::Uncovered { id, .. } => Some(id),
      | _ => None,
    })
    .collect();
  let mut needed: BTreeMap<&str, usize> = BTreeMap::new();
  let mut missing: BTreeMap<&str, usize> = BTreeMap::new();
  for requirement in requirements {
    for artifact_type in &requirement.needs {
      *needed.entry(artifact_type).or_default() += 1;
    }
  }
  for defect in defects {
    if let Defect::Uncovered { artifact_type, .. } = defect {
      *missing.entry(artifact_type).or_default() += 1;
    }
  }
  let covered_count = requirements
    .iter()
    .filter(|requirement| !requirement.needs.is_empty() && !uncovered.contains(&requirement.id))
    .count();
  println!("要求 {} 件、すべての種類で覆われた要求 {covered_count} 件", requirements.len());
  for (artifact_type, count) in &needed {
    let missing_count = missing.get(artifact_type).copied().unwrap_or_default();
    let tag_count = tag_counts.get(*artifact_type).copied().unwrap_or_default();
    println!(
      "  {artifact_type}: 必要とする要求 {count} 件、覆われた要求 {} 件、タグ {tag_count} 個",
      count - missing_count
    );
  }
  if defects.is_empty() {
    println!("OK");
  } else {
    println!("NG 欠陥 {} 件", defects.len());
  }
}
