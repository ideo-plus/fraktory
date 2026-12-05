// fraktory_domain::attractor の値オブジェクトに対応する型。PR3 の NodeId は PR3 で足す。
module types {
  type Shape = Mdiamond | Msquare | Box | Hexagon | Diamond | Component | Tripleoctagon | Parallelogram | House
  type BuiltInHandlerType = Start | Exit | Codergen | WaitHuman | Conditional | Parallel | ParallelFanIn | Tool | StackManagerLoop
  type HandlerType = BuiltIn(BuiltInHandlerType) | Custom(str)
  type StageStatus = Success | PartialSuccess | Retry | Fail | Skipped
  type FidelityMode = Full | Truncate | Compact | SummaryLow | SummaryMedium | SummaryHigh
  type ReasoningEffort = Low | Medium | High
  type EdgeWeight = int
  type MaxRetries = int
  // ミリ秒。
  type Timeout = int
  type TimeUnit = Millisecond | Second | Minute | Hour | Day
  type EdgeOrder = Less | Equal | Greater
}
