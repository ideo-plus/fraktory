// Shape から組み込みの handler への対応（仕様 §2.8）の参照モデル。
// driver は nondet で選んだ綴りを Shape::parse に通し、Display の結果をこの状態と照合する。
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

  // "" はまだ解決していないことを表すテスト用の状態で、ドメインの値ではない。
  var shape_text: str
  var handler_text: str

  action init = all {
    shape_text' = "",
    handler_text' = "",
  }

  action resolveShape = {
    nondet name = SHAPES.map(shapeName).oneOf()
    nondet s = SHAPES.filter(candidate => shapeName(candidate) == name).oneOf()
    all {
      shape_text' = name,
      handler_text' = builtInHandlerName(handlerTypeOfShape(s)),
    }
  }

  action step = any { resolveShape }

  val shapeMappingIsBijective = SHAPES.map(handlerTypeOfShape).size() == SHAPES.size()

  val namesAreDistinct = and {
    SHAPES.map(shapeName).size() == 9,
    BUILT_IN_HANDLER_TYPES.map(builtInHandlerName).size() == 9,
  }

  val terminalHandlersComeFromTerminalShapes = and {
    (handler_text == "start") iff (shape_text == "Mdiamond"),
    (handler_text == "exit") iff (shape_text == "Msquare"),
  }

  val valueRulesInvariant = and {
    shapeMappingIsBijective,
    namesAreDistinct,
    terminalHandlersComeFromTerminalShapes,
  }
}
