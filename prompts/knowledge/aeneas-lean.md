# Aeneas と Lean による証明

Rust のコードを Charon で LLBC に、Aeneas で Lean に変換し、変換結果について Lean で証明を書く。MBT が実行例をモデルと照合するのに対し、こちらはすべての入力で性質が成り立つことを示す。手順と道具の版は `docs/lean-verification.md` にある。

## コマンド

| コマンド | すること |
|----------|----------|
| `mise run verify-lean` | Lean のファイルを生成し直してから証明を検査する |
| `mise run verify-lean check-generated` | 生成し直し、コミット済みのファイルと違えば失敗する |
| `mise run lean-build` | コミット済みの生成ファイルと証明を検査する |

検証の対象の crate は `scripts/verify-lean.sh` の `translate` の行で決まり、`fraktory-domain` と `fraktory-tool-decision`（ツールの判断のライブラリ。`docs/tooling.md`）を対象にする。変換するのは、同じスクリプトの `domain_start_from` と `tool_decision_start_from` に並べた証明の対象の関数と、そこから辿れるものだけ（`fraktory-domain` の crate 全体の生成物は Lean でビルドできない。理由は `docs/lean-verification.md` の「適用範囲の制約」）。

## 書き方

- 生成したファイル（`verification/lean/FraktoryVerification/Generated/`）は手で編集しない。Rust を変えたら生成し直してコミットする。
- 証明は、パニックしないこと（Aeneas の `ok` を返すこと）と、不変条件を保つことを分けて書く。
- 証明が実装の誤りを捕まえることを、条件を1か所壊した版で確かめる。壊した版でも通る証明は、何も守っていない。
- `sorry` を残さない。`lake build --wfail` が失敗にする。

## 変換できないもの

Charon と Aeneas は、トレイトオブジェクト、一部のイテレーター、文字列の高水準の操作を変換できないことがある。変換できない関数は、変換できる小さな関数に分けて証明し、分けた理由を設計ファイルに書く。NodeId のような文字列の型は、変換できるかを先に試し、結果を記録する。
