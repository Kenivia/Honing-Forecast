import CPTheory.Luck
import CPTheory.UnsureFirst

/-!
# A target with owned stock

Section 9.2 of `../../problem.tex`, Proposition 12. Owned stock makes a material's price change with use, so
Propositions 5 and 6 don't apply. But counted at any one price up to the market's, with the stock paid out at that
price, everything costs less than it does. That gives a bound, and says how much a plan that is never changed can lose.

* `Stock.le_cost`: the line under what a material costs. `Stock.spare`: how far under.
* `owned_ge_set`, `owned_ge_first`: no policy costs less than the cheapest set (unsure projects first) at such
  prices, less what the stock is worth at them.
* `owned_loss_le`: following that set loses at most the spare, on average. `spare_eq`, `spare_le_spread`: that is the
  market price times half the spread of a material's use, if on average just what is owned is used.
* `unsure_first_used_up`: from where the stock is used up on, prices are fixed and Proposition 6 holds again.
* `Examples/Swap.lean`: the prices have to be the same for all sets. Picked for each set by itself they give no bound.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W]

namespace Stock

/-- What the stock is worth if a unit counts `p`: units that can be sold only for what `p` is over their sale price. -/
def credit (m : Stock W) (p : W) : W := p * m.bound + max (p - m.sell) 0 * m.tradable

/-- What use costs over the line at `p`. -/
def spare (m : Stock W) (p u : W) : W := m.cost u - (p * u - m.credit p)

/-- At one price up to the market's, less the stock at that price, a material costs no more than it does. -/
theorem le_cost (m : Stock W) {p : W} (h0 : 0 ≤ p) (h1 : p ≤ m.buy) (u : W) : p * u - m.credit p ≤ m.cost u := by
  rw [cost_eq, credit]
  have a := m.sell_nonneg
  have b := sub_nonneg.2 m.sell_le_buy
  have x1 := le_max_left (u - m.bound) 0
  have x2 := le_max_right (u - m.bound) 0
  have y1 := le_max_left (u - (m.bound + m.tradable)) 0
  have y2 := le_max_right (u - (m.bound + m.tradable)) 0
  rcases le_total p m.sell with h | h
  · rw [max_eq_right (sub_nonpos.2 h)]
    nlinarith [mul_le_mul_of_nonneg_left x1 h0, mul_le_mul_of_nonneg_right h x2, mul_nonneg b y2]
  · rw [max_eq_left (sub_nonneg.2 h)]
    nlinarith [mul_le_mul_of_nonneg_left x1 a, mul_le_mul_of_nonneg_left y1 (sub_nonneg.2 h),
      mul_le_mul_of_nonneg_right (sub_le_sub_right h1 m.sell) y2]

theorem spare_nonneg (m : Stock W) {p : W} (h0 : 0 ≤ p) (h1 : p ≤ m.buy) (u : W) : 0 ≤ m.spare p u :=
  sub_nonneg.2 (m.le_cost h0 h1 u)

/-- Past what is owned every unit costs the market price. -/
theorem cost_used_up (m : Stock W) {u d : W} (hu : m.bound + m.tradable ≤ u) (hd : 0 ≤ d) :
    m.cost (u + d) = m.cost u + m.buy * d := by
  have ht := m.tradable_nonneg
  rw [cost_eq, cost_eq, max_eq_left (by linarith), max_eq_left (by linarith), max_eq_left (by linarith), max_eq_left (by linarith)]
  ring

/-- With nothing that can be sold: all bought units at the market price, less `p` for each over what is owned. -/
theorem spare_eq (m : Stock W) (ht : m.tradable = 0) (p u : W) :
    m.spare p u = m.buy * max (u - m.bound) 0 + -p * (u - m.bound) := by
  rw [spare, cost_eq, credit, ht]
  simp only [add_zero, mul_zero]
  ring

end Stock

variable {M : Type} [Fintype M]

/-- Everything used, a unit of each material at its own price `q`. -/
def atPrices (q : M → W) (u : M → W) : W := ∑ m, q m * u m

def credits (stock : M → Stock W) (q : M → W) : W := ∑ m, (stock m).credit (q m)

theorem atPrices_le (stock : M → Stock W) {q : M → W} (h : ∀ m, 0 ≤ q m ∧ q m ≤ (stock m).buy) (u : M → W) :
    atPrices q u - credits stock q ≤ totalCost stock u := by
  rw [atPrices, credits, ← Finset.sum_sub_distrib]
  exact Finset.sum_le_sum fun m _ => (stock m).le_cost (h m).1 (h m).2 (u m)

theorem totalCost_eq_spare (stock : M → Stock W) (q u : M → W) :
    totalCost stock u = (atPrices q u - credits stock q) + ∑ m, (stock m).spare (q m) (u m) := by
  simp only [totalCost, atPrices, credits, Stock.spare, ← Finset.sum_sub_distrib, ← Finset.sum_add_distrib]
  exact Finset.sum_congr rfl fun m _ => by ring

variable [CharZero W] [Archimedean W]

section

variable {K : Type} [Fintype K] [DecidableEq K] {p : K → Project W M} {q : M → W}

/-- What an action costs at these prices. -/
def costAt (p : K → Project W M) (q : M → W) (k : K) (x : (p k).X) (a : (p k).A) : W := atPrices q ((p k).use x a)

theorem flat_atPrices : Flat p (costAt p q) (atPrices q) Set.univ where
  stays _ _ _ _ _ := Set.mem_univ _
  adds u _ k x a := by simp [atPrices, costAt, mul_add, Finset.sum_add_distrib]

/-- The same for real prices, from where the stock is used up on. -/
theorem flat_used_up (stock : M → Stock W) : Flat p (costAt p fun m => (stock m).buy) (totalCost stock)
    {u | ∀ m, (stock m).bound + (stock m).tradable ≤ u m} where
  stays u hu k x a m := (hu m).trans (le_add_of_nonneg_right ((p k).use_nonneg x a m))
  adds u hu k x a := by
    simp only [totalCost, costAt, atPrices, ← Finset.sum_add_distrib]
    exact Finset.sum_congr rfl fun m _ => (stock m).cost_used_up (hu m) ((p k).use_nonneg x a m)

/-- **So from there on projects of any other kind go first again,** as with nothing owned (Proposition 6). -/
theorem unsure_first_used_up (stock : M → Stock W) {S : ∀ k, Stages (p k) (costAt p (fun m => (stock m).buy) k)} {T B : Type}
    {Q : Process W T B} {D : T → W} {g : T → (K → ℕ) → W} {t : W} {h : ∀ y, (reaching S (g y) t).Nonempty}
    {x : ∀ k, (p k).X} {y : T} {rank : ∀ k, (p k).X → ℕ} (hE : ∀ k, (p k).Ends (rank k)) (hg : ∀ y, Monotone (g y))
    {r : T → ℕ} (hQ : Q.Ends r) {u : M → W} (hu : ∀ m, (stock m).bound + (stock m).tradable ≤ u m) {n : ℕ}
    (hn : ∑ k, rank k (x k) + r y ≤ n) :
    IsTarget (Q.prod (combine p)) (fun s => g s.1 (levels S s.2.1)) (fun s => D s.1 + totalCost stock s.2.2) t n
      (y, (x, u)) (totalCost stock u + firstCost Q D S g t h x (r y) y) :=
  unsure_first (flat_used_up stock) hE hg hQ hu hn

variable {stock : M → Stock W} (hq : ∀ m, 0 ≤ q m ∧ q m ≤ (stock m).buy) {S : ∀ k, Stages (p k) (costAt p q k)}
  {f : (K → ℕ) → W} {t : W} {n : ℕ} {x : ∀ k, (p k).X} {v : W}
include hq

/-- **Proposition 12, the bound**: `m` at most what any set that reaches the target costs at prices `q`. Then no policy,
planning again as it likes, costs less than `m` less the stock at those prices. -/
theorem owned_ge_set {m : W} (hm : ∀ j, (∀ k, j k ≤ (S k).top) → t ≤ f j → m ≤ needAll S x j)
    (hv : v ∈ reachCosts (combine p) (fun s => f (levels S s.1)) (fun s => totalCost stock s.2) t n (x, 0)) :
    m - credits stock q ≤ v := by
  obtain ⟨σ, hl, hr, rfl⟩ := hv
  have h1 := le_cost_of_reaches (S := S) flat_atPrices σ x 0 m (Set.mem_univ _) hl hr hm
  have h2 := Strategy.eval_mono (w := fun s : (∀ k, (p k).X) × (M → W) => atPrices q s.2 + -credits stock q)
    (w' := fun s => totalCost stock s.2) (fun s => by linarith [atPrices_le stock hq s.2]) σ (x, 0)
  rw [σ.eval_add, σ.eval_const] at h2
  have h0 : atPrices q (0 : M → W) = 0 := by simp [atPrices]
  linarith

/-- The same with projects of any kind beside those in stages: they first, then the cheapest set, at these prices. -/
theorem owned_ge_first {T B : Type} {Q : Process W T B} {D : T → W} {g : T → (K → ℕ) → W}
    (h : ∀ y, (reaching S (g y) t).Nonempty) {y : T}
    (hv : v ∈ reachCosts (Q.prod (combine p)) (fun s => g s.1 (levels S s.2.1))
      (fun s => D s.1 + totalCost stock s.2.2) t n (y, (x, 0))) :
    firstCost Q D S g t h x n y - credits stock q ≤ v := by
  obtain ⟨σ, hl, hr, rfl⟩ := hv
  have h1 := firstCost_le (Q := Q) (D := D) (S := S) (g := g) (t := t) (h := h) flat_atPrices σ y x 0
    (Set.mem_univ _) hl hr
  have h2 := Strategy.eval_mono
    (w := fun s : T × ((∀ k, (p k).X) × (M → W)) => (D s.1 + atPrices q s.2.2) + -credits stock q)
    (w' := fun s => D s.1 + totalCost stock s.2.2) (fun s => by linarith [atPrices_le stock hq s.2.2]) σ (y, (x, 0))
  rw [σ.eval_add, σ.eval_const] at h2
  have h0 : atPrices q (0 : M → W) = 0 := by simp [atPrices]
  linarith

/-- **Proposition 12, the loss**: a policy that costs no more than `m` at prices `q` loses at most its mean spare, against
any policy that surely reaches the target. -/
theorem owned_loss_le {m : W} (hm : ∀ j, (∀ k, j k ≤ (S k).top) → t ≤ f j → m ≤ needAll S x j)
    (σ : Strategy (combine p) n) (hσ : σ.eval (fun s => atPrices q s.2) (x, 0) ≤ m)
    (hv : v ∈ reachCosts (combine p) (fun s => f (levels S s.1)) (fun s => totalCost stock s.2) t n (x, 0)) :
    σ.eval (fun s => totalCost stock s.2) (x, 0) ≤
      v + σ.eval (fun s => ∑ i, (stock i).spare (q i) (s.2 i)) (x, 0) := by
  have h1 := owned_ge_set hq hm hv
  have h2 : (fun s : (∀ k, (p k).X) × (M → W) => totalCost stock s.2) = fun s =>
      (atPrices q s.2 + -credits stock q) + ∑ i, (stock i).spare (q i) (s.2 i) := by
    funext s
    rw [totalCost_eq_spare stock q]
    ring
  rw [h2, σ.eval_add, σ.eval_add, σ.eval_const]
  linarith

end

/-- **The spare is luck**: if a policy uses on average just what is owned of a material, its spare is at most half the
spread of that use, at the market price (`a`: the root mean square distance of the use from what is owned). -/
theorem spare_le_spread {S A : Type} {P : Process W S A} {n : ℕ} (σ : Strategy P n) (s : S) (m : Stock W)
    (ht : m.tradable = 0) (q : W) (use : S → W) (hu : σ.eval use s = m.bound) {a : W} (ha : 0 < a) :
    σ.eval (fun s => m.spare q (use s)) s ≤
      m.buy * ((σ.eval (fun s => (use s - m.bound) ^ 2) s + a ^ 2) / (4 * a)) := by
  have h1 := overspend_le_spread (C := use) (B := m.bound) ha σ hu.le
  have h2 : σ.eval (fun s => m.spare q (use s)) s =
      m.buy * σ.eval (fun s => max (use s - m.bound) 0) s := by
    simp only [m.spare_eq ht]
    rw [σ.eval_add, σ.eval_mul, σ.eval_mul]
    have : σ.eval (fun s => use s - m.bound) s = 0 := by
      have := σ.eval_add (w := use) (w' := fun _ => -m.bound) s
      rw [σ.eval_const, hu] at this
      simpa [sub_eq_add_neg] using this
    rw [this]
    ring
  rw [h2]
  exact mul_le_mul_of_nonneg_left h1 (m.sell_nonneg.trans m.sell_le_buy)

end CPTheory
