# 開発のツールの組み方

`tools/` と `scripts/` のツールの判断にバグがあると、開発が止まります。fraktor-rs では、シェルや Node で書いたツールの判断がたびたびバグり、テストでも拾い切れませんでした。fraktory では、ツールの処理を Rust に寄せ、判断の部分を入出力を持たない純粋なライブラリに分けて、プロパティベーステストと Aeneas（Lean）の証明の対象にします。

最初に移したのは、TAKT のマージ工程（`scripts/takt/merge-pr.sh`）のマージの判断です（#46）。間違えたときの被害が一番大きく、実際に「Check unresolved comments を見ていなかった」見落としがありました。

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

判断がまだ観測していないものだけを求めることは Lean で証明しているので（`decide_observe_spec`）、このループは観測の項目の数（8回）以内で止まります。

## マージの判断で証明している性質

証明は `verification/lean/FraktoryVerification/Tooling/MergePr.lean` にあります。一覧は [lean-verification.md](lean-verification.md) の「証明している性質」にあります。proptest（`crates/fraktory-tool-decision/tests/merge_pr.rs`）は、同じ性質を同じ形で確かめます。

証明の外で守っている性質は次のとおりです。どれも gh、git、GitHub の振る舞いに頼るので、`gh` のスタブを使う統合テスト（`scripts/takt/test-merge-pr.sh` と `xtask/tests/merge_pr.rs`）で確かめます。

| 性質 | 守っている場所 |
| --- | --- |
| `decide` が求めた HEAD を、そのまま `gh pr merge --match-head-commit` に渡す | xtask。統合テストで、`gh pr merge` に渡った SHA が PR の HEAD であることを確かめる |
| `--match-head-commit` で固定した HEAD と違う HEAD を GitHub がマージしない | GitHub |
| 観測の読み方（`gh pr checks` の bucket の集め方、スレッドの数え方、再評価の実行の特定と待ち方、再評価の後のコメントとレビューの数え方、マージの後の状態の読み方） | xtask。統合テスト |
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

判断のロジックは、Quint のモデルを先に書き、MBT、Lean の証明の順に進めます。Lean の定理は、Quint の不変条件に対応させます。merge-pr（#50）はこの順番を決める前に作ったので、Quint のモデルを持っていません。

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
