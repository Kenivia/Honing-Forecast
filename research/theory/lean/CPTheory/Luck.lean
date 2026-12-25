import CPTheory.Problems

/-!
# Following a price until the gold runs out

Section 3.2 of `../../problem.tex`: a policy optimal at a price, stopped before the first action that could
pass the budget, against the best policy for the budget.

* `Strategy.cut`: the stopped policy. `cut_eval_le_budget`: it stays within the budget.
* `Process.tight`: 1 where the budget blocks some open action, else 0. Its mean at the end of a play is the
  chance `p` of ending there, which is at least the chance of being stopped.
* `budget_loss_le_unfinished`: the loss by what was left over and what was left undone.
* `budget_loss_le_overspend`: the loss by how far the policy would have overspent.
* `overspend_le_spread`: that by the spread of its cost.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {S A : Type} {P : Process W S A} {F C : S → W} {B l : W} {n : ℕ} {s : S}

/-- 1 where some open action could pass the budget, else 0. -/
def Process.tight (P : Process W S A) (C : S → W) (B : W) (s : S) : W :=
  if ∃ a ∈ P.acts s, ∃ o ∈ (P.law s a).support, B < C (P.move s a o) then 1 else 0

theorem Process.tight_nonneg : 0 ≤ P.tight C B s := by
  unfold Process.tight
  split_ifs <;> simp

namespace Strategy

/-- The same policy, stopped before the first action that could pass the budget. -/
def cut (C : S → W) (B : W) : {n : ℕ} → Strategy P n → S → Strategy P n
  | _, stop, _ => stop
  | _, act a next, s =>
    if ∀ o ∈ (P.law s a).support, C (P.move s a o) ≤ B then
      act a fun o => (next o).cut C B (P.move s a o)
    else stop

theorem cut_legal : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.Legal s → C s ≤ B →
    (σ.cut C B s).Legal s ∧ (σ.cut C B s).Surely (C · ≤ B) s
  | _, stop, _, _, hs => ⟨trivial, hs⟩
  | _, act a next, s, h, hs => by
    unfold cut
    split_ifs with hc
    · have ih := fun o (ho : 0 < (P.law s a).p o) =>
        cut_legal (next o) _ (h.2 o ho) (hc o (by simpa [Findist.support] using ho))
      exact ⟨⟨h.1, fun o ho => (ih o ho).1⟩, fun o ho => (ih o ho).2⟩
    · exact ⟨trivial, hs⟩

/-- What stopping loses: if going on from where the budget blocks an action adds at most `d` on average,
at most `d` times the chance of ending there. -/
theorem eval_le_cut {w : S → W} {d : W} (hd : 0 ≤ d)
    (h : ∀ s, C s ≤ B → P.tight C B s = 1 → ∀ (m : ℕ) (ρ : Strategy P m), ρ.Legal s → ρ.eval w s ≤ w s + d) :
    ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.Legal s → C s ≤ B →
      σ.eval w s ≤ (σ.cut C B s).eval w s + d * (σ.cut C B s).eval (P.tight C B) s := by
  suffices key : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.Legal s → C s ≤ B →
      σ.eval w s ≤ (σ.cut C B s).eval (fun s => w s + d * P.tight C B s) s by
    intro n σ s hσ hs
    have := key σ s hσ hs
    rwa [eval_add, eval_mul] at this
  intro n σ
  induction σ with
  | stop => exact fun s _ _ => le_add_of_nonneg_right (mul_nonneg hd Process.tight_nonneg)
  | act a next ih =>
    intro s hσ hs
    unfold cut
    split_ifs with hc
    · exact expect_mono_supp _ fun o ho =>
        ih o _ (hσ.2 o ho) (hc o (by simpa [Findist.support] using ho))
    · push Not at hc
      have ht : P.tight C B s = 1 := ite_eq_left ⟨a, hσ.1, hc⟩
      simpa only [eval, ht, mul_one] using h s hs ht _ (act a next) hσ

end Strategy

open Strategy

/-- The stopped policy is one the budget allows. -/
theorem cut_eval_le_budget (hC : CostGrows P C) (hs : C s ≤ B) (σ : Strategy P n) (hσ : σ.Legal s) :
    (σ.cut C B s).eval F s ≤ P.budget F C B n s :=
  have h := cut_legal σ s hσ hs
  (budget_isGreatest hC n s hs).2 ⟨_, h.1, h.2, rfl⟩

/-- The gain missed by stopping, if where the budget blocks an action nothing that can still be done is
worth more than `D` at the price `k`. -/
theorem missed_le {k D : W} (hD : 0 ≤ D) (hs : C s ≤ B) (σ : Strategy P n) (hσ : σ.Legal s)
    (h : ∀ s, C s ≤ B → P.tight C B s = 1 → ∀ m, P.priced F C k m s ≤ F s - k * C s + D) :
    σ.eval F s - (σ.cut C B s).eval F s ≤
      k * (σ.eval C s - (σ.cut C B s).eval C s) + D * (σ.cut C B s).eval (P.tight C B) s := by
  have := eval_le_cut (w := fun s => F s - k * C s) hD
    (fun s hs ht m ρ hρ => (P.eval_le_V ρ s hρ).trans (h s hs ht m)) σ s hσ hs
  rw [eval_sub_mul, eval_sub_mul] at this
  linarith

/-- The gold not spent by stopping: what would have been overspent, and at most one more step (`c`) when
stopped. -/
theorem unspent_le {c : W} (hc : 0 ≤ c) (hstep : ∀ s, ∀ a ∈ P.acts s, ∀ s', P.Reach s a s' → C s' ≤ C s + c)
    (hs : C s ≤ B) (σ : Strategy P n) (hσ : σ.Legal s) :
    σ.eval C s - (σ.cut C B s).eval C s ≤
      σ.eval (fun s => max (C s - B) 0) s + c * (σ.cut C B s).eval (P.tight C B) s := by
  have h := eval_le_cut (w := fun s => min (C s) B) hc (fun s hs ht m ρ _ => ?_) σ s hσ hs
  · have h1 : σ.eval C s = σ.eval (fun s => min (C s) B) s + σ.eval (fun s => max (C s - B) 0) s := by
      rw [← eval_add]
      congr 1
      funext s
      rcases le_total (C s) B with h | h <;> simp [h]
    have h2 : (σ.cut C B s).eval (fun s => min (C s) B) s ≤ (σ.cut C B s).eval C s :=
      eval_mono (fun s => min_le_left _ _) _ s
    linarith
  · obtain ⟨a, ha, o, ho, hB⟩ : ∃ a ∈ P.acts s, ∃ o ∈ (P.law s a).support, B < C (P.move s a o) := by
      by_contra hn
      simp [Process.tight, ite_eq_right hn] at ht
    have h1 := hstep s a ha _ ⟨o, by simpa [Findist.support] using ho, rfl⟩
    have h2 : ρ.eval (fun s => min (C s) B) s ≤ B :=
      (eval_mono (fun s => min_le_right _ _) ρ s).trans_eq (ρ.eval_const B s)
    simp only [min_eq_left hs]
    linarith

/-- **The loss by what is left**: the leftover gold at its price, and the value `D` still to be had where
the gold ran out, times the chance of ending there. -/
theorem budget_loss_le_unfinished {D : W} (hl : 0 ≤ l) (hD : 0 ≤ D) (hs : C s ≤ B) (σ : Strategy P n)
    (hσ : σ.Legal s) (hopt : σ.eval (fun s => F s - l * C s) s = P.priced F C l n s)
    (h : ∀ s, C s ≤ B → P.tight C B s = 1 → ∀ m, P.priced F C l m s ≤ F s - l * C s + D) :
    P.budget F C B n s - (σ.cut C B s).eval F s ≤
      l * (B - (σ.cut C B s).eval C s) + D * (σ.cut C B s).eval (P.tight C B) s := by
  linarith [budget_loss_le_leftover hl hs σ hopt, missed_le hD hs σ hσ h]

/-- **The loss by the overspending**: if no action costs more than `c`, and where the gold runs out nothing
gains more than `k` a gold. The first term is 0 for a policy that costs `B` on average. -/
theorem budget_loss_le_overspend {k c : W} (hl : 0 ≤ l) (hk : 0 ≤ k) (hc : 0 ≤ c) (hs : C s ≤ B)
    (hstep : ∀ s, ∀ a ∈ P.acts s, ∀ s', P.Reach s a s' → C s' ≤ C s + c) (σ : Strategy P n)
    (hσ : σ.Legal s) (hopt : σ.eval (fun s => F s - l * C s) s = P.priced F C l n s)
    (h : ∀ s, C s ≤ B → P.tight C B s = 1 → ∀ m, P.priced F C k m s ≤ F s - k * C s) :
    P.budget F C B n s - (σ.cut C B s).eval F s ≤ l * (B - σ.eval C s) +
      k * (σ.eval (fun s => max (C s - B) 0) s + c * (σ.cut C B s).eval (P.tight C B) s) := by
  have h1 := missed_le le_rfl hs σ hσ (D := 0) (by simpa using h)
  linarith [budget_loss_le_leftover hl hs σ hopt,
    mul_le_mul_of_nonneg_left (unspent_le hc hstep hs σ hσ) hk]

/-- **The overspending by the spread**: with `a` the root mean square distance of the cost from `B`, it is
at most `a / 2`. Any other `a` gives a bound too, so no root is needed. -/
theorem overspend_le_spread {a : W} (ha : 0 < a) (σ : Strategy P n) (hB : σ.eval C s ≤ B) :
    σ.eval (fun s => max (C s - B) 0) s ≤ (σ.eval (fun s => (C s - B) ^ 2) s + a ^ 2) / (4 * a) := by
  have h : ∀ x : W, max x 0 ≤ 1 / (4 * a) * x ^ 2 + (1 / 2 * x + a / 4) := fun x => by
    have : 1 / (4 * a) * x ^ 2 + (1 / 2 * x + a / 4) = (x + a) ^ 2 / (4 * a) := by field_simp; ring
    rw [this, le_div_iff₀ (by positivity)]
    rcases le_total x 0 with h | h
    · rw [max_eq_right h]; nlinarith [sq_nonneg (x + a)]
    · rw [max_eq_left h]; nlinarith [sq_nonneg (x - a)]
  have h1 := eval_mono (fun s => h (C s - B)) σ s
  rw [eval_add, eval_mul] at h1
  have h2 : σ.eval (fun s => 1 / 2 * (C s - B) + a / 4) s = 1 / 2 * σ.eval C s + (a / 4 - B / 2) := by
    rw [show (fun s => 1 / 2 * (C s - B) + a / 4) = fun s => 1 / 2 * C s + (a / 4 - B / 2) by
      funext; ring, eval_add, eval_mul, eval_const]
  rw [h2] at h1
  have h3 : (σ.eval (fun s => (C s - B) ^ 2) s + a ^ 2) / (4 * a) =
      1 / (4 * a) * σ.eval (fun s => (C s - B) ^ 2) s + a / 4 := by field_simp
  rw [h3]
  linarith

end CPTheory
