# TAKT の workflow と Attractor の対応

fraktory の開発は TAKT で回す。最終的には fraktory 自身で fraktory を開発する（セルフホスト）ので、TAKT の資産は Attractor の DOT パイプラインへ移しやすい形にしてある。決定事項は #19 にある。

`takt` は `mise.toml` の `[env]` で PATH の先頭に置いた共有配備のフォーク版（`/Users/j5ik2o/local/takt-custom/bin`）を使う。上流の npm 版はゴールへのタスク投入などフォークの機能を持たないので、`mise exec -- takt` か mise を有効にしたシェルで呼ぶ。

## 置き場所

| もの | 置き場所 | 正本か |
|------|----------|--------|
| 工程のプロンプト（instruction、knowledge、policy） | `prompts/instructions/`、`prompts/knowledge/`、`prompts/policies/` | 正本。frontmatter も TAKT の指示行も持たない Markdown |
| 全工程に全文で載せる短い規約 | `prompts/rules/` | 正本 |
| TAKT が名前で引く facet | `.takt/facets/{instructions,knowledge,policies}/` | 生成物 |
| TAKT の全工程ルール | `.takt/workflows/rules/` | 生成物 |
| workflow | `.takt/workflows/fraktory-domain-vo.yaml`、`.takt/workflows/fraktory-merge.yaml` | 正本 |
| 同じ流れの DOT | `docs/takt/fraktory-domain-vo.dot` | 生成物 |
| persona | builtin の facet を名前で使う | TAKT に残す |
| 検査ゲートとマージ | `scripts/takt/gate.sh`、`scripts/takt/merge-pr.sh` | 正本 |

生成物は `mise run takt-generate`（`node scripts/takt-generate.mjs`）で作り直してコミットする。CI は `--check` で正本と食い違えば落とす。生成物を手で直さない。

### prompts/ を名前で引ける facet に写す理由

TAKT 0.77.0 で試した結果（#19）、fraktory 自身の工程からは `prompts/*.md` をパスで読めた。しかし builtin の `development-core` に `workflow_call` の引数で渡す facet は、パスでは渡せない。引数のパスは呼ばれる側（builtin の workflows ディレクトリ）を基準に解決されて失敗する。シンボリックリンクは拒否され、`{{include:}}` は `.takt/facets/partials/` の中しか読めない。そこで `prompts/` を正本にして、名前で引ける写しを生成する。

builtin を継承する facet（policy の `coding` と `testing`、knowledge の `architecture`、instruction の `fraktory-plan` と `fraktory-tests-present`）は、生成時に本文の後ろへ `{extends: <親>}` の1行を足す。継承する親は `scripts/takt-generate.mjs` の `BUILTIN_PARENTS` に書く。本文を親より先に置くのは、TAKT がプロンプトに policy と knowledge の先頭 2,000 字しか載せないからである（全文は run の snapshot に書かれ、工程はそれを読む）。`{extends:}` の親は project、global（`~/.takt/facets/`）、builtin の順で探されるので、global に同じ名前の facet を置くと builtin の代わりにそれが使われる。

必ず守らせる短い規約（no_std、parse と new の形、serde なし）は `prompts/rules/fraktory-domain-rules.md` に置く。TAKT の全工程ルール（`all_steps.rules`）は、`workflow_call` で呼んだ `development-core` の工程にも全文で載る。

## Outcome

工程の結果は Attractor の Outcome（SUCCESS、PARTIAL_SUCCESS、RETRY、FAIL、SKIPPED）にそろえ、分岐もそれで決める。

| TAKT の工程 | 結果の返し方 | TAKT の条件 | DOT の辺の条件 |
|-------------|--------------|-------------|----------------|
| agent（codergen） | 応答の1行目に Outcome を書き、TAKT の判定でその条件を選ぶ | `SUCCESS（…）` のように Outcome で始まる条件 | `outcome=success` など（小文字） |
| system（tool） | `scripts/takt/gate.sh` が標準出力に Outcome の1語だけを改行なしで書く | `when(context.<工程>.result.stdout == "SUCCESS")` | `context.tool.output=SUCCESS` |
| system で判定できなかった | スクリプトが 0 以外で終わる | `when(true)` → ABORT | `outcome=fail` → exit |
| workflow_call | 呼ばれた workflow が COMPLETE か ABORT を返す | `COMPLETE`、`ABORT` | `outcome=success`、`outcome=fail` |

TAKT の ABORT と COMPLETE は、DOT ではどちらも `exit` への辺になる。どの工程にも `goal_gate=true` を付けてあるので、FAIL のまま `exit` に着いたときはパイプラインが失敗で終わる。

## 工程と Node の対応（fraktory-domain-vo）

| 工程 | TAKT の種類 | Attractor の Node | 結果と行き先 |
|------|-------------|-------------------|--------------|
| `design` | agent（planner、編集あり） | codergen（`box`） | SUCCESS → `design_review`、FAIL → 終了 |
| `design_review` | agent（architecture-reviewer、読み取りのみ） | codergen（`box`） | SUCCESS → `write_tests`、RETRY → `design`、FAIL → 終了 |
| `write_tests` | agent（coder、編集あり） | codergen（`box`） | SUCCESS → `verify_red`、RETRY → `design`、FAIL → 終了 |
| `verify_red` | system（`gate.sh red`） | tool（`parallelogram`） | SUCCESS（テストが失敗した）→ `develop`、RETRY（最初から通った）→ `write_tests` |
| `develop` | workflow_call（builtin の `development-core`） | codergen（`box`） | COMPLETE → `gate_rust`、ABORT → 終了 |
| `gate_rust` | system（`gate.sh rust`） | tool | SUCCESS → `gate_quint`、FAIL → `fix` |
| `gate_quint` | system（`gate.sh quint`） | tool | SUCCESS、SKIPPED → `gate_qnt_mutants`、FAIL → `fix` |
| `gate_qnt_mutants` | system（`gate.sh qnt-mutants`） | tool | SUCCESS、SKIPPED → `gate_lean`、FAIL → `fix` |
| `gate_lean` | system（`gate.sh lean`） | tool | SUCCESS、SKIPPED → `gate_mutants`、FAIL → `fix` |
| `gate_mutants` | system（`gate.sh mutants`） | tool | SUCCESS、PARTIAL_SUCCESS、SKIPPED → 完了、FAIL → `fix` |
| `fix` | agent（coder、編集あり） | codergen（`box`） | SUCCESS → `gate_rust`、FAIL → 終了 |

DOT の codergen Node には、Attractor の `prompt` に工程の説明を入れ、独自の属性 `prompt_file`、`policy`、`knowledge`、`persona` に `prompts/` のパスを入れる。builtin の facet は `takt-builtin:<名前>` と書く。Attractor へ移すときは、これらのファイルの本文を `prompt` に展開する。

### develop を1つの codergen Node として扱う

`develop` は builtin の `development-core` を `workflow_call` で呼ぶ。中では計画、テストの追加、実装、専門レビュー、裁定済み指摘の修正、要件の確認が順に動く。DOT ではこれを1つの codergen Node として扱い、中の工程は coding agent の内部とみなす。そのぶん、DOT の粒度は `develop` のところだけ粗い。

`development-implement` と `peer-review` を個別に呼んで Node を細かく対応させる案は採らなかった。決定事項（#19）は「builtin の `default` か `development-core` を `workflow_call` で呼び出す」で、builtin の計画・実装・レビューの流れと、その改良をそのまま受け取ることを優先した。個別に呼ぶと、`development-core` がつないでいる再計画（`replan`）と裁定の流れを、fraktory の側で写して保つことになる。

`development-core` への引数は builtin の `default` と同じにし、次だけを替えている。

| 引数 | 値 | 理由 |
|------|----|------|
| `plan_instruction` | `fraktory-plan` | 設計ファイルを正として計画させる |
| `testing_instruction` | `fraktory-tests-present` | テストは書き済みで RED を確かめてある。消さず、足りない分だけ足させる |
| `*_knowledge` | `attractor-vo-design`、`proptest`、`quint-mbt`、`aeneas-lean` を足す | 値オブジェクトの決定事項と検証の分担を渡す |

policy の `coding`、`testing` と knowledge の `architecture` は、`.takt/facets/` に同じ名前の facet があるので、`development-core` の既定の引数のままでも fraktory の版が使われる。

### 使わない Node の種類

| Node | 使わない理由 |
|------|--------------|
| wait.human（`hexagon`） | TAKT のタスクは人の応答を待たずに流す（TAKT の `requires_user_input` は対話モードだけで効く）。人の判断が要るときは FAIL で止め、理由を応答に書く |
| conditional（`diamond`） | TAKT は分岐を各工程の `rules` に持つ。DOT でも、各 Node から出る辺の条件で分岐し、分岐だけの Node を置かない |

### DOT に表さないもの

- `loop_monitors`: `design` と `design_review`、`write_tests` と `verify_red`、`fix` と検査ゲートの往復が上限に達したら、supervisor が前進しているかを判定し、前進していなければ止める。TAKT の実行時の見張りで、Node ではない。
- `all_steps.rules`: 全工程に載せる規約。Attractor ではグラフ全体の属性かスタイルシートで表す。

## 検査ゲート

`scripts/takt/gate.sh <ゲート>` は `cargo xtask gate <ゲート>` を動かすだけの入口で、判断は `crates/fraktory-tool-decision` の `gate` に、検査を走らせる部分は xtask にある（[tooling.md](../tooling.md)）。引数、標準出力の1語、`.takt/gate-logs/<ゲート>.log`、終了コードの約束は入口が保つ。

`scripts/takt/gate.sh <ゲート>` は、base からの差分で対象を決める。コミットしていない変更と未追跡のファイルも差分に含める（TAKT は workflow の完了までコミットしない）。

TAKT はタスクを `origin` を外した複製で動かし、基点のブランチを、複製元から fetch したときは `refs/takt/base/<基点>` に、しなかったときは `clone --branch` で写した `refs/heads/<基点>` に置く。ゴールのタスクの基点はゴールのブランチ（`takt/<日時>-goal-<ゴールの ID の先頭8桁>`）で、その複製に `main` は無い。基点の名前は固定コマンドに渡らないので、`gate.sh` は `refs/takt/base/*`、`origin/main`、`main`、`takt/*-goal-<ゴールの ID の先頭8桁>` の順に ref を探し、最初に見つかったものと HEAD の merge-base を base にする。同じ順位に候補が複数あれば、推測せずに止まる。複製の形ごとの選び方は `mise run test-takt-gate-base` で確かめられる（CI でも動く）。

| ゲート | 動かすもの | SKIPPED になるとき |
|--------|------------|--------------------|
| `red` | `cargo test --workspace --no-fail-fast`。失敗の場所が変更したファイルを指すとき（error の見出しに続く `--> <変更した .rs>:`、`panicked at <変更した .rs>:`、変更した `.qnt` の名前。warning の `-->` は数えない）だけ SUCCESS。通ったとき、変更と関係のない理由で落ちたときは RETRY | なし（`.rs` と `.qnt` の変更がなければ RETRY） |
| `rust` | `cargo fmt --check`、`cargo clippy -D warnings`、`cargo test --workspace` | なし |
| `quint` | `mise run verify-model`、`mise run test-model` | `.rs` と `.qnt` の変更がない |
| `qnt-mutants` | `mise run mutate-model` | `.qnt` の変更がない。変更があるのにタスクがなければ FAIL |
| `lean` | `mise run verify-lean` | Lean の検証対象（`scripts/verify-lean.sh` の `crate_dir`）と `verification/lean/` の変更がない |
| `mutants` | `mise run mutants-diff --in-diff <差分>`。missed は FAIL、時間切れだけなら PARTIAL_SUCCESS | `crates/*/src/` の変更がない |

`.qnt` の変異検査の本体（`mutate-model`）は #18 の PR1 で作る。判定は「失敗すれば拒否」ではなく、最初に食い違った action と項目を名指して照合する（knowledge `quint-mbt`）。

ログは `.takt/gate-logs/<ゲート>.log` に書き、FAIL のときは `.takt/gate-logs/last-failure.txt` に、ゲートの名前、ログのパス、理由を書く。`fix` 工程はこれを読む。TAKT は固定コマンドに `HOME` を渡さないので、スクリプトが利用者のホームを補う。標準出力と標準エラーの合計が 64KiB を超えると TAKT が工程ごと失敗させるので、標準エラーにはログの末尾だけを出す。

## 工程の権限

TAKT の claude-sdk の工程の既定の権限は `edit`（SDK の `acceptEdits`）で、Bash は承認が要る。TAKT は非対話なので、承認の要るコマンドは拒否される。workflow の工程には権限を書けないので、`.takt/config.yaml` の `provider_profiles.claude-sdk.step_permission_overrides` で、cargo、rustfmt、mise、gh を実行する工程だけを `full` にしている。

| 工程 | workflow |
|------|----------|
| `design` | `fraktory-domain-vo` |
| `write_tests` | `fraktory-domain-vo` と builtin の `development-core` |
| `fix` | `fraktory-domain-vo` と builtin の `development-remediation-dynamic` |
| `implement`、`reimplement` | builtin の `development-implement-dynamic` |
| `fix-retry` | builtin の `development-remediation-dynamic` |

上書きのキーは工程名だけで、`workflow_call` で呼んだ workflow の工程にも同じ名前で当たる。そのため `write_tests` と `fix` は2か所に効く。設計レビュー、計画、専門レビュー、修正の確認、最終ゲートは読むだけなので `edit` のままにする。builtin の計画やレビューの工程は `capabilities: readonly` で、許可済みのツール（SDK の `allowedTools`）に Bash を持つので、`full` にしなくてもコマンドを実行できる。`full` にすると、`edit: false` の工程でもファイルの書き込みを止めるものがなくなる。

`full` の工程が外へ出ないよう、全工程ルール（`prompts/rules/fraktory-domain-rules.md`）に、作業をクローンの中に限ること、`gh` はそのタスクの issue と PR を読むことにだけ使うことを書いている。全工程ルールは `workflow_call` で呼んだ workflow の工程にも載る。

解決された権限は、読み取りだけの `takt workflow inspect fraktory-domain-vo` の `permissionMode` で確かめられる。

## マージ（fraktory-merge）

`.takt/config.yaml` の `merge.workflow` で、マージに `fraktory-merge` を使う。builtin の `merge-review-fix-simple` を写し、`merge` 工程を `scripts/takt/merge-pr.sh` に替えてある（差分はファイルの冒頭に書いてある）。TAKT はマージ工程を作業用の複製で動かすので、`repository_identity: true` を宣言し、`gh` に対象のリポジトリを `GH_REPO` で渡している。`merge-pr.sh` は、`GH_REPO` があればそこから問い合わせるリポジトリを決め、無ければ作業ツリーの remote から決める（[tooling.md](../tooling.md) の「リポジトリの決め方」）。

複製の remote は、TAKT の作り方で違う。fraktory で使う TAKT（`mise.toml` で固定したフォーク版 0.78.0）の実装と手元の複製で、次のことを確かめた（#51）。

- 実装のタスクの複製は、`git clone` の後に `origin` を外し、remote が1つも無い。手元にある fraktory のタスクの複製7つも、すべて remote が無かった。
- PR のマージの複製（`takt merge` と、マネージャーのマージのゴール）は、`origin` を外した後に、PR の head のリポジトリを `origin`、base のリポジトリを `base` として足し直してから workflow を動かす（`features/merge/pr-merge-clone-preparation.js`）。手元にある別のリポジトリのマージの複製にも `origin` と `base` があった。fork の PR では `origin` が fork を指すので、remote から決めると base と違うリポジトリに問い合わせてしまう。
- `GH_REPO` は、プロジェクトの `origin` のホストを付けた `HOST/OWNER/REPO` の形になる。fraktory の `origin` は SSH の別名（`ssh://git@j5ik2o.github.com/…`）なので、`j5ik2o.github.com/ideo-plus/fraktory` が渡る。

`merge-pr.sh` の使い方は `scripts/takt/merge-pr.sh [--dry-run] [<PR 番号>]` である。`fraktory-merge` の `merge` 工程は引数なしで呼ぶ。手でマージするときは PR 番号を渡す。ただし、`merge-pr.sh` は下の 4 で `isInMergeQueue` の確認より前に `review-thread-resolution.yml` を手動起動するため、マージキュー外の PR に限って使う。実行前に `isInMergeQueue` が `false` であることを確かめる（詳しくは [merge-queue.md](../github/merge-queue.md)）。

`main` ブランチは GitHub のルールセット（ID `28901583`、定義は [main-ruleset.json](../github/main-ruleset.json)）とマージキュー（squash）で保護されており、リポジトリの `allow_auto_merge` も有効にしている。マージキューの運用規律、キュー内操作の禁止事項、キュー内 PR の修正手順、並行 PR の事前競合確認は [merge-queue.md](../github/merge-queue.md) にまとめてある。ルールセットは `Fraktory CI Gate`、`Check unresolved comments`、および未解決のレビュースレッドの解消を必須としている。`Main PR CI` はボットによる本文編集で必須チェックが上書きされる問題（`ideo-plus/fraktor-rs` #694・#785）を防ぐため `pull_request` の `edited` を購読していない。base を `main` に付け替えた PR で `Fraktory CI Gate` がまだ無いときは、新しく push するか PR を閉じて開き直すと起動する。

`merge-pr.sh` は xtask の `merge-pr` を動かすだけの入口である。判断は `crates/fraktory-tool-decision` の `merge_pr::decide` が行い、xtask は判断が求めるものを GitHub と git から読んで渡し、マージを動かす。判断の性質は Lean で証明している。組み方は [tooling.md](../tooling.md) にある。判断は次の順に進む。

1. PR を読み、OPEN であることを確かめる。PR 番号を渡さなければ、今のブランチの PR を探し、PR の HEAD が手元の HEAD と一致することも確かめる。PR 番号を渡せば、ブランチ名や手元の HEAD は見ず、読んだ PR の HEAD を 5 と 6 のキューへの投入（`expectedHeadOid`）とマージ（`--match-head-commit`）に使う。PR を読めなければ FAIL。
2. 必須のチェック `Fraktory CI Gate` と `Check unresolved comments` を、この順に確かめる。終わっていないか、まだ無ければ RETRY（`wait_ci` へ戻る）、通っていなければ FAIL。ほかのチェック（取り消された古い実行など）では止めない。`Check unresolved comments` は `review-thread-resolution.yml` が載せる commit status で、未返信のレビューコメントがあると failure になる。この workflow は PR を開いたとき、push したとき、再び開いたとき、base を main に付け替えたときにも走るので、新しい HEAD にも status が付く。マージキューに入ったとき（`merge_group`）にも走り、キューのコミット（`merge_group.head_sha`）へ `Check unresolved comments` の status を付ける。トップレベルのコメントでは走らないので、「対応済み：」の返信は `gh pr review <番号> --comment --body '対応済み：<返すコメントの URL（#issuecomment-…）> <直したこと>'` のようにレビューで書く。どのコメントへの返信かを、URL か、そのコメントの本文だけにある 20 文字以上の引用で示さないと、確認済みと数えない。確認済みと数えるのは PR の作者の返信だけである。インラインの指摘は、トップレベルの返信とは別にスレッドを解決する（未解決のスレッドは返信の有無に関係なく failure にする）。この手順は 4 の再評価の前に止まる。status が無ければ RETRY を返し続け、failure なら FAIL を返す。スレッドの解決では workflow が走らない。そのため、スレッドを解決したとき、トップレベルのコメントで返したとき、実行が取り消されるなどして status が付かないままのときは、PR がマージキュー外であることを確かめてから `gh workflow run review-thread-resolution.yml --ref main -f pr_number=<番号>` で status を付け直してから流し直す（キュー内 PR への手動実行は禁止。手順は [merge-queue.md](../github/merge-queue.md)）。手で付け直さなければ、毎日 18:17 UTC の schedule で付け直る。fork の PR と Dependabot が作った PR には、共有の workflow が status を書かないので、この手では付かない（fraktory では Dependabot も Renovate も動かしていない）。
3. 未解決のレビュースレッドが1件でもあれば FAIL。
4. マージの直前に再評価する。status は次に workflow が走るまで前の結果のまま残り、success の後に付いたコメントを見ていないことがあるためである。`gh workflow run review-thread-resolution.yml --ref main -f pr_number=<番号> -f wait_for_other_checks=false` で実行を起こし、終わるまで待つ（既定で 240 秒まで）。
   - 起こせない、または実行を特定できなければ FAIL。期限までに終わらないか、取り消されたら RETRY。
   - 起こした直後は、GitHub がまだ実行を返さず `gh run view` が 404 になることがある（#61）。404 なら、同じ期限の中で読み直す。404 以外の失敗（認証や権限の不足など）は待っても直らないので、すぐに FAIL を返し、gh の標準エラーを理由に書く。期限は dispatch の前から測る1つの期限で、404 の読み直しも終わるのを待つ間もこれで数え、読み直す前に待つのは期限までの残りまでにする。最後の `gh run view` にかかる時間だけは、期限の外にはみ出しうる。期限より前に完了を読めば、その結論で決める。期限の時点の読み取りがまだ 404 なら FAIL、読めて終わっていなければ RETRY。
   - 実行が failure（未返信のコメントがある）なら FAIL。
   - success でも、その実行が作られた時刻より後に付いた（または編集された）トップレベルのコメント、レビューコメント、レビューがあれば RETRY。次の回は新しい実行を起こし、その作成時刻はそのコメントより後になるので、workflow を起こさないコメント（`GITHUB_TOKEN` で投稿したものなど）があっても RETRY は終わる。
   - dispatch には、`gh` の認証に actions の書き込み権限が要る。
5. base にマージキューがあるか（GraphQL の `isMergeQueueEnabled`）と、PR がすでにキューにあるか（`isInMergeQueue`）を読む。読めなければ FAIL、すでにキューにあれば PARTIAL_SUCCESS。キューがあれば、GraphQL の `enqueuePullRequest` で、読んだ HEAD に固定して（`expectedHeadOid`）キューに入れる。応答のキューの項目か、その後の PR の状態（キューにあり、HEAD が読んだものと同じ）でキューに入ったことを確かめたら PARTIAL_SUCCESS、GitHub が拒めば、その理由を書いて FAIL を返す。キューのある base では `gh pr merge` を使わない（#65）。
6. キューが無ければ、`gh pr merge --auto --squash --match-head-commit <HEAD>` を試す。マージされたら SUCCESS、自動マージが設定されたかマージキューに入ったら PARTIAL_SUCCESS を返す。`--auto` が拒否されたら、`gh pr merge --squash --match-head-commit <HEAD>` に落とす。呼び出しが通り、その後の PR の状態が MERGED なら SUCCESS、キューにあれば PARTIAL_SUCCESS、どちらでもなければ FAIL。呼び出しが拒まれた後に MERGED と読めても、別の版をマージしたものかもしれないので SUCCESS にはしない。

PARTIAL_SUCCESS のときは、マージがまだ終わっていないことを `merge_pending` 工程が PR にコメントする。

キューのある base で `gh pr merge` を使わないのは、gh（2.106.0）がそういう base では `--auto` の有無に関係なく自動マージ（`enablePullRequestAutoMerge`）を頼むためである。GitHub は、PR がマージできると見ればキューに入れ、そうでなければ自動マージを付けて待つ。#55 では、`gh pr checks` で必須のチェックがどちらも success なのに、GitHub は「Required status check "Fraktory CI Gate" is expected」と見て、自動マージが付いたまま1時間キューに入らなかった。その HEAD には、本文の編集（`pull_request` の `edited`）で起きた `Main PR CI` の check suite が3つあり、どれも成功した suite より新しく、`Fraktory CI Gate` という名前のジョブを持っていなかった（名前は式のまま）。`ideo-plus/fraktor-rs` #785 と同じく、GitHub が新しい suite に必須のチェックが無いと見たと考えている（GitHub の内部の判定は確かめていない）。`edited` の購読は #62 で外したので、今の `main` から作った PR では起きない。`enqueuePullRequest` を直接呼ぶと、こうしたときにキューに入らないまま PARTIAL_SUCCESS で止まらず、GitHub の理由つきの FAIL になる。

`--dry-run` を付けると、4 の再評価までを行い、5 の前で止まって確認の結果だけを返す（キューの状態も読まない）。引数の誤りは Outcome を書かずに終了コード 2 で止まる。

`gh` をスタブに差し替えて Outcome とマージの引数を確かめるテストが `mise run test-takt-merge-pr`（`scripts/takt/test-merge-pr.sh`）にある。CI でも動く。このテストは入口から xtask までを通して動かすので、初回は xtask をビルドする。

xtask は TAKT の複製の中で初回にビルドされる。ビルドの分だけ `merge` 工程の期限（300 秒）を使う。測った所要時間は [tooling.md](../tooling.md) にある。

## 実行

TAKT のタスクは、リポジトリのルートで `takt run` を使って実行し、共有の manager daemon は使わない。2026-12-04 に共有の daemon が自動で起動した直後に止まり、#18 の PR1 の実行も消えたので、`.takt/config.yaml` に `manager.auto_run: false` を置き、takt-mcp の書き込みの道具が daemon を自動で起動しないようにしている。この設定はすでに動いている実行を止めないので、`takt run` の前に、動いている共有の実行を止めるか、終わるのを待つ。

TAKT のタスクは、通常の割当（Claude Opus）で流す。`.takt/config.yaml` の `manager.workflows` に `fraktory-domain-vo` を入れてあるので、ゴールのタスクとして投入できる。手元で1回流すときは次のようにする。

```sh
takt -w fraktory-domain-vo -t "<タスクの本文>"
```

タスクの本文に、PR ができた後でしかできない検証（PR の上で push して確かめるなど）を必須として書かない。TAKT の中では PR がまだ無いので、final-gate がその検証を満たせずに BLOCKED を返し、タスクが失敗する。PR の上での検証は、PR ができた後にワーカーがする仕事として、タスクの本文から分けて書く。

`~/.takt` を変えずに試すときは、`TAKT_CONFIG_DIR` に別のディレクトリを指定し、そこへ `takt install claude-sdk` で provider を入れる。mock の provider（`--provider mock` と `TAKT_MOCK_SCENARIO`）を使うと、LLM を呼ばずに分岐だけを確かめられる。
