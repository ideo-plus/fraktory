# GPL 系と出所不明のコードを入れない

fraktory のライセンスは `MIT OR Apache-2.0` です。GPL 系のコードが 1 つでも入ると、このライセンスで配れなくなります。ここでは、入れてはいけないコードの範囲と、それを機械で見つける 2 つの検査（cargo-deny と SCANOSS）の流し方を定めます。

## 入れてはいけないコード

次のコードは、取り込むことも、読みながら写すことも禁止します。

- GPL・AGPL・LGPL のコード。強いコピーレフトも弱いコピーレフトも含みます。
- ライセンスが分からないコード、出所が分からないコード。

対象は依存クレートだけではありません。次のものにも同じ方針を当てます。

- ほかのリポジトリ、記事、質問サイトから持ってくるコード断片
- GPL 系の実装を読みながら、構造やアルゴリズムを移した実装
- AI やコード生成器が出したコード。出力が既存の GPL 系のコードの写しになっていないかは、取り込む人が確かめます
- スクリプト、CI のワークフロー、検証のツール、テストのコード

依存が `MIT OR Apache-2.0 OR LGPL-2.1-or-later` のようにライセンスを選べるときは、許可しているライセンスを選べる場合に限って使えます。

外部のコードを写して置くときは、`third_party/` に版と出典とライセンスを添えて置きます（例は [third_party/attractor/README.md](../third_party/attractor/README.md)）。

検査で落ちた依存やコードを、自分の判断で許可に足してはいけません。`deny.toml` の `allow` と `exceptions`、`scanoss.json` の除外は、オーナーの判断を仰いでから変えます。まず、その依存を外せないか、別のクレートに替えられないかを調べます。

## 依存のライセンスを cargo-deny で見る

設定は [deny.toml](../deny.toml) にあります。cargo-deny の版は `mise.toml` のタスクで 0.20.2 に固定しています。

| 検査 | 見るもの | 設定 |
| --- | --- | --- |
| `licenses` | 依存のライセンス。`allow` に並べたパーミッシブなライセンスだけを通し、ほかはすべて拒否する。dev 依存も見る（`include-dev = true`） | `[licenses]` |
| `advisories` | RustSec の advisory DB にある既知の脆弱性と、取り下げられた版（yanked） | `[advisories]` |
| `bans` | 版を `*` で受ける依存。同じクレートの複数の版は警告 | `[bans]` |
| `sources` | crates.io 以外のレジストリと、git の依存 | `[sources]` |

cargo-deny は既定では dev 依存のライセンスを見ません。fraktory の外部の依存はほとんどが dev 依存なので、`include-dev = true` を外すと検査が空になります。

### 今ある例外

| クレート | ライセンス | 許している理由 |
| --- | --- | --- |
| `colored` 3.1.1 | MPL-2.0 | `quint-connect` が連れてくる dev 依存で、改変せずに使う。MPL-2.0 はファイル単位のコピーレフトなので、改変しない依存として使う限り fraktory のコードに及ばない（オーナーの決定、2026-12-13、#175） |

MPL-2.0 は `allow` に入れていません。`exceptions` でこの版だけを許しているので、`colored` の版が変わるか、ほかのクレートが MPL-2.0 を連れてくると、検査は落ちます。そのときは判断し直します。

### 手元で流す

```sh
# ネットワークを使わない3種（licenses・bans・sources）
mise run deny-offline

# advisories も含めた全部。advisory DB を ~/.cargo/advisory-dbs に取得する
mise run deny
```

どちらもビルドをしないので、`heavy-queue` で包む必要はありません。`advisories` の結果は advisory DB の中身で変わります。結果を報告するときは、DB を取得した日時を添えます。

### 落ちたとき

- `licenses` で落ちたら、出力の依存の木で、どのクレートがそのライセンスを連れてきたかを見ます。外すか替えるかを先に検討し、残すしかないときはオーナーの判断を仰ぎます。
- `advisories` で落ちたら、出力の `Solution` に従って依存を上げます。上げられないときは、理由を添えて `[advisories]` の `ignore` に足します。

## コード断片を SCANOSS で見る

cargo-deny が見るのは、依存のマニフェストに書かれたライセンスです。ソースのファイルに写されたコード断片は見つけられません。そこを SCANOSS で補います。SCANOSS は、ファイルと断片の指紋を、公開の知識ベース OSSKB にある既知の OSS と突き合わせます。

SCANOSS は、外部（公開の OSSKB）への送信です。CI には入れていません。ワークフロー（`scanoss.yml`）の手動の起動も、手元の `scanoss-py` も、オーナーか元帥が指示したときだけ流します。担当の判断では流しません（オーナーの決定、2026-12-13、#178）。

### 送るもの

送るのは指紋のファイル（WFP）で、ソースの本文は送りません。WFP には次のものが入ります。

- ファイルごとの MD5、大きさ、リポジトリの中の相対パス
- 行の範囲ごとの断片のハッシュ

`scanoss-py` に `--obfuscate` を付けると、相対パスを伏せて送れます。GitHub Actions の `scanoss/gha-code-scan` にはこの指定がなく、相対パスも送ります。

### 手元で流す

次の手順は、オーナーか元帥が指示したときだけ流します。大きなコードを足したときや、外部の仕様から実装を起こしたときに確かめたい場合も、自分の判断では流さず、先に指示を仰ぎます。外部へ送るので、`mise run check` には入れていません。

```sh
# 1. 見たい変更をコミットしてから、コミット済みのファイルだけを一時ディレクトリに写す
#    （target や .lake を送らないため。コミットしていない変更は写らない）
work="$(mktemp -d)"
git archive HEAD | tar -x -C "$work"

# 2. スキャンする。uvx が scanoss-py を使い捨ての環境に入れる
uvx --from scanoss==1.52.1 scanoss-py scan "$work" --obfuscate --all-hidden \
  --apiurl https://api.osskb.org/scan/direct --output "$work/scanoss-result.json"

# 3. コピーレフトに当たるコンポーネントを一覧にする（あれば終了コード 2、なければ 0）
uvx --from scanoss==1.52.1 scanoss-py inspect copyleft --input "$work/scanoss-result.json"

# 4. 一致をすべて一覧にする（ファイル、一致の種類、相手のコンポーネント、ライセンス。1 ファイルに複数の一致がありうる）
jq -r 'to_entries[] | .key as $file | .value[] | select(.id != "none")
  | [$file, .id, .component, ((.licenses // []) | map(.name) | join(","))] | @tsv' \
  "$work/scanoss-result.json"

# 5. 一致を確かめ終えたら片付ける
rm -rf "$work"
```

`inspect copyleft` が出すのはコンポーネントの一覧で、どのファイルが一致したかは出しません。ファイルは `scanoss-result.json` にあるので、確かめ終えるまで消さないでください。

`scanoss==1.52.1` は、`scanoss/gha-code-scan` v1.7.0 が使うコンテナ（`ghcr.io/scanoss/scanoss-py:v1.52.1`）と同じ版です。

### 見ないファイル

`scanoss-py` は、`.yml`・`.md`・`.json`・`.toml` などコードでない拡張子のファイルと、名前が `.` で始まるファイルやフォルダを既定で飛ばします。手元の手順は `--all-hidden` を付けて `.githooks/` のスクリプトも見ます。GitHub Actions の `scanoss/gha-code-scan` にはこの指定がないので、ワークフローは `.` で始まるフォルダを見ません。ワークフローの YAML と文書は、どちらでも見ません。これらに外部のコードを写していないかは、レビューで確かめます。

公開の OSSKB は API キーが要らない代わりに、混雑すると `504`（`OSSKB is at capacity`）を返します。そのときは時間を置いて流し直します。

### 一致が出たとき

1. 一致したファイルと、相手のコンポーネントとライセンスを確かめます。
2. 実際に写したコードなら、取り除いて自分で書き直します。
3. 独自に書いたコードが偶然一致した誤検知なら、根拠（出所、書いた経緯）を PR か issue に残し、オーナーの判断を仰いでから、そのファイルだけを `scanoss.json` に登録します。ディレクトリをまるごと外すことはしません。

`scanoss.json` は、誤検知が実際に出るまで置きません。

## ワークフローの起動

2 つの検査は、必須の検査（`Fraktory CI Gate`、`Check unresolved comments`）とは別のワークフローにしています。必須にはしていません。`Cargo Deny` は、Actions の実行時間を使いすぎないよう、毎 PR・毎 push では動かしません。`merge_group` と `push` でも起動しません。`SCANOSS` は CI に入れず、手動でだけ起動します。

| ワークフロー | PR で起動する変更 | 定期実行 | 手動 |
| --- | --- | --- | --- |
| `cargo-deny.yml`（`Cargo Deny`） | `**/Cargo.toml`、`Cargo.lock`、`deny.toml`、ワークフロー自身 | 毎日 05:47 JST | `workflow_dispatch` |
| `scanoss.yml`（`SCANOSS`） | なし | なし | `workflow_dispatch`（指示があるときだけ） |

`Cargo Deny` は `mise run deny` を流します。手元と同じ入口です。

`SCANOSS` は `scanoss/gha-code-scan` を `policies: copyleft` で流し、コピーレフトに当たる一致があると失敗します。定期の実行と PR での実行は、オーナーの決定で入れていません（2026-12-13、#178）。手動の起動も外部（公開の OSSKB）への送信なので、オーナーか元帥が指示したときだけ流し、担当の判断では流しません。指示があったら、ブランチを指定して起動します。

```sh
gh workflow run scanoss.yml -R ideo-plus/fraktory --ref <ブランチ>
```
