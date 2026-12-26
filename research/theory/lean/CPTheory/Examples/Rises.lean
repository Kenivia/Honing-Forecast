import CPTheory.Chance

/-!
# Progress that is never lost

Section 10.2 of `../../problem.tex`, Proposition 15. A thing has a level, and lines that are rolled anew at every try and saved
if better. A try raises the level by chance, or surely after so many since it last rose. Lines and level are never lost.

* `value_step`, `value_rise`: one more try behind it, or a level more, is never worth less.
* `go_on`: where going on is right, it still is after another try that brought nothing. So it is left only soon after a
  level or a better roll, never just before a sure rise.
-/

set_option linter.unusedSectionVars false

namespace CPTheory.Examples.Rises

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {L : Type} [FinEnum L] [Nonempty L]

/-- What the rules and prices are: a try costs `cost`; from level `i` it rises with chance `chance i`, surely at the
`count i`-th. -/
structure Rules (W L : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] [FinEnum L] [Nonempty L] where
  top : ℕ
  count : ℕ → ℕ
  chance : ℕ → W
  chance_nonneg : ∀ i, 0 ≤ chance i
  chance_le : ∀ i, chance i ≤ 1
  roll : Findist W L
  cost : W
  /-- what leaving it is worth by level and lines; more at a higher level -/
  leave : ℕ → L → W
  leave_mono : ∀ i l, leave i l ≤ leave (i + 1) l

variable (R : Rules W L)

/-- the better of the saved and the new lines, on average -/
def kept (v : L → W) (l : L) : W := R.roll.expect fun new => max (v l) (v new)

/-- What a try is worth from level `i` with `x` tries since it rose, `v` being what follows. -/
def on (v : ℕ → ℕ → L → W) (i x : ℕ) (l : L) : W :=
  if R.top ≤ i then kept R (v i x) l - R.cost
  else if R.count i ≤ x + 1 then kept R (v (i + 1) 0) l - R.cost
  else R.chance i * kept R (v (i + 1) 0) l + (1 - R.chance i) * kept R (v i (x + 1)) l - R.cost

/-- The most it is worth within `n` more tries. -/
def value : ℕ → ℕ → ℕ → L → W
  | 0, i, _, l => R.leave i l
  | n + 1, i, x, l => max (R.leave i l) (on R (value n) i x l)

variable {R}

theorem kept_mono {v w : L → W} (h : ∀ l, v l ≤ w l) (l : L) : kept R v l ≤ kept R w l :=
  expect_mono_supp _ fun new _ => max_le_max (h l) (h new)

/-- Between two that are both at most `c`. -/
theorem mix_le_of {a b c q : W} (h0 : 0 ≤ q) (h1 : q ≤ 1) (ha : a ≤ c) (hb : b ≤ c) : q * a + (1 - q) * b ≤ c := by
  nlinarith [mul_le_mul_of_nonneg_left ha h0, mul_le_mul_of_nonneg_left hb (sub_nonneg.2 h1)]

theorem le_mix_of {a b c q : W} (h0 : 0 ≤ q) (h1 : q ≤ 1) (ha : c ≤ a) (hb : c ≤ b) : c ≤ q * a + (1 - q) * b := by
  nlinarith [mul_le_mul_of_nonneg_left ha h0, mul_le_mul_of_nonneg_left hb (sub_nonneg.2 h1)]

/-- Going on is worth more the further it is, if what follows is. -/
theorem on_le {v : ℕ → ℕ → L → W} (step : ∀ i x l, v i x l ≤ v i (x + 1) l) (rise : ∀ i x l, v i x l ≤ v (i + 1) 0 l)
    (i x : ℕ) (l : L) : on R v i x l ≤ on R v i (x + 1) l ∧ on R v i x l ≤ on R v (i + 1) 0 l := by
  have k1 : ∀ i x, kept R (v i x) l ≤ kept R (v i (x + 1)) l := fun i x => kept_mono (step i x) l
  have k2 : ∀ i x, kept R (v i x) l ≤ kept R (v (i + 1) 0) l := fun i x => kept_mono (rise i x) l
  have q0 := R.chance_nonneg
  have q1 := R.chance_le
  -- whatever comes of a try from here, it is at most a level more
  have most : on R v i x l ≤ kept R (v (i + 1) 0) l - R.cost := by
    unfold on
    split_ifs
    · linarith [k2 i x]
    · exact le_rfl
    · linarith [mix_le_of (q0 i) (q1 i) (le_refl (kept R (v (i + 1) 0) l)) (k2 i (x + 1))]
  constructor
  · by_cases ht : R.top ≤ i
    · simp only [on, ite_eq_left ht]
      linarith [k1 i x]
    · by_cases h : R.count i ≤ x + 1 + 1
      · refine most.trans (le_of_eq ?_)
        simp only [on, ite_eq_right ht, ite_eq_left h]
      · have h' : ¬ R.count i ≤ x + 1 := by omega
        simp only [on, ite_eq_right ht, ite_eq_right h, ite_eq_right h']
        linarith [mul_le_mul_of_nonneg_left (k1 i (x + 1)) (sub_nonneg.2 (q1 i))]
  · refine most.trans ?_
    unfold on
    split_ifs
    · exact le_rfl
    · linarith [k2 (i + 1) 0]
    · linarith [le_mix_of (q0 (i + 1)) (q1 (i + 1)) (k2 (i + 1) 0) (k1 (i + 1) 0)]

theorem value_mono : ∀ (n i x : ℕ) (l : L), value R n i x l ≤ value R n i (x + 1) l ∧
    value R n i x l ≤ value R n (i + 1) 0 l
  | 0, i, _, l => ⟨le_rfl, R.leave_mono i l⟩
  | n + 1, i, x, l => by
    have h := on_le (R := R) (fun i x l => (value_mono n i x l).1) (fun i x l => (value_mono n i x l).2) i x l
    exact ⟨max_le_max le_rfl h.1, max_le_max (R.leave_mono i l) h.2⟩

/-- **One more try behind it is never worth less.** -/
theorem value_step (n i x : ℕ) (l : L) : value R n i x l ≤ value R n i (x + 1) l := (value_mono n i x l).1

/-- **Nor is a level more.** -/
theorem value_rise (n i x : ℕ) (l : L) : value R n i x l ≤ value R n (i + 1) 0 l := (value_mono n i x l).2

/-- **Where going on is right, it still is after another try that brought nothing.** -/
theorem go_on {n i x : ℕ} {l : L} (h : R.leave i l < value R n i x l) : R.leave i l < value R n i (x + 1) l :=
  h.trans_le (value_step n i x l)

end CPTheory.Examples.Rises
