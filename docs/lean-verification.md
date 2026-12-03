# Aeneas と Lean による形式検証

Rust のコードを [Charon](https://github.com/AeneasVerif/charon) と [Aeneas](https://github.com/AeneasVerif/aeneas) で Lean に変換し、変換結果について Lean で証明を書いて検査します。Quint Connect によるモデルベーステスト（[testing.md](testing.md)）が実行例をモデルと照合するのに対し、こちらはすべての入力について性質が成り立つことを示します。

## 検証対象はダミーです

`crates/fraktory-verification-smoke` の上限つきカウンター `BoundedCounter` は、`fraktory-core` に検証できる型ができるまでのダミーの検証対象です。製品のコードではありません。`fraktory-core` の公開 API を変えずに変換と証明の流れを確かめるため、別の crate（`publish = false`）に置いています。本体の型ができたら検証対象をそちらへ移し、この crate は削除します。

検証対象をテストのコードに置く案は採りませんでした。固定している Charon 0.1.332 にはテストのコードだけを変換するオプション（`--test`）がありません。`charon cargo -- --lib --tests` で試したところ、結合テストが使う `quint_connect` や `serde` まで変換対象に入り、LLBC が約33万行になりました。

## 構成

- `crates/fraktory-verification-smoke/src/lib.rs` は、変換する Rust のコードです。
- `verification/lean/` は Lean のプロジェクトです。`lakefile.toml` で Aeneas の Lean ライブラリを、`lake-manifest.json` で mathlib などの依存をコミット単位で固定しています。
- `verification/lean/FraktoryVerification/Generated/` には、Aeneas が生成した Lean のファイルを置きます。証明がどのコードについてのものかをレビューで読めるように、生成したファイルもコミットします。手で編集してはいけません。
- `verification/lean/FraktoryVerification/Smoke.lean` は、生成されたコードについての証明です。
- `scripts/verify-lean.sh` は、変換から証明の検査までを流すスクリプトです。

## 準備と実行

リポジトリのルートで次を実行します。

```sh
mise trust
mise run verify-lean
```

`verify-lean` は Lean のファイルを生成し直してから証明を検査します。Rust のコードを変えたら、生成し直されたファイルもコミットします。用途に合わせて、次の形でも実行できます。

| コマンド | すること |
| --- | --- |
| `mise run verify-lean generate` | Lean のファイルを生成し直すだけ |
| `mise run verify-lean check-generated` | 生成し直し、コミット済みのファイルと違えば失敗する |
| `mise run lean-build` | コミット済みの生成ファイルと証明を検査する（Aeneas と Rust の nightly は使わない） |
| `mise run lean-build --no-cache` | Aeneas の Lean ライブラリもビルド済みのものを使わずにビルドして検査する |

初回は次のものを取得するので時間がかかります。2回目以降は、手元の macOS（Apple Silicon）で十数秒で終わりました。

- Aeneas のリリース（Charon を同梱）と Lean 4.36.0 です。`mise.toml` の `verify-lean` タスクと `lean-build` タスクで固定しています。タスクだけが使う道具として指定しているため、`mise install` や必須の CI では取得しません。
- Charon が使う Rust の nightly ツールチェーン（`nightly-2026-11-25` と `rustc-dev` などのコンポーネント）です。版は `charon toolchain-version` から決まり、スクリプトが `rustup` で入れます。
- mathlib のビルド済みファイルです。`lake exe cache get` で `~/.cache/mathlib` に取得します（約460MB）。`verification/lean/.lake` は展開後に約8GBになります。
- Aeneas の Lean ライブラリのビルド済みファイルです。Aeneas のリリースに含まれるものを `lake build --try-cache` で取得します。

スクリプトは次の順に進み、どこかで失敗すれば0以外で終わります。

1. 実行環境の Lean、`verification/lean/lean-toolchain`、Aeneas が想定する Lean の版が一致することと、`mise.toml` の Aeneas と `lakefile.toml` の Aeneas が同じコミットであることを確かめます。
2. Charon で crate を LLBC に変換します。生成物は `target/charon` に置き、普段の `target` とは分けます。
3. Aeneas で LLBC を Lean に変換します。`-abort-on-error` を付けているので、変換できない箇所があれば止まります。
4. `lake build --try-cache --wfail` で証明を検査します。証明が通らない場合や、`sorry` が残っている場合は失敗します。

### Rust のツールチェーン

リポジトリの `rust-toolchain.toml` は安定版を指定していますが、Charon は自分の nightly を使います。`cargo build` や `cargo test` は従来どおり安定版で動きます。

### エディターで証明を書く場合

`verification/lean/lean-toolchain` に Lean の版を書いているので、elan を使うエディターの Lean 拡張でも同じ版が選ばれます。先に `mise run verify-lean` を一度実行して、生成されたファイルと依存を用意してから `verification/lean` を開きます。

## 証明している性質

`BoundedCounter` の不変条件「値は上限以下」について、次を証明しています。Rust の `u32` の演算が溢れて panic しないことも含みます。

- `new` は値0で不変条件を満たすカウンターを返す。
- 不変条件のもとで、`add` は panic せず、上限を変えず、不変条件を保つ。`true` を返すのは加えても上限を超えないときだけで、そのとき値は `delta` だけ増える。`false` のときは何も変えない。
- `reset` は上限を変えずに値を0に戻す。

証明が実装の誤りを捕まえることも確かめています。`add` の条件を `delta <= self.limit` に変えると、`self.count + delta` が上限を超えうるため、`mise run verify-lean` は `add_spec` の検査で失敗します。

## 導入方式の比較

| 方式 | 結果 |
| --- | --- |
| Aeneas のリリース（mise の GitHub バックエンド） | 採用しました。Charon と、Charon が要求する Rust の版の情報が同梱されています。取得は GitHub Actions で約10秒でした。macOS（Apple Silicon）と Linux（x86_64、aarch64）向けのリリースがあり、試したのは macOS と Linux x86_64 です。 |
| Nix（Aeneas の flake） | 固定したコミットを手元の macOS（Apple Silicon）でビルドでき、約10分（605秒）かかりました。Aeneas 用のバイナリキャッシュがないため、Charon（Rust）と Aeneas（OCaml）をソースからビルドします。 |
| ソースからのビルド（opam と `make`） | 試していません。OCaml 5 と opam の環境を別に用意する必要があり、リリースと Nix より手間がかかります。 |

mise の GitHub バックエンドは、Linux では同じリリースにある `lean-build-aeneas-*.tar.gz` を誤って選びます。そのため `asset_pattern = "aeneas-*.tar.gz"` を指定しています。

版を上げるときは、`mise.toml` の Aeneas の版と `verification/lean/lakefile.toml` の `rev` を、同じリリースのタグとコミットに揃えます。そのあと `verification/lean` で `lake update` を実行し、Aeneas の `backends/lean/lean-toolchain` に合わせて `lean-toolchain` と `mise.toml` の Lean の版を更新します。これらが揃っていなければ、`scripts/verify-lean.sh` が理由を出して止まります。

## CI

Actions の利用時間（非公開組織の Free プランでは月2000分）に収まるように、検査を2つに分けています。

### 変更提案ごとの検査（`ci.yml` の `Lean proofs`）

`main` への変更提案、マージキュー、`main` への push で毎回動き、`Fraktory CI Gate` の必須の検査に含まれます。ジョブの最初に、比較元（変更提案の base など）からの差分に次のファイルが含まれるかを調べます。含まれなければ、何もせずに成功します。

- `crates/fraktory-verification-smoke/`（検証対象の crate）
- `verification/lean/`（証明、`lean-toolchain`、`lakefile.toml`、`lake-manifest.json`）
- `mise.toml`（Charon、Aeneas、Lean の版）
- `scripts/verify-lean.sh`、`.github/workflows/ci.yml`、`.github/workflows/main-pr-ci.yml`

変更の判定はトリガーの `paths` ではなくジョブの中で行います。トリガーで絞ると、スキップされたジョブが必須の検査を満たしたことになるためです。

含まれていれば、生成し直したファイルがコミット済みのものと一致するかを確かめてから、証明を検査します。時間を縮めるために次をキャッシュします。

| キャッシュ | キー | 内容 |
| --- | --- | --- |
| `verification/lean/.lake/packages`（mathlib 自身のビルド済みファイルを除く） | `lake-manifest.json` | 依存のソースと、Aeneas などの Lean ライブラリのビルド結果。依存の版が変わるまで使い回す |
| `~/.cache/mathlib` | `lake-manifest.json` | mathlib のビルド済みファイルのアーカイブ。`lake exe cache get` で展開する。展開後の約6GBを保存するより、復元が速い |
| `verification/lean/.lake/build` | `lake-manifest.json` とコミット（前方一致で直前のものを復元） | 証明のビルド結果。変わったモジュールとそれに依存するモジュールだけを Lake が再ビルドする |
| Charon が使う Rust の nightly | `mise.toml` | 道具。Aeneas と Lean は mise が毎回取得する（キャッシュから復元しても速くならなかった） |

`.lake` は展開後に約8GBになり、標準のランナーの空き（約14GB）では足りません。使わない Android SDK と .NET を消して空きを作ります。消すのに約1分かかるので、場所をとらない生成と差分検査を先に済ませ、その間に進めます。

`actions/cache` の `!` で始まる除外パターンでは mathlib の展開済みのファイルを除けなかったため、依存のキャッシュは `actions/cache/restore` と `actions/cache/save` に分け、保存の直前に展開済みのファイルを消しています。

### 週1回の検査（`verification-weekly.yml`）

毎週日曜の 17:41（UTC）に動きます。前回の schedule の実行から `main` が進んでいなければ何もしません。手動（workflow_dispatch）でも実行でき、そのときは必須の CI もあわせて動かし、`quint verify` の深さ（`--max-steps`）を入力で指定できます。

- `quint verify` を深く（既定では `--max-steps 20`）実行する。
- 種をランダムにしたモデルベーステスト（200本の操作列）を実行し、使った種をログに出す。種は `QUINT_SEED` で固定して再現できる。
- キャッシュを使わずに、Lean のファイルを生成し直して比べ、Aeneas の Lean ライブラリもソースからビルドして証明を検査する。

schedule の実行が失敗したときは、issue を立てます。この job だけに `issues: write` の権限を与えています。

## 適用範囲の制約

固定した版で実際に試して分かったことは次のとおりです。

- イテレーターの連鎖（`xs.iter().copied().sum()`）は、Aeneas の内部エラーで変換が止まります。
- `&dyn Fn` の呼び出しは変換できず、その関数は中身のない宣言（axiom）になります。
- `Option` に対する `?` は変換できますが、標準ライブラリの `Try` の実装が axiom として残ります。その関数について証明するには、Lean 側で `Try` のモデルを用意する必要があります。
- `#[derive(Debug)]` は変換できます（`fmt` の呼び出しは Aeneas のモデルを使います）。

GitHub Actions のランナーでは、Aeneas のリリースに含まれる Lean ライブラリのビルド済みファイルを取得して展開しても、Lake がソースからビルドし直します（約6分）。Aeneas の lakefile は、環境変数 `CI` があると `AeneasMeta` を共有ライブラリにしません。リリースは `CI` なしでビルドされているので、各モジュールの trace の入力（`import dynlibs`）が食い違います。`CI` を外して実行すれば、ビルドし直さずに使えることを確かめました。CI では依存のキャッシュが効いている間はビルドし直さないので、影響は `lake-manifest.json` を変えた直後と週1回の検査に限られます。

Aeneas の README は、次を現時点の制約として挙げています。

- `unsafe` なコードと並行処理は扱えません。
- 入れ子のループの内側からの `return` と、外側のループへの `break` や `continue` は扱えません。
- ジェネリックな型を可変参照で具体化すること（`fn id<T>(x: T) -> T` を `&mut` で呼ぶなど）は扱えません。

標準ライブラリや外部の crate の関数のうち、Aeneas がモデルを持たないものは axiom になります。証明がそれらに依存する場合は、Lean 側でモデルを書く必要があります。
