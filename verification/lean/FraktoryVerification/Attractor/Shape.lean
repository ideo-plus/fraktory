import FraktoryVerification.Generated.FraktoryDomain
import FraktoryVerification.Quint.Generated.ValueRules
open Aeneas Aeneas.Std Result

/-!
`Shape::handler_type`（Attractor §2.8 の全 9 種の形から組み込み handler への対応）が、
どの値でも panic せず、仕様の対応表および Quint 仕様（`ValueRules.lean`）と一致し、
全単射かつ終端の対応を保つことを示す。
-/

namespace fraktory_domain

open attractor.shape attractor.built_in_handler_type

/-- 仕様（Attractor §2.8）の対応表。Rust の関数を参照せず、ここに直接書く。Rust の側を壊すと証明が落ちる。 -/
def expectedHandlerType : Shape → BuiltInHandlerType
  | .Mdiamond => .Start
  | .Msquare => .Exit
  | .Box => .Codergen
  | .Hexagon => .WaitHuman
  | .Diamond => .Conditional
  | .Component => .Parallel
  | .Tripleoctagon => .ParallelFanIn
  | .Parallelogram => .Tool
  | .House => .StackManagerLoop

/-- Aeneas 生成の `Shape` を Quint 仕様（`ValueRules.lean`）の `Shape` へ写す。 -/
def toQuintShape : Shape → Quint.ValueRules.Gen.Shape
  | .Mdiamond => .Mdiamond
  | .Msquare => .Msquare
  | .Box => .Box
  | .Hexagon => .Hexagon
  | .Diamond => .Diamond
  | .Component => .Component
  | .Tripleoctagon => .Tripleoctagon
  | .Parallelogram => .Parallelogram
  | .House => .House

/-- Aeneas 生成の `BuiltInHandlerType` を Quint 仕様（`ValueRules.lean`）の `BuiltInHandlerType` へ写す。 -/
def toQuintHandlerType : BuiltInHandlerType → Quint.ValueRules.Gen.BuiltInHandlerType
  | .Start => .Start
  | .Exit => .Exit
  | .Codergen => .Codergen
  | .WaitHuman => .WaitHuman
  | .Conditional => .Conditional
  | .Parallel => .Parallel
  | .ParallelFanIn => .ParallelFanIn
  | .Tool => .Tool
  | .StackManagerLoop => .StackManagerLoop

-- [lean->req~attractor-shape-handler-type~1]
/-- `Shape::handler_type` は panic せず、Attractor §2.8 の対応表の値を返す。 -/
@[step]
theorem Shape.handler_type_spec (s : Shape) :
    Shape.handler_type s ⦃ h => h = expectedHandlerType s ⦄ := by
  cases s <;> simp only [Shape.handler_type, expectedHandlerType, WP.spec_ok]

/-- `Shape::handler_type` の結果は対応表を `ok` で包んだものそのもの。下の系はこの形から導く。 -/
theorem Shape.handler_type_eq (s : Shape) :
    Shape.handler_type s = ok (expectedHandlerType s) := by
  cases s <;> rfl

-- [lean->req~attractor-shape-handler-type~1]
/-- `Shape::handler_type` は panic せず、Quint 仕様（`ValueRules.lean` の `handlerTypeOfShape`）と一致する。 -/
theorem Shape.handler_type_matches_quint (s : Shape) :
    Shape.handler_type s ⦃ h =>
      toQuintHandlerType h = Quint.ValueRules.Gen.handlerTypeOfShape (toQuintShape s) ⦄ := by
  cases s <;>
    simp only [Shape.handler_type, toQuintHandlerType, toQuintShape,
      Quint.ValueRules.Gen.handlerTypeOfShape, WP.spec_ok]

-- [lean->req~attractor-shape-handler-type~1]
/-- 単射: 異なる形が同じ組み込み handler に対応することはない（Quint の `shapeMappingIsBijective`）。 -/
theorem Shape.handler_type_injective (s₁ s₂ : Shape)
    (h : Shape.handler_type s₁ = Shape.handler_type s₂) : s₁ = s₂ := by
  rw [Shape.handler_type_eq, Shape.handler_type_eq, ok.injEq] at h
  cases s₁ <;> cases s₂ <;> first | rfl | cases h

-- [lean->req~attractor-shape-handler-type~1]
/-- 全射: すべての組み込み handler に対応する形が存在する（Quint の `shapeMappingIsBijective`）。 -/
theorem Shape.handler_type_surjective (h : BuiltInHandlerType) :
    ∃ s : Shape, Shape.handler_type s = ok h := by
  cases h
  · exact ⟨.Mdiamond, rfl⟩
  · exact ⟨.Msquare, rfl⟩
  · exact ⟨.Box, rfl⟩
  · exact ⟨.Hexagon, rfl⟩
  · exact ⟨.Diamond, rfl⟩
  · exact ⟨.Component, rfl⟩
  · exact ⟨.Tripleoctagon, rfl⟩
  · exact ⟨.Parallelogram, rfl⟩
  · exact ⟨.House, rfl⟩

-- [lean->req~attractor-shape-handler-type~1]
/-- 開始 handler（`Start`）に対応するのは `Mdiamond` だけ（Quint の `terminalHandlersComeFromTerminalShapes`）。 -/
theorem Shape.handler_type_start_iff (s : Shape) :
    Shape.handler_type s = ok .Start ↔ s = .Mdiamond := by
  rw [Shape.handler_type_eq, ok.injEq]
  cases s <;> constructor <;> intro h <;> first | rfl | cases h

-- [lean->req~attractor-shape-handler-type~1]
/-- 終了 handler（`Exit`）に対応するのは `Msquare` だけ（Quint の `terminalHandlersComeFromTerminalShapes`）。 -/
theorem Shape.handler_type_exit_iff (s : Shape) :
    Shape.handler_type s = ok .Exit ↔ s = .Msquare := by
  rw [Shape.handler_type_eq, ok.injEq]
  cases s <;> constructor <;> intro h <;> first | rfl | cases h

end fraktory_domain
