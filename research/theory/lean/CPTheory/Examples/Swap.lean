import CPTheory.Owned

/-!
# One price for all sets, or no bound

Proposition 12 counts owned stock at one price for all sets of stages. Picking the best price for each set by itself looks
like a better bound and is none: how far to go may depend on how much of the stock is left.

A piece with two levels, 2 stones owned, 1 gold each to buy. The first level takes 1 stone or 2, half the time each, and
gives 1; the second takes 1 and gives 1/2. Items give 1/2 for 1/2 gold. For a gain of 3/2 the best is the first level, then
the second if a stone is left, or an item.
-/

namespace CPTheory.Examples.Swap

/-- State: levels done, and whether the first tap failed. Material 0 is stones. -/
def piece : Project ℚ (Fin 2) where
  X := Fin 3 × Bool
  A := Unit
  acts x := if x.1 = 2 then ∅ else {()}
  Out _ := Fin 2
  law x _ := coin (if x.1 = 0 ∧ x.2 = false then 1 / 2 else 1) (by split_ifs <;> norm_num) (by split_ifs <;> norm_num)
  move x _ o := if o = 0 then (x.1 + 1, false) else (x.1, true)
  use _ _ := ![1, 0]
  use_nonneg _ _ := by intro m; fin_cases m <;> simp

/-- Items bought. Material 1 is gold. -/
def items : Project ℚ (Fin 2) where
  X := Fin 4
  A := Unit
  acts x := if x = 3 then ∅ else {()}
  Out _ := Fin 2
  law _ _ := coin 1 (by norm_num) (by norm_num)
  move x _ _ := x + 1
  use _ _ := ![0, 1 / 2]
  use_nonneg _ _ := by intro m; fin_cases m <;> simp

def both : Setup ℚ Bool (Fin 2) where
  project k := bif k then piece else items
  stock m := ⟨if m = 0 then 2 else 0, 0, 1, 1, by split_ifs <;> norm_num, le_rfl, by norm_num, le_rfl⟩
  gain x := match x true, x false with
    | (level, _), n => ![0, 1, 3 / 2] level + (n : Fin 4).val / 2

def start : ∀ k, (both.project k).X
  | true => ((0, false) : Fin 3 × Bool)
  | false => (0 : Fin 4)

/-- By levels of the piece: gain, and stones used on average. -/
def sets : List (ℚ × ℚ) := [(0, 0), (1, 3 / 2), (3 / 2, 5 / 2)]

/-- Prices of a stone, and what stones and stock come to for a set at one. -/
def prices : List ℚ := (List.range 5).map fun i => i / 4
def stones (q used : ℚ) : ℚ := q * used - q * 2
def most (l : List ℚ) : ℚ := l.foldl max (l.headD 0)
def least (l : List ℚ) : ℚ := l.foldl min (l.headD 0)

-- the least mean cost
#guard both.process.missing both.F both.C (3 / 2) 100 6 (start, 0) = 1 / 4
-- the bound at 1 gold for 1 of gain, with one price of a stone for all sets: here the answer itself
#guard 3 / 2 - least (prices.map fun q => most (sets.map fun s => s.1 - stones q s.2)) = 1 / 4
-- with the best price for each set by itself: over the least cost, so no bound
#guard 3 / 2 - most (sets.map fun s => least (prices.map fun q => s.1 - stones q s.2)) = 1 / 2

end CPTheory.Examples.Swap
