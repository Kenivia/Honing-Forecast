import Mathlib.Analysis.Convex.Function
import Mathlib.Tactic

/-!
# What the materials used cost

Section 1.3 of `../../problem.tex`: owned units that can't be sold are free, those that can cost their sale
price, the rest the market price.
-/

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W]

/-- What is owned of one material, and its prices. -/
structure Stock (W : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] where
  /-- owned, and can't be sold -/
  bound : W
  /-- owned, and can be sold -/
  tradable : W
  sell : W
  buy : W
  bound_nonneg : 0 ≤ bound
  tradable_nonneg : 0 ≤ tradable
  sell_nonneg : 0 ≤ sell
  sell_le_buy : sell ≤ buy

namespace Stock

/-- Gold lost by using `u` units. -/
def cost (m : Stock W) (u : W) : W :=
  m.sell * max (min u (m.bound + m.tradable) - m.bound) 0 +
    m.buy * max (u - (m.bound + m.tradable)) 0

/-- As two kinks: the price rises by `sell`, then by `buy - sell`. -/
theorem cost_eq (m : Stock W) (u : W) :
    m.cost u = m.sell * max (u - m.bound) 0 +
      (m.buy - m.sell) * max (u - (m.bound + m.tradable)) 0 := by
  have h : max (min u (m.bound + m.tradable) - m.bound) 0 =
      max (u - m.bound) 0 - max (u - (m.bound + m.tradable)) 0 := by
    have ht := m.tradable_nonneg
    rcases le_total u (m.bound + m.tradable) with h | h
    · rw [min_eq_left h, max_eq_right (a := u - (m.bound + m.tradable)) (by linarith), sub_zero]
    · rw [min_eq_right h, max_eq_left (by linarith), max_eq_left (by linarith),
        max_eq_left (by linarith)]
      ring
  rw [cost, h]
  ring

theorem cost_mono (m : Stock W) : Monotone m.cost := by
  intro u v h
  rw [cost_eq, cost_eq]
  have h1 := m.sell_nonneg
  have h2 := sub_nonneg.2 m.sell_le_buy
  gcongr

theorem cost_zero (m : Stock W) : m.cost 0 = 0 := by
  have h1 := m.bound_nonneg
  have h2 := m.tradable_nonneg
  rw [cost_eq, max_eq_right (by linarith), max_eq_right (by linarith)]
  ring

/-- Units cost more the more are used. -/
theorem cost_convex (m : Stock W) : ConvexOn W Set.univ m.cost := by
  have kink : ∀ c : W, ConvexOn W Set.univ fun u => max (u - c) 0 := fun c =>
    ((convexOn_id convex_univ).sub (concaveOn_const c convex_univ)).sup
      (convexOn_const 0 convex_univ)
  have h : m.cost = fun u => m.sell • max (u - m.bound) 0 +
      (m.buy - m.sell) • max (u - (m.bound + m.tradable)) 0 := funext fun u => m.cost_eq u
  rw [h]
  exact ((kink _).smul m.sell_nonneg).add ((kink _).smul (sub_nonneg.2 m.sell_le_buy))

/-- With nothing owned a material costs the same however much is used. -/
theorem cost_of_none (m : Stock W) (hb : m.bound = 0) (ht : m.tradable = 0) {u : W} (hu : 0 ≤ u) :
    m.cost u = m.buy * u := by
  rw [cost_eq, hb, ht]
  simp only [add_zero, sub_zero, max_eq_left hu]
  ring

end Stock

variable {M : Type} [Fintype M]

/-- Gold lost by everything used. -/
def totalCost (stock : M → Stock W) (u : M → W) : W := ∑ m, (stock m).cost (u m)

theorem totalCost_mono (stock : M → Stock W) : Monotone (totalCost stock) := fun _ _ h =>
  Finset.sum_le_sum fun m _ => (stock m).cost_mono (h m)

theorem totalCost_zero (stock : M → Stock W) : totalCost stock 0 = 0 := by
  simp [totalCost, Stock.cost_zero]

end CPTheory
