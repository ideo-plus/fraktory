//! CI-only parallel `quint verify` execution for `cargo xtask mutate-model`.
//!
//! Runs each `(mutant, invariant)` `quint verify` task in an isolated scratch `PWD` / `TMPDIR` with
//! a distinct ephemeral Apalache server port, `-Xmx2560m` heap limit, pre-resolved absolute
//! `QUINT_HOME`, and a Fail-Closed serial warmup on Apalache cache miss.

use std::{
  path::PathBuf,
  process::Command,
  sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex,
  },
  thread,
  time::Instant,
};

use super::{
  apply_replacement, copy_repository, observe_mbt, prepare_definition, render_verdict, repository_files,
  run_self_check, run_tool, write_mutant, Observation, Stop,
};
use crate::quint_verify;

struct VerifyTask {
  mutant_idx: usize,
  mutant_id: String,
  invariant: String,
  max_steps: String,
  spec_path: PathBuf,
}

fn run_parallel_verify_task(
  task: &VerifyTask,
  port: u16,
  verify_env: &quint_verify::ParallelVerifyEnv,
) -> Result<bool, Stop> {
  let scratch = quint_verify::Scratch::new_with_prefix("fraktory-mutate-verify-")
    .map_err(|error| Stop::Tool(format!("一時作業ディレクトリを作成できない: {error}")))?;
  let mut cmd = Command::new("quint");
  cmd
    .arg("verify")
    .arg("--server-endpoint")
    .arg(format!("127.0.0.1:{port}"))
    .args(["--max-steps", &task.max_steps, "--invariant", &task.invariant])
    .arg(&task.spec_path)
    .current_dir(&scratch.dir)
    .env("TMPDIR", &scratch.tmp_dir)
    .env("JVM_ARGS", &verify_env.jvm_args);
  if let Some(ref quint_home) = verify_env.quint_home {
    cmd.env("QUINT_HOME", quint_home);
  }
  let ran = run_tool(&mut cmd)?;
  if ran.success {
    return Ok(false);
  }
  if ran.code == Some(quint_verify::TIMEOUT_EXIT_CODE) {
    return Err(Stop::Tool(format!(
      "{}: quint verify --invariant {} が {} 秒の上限で時間切れになった（終了コード {}）:\n{}",
      task.mutant_id,
      task.invariant,
      quint_verify::timeout_seconds(),
      quint_verify::TIMEOUT_EXIT_CODE,
      ran.output
    )));
  }
  if let Some(sig) = ran.signal {
    return Err(Stop::Tool(format!(
      "{}: quint verify --invariant {} がシグナル {sig} で異常終了した:\n{}",
      task.mutant_id, task.invariant, ran.output
    )));
  }
  if !ran.output.contains("[violation]") {
    let code_detail = ran.code.map_or_else(String::new, |code| format!("（終了コード {code}）"));
    return Err(Stop::Tool(format!(
      "{}: quint verify --invariant {} が違反の報告なしに失敗した{code_detail}:\n{}",
      task.mutant_id, task.invariant, ran.output
    )));
  }
  Ok(true)
}

pub(super) fn run_definition(
  definition_path: &str,
  jobs: u8,
  verify_env: &mut quint_verify::ParallelVerifyEnv,
) -> Result<bool, Stop> {
  let started_at = Instant::now();
  let Some(prepared) = prepare_definition(definition_path)? else {
    return Ok(false);
  };
  let files = repository_files(&prepared.root)?;
  let definition = &prepared.definition;

  let mut copies = Vec::with_capacity(definition.mutants.len());
  for mutant in &definition.mutants {
    let mutated = apply_replacement(&prepared.source, &mutant.from, &mutant.to)?;
    let copy = copy_repository(&prepared.root, &files)?;
    write_mutant(&copy.0, &definition.spec, &mutated)?;
    let typecheck = run_tool(Command::new("quint").args(["typecheck", &definition.spec]).current_dir(&copy.0))?;
    if !typecheck.success {
      return Err(Stop::Definition(format!("{}: 変異の写しが型検査に通らない:\n{}", mutant.id, typecheck.output)));
    }
    copies.push(copy);
  }

  let mut tasks = Vec::with_capacity(definition.mutants.len().saturating_mul(definition.invariants.len()));
  for (mutant_idx, mutant) in definition.mutants.iter().enumerate() {
    let spec_path = quint_verify::absolutize(copies[mutant_idx].0.join(&definition.spec));
    for invariant in &definition.invariants {
      tasks.push(VerifyTask {
        mutant_idx,
        mutant_id: mutant.id.clone(),
        invariant: invariant.clone(),
        max_steps: definition.verify_max_steps.clone(),
        spec_path: spec_path.clone(),
      });
    }
  }

  let ports = quint_verify::allocate_distinct_ports(tasks.len())
    .map_err(|error| Stop::Tool(format!("並列タスク用の専用ポートを確保できない: {error}")))?;
  let outcomes: Mutex<Vec<Option<Result<bool, Stop>>>> = Mutex::new((0..tasks.len()).map(|_| None).collect());

  let start_index = if !verify_env.apalache_cached && !tasks.is_empty() {
    match run_parallel_verify_task(&tasks[0], ports[0], verify_env) {
      | Ok(violated) => {
        verify_env.apalache_cached = true;
        let mut guard = outcomes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        guard[0] = Some(Ok(violated));
        1
      },
      | Err(stop) => return Err(stop),
    }
  } else {
    0
  };

  let remaining = tasks.len().saturating_sub(start_index);
  let mut worker_panics: usize = 0;
  if remaining > 0 {
    let worker_count = usize::from(jobs).min(remaining);
    let next_idx = AtomicUsize::new(start_index);
    let tasks_ref = &tasks;
    let ports_ref = &ports;
    let outcomes_ref = &outcomes;
    let verify_env_ref: &quint_verify::ParallelVerifyEnv = verify_env;
    let next_idx_ref = &next_idx;
    thread::scope(|scope| {
      let mut handles = Vec::with_capacity(worker_count);
      for _ in 0..worker_count {
        handles.push(scope.spawn(move || loop {
          let idx = next_idx_ref.fetch_add(1, Ordering::Relaxed);
          if idx >= tasks_ref.len() {
            break;
          }
          let outcome = run_parallel_verify_task(&tasks_ref[idx], ports_ref[idx], verify_env_ref);
          let mut guard = outcomes_ref.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
          guard[idx] = Some(outcome);
        }));
      }
      for handle in handles {
        if handle.join().is_err() {
          worker_panics += 1;
        }
      }
    });
  }

  let mut guard = outcomes.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
  let mut violated_by_mutant: Vec<Vec<String>> = vec![Vec::new(); definition.mutants.len()];
  let mut errors: Vec<String> = Vec::new();
  for (idx, slot) in guard.iter_mut().enumerate() {
    let task = &tasks[idx];
    match slot.take() {
      | Some(Ok(true)) => violated_by_mutant[task.mutant_idx].push(task.invariant.clone()),
      | Some(Ok(false)) => {},
      | Some(Err(Stop::Tool(msg) | Stop::Definition(msg))) => errors.push(msg),
      | None => errors.push(format!("{}: quint verify --invariant {} の結果が未回収", task.mutant_id, task.invariant)),
    }
  }
  drop(guard);
  if worker_panics > 0 {
    errors.push(format!("mutate-model: 並列ワーカー {worker_panics} 本がパニックしました"));
  }
  if !errors.is_empty() {
    return Err(Stop::Tool(errors.join("\n")));
  }

  let mut observations = Vec::with_capacity(definition.mutants.len());
  let mut survived = 0;
  for ((mutant, copy), violated) in definition.mutants.iter().zip(copies).zip(violated_by_mutant) {
    let mbt = observe_mbt(&prepared.root, &copy.0, definition)?;
    let observation = Observation { violated, mbt };
    if !render_verdict(definition, mutant, &observation) {
      survived += 1;
    }
    observations.push(observation);
  }

  let self_check_ok = run_self_check(definition, &prepared.source, &observations)?;
  println!(
    "mutate-model: 並列数 {jobs}、変異 {} 件・不変条件検査 {} 件（{:.1}s）",
    definition.mutants.len(),
    tasks.len(),
    started_at.elapsed().as_secs_f64()
  );
  Ok(survived == 0 && self_check_ok)
}
