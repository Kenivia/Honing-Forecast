import CPTheory.Projects
import CPTheory.Target

/-!
# Big purchases, no luck: the second example of the statement

Three items, each bought at most once, in units of 100k gold: A costs 6 for 6 %CP, B costs 5 for 4, C costs
5 for 3. With 10 to spend, B and C are best, and no price of gold picks them.
-/

namespace CPTheory.Examples.Lumps

/-- Something bought once at a fixed cost. State: whether it has been. -/
def item (cost : ℚ) (h : 0 ≤ cost) : Project ℚ Unit where
  X := Bool
  A := Unit
  acts x := if x then ∅ else {()}
  Out _ := Fin 1
  law _ _ := Findist.dirac 0
  move _ _ _ := true
  use _ _ _ := cost
  use_nonneg _ _ _ := h

def shop : Setup ℚ (Fin 3) Unit where
  project k := item (![6, 5, 5] k) (by fin_cases k <;> simp)
  stock _ := ⟨0, 0, 1, 1, le_rfl, le_rfl, by norm_num, le_rfl⟩
  gain x := ∑ k, bif x k then ![6, 4, 3] k else 0

def start : ∀ k, (shop.project k).X := fun _ => false

/-- Buy these, in this order. -/
def buy : (l : List (Fin 3)) → Strategy shop.process l.length
  | [] => .stop
  | k :: l => .act ⟨k, ()⟩ fun _ => buy l

def cost (l : List (Fin 3)) : ℚ := (buy l).eval shop.C (start, 0)
def gain (l : List (Fin 3)) : ℚ := (buy l).eval shop.F (start, 0)

#guard (cost [0], gain [0]) = (6, 6)
#guard (cost [0, 1], gain [0, 1]) = (11, 10)
#guard (cost [1, 2], gain [1, 2]) = (10, 7)

-- the hard budget buys B and C
#guard shop.budget 10 3 start = 7

-- A alone and A with B are both optimal at 4/5 (125k gold per %CP), so the average budget is worth 9.2
#guard shop.priced (4 / 5) 3 start = gain [0] - 4 / 5 * cost [0]
#guard shop.priced (4 / 5) 3 start = gain [0, 1] - 4 / 5 * cost [0, 1]
#guard shop.priced (4 / 5) 3 start + 4 / 5 * 10 = 46 / 5

-- A alone loses 1, and its leftover gold allows 3.2
#guard shop.budget 10 3 start - gain [0] = 1
#guard 4 / 5 * (10 - cost [0]) = 16 / 5

-- a target instead: the cheapest set for each, in steps. 7 %CP costs 10, against 7.25 on average
#guard [3, 4, 6, 7, 10, 13].map (fun t => shop.process.missing shop.F shop.C t 100 3 (start, 0)) =
  [5, 5, 6, 10, 11, 16]

/-- At every price, A alone or A with B beats B with C. -/
theorem never_picked (l : ℚ) :
    gain [1, 2] - l * cost [1, 2] < max (gain [0] - l * cost [0]) (gain [0, 1] - l * cost [0, 1]) := by
  have h : gain [1, 2] = 7 ∧ cost [1, 2] = 10 ∧ gain [0] = 6 ∧ cost [0] = 6 ∧ gain [0, 1] = 10 ∧
    cost [0, 1] = 11 := by decide +kernel
  obtain ⟨h1, h2, h3, h4, h5, h6⟩ := h
  rw [h1, h2, h3, h4, h5, h6, lt_max_iff]
  by_contra! h
  linarith [h.1, h.2]

end CPTheory.Examples.Lumps
