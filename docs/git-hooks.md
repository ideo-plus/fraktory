# main への直接 push を止める pre-push フック

fraktory は非公開リポジトリで、ideo-plus は GitHub の Free プランのため、`main` を GitHub 側で保護できません。`main` への変更は PR を通す運用で守り、手元からの誤った直接 push を pre-push フックで止めます。PR のマージは `gh pr merge` などで GitHub の API を通すので、このフックの影響を受けません。

## 止めるものと通すもの

`.githooks/pre-push` は、push 先の ref が `refs/heads/main` のときに push を止めます。リモートの名前は問いません。

- 止める: `git push origin main`、`git push origin HEAD:main`、`git push --force origin main`、`git push origin +HEAD:main`、`git push origin :main`（削除）、`git push --all origin`、upstream が `main` のブランチでの `git push`。`--dry-run` を付けても止まります。
- 通す: 作業ブランチ、`main-foo` や `feature/main` のように名前に main を含むだけのブランチ、タグ、作業ブランチの削除。

## 有効にする

クローンごとに一度、リポジトリのルートで次を実行します。

```sh
mise trust
mise run install-hooks
```

`install-hooks` はフックを共有の hooks ディレクトリ（`git rev-parse --git-common-dir` の下の `hooks`）に写します。このディレクトリはクローンのすべての git worktree から使われるので、あとから作った worktree や、`.githooks` が入る前のブランチの worktree でも効きます。

`core.hooksPath=.githooks` を設定する方法は採りませんでした。設定は worktree の間で共有されますが、相対パスは worktree ごとのチェックアウトから探すため、`.githooks` の無いブランチの worktree では main への push が通ってしまいました。そのため `core.hooksPath` が設定されていると、`install-hooks` は何も入れずに止まります。

写したフックはリポジトリの `.githooks/pre-push` と自動では揃いません。`.githooks/pre-push` が変わったら、もう一度 `mise run install-hooks` を実行します。

## 意図して main に push する

環境変数 `FRAKTORY_ALLOW_PUSH_TO_MAIN=1` を付けると、フックは何も止めません。

```sh
FRAKTORY_ALLOW_PUSH_TO_MAIN=1 git push origin main
```

`git push --no-verify` でも pre-push フックを飛ばせます。

## フックを確かめる

```sh
mise run test-hooks
```

一時的な bare リポジトリを相手に実際に push し、止めるべき push が止まり、通すべき push が通ることを確かめます。GitHub Actions の CI でも同じスクリプトを実行します。
