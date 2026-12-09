//! CI-only parallel `quint verify` execution for `cargo xtask mutate-model`.
//!
//! Runs each `(mutant, invariant)` `quint verify` task in an isolated scratch `PWD` / `TMPDIR` with
//! a just-in-time ephemeral Apalache server port guarded against in-flight collisions, `-Xmx2560m`
//! heap limit, pre-resolved absolute `QUINT_HOME`, and a Fail-Closed serial warmup on Apalache
//! cache miss.

use std::{
  collections::HashSet,
  io,
  net::TcpListener,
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
  apply_replacement, classify_verify_run, copy_repository, observe_mbt, prepare_definition, render_verdict,
  repository_files, run_self_check, run_tool, write_mutant, Observation, Stop,
};
use crate::quint_verify;

const PORT_ALLOC_ATTEMPTS: usize = 64;

struct PortPoolState {
  in_flight: HashSet<u16>,
  used: HashSet<u16>,
}

/// Allocates one ephemeral port immediately before each `quint verify` launch to minimize TOCTOU
/// windows while preventing collisions with in-flight workers and avoiding port reuse.
struct PortPool {
  state: Mutex<PortPoolState>,
}

struct PortLease<'a> {
  pool: &'a PortPool,
  port: u16,
}

impl PortPool {
  fn new() -> Self {
    Self { state: Mutex::new(PortPoolState { in_flight: HashSet::new(), used: HashSet::new() }) }
  }

  fn acquire(&self) -> Result<PortLease<'_>, io::Error> {
    let mut held_duplicates = Vec::new();
    let mut fallback_port: Option<u16> = None;

    for _ in 0..PORT_ALLOC_ATTEMPTS {
      let listener = TcpListener::bind(("127.0.0.1", 0))?;
      let port = listener.local_addr()?.port();
      let mut guard = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
      if guard.in_flight.contains(&port) {
        drop(guard);
        held_duplicates.push(listener);
        continue;
      }
      if !guard.used.contains(&port) {
        guard.in_flight.insert(port);
        guard.used.insert(port);
        drop(guard);
        drop(listener);
        drop(held_duplicates);
        return Ok(PortLease { pool: self, port });
      }
      if fallback_port.is_none() {
        fallback_port = Some(port);
      }
      drop(guard);
      held_duplicates.push(listener);
    }

    drop(held_duplicates);
    if let Some(port) = fallback_port {
      let mut guard = self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
      if !guard.in_flight.contains(&port) {
        guard.in_flight.insert(port);
        return Ok(PortLease { pool: self, port });
      }
    }

    Err(io::Error::new(io::ErrorKind::AddrInUse, "実行中ワーカーと衝突しないエフェメラルポートを確保できない"))
  }
}

impl Drop for PortLease<'_> {
  fn drop(&mut self) {
    let mut guard = self.pool.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.in_flight.remove(&self.port);
  }
}

struct VerifyTask {
  mutant_idx: usize,
  mutant_id: String,
  invariant: String,
  max_steps: String,
  spec_path: PathBuf,
}

fn run_parallel_verify_task(
  task: &VerifyTask,
  port_pool: &PortPool,
  verify_env: &quint_verify::ParallelVerifyEnv,
) -> Result<bool, Stop> {
  let scratch = quint_verify::Scratch::new_with_prefix("fraktory-mutate-verify-")
    .map_err(|error| Stop::Tool(format!("一時作業ディレクトリを作成できない: {error}")))?;
  let lease =
    port_pool.acquire().map_err(|error| Stop::Tool(format!("並列タスク用の専用ポートを確保できない: {error}")))?;
  let mut cmd = Command::new("quint");
  cmd
    .arg("verify")
    .arg("--server-endpoint")
    .arg(format!("127.0.0.1:{}", lease.port))
    .args(["--max-steps", &task.max_steps, "--invariant", &task.invariant])
    .arg(&task.spec_path)
    .current_dir(&scratch.dir)
    .env("TMPDIR", &scratch.tmp_dir)
    .env("JVM_ARGS", &verify_env.jvm_args);
  if let Some(ref quint_home) = verify_env.quint_home {
    cmd.env("QUINT_HOME", quint_home);
  }
  let ran = run_tool(&mut cmd)?;
  classify_verify_run(&format!("{}: ", task.mutant_id), &task.invariant, &ran)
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

  let port_pool = PortPool::new();
  let outcomes: Mutex<Vec<Option<Result<bool, Stop>>>> = Mutex::new((0..tasks.len()).map(|_| None).collect());

  let start_index = if !verify_env.apalache_cached && !tasks.is_empty() {
    match run_parallel_verify_task(&tasks[0], &port_pool, verify_env) {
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
    let port_pool_ref = &port_pool;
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
          let outcome = run_parallel_verify_task(&tasks_ref[idx], port_pool_ref, verify_env_ref);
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

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn port_pool_allocates_distinct_ports_and_releases_in_flight_on_drop() {
    let pool = PortPool::new();
    let lease_a = pool.acquire().expect("acquire port a");
    let lease_b = pool.acquire().expect("acquire port b");
    let lease_c = pool.acquire().expect("acquire port c");
    let ports: HashSet<u16> = [lease_a.port, lease_b.port, lease_c.port].into_iter().collect();
    assert_eq!(ports.len(), 3);
    assert_eq!(pool.state.lock().expect("lock").in_flight.len(), 3);

    drop(lease_a);
    assert_eq!(pool.state.lock().expect("lock").in_flight.len(), 2);

    let lease_d = pool.acquire().expect("acquire port d");
    assert!(!ports.contains(&lease_d.port), "subsequent lease should avoid reusing earlier ports");
    drop(lease_b);
    drop(lease_c);
    drop(lease_d);
    assert!(pool.state.lock().expect("lock").in_flight.is_empty());
  }
}
