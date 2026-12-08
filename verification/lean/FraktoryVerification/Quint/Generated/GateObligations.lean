-- 生成物。手で直さない。証明する命題のどれにも証明があることの検査。
-- 翻訳元: models/tooling/gate.qnt
-- 生成: cargo xtask quint-lean generate
-- quint 0.35.0
import FraktoryVerification.Quint.Gate
import FraktoryVerification.Quint.Obligation

#check_quint_proofs [Quint.Gate.Gen.Init_exists_stmt, Quint.Gate.Gen.failedCheckNeverSucceeds_stmt, Quint.Gate.Gen.successNeedsEveryCheck_stmt, Quint.Gate.Gen.stderrWithinLimit_stmt, Quint.Gate.Gen.noTargetIsSkipped_stmt, Quint.Gate.Gen.gateInvariant_stmt, Quint.Gate.Gen.gateInductive_stmt]
