//! `cargo xtask check-thread-fix-commits`: verifies that every resolved review-thread reply claiming a fix cites a
//! commit SHA pushed before the PR head (including force-push history), with a `REQUIRE_SHA_SINCE` cutoff
//! (`.github/workflows/review-thread-resolution.yml`).
//!
//! All pure policy decisions live in `fraktory_tool_decision::workflow::thread_fix_commits` and
//! `fraktory_tool_decision::local_gate::evidence::since`. This module is the thin I/O shell.

use std::{
  collections::HashSet,
  env,
  process::{Command, ExitCode, Stdio},
};

use fraktory_tool_decision::{
  local_gate::evidence::check_since,
  workflow::thread_fix_commits::{decide_check, decide_reply, starts_with_fix_word, ReplyInput, ReplyVerdict},
};
use quint_lean::Json;

const USAGE: &str = "使い方: cargo xtask check-thread-fix-commits [--repo <owner/name>] --pr <PR番号> \
                     [--head <SHA>] [--require-sha-since <RFC3339-UTC>] [--explain-word <語>]";

const DEFAULT_EXPLAIN_WORD: &str = "確認しました";
const DEFAULT_REQUIRE_SHA_SINCE: &str = "2026-12-09T02:00:00Z";

const THREADS_QUERY: &str = r#"
query($owner: String!, $name: String!, $number: Int!, $cursor: String) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      items: reviewThreads(first: 100, after: $cursor) {
        pageInfo { hasNextPage endCursor }
        nodes {
          isResolved
          comments(first: 100) {
            totalCount
            nodes {
              author { __typename }
              body
              url
              createdAt
            }
          }
        }
      }
    }
  }
}
"#;

const FORCE_PUSHES_QUERY: &str = r#"
query($owner: String!, $name: String!, $number: Int!, $cursor: String) {
  repository(owner: $owner, name: $name) {
    pullRequest(number: $number) {
      items: timelineItems(first: 100, after: $cursor, itemTypes: [HEAD_REF_FORCE_PUSHED_EVENT]) {
        pageInfo { hasNextPage endCursor }
        nodes {
          ... on HeadRefForcePushedEvent {
            beforeCommit { oid }
            afterCommit { oid }
          }
        }
      }
    }
  }
}
"#;

struct Options {
  repo: String,
  pr: u64,
  head: Option<String>,
  require_sha_since: String,
  explain_word: String,
}

struct ThreadComment {
  is_bot: bool,
  body: String,
  url: String,
  created_at: String,
}

struct ReviewThread {
  is_resolved: bool,
  total_count: usize,
  comments: Vec<ThreadComment>,
}

/// Runs `cargo xtask check-thread-fix-commits`.
pub(crate) fn run(args: &[String]) -> ExitCode {
  let options = match parse_args(args) {
    | Ok(options) => options,
    | Err(message) => {
      eprintln!("{message}\n{USAGE}");
      return ExitCode::from(2);
    },
  };
  run_with_options(&options)
}

fn parse_args(args: &[String]) -> Result<Options, String> {
  let mut repo = env::var("GITHUB_REPOSITORY").ok().filter(|v| !v.is_empty());
  let mut pr: Option<u64> = None;
  let mut head: Option<String> = None;
  let mut require_sha_since = DEFAULT_REQUIRE_SHA_SINCE.to_owned();
  let mut explain_word = DEFAULT_EXPLAIN_WORD.to_owned();

  let mut idx = 0;
  while idx < args.len() {
    let flag = args[idx].as_str();
    let next_value = |i: usize| -> Result<&str, String> {
      args.get(i + 1).map(String::as_str).ok_or_else(|| format!("{flag} に値が必要です"))
    };
    match flag {
      | "--repo" => {
        repo = Some(next_value(idx)?.to_owned());
        idx += 2;
      },
      | "--pr" => {
        let raw = next_value(idx)?;
        let parsed: u64 = raw.parse().map_err(|_| format!("--pr は正の整数で指定してください: {raw:?}"))?;
        if parsed == 0 {
          return Err("--pr は 1 以上で指定してください".to_owned());
        }
        pr = Some(parsed);
        idx += 2;
      },
      | "--head" => {
        let value = next_value(idx)?;
        if !value.is_empty() {
          head = Some(value.to_owned());
        }
        idx += 2;
      },
      | "--require-sha-since" => {
        require_sha_since = next_value(idx)?.to_owned();
        idx += 2;
      },
      | "--explain-word" => {
        explain_word = next_value(idx)?.to_owned();
        idx += 2;
      },
      | other => return Err(format!("未知の引数です: {other}")),
    }
  }

  let repo = repo.ok_or_else(|| "--repo または GITHUB_REPOSITORY が必要です".to_owned())?;
  if !is_owner_repo(&repo) {
    return Err(format!("--repo は owner/name 形式で指定してください: {repo:?}"));
  }
  let pr = pr.ok_or_else(|| "--pr が必要です".to_owned())?;
  Ok(Options { repo, pr, head, require_sha_since, explain_word })
}

fn is_owner_repo(repo: &str) -> bool {
  let Some((owner, name)) = repo.split_once('/') else {
    return false;
  };
  !owner.is_empty() && !name.is_empty() && !name.contains('/')
}

fn run_with_options(options: &Options) -> ExitCode {
  let head = match &options.head {
    | Some(head) => head.clone(),
    | None => match fetch_pr_head(&options.repo, options.pr) {
      | Ok(head) => head,
      | Err(message) => {
        eprintln!("error: {message}");
        return ExitCode::from(decide_check(true, 0, 0).exit_code());
      },
    },
  };

  if !has_commit(&head, Some(&options.repo)) {
    eprintln!("error: head {head} を GitHub からも取れない");
    return ExitCode::from(decide_check(true, 0, 0).exit_code());
  }

  let threads = match fetch_threads(&options.repo, options.pr) {
    | Ok(threads) => threads,
    | Err(message) => {
      eprintln!("error: {message}");
      return ExitCode::from(decide_check(true, 0, 0).exit_code());
    },
  };

  let force_pushes = match fetch_force_pushes(&options.repo, options.pr) {
    | Ok(pushes) => pushes,
    | Err(message) => {
      eprintln!("error: {message}");
      return ExitCode::from(decide_check(true, 0, 0).exit_code());
    },
  };

  let history = PushedHistory::up_to(&head, &force_pushes, Some(&options.repo));
  let head_short: String = head.chars().take(9).collect();

  let mut resolved_threads: usize = 0;
  let mut unread_threads: u64 = 0;
  let mut violation_count: u64 = 0;

  for thread in &threads {
    if !thread.is_resolved {
      continue;
    }
    resolved_threads += 1;
    if thread.total_count > thread.comments.len() {
      unread_threads += 1;
      let url = thread.comments.first().map_or("", |comment| comment.url.as_str());
      eprintln!(
        "error: 解決済みのスレッドの返信が {} 件あり、100 件を超えた分を読めない（{url}）。人が確かめてから merge する",
        thread.total_count
      );
    }

    for reply in thread.comments.iter().skip(1) {
      let claims_fix = starts_with_fix_word(reply.body.as_bytes());
      if reply.is_bot || !claims_fix {
        let _ = decide_reply(ReplyInput::new(
          thread.is_resolved,
          reply.is_bot,
          claims_fix,
          0,
          0,
          check_since(reply.created_at.as_bytes(), options.require_sha_since.as_bytes()),
        ));
        continue;
      }

      let cited = cited_commits(&reply.body, |sha| history.exists(sha));
      let unpushed: Vec<&String> = cited.iter().filter(|sha| !history.pushed(sha)).collect();
      let since_verdict = check_since(reply.created_at.as_bytes(), options.require_sha_since.as_bytes());
      let verdict = decide_reply(ReplyInput::new(
        thread.is_resolved,
        reply.is_bot,
        claims_fix,
        u64::try_from(cited.len()).unwrap_or(u64::MAX),
        u64::try_from(unpushed.len()).unwrap_or(u64::MAX),
        since_verdict,
      ));

      match verdict {
        | ReplyVerdict::Skip | ReplyVerdict::Pass => {},
        | ReplyVerdict::FailUnpushedCommit => {
          for sha in unpushed {
            violation_count += 1;
            eprintln!(
              "error: 解決済みのスレッドの返信が直しの {sha} を引いているが、{head_short} までに push されていない（{}）。\
               直しを push してから解決し直す（順は 直す→検査→push→返信して解決）",
              reply.url
            );
          }
        },
        | ReplyVerdict::FailMissingSha => {
          violation_count += 1;
          eprintln!(
            "error: 解決済みのスレッドの返信が直しを主張しているが、直しのコミットの SHA を書いていない（{}）。\
             直しなら push した SHA を書き、説明だけなら「{}」で始める",
            reply.url, options.explain_word
          );
        },
        | ReplyVerdict::FailInvalidTimestamp => {
          violation_count += 1;
          eprintln!(
            "error: 解決済みのスレッドの返信または REQUIRE_SHA_SINCE の日時形式が不正です（createdAt={:?}, \
             require_sha_since={:?}, {}）。RFC3339 UTC（YYYY-MM-DDTHH:MM:SSZ）で指定してください",
            reply.created_at, options.require_sha_since, reply.url
          );
        },
      }
    }
  }

  let verdict = decide_check(false, unread_threads, violation_count);
  println!(
    "PR #{} at {head_short}: resolved threads {resolved_threads}, violations {}",
    options.pr,
    unread_threads.saturating_add(violation_count)
  );
  ExitCode::from(verdict.exit_code())
}

/// Extracts commit SHAs cited by `body`:
/// - Every lowercase hex token (`[0-9a-f]{7,40}` containing at least one `[a-f]`) in the first sentence
///   (up to the first `。` or `\n`).
/// - Every lowercase hex token after the first sentence that `exists` recognizes as a commit of this repository.
/// - Every all-digit token (`[0-9]{7,40}`) anywhere in `body` that `exists` recognizes as a commit of this repository.
fn cited_commits<F>(body: &str, mut exists: F) -> Vec<String>
where
  F: FnMut(&str) -> bool,
{
  let first_sentence = match body.find(['。', '\n']) {
    | Some(end) => &body[..end],
    | None => body,
  };
  let in_first: HashSet<&str> = scan_alnum_tokens(first_sentence).into_iter().filter(|t| is_hex_sha(t)).collect();

  let mut result = Vec::new();
  for token in scan_alnum_tokens(body) {
    if is_hex_sha(token) && (in_first.contains(token) || exists(token)) {
      result.push(token.to_owned());
    }
  }
  for token in scan_alnum_tokens(body) {
    if is_all_digits_sha(token) && exists(token) {
      result.push(token.to_owned());
    }
  }
  result
}

fn scan_alnum_tokens(text: &str) -> Vec<&str> {
  let bytes = text.as_bytes();
  let mut tokens = Vec::new();
  let mut i = 0;
  while i < bytes.len() {
    if bytes[i].is_ascii_alphanumeric() {
      let start = i;
      while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
        i += 1;
      }
      tokens.push(&text[start..i]);
    } else {
      i += 1;
    }
  }
  tokens
}

fn is_hex_sha(token: &str) -> bool {
  let len = token.len();
  if !(7..=40).contains(&len) {
    return false;
  }
  let mut has_alpha = false;
  for byte in token.bytes() {
    if byte.is_ascii_digit() {
      continue;
    }
    if (b'a'..=b'f').contains(&byte) {
      has_alpha = true;
      continue;
    }
    return false;
  }
  has_alpha
}

fn is_all_digits_sha(token: &str) -> bool {
  let len = token.len();
  (7..=40).contains(&len) && token.bytes().all(|byte| byte.is_ascii_digit())
}

struct PushedHistory<'a> {
  heads: Vec<String>,
  repo: Option<&'a str>,
}

impl<'a> PushedHistory<'a> {
  fn up_to(head: &str, force_pushes: &[(String, String)], repo: Option<&'a str>) -> Self {
    Self { heads: history_heads(head, force_pushes, repo), repo }
  }

  fn exists(&self, sha: &str) -> bool {
    has_commit(sha, self.repo)
  }

  fn pushed(&self, sha: &str) -> bool {
    self.exists(sha) && self.heads.iter().any(|known| is_ancestor(sha, known))
  }
}

fn history_heads(head: &str, force_pushes: &[(String, String)], repo: Option<&str>) -> Vec<String> {
  let mut heads = vec![head.to_owned()];
  let mut pending: Vec<(String, String)> =
    force_pushes.iter().filter(|(_, after)| has_commit(after, repo)).cloned().collect();
  let mut grew = true;
  while grew {
    grew = false;
    let mut next_pending = Vec::with_capacity(pending.len());
    for (before, after) in pending {
      if heads.iter().any(|known| is_ancestor(&after, known)) && has_commit(&before, repo) {
        heads.push(before);
        grew = true;
      } else {
        next_pending.push((before, after));
      }
    }
    pending = next_pending;
  }
  heads
}

fn has_commit(rev: &str, repo: Option<&str>) -> bool {
  if git_commit_exists(rev) {
    return true;
  }
  let Some(repo) = repo else {
    return false;
  };
  let output = Command::new("gh")
    .args(["api", &format!("repos/{repo}/commits/{rev}"), "--jq", ".sha"])
    .stderr(Stdio::null())
    .output();
  let Ok(output) = output else {
    return false;
  };
  if !output.status.success() {
    return false;
  }
  let full = String::from_utf8_lossy(&output.stdout).trim().to_owned();
  if full.is_empty() {
    return false;
  }
  let mut fetch = Command::new("git");
  if let Some(header) = github_auth_header() {
    fetch.args(["-c", &format!("http.https://github.com/.extraheader={header}")]);
  }
  let _ = fetch
    .args(["fetch", "--quiet", "--no-tags", "--filter=blob:none", "origin", &full])
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status();
  git_commit_exists(&full)
}

fn github_auth_header() -> Option<String> {
  let token = env::var("GH_TOKEN").ok().filter(|v| !v.is_empty())?;
  let raw = format!("x-access-token:{token}");
  Some(format!("AUTHORIZATION: basic {}", base64_encode(raw.as_bytes())))
}

fn base64_encode(bytes: &[u8]) -> String {
  const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
  for chunk in bytes.chunks(3) {
    let b0 = u32::from(chunk[0]);
    let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
    let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
    let n = (b0 << 16) | (b1 << 8) | b2;
    out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
    out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
    if chunk.len() > 1 {
      out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
    } else {
      out.push('=');
    }
    if chunk.len() > 2 {
      out.push(TABLE[(n & 0x3f) as usize] as char);
    } else {
      out.push('=');
    }
  }
  out
}

fn git_commit_exists(rev: &str) -> bool {
  Command::new("git")
    .args(["cat-file", "-e", &format!("{rev}^{{commit}}")])
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .is_ok_and(|status| status.success())
}

fn is_ancestor(rev: &str, of: &str) -> bool {
  Command::new("git")
    .args(["merge-base", "--is-ancestor", rev, of])
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status()
    .is_ok_and(|status| status.success())
}

fn fetch_pr_head(repo: &str, pr: u64) -> Result<String, String> {
  let output = Command::new("gh")
    .args(["pr", "view", &pr.to_string(), "--repo", repo, "--json", "headRefOid", "--jq", ".headRefOid"])
    .output()
    .map_err(|error| format!("gh pr view を起動できない: {error}"))?;
  if !output.status.success() {
    let stderr = String::from_utf8_lossy(&output.stderr);
    return Err(format!("PR #{pr} の head を取れない: {}", stderr.trim()));
  }
  let head = String::from_utf8_lossy(&output.stdout).trim().to_owned();
  if head.is_empty() {
    return Err(format!("PR #{pr} の headRefOid が空です"));
  }
  Ok(head)
}

fn fetch_graphql_pages(query: &str, repo: &str, pr: u64) -> Result<Vec<Json>, String> {
  let (owner, name) = repo.split_once('/').ok_or_else(|| format!("不正な repo: {repo}"))?;
  let mut nodes = Vec::new();
  let mut cursor: Option<String> = None;
  loop {
    let mut cmd = Command::new("gh");
    cmd.args(["api", "graphql", "-f", &format!("query={query}")]).args([
      "-F",
      &format!("owner={owner}"),
      "-F",
      &format!("name={name}"),
      "-F",
      &format!("number={pr}"),
    ]);
    if let Some(ref c) = cursor {
      cmd.args(["-F", &format!("cursor={c}")]);
    }
    let output = cmd.output().map_err(|error| format!("gh api graphql を起動できない: {error}"))?;
    if !output.status.success() {
      let stderr = String::from_utf8_lossy(&output.stderr);
      return Err(format!("gh api graphql が失敗した: {}", stderr.trim()));
    }
    let body = String::from_utf8_lossy(&output.stdout);
    let parsed = Json::read("graphql", &body).map_err(|error| format!("GraphQL 応答の JSON 解析に失敗: {error}"))?;
    if parsed.get("errors").is_some_and(|errors| errors.as_array().is_some_and(|arr| !arr.is_empty())) {
      return Err(format!("gh api graphql がエラーを返した: {body}"));
    }
    let items = parsed
      .get("data")
      .and_then(|d| d.get("repository"))
      .and_then(|r| r.get("pullRequest"))
      .and_then(|p| p.get("items"))
      .ok_or_else(|| "GraphQL 応答に data.repository.pullRequest.items が無い".to_owned())?;
    let page_nodes =
      items.get("nodes").and_then(Json::as_array).ok_or_else(|| "GraphQL 応答に items.nodes が無い".to_owned())?;
    nodes.extend(page_nodes.iter().cloned());

    let page_info = items.get("pageInfo").ok_or_else(|| "GraphQL 応答に items.pageInfo が無い".to_owned())?;
    let has_next = matches!(page_info.get("hasNextPage"), Some(Json::Bool(true)));
    if !has_next {
      return Ok(nodes);
    }
    let next_cursor = page_info
      .get("endCursor")
      .and_then(Json::as_str)
      .filter(|value| !value.is_empty())
      .ok_or_else(|| "GraphQL 応答の hasNextPage=true だが endCursor が無い".to_owned())?;
    cursor = Some(next_cursor.to_owned());
  }
}

fn fetch_threads(repo: &str, pr: u64) -> Result<Vec<ReviewThread>, String> {
  let raw_nodes = fetch_graphql_pages(THREADS_QUERY, repo, pr)?;
  let mut threads = Vec::with_capacity(raw_nodes.len());
  for node in raw_nodes {
    let is_resolved = matches!(node.get("isResolved"), Some(Json::Bool(true)));
    let comments_obj = node.get("comments").ok_or_else(|| "reviewThread に comments が無い".to_owned())?;
    let comment_nodes = comments_obj
      .get("nodes")
      .and_then(Json::as_array)
      .ok_or_else(|| "reviewThread.comments に nodes が無い".to_owned())?;
    let total_count = match comments_obj.get("totalCount") {
      | Some(Json::Number(raw)) => raw.parse::<usize>().unwrap_or(comment_nodes.len()),
      | _ => comment_nodes.len(),
    };
    let mut comments = Vec::with_capacity(comment_nodes.len());
    for comment in comment_nodes {
      let is_bot = comment
        .get("author")
        .and_then(|author| author.get("__typename"))
        .and_then(Json::as_str)
        .is_some_and(|typename| typename == "Bot");
      let body = comment.get("body").and_then(Json::as_str).unwrap_or("").to_owned();
      let url = comment.get("url").and_then(Json::as_str).unwrap_or("").to_owned();
      let created_at = comment.get("createdAt").and_then(Json::as_str).unwrap_or("").to_owned();
      comments.push(ThreadComment { is_bot, body, url, created_at });
    }
    threads.push(ReviewThread { is_resolved, total_count, comments });
  }
  Ok(threads)
}

fn fetch_force_pushes(repo: &str, pr: u64) -> Result<Vec<(String, String)>, String> {
  let raw_nodes = fetch_graphql_pages(FORCE_PUSHES_QUERY, repo, pr)?;
  let mut pushes = Vec::new();
  for node in raw_nodes {
    let before = node.get("beforeCommit").and_then(|c| c.get("oid")).and_then(Json::as_str);
    let after = node.get("afterCommit").and_then(|c| c.get("oid")).and_then(Json::as_str);
    if let (Some(before), Some(after)) = (before, after) {
      if !before.is_empty() && !after.is_empty() {
        pushes.push((before.to_owned(), after.to_owned()));
      }
    }
  }
  Ok(pushes)
}
