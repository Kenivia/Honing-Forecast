import CPTheory.Process

/-!
# Judging a policy by plays with their luck taken off

Section 7 of `../../problem.tex`, Proposition 7. A play is scored by its final worth, and at every step a guess of
what each result is worth is compared with a mean: guess of what came is taken off, the mean added.

* `Guess`: at every step of a policy a number for each result, and the mean used. Both may depend on all that
  was seen before, never on luck to come: the types don't allow it.
* `play φ`: the mean of `φ (score)` over plays.
* `mean_score`: the mean score is the policy's own mean worth, plus `off`: how far the means used are off.
* `mean_score_of_fair`: with the true means it is right, whatever the policy and however bad the guesses.
* `score_of_knows`: guesses that are right up to a constant leave no luck: every play scores the policy's worth.
* `noise_eq`: the variance of the score is what the errors of the guesses vary by at each step, added up.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]

theorem expect_sub {Ω : Type} [FinEnum Ω] [Nonempty Ω] (P : Findist W Ω) (X Y : Ω → W) :
    P.expect (fun o => X o - Y o) = P.expect X - P.expect Y := by
  have h : P.expect X = P.expect (fun o => (X o - Y o) + Y o) := by simp
  have := Findist.expect_add (P := P) (X := fun o => X o - Y o) (Y := Y)
  rw [h, eq_sub_iff_add_eq]
  exact this.symm

theorem expect_add' {Ω : Type} [FinEnum Ω] [Nonempty Ω] (P : Findist W Ω) (X Y : Ω → W) :
    P.expect (fun o => X o + Y o) = P.expect X + P.expect Y := Findist.expect_add

theorem expect_mul {Ω : Type} [FinEnum Ω] [Nonempty Ω] (P : Findist W Ω) (c : W) (X : Ω → W) :
    P.expect (fun o => c * X o) = c * P.expect X := Findist.expect_smul

namespace Strategy

variable {S A : Type} {P : Process W S A}

/-- For every step of the policy: a number for each result, the mean used for them, and so on after each. -/
def Guess : {n : ℕ} → Strategy P n → Type
  | _, stop => PUnit
  | _, act a next => ((P.Out a → W) × W) × ∀ o, (next o).Guess

/-- The mean of `φ` of a play's score, `sum` being what the steps so far have added to it. -/
def play (φ : W → W) (w : S → W) : {n : ℕ} → (σ : Strategy P n) → σ.Guess → S → W → W
  | _, stop, _, s, sum => φ (w s + sum)
  | _, act a next, g, s, sum => (P.law s a).expect fun o =>
      (next o).play φ w (g.2 o) (P.move s a o) (sum + (g.1.2 - g.1.1 o))

/-- The means used are the true ones, by the chances the results are drawn by. -/
def Fair : {n : ℕ} → (σ : Strategy P n) → σ.Guess → S → Prop
  | _, stop, _, _ => True
  | _, act a next, g, s => g.1.2 = (P.law s a).expect g.1.1 ∧
      ∀ o, 0 < (P.law s a).p o → (next o).Fair (g.2 o) (P.move s a o)

/-- The errors of the means used, added up over a play, on average. -/
def off : {n : ℕ} → (σ : Strategy P n) → σ.Guess → S → W
  | _, stop, _, _ => 0
  | _, act a next, g, s => (g.1.2 - (P.law s a).expect g.1.1) +
      (P.law s a).expect fun o => (next o).off (g.2 o) (P.move s a o)

/-- Every guess is what the policy is worth from there, up to a constant of the step. -/
def Knows (w : S → W) : {n : ℕ} → (σ : Strategy P n) → σ.Guess → S → Prop
  | _, stop, _, _ => True
  | _, act a next, g, s =>
      (∃ c, ∀ o, 0 < (P.law s a).p o → g.1.1 o = (next o).eval w (P.move s a o) + c) ∧
      ∀ o, 0 < (P.law s a).p o → (next o).Knows w (g.2 o) (P.move s a o)

/-- What the errors of the guesses vary by at each step, added up over a play, on average. -/
def noise (w : S → W) : {n : ℕ} → (σ : Strategy P n) → σ.Guess → S → W
  | _, stop, _, _ => 0
  | _, act a next, g, s =>
      let d := fun o => g.1.1 o - (next o).eval w (P.move s a o)
      ((P.law s a).expect fun o => (d o - (P.law s a).expect d) ^ 2) +
        (P.law s a).expect fun o => (next o).noise w (g.2 o) (P.move s a o)

/-- The mean score is what the policy is worth, plus the errors of the means used. -/
theorem mean_score (w : S → W) : ∀ {n : ℕ} (σ : Strategy P n) (g : σ.Guess) (s : S) (sum : W),
    σ.play id w g s sum = σ.eval w s + sum + σ.off g s
  | _, stop, _, _, _ => by simp [play, eval, off]
  | _, act a next, g, s, sum => by
    simp only [play, eval, off, mean_score w (next _)]
    have h : (P.law s a).expect (fun o => (next o).eval w (P.move s a o) + (sum + (g.1.2 - g.1.1 o)) +
          (next o).off (g.2 o) (P.move s a o)) =
        (P.law s a).expect (fun o => (next o).eval w (P.move s a o)) +
          (sum + (g.1.2 - (P.law s a).expect g.1.1)) +
          (P.law s a).expect (fun o => (next o).off (g.2 o) (P.move s a o)) := by
      rw [expect_add', expect_add', expect_const_add, expect_sub, Findist.expect_const]
    rw [h]
    ring

theorem off_of_fair : ∀ {n : ℕ} (σ : Strategy P n) (g : σ.Guess) (s : S), σ.Fair g s → σ.off g s = 0
  | _, stop, _, _, _ => rfl
  | _, act a next, g, s, h => by
    have h0 : (P.law s a).expect (fun o => (next o).off (g.2 o) (P.move s a o)) =
        (P.law s a).expect (fun _ => 0) :=
      expect_congr_supp _ fun o ho => off_of_fair (next o) _ _ (h.2 o ho)
    simp only [off]
    rw [h0, Findist.expect_const, h.1]
    ring

/-- With the true means the score is right on average: for any policy and any guesses. -/
theorem mean_score_of_fair (w : S → W) {n : ℕ} (σ : Strategy P n) (g : σ.Guess) (s : S)
    (h : σ.Fair g s) : σ.play id w g s 0 = σ.eval w s := by
  rw [mean_score, off_of_fair σ g s h]
  ring

/-- Guesses that are right up to a constant leave no luck: `φ` of the score is `φ` of the worth, for any `φ`. -/
theorem score_of_knows (φ : W → W) (w : S → W) : ∀ {n : ℕ} (σ : Strategy P n) (g : σ.Guess) (s : S) (sum : W),
    σ.Fair g s → σ.Knows w g s → σ.play φ w g s sum = φ (σ.eval w s + sum)
  | _, stop, _, _, _, _, _ => rfl
  | _, act a next, g, s, sum, hf, hk => by
    obtain ⟨⟨c, hc⟩, hk⟩ := hk
    have hm : g.1.2 = (act a next).eval w s + c := by
      rw [hf.1, expect_congr_supp _ hc, expect_add_const]
      rfl
    have h : (act a next).play φ w g s sum =
        (P.law s a).expect fun _ => φ ((act a next).eval w s + sum) :=
      expect_congr_supp _ fun o ho => by
        rw [score_of_knows φ w (next o) _ _ _ (hf.2 o ho) (hk o ho), hc o ho, hm]
        congr 1
        ring
    rw [h, Findist.expect_const]

theorem square_score (w : S → W) (m : W) : ∀ {n : ℕ} (σ : Strategy P n) (g : σ.Guess) (s : S) (sum : W),
    σ.Fair g s → σ.play (fun x => (x - m) ^ 2) w g s sum = σ.noise w g s + (σ.eval w s + sum - m) ^ 2
  | _, stop, _, _, _, _ => by simp [play, eval, noise]
  | _, act a next, g, s, sum, hf => by
    set E := (P.law s a).expect with hE
    set v : P.Out a → W := fun o => (next o).eval w (P.move s a o) with hv
    set d : P.Out a → W := fun o => g.1.1 o - v o with hd
    have hdm : E d = g.1.2 - E v := by rw [hf.1, hd, hE, expect_sub]
    have h : (act a next).play (fun x => (x - m) ^ 2) w g s sum =
        E fun o => (next o).noise w (g.2 o) (P.move s a o) +
          ((d o - E d) ^ 2 + ((-2 * (E v + sum - m)) * (d o - E d) + (E v + sum - m) ^ 2)) :=
      expect_congr_supp _ fun o ho => by
        rw [square_score w m (next o) _ _ _ (hf.2 o ho), hdm]
        simp only [hd, hv]
        ring
    have h0 : E (fun o => d o - E d) = 0 := by
      rw [hE, expect_sub, Findist.expect_const, sub_self]
    rw [h, hE, expect_add', expect_add', expect_add_const, expect_mul, ← hE, h0]
    simp only [noise, eval]
    ring

/-- The variance of the score: only the errors of the guesses are left in it. -/
theorem noise_eq (w : S → W) {n : ℕ} (σ : Strategy P n) (g : σ.Guess) (s : S) (h : σ.Fair g s) :
    σ.play (fun x => (x - σ.eval w s) ^ 2) w g s 0 = σ.noise w g s := by
  rw [square_score w _ σ g s 0 h]
  ring

end Strategy
end CPTheory
