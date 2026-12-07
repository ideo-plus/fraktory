// value_rules.qnt が使わない構文（引数を取る構成子、Bool の状態変数、写像の値の上限を超える整数、0 で割る演算）を
// 含む小さなモデル。tests/translate.rs が使う。
module small {
  type Light = Red | Green | Blinking(int)

  pure val LIMITS: str -> int = Map("a" -> 1, "b" -> 18446744073709551616)

  pure def isRed(light: Light): bool = match light {
    | Red => true
    | _ => false
  }

  pure def half(n: int, d: int): int = n / d

  var light: Light
  var on: bool
  var limit: int

  action init = all {
    light' = Red,
    on' = false,
    limit' = 0,
  }

  action step = {
    nondet key = LIMITS.keys().oneOf()
    all {
      light' = if (on) Green else Blinking(LIMITS.get(key)),
      on' = not(on),
      limit' = half(LIMITS.get(key), 2),
    }
  }

  val onlyRedWhenOff = isRed(light) implies not(on)

  val limitIsBounded = limit <= 9223372036854775808
}
