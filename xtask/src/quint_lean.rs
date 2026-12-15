//! `cargo xtask quint-lean <generate|check|itf|standalone>`: the Quint to Lean translation of the models.
//!
//! The translation is in the `quint-lean` crate, which does no I/O. This file runs Quint, reads and writes the files,
//! and runs Lean. The commands and the checks are described in `docs/quint-lean.md`.
//!
//! - `generate` writes the generated Lean files of every model.
//! - `check` regenerates them in memory and fails when a committed file differs (the sync check).
//! - `itf` simulates every model with fixed seeds and checks the traces against the generated Lean (the check that
//!   the translation means what Quint means). It needs the Lean modules built (`lake build`).
//! - `controls` breaks a copy of the repository in four ways and makes sure each check fails for the expected reason.
//! - `mutants <mutants.json>` translates every mutant of a model and makes sure a mutant that breaks an invariant
//!   fails the proofs or the trace check.
//! - `standalone <spec> <dir>` translates a copy of a model (a mutant) into Lean files that need no build of the
//!   generated module: `Proved.lean` (the definitions, the proofs, and the proof check) and `Itf.lean` (the
//!   definitions and the trace checks).

use std::{
  env, fs,
  path::{Path, PathBuf},
  process::{Command, ExitCode},
};

use quint_lean::{Model, Target, Trace};

use crate::{command, lean_lock};

mod checks;

const USAGE: &str =
  "usage: cargo xtask quint-lean <generate|check|itf|standalone <spec.qnt> <出力先>|controls|mutants <mutants.json>>";

/// A model translated to Lean.
struct Spec {
  /// The `.qnt` file, relative to the repository.
  qnt: &'static str,
  /// The Lean name of the model: the namespace is `Quint.<name>` and the files are named after it.
  name: &'static str,
}

const SPECS: &[Spec] = &[
  Spec { qnt: "models/attractor/value_rules.qnt", name: "ValueRules" },
  Spec { qnt: "models/tooling/gate.qnt", name: "Gate" },
];

// ITF の照合に使う種と手数。種を変えると実行記録が変わるので、変えたら docs/quint-lean.md の数も直す。
const SEEDS: &[u64] = &[1, 2, 3, 4, 5];
const MAX_STEPS: u32 = 12;

const LEAN_DIR: &str = "verification/lean";
const GENERATED_DIR: &str = "verification/lean/FraktoryVerification/Quint/Generated";
const WORK_DIR: &str = "target/quint-lean";

pub(crate) fn run(args: &[String]) -> ExitCode {
  let root = match repository_root() {
    | Ok(root) => root,
    | Err(message) => return fail(&message),
  };
  let runs_lean =
    matches!(args.iter().map(String::as_str).collect::<Vec<_>>().as_slice(), ["itf"] | ["controls"] | ["mutants", _]);
  let _lean_lock = if runs_lean {
    match lean_lock::acquire() {
      | Ok(lock) => Some(lock),
      | Err(code) => return code,
    }
  } else {
    None
  };
  let result = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
    | ["generate"] => generate(&root, false),
    | ["check"] => generate(&root, true),
    | ["itf"] => itf(&root),
    | ["standalone", spec, out] => standalone(&root, Path::new(spec), Path::new(out)),
    | ["controls"] => checks::controls(&root),
    | ["mutants", definition] => checks::mutants(&root, Path::new(definition)),
    | _ => {
      eprintln!("{USAGE}");
      return ExitCode::from(2);
    },
  };
  match result {
    | Ok(()) => ExitCode::SUCCESS,
    // source map は絶対パスを持つので、リポジトリの中の場所は相対パスで出す。
    | Err(message) => fail(&message.replace(&format!("{}/", root.display()), "")),
  }
}

fn fail(message: &str) -> ExitCode {
  eprintln!("{message}");
  ExitCode::FAILURE
}

// 作業ディレクトリから上へたどり、xtask のあるディレクトリをリポジトリのルートにする。コンパイル時の場所
// （CARGO_MANIFEST_DIR）は使わない。リポジトリの写しで動かすとき（負の対照の controls）に、ビルドを共有した
// 別の写しを見てしまうため。
pub(crate) fn repository_root() -> Result<PathBuf, String> {
  let start = env::current_dir().map_err(|error| format!("作業ディレクトリが分からない: {error}"))?;
  start
    .ancestors()
    .find(|dir| dir.join("xtask/Cargo.toml").is_file())
    .map(Path::to_path_buf)
    .ok_or_else(|| format!("{} から上にリポジトリのルートが見つからない", start.display()))
}

fn target(spec_path: &str, name: &str, quint_version: &str) -> Target {
  Target {
    source: spec_path.to_string(),
    quint_version: quint_version.to_string(),
    command: "cargo xtask quint-lean generate".to_string(),
    namespace: format!("Quint.{name}"),
    definitions_module: format!("FraktoryVerification.Quint.Generated.{name}"),
    proofs_module: format!("FraktoryVerification.Quint.{name}"),
    checker_module: "FraktoryVerification.Quint.Obligation".to_string(),
  }
}

fn quint_version() -> Result<String, String> {
  let output = command::stdout("quint", &["--version"]);
  if !output.success || output.text.is_empty() {
    return Err("quint --version が失敗した。mise install で Quint を入れる".to_string());
  }
  Ok(output.text.trim().to_string())
}

/// Compiles `qnt` with Quint and reads it as a model. The IR and the source map go to `work`.
fn read_model(qnt: &Path, work: &Path, target: Target) -> Result<Model, String> {
  fs::create_dir_all(work).map_err(|error| format!("{}: {error}", work.display()))?;
  let ir = work.join("ir.json");
  let parsed = work.join("parse.json");
  let source_map = work.join("source-map.json");
  let qnt_text = qnt.to_string_lossy();
  let compile = command::combined("quint", &["compile", "--out", &ir.to_string_lossy(), &qnt_text]);
  if !compile.success {
    return Err(format!("quint compile {qnt_text} が失敗した:\n{}", compile.text));
  }
  let parse = command::combined(
    "quint",
    &["parse", "--out", &parsed.to_string_lossy(), "--source-map", &source_map.to_string_lossy(), &qnt_text],
  );
  if !parse.success {
    return Err(format!("quint parse {qnt_text} が失敗した:\n{}", parse.text));
  }
  let ir = read(&ir)?;
  let source_map = read(&source_map)?;
  Model::read(&ir, &source_map, target).map_err(|error| error.to_string())
}

fn read(path: &Path) -> Result<String, String> {
  fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
  if let Some(parent) = path.parent() {
    fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
  }
  fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

fn generated_files(root: &Path, spec: &Spec, model: &Model) -> Result<Vec<(PathBuf, String)>, String> {
  let dir = root.join(GENERATED_DIR);
  Ok(vec![
    (dir.join(format!("{}.lean", spec.name)), model.definitions().map_err(|error| error.to_string())?),
    (dir.join(format!("{}Obligations.lean", spec.name)), model.obligations().map_err(|error| error.to_string())?),
  ])
}

fn recorded_version(text: &str) -> Option<&str> {
  text.lines().find_map(|line| line.strip_prefix("-- quint "))
}

fn generate(root: &Path, check: bool) -> Result<(), String> {
  let version = quint_version()?;
  let mut stale = Vec::new();
  for spec in SPECS {
    let work = root.join(WORK_DIR).join(spec.name);
    let model = read_model(&root.join(spec.qnt), &work, target(spec.qnt, spec.name, &version))?;
    for (path, text) in generated_files(root, spec, &model)? {
      let shown = path.strip_prefix(root).unwrap_or(&path).display().to_string();
      if !check {
        write(&path, &text)?;
        println!("{shown} を生成した");
        continue;
      }
      match fs::read_to_string(&path) {
        | Ok(committed) if committed == text => {},
        | Ok(committed) => {
          if let Some(recorded) = recorded_version(&committed).filter(|recorded| *recorded != version) {
            stale.push(format!("{shown}: quint {recorded} で生成されているが、今の quint は {version}"));
          } else {
            stale.push(format!("{shown}: {} から生成し直したものと違う", spec.qnt));
          }
        },
        | Err(_) => stale.push(format!("{shown}: ファイルがない")),
      }
    }
  }
  if stale.is_empty() {
    if check {
      println!("生成した Lean のファイルは .qnt と同期している");
    }
    return Ok(());
  }
  Err(format!(
    "生成した Lean のファイルが .qnt と同期していない:\n{}\ncargo xtask quint-lean generate を実行し、生成されたファイルをコミットする。",
    stale.join("\n")
  ))
}

/// Copies the `.qnt` files beside `qnt` and writes the probe module there. Returns the path of the probe module.
fn write_probe(qnt: &Path, model: &Model, dir: &Path) -> Result<(PathBuf, quint_lean::Probe), String> {
  // `value_rules.qnt` のように名前だけを渡されると、親は空のパスになる。そのときは作業ディレクトリを指す。
  let source_dir = match qnt.parent() {
    | Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
    | Some(parent) => parent,
    | None => return Err(format!("{} の置き場所が分からない", qnt.display())),
  };
  fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
  for entry in fs::read_dir(source_dir).map_err(|error| format!("{}: {error}", source_dir.display()))? {
    let path = entry.map_err(|error| error.to_string())?.path();
    if path.extension().is_some_and(|extension| extension == "qnt") {
      let name = path.file_name().ok_or_else(|| "名前のないファイル".to_string())?;
      fs::copy(&path, dir.join(name)).map_err(|error| format!("{}: {error}", path.display()))?;
    }
  }
  let stem = qnt.file_stem().ok_or_else(|| format!("{} の名前が分からない", qnt.display()))?.to_string_lossy();
  let probe = model.probe(&format!("./{stem}")).map_err(|error| error.to_string())?;
  let path = dir.join(format!("{}.qnt", probe.module));
  write(&path, &probe.text)?;
  Ok((path, probe))
}

/// Simulates the probe with every seed and returns the traces as (label, ITF JSON).
fn traces(model: &Model, probe_path: &Path, probe: &quint_lean::Probe, dir: &Path) -> Result<Vec<Trace>, String> {
  let invariants = model.invariants();
  let mut traces = Vec::new();
  for seed in SEEDS {
    let out = dir.join(format!("seed-{seed}.itf.json"));
    let _ = fs::remove_file(&out);
    let seed_text = seed.to_string();
    let steps = MAX_STEPS.to_string();
    let out_text = out.to_string_lossy();
    let probe_text = probe_path.to_string_lossy();
    // 不変条件も確かめさせる。全部の状態で成り立てば成功で終わり、最後の状態の期待する値が決まる（記録用のモジュールは、
    // 状態の値を次の状態に記録するので、最後の状態の値は記録にない）。
    let mut args = vec![
      "run",
      "--seed",
      &seed_text,
      "--max-steps",
      &steps,
      "--max-samples",
      "1",
      "--n-threads",
      "1",
      "--main",
      &probe.module,
      "--init",
      &probe.init,
      "--step",
      &probe.step,
      "--out-itf",
      &out_text,
      // --invariants は後ろの引数をすべて名前として読むので、入力のファイルを先に置く。
      &probe_text,
    ];
    if !invariants.is_empty() {
      args.push("--invariants");
      args.extend(invariants.iter().map(String::as_str));
    }
    let run = command::combined("quint", &args);
    // 実行時のエラーで止まっても、そこまでの実行記録があれば照合する。
    match fs::read_to_string(&out) {
      | Ok(text) => {
        if !run.success {
          eprintln!("種 {seed} の quint run は失敗した（不変条件の違反か実行時のエラー）。書かれた実行記録の、最後の状態の手前までを照合する:\n{}", run.text);
        }
        traces.push(Trace { label: format!("種 {seed}"), itf: text, invariants_hold_at_end: run.success });
      },
      | Err(_) => return Err(format!("種 {seed} の quint run が実行記録を書かなかった:\n{}", run.text)),
    }
  }
  Ok(traces)
}

/// Runs `lake env lean` on a file in the Lean project of `root` and returns whether it passed and what it printed.
fn lean_output(root: &Path, file: &Path) -> Result<(bool, String), String> {
  let output = Command::new("lake")
    .args(["env", "lean"])
    .arg(file)
    .current_dir(root.join(LEAN_DIR))
    // verify-lean.sh と同じく、CI があると Aeneas の Lean ライブラリの trace が食い違うので外す。
    .env_remove("CI")
    .output()
    .map_err(|error| format!("lake: {error}"))?;
  let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
  text.push_str(&String::from_utf8_lossy(&output.stderr));
  if !output.status.success() && text.trim().is_empty() {
    // 何も出さずに終わったとき（シグナルで止められたときなど）に、原因を追えるようにする。
    text = format!("lake env lean が何も出力せずに終わった（{}）", output.status);
  }
  Ok((output.status.success(), text))
}

fn lean_check(root: &Path, file: &Path) -> Result<(), String> {
  let (passed, text) = lean_output(root, file)?;
  print!("{text}");
  if passed {
    Ok(())
  } else {
    Err(format!("Lean の検査が失敗した: {}", file.display()))
  }
}

fn itf(root: &Path) -> Result<(), String> {
  let version = quint_version()?;
  for spec in SPECS {
    let work = root.join(WORK_DIR).join(spec.name);
    let qnt = root.join(spec.qnt);
    let model = read_model(&qnt, &work, target(spec.qnt, spec.name, &version))?;
    let (probe_path, probe) = write_probe(&qnt, &model, &work.join("probe"))?;
    let traces = traces(&model, &probe_path, &probe, &work.join("probe"))?;
    let checks = model.itf_checks(&traces).map_err(|error| error.to_string())?;
    let file = work.join(format!("{}Itf.lean", spec.name));
    write(&file, &checks)?;
    let theorems = checks.lines().filter(|line| line.starts_with("theorem ")).count();
    println!(
      "{}: 実行記録 {} 本（種 {SEEDS:?}、手数 {MAX_STEPS}）、検査 {theorems} 件を Lean で確かめる",
      spec.qnt,
      traces.len()
    );
    lean_check(root, &file)?;
  }
  println!("実行記録の照合が通った");
  Ok(())
}

/// Joins Lean files into one that needs no build of the joined modules: the imports of all files, except the joined
/// modules, and then the bodies in order. Each file is the module name and the text.
fn inline(files: &[(&str, &str)]) -> String {
  let joined: Vec<String> = files.iter().map(|(module, _)| format!("import {module}")).collect();
  let mut imports: Vec<&str> = Vec::new();
  let mut bodies = String::new();
  for (_, text) in files {
    // 生成した定義は module なので、1つのファイルにまとめるときは module の宣言をやめ、普通の import に戻す。
    for line in text.lines().filter(|line| *line != "module" && *line != "@[expose] public section") {
      let line = line.strip_prefix("public ").filter(|rest| rest.starts_with("import ")).unwrap_or(line);
      if line.starts_with("import ") {
        if !joined.iter().any(|module| module == line) && !imports.contains(&line) {
          imports.push(line);
        }
      } else {
        bodies.push_str(line);
        bodies.push('\n');
      }
    }
    bodies.push('\n');
  }
  format!("{}\n{bodies}", imports.join("\n"))
}

fn lean_source(root: &Path, module: &str) -> Result<String, String> {
  read(&root.join(LEAN_DIR).join(module.replace('.', "/") + ".lean"))
}

fn standalone(root: &Path, qnt: &Path, out: &Path) -> Result<(), String> {
  let spec = SPECS
    .iter()
    .find(|spec| qnt.file_name() == Path::new(spec.qnt).file_name())
    .ok_or_else(|| format!("{} は変換の対象の .qnt でない", qnt.display()))?;
  let version = quint_version()?;
  let target = target(spec.qnt, spec.name, &version);
  let model = read_model(qnt, &out.join("quint"), target.clone())?;
  let definitions = model.definitions().map_err(|error| error.to_string())?;
  let proofs = lean_source(root, &target.proofs_module)?;
  let checker = lean_source(root, &target.checker_module)?;
  let obligations = model.obligations().map_err(|error| error.to_string())?;
  write(
    &out.join("Proved.lean"),
    &inline(&[
      (&target.definitions_module, &definitions),
      (&target.proofs_module, &proofs),
      (&target.checker_module, &checker),
      ("", &obligations),
    ]),
  )?;
  let (probe_path, probe) = write_probe(qnt, &model, &out.join("probe"))?;
  let traces = traces(&model, &probe_path, &probe, &out.join("probe"))?;
  let checks = model.itf_checks(&traces).map_err(|error| error.to_string())?;
  write(&out.join("Itf.lean"), &inline(&[(&target.definitions_module, &definitions), ("", &checks)]))?;
  println!("{} と {} を書いた", out.join("Proved.lean").display(), out.join("Itf.lean").display());
  Ok(())
}
