// value_rules.qnt が使わない構文（引数を取る構成子、Bool の状態変数、写像の値の上限を超える整数、0 で割る演算）と、
// 集合と写像の状態変数、集合を引数に取る構成子、名前の扱いを試すもの（Lean の予約語の名前、述語の名前と同じ束縛変数、定義と同じ名前の引数）を含む小さなモデル。
// tests/translate.rs が使う。
module small {
  type Light = Red | Green | Blinking(int)

  type Holder = Hold(Set[int]) | Nothing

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
  var seen: Set[int]
  var table: str -> int

  action init = all {
    light' = Red,
    on' = false,
    limit' = 0,
    seen' = Set(),
    table' = Map(),
  }

  action step = {
    nondet key = LIMITS.keys().oneOf()
    all {
      light' = if (on) Green else Blinking(LIMITS.get(key)),
      on' = not(on),
      limit' = axiom(LIMITS.get(key), opaque),
      seen' = seen.union(Set(limit)),
      table' = table.put(key, limit),
    }
  }

  val onlyRedWhenOff = isRed(light) implies not(on)

  val limitIsBounded = limit <= 9223372036854775808

  val allPositive = Set(1, succ(1)).forall(x)

  val kIsSmall = k.forall(k => k < 3)

  pure def holderSize(holder: Holder): int = match holder {
    | Hold(values) => values.size()
    | Nothing => 0
  }

  val seenIsCounted = holderSize(Hold(seen)) >= 0 and table.keys().size() <= 2
}
