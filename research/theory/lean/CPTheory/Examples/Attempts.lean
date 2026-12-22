import CPTheory.Luck
import CPTheory.Projects

/-!
# The worked example of the statement, and a template for a game system

One project: an attempt costs 1 gold and succeeds with chance 1/10; success is worth 1 %CP. At most 30
attempts, so that it ends. Over `ℚ`, where everything can be computed: the `#guard`s run at every build.
-/

namespace CPTheory.Examples

/-- State: attempts left, and whether one has succeeded. -/
def attempts : Project ℚ Unit where
  X := ℕ × Bool
  A := Unit
  acts x := if x.2 ∨ x.1 = 0 then ∅ else {()}
  Out _ := Fin 2
  law _ _ := coin (1 / 10) (by norm_num) (by norm_num)
  move x _ o := (x.1 - 1, o == 0)
  use _ _ _ := 1
  use_nonneg _ _ _ := by norm_num

theorem attempts_ends : attempts.Ends fun x => x.1 := by
  intro x a ha o _
  have : x.1 ≠ 0 := fun h => by
    simp only [attempts, h, or_true, ite_true] at ha
    exact Finset.notMem_empty _ ha
  simp only [attempts]
  omega

/-- Nothing owned, so a material is gold itself. -/
def gold : Stock ℚ := ⟨0, 0, 1, 1, le_rfl, le_rfl, by norm_num, le_rfl⟩

def toy : Setup ℚ Unit Unit where
  project _ := attempts
  stock _ := gold
  gain x := if (x ()).2 then 1 else 0

def start : ∀ k, (toy.project k).X := fun _ => (30, false)

-- the hard budget: 1 - 0.9 ^ B
#guard toy.budget 0 30 start = 0
#guard toy.budget 3 30 start = 1 - (9 / 10) ^ 3
#guard toy.budget 10 30 start = 1 - (9 / 10) ^ 10

-- priced: never start at G = 5, always go on at G = 20
#guard toy.priced (1 / 5) 30 start = 0
#guard toy.priced (1 / 20) 30 start = (1 - (9 / 10) ^ 30) * (1 - 10 / 20)

-- the price bound at G = 20
#guard toy.budget 10 30 start ≤ toy.priced (1 / 20) 30 start + 1 / 20 * 10

/-- Go on until success. -/
def go : (n : ℕ) → Strategy toy.process n
  | 0 => .stop
  | n + 1 => .act ⟨(), ()⟩ fun o : Fin 2 => if o = 0 then .stop else go n

/-- The same, until 10 gold are gone. -/
def goCut : Strategy toy.process 30 := (go 30).cut toy.C 10 (start, 0)

-- optimal at G = 20, and once stopped as good as the best for the budget: following the price loses nothing
#guard (go 30).eval (fun s => toy.F s - 1 / 20 * toy.C s) (start, 0) = toy.priced (1 / 20) 30 start
#guard goCut.eval toy.F (start, 0) = toy.budget 10 30 start

-- the chance of running out, and the two bounds there (0.33 and 0.36)
def ranOut : ℚ := goCut.eval (toy.process.tight toy.C 10) (start, 0)
def left : ℚ := toy.priced (1 / 20) 20 (fun _ => (20, false))
def overspend : ℚ := (go 30).eval (fun s => max (toy.C s - 10) 0) (start, 0)
#guard ranOut = (9 / 10) ^ 10
#guard |1 / 20 * (10 - goCut.eval toy.C (start, 0)) + left * ranOut - 327 / 1000| < 1 / 1000
#guard |1 / 20 * (10 - (go 30).eval toy.C (start, 0)) + 1 / 10 * (overspend + ranOut) - 362 / 1000| < 1 / 1000

end CPTheory.Examples
