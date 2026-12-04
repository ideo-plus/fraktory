# fraktory-domain の必須規約

次の規約は、どの工程でも守る。破る変更を作らず、見つけたら指摘する。

- `fraktory-domain` は `#![no_std]` と `extern crate alloc` で組む。`std` と I/O を使わない。
- 外部の crate に依存しない。serde を付けない（直列化は外側の層で DTO と相互変換する）。fraktor-rs にも依存しない。
- モジュールは `src/<name>.rs` と `src/<name>/` で置き、`mod.rs` を使わない。値オブジェクトは1型1ファイルにし、親モジュールで再エクスポートする。
- 値オブジェクトのフィールドは非公開にする。`Default` と `FromStr` を実装しない。書き戻しは `Display` で行う。
- `parse(&str)` は常に `Result<Self, XxxError>` を返す。`new(...)` は失敗しうるときだけ `Result` を返し、失敗しないなら `Self` を返す。エラーは型ごとの enum にし、`Other(String)` のような何でも入るバリアントを作らない。
- 空の値を許さない。「未設定」は `Option<Vo>` で表し、空文字を `None` にするのはドメインの外の仕事にする。
- 業務上の失敗を `panic!`、`unwrap`、`expect` で伝えない。
- テストを弱めて通さない。既存のテストや検査の範囲を狭めるときは、狭める集合と理由を設計ファイルに書く。
