// Quint Connect の導入確認用モデル。
module quint_connect_smoke {
  var count: int

  action init = count' = 0

  action add = {
    nondet delta = 1.to(3).oneOf()
    count' = count + delta
  }

  action reset = count' = 0

  action step = any { add, reset }

  // 加算は正の値だけなので、値は負にならない。
  val countIsNonNegative = count >= 0
}
