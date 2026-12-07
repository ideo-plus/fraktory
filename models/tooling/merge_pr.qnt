// TAKT のマージ工程（scripts/takt/merge-pr.sh）の判断の参照モデル。
// 判断の Rust は crates/fraktory-tool-decision/src/merge_pr、MBT の driver は
// crates/fraktory-tool-decision/tests/merge_pr_mbt.rs、Lean の証明は verification/lean/FraktoryVerification/Tooling/MergePr.lean
// にある。
//
// - 観測したものから、次に観測するものか、終わる理由を決める処理（merge_pr::decide）
// - 再評価の実行を1回読んだ後に、読み直すか、待つのをやめるかを決める処理（merge_pr::RunWait::after、#61）
//
// runMerge は、観測の答えを最初にまとめて選び、decide を呼び出し側のループのように最後まで進めた道筋（求めた観測の
// 列、固定した HEAD、理由、結果の語）を状態に置く。答えの種類の名前は Rust の列挙型の名前と同じ綴りにし、driver は
// 綴りを Rust の値に変えて decide に渡す。
module merge_pr {
  // 観測の答え。綴りは Rust の merge_pr の型の構成子の名前。
  type Answers = {
    dry_run: bool,
    number_given: bool,
    // PullRequest: "Unreadable" | "NotOpen" | "Open"
    pull_request: str,
    // コミットは "a" か "b" で、driver は最後のバイトだけが違う2つの CommitId に変える。
    pr_head: str,
    local_head: str,
    // CheckState: "NotFinished" | "Failed" | "Passed"
    ci_gate: str,
    unresolved_comments: str,
    threads_total: int,
    threads_unresolved: int,
    // Reevaluation: "DispatchFailed" | "RunUnidentified" | "RunUnreadable" | "TimedOut" | "Completed"
    reevaluation: str,
    // RunConclusion: "Success" | "Failure" | "Other"。reevaluation が "Completed" のときだけ使う。
    conclusion: str,
    created_at_readable: bool,
    // Activity: "IssueComments" | "ReviewComments" | "Reviews"（読めなかった場所）| "Count"
    activity: str,
    activity_count: int,
    // MergeQueue: "Unreadable" | "NotRequired" | "Required" | "Queued"
    merge_queue: str,
    // Enqueue: "Queued" | "Rejected" | "Unconfirmed"
    enqueue: str,
    // AutoMerge: "Rejected" | "Accepted"。auto_* は "Accepted" のときだけ使う。
    auto_merge: str,
    auto_merged: bool,
    auto_in_queue: bool,
    auto_enabled: bool,
    // PlainMerge: "Rejected" | "Unconfirmed" | "Merged" | "Queued"
    plain_merge: str,
  }

  // decide を最後まで進めた道筋。head は、マージかキューへの投入を求めたときに固定した HEAD で、求めなければ ""。
  type Path = { needs: List[str], head: str, reason: str }

  pure val MAX_REVIEW_THREADS = 100

  pure def finish(needs: List[str], reason: str): Path = { needs: needs, head: "", reason: reason }

  // Quint の文字列はつなげられないので、理由の綴りを並べて書く。
  pure def checkReason(state: str, check: str): str =
    if (check == "CiGate") {
      if (state == "NotFinished") "CheckNotFinished(CiGate)" else "CheckFailed(CiGate)"
    } else {
      if (state == "NotFinished") "CheckNotFinished(UnresolvedComments)" else "CheckFailed(UnresolvedComments)"
    }

  pure def activityReason(source: str): str =
    if (source == "IssueComments") "ActivityUnreadable(IssueComments)"
    else if (source == "ReviewComments") "ActivityUnreadable(ReviewComments)"
    else "ActivityUnreadable(Reviews)"

  // decide の判断の順番。最初に通らなかったところで終わる。
  pure def decision(a: Answers): Path = {
    val n1 = ["PullRequest"]
    if (a.pull_request == "Unreadable") finish(n1, "PullRequestUnreadable")
    else if (a.pull_request == "NotOpen") finish(n1, "PullRequestNotOpen")
    else {
      val n2 = if (a.number_given) n1 else n1.append("LocalHead")
      if (not(a.number_given) and a.local_head != a.pr_head) finish(n2, "HeadMismatch")
      else {
        val n3 = n2.append("RequiredChecks")
        if (a.ci_gate != "Passed") finish(n3, checkReason(a.ci_gate, "CiGate"))
        else if (a.unresolved_comments != "Passed") finish(n3, checkReason(a.unresolved_comments, "UnresolvedComments"))
        else {
          val n4 = n3.append("ReviewThreads")
          if (a.threads_total > MAX_REVIEW_THREADS) finish(n4, "TooManyReviewThreads")
          else if (a.threads_unresolved > 0) finish(n4, "UnresolvedReviewThreads")
          else {
            val n5 = n4.append("Reevaluation")
            if (a.reevaluation == "DispatchFailed") finish(n5, "ReevaluationNotDispatched")
            else if (a.reevaluation == "RunUnidentified") finish(n5, "ReevaluationRunUnidentified")
            else if (a.reevaluation == "RunUnreadable") finish(n5, "ReevaluationRunUnreadable")
            else if (a.reevaluation == "TimedOut") finish(n5, "ReevaluationTimedOut")
            else if (a.conclusion == "Failure") finish(n5, "ReevaluationFailed")
            else if (a.conclusion == "Other") finish(n5, "ReevaluationNotSuccessful")
            else if (not(a.created_at_readable)) finish(n5, "ReevaluationCreatedAtUnreadable")
            else {
              val n6 = n5.append("ActivityAfterReevaluation")
              if (a.activity != "Count") finish(n6, activityReason(a.activity))
              else if (a.activity_count > 0) finish(n6, "ActivityAfterReevaluation")
              else if (a.dry_run) finish(n6, "DryRunPassed")
              else {
                val n7 = n6.append("MergeQueue")
                if (a.merge_queue == "Unreadable") finish(n7, "MergeQueueUnreadable")
                else if (a.merge_queue == "Queued") finish(n7, "AlreadyInMergeQueue")
                else if (a.merge_queue == "Required") {
                  val n8 = n7.append("Enqueue")
                  val reason =
                    if (a.enqueue == "Queued") "AddedToMergeQueue"
                    else if (a.enqueue == "Rejected") "EnqueueRejected"
                    else "EnqueueUnconfirmed"
                  { needs: n8, head: a.pr_head, reason: reason }
                } else {
                  val n8 = n7.append("AutoMerge")
                  if (a.auto_merge == "Accepted") {
                    val reason =
                      if (a.auto_merged) "MergedByAutoMerge"
                      else if (a.auto_in_queue) "AddedToMergeQueue"
                      else if (a.auto_enabled) "AutoMergeEnabled"
                      else "AutoMergeUnconfirmed"
                    { needs: n8, head: a.pr_head, reason: reason }
                  } else {
                    val n9 = n8.append("PlainMerge")
                    val reason =
                      if (a.plain_merge == "Rejected") "MergeRejected"
                      else if (a.plain_merge == "Unconfirmed") "MergeUnconfirmed"
                      else if (a.plain_merge == "Queued") "AddedToMergeQueue"
                      else "Merged"
                    { needs: n9, head: a.pr_head, reason: reason }
                  }
                }
              }
            }
          }
        }
      }
    }
  }

  // 理由ごとの結果の語。merge-pr.sh の冒頭の約束の表。
  pure def outcomeOf(reason: str): str =
    if (Set("DryRunPassed", "MergedByAutoMerge", "Merged").contains(reason)) "SUCCESS"
    else if (Set("AddedToMergeQueue", "AlreadyInMergeQueue", "AutoMergeEnabled").contains(reason)) "PARTIAL_SUCCESS"
    else if (Set(
      "CheckNotFinished(CiGate)", "CheckNotFinished(UnresolvedComments)", "ReevaluationTimedOut",
      "ReevaluationNotSuccessful", "ActivityAfterReevaluation",
    ).contains(reason)) "RETRY"
    else "FAIL"

  // マージの前に通るべき条件。decision と同じ式で書かない。変異が decision に当たったときに、ここが巻き込まれない
  // ようにするため。
  pure def passesBeforeMerge(a: Answers): bool = and {
    a.pull_request == "Open",
    a.number_given or a.local_head == a.pr_head,
    a.ci_gate == "Passed",
    a.unresolved_comments == "Passed",
    a.threads_total <= MAX_REVIEW_THREADS,
    a.threads_unresolved == 0,
    a.reevaluation == "Completed",
    a.conclusion == "Success",
    a.created_at_readable,
    a.activity == "Count",
    a.activity_count == 0,
  }

  // 求めた観測と、その答えから、マージを確かめたか。--auto でマージされたか、--auto を拒まれた後の通常のマージで
  // マージされた。
  pure def mergeConfirmed(a: Answers, needs: List[str]): bool = or {
    needs.indices().exists(i => needs[i] == "AutoMerge") and a.auto_merge == "Accepted" and a.auto_merged,
    needs.indices().exists(i => needs[i] == "PlainMerge") and a.plain_merge == "Merged",
  }

  // マージの前の条件を通り、--dry-run でなく、マージの最後の観測の答えが PR はマージキューにあると言っている（マージは
  // まだ終わっていない）。すでにキューにあったか、キューに入れたことを確かめたか、--auto がマージせずにキューに
  // 入れたか、--auto を拒まれた後の通常のマージがキューに入れた。decision の道筋を使わずに答えだけから決める。
  pure def queuedAfterEveryCheck(a: Answers): bool = and {
    passesBeforeMerge(a),
    not(a.dry_run),
    or {
      a.merge_queue == "Queued",
      a.merge_queue == "Required" and a.enqueue == "Queued",
      a.merge_queue == "NotRequired" and a.auto_merge == "Accepted" and not(a.auto_merged) and a.auto_in_queue,
      a.merge_queue == "NotRequired" and a.auto_merge == "Rejected" and a.plain_merge == "Queued",
    },
  }

  pure def asked(needs: List[str], need: str): bool = needs.indices().exists(i => needs[i] == need)

  // 再評価の実行を1回読んだ結果。RunRead: "NotFound"（HTTP 404）| "Unreadable"（ほかの失敗）| "InProgress" | "Completed"。
  // RunWait::after。完了していれば待つのをやめ、404 以外で読めなければすぐ RunUnreadable にする。404 と、終わって
  // いない実行は、期限の前だけ読み直す。期限で、404 なら RunUnreadable、終わっていなければ TimedOut。
  pure def afterRead(read: str, elapsed: int, timeout: int): str =
    if (read == "Completed") "Completed"
    else if (read == "Unreadable") "RunUnreadable"
    else if (elapsed < timeout) "ReadAgain"
    else if (read == "NotFound") "RunUnreadable"
    else "TimedOut"

  // 呼び出し側の待ちのループ。k 回目（0 から）の読み取りは、dispatch から k * poll 秒の後に行う。
  // 読み取りの答えの列が尽きる前に止まることは、不変条件 waitStops が確かめる。
  pure def waitLoop(reads: List[str], poll: int, timeout: int): (str, int, int) =
    // Apalache は範囲の上限に定数を求めるので、答えの列の長さ（READS_LENGTH）で回す。
    range(0, READS_LENGTH).foldl(("ReadAgain", 0, 0), (acc, k) =>
      if (acc._1 != "ReadAgain") acc
      else (afterRead(reads[k], k * poll, timeout), k + 1, k * poll))

  pure val PULL_REQUESTS = Set("Unreadable", "NotOpen", "Open")
  pure val HEADS = Set("a", "b")
  pure val CHECK_STATES = Set("NotFinished", "Failed", "Passed")
  pure val THREAD_TOTALS = Set(0, 3, 100, 101)
  pure val THREAD_UNRESOLVED = Set(0, 1, 2)
  pure val REEVALUATIONS = Set("DispatchFailed", "RunUnidentified", "RunUnreadable", "TimedOut", "Completed")
  pure val CONCLUSIONS = Set("Success", "Failure", "Other")
  pure val ACTIVITIES = Set("IssueComments", "ReviewComments", "Reviews", "Count")
  pure val ACTIVITY_COUNTS = Set(0, 1)
  pure val MERGE_QUEUES = Set("Unreadable", "NotRequired", "Required", "Queued")
  pure val ENQUEUES = Set("Queued", "Rejected", "Unconfirmed")
  pure val AUTO_MERGES = Set("Rejected", "Accepted")
  pure val PLAIN_MERGES = Set("Rejected", "Unconfirmed", "Merged", "Queued")
  pure val RUN_READS = Set("NotFound", "Unreadable", "InProgress", "Completed")
  pure val POLLS = Set(1, 2)
  pure val TIMEOUTS = Set(0, 1, 3)
  // 読み取りの答えの列の長さ。期限 3 秒、間隔 1 秒で、読み取りは最大 4 回（期限の 3 秒の読み取りで止まる）。
  pure val READS_LENGTH = 5

  pure val NEEDS = Set(
    "PullRequest", "LocalHead", "RequiredChecks", "ReviewThreads", "Reevaluation", "ActivityAfterReevaluation",
    "MergeQueue", "Enqueue", "AutoMerge", "PlainMerge",
  )

  // 直前に進めたマージの判断の答えと道筋。outcome は、まだ進めていなければ ""。
  var answers: Answers
  var needs: List[str]
  var pinned_head: str
  var reason: str
  var outcome: str
  // 直前に進めた再評価の待ち。wait_result は、まだ進めていなければ ""。
  var wait_reads: List[str]
  var wait_poll: int
  var wait_timeout: int
  var wait_result: str
  var wait_count: int
  var wait_last_elapsed: int

  pure val INITIAL_ANSWERS: Answers = {
    dry_run: false, number_given: true, pull_request: "Unreadable", pr_head: "a", local_head: "a",
    ci_gate: "NotFinished", unresolved_comments: "NotFinished", threads_total: 0, threads_unresolved: 0,
    reevaluation: "DispatchFailed", conclusion: "Success", created_at_readable: true, activity: "Count",
    activity_count: 0, merge_queue: "NotRequired", enqueue: "Queued", auto_merge: "Rejected", auto_merged: false,
    auto_in_queue: false, auto_enabled: false, plain_merge: "Merged",
  }

  action init = all {
    answers' = INITIAL_ANSWERS,
    needs' = [],
    pinned_head' = "",
    reason' = "",
    outcome' = "",
    wait_reads' = [],
    wait_poll' = 1,
    wait_timeout' = 0,
    wait_result' = "",
    wait_count' = 0,
    wait_last_elapsed' = 0,
  }

  // passing が true なら、マージの前の答えをすべて通るものから選ぶ。すべての答えを独立に選ぶと、マージの前の検査を
  // すべて通る組はほとんど選ばれず、MBT がキューとマージの経路に届かないため。
  action runMerge = {
    nondet passing = Set(true, false).oneOf()
    nondet dry_run = Set(true, false).oneOf()
    nondet number_given = Set(true, false).oneOf()
    nondet pull_request = (if (passing) Set("Open") else PULL_REQUESTS).oneOf()
    nondet pr_head = HEADS.oneOf()
    nondet local_head = (if (passing) Set(pr_head) else HEADS).oneOf()
    nondet ci_gate = (if (passing) Set("Passed") else CHECK_STATES).oneOf()
    nondet unresolved_comments = (if (passing) Set("Passed") else CHECK_STATES).oneOf()
    nondet threads_total = (if (passing) THREAD_TOTALS.filter(t => t <= MAX_REVIEW_THREADS) else THREAD_TOTALS).oneOf()
    nondet threads_unresolved = (if (passing) Set(0) else THREAD_UNRESOLVED).oneOf()
    nondet reevaluation = (if (passing) Set("Completed") else REEVALUATIONS).oneOf()
    nondet conclusion = (if (passing) Set("Success") else CONCLUSIONS).oneOf()
    nondet created_at_readable = (if (passing) Set(true) else Set(true, false)).oneOf()
    nondet activity = (if (passing) Set("Count") else ACTIVITIES).oneOf()
    nondet activity_count = (if (passing) Set(0) else ACTIVITY_COUNTS).oneOf()
    nondet merge_queue = MERGE_QUEUES.oneOf()
    nondet enqueue = ENQUEUES.oneOf()
    nondet auto_merge = AUTO_MERGES.oneOf()
    nondet auto_merged = Set(true, false).oneOf()
    nondet auto_in_queue = Set(true, false).oneOf()
    nondet auto_enabled = Set(true, false).oneOf()
    nondet plain_merge = PLAIN_MERGES.oneOf()
    val a: Answers = {
      dry_run: dry_run, number_given: number_given, pull_request: pull_request, pr_head: pr_head,
      local_head: local_head, ci_gate: ci_gate, unresolved_comments: unresolved_comments,
      threads_total: threads_total, threads_unresolved: threads_unresolved, reevaluation: reevaluation,
      conclusion: conclusion, created_at_readable: created_at_readable, activity: activity,
      activity_count: activity_count, merge_queue: merge_queue, enqueue: enqueue, auto_merge: auto_merge,
      auto_merged: auto_merged, auto_in_queue: auto_in_queue, auto_enabled: auto_enabled, plain_merge: plain_merge,
    }
    val path = decision(a)
    all {
      answers' = a,
      needs' = path.needs,
      pinned_head' = path.head,
      reason' = path.reason,
      outcome' = outcomeOf(path.reason),
      wait_reads' = wait_reads,
      wait_poll' = wait_poll,
      wait_timeout' = wait_timeout,
      wait_result' = wait_result,
      wait_count' = wait_count,
      wait_last_elapsed' = wait_last_elapsed,
    }
  }

  action waitRun = {
    nondet r0 = RUN_READS.oneOf()
    nondet r1 = RUN_READS.oneOf()
    nondet r2 = RUN_READS.oneOf()
    nondet r3 = RUN_READS.oneOf()
    nondet r4 = RUN_READS.oneOf()
    nondet poll = POLLS.oneOf()
    nondet timeout = TIMEOUTS.oneOf()
    val reads = [r0, r1, r2, r3, r4]
    val result = waitLoop(reads, poll, timeout)
    all {
      wait_reads' = reads,
      wait_poll' = poll,
      wait_timeout' = timeout,
      wait_result' = result._1,
      wait_count' = result._2,
      wait_last_elapsed' = result._3,
      answers' = answers,
      needs' = needs,
      pinned_head' = pinned_head,
      reason' = reason,
      outcome' = outcome,
    }
  }

  action step = any { runMerge, waitRun }

  // SUCCESS か PARTIAL_SUCCESS を返すのは、マージの前の条件がすべて通ったときだけ。
  val successNeedsEveryCheck =
    (outcome == "SUCCESS" or outcome == "PARTIAL_SUCCESS") implies passesBeforeMerge(answers)

  // SUCCESS は、--dry-run か、マージを確かめたときだけ。
  val successNeedsMergeOrDryRun =
    outcome == "SUCCESS" implies (answers.dry_run or mergeConfirmed(answers, needs))

  // 未解決のスレッドが1件でもあれば、マージもキューへの投入も求めず、SUCCESS も PARTIAL_SUCCESS も返さない。
  val unresolvedThreadNeverMerges =
    (outcome != "" and answers.threads_unresolved > 0) implies and {
      not(asked(needs, "Enqueue") or asked(needs, "AutoMerge") or asked(needs, "PlainMerge")),
      not(outcome == "SUCCESS" or outcome == "PARTIAL_SUCCESS"),
    }

  // マージかキューへの投入を求めたなら、固定する HEAD は読んだ PR の HEAD と等しい。
  val pinnedHeadIsReadHead =
    (asked(needs, "Enqueue") or asked(needs, "AutoMerge") or asked(needs, "PlainMerge")) implies
      (answers.pull_request == "Open" and pinned_head == answers.pr_head)

  // マージの前の条件を通り、マージの最後の観測が PR はマージキューにあると言うなら、PARTIAL_SUCCESS を返す（#65）。
  val queuedIsPartialSuccess =
    (outcome != "" and queuedAfterEveryCheck(answers)) implies outcome == "PARTIAL_SUCCESS"

  // base にマージキューが無いと読めたときだけ、gh pr merge を使う。キューのある base では gh pr merge は自動マージを
  // 頼み、GitHub が PR をマージできないと見ると、自動マージが付いたままキューに入らずに残るため（#65）。
  val mergeQueueNeverAutoMerges =
    (asked(needs, "AutoMerge") or asked(needs, "PlainMerge")) implies answers.merge_queue == "NotRequired"

  // 求めるのは、まだ観測していないものだけで、観測の種類の数（10）を超えない。呼び出し側のループは止まる。
  val observationLoopStops = and {
    needs.length() <= NEEDS.size(),
    needs.indices().forall(i => needs.indices().forall(j => i != j implies needs[i] != needs[j])),
  }

  // 再評価の待ちは、期限と間隔で決まる回数（timeout / poll + 2）以内の読み取りで止まる（#61）。0 から数えて
  // timeout / poll + 1 番目の読み取りは、期限より後に行うので、何を読んでも読み直さない。
  val waitStops =
    wait_result != "" implies and {
      wait_result != "ReadAgain",
      wait_count <= wait_timeout / wait_poll + 2,
    }

  // RunUnreadable（FAIL）にするのは、404 以外の失敗で読めなかったときか、期限の時点でまだ 404 だったときだけ。
  val unreadableOnlyAtDeadline =
    wait_result == "RunUnreadable" implies or {
      wait_reads[wait_count - 1] == "Unreadable",
      wait_reads[wait_count - 1] == "NotFound" and wait_last_elapsed >= wait_timeout,
    }

  // 読み直したのは、404 か、終わっていない実行を読んだときだけ。404 以外の失敗では待たない。
  val readAgainOnlyForNotFoundOrInProgress =
    wait_result != "" implies
      wait_reads.indices().forall(i => i < wait_count - 1 implies
        (wait_reads[i] == "NotFound" or wait_reads[i] == "InProgress"))

  val completedIsUsed =
    (wait_result != "" and wait_reads[wait_count - 1] == "Completed") implies wait_result == "Completed"

  val mergePrInvariant = and {
    successNeedsEveryCheck,
    successNeedsMergeOrDryRun,
    unresolvedThreadNeverMerges,
    pinnedHeadIsReadHead,
    queuedIsPartialSuccess,
    mergeQueueNeverAutoMerges,
    observationLoopStops,
    waitStops,
    unreadableOnlyAtDeadline,
    readAgainOnlyForNotFoundOrInProgress,
    completedIsUsed,
  }
}
