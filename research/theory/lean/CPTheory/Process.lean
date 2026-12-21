import CPTheory.Chance

/-!
# Finite decision processes

The recursion (4) of `../../problem.tex`, for any process that ends. Nothing here knows about gold or
combat power. Distributions and expectations are MDPLib's (`Findist`, `𝔼[X // P]`).

* `Process`: what can be done in a state, and what may come of it.
* `Process.V`: the best mean final worth within `n` steps, by recursion.
* `Strategy`: a policy that may answer every result differently; `Strategy.eval` is its mean worth.
* `Process.eval_le_V`, `Process.exists_optimal`: no strategy beats `V`, and one reaches it.
* `Process.V_eq_of_rank_le`: more steps than the process can last change nothing.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]

/-- A decision process. Each action has its own outcomes, with chances given by `law`. States may be
infinitely many: only outcomes are averaged over. -/
structure Process (W S A : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] where
  /-- the actions open in a state (stopping always is, and is not listed) -/
  acts : S → Finset A
  Out : A → Type
  [finOut : ∀ a, FinEnum (Out a)]
  [neOut : ∀ a, Nonempty (Out a)]
  law : S → (a : A) → Findist W (Out a)
  move : S → (a : A) → Out a → S

attribute [instance] Process.finOut Process.neOut

namespace Process

variable {S A : Type} (P : Process W S A)

/-- The mean of `f` after an action. -/
def step (f : S → W) (s : S) (a : A) : W := (P.law s a).expect fun o => f (P.move s a o)

/-- The best of stopping (worth `w s`) and any open action, what follows being worth `f`. -/
def best (w f : S → W) (s : S) : W :=
  (Finset.insertNone (P.acts s)).sup' ⟨none, by simp⟩ fun
    | none => w s
    | some a => P.step f s a

/-- The best mean final worth within `n` steps, a play that ends in `s` being worth `w s`. -/
def V (w : S → W) : ℕ → S → W
  | 0 => w
  | n + 1 => P.best w (V w n)

/-- `s'` may come of `a`. -/
def Reach (s : S) (a : A) (s' : S) : Prop := ∃ o, 0 < (P.law s a).p o ∧ P.move s a o = s'

/-! ### One step -/

variable {P} {w w' f g : S → W} {s : S} {a : A}

theorem stop_le_best : w s ≤ P.best w f s :=
  Finset.le_sup' (fun x : Option A => match x with | none => w s | some a => P.step f s a)
    (by simp : none ∈ Finset.insertNone (P.acts s))

theorem step_le_best (h : a ∈ P.acts s) : P.step f s a ≤ P.best w f s :=
  Finset.le_sup' (fun x : Option A => match x with | none => w s | some a => P.step f s a)
    (by simpa using h : some a ∈ Finset.insertNone (P.acts s))

theorem best_le {c : W} (h0 : w s ≤ c) (h : ∀ a ∈ P.acts s, P.step f s a ≤ c) :
    P.best w f s ≤ c := by
  refine Finset.sup'_le _ _ fun x hx => ?_
  cases x with
  | none => exact h0
  | some a => exact h a (by simpa using hx)

theorem best_attained (P : Process W S A) (w f : S → W) (s : S) :
    P.best w f s = w s ∨ ∃ a ∈ P.acts s, P.best w f s = P.step f s a := by
  obtain ⟨x, hx, h⟩ := Finset.exists_mem_eq_sup' (s := Finset.insertNone (P.acts s))
    ⟨none, by simp⟩ (fun x : Option A => match x with | none => w s | some a => P.step f s a)
  cases x with
  | none => exact .inl h
  | some a => exact .inr ⟨a, by simpa using hx, h⟩

theorem step_mono (h : ∀ s', P.Reach s a s' → f s' ≤ g s') : P.step f s a ≤ P.step g s a :=
  expect_mono_supp _ fun o ho => h _ ⟨o, ho, rfl⟩

theorem step_congr (h : ∀ s', P.Reach s a s' → f s' = g s') : P.step f s a = P.step g s a :=
  expect_congr_supp _ fun o ho => h _ ⟨o, ho, rfl⟩

theorem step_add_const (c : W) : P.step (fun s => f s + c) s a = P.step f s a + c :=
  expect_add_const _ c

theorem step_const_add (c : W) : P.step (fun s => c + f s) s a = c + P.step f s a :=
  expect_const_add _ c

theorem best_mono (hw : w s ≤ w' s) (h : ∀ a ∈ P.acts s, ∀ s', P.Reach s a s' → f s' ≤ g s') :
    P.best w f s ≤ P.best w' g s :=
  best_le (hw.trans stop_le_best) fun _ ha => (step_mono (h _ ha)).trans (step_le_best ha)

theorem best_add_const_le (c : W) :
    P.best (fun s => w s + c) (fun s => f s + c) s ≤ P.best w f s + c :=
  best_le (add_le_add_left (stop_le_best (P := P) (w := w) (f := f)) c) fun a ha => by
    rw [step_add_const]
    exact add_le_add_left (step_le_best ha) c

theorem best_add_const (c : W) :
    P.best (fun s => w s + c) (fun s => f s + c) s = P.best w f s + c := by
  have h := best_add_const_le (P := P) (w := fun s => w s + c) (f := fun s => f s + c) (s := s) (-c)
  simp only [add_neg_cancel_right] at h
  exact le_antisymm (best_add_const_le c) (by linarith)

/-! ### The recursion -/

variable (P)

theorem stop_le_V : ∀ (n : ℕ) (s : S), w s ≤ P.V w n s
  | 0, _ => le_rfl
  | _ + 1, _ => stop_le_best

theorem V_le_succ : ∀ (n : ℕ) (s : S), P.V w n s ≤ P.V w (n + 1) s
  | 0, _ => stop_le_best
  | n + 1, _ => best_mono le_rfl fun _ _ s' _ => V_le_succ n s'

theorem V_mono_steps (s : S) : Monotone fun n => P.V w n s :=
  monotone_nat_of_le_succ fun n => P.V_le_succ n s

/-- Worth more at every end, worth more from every state. -/
theorem V_mono (h : ∀ s, w s ≤ w' s) : ∀ (n : ℕ) (s : S), P.V w n s ≤ P.V w' n s
  | 0, s => h s
  | n + 1, s => best_mono (h s) fun _ _ s' _ => V_mono h n s'

/-- A constant added to every end is added to the value. -/
theorem V_add_const (c : W) : ∀ (n : ℕ) (s : S), P.V (fun s => w s + c) n s = P.V w n s + c
  | 0, _ => rfl
  | n + 1, s => by
    have ih : P.V (fun s => w s + c) n = fun s => P.V w n s + c := funext (V_add_const c n)
    simp only [V, ih, best_add_const]

/-- A process that ends: every action lowers the rank, so there are at most `rank s` steps from `s`. -/
structure Ends (P : Process W S A) (rank : S → ℕ) : Prop where
  lt : ∀ s, ∀ a ∈ P.acts s, ∀ s', P.Reach s a s' → rank s' < rank s

variable {P} in
/-- Steps past the rank change nothing, so `V w (rank s) s` is the value without a limit on steps. -/
theorem V_eq_of_rank_le {rank : S → ℕ} (h : P.Ends rank) :
    ∀ (n : ℕ) (s : S), rank s ≤ n → P.V w n s = P.V w (rank s) s := by
  have succ : ∀ (n : ℕ) (s : S), rank s ≤ n → P.V w (n + 1) s = P.V w n s := by
    intro n
    induction n with
    | zero =>
      intro s hs
      refine le_antisymm (best_le le_rfl fun a ha => ?_) (P.V_le_succ 0 s)
      obtain ⟨o, ho⟩ := exists_pos (P.law s a)
      have := h.lt s a ha _ ⟨o, ho, rfl⟩
      omega
    | succ n ih =>
      intro s hs
      refine le_antisymm (best_mono le_rfl fun a ha s' hs' => ?_) (P.V_le_succ _ s)
      exact (ih s' (by have := h.lt s a ha s' hs'; omega)).le
  intro n s hs
  induction n, hs using Nat.le_induction with
  | base => rfl
  | succ n hn ih => rw [succ n s hn, ih]

end Process

/-! ### Strategies -/

/-- A policy for at most `n` steps: stop, or take an action and go on by what comes of it. It may use
everything seen so far, not only the state. -/
inductive Strategy {S A : Type} (P : Process W S A) : ℕ → Type
  | stop {n : ℕ} : Strategy P n
  | act {n : ℕ} (a : A) (next : P.Out a → Strategy P n) : Strategy P (n + 1)

namespace Strategy

variable {S A : Type} {P : Process W S A} {w w' : S → W}

/-- Mean final worth. -/
def eval (w : S → W) : {n : ℕ} → Strategy P n → S → W
  | _, stop, s => w s
  | _, act a next, s => (P.law s a).expect fun o => (next o).eval w (P.move s a o)

/-- Only takes open actions. -/
def Legal : {n : ℕ} → Strategy P n → S → Prop
  | _, stop, _ => True
  | _, act a next, s => a ∈ P.acts s ∧ ∀ o, 0 < (P.law s a).p o → (next o).Legal (P.move s a o)

/-- Ends in a state satisfying `q` with probability 1. -/
def Surely (q : S → Prop) : {n : ℕ} → Strategy P n → S → Prop
  | _, stop, s => q s
  | _, act a next, s => ∀ o, 0 < (P.law s a).p o → (next o).Surely q (P.move s a o)

theorem eval_mono_surely : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    σ.Surely (fun s => w s ≤ w' s) s → σ.eval w s ≤ σ.eval w' s
  | _, stop, _, h => h
  | _, act _ next, _, h => expect_mono_supp _ fun o ho => eval_mono_surely (next o) _ (h o ho)

theorem eval_mono (h : ∀ s, w s ≤ w' s) : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    σ.eval w s ≤ σ.eval w' s
  | _, stop, s => h s
  | _, act _ next, _ => expect_mono_supp _ fun o _ => eval_mono h (next o) _

theorem eval_add : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    σ.eval (fun s => w s + w' s) s = σ.eval w s + σ.eval w' s
  | _, stop, _ => rfl
  | _, act a next, s => by
    simp only [eval, eval_add (next _)]
    exact Findist.expect_add

theorem eval_mul (c : W) : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    σ.eval (fun s => c * w s) s = c * σ.eval w s
  | _, stop, _ => rfl
  | _, act a next, s => by
    simp only [eval, eval_mul c (next _)]
    exact Findist.expect_smul

theorem eval_const (c : W) : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.eval (fun _ => c) s = c
  | _, stop, _ => rfl
  | _, act a next, s => by
    simp only [eval, eval_const c (next _)]
    exact Findist.expect_const

theorem eval_sub_mul (F C : S → W) (l : W) {n : ℕ} (σ : Strategy P n) (s : S) :
    σ.eval (fun s => F s - l * C s) s = σ.eval F s - l * σ.eval C s := by
  have h1 : (fun s => F s - l * C s) = fun s => F s + (-l) * C s := by funext; ring
  rw [h1, eval_add, eval_mul]
  ring

end Strategy

namespace Process

variable {S A : Type} (P : Process W S A) {w : S → W}

/-- No policy beats the recursion. -/
theorem eval_le_V : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.Legal s → σ.eval w s ≤ P.V w n s
  | _, .stop, s, _ => P.stop_le_V _ s
  | _, .act _ next, _, h =>
    (expect_mono_supp _ fun o ho => eval_le_V (next o) _ (h.2 o ho)).trans (step_le_best h.1)

/-- Some policy reaches it, with no randomising. -/
theorem exists_optimal (w : S → W) :
    ∀ (n : ℕ) (s : S), ∃ σ : Strategy P n, σ.Legal s ∧ σ.eval w s = P.V w n s
  | 0, _ => ⟨.stop, trivial, rfl⟩
  | n + 1, s => by
    choose σ hl he using exists_optimal w n
    rcases P.best_attained w (P.V w n) s with h | ⟨a, ha, h⟩
    · exact ⟨.stop, trivial, h.symm⟩
    · refine ⟨.act a fun o => σ (P.move s a o), ⟨ha, fun o _ => hl _⟩, ?_⟩
      simp only [Strategy.eval, V, h, he, step]

end Process

end CPTheory
