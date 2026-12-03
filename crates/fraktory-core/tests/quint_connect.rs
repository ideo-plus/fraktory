//! 導入確認用のカウンターで、Quint の実行と Rust の状態照合を検証する。

use quint_connect::{quint_run, switch, Driver, Result, State, Step};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct CounterState {
  count: i64,
}

#[derive(Default)]
struct CounterDriver {
  count: i64,
}

impl State<CounterDriver> for CounterState {
  fn from_driver(driver: &CounterDriver) -> Result<Self> {
    Ok(Self { count: driver.count })
  }
}

impl Driver for CounterDriver {
  type State = CounterState;

  fn step(&mut self, step: &Step) -> Result {
    switch!(step {
      init => self.count = 0,
      add(delta: i64) => self.count += delta,
      reset => self.count = 0,
    })
  }
}

#[quint_run(spec = "tests/models/quint_connect_smoke.qnt", max_samples = 8, max_steps = 16, seed = "42")]
fn counter_matches_model() -> impl Driver {
  CounterDriver::default()
}

// 週1回の検査で、種をランダムにして多くの操作列を照合する。種は QUINT_SEED で固定できる。
#[quint_run(spec = "tests/models/quint_connect_smoke.qnt", max_samples = 200, max_steps = 32)]
#[ignore = "週1回の検査（mise run test-model-random）で実行する"]
fn counter_matches_model_with_random_seed() -> impl Driver {
  CounterDriver::default()
}
