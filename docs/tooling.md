# 開発のツールの組み方

`tools/` と `scripts/` のツールの判断にバグがあると、開発が止まります。fraktor-rs では、シェルや Node で書いたツールの判断がたびたびバグり、テストでも拾い切れませんでした。fraktory では、ツールの処理を Rust に寄せ、判断の部分を入出力を持たない純粋なライブラリに分けて、プロパティベーステストと Aeneas（Lean）の証明の対象にします。

最初に移したのは、TAKT のマージ工程（`scripts/takt/merge-pr.sh`）のマージの判断です（#46）。間違えたときの被害が一番大きく、実際に「Check unresolved comments を見ていなかった」見落としがありました。2つ目は、TAKT の workflow `fraktory-domain-vo` の検査ゲート（`scripts/takt/gate.sh`）の判断です（#54）。3つ目は、`.qnt` の変異検査（旧 `scripts/mutate-model.mjs`）と CI の変更判定（`scripts/mutate-model-changes.sh`）の判断です（#73）。4つ目は、workflow の起動条件の判断（旧 `scripts/test-workflow-triggers.mjs`）と、`.github/workflows/` の `run:` に書いた判断です（#83）。5つ目は、merge_group で走らない `security.yml` と `verification-weekly.yml` の `run:` に書いた判断です（#86）。

## 3つの層

| 層 | 置き場所 | 置くもの | 検証 |
| --- | --- | --- | --- |
| 入口 | `mise.toml` のタスク、`scripts/` の薄いスクリプト | 入口と順番だけ。中身は `cargo xtask <命令>` の1行 | なし |
| xtask | `xtask/`（crate 名 `xtask`） | ファイル、git、gh、GitHub の API を触る薄い外側 | 統合テスト（`xtask/tests/`、`gh` のスタブ） |
| 判断のライブラリ | `crates/fraktory-tool-decision`（crate 名 `fraktory-tool-decision`） | 入出力を持たない純粋な処理だけ | Quint のモデル（`models/`）と MBT、例のテスト、proptest、Aeneas で Lean に変換して証明 |
| 翻訳のライブラリ | `crates/quint-lean`（crate 名 `quint-lean`） | Quint の中間表現を Lean に訳す処理。入出力を持たない | 例のテスト、Quint の実行記録との照合、負の対照（[quint-lean.md](quint-lean.md)） |

cargo-make は使いません。タスクの入口は mise が担っています。

### 置き場所と名前を決めた理由

- 判断のライブラリは `crates/` に置きます。syn-check（[syn-check.md](syn-check.md)）は `crates/` を見るので、判断のコードは本番の crate と同じ規則（再エクスポートは直属の親だけ、1ファイル1型、英語の rustdoc、テストは `tests/`）で検査されます。モジュールは `merge_pr` のようにツールの名前で切り、型ごとにファイルを分けて `merge_pr.rs` が配線します。使う側は `fraktory_tool_decision::merge_pr::decide` のように、定義の場所のパスから import します。
- xtask は、Rust の慣習どおりワークスペースの直下の `xtask/` に置きます。`cargo xtask` の alias は `.cargo/config.toml` にあります。xtask は syn-check の対象の外です。判断を持たない薄い外側なので、本番の crate の規則は当てません。
- 判断のライブラリは `#![no_std]` で、依存の crate を持ちません。入出力（`std::fs`、`std::process`、`std::env`）はコンパイルの段階で使えないので、判断に入出力が混ざることはありません。

## 判断のライブラリの書き方

Aeneas が Lean に変換できる書き方に限ります（[lean-verification.md](lean-verification.md) の「適用範囲の制約」）。

- 入出力、内部可変性、並行、`unsafe` は使いません。`&mut`、ループ、`Vec` の更新は使ってかまいません。
- 文字列を持たせません。理由は列挙型（`Reason`）で返し、利用者に見せる文は xtask が組み立てます。
- 配列の `==`、イテレーターの連鎖、`is_ascii_*` などの標準ライブラリの関数は、Lean で中身のない宣言（axiom）になります。比較や走査は、添字の `while` ループで書きます（`CommitId::same`、`CheckState::of`）。
- 判断を1つの関数（`decide`）にまとめ、入出力を挟む手順は「次に何を観測するか」を返す形にします。`merge_pr::decide` は、それまでに観測したもの（`Observations`）を受け取り、終わるなら理由（`Step::Finish(Reason)`）を、続けるなら次に観測するもの（`Step::Observe(Need)`）を返します。マージそのものも `Need` の1つなので、「マージに進んでよいか」も判断の関数の中にあり、証明の対象になります。

xtask の側は次のループだけになります。

```rust
let mut observations = Observations::NONE;
loop {
  match decide(request, &observations) {
    | Step::Finish(reason) => /* 理由を書き、結果の語を出して終わる */,
    | Step::Observe(need) => /* need を GitHub や git から読み、observations に書き込む */,
  }
}
```

判断がまだ観測していないものだけを求めることは Lean で証明しているので（`decide_observe_spec`）、このループは観測の項目の数（10回）以内で止まります。

## マージの判断で証明している性質

証明は `verification/lean/FraktoryVerification/Tooling/MergePr.lean` にあります。一覧は [lean-verification.md](lean-verification.md) の「証明している性質」にあります。proptest（`crates/fraktory-tool-decision/tests/merge_pr.rs`）は、同じ性質を同じ形で確かめます。

証明の外で守っている性質は次のとおりです。どれも gh、git、GitHub の振る舞いに頼るので、`gh` のスタブを使う統合テスト（`scripts/takt/test-merge-pr.sh` と `xtask/tests/merge_pr.rs`）で確かめます。

| 性質 | 守っている場所 |
| --- | --- |
| PR がキューにあると読むのは、GraphQL の `headRefOid` が読んだ PR の HEAD と同じときだけ。GitHub は新しいコミットが来た PR をキューから外すので、そのときキューにあるのは確かめた版である | xtask と GitHub。統合テストで、HEAD が変わった PR をキューにあるとは読まないことを確かめる |
| `decide` が求めた HEAD を、そのまま `gh pr merge --match-head-commit` と `enqueuePullRequest` の `expectedHeadOid` に渡す | xtask。統合テストで、`gh pr merge` とキューへの投入に渡った SHA が PR の HEAD であることを確かめる |
| `--match-head-commit` と `expectedHeadOid` で固定した HEAD と違う HEAD を GitHub がマージしない、キューに入れない | GitHub |
| 再評価の実行を読み直す間に時計が進むこと。`RunWait::after` に渡す経過の秒数は、dispatch の前に取った `Instant` からの経過である | xtask。Lean は「期限を過ぎた読み取りでは読み直さない」までを示し、時計が進むことは示さない |
| 観測の読み方（`gh pr checks` の bucket の集め方、スレッドの数え方、再評価の実行の特定と読み方、再評価の後のコメントとレビューの数え方、マージキューの有無とキューに入ったかの読み方、マージの後の状態の読み方） | xtask。統合テスト |
| 必須のチェックの名前（`Fraktory CI Gate`、`Check unresolved comments`）と、それが GitHub の上で正しい検査を表すこと | xtask とリポジトリの設定 |
| 問い合わせるリポジトリが、`GH_REPO`（あれば）か作業ツリーの remote のものであること。`GH_REPO` がホストを名指すとき、`gh api` も同じホストに問い合わせること | xtask と `RepositorySource::of`。統合テストで、remote の無い複製、remote が別のリポジトリを指す複製、ホストつきの `GH_REPO` を確かめる |
| 利用者に見せる理由の文と、標準出力の語、終了コード | xtask。統合テスト |

ツールの判断は、要求の追跡（[requirements/README.md](requirements/README.md)）にはまだ載せていません。要求の追跡は、要求の出典を版を固定した仕様の節（`§2.6` など）に結ぶ形で、ツールの判断には結ぶ仕様の節がないためです。ツールの要求の出典の書き方を決めてから載せます。

## リポジトリの決め方（GH_REPO）

マージ工程が GraphQL と REST で問い合わせるリポジトリの owner と name は、`GH_REPO` があればそこから、無ければ作業ツリーの remote（`gh repo view`）から決めます（#51）。引数のない `gh repo view` は `GH_REPO` を見ないので、remote の無い複製では `GH_REPO` を渡しても `no git remotes found` で止まっていました。

`GH_REPO` の読み方は、判断のライブラリの `merge_pr::RepositorySource::of` にあります。xtask は最初の `gh` を呼ぶ前にこれを呼び、結果の3通りをそのまま使います。

| `GH_REPO` | 結果 | xtask の動き |
| --- | --- | --- |
| 無いか空 | `Remote` | 今までどおり `gh repo view` で決める（gh も空の `GH_REPO` を無いものとして扱う） |
| `OWNER/REPO` | `GhRepo` | 値の中の owner と name を使い、`gh repo view` を呼ばない |
| `HOST/OWNER/REPO`（ホストは `github.com` かその下） | `GhRepo` | 同じ。加えて `gh api` に `--hostname github.com` を渡す |
| それ以外 | `Malformed` | 理由を書いて FAIL を返す。remote には落とさない |

崩れた値として扱うのは、`/` で区切った部分が2つか3つでないもの、空の部分があるもの、英数字と `-` `_` `.` のほかの文字を含む部分か `.` や `..` の部分があるもの、ホストが `github.com` でもその下（`*.github.com`）でもないものです。gh は `https://github.com/OWNER/REPO` のような URL の形も受け付けますが、マージ工程では受け付けません。TAKT が渡すのは `HOST/OWNER/REPO` の形で、URL の形を使う場面がないためです。

ホストを `github.com` とその下に限るのは、`gh pr` と `gh api` を同じホストに向けるためです。`gh pr view` や `gh pr merge` は `GH_REPO` のホストへ問い合わせますが、`gh api` は `GH_REPO` のホストを見ず、gh の既定のホストへ問い合わせます。ほかのホストを許すと、マージする PR と、未解決のスレッドやレビューを数えるリポジトリが別のホストのものになりえます。gh は `j5ik2o.github.com` のような `*.github.com` のホスト（TAKT が `origin` の SSH の別名から作る値）を `github.com` と読むので、`gh api` には `--hostname github.com` を渡して揃えます。`--hostname j5ik2o.github.com` をそのまま渡すと、`api.j5ik2o.github.com` へ繋ぎに行って失敗します。

owner と name は、`gh api` に `-f`（文字列のまま渡す形）で渡します。`-F` は `true`、`null`、数字だけの値を JSON の真偽値、null、数に変えるので、そういう名前のリポジトリで GraphQL の `String!` の変数が合わなくなるためです。

`RepositorySource::of` は、標準ライブラリで書いた模型と同じ答えを返すことを proptest（`crates/fraktory-tool-decision/tests/repository_source.rs`）で確かめています。Aeneas の変換の対象（`scripts/verify-lean.sh` の `tool_decision_start_from`）には入れておらず、Lean の証明はありません。`decide` は変えていないので、Lean の証明もそのままです。

## 新しいツールを足す手順

判断のロジックは、Quint のモデルを先に書き、MBT、Lean の証明の順に進めます。Lean の定理は、Quint の不変条件に対応させます。merge-pr（#50）はこの順番を決める前に作ったので、Quint のモデル（`models/tooling/merge_pr.qnt`）は、#65 と #61 で判断を直すときに後から書きました。

1. 今のスクリプトのテストを今の main で流し、緑であることを確かめます。これを移行の正解にします。
2. 判断の Quint のモデル（`.qnt`）を `models/` に書き、不変条件を定めて `quint verify` を通します。
3. 判断の型と関数の形を決めます（入力の型、結果、理由）。`crates/fraktory-tool-decision/src/` にツールの名前のモジュールを足し、`scripts/verify-lean.sh` の `tool_decision_start_from` に判断の関数を足して、`mise run verify-lean generate` で Lean に変換できることを先に小さく確かめます。変換できない書き方は、[lean-verification.md](lean-verification.md) の「適用範囲の制約」に足します。
4. 判断をライブラリに移します。例のテストと proptest を `crates/fraktory-tool-decision/tests/` に書きます。2 の `.qnt` から MBT の driver を作り、CI に組み込みます。MBT の書き方は [testing.md](testing.md) にあります。
5. `xtask/src/` に命令を足し、`xtask/src/main.rs` の分岐に名前を足します。外側は判断が求めるものを読んで渡すだけにします。統合テストを `xtask/tests/` に書きます。
6. 入口を `cargo xtask <命令>` の1行にします。mise のタスクは `run = "cargo xtask <命令>"` にします。`scripts/` の入口を残すときは、`scripts/takt/merge-pr.sh` のように、ワークスペースの中で xtask をビルドしてから、作業ディレクトリを変えずにビルドした xtask を動かします。`cargo xtask` の alias と `rust-toolchain.toml` は作業ディレクトリから引かれるので、呼び出し元の作業ディレクトリが別のリポジトリ（`test-merge-pr.sh` の一時リポジトリなど）だと、alias が見つからないか、別の版の Rust でビルドしてしまうためです。
7. Lean の証明を `verification/lean/FraktoryVerification/Tooling/` に書き、`FraktoryVerification.lean` から import します。定理は 2 の不変条件に対応させます。
8. 判断をわざと崩し、proptest、MBT、Lean の証明のどれもが落ちることを確かめます。

## 移行の記録（merge-pr）

### 判断をわざと崩したときの結果

`decide` から未解決のスレッドの判定（`if threads.unresolved > 0 { … }`）を外すと、次のものが落ちました（#50）。

- proptest と例のテスト: `an_unresolved_thread_never_merges`、`success_needs_every_check_and_a_confirmed_merge`、`merges_only_after_every_check`、`threads_over_one_page_fail_before_unresolved_threads` の4つ。
- Lean: `decide_success_spec` と `decide_merge_spec` が、`↑threads.unresolved = 0` を示せずに落ちました。`decide_unresolved_spec` はこの2つから導いているので、ファイルの検査ごと落ちます。

### TAKT の複製での所要時間

TAKT は `merge` 工程を、ビルドのキャッシュが無い新しい複製で動かします。工程の期限は 300 秒で、そのうち再評価を待つのは最大 240 秒です。

手元の macOS（Apple Silicon）で、`target` の無い新しい複製から、TAKT と同じく `HOME` を渡さず（`env -i PATH=… GH_REPO=…`）、`origin` を外して `scripts/takt/merge-pr.sh --dry-run 50` を流しました（#50）。

| 回 | 所要時間 | 最大のメモリ |
| --- | --- | --- |
| 1回目（xtask のビルドを含む） | 3.24 秒 | 48 MB |
| 2回目（ビルド済み） | 1.82 秒 | 48 MB |
| 新しい複製での `cargo build -p xtask` だけ | 0.89 秒 | 測っていない |
| 新しい複製での `cargo build -p xtask` だけ（#52 で `quint-lean` を足した後） | 3.02 秒 | 測っていない |

判断のライブラリ、翻訳のライブラリ、xtask は外部の crate に依存しないので、ビルドは数秒で終わります。期限の 300 秒に対して、再評価を待つ最大の 240 秒を足しても余裕があります。このときの PR は CI の途中だったので、結果はどちらも RETRY で、再評価の待ちは含みません。

入口のビルドは heavy-queue で包みません。heavy-queue の待ちは1時間を超えることがあり、工程の期限を確実に超えるためです。ビルドは数秒で、メモリも小さいので、包まないことにしました。

## マージキューと再評価の待ち（merge-pr、#65、#61）

`main` にルールセットとマージキューを入れた後（#57）、マージ工程が2つの点で誤りました。直す前に、`gh` のスタブの試験（`scripts/takt/test-merge-pr.sh`）で今の `main` が誤ることを確かめ、`merge_pr.qnt` を書いて `quint verify` を通し、その `.qnt` から MBT の driver を作ってから判断を直しました。

### 1. キューに入ったのに FAIL になる、自動マージが付いたままキューに入らない（#65）

gh 2.106.0 の `gh pr merge` は、base にマージキューがあると、`--auto` の有無に関係なく自動マージ（`enablePullRequestAutoMerge`）を頼みます（`pkg/cmd/pr/merge/merge.go` の `shouldAddToMergeQueue`）。GitHub は、PR がマージできると見ればキューに入れ、そうでなければ自動マージを付けて待ちます。直す前の判断は、`--auto` が拒まれた後の通常のマージで MERGED だけを確かめていたので、PR #62 のように通常のマージでキューに入ると FAIL を返していました。PR #62 で `--auto` が拒まれた理由は、xtask が gh の出力の1行目（`! The merge strategy for main is set by the merge queue` の警告）しか書いていなかったので分かりません。今は gh の出力の行をすべてつないで書きます。

PR #55 では、`--auto` が自動マージの設定として通り、PARTIAL_SUCCESS を返した後、1時間キューに入りませんでした。`gh pr checks` では必須のチェックがどちらも success でしたが、`enqueuePullRequest` を直接呼ぶと「Required status check "Fraktory CI Gate" is expected」で拒まれました。HEAD（47c2bb6）の check suite を読むと、成功した `Fraktory CI Gate` を持つ suite（01:33:39Z に作られ、02:58 に再実行）より新しい suite が3つ（01:34、01:35、02:17）あり、どれも本文の編集（`pull_request` の `edited`）で起きた `Main PR CI` の実行で、ジョブの名前は式のままでした。`ideo-plus/fraktor-rs` #785 と同じく、GitHub はこの新しい suite に必須のチェックが無いと見たと考えています。ルールセットが作られる前の check run を GitHub が数えなかった、という別の説明は外しました。ルールセットの履歴を読むと、`Fraktory CI Gate` は作成（02:09:35Z）のときから必須で、03:01:07Z の更新は `Check unresolved comments` を足しただけでした。拒まれたのは `Fraktory CI Gate` で、その check run（02:58:44Z）は、この規則ができた後のものです。GitHub の内部の判定そのものは確かめていません。`edited` の購読は #62 で外したので、今の `main` から作った PR では起きないはずです。

判断は次のように変えました。

- マージの前に、base にマージキューがあるか（`isMergeQueueEnabled`）と、PR がすでにキューにあるか（`isInMergeQueue`）を読みます（`Need::MergeQueue`）。キューがあれば `enqueuePullRequest` を、読んだ HEAD に固定して（`expectedHeadOid`）呼びます（`Need::Enqueue`）。`gh pr merge` は使いません。GitHub が拒めば、自動マージを残さず、その理由つきで FAIL を返します。#55 のように GitHub が必須のチェックを見失っても、PARTIAL_SUCCESS のまま気づかれずに残らず、FAIL として見えるようになります。根の原因（`edited` の suite）を直したのは #62 で、ここでは直していません。
- キューに入ったかは、`enqueuePullRequest` の応答のキューの項目と、その後の PR の状態で確かめます。拒まれても、PR がキューにあれば入っています。
- キューが無い base の `gh pr merge` の経路でも、最後に PR がキューにあれば PARTIAL_SUCCESS を返します（`PlainMerge::Queued`）。

### 2. dispatch の直後の 404 で FAIL になる（#61）

`gh workflow run` の直後の `gh run view` は、GitHub がまだ実行を返さず 404 になることがあります。直す前は、1回読めなければすぐに FAIL でした。今は、xtask が `gh run view` の失敗を、標準エラーに `HTTP 404` があれば `RunRead::NotFound`、それ以外（認証や権限の不足、`gh` の失敗）なら `RunRead::Unreadable` として渡し、読み取りのたびに `RunWait::after`（判断のライブラリ）が次を決めます。完了なら終わります。404 以外で読めなければ、待っても直らないので、すぐに RunUnreadable（FAIL）を返し、理由に gh の標準エラーを書きます。404 と、終わっていない実行は、期限の前なら読み直します。期限の時点でまだ 404 なら RunUnreadable（FAIL）、終わっていなければ TimedOut（RETRY）です。期限まで 404 のときを FAIL にしたのは、240 秒返らない実行は消えたなど、待っても直らない見込みが高いためです。

期限は、`MERGE_PR_REEVAL_TIMEOUT_SECONDS`（既定 240 秒）を dispatch の前から測る1つの期限です。404 の読み直しも、終わるのを待つ間も、この期限で数えます。読み直す前に待つのは期限までの残りまでなので、期限を過ぎてから読み始めることはありません。最後の `gh run view` にかかる時間だけは、期限の外にはみ出しえます。`merge` 工程の期限は 300 秒なので、xtask のビルド（数秒）と、その1回の読み取り、マージの呼び出しを足しても収まる見込みです。

## 移行の記録（gate）

TAKT の検査ゲート（`scripts/takt/gate.sh`）の判断を移しました（#54）。Quint のモデルを先に書き、MBT、Lean の証明の順に進めた最初のツールです。

### 置き場所と分け方

判断は、merge-pr と同じ `crates/fraktory-tool-decision` の `gate` モジュールに置きました。入出力を持たない判断という性質が同じで、同じ crate なら `scripts/verify-lean.sh` の translate の行、Lean の生成物、CI の Lean のジョブの差分の判定、syn-check の対象に、そのまま載るためです。crate を分けると、そのどれにも足す必要がありました。

| 層 | 置いたもの |
| --- | --- |
| 判断のライブラリ（`gate`） | 差分から各ゲートの対象を決める規則（`TargetRule`）、検査の結果から Outcome を決める処理（`decide`）、標準エラーに出す量の計画（`StderrPlan`）、`verify-lean.sh` の translate の行の読み方（`TranslateDir`）、red の失敗の場所の読み方（`failure_points_at_change`）、base の候補の選び方（`BaseChoice`） |
| xtask（`cargo xtask gate`） | git の差分と未追跡のファイル、ref の候補と merge-base、検査のコマンドの実行とログへの書き出し、`mise tasks ls`、`in-diff.patch`、`missed.txt` の有無、利用者に見せる理由の文、`last-failure.txt` |
| 入口（`scripts/takt/gate.sh`） | `HOME` の補い、xtask のビルド、作業ディレクトリを検査するリポジトリにして xtask を動かすこと |

参照モデルは `models/tooling/gate.qnt`、MBT の driver は `crates/fraktory-tool-decision/tests/gate_mbt.rs`、`.qnt` の変異は `models/tooling/gate.mutants.json`（6つ）、Lean の証明は `verification/lean/FraktoryVerification/Tooling/Gate.lean` です。不変条件と定理の対応は [testing.md](testing.md) と [lean-verification.md](lean-verification.md) にあります。

前の `gate.sh` の `grep -E`、`sed`、`tail | cut`、`awk` と、移した関数が同じ入力で同じ結果になることは、`crates/fraktory-tool-decision/tests/gate_shell.rs` が前のコマンドを C ロケールで動かして確かめます。

### 移すときに変えたこと

判断の規則は変えていません。次の5点だけ、前の `gate.sh` と出力が変わりえます。

- 標準エラーに出すログの各行は、300 バイトで切ります。前の `gate.sh` の `cut -c1-300` は、UTF-8 のロケールでは 300 文字、C ロケールでは 300 バイトで切っていました。TAKT は固定コマンドに `LANG` を渡さない（渡すのは `PATH`、`SHELL`、`TMPDIR` などだけ）ので、TAKT の中では前から 300 バイトでした。手元の UTF-8 の端末で流したときだけ、日本語を含む行の切れ方が変わります。
- 理由の行を 9,799 バイトで切ります（`HEADER_LIMIT`）。理由の行は決まった文と、リポジトリのパス（mutants）か `verify-lean.sh` の crate のディレクトリ（lean）だけなので、実際には 1KiB にも届かず、切られることはありません。どの入力でも上限を超えないことを証明するために入れました。上限の 21,840 バイトは、TAKT が出力を UTF-8 として読んで不正なバイトを3バイトの U+FFFD に数えることから決めました（3 × 21,840 + 15 = 65,535）。
- 使い方の誤りの文は、呼び出したパス（`$0`）ではなく `scripts/takt/gate.sh` と書きます。終了コード 2 は同じです。
- 変更したファイルを読む `git diff --name-only` か `git ls-files` が失敗したら、Outcome を出さずに終了コード 1 で止まります。前の `gate.sh` は、その失敗が `[[ -z "$(…)" ]]` の中にあって `set -e` が効かず、空の一覧として読んで SKIPPED を返していました（手元で `git diff` を失敗させて確かめました）。変更が分からないまま SKIPPED にすると検査を飛ばしてしまうので、判定できなかったものとして止めるように変えました（#64 のレビュー）。
- lean の対象は、`verify-lean.sh` の crate のディレクトリを文字どおりの前置きとして比べます。前の `gate.sh` はディレクトリを `grep -E` の式にそのまま埋めていたので、ディレクトリに `.` などがあれば別の意味になりえました。今のディレクトリには特別な文字が無いので、結果は同じです。

入口は xtask をビルドしてから動かすので、タスクが `crates/fraktory-tool-decision` か `xtask` をビルドできない形に壊すと、ゲートは Outcome を返さずに 0 以外で終わり、TAKT の工程は ABORT になります。前の `gate.sh` はビルドに頼らなかったので、これは新しく生まれた止まり方です。merge-pr.sh も同じ形です。

### heavy-queue をどこで包むか

前の `gate.sh` は heavy-queue を呼んでおらず、TAKT の workflow も固定コマンドをそのまま動かしていました。ゲートの中では包まず、呼び出す側で包むことにしました。人やエージェントが手元でゲートを流すときは、`heavy-queue run -- scripts/takt/gate.sh <ゲート>` のように入口ごと包みます（`quint` と `qnt-mutants` は `--kind apalache`、`lean` は `--kind lean`）。理由は次の3つです。

- TAKT の工程の期限は 30〜60 分で、heavy-queue の待ちは1時間を超えることがあります。ゲートの中で包むと、待つだけで期限を超えて ABORT になります。
- TAKT は固定コマンドに `HEAVY_QUEUE_HELD` を渡しません（渡すのは許可した名前の環境変数だけ）。ゲートの中で包むと、外側で包んでいてもそれを知れずに入れ子になり、止まります。
- AGENTS.md は cargo、Quint、Lean を包むと定めているので、エージェントは入口ごと包みます。ゲートの中でも包むと入れ子になります。

例外として、`quint verify`（`mise run verify-model` と `mise run mutate-model` が呼ぶ Apalache）は、手元の Mac では `cargo xtask verify-model`・`cargo xtask mutate-model` が実行全体で `--kind apalache` の札を1枚だけ取り、中の各 `quint verify` を `timeout 300 quint verify ...` としてその親の枠（`HEAVY_QUEUE_HELD`）の中で走らせます（#81）。1回ずつ並び直さないため、`mutate-model` のように多数の `quint verify` を続けて呼ぶ場面（TAKT の `qnt-mutants` ゲートを含む）でも待ちが積み重なりません。1回あたりの時間上限 300 秒は `PATH` に `timeout` がある環境で効き、既定の `--max-steps 5` や帰納的不変条件の検査が収まりつつ Apalache が止まったときに札を占有し続けない値として決めています。`QUINT_VERIFY_MAX_STEPS` を上げても自動では変わりません（上限を広げたいときは `QUINT_VERIFY_TIMEOUT_SECS` で秒数を指定します）。時間切れ（終了コード 124）のときは標準エラーに上限と終了コードを出します。同じく Lean（`scripts/verify-lean.sh` が担う `verify-lean`・`lean-build` と、`cargo xtask quint-lean` の `itf`・`controls`・`mutants`）も、手元の Mac では入口で実行全体に対して `--kind lean` の札を1枚だけ取ります（`fraktor-rs` と `fraktory` を合わせて Mac 全体で同時1本、ほかの種類の札や通常の札とは上限まで並んで走ります）。CI（`CI` 環境変数があるとき）と `heavy-queue` の無い環境では `quint verify` も Lean もそのまま呼びます。`heavy-queue run --kind <種類>` は、親の札が同じ種類か `--exclusive` のときはそのまま親の枠で動き、通常の枠や別の種類の枠の中からは終了コード 2 で断ります。そのため、手元で `mise run verify-model`・`mise run mutate-model`・`scripts/takt/gate.sh quint`・`scripts/takt/gate.sh qnt-mutants` を外側から包むときは `--kind apalache` を、`mise run verify-lean`・`mise run lean-build`・`mise run quint-lean itf`・`scripts/takt/gate.sh lean` を外側から包むときは `--kind lean` を付けます。`--kind` と `--priority` は併用できません。

入口の xtask のビルドも、merge-pr.sh と同じ理由で包みません。TAKT が動かすゲートのうち、cargo は移行の前と同じく順番待ちの外で走り、`quint`・`qnt-mutants` の Apalache は全体1枚の `--kind apalache` 札で、`lean` の Lean は全体1枚の `--kind lean` 札で直列に走ります。なお、外側の `heavy-queue run` を呼ぶ側の待機込みタイムアウト（2 時間以上、`quint verify` 内側の `timeout 300` とは別）と待ち途中の並び直し禁止の規則は [AGENTS.md](../AGENTS.md) に定めています。

### docs/aeneas-guide.md と違う書き方を選んだところ

- ループは `-loops-to-rec` で抽出していません。`verify-lean.sh` は crate ごとに Aeneas を1回動かすので、付けると merge_pr のループの証明（`loop.spec_decr_nat`）も書き直しになります。gate の証明も同じ `loop.spec_decr_nat` で書きました。切り替えるときは crate 全体をまとめて行います。
- 判断の型に `#[derive(Debug, Clone, Copy, PartialEq, Eq)]` を付けました。Charon は `--start-from` から辿れるものだけを変換し、これらの実装は判断の関数から呼ばれないので、生成物に入りません（生成物に `PartialEq` と `Debug` は現れません）。テストの `assert_eq!` に使います。merge_pr と同じです。
- ループの中の早い `return` を、補助の関数に分けていません（`line_end` など）。固定した版の Aeneas は `loop` の形でそのまま変換し、証明も書けました。

### 判断をわざと崩したときの結果

1か所ずつ崩し、proptest と例のテスト、MBT、Lean の証明がどれも落ちることを確かめました（#54）。

| 崩し方 | proptest と例のテスト | MBT | Lean |
| --- | --- | --- | --- |
| `decide` の rust のゲートで、clippy の失敗を見ない（`Some(Run::Failed)` と `Some(Run::Passed)` の腕を `Some(_) => {}` の1つにまとめる） | `a_failed_check_never_succeeds`、`success_needs_every_check` | `runGate` で `outcome` が `FAIL` と `SUCCESS`、`reason` が `ClippyWarned` と `RustPassed` に食い違う | `decide_rust_failed`、`decide_rust_success` |
| `StderrPlan::new` で、理由の行を `STDERR_LIMIT` を超えるときだけ切る | `stderr_stays_within_the_limit`（最小の反例は理由の行が 11,643 バイト）、`stderr_shows_the_last_forty_lines_cut_to_three_hundred_bytes` | `planStderr` で `stderr_bytes` が 9,839 と 9,840 に食い違う | `new_spec` |

`.qnt` を崩したときは、`quint verify` か MBT が落ちます。lean のゲートが対象の無いときに SUCCESS を返すように崩すと、`quint verify --invariant gateInvariant` と `--inductive-invariant gateInductive` がどちらも違反を見つけ、MBT は `runGate` で `outcome` が `SUCCESS` と `SKIPPED` に食い違いました。`mise run mutate-model` の6つの変異は、どれも宣言した不変条件と action、項目で拒否されます（手元で 225 秒）。

### 移行の前と後の Outcome

TAKT と同じ形の複製（`origin` を外し、base を `refs/takt/base/` に置く）で、同じ変更に main の `gate.sh` と移した `gate.sh` を順に流し、標準出力の語と終了コードを比べました（#54）。変更なし、`fraktory-domain` の本番コードと `.qnt` の変更、整形していない失敗するテストの3つの場面で、6つのゲートのどれも同じ Outcome を返しました（red の SUCCESS と RETRY、rust の SUCCESS と FAIL、quint、qnt-mutants、lean、mutants の SUCCESS と SKIPPED）。手順と結果の表は #64 にあります。

流したゲートが前と後で違う Outcome を返した回は、どれもゲートが動かしたものの結果の違いでした。既存の `req-trace` のテストの競合（#67）と、当時は同じマシンの別の Apalache とポート 8822 を取り合っていたことです。現在は手元の `quint verify` を `heavy-queue run --kind apalache` で包み、Apalache を Mac 全体で同時1本に絞っているため、このポート 8822 の取り合いは起きなくなりました（#81）。

## 移行の記録（mutate-model）

`.qnt` の変異検査（旧 `scripts/mutate-model.mjs`）と CI で変異検査を走らせるかの判定（`scripts/mutate-model-changes.sh`）の判断を、`crates/fraktory-tool-decision` の `mutate_model` モジュールへ移しました（#73）。

### 置き場所と分け方

| 層 | 置いたもの |
| --- | --- |
| 判断のライブラリ（`mutate_model`） | 変異の拒否判定（`judge`、`Verdict::rejected`）、自己検査の対照の組み立て（`Expectation::other_item`）、置き換え元の出現回数（`Occurrence::of`）、`cargo test` の出力から最初の食い違いを読む処理（`MismatchAt::read`）、CI で変異検査を走らせるかの判定（`changes::decide`、`changes::relevant`、`changes::any_relevant`） |
| xtask（`cargo xtask mutate-model`、`cargo xtask mutate-model-changes`） | 変異定義の読み込み、一時ディレクトリへの `.qnt` の複製と書き換え、`quint verify`・`quint run`・`cargo test` の実行、`git diff --name-only` の実行、利用者に見せる出力と終了コード |
| 入口（`mise.toml`、`scripts/mutate-model-changes.sh`） | `mise.toml` の `mutate-model` タスクから `cargo xtask mutate-model` を直接呼び出し、旧 `scripts/mutate-model.mjs` は削除。`scripts/mutate-model-changes.sh` はワークスペースで xtask をビルドして `cargo xtask mutate-model-changes` を呼ぶ薄い入口 |

参照モデルの仕様は `models/tooling/mutate_model.qnt`（blob SHA `75ad1fb7ff5d97e780f90544df56190c72f3f794`）で、9つの不変条件の論理積 `mutateModelInvariant` を含む帰納的不変条件 `mutateModelInductive` を `quint verify --inductive-invariant` で検査します。MBT の driver は `crates/fraktory-tool-decision/tests/mutate_model_mbt.rs`、Lean のカーネルが確かめた証明は `verification/lean/FraktoryVerification/Tooling/MutateModel.lean` にあります。不変条件と定理の対応は [testing.md](testing.md) と [lean-verification.md](lean-verification.md) にあります。

### 判断をわざと崩したときの結果

2 通りの崩し方を一時ブランチで試し、CI で proptest、MBT、Lean のカーネルが確かめた証明、および変異検査の自己検査が落ちることを確かめました（一時ブランチは検証後に削除済み）。

1. `Verdict::rejected` の条件を `self.invariants_match && matches!(self.mbt, MbtVerdict::Matched)` から `||` に緩めた版（対応する生成ファイルも更新、run `47816290380`）:
   - proptest（`crates/fraktory-tool-decision/tests/mutate_model.rs`）: `controls_catch_a_judge_that_ignores_the_declaration`、`other_divergences_are_never_rejected`、`other_invariants_are_never_rejected`、`rejected_exactly_when_the_invariants_and_the_divergence_match` の 4 件が失敗。
   - Lean のカーネルが確かめた証明（`MutateModel.lean`）: 生成ファイルの一致検査を通過したうえで、`MutateModel.lean:140` の `rejected_spec` が `false.Matched`、`true.Passed`、`true.Unreadable`、`true.Differs` の 4 ケースで失敗。
   - 変異検査の自己検査（`Quint model mutations`）: 対照 1（項目だけを替える）、対照 1b（`parse` を状態の項目に替える）、対照 2（違反する不変条件を 1 つ抜く）の 3 つが「宣言を替えても『拒否できた』と判定された」として失敗。
2. `judge.rs` の `same_counts` を「1 つでも違反があれば `true`」に緩めた版（`--no-fail-fast` で proptest と MBT を両方実行、run `47827151087`）:
   - proptest（`crates/fraktory-tool-decision/tests/mutate_model.rs`）: `controls_catch_a_judge_that_ignores_the_declaration`、`other_invariants_are_never_rejected`、`rejected_exactly_when_the_invariants_and_the_divergence_match` の 3 件が失敗。
   - MBT（`crates/fraktory-tool-decision/tests/mutate_model_mbt.rs`）: `mutate_model_matches_model` が `Specification and implementation states diverge`（`QUINT_SEED=42`）で失敗。

### 移行の前後の判定と所要時間の比較

GitHub Actions（`ubuntu-latest`、Quint 0.35.0）で、`main`（`a3372b3`、旧 `scripts/mutate-model.mjs`、run `47787857225`）と PR #77（`767586d`、新 `cargo xtask mutate-model`、run `47816168651`）の `mise run mutate-model` を比べました。

- 判定の一致: `models/attractor/value_rules.mutants.json` の全 11 変異と `models/tooling/gate.mutants.json` の全 6 変異について、action の出現回数、違反した不変条件の集合、MBT の最初に食い違った action と項目、自己検査（対照 1、1b、2、3、4）の結果がすべて一致しました。
- 旧 `scripts/mutate-model.mjs` との比較: 手元で 27 の筋書き（拒否、不変条件違い、MBT の食い違い違い、重複宣言、置き換え回数違い、自己検査など）の出力を比べ、同じ判定と理由を返すことを確かめました。さらに `crates/fraktory-tool-decision/tests/mutate_model_oracles.rs` で、旧 JS の `firstMismatch`・`countOccurrences` との 400 件照合と、`git diff --name-only` の pathspec との 300 件照合を毎回実行します。
- 所要時間: 移行前（run `47787857225`）は合計 1,240.56 秒（`value_rules` 943 秒、`gate` 295 秒）、移行後（run `47816168651`）は合計 1,409.23 秒（`value_rules` 1,027 秒、`gate` 379 秒）でした。差（約 169 秒、約 13.6%）は共有ランナー上の Apalache と `cargo test` の実行時間の揺らぎの範囲内です。

## 移行の記録（workflow）

workflow の起動条件の判断（旧 `scripts/test-workflow-triggers.mjs`）と、`.github/workflows/` の `run:` に書いた判断を、`crates/fraktory-tool-decision` の `workflow` モジュールへ移しました（#83）。`security.yml` と `verification-weekly.yml` の `run:` は、PR の CI と merge_group の run で前と後を比べられないので、#86 に分けました。

### 置き場所と分け方

| 層 | 置いたもの |
| --- | --- |
| 判断のライブラリ（`workflow`） | イベントで run とジョブができるか（`trigger::subscribed`、`trigger::evaluate`、`trigger::decide`）、CI の checkout の確かめ（`test_merge`、`merge_group_head`）と PR の検査が比べるコミット（`pull_request_base`）、Lean の検査を走らせるか（`lean_changes::BaseSource::of`、`lean_changes::decide`、`lean_changes::any_relevant`）、`Fraktory CI Gate` の集約（`all_succeeded`）、マージキューの PR 番号（`queue_pr_number`）と `Check unresolved comments` の state（`succeeded`） |
| xtask | `cargo xtask workflow-triggers`（workflow の `on:` と入口のジョブの `if:` の読み方、`if:` の式の字句と構文、イベントの中身の読み方、イベントの表と負の対照）、`ci-checkout`、`lean-changes`、`ci-gate`、`merge-group-pr`、`merge-group-status`（git と `gh api`、`$GITHUB_OUTPUT`、利用者に見せる文と終了コード） |
| 入口 | `mise.toml` の `test-workflow-triggers` タスクと、workflow の `run:`。どちらも `cargo xtask <命令>` の1行 |

`if:` の式の字句と構文を xtask に置き、判断のライブラリには、葉に値を入れた節の並び（`trigger::Node`）を渡します。構文の読み取りは再帰下降で書くのが自然で、Aeneas で変換しにくいためです。節の並びは、子が前の節を指すので、1つの `while` で評価でき、証明もループ1つで済みます。式の読み方が前の mjs と同じことは、`xtask/tests/workflow_triggers.rs` が mjs の関数を node で動かして確かめます（[testing.md](testing.md)）。

参照モデルの仕様は Apalache の SMT 負荷を削減するために独立サブシステム単位の 4 モデル（計 62 不変条件、`models/tooling/workflow.qnt`・`workflow_ops.qnt`・`workflow_ci.qnt`・`workflow_gate_veil.qnt`）へ単一正本で分割し、各モデルの不変条件を `quint verify --max-steps 1` で検査します（`cargo xtask verify-model`、#162）。たとえば `Fraktory CI Gate`・標本の定数と到達状態の範囲の全状態検査である Veil の変更判定・CI ジョブ選択の不変条件は `models/tooling/workflow_gate_veil.qnt` にあります。MBT の driver は `crates/fraktory-tool-decision/tests/` の 4 スイート（`workflow_mbt.rs`・`workflow_ops_mbt.rs`・`workflow_ci_mbt.rs`・`workflow_gate_veil_mbt.rs`）、Lean のカーネルが確かめた証明は `verification/lean/FraktoryVerification/Tooling/Workflow.lean` にあります。4 モデル構成表と不変条件・定理の対応は [testing.md（スイート一覧）](testing.md#quint-モデルmbt変異検査スイート一覧)・[testing.md（workflow の判断）](testing.md#workflow-の判断) と [lean-verification.md](lean-verification.md) にあります。

### 移した run: と、移さなかった run:

| workflow | 段 | 扱い |
| --- | --- | --- |
| `ci.yml` | `Verify pull request test merge parents` | `cargo xtask ci-checkout pull-request` に移した |
| `ci.yml` | `Verify merge group head` | `cargo xtask ci-checkout merge-group` に移した |
| `ci.yml` | `Detect changes to the verified code and tools` | `cargo xtask lean-changes` に移した |
| `main-pr-ci.yml` | `Require CI success`（`Fraktory CI Gate`） | `cargo xtask ci-gate` に移した。`merge_group` では `ci.yml` の `qnt-mutants` ジョブを起動せず（`pull_request`、`push: main`、週次 `Verification Weekly` で担保）、`ci-gate` は `merge_group` に限り `qnt-mutants` の空文字を許容する（#95） |
| `review-thread-resolution.yml` | `Parse PR number from the merge group ref` | `cargo xtask merge-group-pr` に移した |
| `review-thread-resolution.yml` | `Publish Check unresolved comments on the merge group head` | `cargo xtask merge-group-status` に移した |
| `ci.yml` | `Detect changes to the model, the driver and the value objects` | 移さない。`scripts/mutate-model-changes.sh`（#73 で xtask に移した入口）を呼ぶだけで、`${PR_BASE:-$MERGE_GROUP_BASE}` は引数の既定値の展開 |
| `ci.yml` | `Quint model mutation testing`、`Check the proofs` | 移さない。前の段の出力（`changed`）が `true` でなければ飛ばしたと書いて 0 で終わるだけ。段の `if:` で飛ばすと `outcome` が `skipped` になり、ゲートが success と読めなくなるので、この形を保つ |
| `ci.yml` | `Start freeing disk space`、`Wait for the free disk space`、`Drop the expanded mathlib files from the dependency cache`、`mise run` の各段 | 移さない。呼び出しと、ディスクの片付けだけ |
| `security.yml`、`verification-weekly.yml` | `Summarize findings`、`Compare main with the previous scheduled run`、`Run Veil full-state check`、`Open an issue` | #86 で移した（下の「移行の記録（security と週1回の検証）」） |

`review-thread-resolution.yml` は、`on:` を変えていません。

### 必須の検査が結果を出すこと

`Fraktory CI Gate` と、merge_group の `Check unresolved comments` は、xtask を動かすので checkout し、`contents: read` を持つようにしました。checkout か xtask のビルドが落ちても、必須の検査は結果を出します。

- `Fraktory CI Gate` は job の結果がそのまま検査の結果なので、checkout かビルドが落ちれば failure になります。
- `Resolve queued PR`（`merge-group-pr`）が落ちると、`merge-group-review` は飛ばされ、`Publish merge group status` が failure を載せます。移す前と同じ動きです。
- `Publish merge group status` は、判断の段（`cargo xtask merge-group-status`）が status を載せられなかったとき、最後の段が `gh api` で failure を載せます。description には、checkout の失敗、xtask のビルドの失敗、status を載せる段の失敗のどれかを書きます。判断の段は、GitHub が status を受け取った後に `published=true` を `$GITHUB_OUTPUT` に書き、最後の段はそれを見て、載せた status を上書きしません。

xtask は外部の crate に依存しないので、キャッシュの無いランナーでもビルドは十数秒で終わります（`qnt-mutants` の `Detect changes` の段は、xtask のビルドと git の差分で12秒）。

### 移すときに変えたこと

判断の規則は変えていません。次の点だけ、前と出力や止まり方が変わりえます。

- `workflow-triggers` は、mjs の5つの検査に1つ足しました。`workflow.qnt` の Review Thread Resolution の購読の決まりが、知っているイベントのすべての組（2,772 通り）で、本物の workflow について成り立つことを確かめます。
- `if:` の式を読む時点が変わりました。購読しないイベントでは、前の mjs も今の命令も `if:` を読まずに `no run` を返します。購読するイベントでは、前の mjs は入口のジョブの `if:` を1つずつ読んで評価し、真になったところで残りを読みませんでした（`entryJobIfs.some(...)`）。今の命令は、入口のジョブの `if:` を先に全部読んでから評価します。そのため、真になるジョブより後ろに読めない式があると、前の mjs は通り、今の命令は失敗します。今の workflow の式はどれも読めるので、結果は同じです。
- 入口のジョブの `if:` の式は、合わせて64個の節までしか評価しません（`trigger::CAPACITY`）。超えると `workflow-triggers` は「if: の式が大きすぎて評価できない」で失敗します。前の mjs には上限がありませんでした。今の Review Thread Resolution の式は合わせて16個、本文の無いボットのレビューを飛ばす負の対照の条件を2つの入口に足しても48個です。上限は、Lean の証明で配列の大きさを固定するために置きました。
- 式の中の名前は、イベントの中身の自分のプロパティだけを読みます。前の mjs は JavaScript のオブジェクトだったので、`constructor` や `toString` のような名前を書くと、プロトタイプの関数を読んでいました。
- `lean-changes` が表示する変更したファイルの一覧は、関係するディレクトリの中で名前を変えたファイルを、変える前と後の2行で表示します。前の `git diff` は名前の変更を見つけて後の名前だけを表示していました。走らせるかの判断は同じです。
- `ci-checkout` は、行頭が `parent ` の見出しの行の2つ目の欄を、空白とタブで区切って読みます。前の `awk` と同じですが、base か head に改行が入った値は比べ方が違いえます。GitHub が渡す SHA に改行は入りません。
- `merge-group-status` は、status を載せた後に `published=true` を `$GITHUB_OUTPUT` に書きます（上の「必須の検査が結果を出すこと」）。

### docs/aeneas-guide.md に沿うために書き方を変えたところ

Aeneas の変換を先に小さく試し、次の書き方では止まることを確かめました（#83 の CI の `Check the generated Lean files`）。

- ループの中の `return` が、同じ関数のほかのループの中にもあると、「Returns inside of nested loops are not supported yet」で止まります。ループごとに関数を分けました（`queue_pr_number`）。
- 定数のスライス（`const PARENT: &[u8]`）をループの中で添字で読むか、`len()` を呼ぶと、「Unreachable」か「Nested borrows are not supported yet」で止まります。定数は関数の引数として渡すか（`holds_at(text, start, PARENT)`）、長さを `usize` の定数にしました（`PARENT_LEN`）。
- 列挙型の構成子に `Bool` と名付けると、変換はできますが、生成した Lean の `Value.same` の戻り値の型 `Result Bool` が、構成子の `Value.Bool` を指してしまい、Lean で型が合いません。構成子は `Boolean` にしました。

### 判断をわざと崩したときの結果

1か所ずつ崩した一時的な PR（#87、#88。確かめた後に閉じた）で、CI と手元の `cargo test --no-fail-fast` の結果を確かめました。

| 崩し方 | proptest と例のテスト | MBT | xtask の検査 | Lean |
| --- | --- | --- | --- | --- |
| `Value::truthy` で、空の文字列（`Text(0)`）も真にする（#88、run 47862214527） | `the_arena_evaluates_as_the_tree`（最小の反例は `Or(Not(Leaf(Text(0))), …)`） | `workflow_matches_model` が `Specification and implementation states diverge`（`QUINT_SEED=42`） | `workflow-triggers` の負の対照「ボットの本文の無いレビューを飛ばすと…」が、`ボットの本文が空のレビュー` の違反を出さずに失敗。`xtask/tests/workflow_triggers.rs` の結果の表と式の値の照合も失敗 | `Workflow.lean` の `truthy_spec` の `Text` の場合（`¬↑a = 0` を示せない） |
| `all_succeeded` で、Lean の結果を見ない（`succeeded(lean) \|\| succeeded(check)`）（#87、run 47862484301） | `the_gate_passes_only_when_every_result_is_success` | `workflow_matches_model` が `Specification and implementation states diverge`（`QUINT_SEED=42`） | `xtask/tests/ci.rs` の `the_gate_decides_and_prints_as_before`（lean だけ failure の組で、前の bash は失敗し、新しい命令は通る） | `Workflow.lean` の `gatePassesOnlyWhenAllSucceed` |

CI は失敗した最初の段で止まるので、#88 の CI では `Review Thread Resolution triggers` の段で止まり、#87 では proptest のテストで止まりました。残りの MBT と xtask のテストの失敗は、手元の `--no-fail-fast` で確かめました。

最初は、ゲートの崩しを proptest も MBT も捕まえませんでした。5つの結果を独立に選んでいたので、「lean だけが success でない」組がほとんど選ばれなかったためです。proptest は各結果を半分の確率で `success` にし、`workflow.qnt` の `decideGate` は「全部が success」「1つだけが success でない」「自由な組」を同じくらい選ぶように直し、崩した版で両方が落ちることを確かめました。

同じように、`outcomes_follow_the_subscription_and_the_entries` は、空の文字列を真にする崩しで落ちませんでした。節の並びを子の添字が自由な形で作っていたので、並びとして正しいものがほとんど作られず、演算子の性質を確かめる部分が動いていなかったためです。子を10回に9回は前の節に向けるように直し、崩した版で落ちることを確かめました。

## 移行の記録（security と週1回の検証）

`security.yml` と `verification-weekly.yml` の `run:` に書いた判断を、`crates/fraktory-tool-decision` の `workflow::trivy` と `workflow::weekly` へ移しました（#86）。この2つの workflow は merge_group で走らないので、PR の CI と merge_group の run で前と後を比べられません。そのため #83 から分け、確かめ方を変えました（下の「移行の前と後の比較」）。

### 置き場所と分け方

| 層 | 置いたもの |
| --- | --- |
| 判断のライブラリ（`workflow::trivy`） | Trivy の結果を数えるか（`Finding::new`、`Finding::counted`）、ルールの ID ごとの件数（`occurrences`）、失敗にするか（`decide`、`Verdict::passes`） |
| 判断のライブラリ（`workflow::weekly`） | schedule で前回の run から main が進んだか（`decide`、`Reason::runs`）、Veil のログから読む数（`checker_ms`、`explored_states`、`explore_ms`）とチェッカーの起動の行（`starts_checker`）、所要時間の分け方（`Durations::of`）、issue に載せるジョブ（`failed`） |
| xtask | `cargo xtask trivy-summary`（Trivy の JSON の読み方、ID への番号の振り方、jq の `group_by(.)` と同じ並べ方、要約の表、レポートの削除）、`weekly-changes`（`gh api` で前回の schedule の run の head を読む）、`veil-check`（`mise exec` で Veil の検査を動かし、出力を行ごとに流してログに残し、要約を書く）、`weekly-issue`（`NEEDS_JSON` を needs の順に読み、`gh issue create` を呼ぶ） |
| 入口 | 4つの `run:`。どれも `cargo xtask <命令>` の1行 |

Trivy のルールの ID は、文字列のまま判断のライブラリに渡さず、xtask が番号を振って渡します（`workflow::trigger` の文字列の番号と同じ仕組み）。jq が同じグループにまとめる ID には同じ番号を振り、表の行の並びは jq の `group_by(.)` の並び（`null`、`false`、`true`、数、文字列の順で、文字列はバイト順）にします。xtask が読むのはルールの ID と `.Status` だけで、秘密の値や該当行（`Match`、`Code`）は使わず、利用者に見せる文にも入れません。JSON を読めないときの文も、ファイルの名前と読めなくなったバイトの位置だけを書きます。

参照モデルの仕様は `models/tooling/security_weekly.qnt`（blob SHA `e81db700cf1c15c529b8749af07ef7667934c346`）で、18の不変条件の論理積 `securityWeeklyInvariant` を `quint verify --max-steps 1` で検査します（`cargo xtask verify-model`）。MBT の driver は `crates/fraktory-tool-decision/tests/security_weekly_mbt.rs`、Lean のカーネルが確かめた証明は `verification/lean/FraktoryVerification/Tooling/SecurityWeekly.lean` にあります。不変条件と定理の対応は [testing.md](testing.md) と [lean-verification.md](lean-verification.md) にあります。

### 移した run: と、移さなかった run:

| workflow | 段 | 扱い |
| --- | --- | --- |
| `security.yml` | `Summarize findings` | `cargo xtask trivy-summary` に移した |
| `verification-weekly.yml` | `Compare main with the previous scheduled run`（`changes`） | `cargo xtask weekly-changes` に移した |
| `verification-weekly.yml` | `Run Veil full-state check`（`veil`） | `cargo xtask veil-check` に移した |
| `verification-weekly.yml` | `Open an issue`（`report`） | `cargo xtask weekly-issue` に移した |
| `verification-weekly.yml` | `Resolve Quint version`、`Install elan and Lean v4.35.0 for Veil`、`Free disk space` | 移さない。道具の版の取得、elan の導入、ディスクの片付けで、判断を持たない |
| `verification-weekly.yml` | `mise run` と `mise exec -- quint verify` の各段 | 移さない。呼び出しだけ |
| `security.yml` | `Run Trivy` | 移さない。`uses:` の action で、`run:` ではない |

`changes` と `report` のジョブは、xtask を動かすので checkout し、読むために `contents: read` を持つようにしました。`security.yml` と `veil` のジョブは、もともと checkout していました。xtask は外部の crate に依存しないので、キャッシュの無いランナーでもビルドは十数秒で終わります。移す前と後の run で、`changes` の比べる段は0秒から10秒に、`Summarize findings` の段は0秒から10〜15秒に延びました。

### 移すときに変えたこと

判断の規則と、起動条件、検査の対象は変えていません。次の点だけ、前と出力や止まり方が変わりえます。

- `trivy-summary`：レポートを JSON として読めないときと、結果の形が jq の読み方で失敗するとき（`.Results[]` の要素が object でも null でもないときなど）は、前の jq の終了コード（2 か 5）ではなく 1 で終わります。どちらも要約を書かずに失敗します。UTF-8 でないレポートと、1つのファイルに JSON の値が2つ以上あるレポートも失敗にします（jq は前者を置き換え文字で読み、後者を値ごとに読みます）。数えるルールの ID が配列か object のときも失敗にします（jq は JSON の形で表に書きます）。Trivy の ID はどれも文字列なので、今の結果は変わりません。空白だけのレポートは、jq と同じく結果の無いレポートとして読み、「検出なし」にします。
- `weekly-changes`：今のコミットを `$GITHUB_SHA` の環境変数ではなく引数で受けます。`GITHUB_REPOSITORY` が無ければ、`gh` を呼ぶ前に失敗します（前の段は `repos//actions/...` を問い合わせていました）。GitHub Actions では必ずあります。
- `veil-check`：`$RUNNER_TEMP/veil-check.log` と `$RUNNER_TEMP/veil-build-end.txt` を書かなくなりました。どちらも後の段で読んでいませんでした。ログは xtask の中に持ちます。所要時間は、前と同じく epoch の秒の差で、チェッカー起動の行が出ずに終わったとき（前と同じ）に加え、i64 に収まらない差も `n/a` にします（bash の算術は、あふれると符号つき64ビットの範囲で折り返します。epoch の秒の差があふれることはありません）。`mise` を起動できないときは、bash と同じく終了コード 127 で要約を書きます。前の段と同じく、改行で終わらない最後の行と NUL のバイトは、表示にもログにも入れません。
- `weekly-issue`：`NEEDS_JSON` が object でなければ失敗にします（jq の `to_entries` は配列も読みます）。GitHub は object を渡します。
- 4つの段は、xtask をビルドしてから判断を始めます。ビルドが失敗すると段は失敗し、`Summarize findings` ではレポートが消されずに残ります。レポートは使い捨てのランナーの `$RUNNER_TEMP` にあり、ジョブが終われば消えます。

### 移行の前と後の比較

`security.yml` は pull_request の run で比べました。どちらの run も、2つのスキャン（vulnerabilities と secrets）のジョブと `Summarize findings` の段が success です。

| run | コミット | vulnerabilities | secrets |
| --- | --- | --- | --- |
| 移す前（run 47919291819） | 8230de2（`security.yml` は main の 77b3c59 と同じ） | success | success |
| 移した後（run 47922782528） | f6d0727 | success | success |

要約（`$GITHUB_STEP_SUMMARY`）は GitHub の API で読めません。そこで、`Summarize findings` の後で要約を表示するだけの一時ブランチを、移す前と後に1本ずつ作り、`workflow_dispatch` で比べました（移す前は main の 77b3c59 に表示を足した run 47922955974、移した後は f6d0727 に表示を足した run 47922962101。どちらのブランチも確かめた後に消しました）。2つのスキャンとも、要約は `## Trivy (secrets)` か `## Trivy (vulnerabilities)` と `検出なし` で、前と後で同じでした。検出ありの場合は、`xtask/tests/security_weekly.rs` が前の jq の段と同じ入力で比べます（下の「テスト」）。pull_request の run そのものの要約は読めないので、要約の文の比較は、この一時ブランチの run と照合のテストに頼っています。

`verification-weekly.yml` は、PR #74 と同じく `gh workflow run verification-weekly.yml --ref <ブランチ>` で比べました。

| ジョブ | 移す前（main の 77b3c59、run 47919041107） | 移した後（c01d907、run 47924676829） |
| --- | --- | --- |
| `Detect changes on main` | success | success |
| `Veil full-state check` | success | success |
| `Deep Quint checks` | failure | failure |
| `Lean from scratch` | success | success |
| `Quint model mutations` | skipped | skipped |
| `Required CI`（Aislop、Rust and Quint、Lean proofs、Quint model mutations） | success | success |
| `Open an issue on failure` | skipped | skipped |

`Deep Quint checks` は、前も後も `Bounded Quint verification of mutate_model` の段（#73 で足した `quint verify --max-steps 5 --invariant mutateModelInvariant`）で Apalache の Java ヒープが尽きて落ちました（`java.lang.OutOfMemoryError: Java heap space`）。移していない段の、もとからある失敗なので、#93 に分けました。

Veil の要約は、到達状態数 `3360`、終了コード `0`、文の形が前と後で同じでした。移す前の run は空のキャッシュ、移した後の run はキャッシュヒットだったので、移す前の run の Veil のジョブだけを流し直して（run 47919041107 の2回目）、キャッシュヒット同士でも比べました。違ったのは、コミットと、計測した値（Veil 報告の 84ms と 136ms、探索本体の 31ms と 60ms）だけです。所要時間は、合計とワークスペースの構築がどちらも 1s、チェッカーが 0s でした。

### テスト

`xtask/tests/security_weekly.rs` は、移す前の4つの `run:`（main の 77b3c59）を GitHub Actions と同じ `bash --noprofile --norc -eo pipefail` で動かし、同じ入力で新しい命令と比べます。`gh` と `mise` はスタブで、issue は立てません。

- `trivy-summary`：無いレポート、空のレポート、空白だけのレポート、`.Results` の無いレポート、`.Results` が null のレポート、検出なし、FAIL でない設定の誤りだけ、3つの区分の検出が混ざり ID が並んでいないレポート、`.Results` が object で ID が真偽値、数、null、大小の違う文字列、空の文字列のレポート、同じキーが2回あるレポート、実際の Trivy の検出に近いレポート（小数と指数と負の数、`\u` のエスケープとサロゲートペア、`\/`、日本語の説明を含む）、JSON でないレポート、秘密の値を含む JSON でないレポート、秘密の値がそのまま並ぶ形の違うレポート、形の違うレポート3つの17通りです。標準出力、`$GITHUB_STEP_SUMMARY`、終了コード、レポートが消えることを比べ、秘密の値（`Match` と `Code` に入れた値）が、読めないレポートの場合も含めて、どの出力にも出ないことを確かめます。
- `weekly-changes`：workflow_dispatch と push（`gh` を呼ばない）、schedule で前回の head が同じ、違う、無い、今のコミットも空、`gh` の失敗の7通りです。workflow_dispatch では通らない schedule の道をここで確かめます。
- `veil-check`：`mise` のスタブが、渡された `bash -c` の命令をそのまま動かし、`quint` のスタブがログを出します。通る検査、標準エラーへの出力を含む違反、チェッカーの起動の行も数も無いログ、改行で終わらない最後の行、NUL のバイト、空のログ（終了コード 137）の6通りです。時計で決まる秒の数だけを伏せて、表示と要約と終了コードを比べます。
- `weekly-issue`：needs の並びがアルファベット順でない結果、全部が失敗、どれも失敗でない、`gh` の失敗、JSON でない、ジョブが object でないの6通りです。`gh issue create` に渡した引数（題の日付、本文の改行を含む）を比べます。schedule でしか通らない issue の作成の道を、ここで確かめます。

### 判断をわざと崩したときの結果

1か所ずつ崩し、手元の `cargo test --no-fail-fast` と Lean の検査（`mise run verify-lean generate` の後の `lake build`）の結果を確かめました。崩し1は、一時的な PR #92 でも CI の結果を確かめ、確かめた後に閉じました。CI は最初に落ちた段で止まるので、`Rust and Quint` は `Workspace tests` の proptest 4件で、`Lean proofs` は `counted_spec` で落ちました（run 47924984508）。

| 崩し方 | proptest と例のテスト | MBT | xtask の照合のテスト | Lean |
| --- | --- | --- | --- | --- |
| 1. `Finding::counted` で、設定の誤りを Status に関係なく数える | `a_misconfiguration_counts_only_when_its_status_is_fail`、`the_verdict_follows_the_report_and_the_counted_findings`、`a_finding_counts_as_the_reference_says`、`the_verdict_and_the_counts_match_the_reference` | `security_weekly_matches_model` が `Specification and implementation states diverge`（`QUINT_SEED=42`） | `the_trivy_summary_matches_the_former_jq`（`misconfigurations that pass`）、`the_trivy_table_lists_the_counted_ids_in_order` | `SecurityWeekly.lean` の `counted_spec` |
| 2. `weekly::decide` で、前回の run が無い（空の）ときも Unchanged にする | `only_a_scheduled_run_reads_the_previous_run`、`the_changes_decision_matches_the_reference` | `security_weekly_matches_model`（`QUINT_SEED=42`） | `the_changes_decision_matches_the_former_script` | `SecurityWeekly.lean` の `changesSameHeadSkips`、`changesSkipNeedsSameHead` |
| 3. `weekly::last_number` で、最後ではなく最初の一致を読む | `the_veil_log_gives_the_last_numbers`、`the_numbers_of_the_log_are_the_last_matches` | `security_weekly_matches_model`（`QUINT_SEED=42`） | `the_veil_summary_matches_the_former_script` | 証明の性質としては捕まえない。Lean は読んだ範囲が数字の並びであることまでを示し、最後の一致であることは示さない。`last_number_loop_spec` の証明の手順は、ループの形が変わったので通らなくなった |

## Spark での PR 前の Rust 検査（heavy-queue-remote-check）

手元の Mac の `heavy-queue` の待ちを減らすため、PR 前の Rust の検査（Phase 1）を `heavy-queue-remote-check` で DGX Spark の使い捨てコンテナに流せます。3つの層に従い、入口は `mise.toml` の `check` タスク（`run = "cargo xtask check"`）、実行は `xtask/src/check.rs`、判断は `crates/fraktory-tool-decision/src/local_gate/`、Spark 側の設定は `.heavy-queue/remote-check.toml`（`command = "cargo xtask check --phase1"`、`image = "fraktor-rs"`）に置きます。

### 流し方と動き

```sh
mise run check
# または
cargo xtask check [--priority <kind>:#<issue>]
```

- 手元の Mac に `heavy-queue-remote-check` があり、`HQRC_LOCAL=1` も `CI` も付いていないときは、`cargo xtask check` が `heavy-queue-remote-check` を呼びます。外側から Mac の `heavy-queue run` で包む必要はありません（Spark 専用の別の列で待ち、Mac の列の枠を取りません）。
- Spark のコンテナの中（および Spark が使えず Mac に戻ったとき）は、`heavy-queue-remote-check` が `HQRC_LOCAL=1` を付けて `cargo xtask check` を呼びます。`heavy-queue-remote-check` が無い Mac や、手で `HQRC_LOCAL=1` を付けて `heavy-queue` の枠の外から呼んだときは、`cargo xtask check` 自身が `heavy-queue run --` を通して Mac の通常の札を取ります（すでに `HEAVY_QUEUE_HELD` で親の枠にいるとき・`CI`・`heavy-queue` の無い Spark コンテナの中はそのまま流します）。`--priority <kind>:#<issue>` は Spark へ送るときも Mac の `heavy-queue` に並ぶときも同じように受け取り、それ以外の引数は終了コード 2 で断ります。
- Spark のコンテナには `HQRC_JOBS`（既定 4）が渡ります。`CARGO_BUILD_JOBS` が未設定なら、`cargo xtask check` は各 `cargo` の実行に `CARGO_BUILD_JOBS=$HQRC_JOBS` を渡して並列数を揃えます。
- `heavy-queue-remote-check` はコミット済みの `HEAD` だけを送ります。`heavy-queue-remote-check`（`c3c74e92` 以降）は、`ssh://git@j5ik2o.github.com/...` のような SSH の Host 別名の `origin` でも、`ssh -G` で接続先が `github.com` と分かれば Spark で流します。作業ツリーに未コミットか未追跡のファイルがあるとき、Spark の台が使えないとき、または GitHub でない `origin` や `ssh -G` が接続先を返さないときは、`~/.local/state/heavy-queue-remote-check/events.log` に理由を残して Mac の `heavy-queue` へ自動で戻ります。

### Spark で流す検査と Mac で流す検査

`fraktor-rs` イメージに入っている道具（Rust 1.100.1、`clippy`、`rustfmt`、Node.js 22、`uv`、`python3`、`git`、`jq`）で動く検査を Spark に載せ、イメージに無い道具が要る検査は Mac の `heavy-queue` に残しています。

| 場所 | 入口 | 検査の中身 |
| --- | --- | --- |
| Spark（`fraktor-rs` イメージ） | `mise run check`（`cargo xtask check`） | `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、Quint を使わないワークスペースのテスト（`cargo test --workspace --locked -- --skip _match_model --skip _matches_model`）、要求の追跡と負の対照（`scripts/trace-requirements.sh`・`scripts/test-trace-requirements.sh`）、Attractor 仕様の節の照合（`scripts/attractor-spec-sections.sh`）、pre-push フック（`scripts/test-pre-push.sh`）、TAKT 生成物（`node scripts/takt-generate.mjs --check`）、`scripts/takt/test-merge-pr.sh`、`scripts/test-mutate-model-changes.sh`、`cargo xtask workflow-triggers` |
| Mac（`heavy-queue run --`） | `mise run syn-check`・`test-syn-check`、`mise run test-model`、`mise run test-takt-gate-base`、`npm run check:aislop` | `syn-check`（イメージに未収録）、Quint を使う MBT テスト（イメージに `quint` が無い）、`mise` を呼ぶ `test-gate-base`、Aislop（Node 24 と `npm ci` が要る） |
| Mac（`heavy-queue run --kind apalache --`） | `mise run verify-model`、`mise run mutate-model` | Apalache を使うモデル検査と変異検査 |
| Mac（`heavy-queue run --kind lean --`） | `mise run verify-lean`、`mise run lean-build`、`mise run quint-lean`、`cargo xtask veil-check <Quint の仕様> <不変条件>` | Charon・Aeneas・Lean の変換と証明検査、`quint-lean` 照合、Veil 全状態検査（`elan` 実体ディレクトリを解決） |

## ローカル形式検証ゲートと Fail Closed（#107 第 1 段）

`cargo xtask check` と `.githooks/pre-push` の判断は、`models/tooling/local_gate.qnt` → `crates/fraktory-tool-decision/src/local_gate/`（`plan`・`mode`・`evidence`）→ `local_gate_mbt.rs` → `verification/lean/FraktoryVerification/Tooling/LocalGate.lean` の 3 層で構成します。

- **ホスト側フェーズ分離オーケストレーション**: ホスト側（`heavy-queue` の札の外）から Phase 1（Spark の `heavy-queue-remote-check` または Mac `heavy-queue run --` の `--phase1`）→ Phase 2（`val invariant` 予約語検査、`check-model`、MBT、`heavy-queue-quint-verify` または `--kind apalache` の `verify-model`）→ Phase 3（`--kind lean` の `quint-lean check`、`verify-lean check-generated`、`lean-build`、`quint-lean itf`）→ Phase 4（`--kind lean` の `veil-check`）→ `formal-evidence` の順に実行します。
- **Fail Closed**: 非 CI のローカル実行で `heavy-queue` や対象フェーズに必要な道具（`quint`・`lake`・`elan`）が不在の場合はスキップや直接実行へフォールバックせず、終了コード 2 で停止します。また `GITHUB_ACTIONS=true` が未設定のまま `CI=1` や内部ガード環境変数（`FRAKTORY_CHECK_QUEUED`・`FRAKTORY_APALACHE_SLOT`・`FRAKTORY_LEAN_SLOT`・空の `FRAKTORY_HEAVY_QUEUE`）を指定した迂回も終了コード 2 で拒否します。
- **`.githooks/pre-push`（案 A）**: 既存の `refs/heads/main` 直接 push 禁止を維持しつつ、feature branch への push 時に `cargo xtask check --pre-push`（`check-model`＋MBT＋`quint-lean check`＋`verify-lean check-generated`＋`formal-evidence` の軽量差分ゲート）を自動実行します。`cargo xtask check` の冒頭でも `.githooks/pre-push` の導入有無を検査し、未導入時は導入ガイド付きで終了コード 2 を返します（GitHub Actions CI と Spark コンテナ内は対象外）。
- **`veil-check` の保護**: `xtask/src/weekly.rs` の `veil-check` は `PATH` または `$HOME/.elan/bin` から `elan` の実体ディレクトリを解決し、ローカルでは `heavy-queue run --kind lean` で包んで実行します（`elan` や `heavy-queue` 不在時は終了コード 2）。
- **`Lean 対象外` の厳格 4 類と明示 allowlist**: 本番 Rust（`crates/*/src/**`・`tools/*/src/**`）の変更に対する `formal-evidence` 検査で自己申告できる分類は `concurrency-async`・`ffi-unsafe-io`・`ci-docs-non-decider`・`thin-delegation-only` の 4 類のみです。`aeneas-unsupported` の自己申告は機械拒否され、真のツールチェーン制約は追跡 issue と代替検証付きで [lean-allowlist.tsv](lean-allowlist.tsv) に登録して管理します。

## CI 必須化と公理監査（#113 第 2 段）

Ruleset `28901583` は変更せず、既存の必須チェック `Fraktory CI Gate` へ以下の検査を Fail Closed で集約します。

- **`lean_changes::relevant` の網羅化**: `crates/<any>/src/**`・`crates/<any>/Cargo.toml`・`tools/<any>/src/**`・`tools/<any>/Cargo.toml`・ルート `Cargo.toml`・`Cargo.lock`・`rust-toolchain.toml`・`docs/lean-allowlist.tsv` を Lean 再検証対象に含め、新規クレートやツール・依存変更の素通りを封じます。
- **`check` ジョブでの必須実行**: `check-qnt-reserved`（全イベント）、`formal-evidence`（`pull_request` では `--since` 基準日時以降の PR 本文、`merge_group` では `pull-requests: read` 権限で `merge_group.base_sha..HEAD` の PR 本文を結合し取得失敗や 0 件＋本番 Rust 変更は exit 2 で Fail Closed）、`mise run check-mutant-definitions`（`cargo xtask mutate-model --check-definitions`、Apalache なしで全 `.mutants.json` の整合と変異後 `quint typecheck` を検証）を `workspace_tests` より前で必須実行します。
- **`lean` ジョブの公理監査と最終番兵ステップ**: `mise run lean-audit`（`cargo xtask lean-audit`、ローカルは `--kind lean` 保護）で全証明モジュールの依存公理を検査し、`sorryAx`・`Lean.ofReduceBool`・`Lean.trustCompiler`・手書き `axiom`・未登録公理を拒否します。`lean` ジョブの出力 `check-result` は `lean-build`・`lean-audit`・`quint-lean itf` の全完了後に置く最終番兵ステップ `lean_gate` の結果へ統合し、いずれの失敗も `Fraktory CI Gate` で捕捉します。

## Apalache 実行の並列化方針（PR #132・#142）

`cargo xtask verify-model` と `cargo xtask mutate-model` の Apalache 並列数は、`crates/fraktory-tool-decision/src/local_gate/mode/parallelism.rs` の `decide_apalache_jobs` で Fail Closed に決定します。

- **GitHub Actions CI 限定（`GITHUB_ACTIONS=true`）**: 既定 3 並列（`DEFAULT_CI_APALACHE_JOBS = 3`、上限 `MAX_CI_APALACHE_JOBS = 3`）で実行します。環境変数 `QUINT_VERIFY_JOBS` で 1〜3 に調整できます。並列実行時は、既存のヒープ指定（`-Xmx` または `-XX:MaxRAMPercentage`）が無い場合に限って既定値 `-Xmx2560m` を付与し、`JVM_ARGS=-Xmx4096m` や `-XX:MaxRAMPercentage` 等の既存設定がある場合はそのまま維持します。
- **ローカル Mac（`GITHUB_ACTIONS != true`）**: 常に 1 並列固定（`Jobs(1)`）で、`heavy-queue run --kind apalache` の単一スロットで直列実行します。`GITHUB_ACTIONS=true` が未設定のまま `CI=1` や内部ガード環境変数を指定した迂回は終了コード 2 で拒否します。

## 現行 CI ワークフロー構成と Wave 1〜7 の強化

`.github/workflows/` の現行ワークフロー群と、Wave 1〜7 で追加・強化した検査は次のとおりです（マージキュー周りの concurrency 分離と `Check resolved threads' fix commits` の運用規則の正本は [docs/github/merge-queue.md](github/merge-queue.md) にあります）。

| ワークフロー | 実行契機 | 必須 | 主な役割と実装 |
| --- | --- | --- | --- |
| `main-pr-ci.yml`（`Main PR CI`） | `pull_request`（`opened`・`synchronize`・`reopened`）、`merge_group` | 必須（`Fraktory CI Gate`） | `ci.yml` を呼び出し、`cargo xtask ci-gate` で必須チェックへ集約（`pull_request` は 6 ジョブ、`merge_group` は `qnt-mutants` を除く 5 ジョブすべて `success` 必須）。`merge_group` は `head_sha`＋`run_attempt` で concurrency 分離、`cancel-in-progress` は `pull_request` の `synchronize` 限定 |
| `ci.yml`（`CI`） | `pull_request`（`main` 以外）、`push`（`main`）、`workflow_call`、`workflow_dispatch` | `main-pr-ci.yml` 経由 | `Rust checks`、`Quint models`、`Veil full-state check`（標本の定数と到達状態の範囲の全状態検査。Lean カーネル証明とは別系統）、`Quint model mutations`、`Aislop`、`Lean proofs` の 6 並列ジョブ。`push: main` は `ci-push-main`（`cancel-in-progress: false`、1-running＋1-pending）で直列化 |
| `review-thread-resolution.yml`（`Review Thread Resolution`） | `pull_request`、`pull_request_review`、`merge_group`、`schedule`（毎日 03:17 JST）、`workflow_dispatch` | 必須（`Check unresolved comments`） | 未解決スレッド評価に加え、`merge_group` 時に `Check resolved threads' fix commits`（`cargo xtask check-thread-fix-commits --repo "$GITHUB_REPOSITORY" --pr "$PR_NUMBER" --require-sha-since 2026-12-09T02:00:00Z`）を実行し、3 ジョブの結果を `cargo xtask merge-group-status` で統合 |
| `merge-group-sweep.yml`（`Merge Group Sweep`、Wave 1 / #117） | `merge_group`（`checks_requested`） | 非必須 | `cargo xtask merge-group-sweep`（判断は `workflow::sweep`）で消滅済み `gh-readonly-queue/...` ブランチの古い `merge_group` 実行を自動キャンセル |
| `security.yml`（`Security`、Wave 2） | `pull_request`、`push`（`main`）、`schedule`（毎日 12:17 JST、`cron: "17 3 * * *"`）、`workflow_dispatch` | 非必須 | 1 ジョブ直列実行（`trivy`、`timeout-minutes: 20`、80% 枠 16 分）で `vulnerabilities`（`vuln,misconfig`）と `secrets` を走査し、`cargo xtask trivy-summary` で一括集計 |
| `ignored-tests.yml`（`Ignored tests`、Wave 3a / #129） | `schedule`（毎日 04:31 JST、`cron: "31 19 * * *"`）、`workflow_dispatch`、`workflow_call` | 非必須 | `reasons` ジョブ（`cargo xtask check-ignored-tests --annotate`）が全 `#[ignore]` の理由・参照 issue 状態・[docs/ignored-tests-allowlist.tsv](ignored-tests-allowlist.tsv) の陳腐化を監査し、`run` ジョブが `cargo test --workspace --locked -- --ignored --nocapture` を全件実行 |
| `requirements-trace-daily.yml`（`Requirements trace daily`、Wave 3b / #133） | `schedule`（毎日 10:17 JST、`cron: "17 1 * * *"`）、`workflow_dispatch` | 非必須 | `main` に対して `cargo xtask requirements-trace-daily` で要求トレーサビリティと Attractor 仕様節照合を実行し、破綻時は自動 issue 起票・更新、回復時は自動クローズ |
| `bug-pr-mbt.yml`（`Bug PR MBT`、Wave 4 / #135） | `pull_request`、`merge_group`、`workflow_dispatch` | 非必須 | `cargo xtask bug-pr-mbt triage` で非バグ PR を早期スキップし、カットオフ（`SHIFT_LEFT_SINCE=2026-12-09T00:00:00Z`）以降のバグ修正 PR は `cargo xtask bug-pr-mbt judge` で shift-left 証跡を検証 |
| `lean-cache-keepalive.yml`（`Lean Cache Keepalive`） | `schedule`（5日ごと 03:23 JST、`cron: "23 18 */5 * *"`）、`workflow_dispatch` | 非必須 | `ci.yml` を `lean-only: true` で呼び出し、`main` の Lean（mathlib・Aeneas）依存キャッシュが 7 日失効するのを防ぐ |
| `verification-weekly.yml`（`Verification Weekly`） | `schedule`（毎週月曜 02:41 JST、`cron: "41 17 * * 0"` / UTC 日曜 17:41）、`workflow_dispatch` | 非必須 | `schedule` では前回実行から `main` が進んだ場合のみランダム種 MBT・Veil 全状態検査・変異検査・キャッシュなし Lean 検証を実行。`workflow_dispatch` 手動実行では `main` の更新有無にかかわらず深い検査（`required` ジョブ経由の必須 CI と変異検査を含む）を実行する。自動 issue 起票（`report` ジョブ）は `schedule` 実行限定で、`workflow_dispatch` 手動実行の失敗では issue を作成しないため実行結果で直接確認する |
| `cargo-deny.yml`（`Cargo Deny`、#175） | `pull_request`（`**/Cargo.toml`・`Cargo.lock`・`deny.toml`・ワークフロー自身を変えたときだけ）、`schedule`（毎日 05:47 JST、`cron: "47 20 * * *"`）、`workflow_dispatch` | 非必須 | `mise run deny`（cargo-deny 0.20.2）で依存のライセンス・既知の脆弱性・禁止するクレート・取得元を検査する。判断のロジックは持たず、設定は `deny.toml` にある。`merge_group` と `push` では起動しない（[license-policy.md](license-policy.md)） |
| `scanoss.yml`（`SCANOSS`、#175、#178） | `workflow_dispatch` だけ。外部（公開の OSSKB）への送信なので、メンテナが指示したときだけ起動する。`schedule` と `pull_request` は、オーナーの決定（2026-12-13）で入れていない | 非必須 | `scanoss/gha-code-scan`（`policies: copyleft`）でソースの指紋を公開の OSSKB と突き合わせ、コピーレフトに当たる一致を見つける（[license-policy.md](license-policy.md)） |

### `ci.yml` の追加検査・並列分離と手動実行（Wave 6〜7 / Issue #154）

- **並列ジョブ分離（`Rust checks` / `Quint models` / `Veil full-state check`）**: `check`（`Rust checks`、`timeout-minutes: 18`、80% 枠 14.4 分）から Quint モデル検査系（`verify-model`・`check-qnt-reserved`・`check-mutant-definitions`）を独立並列ジョブ `quint`（`Quint models`、`timeout-minutes: 15`、80% 枠 12 分）へ分離し、さらに `veil`（`Veil full-state check`、`timeout-minutes: 35`、80% 枠 28 分）を必須ジョブとして並列実行します。`Swatinem/rust-cache@v2` は `v1-check`・`v1-quint`・`v1-veil`・`v1-qnt-mutants` の `prefix-key` で衝突を防ぎます。
- **Veil 必須化と表記規則（12/07 規則）**: `veil` ジョブはワークフローレベルの `paths:` を使わず、ジョブ内で `cargo xtask veil-changes`（純粋判定は `workflow::veil_changes`）を実行します。`push`・`workflow_dispatch`・base 不明時は Fail Closed で実行し、`pull_request`・`merge_group` で対象外変更のときだけスキップして exit 0（`outputs.check-result=success`、`skipped` 防止）で閉じます。Veil の検査は「標本の定数と到達状態の範囲の全状態検査（Veil）」であり、信頼の前提・定数範囲・部分演算の注意を保ち、Lean カーネル証明とは厳格に区別します。
- **`no_std` クロスビルド検査**: `check` ジョブ内の `Cargo check (no_std, thumbv7em-none-eabi)` で `RUSTFLAGS=-D warnings` を付け、`fraktory-domain`・`fraktory-tool-decision`・`quint-lean` の `--target thumbv7em-none-eabi --no-default-features` ビルドを検証します（実行には `jobs=all` または `jobs=check` が必要です）。
- **`syn-check:` 抑制コメント禁止と base 差分検査**: `check` ジョブ内の `Syn-check suppression and base guard`（`cargo xtask syn-check-guard`）が `crates/` 配下の `syn-check:` 抑制コメントを禁止し、現行の `scripts/syn-check.sh` と base コミットの `scripts/syn-check.sh` の両方で `crates/` を検査します（`pull_request`・`merge_group`・`push`・`workflow_dispatch` の 4 イベント対応）。
- **80% 時間枠マージン警告（全 6 ジョブ展開）**: `Check job time margin (80% budget)`（`cargo xtask ci-time-margin`）を `check`・`quint`・`veil`・`qnt-mutants`・`aislop`・`lean` の全 6 ジョブへ展開し、各ジョブの経過時間が `timeout-minutes` の 80% を超えた場合に非ブロッキングの `::warning::` を出します。
- **Lean 失敗時の診断ログ artifact**: `lean` ジョブでは `quint-lean check`・`check-generated`・`lean-build`・`lean-audit`・`quint-lean itf` の出力を `$RUNNER_TEMP/lean-diagnostics/*.log` へ保存し、`if: failure()` 時に同ファイル群のみを 7 日保持（`retention-days: 7`）の artifact としてアップロードします（環境変数・トークン・機密ファイルは含めません）。
- **`merge_group` の第 1 親検証**: `Verify merge group head`（`cargo xtask ci-checkout merge-group`）は `merge_group.head_sha` の一致に加え、`merge_group.base_sha` が `HEAD` の第 1 親系列上にあることを検証します。
- **`pull_request` のテストマージ検証**: `Verify pull request test merge parents`（`cargo xtask ci-checkout pull-request`）は、checkout の親がちょうど 2 つで、第 2 親が `pull_request.head.sha` と一致することに加え、第 1 親が `pull_request.base.sha` と同じか、そこから第 1 親系列を進んだ `main` 上のコミットであることを検証します（#108）。`main` が進んだ直後は、イベントの `pull_request.base.sha` が古いまま、GitHub が新しい `main` に重ねたテストマージを作るためです。`pull_request.base.sha` が `HEAD` の第 1 親系列（`git rev-list --first-parent --skip=1 HEAD`）にあり、第 1 親が `main` の第 1 親系列（`git rev-list --first-parent refs/remotes/origin/main`）にあるときだけ通します。古い `main` に重ねたもの、`main` に無い枝に重ねたものは通しません。`refs/remotes/origin/main` を読めないときは失敗します（`actions/checkout` の `fetch-depth: 0` が `+refs/heads/*:refs/remotes/origin/*` を取得します）。通したときはテストマージの第 1 親を `outputs.base` に書き、`syn-check-guard` と `formal-evidence` はイベントの base ではなくこれと比べます（#173）。イベントの base が古いと、`main` の前進分がこの PR の差分に混ざり、偽の失敗をするためです。`main` 以外の枝への PR ではテストマージを確かめず、イベントの base を書きます（`pull_request_base`）。
- **`workflow_dispatch` の入力**: `inputs.jobs`（`all`・`check`・`quint`・`veil`・`aislop`・`lean`・`qnt-mutants`）で単一ジョブのみを手動実行でき、`inputs.syn-check-base` で `syn-check-guard` の基準コミットを指定できます（空なら base 比較をスキップ）。`no_std` クロスビルド検査と `syn-check-base` 比較はいずれも `check` ジョブ限定のため、実行には `jobs=all` または `jobs=check` が必要です。
