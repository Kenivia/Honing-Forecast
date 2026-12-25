import CPTheory.Problems

/-!
# What a shortcut costs

General bounds for judging a simplification of the problem or of the policy. Each turns a fact about a
single step into one about whole plays. `δ` and `ε` are in the unit of the final worth (%CP).

| Shortcut | Result |
| --- | --- |
| A cheap upper bound `U` on the value | `V_le_of_super` |
| Final worth replaced by an approximation | `V_close`, `loss_of_close` |
| Some actions never considered | `V_le_restrict_add` |
| Any fixed rule for the next step | `Rule.V_le_add` |
| The best step by an approximate value | `Rule.greedy_loss` |
| States merged, or another process played instead | `V_le_of_sim` |

All hold for the budget problem too: use them on `P.within C B`.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {S A T B : Type}

namespace Process

variable {P : Process W S A} {w w' f g : S → W} {s : S}

/-- A bound certificate: `U` is at least what stopping gives, and no action raises it on average. -/
theorem V_le_of_super {U : S → W} (h0 : ∀ s, w s ≤ U s)
    (h : ∀ s, ∀ a ∈ P.acts s, P.step U s a ≤ U s) : ∀ (n : ℕ) (s : S), P.V w n s ≤ U s
  | 0, s => h0 s
  | n + 1, s => best_le (h0 s) fun a ha =>
    (step_mono fun s' _ => V_le_of_super h0 h n s').trans (h s a ha)

/-- Ends misjudged by at most `ε` misjudge every state by at most `ε`. -/
theorem V_close {ε : W} (h : ∀ s, |w s - w' s| ≤ ε) (n : ℕ) (s : S) :
    |P.V w n s - P.V w' n s| ≤ ε := by
  have one : ∀ {w w' : S → W}, (∀ s, |w s - w' s| ≤ ε) → P.V w n s ≤ P.V w' n s + ε := by
    intro w w' h
    rw [← P.V_add_const]
    exact P.V_mono (fun s => by linarith [(abs_le.1 (h s)).2]) n s
  have h1 := one h
  have h2 := one fun s => by rw [abs_sub_comm]; exact h s
  exact abs_le.2 ⟨by linarith, by linarith⟩

/-- A policy that is the best for ends misjudged by at most `ε` loses at most `2 ε`. -/
theorem loss_of_close {ε : W} (h : ∀ s, |w s - w' s| ≤ ε) {n : ℕ} (σ : Strategy P n) (s : S)
    (hσ : σ.eval w' s = P.V w' n s) : P.V w n s ≤ σ.eval w s + 2 * ε := by
  have h1 : σ.eval w' s ≤ σ.eval (fun s => w s + ε) s :=
    Strategy.eval_mono (fun s => by linarith [(abs_le.1 (h s)).1]) σ s
  rw [σ.eval_add, σ.eval_const, hσ] at h1
  linarith [(abs_le.1 (V_close (P := P) h n s)).2]

/-- The best of a step moves by no more than what follows does. -/
theorem best_le_add {ε : W} (hε : 0 ≤ ε) (h : ∀ s, f s ≤ g s + ε) (s : S) :
    P.best w f s ≤ P.best w g s + ε := by
  refine best_le (by linarith [stop_le_best (P := P) (w := w) (f := g) (s := s)]) fun a ha => ?_
  refine (step_mono fun s' _ => h s').trans ?_
  rw [step_add_const]
  exact add_le_add_left (step_le_best ha) ε

/-- Never considering some actions, where one left is always within `δ` of the best, costs at most `δ` a
step. -/
theorem V_le_restrict_add (keep : S → A → Prop) [∀ s a, Decidable (keep s a)] {δ : W} (hδ : 0 ≤ δ)
    (h : ∀ n s, P.best w (P.V w n) s ≤ (P.restrict keep).best w (P.V w n) s + δ) :
    ∀ (n : ℕ) (s : S), P.V w n s ≤ (P.restrict keep).V w n s + n * δ
  | 0, s => by simp [V]
  | n + 1, s => by
    have h1 := best_le_add (P := P.restrict keep) (w := w) (mul_nonneg n.cast_nonneg hδ)
      (V_le_restrict_add keep hδ h n) s
    have h2 := h n s
    simp only [V] at h1 h2 ⊢
    push_cast
    linarith

/-- If `Q` can answer every action of `P` so that the two stay related, and related ends are worth no less
in `Q`, then `Q` is worth no less. Used both ways it shows two processes are worth the same. -/
theorem V_le_of_sim {P : Process W S A} {Q : Process W T B} {w : S → W} {w' : T → W}
    (R : S → T → Prop) (h0 : ∀ s t, R s t → w s ≤ w' t)
    (h : ∀ s t, R s t → ∀ a ∈ P.acts s, ∃ b ∈ Q.acts t, ∀ (f : S → W) (g : T → W),
      (∀ s' t', R s' t' → f s' ≤ g t') → P.step f s a ≤ Q.step g t b) :
    ∀ (n : ℕ) (s : S) (t : T), R s t → P.V w n s ≤ Q.V w' n t
  | 0, s, t, hR => h0 s t hR
  | n + 1, s, t, hR => best_le ((h0 s t hR).trans stop_le_best) fun a ha => by
    obtain ⟨b, hb, hs⟩ := h s t hR a ha
    exact (hs _ _ (V_le_of_sim R h0 h n)).trans (step_le_best hb)

end Process

/-! ### Rules -/

/-- What a policy maker computes: the next action (or none, to stop) by the steps left and the state. -/
abbrev Rule (S A : Type) := ℕ → S → Option A

namespace Rule

open Process

variable (P : Process W S A) (w : S → W)

/-- Worth of one step of the rule, what follows being worth `f`. -/
def once (r : Rule S A) (f : S → W) (n : ℕ) (s : S) : W :=
  match r n s with
  | none => w s
  | some a => P.step f s a

/-- Mean final worth of following the rule. -/
def V (r : Rule S A) : ℕ → S → W
  | 0 => w
  | n + 1 => r.once P w (V r n) (n + 1)

/-- Only picks open actions. -/
def Legal (r : Rule S A) : Prop := ∀ n s a, r n s = some a → a ∈ P.acts s

variable {P w} {r : Rule S A}

theorem once_le_best (hr : r.Legal P) (f : S → W) (n : ℕ) (s : S) :
    r.once P w f n s ≤ P.best w f s := by
  unfold once
  split
  · exact stop_le_best
  · exact step_le_best (hr _ _ _ ‹_›)

theorem once_mono {f g : S → W} (h : ∀ s, f s ≤ g s) (n : ℕ) (s : S) :
    r.once P w f n s ≤ r.once P w g n s := by
  unfold once
  split
  · exact le_rfl
  · exact step_mono fun s' _ => h s'

theorem once_le_add {ε : W} (hε : 0 ≤ ε) {f g : S → W} (h : ∀ s, f s ≤ g s + ε) (n : ℕ) (s : S) :
    r.once P w f n s ≤ r.once P w g n s + ε := by
  unfold once
  split
  · linarith
  · rw [← step_add_const]
    exact step_mono fun s' _ => h s'

/-- A rule is a policy, so it never beats the value. -/
theorem V_le (hr : r.Legal P) : ∀ (n : ℕ) (s : S), r.V P w n s ≤ P.V w n s
  | 0, _ => le_rfl
  | n + 1, s => (once_mono (V_le hr n) _ s).trans (once_le_best hr _ _ s)

/-- **A rule whose every step is within `δ` of the best one, if played perfectly after, loses at most `δ` a
step.** -/
theorem V_le_add {δ : W} (hδ : 0 ≤ δ)
    (h : ∀ n s, P.V w (n + 1) s ≤ r.once P w (P.V w n) (n + 1) s + δ) :
    ∀ (n : ℕ) (s : S), P.V w n s ≤ r.V P w n s + n * δ
  | 0, s => by simp [V, Process.V]
  | n + 1, s => by
    have h1 := h n s
    have h2 := once_le_add (r := r) (P := P) (w := w) (mul_nonneg n.cast_nonneg hδ)
      (V_le_add hδ h n) (n + 1) s
    simp only [V]
    push_cast
    linarith

/-- **Taking the best step by an approximate value `U`, off by at most `ε`, loses at most `2 ε` a step.** -/
theorem greedy_loss {U : ℕ → S → W} {ε : W} (hU : ∀ n s, |U n s - P.V w n s| ≤ ε)
    (hr : ∀ n s, P.best w (U n) s ≤ r.once P w (U n) (n + 1) s) (n : ℕ) (s : S) :
    P.V w n s ≤ r.V P w n s + n * (2 * ε) := by
  have hε : 0 ≤ ε := (abs_nonneg _).trans (hU 0 s)
  refine V_le_add (by linarith) (fun n s => ?_) n s
  have h1 := best_le_add (P := P) (w := w) hε (f := P.V w n) (g := U n)
    (fun s => by linarith [(abs_le.1 (hU n s)).1]) s
  have h2 := once_le_add (r := r) (P := P) (w := w) hε (f := U n) (g := P.V w n)
    (fun s => by linarith [(abs_le.1 (hU n s)).2]) (n + 1) s
  have h3 := hr n s
  simp only [Process.V]
  linarith

end Rule

end CPTheory
