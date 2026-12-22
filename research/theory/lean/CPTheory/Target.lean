import CPTheory.Problems

/-!
# A target instead of a budget

Section 6.1 of `../../problem.tex`: the least mean cost of surely reaching a gain of `t`.

* `IsTarget`: the problem (equation 7); `exists_target`: if some policy surely gets there, there is a best.
* Proposition 4: `target_ge_priced`: every price bounds it from below. `target_loss_le_overshoot`: what a policy optimal at
  a price loses is at most its overshoot at that price. `target_ge_previous`: a policy optimal at a price that
  falls short on average costs no more than the target does.
* `average_inverse`: with both limits only on average, the target and the budget problem are one curve.
* `Process.missing`: missing the target costs `M` gold instead of being forbidden. A lower bound at every `M`
  (`missing_le_target`), and the target problem itself once `M` is large (`missing_eq_target`). It is an
  ordinary value, so all of `Shortcuts.lean` applies, and it can be computed.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {S A : Type}

/-- Mean costs of the policies that end with a gain of `t` or more with probability 1. -/
def reachCosts (P : Process W S A) (F C : S → W) (t : W) (n : ℕ) (s : S) : Set W :=
  {v | ∃ σ : Strategy P n, σ.Legal s ∧ σ.Surely (t ≤ F ·) s ∧ σ.eval C s = v}

/-- `v` is the least mean cost of surely reaching `t` (equation 7). -/
def IsTarget (P : Process W S A) (F C : S → W) (t : W) (n : ℕ) (s : S) (v : W) : Prop :=
  IsLeast (reachCosts P F C t n s) v

variable {P : Process W S A} {F C : S → W} {t l v : W} {n : ℕ} {s : S}

/-- If the target can surely be reached, some policy does it at the least mean cost. -/
theorem exists_target (h : (reachCosts P F C t n s).Nonempty) : ∃ v, IsTarget P F C t n s v := by
  have fin : (reachCosts P F C t n s).Finite :=
    ((points_finite P F C n s).image Prod.fst).subset (by
      rintro _ ⟨σ, hσ, -, rfl⟩
      exact ⟨_, ⟨σ, hσ, rfl⟩, rfl⟩)
  obtain ⟨v, hv, hm⟩ := Set.exists_min_image _ id fin h
  exact ⟨v, hv, hm⟩

theorem surely_imp {q r : S → Prop} (hq : ∀ s, q s → r s) : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    σ.Surely q s → σ.Surely r s
  | _, .stop, s, h => hq s h
  | _, .act _ next, _, h => fun o ho => surely_imp hq (next o) _ (h o ho)

/-- A higher target costs no less. -/
theorem target_mono {t' v' : W} (ht : t ≤ t') (h : IsTarget P F C t n s v)
    (h' : IsTarget P F C t' n s v') : v ≤ v' := by
  obtain ⟨σ, hσ, hr, rfl⟩ := h'.1
  exact h.2 ⟨σ, hσ, surely_imp (fun _ h => ht.trans h) σ s hr, rfl⟩

theorem le_eval_of_surely (σ : Strategy P n) (h : σ.Surely (t ≤ F ·) s) : t ≤ σ.eval F s := by
  rw [← σ.eval_const (P := P) t s]
  exact σ.eval_mono_surely s h

/-- **Every price bounds the target from below**: `T ≥ G (t - V_G)`, here times `l = 1 / G`. -/
theorem target_ge_priced (h : v ∈ reachCosts P F C t n s) : t - P.priced F C l n s ≤ l * v := by
  obtain ⟨σ, hσ, hr, rfl⟩ := h
  have h1 := P.eval_le_V (w := fun s => F s - l * C s) σ s hσ
  rw [σ.eval_sub_mul] at h1
  have h2 := le_eval_of_surely σ hr
  simp only [Process.priced]
  linarith

/-- **The loss is at most the overshoot at the price**: `σ` optimal at `l`, against the best that surely
reaches `t`. Meant for a `σ` that surely reaches `t` itself, though the proof does not need it. -/
theorem target_loss_le_overshoot (σ : Strategy P n)
    (h : σ.eval (fun s => F s - l * C s) s = P.priced F C l n s) (hv : IsTarget P F C t n s v) :
    l * (σ.eval C s - v) ≤ σ.eval F s - t := by
  have := target_ge_priced (l := l) hv.1
  rw [← h, σ.eval_sub_mul] at this
  linarith

/-- A policy optimal at a price that gains `t` or less on average costs no more than the target. So a policy
optimal at the same price that does reach `t` loses at most the difference in cost of the two. -/
theorem target_ge_previous (hl : 0 < l) (ρ : Strategy P n)
    (h : ρ.eval (fun s => F s - l * C s) s = P.priced F C l n s) (hρ : ρ.eval F s ≤ t)
    (hv : IsTarget P F C t n s v) : ρ.eval C s ≤ v := by
  have := target_loss_le_overshoot ρ h hv
  exact sub_nonpos.1 (nonpos_of_mul_nonpos_right (this.trans (sub_nonpos.2 hρ)) hl)

/-! ### The target on average -/

/-- Mean costs of the randomised policies that gain `t` or more on average. -/
def averageCosts (P : Process W S A) (F C : S → W) (t : W) (n : ℕ) (s : S) : Set W :=
  {v | ∃ μ : Mixed P n, μ.Legal s ∧ t ≤ μ.eval F s ∧ μ.eval C s = v}

/-- Reaching the target every time costs no less than reaching it on average. -/
theorem reachCosts_subset_averageCosts :
    reachCosts P F C t n s ⊆ averageCosts P F C t n s := by
  rintro _ ⟨σ, hσ, hr, rfl⟩
  exact ⟨.pure σ, fun _ => hσ, by rw [Mixed.eval_pure]; exact le_eval_of_surely σ hr,
    Mixed.eval_pure σ C s⟩

/-- **On average, the target problem is the budget problem read the other way**: if `v` is the most gain for
`B` gold on average, `B` is the least gold for a gain of `v` on average. As long as some policy gains more
than `v`: past that, more gold buys nothing. -/
theorem average_inverse {B : W} (hs : C s ≤ B) (h : IsAverage P F C B n s v)
    (more : ∃ σ : Strategy P n, σ.Legal s ∧ v < σ.eval F s) :
    IsLeast (averageCosts P F C v n s) B := by
  obtain ⟨l, x, h0, h1, σ, τ, hl, ⟨hσ, -⟩, ⟨hτ, -⟩, -, hB, he, hv⟩ := average_two_policies P F n hs
  have hv := IsGreatest.unique hv h
  rw [hv] at he
  have bound : ∀ μ : Mixed P n, μ.Legal s → μ.eval F s ≤ P.priced F C l n s + l * μ.eval C s :=
    fun μ hμ => average_le_priced hl ⟨μ, hμ, le_rfl, rfl⟩
  have pos : 0 < l := by
    refine hl.lt_of_ne' fun h0 => ?_
    obtain ⟨ρ, hρ, hm⟩ := more
    have := bound (.pure ρ) fun _ => hρ
    rw [Mixed.eval_pure, h0, zero_mul, add_zero] at this
    rw [h0, zero_mul, add_zero] at he
    linarith
  have legal : (Mixed.two x h0 h1 σ τ).Legal s := Fin.forall_fin_two.2 ⟨hσ, hτ⟩
  refine ⟨⟨.two x h0 h1 σ τ, legal, hv.ge, hB.resolve_left pos.ne'⟩, ?_⟩
  rintro _ ⟨μ, hμ, hm, rfl⟩
  exact le_of_mul_le_mul_left (by linarith [bound μ hμ]) pos

/-! ### Missing the target at a price -/

/-- What a play that ends in `s` costs if missing the target costs `M`. -/
def missCost (F C : S → W) (t M : W) (s : S) : W := if t ≤ F s then C s else M

/-- Least mean cost when missing the target costs `M` gold (and what was spent is forgotten). -/
def Process.missing (P : Process W S A) (F C : S → W) (t M : W) (n : ℕ) (s : S) : W :=
  -P.V (fun s => -missCost F C t M s) n s

theorem eval_neg (w : S → W) (σ : Strategy P n) (s : S) :
    σ.eval (fun s => -w s) s = -σ.eval w s := by
  have := σ.eval_mul (-1) (w := w) s
  simpa using this

theorem missing_le_eval (M : W) (σ : Strategy P n) (hσ : σ.Legal s) :
    P.missing F C t M n s ≤ σ.eval (missCost F C t M) s := by
  have := P.eval_le_V (w := fun s => -missCost F C t M s) σ s hσ
  rw [eval_neg] at this
  simp only [Process.missing]
  linarith

theorem eval_missCost (M : W) (σ : Strategy P n) (h : σ.Surely (t ≤ F ·) s) :
    σ.eval (missCost F C t M) s = σ.eval C s :=
  le_antisymm
    (σ.eval_mono_surely s (surely_imp (fun _ h => (ite_eq_left h).le) σ s h))
    (σ.eval_mono_surely s (surely_imp (fun _ h => (ite_eq_left h).ge) σ s h))

/-- A lower bound on the target, whatever missing it costs. -/
theorem missing_le_target (M : W) (h : v ∈ reachCosts P F C t n s) :
    P.missing F C t M n s ≤ v := by
  obtain ⟨σ, hσ, hr, rfl⟩ := h
  exact (missing_le_eval M σ hσ).trans_eq (eval_missCost M σ hr)

/-- The chance of missing is 0 only for a policy that surely reaches the target. -/
theorem surely_of_never_missed : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    σ.eval (fun s => if t ≤ F s then 0 else 1) s ≤ 0 → σ.Surely (t ≤ F ·) s
  | _, .stop, s, h => by
    by_contra hn
    simp only [Strategy.Surely] at hn
    simp only [Strategy.eval, ite_eq_right hn] at h
    exact absurd h (by norm_num)
  | _, .act a next, s, h => by
    intro o ho
    refine surely_of_never_missed (next o) _ ?_
    have nn : ∀ o, 0 ≤ (next o).eval (fun s => if t ≤ F s then (0 : W) else 1) (P.move s a o) := by
      intro o
      refine ((next o).eval_const (P := P) 0 (P.move s a o)).ge.trans ?_
      exact (next o).eval_mono (fun s => by split_ifs <;> norm_num) _
    by_contra hn
    have hn := lt_of_not_ge hn
    have : 0 < (P.law s a).p o * (next o).eval (fun s => if t ≤ F s then (0 : W) else 1)
        (P.move s a o) := mul_pos ho hn
    refine absurd h (not_le.2 (this.trans_le ?_))
    exact Finset.single_le_sum (f := fun o => (P.law s a).p o *
      (next o).eval (fun s => if t ≤ F s then (0 : W) else 1) (P.move s a o))
      (fun o _ => mul_nonneg ((P.law s a).nonneg o) (nn o)) (Finset.mem_univ o)

/-- **A dear enough miss is the same as a sure target.** -/
theorem missing_eq_target (h : IsTarget P F C t n s v) :
    ∃ M₀, ∀ M, M₀ ≤ M → P.missing F C t M n s = v := by
  -- every policy as (mean cost where it gets there, chance of missing): finitely many
  have fin := points_finite P (fun s => if t ≤ F s then 0 else 1) (fun s => if t ≤ F s then C s else 0) n s
  obtain ⟨M₀, hM⟩ := (fin.image fun x => (v - x.1) / x.2).bddAbove
  refine ⟨M₀, fun M hm => le_antisymm (missing_le_target M h.1) ?_⟩
  obtain ⟨σ, hσ, he⟩ := P.exists_optimal (fun s => -missCost F C t M s) n s
  rw [eval_neg] at he
  simp only [Process.missing, ← he, neg_neg]
  by_cases hp : σ.eval (fun s => if t ≤ F s then (0 : W) else 1) s ≤ 0
  · have hr := surely_of_never_missed σ s hp
    rw [eval_missCost M σ hr]
    exact h.2 ⟨σ, hσ, hr, rfl⟩
  · have hp := lt_of_not_ge hp
    have h1 := (hM ⟨_, ⟨σ, hσ, rfl⟩, rfl⟩).trans hm
    rw [div_le_iff₀ hp] at h1
    have h2 : missCost F C t M = fun s =>
        (if t ≤ F s then C s else 0) + M * (if t ≤ F s then 0 else 1) := by
      funext s
      simp only [missCost]
      split_ifs <;> ring
    rw [h2, σ.eval_add, σ.eval_mul]
    linarith

end CPTheory
