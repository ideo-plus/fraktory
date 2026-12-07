// 使わない構成子の引数に、変換器が対応しない型（List）を持つ和型のモデル。tests/unsupported.rs が使う。
module unsupported_payload {
  type Status = Idle | Busy(List[int])

  var status: Status

  action init = status' = Idle

  action step = status' = status

  val idle = status == Idle
}
