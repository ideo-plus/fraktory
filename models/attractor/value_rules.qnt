// 値オブジェクトの規則の参照モデル。
// - Shape から組み込みの handler への対応（仕様 §2.8）
// - type 属性による shape 由来 handler の上書き（仕様 §2.6、§2.8）
// - MaxRetries から総実行回数
// - Timeout の量×単位からミリ秒（u64 を超えれば Err）
// - EdgeWeight の比較
// driver は nondet で選んだ綴りを本番の parse に通し、その結果をこの状態と照合する。
// Quint には整数を文字列にする関数がないので、綴りから値への表を置き、規則は表の値で計算する。
module value_rules {
  import types.* from "./types"

  pure val SHAPES: Set[Shape] =
    Set(Mdiamond, Msquare, Box, Hexagon, Diamond, Component, Tripleoctagon, Parallelogram, House)

  // handlerTypeOfShape の像から作らない。対応を替える変異で namesAreDistinct まで巻き込まないため。
  pure val BUILT_IN_HANDLER_TYPES: Set[BuiltInHandlerType] =
    Set(Start, Exit, Codergen, WaitHuman, Conditional, Parallel, ParallelFanIn, Tool, StackManagerLoop)

  pure def shapeName(s: Shape): str = match s {
    | Mdiamond => "Mdiamond"
    | Msquare => "Msquare"
    | Box => "box"
    | Hexagon => "hexagon"
    | Diamond => "diamond"
    | Component => "component"
    | Tripleoctagon => "tripleoctagon"
    | Parallelogram => "parallelogram"
    | House => "house"
  }

  pure def builtInHandlerName(h: BuiltInHandlerType): str = match h {
    | Start => "start"
    | Exit => "exit"
    | Codergen => "codergen"
    | WaitHuman => "wait.human"
    | Conditional => "conditional"
    | Parallel => "parallel"
    | ParallelFanIn => "parallel.fan_in"
    | Tool => "tool"
    | StackManagerLoop => "stack.manager_loop"
  }

  // [qnt->req~attractor-shape-handler-type~1]
  pure def handlerTypeOfShape(s: Shape): BuiltInHandlerType = match s {
    | Mdiamond => Start
    | Msquare => Exit
    | Box => Codergen
    | Hexagon => WaitHuman
    | Diamond => Conditional
    | Component => Parallel
    | Tripleoctagon => ParallelFanIn
    | Parallelogram => Tool
    | House => StackManagerLoop
  }

  // type 属性の標本。空文字（shape へフォールバック）、組み込み名、独自名、空白のみの独自名。
  pure val NODE_TYPE_SAMPLES: Set[str] = Set("", "tool", "custom.handler", " ")

  // resolveNodeHandler で組み合わせる代表 Shape の標本（既存変異の対象 Shape を避けつつ、全 9 種の網羅は不変条件 nodeTypeOverridesShape と PBT/Lean で保証する）。
  pure val NODE_SHAPE_SAMPLES: str -> Shape = Map(
    "box" -> Box,
    "diamond" -> Diamond,
    "hexagon" -> Hexagon,
  )

  // [qnt->req~attractor-dot-type-overrides-shape~1]
  pure def resolveNodeHandlerName(nodeType: str, s: Shape): str =
    if (nodeType != "") nodeType else builtInHandlerName(handlerTypeOfShape(s))

  // Quint の Rust の評価器（quint-connect が使う）は i64 の範囲の外の整数を扱えない（リテラルは QNT600、演算は QNT601）。
  // そのため u64 の量とミリ秒は、上位と下位の32ビットに分けて持ち、どの計算も i64 に収める。
  pure val I64_MIN = -9223372036854775807 - 1
  pure val I64_MAX = 9223372036854775807
  // 2^32。32ビットに分ける単位で、u32 の値の個数でもある。
  pure val WORD = 4294967296
  pure val U32_MAX = 4294967295

  pure val MAX_RETRIES_SAMPLES: str -> MaxRetries = Map(
    "0" -> 0,
    "1" -> 1,
    "2" -> 2,
    "3" -> 3,
    "4294967294" -> 4294967294,
    "4294967295" -> 4294967295,
  )

  // [qnt->req~attractor-max-retries-total-attempts~1]
  pure def totalAttempts(retries: MaxRetries): int = retries + 1

  pure def unitMillis(u: TimeUnit): int = match u {
    | Millisecond => 1
    | Second => 1000
    | Minute => 60000
    | Hour => 3600000
    | Day => 86400000
  }

  // [qnt->req~attractor-timeout-millis~1]
  // 量（上位と下位の32ビット）×単位のミリ秒を、上位と下位の32ビットで返す。
  // 単位のミリ秒は 2^27 未満、量の上位は高々 2^32 なので、途中の値は 2^60 未満で i64 に収まる。
  pure def millisWords(amountHigh: int, amountLow: int, u: TimeUnit): (int, int) = {
    val lowProduct = amountLow * unitMillis(u)
    (amountHigh * unitMillis(u) + lowProduct / WORD, lowProduct % WORD)
  }

  // [qnt->req~attractor-timeout-overflow~1]
  // ミリ秒の上位の32ビットが u32 に収まれば、ミリ秒は u64 に収まる。
  pure def timeoutFits(millisHigh: int): bool = millisHigh <= U32_MAX

  // 綴り -> (量の上位32ビット, 量の下位32ビット, 単位)。
  // 各単位の 1、上限（u64::MAX / 単位のミリ秒）ちょうど、上限 + 1 と、単位が切り上がる値。
  pure val TIMEOUT_SAMPLES: str -> (int, int, TimeUnit) = Map(
    "1ms" -> (0, 1, Millisecond),
    "1000ms" -> (0, 1000, Millisecond),
    "18446744073709551615ms" -> (4294967295, 4294967295, Millisecond),
    "18446744073709551616ms" -> (4294967296, 0, Millisecond),
    "1s" -> (0, 1, Second),
    "60s" -> (0, 60, Second),
    "18446744073709551s" -> (4294967, 1271310319, Second),
    "18446744073709552s" -> (4294967, 1271310320, Second),
    "1m" -> (0, 1, Minute),
    "307445734561825m" -> (71582, 3385579553, Minute),
    "307445734561826m" -> (71582, 3385579554, Minute),
    "1h" -> (0, 1, Hour),
    "24h" -> (0, 24, Hour),
    "5124095576030h" -> (1193, 199591902, Hour),
    "5124095576031h" -> (1193, 199591903, Hour),
    "1d" -> (0, 1, Day),
    "213503982334d" -> (49, 3050584830, Day),
    "213503982335d" -> (49, 3050584831, Day),
  )

  pure val EDGE_WEIGHT_SAMPLES: str -> EdgeWeight = Map(
    "-9223372036854775808" -> I64_MIN,
    "-1" -> -1,
    "0" -> 0,
    "1" -> 1,
    "42" -> 42,
    "9223372036854775807" -> 9223372036854775807,
  )

  pure val EDGE_WEIGHTS: Set[EdgeWeight] = EDGE_WEIGHT_SAMPLES.keys().map(text => EDGE_WEIGHT_SAMPLES.get(text))

  // [qnt->req~attractor-edge-weight-order~1]
  pure def compareWeights(left: EdgeWeight, right: EdgeWeight): EdgeOrder =
    if (left < right) Less else if (left > right) Greater else Equal

  pure def edgeOrderName(o: EdgeOrder): str = match o {
    | Less => "less"
    | Equal => "equal"
    | Greater => "greater"
  }

  // "" と -1、0 は、まだ解決していないことを表すテスト用の状態で、ドメインの値ではない。
  // 整数の欄は、元のモデルでもどの変異を当てた写しでも i64 に収まるように作る（quint-connect の読み込みのため）。
  var shape_text: str
  var handler_text: str
  // 直前に解決した MaxRetries の総実行回数。未解決は -1。
  var total_attempts: int
  // 直前に解決した Timeout のミリ秒の下位32ビットと上位32ビット。未解決は 0 と 0、桁あふれは -1 と -1。
  var timeout_millis_low: int
  var timeout_millis_high: int
  // 直前に比べた2つの EdgeWeight の順序の名前。未解決は ""。
  var edge_order: str
  // 直前に解決した node の type 属性と、解決後の handler 名。未解決はともに ""。
  var node_type_text: str
  var resolved_node_handler: str

  action init = all {
    shape_text' = "",
    handler_text' = "",
    total_attempts' = -1,
    timeout_millis_low' = 0,
    timeout_millis_high' = 0,
    edge_order' = "",
    node_type_text' = "",
    resolved_node_handler' = "",
  }

  action resolveShape = {
    nondet name = SHAPES.map(shapeName).oneOf()
    nondet s = SHAPES.filter(candidate => shapeName(candidate) == name).oneOf()
    all {
      shape_text' = name,
      handler_text' = builtInHandlerName(handlerTypeOfShape(s)),
      total_attempts' = total_attempts,
      timeout_millis_low' = timeout_millis_low,
      timeout_millis_high' = timeout_millis_high,
      edge_order' = edge_order,
      node_type_text' = node_type_text,
      resolved_node_handler' = resolved_node_handler,
    }
  }

  action resolveMaxRetries = {
    nondet retries_text = MAX_RETRIES_SAMPLES.keys().oneOf()
    all {
      total_attempts' = totalAttempts(MAX_RETRIES_SAMPLES.get(retries_text)),
      shape_text' = shape_text,
      handler_text' = handler_text,
      timeout_millis_low' = timeout_millis_low,
      timeout_millis_high' = timeout_millis_high,
      edge_order' = edge_order,
      node_type_text' = node_type_text,
      resolved_node_handler' = resolved_node_handler,
    }
  }

  action resolveTimeout = {
    nondet timeout_text = TIMEOUT_SAMPLES.keys().oneOf()
    val sample = TIMEOUT_SAMPLES.get(timeout_text)
    val millis = millisWords(sample._1, sample._2, sample._3)
    all {
      if (timeoutFits(millis._1)) all {
        timeout_millis_low' = millis._2,
        timeout_millis_high' = millis._1,
      } else all {
        timeout_millis_low' = -1,
        timeout_millis_high' = -1,
      },
      shape_text' = shape_text,
      handler_text' = handler_text,
      total_attempts' = total_attempts,
      edge_order' = edge_order,
      node_type_text' = node_type_text,
      resolved_node_handler' = resolved_node_handler,
    }
  }

  action compareEdgeWeights = {
    nondet left_text = EDGE_WEIGHT_SAMPLES.keys().oneOf()
    nondet right_text = EDGE_WEIGHT_SAMPLES.keys().oneOf()
    all {
      edge_order' = edgeOrderName(compareWeights(EDGE_WEIGHT_SAMPLES.get(left_text), EDGE_WEIGHT_SAMPLES.get(right_text))),
      shape_text' = shape_text,
      handler_text' = handler_text,
      total_attempts' = total_attempts,
      timeout_millis_low' = timeout_millis_low,
      timeout_millis_high' = timeout_millis_high,
      node_type_text' = node_type_text,
      resolved_node_handler' = resolved_node_handler,
    }
  }

  action resolveNodeHandler = {
    nondet type_text = NODE_TYPE_SAMPLES.oneOf()
    nondet shape_name = NODE_SHAPE_SAMPLES.keys().oneOf()
    all {
      node_type_text' = type_text,
      resolved_node_handler' = resolveNodeHandlerName(type_text, NODE_SHAPE_SAMPLES.get(shape_name)),
      shape_text' = shape_text,
      handler_text' = handler_text,
      total_attempts' = total_attempts,
      timeout_millis_low' = timeout_millis_low,
      timeout_millis_high' = timeout_millis_high,
      edge_order' = edge_order,
    }
  }

  action step = any { resolveShape, resolveMaxRetries, resolveTimeout, compareEdgeWeights, resolveNodeHandler }

  // [qnt->req~attractor-shape-handler-type~1]
  val shapeMappingIsBijective = SHAPES.map(handlerTypeOfShape).size() == SHAPES.size()

  val namesAreDistinct = and {
    SHAPES.map(shapeName).size() == 9,
    BUILT_IN_HANDLER_TYPES.map(builtInHandlerName).size() == 9,
  }

  // [qnt->req~attractor-shape-handler-type~1]
  val terminalHandlersComeFromTerminalShapes = and {
    (handler_text == "start") iff (shape_text == "Mdiamond"),
    (handler_text == "exit") iff (shape_text == "Msquare"),
  }

  // [qnt->req~attractor-max-retries-total-attempts~1]
  val totalAttemptsIncludeFirstRun = total_attempts == -1 or total_attempts >= 1

  // [qnt->req~attractor-max-retries-total-attempts~1]
  // u32 の値から作る総実行回数は u32::MAX + 1 = 2^32 以下で、u64 に収まる。
  val totalAttemptsAtMostTwoPow32 = total_attempts <= WORD

  // [qnt->req~attractor-timeout-millis~1]
  val timeUnitsAreConsistent = and {
    unitMillis(Millisecond) == 1,
    unitMillis(Second) == 1000 * unitMillis(Millisecond),
    unitMillis(Minute) == 60 * unitMillis(Second),
    unitMillis(Hour) == 60 * unitMillis(Minute),
    unitMillis(Day) == 24 * unitMillis(Hour),
  }

  // [qnt->req~attractor-timeout-overflow~1]
  // 解決した Timeout のミリ秒は 1 以上 u64::MAX 以下（下位と上位がともに 32ビットに収まり、0 でない）。
  // timeoutFits と同じ綴りの式で書かない。変異の置き換え元が1か所だけに当たるようにするため。
  val timeoutMillisFitInU64 = or {
    timeout_millis_low == 0 and timeout_millis_high == 0,
    timeout_millis_low == -1 and timeout_millis_high == -1,
    and {
      0 <= timeout_millis_low,
      timeout_millis_low < WORD,
      0 <= timeout_millis_high,
      timeout_millis_high < WORD,
      timeout_millis_high > 0 or timeout_millis_low > 0,
    },
  }

  // [qnt->req~attractor-edge-weight-order~1]
  val edgeOrderIsTotal = EDGE_WEIGHTS.forall(a => EDGE_WEIGHTS.forall(b => and {
    (compareWeights(a, b) == Equal) iff (a == b),
    (compareWeights(a, b) == Less) iff (compareWeights(b, a) == Greater),
    EDGE_WEIGHTS.forall(c =>
      (compareWeights(a, b) == Less and compareWeights(b, c) == Less) implies compareWeights(a, c) == Less
    ),
  }))

  // 向きを逆にした比較も全順序なので、向き（大きいほど Greater）はここで別に守る。
  // [qnt->req~attractor-edge-weight-order~1]
  val edgeOrderIsAscending = and {
    compareWeights(I64_MIN, I64_MAX) == Less,
    compareWeights(-1, 0) == Less,
  }

  // [qnt->req~attractor-dot-type-overrides-shape~1]
  val nodeTypeOverridesShape = and {
    SHAPES.forall(s => NODE_TYPE_SAMPLES.forall(t =>
      if (t != "")
        resolveNodeHandlerName(t, s) == t
      else
        resolveNodeHandlerName(t, s) == builtInHandlerName(handlerTypeOfShape(s))
    )),
    node_type_text != "" implies resolved_node_handler == node_type_text,
    (node_type_text == "" and resolved_node_handler != "") implies
      BUILT_IN_HANDLER_TYPES.map(builtInHandlerName).contains(resolved_node_handler),
  }

  val valueRulesInvariant = and {
    shapeMappingIsBijective,
    namesAreDistinct,
    terminalHandlersComeFromTerminalShapes,
    totalAttemptsIncludeFirstRun,
    totalAttemptsAtMostTwoPow32,
    timeUnitsAreConsistent,
    timeoutMillisFitInU64,
    edgeOrderIsTotal,
    edgeOrderIsAscending,
    nodeTypeOverridesShape,
  }
}
