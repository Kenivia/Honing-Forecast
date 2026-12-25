import MDPLib.Probability.Defs

/-!
# Expectations over outcomes that can happen

Small additions to MDPLib's `Findist`: two random variables only need comparing where the chance is above
0. And `coin`, a success or a failure.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]

variable {Ω : Type} [FinEnum Ω] [Nonempty Ω] (P : Findist W Ω) {X Y : Ω → W}

theorem expect_mono_supp (h : ∀ o, 0 < P.p o → X o ≤ Y o) : P.expect X ≤ P.expect Y := by
  change ∑ o, P.p o * X o ≤ ∑ o, P.p o * Y o
  refine Finset.sum_le_sum fun o _ => ?_
  rcases (P.nonneg o).eq_or_lt with h0 | h0
  · have : P.p o = 0 := h0.symm
    simp [this]
  · exact mul_le_mul_of_nonneg_left (h o h0) h0.le

theorem expect_congr_supp (h : ∀ o, 0 < P.p o → X o = Y o) : P.expect X = P.expect Y :=
  le_antisymm (expect_mono_supp P fun o ho => (h o ho).le)
    (expect_mono_supp P fun o ho => (h o ho).ge)

theorem expect_add_const (c : W) : P.expect (fun o => X o + c) = P.expect X + c := by
  have := Findist.expect_add (P := P) (X := X) (Y := fun _ => c)
  rwa [Findist.expect_const] at this

theorem expect_const_add (c : W) : P.expect (fun o => c + X o) = c + P.expect X := by
  simp only [add_comm c, expect_add_const]

theorem exists_pos : ∃ o, 0 < P.p o := by
  by_contra h
  push Not at h
  have h0 : ∀ o, P.p o = 0 := fun o => le_antisymm (h o) (P.nonneg o)
  have := P.sum_eq_one
  simp [dotProduct, h0] at this

/-- Outcome 0 (success) with chance `p`, outcome 1 otherwise. -/
def coin (p : W) (h0 : 0 ≤ p) (h1 : p ≤ 1) : Findist W (Fin 2) where
  p := ![p, 1 - p]
  sum_eq_one := by
    change ∑ i, (1 : W) * ![p, 1 - p] i = 1
    convert Fin.sum_univ_two _
    simp
  nonneg i := by fin_cases i <;> simp [h0, h1]

theorem expect_coin {p : W} {h0 : 0 ≤ p} {h1 : p ≤ 1} (X : Fin 2 → W) :
    (coin p h0 h1).expect X = p * X 0 + (1 - p) * X 1 := by
  change ∑ i, ![p, 1 - p] i * X i = _
  convert Fin.sum_univ_two _ <;> rfl

end CPTheory
