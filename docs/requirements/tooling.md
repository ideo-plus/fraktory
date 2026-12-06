# 開発のツールの要求

開発のツールの判断のうち、純粋なライブラリ（`crates/fraktory-tool-decision`）に移したものの要求です。ツールの組み方は [tooling.md](../tooling.md) にあります。

## マージの判断（merge-pr）

TAKT の workflow `fraktory-merge` のマージ工程は、`scripts/takt/merge-pr.sh` から `cargo xtask merge-pr` を呼びます。判断は `fraktory_tool_decision::merge_pr::decide` が行い、xtask はそれが求めるものを GitHub と git から読んで渡すだけです。

### マージに進む条件

`req~tool-merge-pr-merge-gate~1`

マージの判断は、PR が OPEN で、番号を渡さないときは PR の HEAD が手元の HEAD と一致し、必須のチェック（Fraktory CI Gate と Check unresolved comments）がどちらも成功し、レビュースレッドが 100 件以下で未解決が 0 件で、再評価の実行が success で終わって作成時刻を読め、その後のコメントやレビューが 0 件のときに限って、マージを求め、SUCCESS か PARTIAL_SUCCESS を返さなければならない。

- 出典: `scripts/takt/merge-pr.sh` の冒頭の約束、issue #46
- EARS の型: 常時
- 補足: `--dry-run` は、同じ条件で、マージせずに SUCCESS を返す。それ以外の SUCCESS は、マージを確かめたとき（`--auto` でマージされたか、通常のマージの後に MERGED を読んだとき）だけ返す。

Needs: impl, utest, lean

### HEAD の固定

`req~tool-merge-pr-head-pin~1`

マージの判断は、マージを求めるとき、固定する HEAD として、読んだ PR の HEAD を渡さなければならない。

- 出典: `scripts/takt/merge-pr.sh` の冒頭の約束（読んだ PR の HEAD に固定してマージする）
- EARS の型: 常時
- 補足: xtask は、渡された HEAD をそのまま `gh pr merge --match-head-commit` に渡す。この受け渡しは xtask の統合テスト（`xtask/tests/merge_pr.rs`）と `scripts/takt/test-merge-pr.sh` で確かめる。

Needs: impl, utest, lean

### 待つ条件

`req~tool-merge-pr-retry~1`

PR が OPEN で HEAD の確認を通り、必須のチェックのどれかが終わっておらず、失敗したチェックが無いならば、マージの判断は、RETRY を返さなければならない。

- 出典: `scripts/takt/merge-pr.sh` の冒頭の約束
- EARS の型: 望まない振る舞い
- 補足: チェックは Fraktory CI Gate から順に見る。Gate が終わっていなければ、Check unresolved comments に関係なく RETRY を返す。Gate が失敗していれば、Check unresolved comments が終わっていなくても FAIL を返す。

Needs: impl, utest, lean

### 止まることと panic しないこと

`req~tool-merge-pr-total~1`

マージの判断は、どの入力でも panic せずに結果を返し、まだ観測していないものだけを求めなければならない。

- 出典: issue #46
- EARS の型: 常時
- 補足: 呼び出し側は、求められたものを1つずつ観測して埋めるので、判断を求める回数は観測の項目の数（8）を超えない。必須のチェックの実行ごとの bucket の要約（`CheckState::of`）と、理由ごとの結果の語（`Reason::outcome`）も、この要求に含める。

Needs: impl, utest, lean
