// 変換器が対応しないレコードの型を使うモデル。tests/unsupported.rs が使う。
module unsupported_record {
  type Point = { x: int, y: int }

  var point: Point

  action init = point' = { x: 0, y: 0 }

  action step = point' = { ...point, x: point.x + 1 }

  val xIsNatural = point.x >= 0
}
