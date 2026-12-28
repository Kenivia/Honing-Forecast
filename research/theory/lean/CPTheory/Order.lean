import CPTheory.Independent
import CPTheory.Shortcuts

/-!
# In which order

Section 11 of `../../problem.tex`. Two systems `P` and `Q` with luck of their own; what an end of both is worth is any
function `w`, so they may share a stat, a stock or a target.

* `clumped`: all of `P` before any of `Q`, with no way back. `blind`: neither sees how the other goes.
* `blind_le_clumped`, `clumped_le_free`: no way back is worth no more than changing over at will, and no less than not looking.
* `free_le_clumped_add`: what an order can lose at most: how far what is left to pay is from a sum over the systems, on average
  where each ends by itself (Proposition 17).
* `Takes`, `sure_first`: what a policy does in any case may be done first (Proposition 18).
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {S T A B : Type} {P : Process W S A} {Q : Process W T B} {w : S × T → W} {f : S → W} {g : T → W}

/-- `P` to its end, then `Q`, which knows how `P` ended. -/
def clumped (P : Process W S A) (Q : Process W T B) (w : S × T → W) (n m : ℕ) (s : S) (t : T) : W :=
  P.V (fun s' => Q.V (fun t' => w (s', t')) m t) n s

/-- Both by policies of their own, neither seeing how the other goes. -/
def blind (w : S × T → W) {n m : ℕ} (σ : Strategy P n) (τ : Strategy Q m) (s : S) (t : T) : W :=
  σ.eval (fun s' => τ.eval (fun t' => w (s', t')) t) s

/-- A policy for the first process, in both. -/
def Strategy.inl {S' A' : Type} {R : Process W S' A'} (Q : Process W T B) : {n : ℕ} → Strategy R n → Strategy (R.prod Q) n
  | _, .stop => .stop
  | _, .act a next => .act (.inl a) fun o => (next o).inl Q

/-- Seeing how the first went is worth something, never less than nothing. -/
theorem blind_le_clumped {n m : ℕ} {σ : Strategy P n} {τ : Strategy Q m} {s : S} {t : T} (hσ : σ.Legal s)
    (hτ : τ.Legal t) : blind w σ τ s t ≤ clumped P Q w n m s t :=
  (σ.eval_mono (fun _ => Q.eval_le_V τ t hτ) s).trans (P.eval_le_V σ s hσ)

/-- Changing over at any time is worth something, never less than nothing. -/
theorem clumped_le_free (w : S × T → W) : ∀ (n m : ℕ) (s : S) (t : T),
    clumped P Q w n m s t ≤ (P.prod Q).V w (n + m) (s, t) := by
  -- `Q` alone from any state is one way to go on
  have alone : ∀ (m : ℕ) (s : S) (t : T), Q.V (fun t' => w (s, t')) m t ≤ (P.prod Q).V w m (s, t) := by
    intro m
    induction m with
    | zero => exact fun _ _ => le_rfl
    | succ m ih =>
      intro s t
      refine Process.best_le (Process.stop_le_best (P := P.prod Q) (w := w) (s := (s, t))) fun b hb => ?_
      refine (Process.step_mono fun t' _ => ih s t').trans ?_
      exact Process.step_le_best (P := P.prod Q) (w := w) (f := (P.prod Q).V w m) (s := (s, t))
        (Process.mem_prod_inr.2 hb)
  intro n
  induction n with
  | zero =>
    intro m s t
    rw [Nat.zero_add]
    exact alone m s t
  | succ n ih =>
    intro m s t
    rw [Nat.add_right_comm]
    have go : ∀ a ∈ P.acts s, P.step (clumped P Q w n m · t) s a ≤ (P.prod Q).V w (n + m + 1) (s, t) := by
      intro a ha
      have h1 : P.step (clumped P Q w n m · t) s a ≤ P.step (fun s' => (P.prod Q).V w (n + m) (s', t)) s a :=
        Process.step_mono fun s' _ => ih m s' t
      have h2 := Process.step_le_best (P := P.prod Q) (w := w) (f := (P.prod Q).V w (n + m)) (s := (s, t))
        (Process.mem_prod_inl.2 ha)
      exact h1.trans h2
    have stop := (alone m s t).trans ((P.prod Q).V_mono_steps (s, t) (by omega : m ≤ n + m + 1))
    exact Process.best_le (P := P) (w := fun s' => Q.V (fun t' => w (s', t')) m t) (f := (clumped P Q w n m · t)) stop go

/-- **Proposition 17**: take any worth `f` of the ends of `P` and `g` of those of `Q` that together are never too little, and
the policies best for each by itself. Then no order of play, changing over at will included, beats either system first by
more than what `f + g` is too much on average where those two policies end. -/
theorem free_le_clumped_add (h : ∀ s t, w (s, t) ≤ f s + g t) {n m : ℕ} {s : S} {t : T} {σ : Strategy P n}
    {τ : Strategy Q m} (hσ : σ.Legal s) (hτ : τ.Legal t) (fσ : σ.eval f s = P.V f n s) (gτ : τ.eval g t = Q.V g m t)
    {rP : S → ℕ} {rQ : T → ℕ} (hP : P.Ends rP) (hQ : Q.Ends rQ) (hn : rP s ≤ n) (hm : rQ t ≤ m) (k : ℕ) :
    (P.prod Q).V w k (s, t) ≤
      clumped P Q w n m s t + blind (fun x => f x.1 + g x.2 - w x) σ τ s t := by
  have top : (P.prod Q).V w k (s, t) ≤ P.V f n s + Q.V g m t := by
    refine ((P.prod Q).V_mono (fun x => h x.1 x.2) k (s, t)).trans ?_
    refine (Process.prod_V_le (P := P) (Q := Q) (f := f) (g := g) k s t).trans (add_le_add ?_ ?_)
    · rcases le_total k n with hk | hk
      · exact P.V_mono_steps s hk
      · rw [P.V_eq_of_rank_le hP k s (hn.trans hk), P.V_eq_of_rank_le hP n s hn]
    · rcases le_total k m with hk | hk
      · exact Q.V_mono_steps t hk
      · rw [Q.V_eq_of_rank_le hQ k t (hm.trans hk), Q.V_eq_of_rank_le hQ m t hm]
  have both : blind (fun x => f x.1 + g x.2 - w x) σ τ s t + blind w σ τ s t = P.V f n s + Q.V g m t := by
    unfold blind
    rw [← σ.eval_add]
    have e : ∀ s', τ.eval (fun t' => f s' + g t' - w (s', t')) t + τ.eval (fun t' => w (s', t')) t = f s' + τ.eval g t := by
      intro s'
      rw [← τ.eval_add]
      have : (fun t' => f s' + g t' - w (s', t') + w (s', t')) = fun t' => f s' + g t' := by
        funext t'
        ring
      rw [this, τ.eval_add, τ.eval_const]
    simp only [e]
    rw [σ.eval_add, σ.eval_const, fσ, gτ]
  have low := blind_le_clumped (w := w) (P := P) (Q := Q) hσ hτ
  linarith

/-! ### What is done in any case -/

/-- Two independent draws may be averaged in either order. -/
theorem expect_comm {Ω Ω' : Type} [FinEnum Ω] [Nonempty Ω] [FinEnum Ω'] [Nonempty Ω'] (p : Findist W Ω) (q : Findist W Ω')
    (X : Ω → Ω' → W) : (p.expect fun o => q.expect fun o' => X o o') = q.expect fun o' => p.expect fun o => X o o' := by
  change ∑ o, p.p o * ∑ o', q.p o' * X o o' = ∑ o', q.p o' * ∑ o, p.p o * X o o'
  simp only [Finset.mul_sum]
  rw [Finset.sum_comm]
  exact Finset.sum_congr rfl fun _ _ => Finset.sum_congr rfl fun _ _ => by ring

namespace Strategy

/-- Allowed one step more. -/
def more : {n : ℕ} → Strategy P n → Strategy P (n + 1)
  | _, .stop => .stop
  | _, .act a next => .act a fun o => (next o).more

theorem eval_more {f : S → W} : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.more.eval f s = σ.eval f s
  | _, .stop, _ => rfl
  | _, .act _ next, _ => congrArg _ (funext fun o => eval_more (next o) _)

theorem legal_more : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.Legal s → σ.more.Legal s
  | _, .stop, _, _ => trivial
  | _, .act _ next, _, h => ⟨h.1, fun o ho => legal_more (next o) _ (h.2 o ho)⟩

/-- However the other system goes, sooner or later the first action on `P` is `a`. -/
def Takes (a : A) : {n : ℕ} → Strategy (P.prod Q) n → S → T → Prop
  | _, .stop, _, _ => False
  | _, .act (.inl a') _, _, _ => a' = a
  | _, .act (.inr b) next, s, t => ∀ o : Q.Out b, 0 < (Q.law t b).p o → (next o).Takes a s (Q.move t b o)

/-- The same policy where `a` is done already and came out as `o`. -/
def past [DecidableEq A] (a : A) (o : P.Out a) : {n : ℕ} → Strategy (P.prod Q) n → Strategy (P.prod Q) n
  | _, .stop => .stop
  | _, .act (.inl a') next => if h : a' = a then (next (h ▸ o : P.Out a')).more else .stop
  | _, .act (.inr b) next => .act (.inr b) fun o' => (next o').past a o

/-- **Proposition 18**: what a policy does in any case may be done first, and all else goes on as before, for the same mean
worth. Whatever the worth is: shared stats, stock and targets included. -/
theorem past_spec [DecidableEq A] (w : S × T → W) (a : A) : ∀ {n : ℕ} (σ : Strategy (P.prod Q) n) (s : S) (t : T),
    σ.Takes a s t → σ.Legal (s, t) →
      (a ∈ P.acts s ∧ ∀ o, 0 < (P.law s a).p o → (σ.past a o).Legal (P.move s a o, t)) ∧
        ((P.law s a).expect fun o => (σ.past a o).eval w (P.move s a o, t)) = σ.eval w (s, t)
  | _, .stop, _, _, h, _ => h.elim
  | _, .act (.inl a') next, s, t, h, hl => by
    have h : a' = a := h
    subst h
    have e : ∀ o, (Strategy.act (P := P.prod Q) (.inl a') next).past a' o = (next o).more := fun o => by simp [past]
    refine ⟨⟨Process.mem_prod_inl.1 hl.1, fun o ho => ?_⟩, ?_⟩
    · rw [e]
      exact legal_more _ _ (hl.2 o ho)
    · simp only [e, eval_more]
      rfl
  | _, .act (.inr b) next, s, t, h, hl => by
    have ih := fun (o' : Q.Out b) (ho' : 0 < (Q.law t b).p o') =>
      past_spec w a (next o') s (Q.move t b o') (h o' ho') (hl.2 o' ho')
    obtain ⟨o₀, h₀⟩ := exists_pos (Q.law t b)
    refine ⟨⟨(ih o₀ h₀).1.1, fun o ho => ⟨Process.mem_prod_inr.2 (Process.mem_prod_inr.1 hl.1), fun o' ho' => ?_⟩⟩, ?_⟩
    · exact (ih o' ho').1.2 o ho
    · change ((P.law s a).expect fun o => (Q.law t b).expect fun o' =>
          ((next o').past a o).eval w (P.move s a o, Q.move t b o')) =
        (Q.law t b).expect fun o' => (next o').eval w (s, Q.move t b o')
      rw [expect_comm]
      exact expect_congr_supp _ fun o' ho' => (ih o' ho').2

end Strategy

/-- So a policy that takes `a` in any case is no better than taking it at once and then doing the best there is. -/
theorem sure_first [DecidableEq A] {n : ℕ} {σ : Strategy (P.prod Q) n} {s : S} {t : T} {a : A} (h : σ.Takes a s t)
    (hl : σ.Legal (s, t)) : σ.eval w (s, t) ≤ (P.prod Q).step ((P.prod Q).V w n) (s, t) (.inl a) := by
  obtain ⟨⟨-, legal⟩, e⟩ := σ.past_spec w a s t h hl
  rw [← e]
  exact expect_mono_supp _ fun o ho => (P.prod Q).eval_le_V _ _ (legal o ho)

end CPTheory
