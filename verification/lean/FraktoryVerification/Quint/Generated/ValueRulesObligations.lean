-- 生成物。手で直さない。証明する命題のどれにも証明があることの検査。
-- 翻訳元: models/attractor/value_rules.qnt
-- 生成: cargo xtask quint-lean generate
-- quint 0.35.0
import FraktoryVerification.Quint.ValueRules
import FraktoryVerification.Quint.Obligation

#check_quint_proofs [Quint.ValueRules.Gen.Init_exists_stmt, Quint.ValueRules.Gen.terminalHandlersComeFromTerminalShapes_stmt, Quint.ValueRules.Gen.totalAttemptsIncludeFirstRun_stmt, Quint.ValueRules.Gen.totalAttemptsAtMostTwoPow32_stmt, Quint.ValueRules.Gen.timeoutMillisFitInU64_stmt, Quint.ValueRules.Gen.shapeMappingIsBijective_stmt, Quint.ValueRules.Gen.namesAreDistinct_stmt, Quint.ValueRules.Gen.timeUnitsAreConsistent_stmt, Quint.ValueRules.Gen.edgeOrderIsAscending_stmt, Quint.ValueRules.Gen.edgeOrderIsTotal_stmt, Quint.ValueRules.Gen.nodeTypeOverridesShape_stmt, Quint.ValueRules.Gen.valueRulesInvariant_stmt]
