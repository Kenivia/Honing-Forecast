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

end CPTheory.Examples
