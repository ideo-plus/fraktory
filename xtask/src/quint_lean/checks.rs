//! Checks of the checks: the negative controls (`controls`) and the mutation testing (`mutants`) of the Quint to
//! Lean translation. Both are described in `docs/quint-lean.md`.

use std::{
  env, fs,
  path::{Path, PathBuf},
  process::{self, Command},
  time::Instant,
};

use quint_lean::Json;

use super::{generate, lean_output, read, standalone, write, SPECS};

const PROOFS: &str = "verification/lean/FraktoryVerification/Quint/ValueRules.lean";
const GENERATED: &str = "verification/lean/FraktoryVerification/Quint/Generated/ValueRules.lean";
const ACTION_TRANSLATION: &str = "crates/quint-lean/src/translate/action.rs";

/// A temporary directory that is removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
  fn new(name: &str) -> Result<Scratch, String> {
    let dir = env::temp_dir().join(format!("fraktory-quint-lean-{name}-{}", process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    Ok(Scratch(dir))
  }
}

impl Drop for Scratch {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

/// Copies the files git knows (tracked and untracked, not ignored) to `dest`. The copies get a new modification time,
/// so cargo rebuilds the copy's xtask instead of reusing a build of another copy.
fn copy_repository(root: &Path, dest: &Path) -> Result<(), String> {
  let output = Command::new("git")
    .args(["ls-files", "-z", "-co", "--exclude-standard"])
    .current_dir(root)
    .output()
    .map_err(|error| format!("git: {error}"))?;
  if !output.status.success() {
    return Err("git ls-files が失敗した".to_string());
  }
  for path in String::from_utf8_lossy(&output.stdout).split('\0').filter(|path| !path.is_empty()) {
    let source = root.join(path);
    // 作業ツリーで消したが index に残っているファイルは写さない。
    if !source.is_file() {
      continue;
    }
    let target = dest.join(path);
    if let Some(parent) = target.parent() {
      fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    fs::copy(&source, &target).map_err(|error| format!("{path}: {error}"))?;
  }
  Ok(())
}

/// Replaces the one occurrence of `from` in the file. Zero or several occurrences are an error, so that a stale
/// control does not silently break nothing.
fn replace_once(path: &Path, from: &str, to: &str) -> Result<(), String> {
  let text = read(path)?;
  let count = text.matches(from).count();
  if count != 1 {
    return Err(format!(
      "{}: 書き換える文字列が {count} か所に当たる（ちょうど1か所でなければならない）: {from:?}",
      path.display()
    ));
  }
  write(path, &text.replacen(from, to, 1))
}

/// Checks that a check failed and that its output names the expected reason.
fn expect_failure(name: &str, pattern: &str, result: Result<(), String>) -> Result<(), String> {
  let output = match result {
    | Ok(()) => return Err(format!("NG {name}: 検査が通ってしまった")),
    | Err(output) => output,
  };
  if !output.contains(pattern) {
    return Err(format!("NG {name}: 検査は落ちたが、期待した理由（{pattern}）ではない:\n{output}"));
  }
  println!("OK {name}: 落ちた（{pattern}）");
  for line in output.lines().filter(|line| line.contains("error") || line.contains(pattern)).take(6) {
    println!("    {line}");
  }
  Ok(())
}

fn lean_result(root: &Path, file: &Path) -> Result<(), String> {
  match lean_output(root, file)? {
    | (true, _) => Ok(()),
    | (false, text) => Err(text),
  }
}

pub(super) fn controls(root: &Path) -> Result<(), String> {
  let spec = SPECS.first().ok_or_else(|| "変換の対象がない".to_string())?;
  let work = Scratch::new("controls")?;
  let copy = |name: &str| -> Result<PathBuf, String> {
    let dir = work.0.join(name);
    copy_repository(root, &dir)?;
    Ok(dir)
  };

  println!("== 壊さない写し: 3つの検査が通る");
  let base = copy("base")?;
  generate(&base, true)?;
  standalone(&base, &base.join(spec.qnt), &work.0.join("base-out"))?;
  for file in ["Proved.lean", "Itf.lean"] {
    lean_result(root, &work.0.join("base-out").join(file))
      .map_err(|text| format!("壊さない写しの {file} が通らない:\n{text}"))?;
  }

  println!("== 1. 生成物を手で書き換えると、同期の検査が落ちる");
  let edited = copy("hand-edit")?;
  replace_once(&edited.join(GENERATED), "  retries + (1 : Int)\n", "  retries + (2 : Int)\n")?;
  expect_failure("sync", ".qnt と同期していない", generate(&edited, true))?;

  println!("== 1b. 生成物の Quint の版が今の quint と違うと、同期の検査が版を名指しして落ちる");
  let stale = copy("quint-version")?;
  let generated = stale.join(GENERATED);
  let text = read(&generated)?;
  let current = text.lines().find_map(|line| line.strip_prefix("-- quint ")).ok_or("生成物に Quint の版の行がない")?;
  replace_once(&generated, &format!("-- quint {current}\n"), "-- quint 0.0.1\n")?;
  expect_failure("quint-version", "quint 0.0.1 で生成されているが", generate(&stale, true))?;

  println!("== 2. 変換器の訳を崩す（any を ∧ と訳す）と、訳の正しさの検査が落ちる");
  let broken = copy("translation")?;
  replace_once(&broken.join(ACTION_TRANSLATION), "Ok(disjunction(&parts))", "Ok(conjunction(&parts))")?;
  // 崩した変換器で訳すため、写しの xtask をビルドして動かす。ビルドの置き場所は写しを消しても残す。
  let out = work.0.join("translation-out");
  let status = Command::new("cargo")
    .args(["xtask", "quint-lean", "standalone", spec.qnt])
    .arg(&out)
    .current_dir(&broken)
    .env("CARGO_TARGET_DIR", root.join("target/quint-lean-controls"))
    .status()
    .map_err(|error| format!("cargo: {error}"))?;
  if !status.success() {
    return Err("崩した変換器の写しで訳せなかった".to_string());
  }
  expect_failure("translation", "Next t0_s0 t0_s1", lean_result(root, &out.join("Itf.lean")))?;

  println!("== 3. 証明の1つを sorry にすると、証明の検査が落ちる");
  let sorry = copy("sorry")?;
  replace_once(
    &sorry.join(PROOFS),
    "theorem namesAreDistinct_holds : Gen.namesAreDistinct_stmt := by\n  intro σ _\n  unfold namesAreDistinct\n  decide\n",
    "theorem namesAreDistinct_holds : Gen.namesAreDistinct_stmt := by\n  sorry\n",
  )?;
  let out = work.0.join("sorry-out");
  standalone(&sorry, &sorry.join(spec.qnt), &out)?;
  expect_failure("sorry", "sorryAx", lean_result(root, &out.join("Proved.lean")))?;

  println!("== 4. .qnt に不変条件を1つ足して証明を書かないと、証明の検査が落ちる");
  let added = copy("invariant")?;
  let qnt = added.join(spec.qnt);
  let text = read(&qnt)?;
  let end = text.rfind('}').ok_or_else(|| format!("{} にモジュールの終わりがない", spec.qnt))?;
  write(&qnt, &format!("{}\n  val totalAttemptsAreNotZero = total_attempts != 0\n}}\n", text[..end].trim_end()))?;
  let out = work.0.join("invariant-out");
  standalone(&added, &qnt, &out)?;
  expect_failure(
    "invariant",
    "totalAttemptsAreNotZero_stmt を型に持つ定理がない",
    lean_result(root, &out.join("Proved.lean")),
  )?;

  println!("負の対照がすべて期待した理由で落ちた");
  Ok(())
}

fn failed_declarations(output: &str, file: &Path) -> Vec<String> {
  let lines: Vec<String> = read(file).unwrap_or_default().lines().map(str::to_string).collect();
  let mut names: Vec<String> = Vec::new();
  for line in output.lines() {
    let Some(rest) = line.strip_prefix(&format!("{}:", file.display())) else { continue };
    let Some((number, _)) = rest.split_once(':') else { continue };
    if !rest.contains(": error") {
      continue;
    }
    let Ok(number) = number.parse::<usize>() else { continue };
    let name = lines[..number.min(lines.len())].iter().rev().find_map(|text| {
      if text.starts_with("#check_quint_proofs") {
        return Some("#check_quint_proofs".to_string());
      }
      ["theorem ", "def ", "instance "]
        .iter()
        .find_map(|keyword| text.strip_prefix(keyword))
        .and_then(|rest| rest.split([' ', ':']).next())
        .map(str::to_string)
    });
    if let Some(name) = name.filter(|name| !names.contains(name)) {
      names.push(name);
    }
  }
  names
}

fn text_field<'a>(json: &'a Json, key: &str) -> Result<&'a str, String> {
  json.get(key).and_then(Json::as_str).ok_or_else(|| format!("変異の定義に {key} がない"))
}

pub(super) fn mutants(root: &Path, definition: &Path) -> Result<(), String> {
  let definition = Json::read("変異の定義", &read(&root.join(definition))?).map_err(|error| error.to_string())?;
  let spec = root.join(text_field(&definition, "spec")?);
  let spec_dir = spec.parent().ok_or_else(|| "spec の置き場所が分からない".to_string())?;
  let file_name = spec.file_name().ok_or_else(|| "spec の名前が分からない".to_string())?;
  let source = read(&spec)?;
  let work = Scratch::new("mutants")?;
  let mut failures = Vec::new();
  for mutant in definition.get("mutants").and_then(Json::as_array).ok_or_else(|| "mutants がない".to_string())? {
    let id = text_field(mutant, "id")?;
    let replace = mutant.get("replace").ok_or_else(|| format!("{id}: replace がない"))?;
    let (from, to) = (text_field(replace, "from")?, text_field(replace, "to")?);
    let violated = mutant
      .get("expect")
      .and_then(|expect| expect.get("violated_invariants"))
      .and_then(Json::as_array)
      .ok_or_else(|| format!("{id}: expect.violated_invariants がない"))?;
    let models = work.0.join(id).join("models");
    fs::create_dir_all(&models).map_err(|error| format!("{}: {error}", models.display()))?;
    for entry in fs::read_dir(spec_dir).map_err(|error| error.to_string())? {
      let path = entry.map_err(|error| error.to_string())?.path();
      if path.extension().is_some_and(|extension| extension == "qnt") {
        fs::copy(&path, models.join(path.file_name().unwrap_or_default())).map_err(|error| error.to_string())?;
      }
    }
    let mutated = models.join(file_name);
    write(&mutated, &source)?;
    replace_once(&mutated, from, to)?;
    let out = work.0.join(id).join("lean");
    if let Err(error) = standalone(root, &mutated, &out) {
      failures.push(format!("{id}: 訳せなかった: {error}"));
      continue;
    }
    let mut killed = false;
    let mut report = Vec::new();
    for part in ["Proved", "Itf"] {
      let file = out.join(format!("{part}.lean"));
      let started = Instant::now();
      let (passed, text) = lean_output(root, &file)?;
      let names = failed_declarations(&text, &file);
      // 宣言を名指しできない失敗（依存の読み込みの失敗など）は、変異を捕まえたことにしない。
      if !passed && names.is_empty() {
        return Err(format!("{id}: {part}.lean が、どの宣言でもない理由で落ちた:\n{text}"));
      }
      killed |= !passed;
      let names = if names.is_empty() { String::new() } else { format!("（{}）", names.join(", ")) };
      report.push(format!(
        "  {part}.lean: {}{names} {:.1} 秒",
        if passed { "通った" } else { "落ちた" },
        started.elapsed().as_secs_f64()
      ));
    }
    let expected = !violated.is_empty();
    let verdict = match (killed, expected) {
      | (true, _) => "捕まえた",
      | (false, true) => "逃した",
      | (false, false) => "逃した（違反を宣言しない変異）",
    };
    println!("{id}: {verdict}\n{}", report.join("\n"));
    if expected && !killed {
      failures.push(format!("{id}: 不変条件を壊す変異なのに、証明も照合も通った"));
    }
  }
  if failures.is_empty() {
    println!("不変条件を壊す変異は、すべて Lean の証明か実行記録の照合で捕まえた");
    Ok(())
  } else {
    Err(failures.join("\n"))
  }
}
