//! Compares the commands of `security.yml` and `verification-weekly.yml` with the `run:` scripts they replaced (main
//! at 77b3c59).
//!
//! Each test runs the former script with `bash --noprofile --norc -eo pipefail`, as GitHub Actions runs a `run:`
//! step, and the command on the same inputs, and compares what they print, write to `$GITHUB_OUTPUT` and
//! `$GITHUB_STEP_SUMMARY`, pass to `gh`, and exit with. `gh` and `mise` are stubs; no issue is opened. The scheduled
//! paths, which a `workflow_dispatch` run never takes (the comparison with the previous scheduled run and the issue),
//! are among the inputs. The former scripts need `jq`; the tests fail when it is missing.

use std::{
  fs,
  os::unix::fs::PermissionsExt,
  path::{Path, PathBuf},
  process::{Command, Output},
};

/// `security.yml`, step `Summarize findings`.
const TRIVY: &str = r###"set -euo pipefail
trap 'rm -f "$REPORT"' EXIT
if [[ ! -s "$REPORT" ]]; then
  echo "::error::The Trivy report is missing or empty."
  exit 1
fi
counts=$(jq -r '
  [.Results[]?
    | (.Vulnerabilities[]?.VulnerabilityID),
      (.Misconfigurations[]? | select(.Status == "FAIL") | .ID),
      (.Secrets[]?.RuleID)]
  | group_by(.)
  | map("| \(.[0]) | \(length) |")
  | .[]' "$REPORT")
{
  echo "## Trivy (${SCAN_NAME})"
  echo
  if [[ -z "$counts" ]]; then
    echo "検出なし"
  else
    echo "| ID | 件数 |"
    echo "|----|------|"
    echo "$counts"
  fi
} >>"$GITHUB_STEP_SUMMARY"
if [[ -n "$counts" ]]; then
  echo "::error::Trivy found issues. See the job summary for the rule IDs and counts."
  exit 1
fi
"###;

/// `verification-weekly.yml`, step `Compare main with the previous scheduled run`.
const CHANGES: &str = r###"if [[ "$EVENT_NAME" != schedule ]]; then
  echo 'run=true' >> "$GITHUB_OUTPUT"
  exit 0
fi
workflow_file=$(basename "${WORKFLOW_REF%@*}")
previous=$(gh api "repos/$GITHUB_REPOSITORY/actions/workflows/$workflow_file/runs?event=schedule&status=completed&per_page=1" \
  --jq '.workflow_runs[0].head_sha // ""')
printf 'Previous scheduled run: %s\nCurrent main: %s\n' "${previous:-<none>}" "$GITHUB_SHA"
if [[ "$previous" == "$GITHUB_SHA" ]]; then echo 'run=false'; else echo 'run=true'; fi >> "$GITHUB_OUTPUT"
"###;

/// `verification-weekly.yml`, step `Run Veil full-state check`.
const VEIL: &str = r###"set -euo pipefail
export PATH="$HOME/.elan/bin:$PATH"
log_file="$RUNNER_TEMP/veil-check.log"
start_epoch=$(date +%s)
build_end_epoch=""

set +e
mise exec -- bash -c '
  export PATH="$HOME/.elan/bin:$PATH"
  printf "Selected lake: %s (%s)\n" "$(which lake)" "$(lake --version)"
  exec quint verify "$1" --backend veil --invariants "$2" --verbosity 4
' _ "$SPEC_PATH" "$INVARIANT" 2>&1 \
  | while IFS= read -r line; do
      printf '%s\n' "$line"
      printf '%s\n' "$line" >> "$log_file"
      if [[ -z "$build_end_epoch" && "$line" == *"[Veil] Running Veil's model checker"* ]]; then
        build_end_epoch=$(date +%s)
        printf '%s\n' "$build_end_epoch" > "$RUNNER_TEMP/veil-build-end.txt"
      fi
    done
status=${PIPESTATUS[0]}
set -e

end_epoch=$(date +%s)
total_sec=$((end_epoch - start_epoch))
if [[ -f "$RUNNER_TEMP/veil-build-end.txt" ]]; then
  build_end_epoch=$(cat "$RUNNER_TEMP/veil-build-end.txt")
  workspace_build_sec=$((build_end_epoch - start_epoch))
  check_phase_sec=$((end_epoch - build_end_epoch))
else
  workspace_build_sec="n/a"
  check_phase_sec="n/a"
fi

checker_ms=$(grep -oE '\[ok\] No violation found \([0-9]+ms\)' "$log_file" | grep -oE '[0-9]+' | tail -n 1 || true)
explored_states=$(grep -oE '\[Veil\] Explored [0-9]+ states\.' "$log_file" | grep -oE '[0-9]+' | tail -n 1 || true)
explore_ms=$(grep -oE '"elapsedMs":[0-9]+' "$log_file" | grep -oE '[0-9]+' | tail -n 1 || true)

summary=$(cat <<EOF
## Veil 全状態の検査

- **対象**: Quint の仕様 \`$SPEC_PATH\`（参照先の \`models/attractor/types.qnt\` を含む、コミット \`$GITHUB_SHA\`）、不変条件 \`$INVARIANT\`
- **道具**: Quint \`$QUINT_VERSION\`、Veil（Lean \`v4.35.0\`・mathlib なし）、キャッシュヒット: \`${CACHE_HIT:-false}\`
- **結果**: 終了コード \`$status\`、到達状態数 \`${explored_states:-unknown}\`
- **所要時間**:
  - 合計（壁時計）: ${total_sec}s
  - Veil ワークスペース構築（開始〜チェッカー起動前）: ${workspace_build_sec}s
  - チェッカー構築と探索（チェッカー起動〜終了）: ${check_phase_sec}s（Veil 報告: ${checker_ms:-unknown}ms、探索本体: ${explore_ms:-unknown}ms）
- **信頼の前提**: Quint のパーサと型検査、Veil の取り込み（\`Embed.lean\`・\`Builtins.lean\`）、Veil のモデル検査器の実装（\`#model_check compiled\`）、Lean のコンパイラと実行時を信頼した上で成り立つ。これは仕様に書いた標本の定数と到達する状態の範囲を残らずたどった検査であって、Lean のカーネルが検査した証明ではない。Rust 実装が仕様どおりに動くことは MBT（\`quint-connect\`）と Aeneas＋Lean で別途検証する。
EOF
)

printf '\n%s\n' "$summary"
printf '%s\n' "$summary" >> "$GITHUB_STEP_SUMMARY"
exit "$status"
"###;

/// `verification-weekly.yml`, step `Open an issue`.
const ISSUE: &str = r###"set -euo pipefail
failed_jobs=$(printf '%s' "$NEEDS_JSON" | jq -r 'to_entries[] | select(.value.result == "failure" or .value.result == "cancelled") | "- \(.key): \(.value.result)"')
gh issue create --repo "$GITHUB_REPOSITORY" \
  --title "週1回の検証が失敗または時間切れになりました（$(date -u +%Y-%m-%d)）" \
  --body "$(printf 'Verification Weekly で次のジョブが失敗または時間切れになりました。\n\n%s\n\nログを確認してください: %s\n' "$failed_jobs" "$RUN_URL")"
"###;

/// A `gh` that records its arguments, each ended by a NUL byte, prints `$GH_STDOUT`, and fails when `GH_FAIL` is set.
const GH: &str = "#!/bin/sh\nprintf '%s\\0' \"$@\" >> \"$GH_LOG\"\nprintf '%s' \"$GH_STDOUT\"\n[ -z \"$GH_FAIL\" ]\n";

/// A `mise` that runs what follows `exec --`, as `mise exec` does with the tools already on the `PATH`.
const MISE: &str = "#!/bin/sh\n[ \"$1\" = exec ] && [ \"$2\" = -- ] || exit 90\nshift 2\nexec \"$@\"\n";

/// A `quint` that prints its arguments and the lines of `$QUINT_LOG`, and exits with `$QUINT_EXIT`.
const QUINT: &str = "#!/bin/bash\nprintf 'quint %s\\n' \"$*\"\ncat \"$QUINT_LOG\"\nexit \"${QUINT_EXIT:-0}\"\n";

/// The `lake` of elan, which the check selects through `$HOME/.elan/bin`.
const LAKE: &str = "#!/bin/sh\necho 'Lake version 5.0.0-src (Lean version 4.35.0)'\n";

/// A temporary directory, removed when dropped.
struct Dir(PathBuf);

impl Dir {
  fn new(name: &str) -> Self {
    let dir = std::env::temp_dir().join(format!("xtask-security-weekly-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("bin")).expect("temporary directory");
    fs::create_dir_all(dir.join("home/.elan/bin")).expect("elan directory");
    fs::create_dir_all(dir.join("runner")).expect("runner directory");
    executable(&dir.join("bin/gh"), GH);
    executable(&dir.join("bin/mise"), MISE);
    executable(&dir.join("bin/quint"), QUINT);
    executable(&dir.join("home/.elan/bin/lake"), LAKE);
    executable(&dir.join("home/.elan/bin/elan"), "#!/bin/sh\nexit 0\n");
    Self(dir)
  }

  fn path(&self, name: &str) -> PathBuf {
    self.0.join(name)
  }
}

impl Drop for Dir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

fn executable(path: &Path, text: &str) {
  fs::write(path, text).expect("stub is written");
  fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("stub is executable");
}

/// What a run printed and wrote: standard output, `$GITHUB_OUTPUT`, `$GITHUB_STEP_SUMMARY`, the arguments of `gh`, and
/// whether it succeeded. Standard error is kept apart, since `jq` and the command word their errors differently.
#[derive(Debug, PartialEq, Eq)]
struct Seen {
  stdout: String,
  github_output: String,
  summary: String,
  gh: String,
  code: Option<i32>,
}

fn seen(dir: &Dir, output: &Output) -> (Seen, String) {
  let read = |name: &str| fs::read_to_string(dir.path(name)).unwrap_or_default();
  let seen = Seen {
    stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
    github_output: read("github_output"),
    summary: read("summary"),
    gh: read("gh.log"),
    code: output.status.code(),
  };
  for name in ["github_output", "summary", "gh.log"] {
    let _ = fs::remove_file(dir.path(name));
  }
  (seen, String::from_utf8_lossy(&output.stderr).into_owned())
}

fn prepare(command: &mut Command, dir: &Dir, env: &[(&str, &str)]) {
  command
    .current_dir(&dir.0)
    .env("GITHUB_OUTPUT", dir.path("github_output"))
    .env("GITHUB_STEP_SUMMARY", dir.path("summary"))
    .env("GH_LOG", dir.path("gh.log"))
    .env("HOME", dir.path("home"))
    .env("RUNNER_TEMP", dir.path("runner"))
    .env("GITHUB_REPOSITORY", "ideo-plus/fraktory")
    .env("GITHUB_ACTIONS", "true")
    .env("PATH", format!("{}:{}", dir.path("bin").display(), std::env::var("PATH").unwrap_or_default()));
  for (key, value) in env {
    command.env(key, value);
  }
}

fn old(dir: &Dir, script: &str, env: &[(&str, &str)]) -> (Seen, String) {
  let mut command = Command::new("bash");
  command.args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script]);
  prepare(&mut command, dir, env);
  let output = command.output().expect("bash runs");
  seen(dir, &output)
}

fn new(dir: &Dir, args: &[&str], env: &[(&str, &str)]) -> (Seen, String) {
  let mut command = Command::new(env!("CARGO_BIN_EXE_xtask"));
  command.args(args);
  prepare(&mut command, dir, env);
  let output = command.output().expect("xtask runs");
  seen(dir, &output)
}

fn require_jq() {
  let found = Command::new("jq").arg("--version").output().is_ok_and(|output| output.status.success());
  assert!(found, "the former scripts need jq");
}

// ---------- security.yml ----------

/// A finding of a secret, with the parts that must never be printed.
const SECRET: &str = r#"{"RuleID":"aws-access-key-id","Category":"AWS","Title":"AWS Access Key ID",
  "Match":"key = AKIASUPERSECRETVALUE1","Code":{"Lines":[{"Content":"key = AKIASUPERSECRETVALUE1"}]}}"#;

fn trivy_reports() -> Vec<(&'static str, Option<String>)> {
  vec![
    ("missing", None),
    ("empty", Some(String::new())),
    ("whitespace only", Some(" \n\t\n".to_owned())),
    ("no results", Some(r#"{"SchemaVersion":2,"ArtifactName":"."}"#.to_owned())),
    ("null results", Some(r#"{"Results":null}"#.to_owned())),
    (
      "clean results",
      Some(r#"{"Results":[{"Target":"Cargo.lock","Class":"lang-pkgs","Vulnerabilities":null}]}"#.to_owned()),
    ),
    (
      "misconfigurations that pass",
      Some(
        r#"{"Results":[{"Target":"Dockerfile","Misconfigurations":[{"ID":"DS002","Status":"PASS"},
        {"ID":"DS026","Status":"fail"},{"ID":"DS001","Status":""},{"ID":"DS003"},null]}]}"#
          .to_owned(),
      ),
    ),
    (
      "findings in every section",
      Some(format!(
        r#"{{"Results":[
          {{"Target":"Cargo.lock","Vulnerabilities":[{{"VulnerabilityID":"RUSTSEC-2024-0003"}},
            {{"VulnerabilityID":"CVE-2024-1"}},{{"VulnerabilityID":"RUSTSEC-2024-0003"}},{{"PkgName":"no-id"}}]}},
          {{"Target":"Dockerfile","Misconfigurations":[{{"ID":"DS002","Status":"FAIL"}},{{"ID":"DS026","Status":"PASS"}},
            {{"ID":"DS002","Status":"FAIL"}},{{"ID":"AVD-1","Status":"FAIL"}}]}},
          {{"Target":"src/config.rs","Secrets":[{SECRET},{SECRET}]}},
          {{"Target":"b","Vulnerabilities":[{{"VulnerabilityID":"CVE-2024-1"}},{{"VulnerabilityID":"aws-access-key-id"}}]}}
        ]}}"#
      )),
    ),
    (
      "results as an object and odd IDs",
      Some(
        r#"{"Results":{"x":{"Secrets":{"a":{"RuleID":"b-rule"},"c":{"RuleID":"a-rule"}}},
        "y":{"Vulnerabilities":[{"VulnerabilityID":true},{"VulnerabilityID":5},{"VulnerabilityID":null},
        {"VulnerabilityID":"Z"},{"VulnerabilityID":"z"},{"VulnerabilityID":"é"},{"VulnerabilityID":""}]},
        "z":null}}"#
          .to_owned(),
      ),
    ),
    (
      "a repeated key keeps the last value",
      Some(r#"{"Results":[{"Secrets":[{"RuleID":"first","RuleID":"last"}]}]}"#.to_owned()),
    ),
    (
      "a realistic report",
      Some(format!(
        r#"{{"SchemaVersion":2,"CreatedAt":"2026-12-07T21:07:50.123456789Z","Results":[{{"Target":"Cargo.lock",
          "Class":"lang-pkgs","Type":"cargo","Vulnerabilities":[{{"VulnerabilityID":"RUSTSEC-2024-0421",
          "PkgName":"idna","InstalledVersion":"0.5.0","Severity":"HIGH","Title":"\u300cidna\u300d \ud83d\ude00 \/x",
          "Description":"説明\n\t\"引用\"","CVSS":{{"nvd":{{"V3Score":7.5,"V2Score":5e0,"Delta":-1.25E-3}}}},
          "References":[],"PublishedDate":null,"Fixed":true}}]}},
          {{"Target":"src/config.rs","Class":"secret","Secrets":[{SECRET}]}}]}}"#
      )),
    ),
    ("not JSON", Some(r#"{"Results":[{"Secrets":[{"RuleID":"x"}]"#.to_owned())),
    ("not JSON with a secret", Some(format!(r#"{{"Results":[{{"Secrets":[{SECRET},"#))),
    ("a secret that is not an object", Some(r#"{"Results":[{"Secrets":["AKIASUPERSECRETVALUE1"]}]}"#.to_owned())),
    ("a finding that is not an object", Some(r#"{"Results":[{"Vulnerabilities":["CVE-1"]}]}"#.to_owned())),
    ("a result that is not an object", Some(r#"{"Results":["Cargo.lock"]}"#.to_owned())),
    ("a report that is not an object", Some(r#"[{"Results":[]}]"#.to_owned())),
  ]
}

#[test]
fn the_trivy_summary_matches_the_former_jq() {
  require_jq();
  let dir = Dir::new("trivy");
  let report = dir.path("runner/trivy-secrets.json");
  let report_path = report.to_str().expect("UTF-8 path");
  for (case, text) in trivy_reports() {
    let write = || {
      let _ = fs::remove_file(&report);
      if let Some(text) = &text {
        fs::write(&report, text).expect("report is written");
      }
    };
    write();
    let env = [("REPORT", report_path), ("SCAN_NAME", "secrets")];
    let (former, former_stderr) = old(&dir, TRIVY, &env);
    assert!(!report.exists(), "{case}: the former script removes the report");
    write();
    let (command, command_stderr) = new(&dir, &["trivy-summary", report_path, "secrets"], &env);
    assert!(!report.exists(), "{case}: the command removes the report");
    for text in [&command.stdout, &command.summary, &command_stderr, &former.stdout, &former.summary, &former_stderr] {
      assert!(!text.contains("SUPERSECRET"), "{case}: a secret value was printed: {text}");
    }
    let unreadable = [
      "not JSON",
      "not JSON with a secret",
      "a secret that is not an object",
      "a finding that is not an object",
      "a result that is not an object",
      "a report that is not an object",
    ]
    .contains(&case);
    assert_eq!(former.code == Some(5) || former.code == Some(2), unreadable, "{case}: {former_stderr}");
    if unreadable {
      // jq の読み取りの失敗（2、5）は、今の命令では 1 になる。どちらも要約を書かずに失敗する。
      assert_eq!(command.code, Some(1), "{case}: {command_stderr}");
      assert_eq!((command.stdout.as_str(), command.summary.as_str()), ("", ""), "{case}");
      assert_eq!((former.stdout.as_str(), former.summary.as_str()), ("", ""), "{case}");
    } else {
      assert_eq!(command, former, "{case}: {command_stderr}");
    }
  }
}

#[test]
fn the_trivy_table_lists_the_counted_ids_in_order() {
  let dir = Dir::new("trivy-table");
  let report = dir.path("runner/trivy-vulnerabilities.json");
  let (_, text) = trivy_reports().into_iter().find(|(case, _)| *case == "findings in every section").expect("case");
  fs::write(&report, text.expect("text")).expect("report is written");
  let path = report.to_str().expect("UTF-8 path");
  let (command, _) = new(&dir, &["trivy-summary", path, "vulnerabilities"], &[]);
  assert_eq!(
    command.summary,
    "## Trivy (vulnerabilities)\n\n| ID | 件数 |\n|----|------|\n| null | 1 |\n| AVD-1 | 1 |\n| CVE-2024-1 | 2 |\n\
     | DS002 | 2 |\n| RUSTSEC-2024-0003 | 2 |\n| aws-access-key-id | 3 |\n"
  );
  assert_eq!(command.stdout, "::error::Trivy found issues. See the job summary for the rule IDs and counts.\n");
  assert_eq!(command.code, Some(1));
}

#[test]
fn the_trivy_summary_never_leaks_fake_secrets_or_matched_lines() {
  let dir = Dir::new("trivy-secret-non-leakage");
  let fake_secret = "FAKE_SECRET_DO_NOT_LEAK_987654321";
  let fake_line = r#"token = "FAKE_SECRET_DO_NOT_LEAK_987654321""#;
  let fake_title = "Fake Secret Title FAKE_SECRET_DO_NOT_LEAK_987654321";
  let fake_desc = "Description containing FAKE_SECRET_DO_NOT_LEAK_987654321";
  let secret_report = format!(
    r#"{{"SchemaVersion":2,"Results":[{{"Target":"src/auth.rs","Class":"secret","Secrets":[
      {{"RuleID":"fake-api-token","Category":"Generic","Title":"{fake_title}","Description":"{fake_desc}",
        "Match":"token = \"FAKE_SECRET_DO_NOT_LEAK_987654321\"",
        "Code":{{"Lines":[{{"Number":42,"Content":"token = \"FAKE_SECRET_DO_NOT_LEAK_987654321\""}}]}}}},
      {{"RuleID":"fake-api-token","Category":"Generic","Title":"{fake_title}",
        "Match":"{fake_secret}","StartLine":99,"EndLine":99}}
    ]}}]}}"#
  );
  let vuln_report =
    r#"{"SchemaVersion":2,"Results":[{"Target":"Cargo.lock","Class":"lang-pkgs","Vulnerabilities":null}]}"#;

  // 1. 単一スキャン呼び出し（secrets）
  let single = dir.path("runner/trivy-secrets.json");
  fs::write(&single, &secret_report).expect("secret report is written");
  let single_path = single.to_str().expect("UTF-8 path");
  let (command, stderr) = new(&dir, &["trivy-summary", single_path, "secrets"], &[]);
  assert!(!single.exists(), "single scan removes the report");
  assert_eq!(command.code, Some(1), "secret detection fails the step");
  assert!(command.summary.contains("| fake-api-token | 2 |"), "counts the detected rule ID: {}", command.summary);
  for output in [&command.summary, &command.stdout, &stderr] {
    for forbidden in [fake_secret, fake_line, "token = ", fake_title, fake_desc] {
      assert!(!output.contains(forbidden), "leaked {forbidden:?} in output:\n{output}");
    }
  }

  // 2. 直列 2 スキャン呼び出し（--scan vulnerabilities ... --scan secrets ...）
  let vuln = dir.path("runner/trivy-vulnerabilities.json");
  let sec = dir.path("runner/trivy-secrets.json");
  fs::write(&vuln, vuln_report).expect("vuln report is written");
  fs::write(&sec, &secret_report).expect("secret report is written");
  let vuln_path = vuln.to_str().expect("UTF-8 path");
  let sec_path = sec.to_str().expect("UTF-8 path");
  let (multi, multi_stderr) = new(
    &dir,
    &["trivy-summary", "--scan", "vulnerabilities", vuln_path, "success", "--scan", "secrets", sec_path, "success"],
    &[],
  );
  assert!(!vuln.exists() && !sec.exists(), "multi scan removes both reports");
  assert_eq!(multi.code, Some(1), "secret detection in multi scan fails the step");
  assert!(multi.summary.contains("## Trivy (vulnerabilities)"), "{}", multi.summary);
  assert!(multi.summary.contains("## Trivy (secrets)"), "{}", multi.summary);
  assert!(multi.summary.contains("| fake-api-token | 2 |"), "{}", multi.summary);
  for output in [&multi.summary, &multi.stdout, &multi_stderr] {
    for forbidden in [fake_secret, fake_line, "token = ", fake_title, fake_desc] {
      assert!(!output.contains(forbidden), "leaked {forbidden:?} in multi-scan output:\n{output}");
    }
  }

  // 3. 壊れた JSON に秘密値が含まれる負の対照でも漏洩しない
  let broken = dir.path("runner/trivy-broken-secrets.json");
  fs::write(&broken, format!(r#"{{"Results":[{{"Secrets":[{{"Match":"{fake_secret}""#)).expect("broken report");
  let broken_path = broken.to_str().expect("UTF-8 path");
  let (broken_out, broken_stderr) = new(&dir, &["trivy-summary", "--scan", "secrets", broken_path, "success"], &[]);
  assert!(!broken.exists(), "broken report is still removed");
  assert_eq!(broken_out.code, Some(1));
  for output in [&broken_out.summary, &broken_out.stdout, &broken_stderr] {
    assert!(!output.contains(fake_secret), "leaked secret from broken JSON:\n{output}");
  }
}

#[test]
fn the_trivy_summary_lists_existing_manifests_without_reading_contents() {
  let dir = Dir::new("trivy-manifests");
  let forbidden_content = "FAKE_MANIFEST_SECRET_NEVER_READ_12345";
  fs::create_dir_all(dir.path("verification/lean")).expect("lean dir");
  fs::create_dir_all(dir.path("target")).expect("target dir");
  fs::create_dir_all(dir.path("node_modules/pkg")).expect("node_modules dir");
  fs::create_dir_all(dir.path(".lake")).expect(".lake dir");
  fs::create_dir_all(dir.path("_apalache-out")).expect("_apalache-out dir");

  for path in ["Cargo.toml", "Cargo.lock", "package.json", "package-lock.json", "verification/lean/lake-manifest.json"]
  {
    fs::write(dir.path(path), forbidden_content).expect("manifest written");
  }
  for excluded in
    ["target/Cargo.toml", "node_modules/pkg/package.json", ".lake/lake-manifest.json", "_apalache-out/Cargo.toml"]
  {
    fs::write(dir.path(excluded), forbidden_content).expect("excluded manifest written");
  }

  let vuln = dir.path("runner/trivy-vulnerabilities.json");
  let sec = dir.path("runner/trivy-secrets.json");
  fs::write(
    &vuln,
    r#"{"Results":[{"Target":"Cargo.lock","Class":"lang-pkgs","Vulnerabilities":null},
                   {"Target":"package-lock.json","Class":"lang-pkgs","Vulnerabilities":null}]}"#,
  )
  .expect("vuln report");
  fs::write(&sec, r#"{"Results":[]}"#).expect("sec report");

  let (out, stderr) = new(
    &dir,
    &[
      "trivy-summary",
      "--scan",
      "vulnerabilities",
      vuln.to_str().expect("UTF-8"),
      "success",
      "--scan",
      "secrets",
      sec.to_str().expect("UTF-8"),
      "success",
    ],
    &[],
  );
  assert_eq!(out.code, Some(0), "stderr: {stderr}");
  assert!(!vuln.exists() && !sec.exists());
  for expected in [
    "`Cargo.lock`",
    "`Cargo.toml`",
    "`package-lock.json`",
    "`package.json`",
    "`verification/lean/lake-manifest.json`",
    "Trivy `lang-pkgs` 検出対象: `Cargo.lock`, `package-lock.json`",
    "除外ディレクトリ: `target`, `node_modules`, `.git`, `.lake`, `_apalache-out`",
  ] {
    assert!(out.summary.contains(expected), "missing {expected} in:\n{}", out.summary);
  }
  for excluded in
    ["target/Cargo.toml", "node_modules/pkg/package.json", ".lake/lake-manifest.json", "_apalache-out/Cargo.toml"]
  {
    assert!(!out.summary.contains(excluded), "unexpected excluded path {excluded} in:\n{}", out.summary);
  }
  for text in [&out.summary, &out.stdout, &stderr] {
    assert!(!text.contains(forbidden_content), "manifest file contents were read and leaked:\n{text}");
  }
}

#[test]
fn the_trivy_multi_scan_continues_after_vulnerability_failure() {
  let dir = Dir::new("trivy-multi-continue");
  let vuln = dir.path("runner/trivy-vulnerabilities.json");
  let sec = dir.path("runner/trivy-secrets.json");
  fs::write(&sec, r#"{"Results":[]}"#).expect("sec report");

  // vulnerabilities が Trivy ステップ自体で失敗しても secrets の要約は継続し、全体は失敗する
  let (out, stderr) = new(
    &dir,
    &[
      "trivy-summary",
      "--scan",
      "vulnerabilities",
      vuln.to_str().expect("UTF-8"),
      "failure",
      "--scan",
      "secrets",
      sec.to_str().expect("UTF-8"),
      "success",
    ],
    &[],
  );
  assert_eq!(out.code, Some(1), "stderr: {stderr}");
  assert!(!sec.exists());
  assert!(
    out.summary.contains("## Trivy (vulnerabilities)\n\nTrivy failed before completing the scan."),
    "{}",
    out.summary
  );
  assert!(out.summary.contains("## Trivy (secrets)\n\n検出なし"), "{}", out.summary);
  assert!(out.stdout.contains("::error::Trivy (vulnerabilities) failed before completing the scan."), "{}", out.stdout);
}

// ---------- verification-weekly.yml: changes ----------

#[test]
fn the_changes_decision_matches_the_former_script() {
  let dir = Dir::new("changes");
  let workflow_ref = "ideo-plus/fraktory/.github/workflows/verification-weekly.yml@refs/heads/main";
  let cases: [(&str, &str, &str, bool); 7] = [
    ("workflow_dispatch", "abc", "", false),
    ("push", "abc", "abc", false),
    ("schedule", "abc", "abc\n", false),
    ("schedule", "abc", "def\n", false),
    ("schedule", "abc", "\n", false),
    ("schedule", "", "", false),
    ("schedule", "abc", "abc\n", true),
  ];
  for (event, sha, previous, gh_fails) in cases {
    let fail = if gh_fails { "1" } else { "" };
    let env = [
      ("EVENT_NAME", event),
      ("WORKFLOW_REF", workflow_ref),
      ("GITHUB_SHA", sha),
      ("GH_STDOUT", previous),
      ("GH_FAIL", fail),
    ];
    let (former, _) = old(&dir, CHANGES, &env);
    let (command, stderr) = new(&dir, &["weekly-changes", event, workflow_ref, sha], &env);
    assert_eq!(command, former, "{event} {sha:?} {previous:?} gh fails: {gh_fails}: {stderr}");
    if event == "schedule" {
      assert!(
        former.gh.contains("repos/ideo-plus/fraktory/actions/workflows/verification-weekly.yml/runs?event=schedule"),
        "{}",
        former.gh
      );
    } else {
      assert_eq!(former.gh, "", "only a scheduled run reads the previous run");
    }
    assert_eq!(command.code == Some(0), !gh_fails, "a failure of gh fails the step");
  }
}

// ---------- verification-weekly.yml: veil ----------

/// The summary with only the wall-clock seconds before the first `s` after `: ` replaced by `N`, since the clock
/// decides them; deterministic metrics later on the line (`checker_ms`, `explore_ms`) stay unchanged.
fn without_seconds(text: &str) -> String {
  text
    .lines()
    .map(|line| {
      let Some((head, rest)) =
        line.split_once(": ").filter(|_| line.contains("合計（壁時計）") || line.contains("チェッカー起動"))
      else {
        return line.to_owned();
      };
      let Some((seconds, tail)) = rest.split_once('s') else {
        return line.to_owned();
      };
      let mut out = format!("{head}: ");
      let mut in_number = false;
      for character in seconds.chars() {
        let numeric = character.is_ascii_digit() || (character == '-' && !in_number);
        if !numeric {
          out.push(character);
        } else if !in_number {
          out.push('N');
        }
        in_number = numeric;
      }
      out.push('s');
      out.push_str(tail);
      out
    })
    .collect::<Vec<_>>()
    .join("\n")
}

fn veil_logs() -> Vec<(&'static str, String, &'static str)> {
  vec![
    (
      "a passing check",
      "Building the Veil workspace\n[Veil] Running Veil's model checker\n[Veil] Explored 3360 states.\n\
       {\"elapsedMs\":55}\n[ok] No violation found (114986ms).\n"
        .to_owned(),
      "0",
    ),
    (
      "a violation with stderr",
      "[Veil] Running Veil's model checker (compiled)\n[Veil] Explored 12 states.\n[Veil] Explored 20 states.\n\
       error: invariant violated\n"
        .to_owned(),
      "1",
    ),
    (
      "no marker and no numbers",
      "[ok] No violation found (ms)\n[Veil] Explored 5 states\n{\"elapsedMs\": 9}\n".to_owned(),
      "0",
    ),
    ("a last line without a newline", "[Veil] Explored 7 states.\n[Veil] Explored 8 states.".to_owned(), "0"),
    ("a NUL byte", "[Veil] Explo\0red 9 states.\n".to_owned(), "0"),
    ("an empty log", String::new(), "137"),
  ]
}

#[test]
fn the_veil_summary_matches_the_former_script() {
  let dir = Dir::new("veil");
  for (case, log, exit) in veil_logs() {
    fs::write(dir.path("quint.log"), &log).expect("log is written");
    let log_path = dir.path("quint.log");
    let env = [
      ("QUINT_LOG", log_path.to_str().expect("UTF-8 path")),
      ("QUINT_EXIT", exit),
      ("SPEC_PATH", "models/attractor/value_rules.qnt"),
      ("INVARIANT", "valueRulesInvariant"),
      ("QUINT_VERSION", "0.35.0"),
      ("CACHE_HIT", ""),
      ("GITHUB_SHA", "77b3c59ccf1d960794135feaf21e0e374304b9fb"),
    ];
    let (mut former, _) = old(&dir, VEIL, &env);
    let _ = fs::remove_file(dir.path("runner/veil-build-end.txt"));
    let _ = fs::remove_file(dir.path("runner/veil-check.log"));
    let (mut command, stderr) =
      new(&dir, &["veil-check", "models/attractor/value_rules.qnt", "valueRulesInvariant"], &env);
    for seen in [&mut former, &mut command] {
      seen.stdout = without_seconds(&seen.stdout);
      seen.summary = without_seconds(&seen.summary);
    }
    assert_eq!(command, former, "{case}: {stderr}");
    if case == "a passing check" {
      assert!(command.summary.contains("Veil 報告: 114986ms、探索本体: 55ms"), "{}", command.summary);
    }
    assert_eq!(command.code, Some(exit.parse().expect("exit code")), "{case}");
  }
}

#[test]
fn the_veil_summary_says_n_a_without_the_marker() {
  let dir = Dir::new("veil-n-a");
  fs::write(dir.path("quint.log"), "[Veil] Explored 5 states.\n").expect("log is written");
  let log_path = dir.path("quint.log");
  let env = [("QUINT_LOG", log_path.to_str().expect("UTF-8 path")), ("CACHE_HIT", "true")];
  let (command, _) = new(&dir, &["veil-check", "m.qnt", "inv"], &env);
  assert!(command.summary.contains("（開始〜チェッカー起動前）: n/as\n"), "{}", command.summary);
  assert!(command.summary.contains("（チェッカー起動〜終了）: n/as（Veil 報告: unknownms、探索本体: unknownms）"));
  assert!(command.summary.contains("到達状態数 `5`"), "{}", command.summary);
  assert!(command.summary.contains("キャッシュヒット: `true`"), "{}", command.summary);
  assert!(command.stdout.contains("\nquint verify m.qnt --backend veil --invariants inv --verbosity 4\n"));
}

// ---------- verification-weekly.yml: report ----------

#[test]
fn the_issue_matches_the_former_script() {
  require_jq();
  let dir = Dir::new("issue");
  let run_url = "https://github.com/ideo-plus/fraktory/actions/runs/1";
  let cases: [(&str, &str, bool); 6] = [
    (
      "declared order",
      r#"{"changes":{"result":"success","outputs":{"run":"true"}},"model":{"result":"cancelled","outputs":{}},
        "veil":{"result":"success","outputs":{}},"mutations":{"result":"skipped","outputs":{}},
        "lean-from-scratch":{"result":"failure","outputs":{}}}"#,
      false,
    ),
    (
      "every job failed",
      r#"{"lean-from-scratch":{"result":"failure"},"changes":{"result":"failure"},"model":{"result":"cancelled"}}"#,
      false,
    ),
    ("nothing failed", r#"{"changes":{"result":"success"},"model":{"result":""},"veil":{}}"#, false),
    ("gh fails", r#"{"model":{"result":"failure"}}"#, true),
    ("not JSON", r#"{"model":"#, false),
    ("a job that is not an object", r#"{"model":"failure"}"#, false),
  ];
  for (case, needs, gh_fails) in cases {
    let fail = if gh_fails { "1" } else { "" };
    let env = [("NEEDS_JSON", needs), ("RUN_URL", run_url), ("GH_FAIL", fail)];
    let (former, _) = old(&dir, ISSUE, &env);
    let (command, stderr) = new(&dir, &["weekly-issue"], &env);
    let unreadable = ["not JSON", "a job that is not an object"].contains(&case);
    assert_eq!(former.code == Some(5) || former.code == Some(2), unreadable, "{case}");
    if unreadable {
      // jq の読み取りの失敗（2、5）は、今の命令では 1 になる。どちらも issue を立てずに失敗する。
      assert_eq!((command.code, command.gh.as_str()), (Some(1), ""), "{case}: {stderr}");
      assert_eq!(former.gh, "", "{case}");
    } else {
      assert_eq!(command, former, "{case}: {stderr}");
    }
  }
}

#[test]
fn the_issue_names_the_failed_jobs_in_the_order_of_needs() {
  let dir = Dir::new("issue-body");
  let needs =
    r#"{"veil":{"result":"cancelled"},"changes":{"result":"success"},"lean-from-scratch":{"result":"failure"}}"#;
  let env = [("NEEDS_JSON", needs), ("RUN_URL", "https://example.com/run")];
  let (command, _) = new(&dir, &["weekly-issue"], &env);
  let args: Vec<&str> = command.gh.split('\0').collect();
  assert_eq!(&args[..5], ["issue", "create", "--repo", "ideo-plus/fraktory", "--title"]);
  assert!(args[5].starts_with("週1回の検証が失敗または時間切れになりました（"), "{}", args[5]);
  assert_eq!(args[6], "--body");
  assert_eq!(
    args[7],
    "Verification Weekly で次のジョブが失敗または時間切れになりました。\n\n- veil: cancelled\n- lean-from-scratch: failure\n\n\
     ログを確認してください: https://example.com/run"
  );
}
