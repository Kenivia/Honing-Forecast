import Mathlib.Data.Set.Finite.Lattice
import Mathlib.Tactic

/-!
# One line over finitely many points

The geometry behind the equality in Proposition 1 of `../../problem.tex`. Points are (cost, gain); nothing
here knows about policies.
-/

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W]

/-- Among finitely many points, one of them within `B`: at some price `l`, two of the best points mix to a
cost of exactly `B`, or of at most `B` if the price is 0. -/
theorem exists_price_and_mix {T : Set (W × W)} (hT : T.Finite) {B : W} (h0 : ∃ x ∈ T, x.1 ≤ B) :
    ∃ l t : W, 0 ≤ l ∧ 0 ≤ t ∧ t ≤ 1 ∧ ∃ x ∈ T, ∃ y ∈ T,
      (∀ z ∈ T, z.2 - l * z.1 ≤ x.2 - l * x.1) ∧ (∀ z ∈ T, z.2 - l * z.1 ≤ y.2 - l * y.1) ∧
      t * x.1 + (1 - t) * y.1 ≤ B ∧ (l = 0 ∨ t * x.1 + (1 - t) * y.1 = B) := by
  classical
  lift T to Finset (W × W) using hT
  simp only [Finset.mem_coe] at *
  have hL : (T.filter (·.1 ≤ B)).Nonempty := h0.imp fun x hx => Finset.mem_filter.2 hx
  obtain ⟨a, ha, hmax⟩ := Finset.exists_max_image _ Prod.snd hL
  simp only [Finset.mem_filter, and_imp] at ha hmax
  -- the best point within the budget is the best of all: gold is worth nothing
  by_cases hU : ∀ y ∈ T, B < y.1 → y.2 ≤ a.2
  · have h : ∀ z ∈ T, z.2 - 0 * z.1 ≤ a.2 - 0 * a.1 := fun z hz => by
      have : z.2 ≤ a.2 := (le_or_gt z.1 B).elim (hmax z hz) (hU z hz)
      linarith
    exact ⟨0, 1, le_rfl, zero_le_one, le_rfl, a, ha.1, a, ha.1, h, h, by linarith [ha.2], .inl rfl⟩
  push Not at hU
  obtain ⟨b, hb, hBb, hab⟩ := hU
  -- otherwise: the least slope up to each point past the budget, and the greatest of these
  let slope (x y : W × W) : W := (y.2 - x.2) / (y.1 - x.1)
  choose! m hm hmin using fun y : W × W => Finset.exists_min_image _ (fun x => slope x y) hL
  obtain ⟨y, hy, hymax⟩ := Finset.exists_max_image (T.filter (B < ·.1)) (fun y => slope (m y) y)
    ⟨b, Finset.mem_filter.2 ⟨hb, hBb⟩⟩
  simp only [Finset.mem_filter, and_imp] at hm hmin hy hymax
  obtain ⟨hy, hBy⟩ := hy
  obtain ⟨hx, hxB⟩ := hm y
  set x := m y
  set l := slope x y
  have hd : 0 < y.1 - x.1 := by linarith
  have hlxy : l * (y.1 - x.1) = y.2 - x.2 := div_mul_cancel₀ _ hd.ne'
  have hl0 : 0 ≤ l := by
    refine le_trans (div_nonneg ?_ ?_) (hymax b hb hBb)
    · linarith [hmax _ (hm b).1 (hm b).2]
    · linarith [(hm b).2]
  have low : ∀ z ∈ T, z.1 ≤ B → z.2 - l * z.1 ≤ y.2 - l * y.1 := fun z hz hzB => by
    have := (le_div_iff₀ (by linarith : 0 < y.1 - z.1)).1 (hmin y z hz hzB)
    linarith
  have key : ∀ z ∈ T, z.2 - l * z.1 ≤ y.2 - l * y.1 := fun z hz => by
    rcases le_or_gt z.1 B with hzB | hzB
    · exact low z hz hzB
    · have := (div_le_iff₀ (by linarith [(hm z).2] : 0 < z.1 - (m z).1)).1 (hymax z hz hzB)
      linarith [low _ (hm z).1 (hm z).2]
  have ht : (y.1 - B) / (y.1 - x.1) * (y.1 - x.1) = y.1 - B := div_mul_cancel₀ _ hd.ne'
  have hcost : (y.1 - B) / (y.1 - x.1) * x.1 + (1 - (y.1 - B) / (y.1 - x.1)) * y.1 = B := by linarith
  exact ⟨l, _, hl0, div_nonneg (by linarith) hd.le, (div_le_one hd).2 (by linarith), x, hx, y, hy,
    fun z hz => by linarith [key z hz], key, hcost.le, .inr hcost⟩

end CPTheory
