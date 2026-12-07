// value_rules.qnt が使わない構文（引数を取る構成子、Bool の状態変数、写像の値の上限を超える整数、0 で割る演算）と、
// 名前の扱いを試すもの（Lean の予約語の名前、述語の名前と同じ束縛変数、定義と同じ名前の引数）を含む小さなモデル。
// tests/translate.rs が使う。
module small {
  type Light = Red | Green | Blinking(int)

  pure val LIMITS: str -> int = Map("a" -> 1, "b" -> 18446744073709551616)

  pure def isRed(light: Light): bool = match light {
    | Red => true
    | _ => false
  }

  pure def axiom(n: int, d: int): int = n / d

  pure val opaque: int = 2

  pure def x(n: int): bool = n > 0

  pure def succ(succ: int): int = succ + 1

  pure val k: Set[int] = Set(1, 2)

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
      limit' = axiom(LIMITS.get(key), opaque),
    }
  }

  val onlyRedWhenOff = isRed(light) implies not(on)

  val limitIsBounded = limit <= 9223372036854775808

  val allPositive = Set(1, succ(1)).forall(x)

  val kIsSmall = k.forall(k => k < 3)
}
