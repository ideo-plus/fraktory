# エージェント向けの規則

## 重い処理は heavy-queue で順番に流す

この Mac では、重い処理を `heavy-queue` に渡し、マシン全体の順番待ちに並べて動かします。

- 重い処理は、すべて `/Users/j5ik2o/.local/bin/heavy-queue run -- <コマンド>` で包みます。cargo のビルドと試験、clippy を動かす aislop、Quint、Lean の lake・Charon・Aeneas、計測、ベンチ、Docker のビルドなどがこれに当たります。
- 計測とベンチには `--exclusive` を付けます。ほかに何も走っていないときに単独で動きます。
- 重い処理を列の外で、裏で流しっぱなしにしません。
- 列の状態は `/Users/j5ik2o/.local/bin/heavy-queue status` で見ます。同時数の上限の設定ファイルには触りません。
- 入れ子にしません。`heavy-queue run` の中から `heavy-queue run` や `heavy-queue-remote-check` を呼ぶと、自分が持っている枠が空くのを待って止まります。
- 自分で起こした処理は、PID を指定して止めます。パターンで止めると、ほかのエージェントの処理まで止めてしまいます。
- CI（GitHub Actions）の中では heavy-queue を使いません。

例外が2つあります。

1つ目は、ビルドを伴わない Lean の証明ファイル1つの検査（`lake env lean <ファイル>`）です。次の4つの条件を守れば、列の外で流してかまいません。

- 1つのワーカーが同時に流すのは1本までにする。
- 新しいビルドを起こさない。依存のビルドが始まったら止めて、列に戻す。
- 最初の1回で所要時間と最大メモリを測り、2分か4GB を超えたら列に戻す。
- 流す前に、5分の load average が35未満であることを確かめる。

2つ目は、`scripts/takt/merge-pr.sh` の入口で xtask をビルドする部分です。ここは heavy-queue で包みません。理由は [docs/tooling.md](docs/tooling.md) にあります。

## ほかの規則のありか

規則の中身は次の文書にあります。ここには写しません。

- [docs/tooling.md](docs/tooling.md): `tools/` と `scripts/` のツールの組み方と、merge-pr の移行の記録
- [docs/syn-check.md](docs/syn-check.md): syn-check で `crates` の Rust のコードに守らせる規則
- [docs/requirements/README.md](docs/requirements/README.md): 要求の書き方と、タグによる追跡の検査
- [docs/lean-verification.md](docs/lean-verification.md): Charon と Aeneas で Lean に変換して証明する手順
- [docs/testing.md](docs/testing.md): Quint Connect を使ったテストの準備と実行
- [docs/git-hooks.md](docs/git-hooks.md): `main` への直接 push を止める pre-push フック
- [docs/takt/README.md](docs/takt/README.md): TAKT の workflow の置き場所とマージの工程
