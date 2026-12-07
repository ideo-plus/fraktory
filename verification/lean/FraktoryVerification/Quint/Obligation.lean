import Lean

/-!
`#check_quint_proofs [s₁, s₂, …]` は、Quint から生成した命題 `sᵢ` のどれにも、`sᵢ` を型に持つ定理があり、
その定理が決めた公理（Lean の標準の3つ: `propext`、`Classical.choice`、`Quot.sound`）のほかに頼らないことを
確かめる。`sorry` は公理 `sorryAx` になるので、これで落ちる。

命題の一覧は、`cargo xtask quint-lean generate` が .qnt の不変条件から生成する
`Generated/<モデル>Obligations.lean` に書かれる。証明を書かずに不変条件を足すと、その命題を型に持つ定理がなく、
この検査が落ちる。
-/

namespace FraktoryVerification.Quint

open Lean Elab Command

/-- 証明が頼ってよい公理。 -/
def allowedAxioms : List Name := [``propext, ``Classical.choice, ``Quot.sound]

syntax (name := checkQuintProofs) "#check_quint_proofs " "[" ident,* "]" : command

@[command_elab checkQuintProofs]
def elabCheckQuintProofs : CommandElab := fun stx => do
  let statements ← stx[2].getSepArgs.mapM fun id => liftCoreM <| realizeGlobalConstNoOverloadWithInfo id
  let env ← getEnv
  let proofs : Std.HashMap Name (Array Name) := env.constants.fold (init := {}) fun proofs name info =>
    match info with
    | .thmInfo thm =>
      match thm.type with
      | .const target _ =>
        if statements.contains target then proofs.insert target ((proofs.getD target #[]).push name) else proofs
      | _ => proofs
    | _ => proofs
  let mut failures : Array MessageData := #[]
  for statement in statements do
    let provers := proofs.getD statement #[]
    if provers.isEmpty then
      failures := failures.push m!"{statement} を型に持つ定理がない"
    for prover in provers do
      let axioms ← collectAxioms prover
      let extra := axioms.filter fun name => !allowedAxioms.contains name
      unless extra.isEmpty do
        failures := failures.push m!"{prover}（{statement} の証明）が決めた公理の外のものに頼る: {extra.toList}"
  unless failures.isEmpty do
    throwError m!"Quint から生成した命題の証明が足りない:{indentD (MessageData.joinSep failures.toList "\n")}"
  logInfo m!"Quint から生成した命題 {statements.size} 件に、決めた公理だけに頼る証明がある"

end FraktoryVerification.Quint
