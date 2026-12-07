// 変換器が対応しない構文（集合の fold）を使うモデル。tests/unsupported.rs が使う。
module unsupported_fold {
  var total: int

  action init = total' = 0

  action step = total' = Set(1, 2, 3).fold(0, (sum, x) => sum + x)

  val totalIsSmall = total <= 6
}
