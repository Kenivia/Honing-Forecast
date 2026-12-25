import CPTheory.Target
import CPTheory.Shortcuts

/-!
# Things found by luck that compete for places

Section 8 of `../../problem.tex`. Things (uncut gems) are bought without limit, worked on in steps whose results
are luck, and the best of them put in a few places. The state is a multiset of things at any stage of work, so its
size has no limit and no table can hold it. Prices bound it instead.

* `Finds`: what can be bought and what can be done to a thing; `Finds.process`: all of them at once, any thing
  worked on at any time.
* `Fair`: a price for a thing at every stage at which no work and nothing for sale is worth its gold.
* `priced_le` (Proposition 8): what a player can ever have is worth at most `κ` and the prices of what they own, if that
  holds for the things as they are. Owned uncut things are counted by the same prices.
* `target_ge_prices`: so every such set of prices bounds the cost of a target from below.
* `places_le`: `κ` for things put in places: at the prices, no place is worth more than its share of `κ`.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {X A K : Type}

/-- Things for sale and the work on them. A state of `X` is a thing at some stage, finished or not. -/
structure Finds (W X A K : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] where
  /-- what can be done to a thing, and what may come of it -/
  work : Process W X A
  cost : X → A → W
  /-- kinds for sale, as many of each as wanted -/
  kinds : Finset K
  Found : K → Type
  [finFound : ∀ k, FinEnum (Found k)]
  [neFound : ∀ k, Nonempty (Found k)]
  law : (k : K) → Findist W (Found k)
  start : (k : K) → Found k → X
  price : K → W

attribute [instance] Finds.finFound Finds.neFound

namespace Finds

variable [DecidableEq X] (D : Finds W X A K)

/-- What is owned, and the gold paid so far. Buy one more, or do something to one that is owned. -/
def process : Process W (Multiset X × W) (K ⊕ (_ : X) × A) where
  acts s := D.kinds.disjSum (s.1.toFinset.sigma D.work.acts)
  Out := Sum.elim D.Found fun a => D.work.Out a.2
  finOut := fun | .inl k => D.finFound k | .inr a => D.work.finOut a.2
  neOut := fun | .inl k => D.neFound k | .inr a => D.work.neOut a.2
  law _ := fun | .inl k => D.law k | .inr a => D.work.law a.1 a.2
  move s := fun
    | .inl k => fun o => (D.start k o ::ₘ s.1, s.2 + D.price k)
    | .inr a => fun o => (D.work.move a.1 a.2 o ::ₘ s.1.erase a.1, s.2 + D.cost a.1 a.2)

/-- Prices at which nothing is worth doing, gold counting `l`: work never raises a price by more than it costs on
average, and what is for sale is priced at most at what it costs. -/
structure Fair (φ : X → W) (l : W) : Prop where
  work : ∀ x, ∀ a ∈ D.work.acts x, D.work.step φ x a ≤ φ x + l * D.cost x a
  sale : ∀ k ∈ D.kinds, (D.law k).expect (fun o => φ (D.start k o)) ≤ l * D.price k

variable {D} {φ : X → W} {l κ t v : W} {F : Multiset X → W}

/-- At fair prices no step is worth its gold. -/
theorem step_le (h : D.Fair φ l) (s : Multiset X × W) (a) (ha : a ∈ D.process.acts s) :
    D.process.step (fun s => κ + (s.1.map φ).sum - l * s.2) s a ≤ κ + (s.1.map φ).sum - l * s.2 := by
  obtain ⟨s, d⟩ := s
  obtain k | ⟨x, a⟩ := a
  · have hk : k ∈ D.kinds := by simpa [process] using ha
    have e : D.process.step (fun s => κ + (s.1.map φ).sum - l * s.2) (s, d) (.inl k) =
        (D.law k).expect fun o => φ (D.start k o) + (κ + (s.map φ).sum - l * (d + D.price k)) :=
      congrArg (D.law k).expect (funext fun o => by simp [process]; ring)
    rw [e, expect_add_const]
    linarith [h.sale k hk]
  · have hx : x ∈ s ∧ a ∈ D.work.acts x := by simpa [process] using ha
    have hs : (s.map φ).sum = φ x + ((s.erase x).map φ).sum := by
      conv_lhs => rw [← Multiset.cons_erase hx.1]
      simp
    have e : D.process.step (fun s => κ + (s.1.map φ).sum - l * s.2) (s, d) (.inr ⟨x, a⟩) =
        (D.work.law x a).expect fun o =>
          φ (D.work.move x a o) + (κ + ((s.erase x).map φ).sum - l * (d + D.cost x a)) :=
      congrArg (D.work.law x a).expect (funext fun o => by simp [process]; ring)
    rw [e, expect_add_const]
    have := h.work x a hx.2
    simp only [Process.step] at this
    linarith

/-- **Proposition 8**: with fair prices that bound what things are worth as they are, no play is worth more than
`κ` and the prices of what is owned at its start. -/
theorem priced_le (h : D.Fair φ l) (hF : ∀ s, F s ≤ κ + (s.map φ).sum) (n : ℕ) (s : Multiset X × W) :
    D.process.priced (fun s => F s.1) Prod.snd l n s ≤ κ + (s.1.map φ).sum - l * s.2 :=
  Process.V_le_of_super (fun s => sub_le_sub_right (hF s.1) _) (step_le h) n s

/-- Fair prices bound the least mean cost of surely reaching `t`, from anything owned. -/
theorem target_ge_prices (h : D.Fair φ l) (hF : ∀ s, F s ≤ κ + (s.map φ).sum) {n : ℕ} {s : Multiset X}
    (hv : v ∈ reachCosts D.process (fun s => F s.1) Prod.snd t n (s, 0)) :
    t - (κ + (s.map φ).sum) ≤ l * v := by
  have h1 := target_ge_priced (l := l) hv
  have h2 := priced_le h hF n (s, 0)
  simp only [mul_zero, sub_zero] at h2
  linarith

end Finds

/-! ### Things in places -/

variable {C : Type} [Fintype C]

/-- What is put where: things from `s`, each at most once, what fits in every place. -/
structure Placed (fits : C → Multiset X → Prop) (s : Multiset X) (T : C → Multiset X) : Prop where
  fits : ∀ c, fits c (T c)
  own : ∑ c, T c ≤ s

/-- If no place is worth more than `z c` and the prices of what is in it, all together are worth at most the sum of
the `z c` and the prices of all that is owned. -/
theorem places_le {fits : C → Multiset X → Prop} {f : C → Multiset X → W} {z : C → W} {φ : X → W}
    (h0 : ∀ x, 0 ≤ φ x) (hz : ∀ c T, fits c T → f c T ≤ z c + (T.map φ).sum) {s : Multiset X}
    {T : C → Multiset X} (h : Placed fits s T) : ∑ c, f c (T c) ≤ ∑ c, z c + (s.map φ).sum := by
  have h1 : ∑ c, f c (T c) ≤ ∑ c, (z c + ((T c).map φ).sum) :=
    Finset.sum_le_sum fun c _ => hz c _ (h.fits c)
  have h2 : ∑ c, ((T c).map φ).sum = ((∑ c, T c).map φ).sum :=
    (map_sum (Multiset.sumAddMonoidHom.comp (Multiset.mapAddMonoidHom φ)) T Finset.univ).symm
  obtain ⟨r, hr⟩ := Multiset.le_iff_exists_add.1 h.own
  have h3 : 0 ≤ (r.map φ).sum := Multiset.sum_nonneg fun y hy => by
    obtain ⟨x, -, rfl⟩ := Multiset.mem_map.1 hy
    exact h0 x
  rw [Finset.sum_add_distrib, h2] at h1
  rw [hr, Multiset.map_add, Multiset.sum_add]
  linarith

end CPTheory
