import CPTheory.Process

/-!
# Processes that don't affect each other

`Process.prod P Q` plays two processes side by side, one action at a time in either. If the final worth is
a sum, so is the value (`prod_value`): each can be solved alone. This is Proposition 2 of
`../../problem.tex` for two processes; `Projects.lean` brings it to groups of projects.
-/

set_option linter.unusedSectionVars false

namespace CPTheory.Process

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {S T A B : Type}

/-- Both processes at once. -/
def prod (P : Process W S A) (Q : Process W T B) : Process W (S × T) (A ⊕ B) where
  acts s := (P.acts s.1).disjSum (Q.acts s.2)
  Out := Sum.elim P.Out Q.Out
  finOut := fun | .inl a => P.finOut a | .inr b => Q.finOut b
  neOut := fun | .inl a => P.neOut a | .inr b => Q.neOut b
  law s := fun | .inl a => P.law s.1 a | .inr b => Q.law s.2 b
  move s := fun | .inl a => fun o => (P.move s.1 a o, s.2) | .inr b => fun o => (s.1, Q.move s.2 b o)

variable {P : Process W S A} {Q : Process W T B} {f : S → W} {g : T → W}

theorem prod_step_inl (h : S × T → W) (s : S) (t : T) (a : A) :
    (P.prod Q).step h (s, t) (.inl a) = P.step (fun s' => h (s', t)) s a := rfl

theorem prod_step_inr (h : S × T → W) (s : S) (t : T) (b : B) :
    (P.prod Q).step h (s, t) (.inr b) = Q.step (fun t' => h (s, t')) t b := rfl

theorem mem_prod_inl {s : S} {t : T} {a : A} :
    Sum.inl a ∈ (P.prod Q).acts (s, t) ↔ a ∈ P.acts s := by simp [prod]

theorem mem_prod_inr {s : S} {t : T} {b : B} :
    Sum.inr b ∈ (P.prod Q).acts (s, t) ↔ b ∈ Q.acts t := by simp [prod]

theorem prod_V_le : ∀ (n : ℕ) (s : S) (t : T),
    (P.prod Q).V (fun x => f x.1 + g x.2) n (s, t) ≤ P.V f n s + Q.V g n t
  | 0, _, _ => le_rfl
  | n + 1, s, t => by
    refine best_le (add_le_add stop_le_best stop_le_best) ?_
    rintro (a | b) h
    · rw [prod_step_inl]
      refine (step_mono fun s' _ => prod_V_le n s' t).trans ?_
      rw [step_add_const]
      exact add_le_add (step_le_best (mem_prod_inl.1 h)) (Q.V_le_succ n t)
    · rw [prod_step_inr]
      refine (step_mono fun t' _ => prod_V_le n s t').trans ?_
      rw [step_const_add]
      exact add_le_add (P.V_le_succ n s) (step_le_best (mem_prod_inr.1 h))

theorem stop_add_le_prod_V : ∀ (n : ℕ) (s : S) (t : T),
    f s + Q.V g n t ≤ (P.prod Q).V (fun x => f x.1 + g x.2) n (s, t)
  | 0, _, _ => le_rfl
  | n + 1, s, t => by
    rcases Q.best_attained g (Q.V g n) t with h | ⟨b, hb, h⟩ <;> simp only [V, h]
    · exact stop_le_best (w := fun x : S × T => f x.1 + g x.2) (s := (s, t))
    · rw [← step_const_add]
      exact (step_mono fun t' _ => stop_add_le_prod_V n s t').trans
        (step_le_best (P := P.prod Q) (s := (s, t)) (mem_prod_inr.2 hb))

theorem le_prod_V : ∀ (m n : ℕ) (s : S) (t : T),
    P.V f m s + Q.V g n t ≤ (P.prod Q).V (fun x => f x.1 + g x.2) (m + n) (s, t)
  | 0, n, s, t => by
    rw [Nat.zero_add]
    exact stop_add_le_prod_V n s t
  | m + 1, n, s, t => by
    rw [Nat.add_right_comm]
    rcases P.best_attained f (P.V f m) s with h | ⟨a, ha, h⟩ <;> simp only [V, h]
    · refine (stop_add_le_prod_V (P := P) (f := f) n s t).trans ?_
      exact (P.prod Q).V_mono_steps (s, t) (by omega : n ≤ m + n + 1)
    · rw [← step_add_const]
      exact (step_mono fun s' _ => le_prod_V m n s' t).trans
        (step_le_best (P := P.prod Q) (s := (s, t)) (mem_prod_inl.2 ha))

/-- **Proposition 2, two processes**: if both end, with steps enough for both the value is the sum. -/
theorem prod_value {rP : S → ℕ} {rQ : T → ℕ} (hP : P.Ends rP) (hQ : Q.Ends rQ) (s : S) (t : T)
    {n : ℕ} (hn : rP s + rQ t ≤ n) :
    (P.prod Q).V (fun x => f x.1 + g x.2) n (s, t) = P.V f (rP s) s + Q.V g (rQ t) t := by
  apply le_antisymm
  · rw [← P.V_eq_of_rank_le hP n s (by omega), ← Q.V_eq_of_rank_le hQ n t (by omega)]
    exact prod_V_le n s t
  · exact (le_prod_V _ _ s t).trans ((P.prod Q).V_mono_steps (s, t) hn)

end CPTheory.Process
