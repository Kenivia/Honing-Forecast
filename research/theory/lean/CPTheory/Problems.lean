import CPTheory.Line
import CPTheory.Process

/-!
# The two problems, and how they relate

Sections 2 and 3 of `../../problem.tex`, for any gain `F` and cost `C` of a state.

* `Process.priced`: gold at a price, `l = 1 / G` in %CP per gold (equation 1).
* `Process.budget`: gold with a hard limit `B` (equation 2), as the recursion over the actions that can be
  paid for whatever comes of them. `surely_iff_legal_within`: these are exactly the policies that end
  within the limit with probability 1.
* `IsAverage`: the limit holding only on average, over randomised policies (equation 5).
* Proposition 1: `budget_le_average`, `average_le_priced`, `average_of_priced_optimal`, the equality
  `average_duality`, and `average_two_policies`: two policies optimal at one price are enough.
* What a policy optimal at a price loses against the budget: `budget_loss_le_leftover`,
  `budget_loss_le_next`.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {S A : Type}

namespace Process

/-- The same process with only some of its actions. -/
def restrict (P : Process W S A) (keep : S → A → Prop) [∀ s a, Decidable (keep s a)] :
    Process W S A where
  acts s := (P.acts s).filter (keep s)
  Out := P.Out
  law := P.law
  move := P.move

/-- Only the actions that keep the cost within `B` whatever comes of them. -/
def within (P : Process W S A) (C : S → W) (B : W) : Process W S A :=
  P.restrict fun s a => ∀ o ∈ (P.law s a).support, C (P.move s a o) ≤ B

variable (P : Process W S A) (F C : S → W)

/-- Best mean of the gain less the cost at `l` a gold. -/
def priced (l : W) (n : ℕ) (s : S) : W := P.V (fun s => F s - l * C s) n s

/-- Best mean gain without the cost ever passing `B`. -/
def budget (B : W) (n : ℕ) (s : S) : W := (P.within C B).V F n s

/-- Both at once: a price and a limit (equation 3). -/
def family (l B : W) (n : ℕ) (s : S) : W := (P.within C B).V (fun s => F s - l * C s) n s

variable {P F C}

@[simp] theorem budget_eq_family (B : W) (n : ℕ) (s : S) :
    P.family F C 0 B n s = P.budget F C B n s := by simp [family, budget]

theorem mem_within {B : W} {s : S} {a : A} :
    a ∈ (P.within C B).acts s ↔ a ∈ P.acts s ∧ ∀ s', P.Reach s a s' → C s' ≤ B := by
  simp only [within, restrict, Finset.mem_filter, Findist.support, Finset.mem_univ, true_and,
    Reach, forall_exists_index, and_imp]
  exact and_congr_right fun _ => ⟨fun h _ o ho e => e ▸ h o ho, fun h o ho => h _ o ho rfl⟩

/-- Fewer actions, no more value. -/
theorem V_restrict_le (keep : S → A → Prop) [∀ s a, Decidable (keep s a)] (w : S → W) :
    ∀ (n : ℕ) (s : S), (P.restrict keep).V w n s ≤ P.V w n s
  | 0, _ => le_rfl
  | n + 1, _ => best_le stop_le_best fun a ha =>
    (step_mono (P := P) (a := a) fun s' _ => V_restrict_le keep w n s').trans
      (step_le_best (Finset.mem_filter.1 ha).1)

/-- A larger budget is worth no less. -/
theorem budget_mono {B B' : W} (h : B ≤ B') : ∀ (n : ℕ) (s : S),
    P.budget F C B n s ≤ P.budget F C B' n s
  | 0, _ => le_rfl
  | n + 1, _ => best_le stop_le_best fun a ha =>
    (step_mono (P := P) (a := a) fun s' _ => budget_mono h n s').trans
      (step_le_best (P := P.within C B') (mem_within.2
        ⟨(mem_within.1 ha).1, fun s' hs => ((mem_within.1 ha).2 s' hs).trans h⟩))

/-- The budget takes finitely many values, so as it grows its worth goes up in steps. -/
theorem budget_finite (n : ℕ) (s : S) : (Set.range fun B => P.budget F C B n s).Finite := by
  induction n generalizing s with
  | zero => exact (Set.finite_singleton (F s)).subset (by rintro _ ⟨B, rfl⟩; rfl)
  | succ n ih =>
    have h : (⋃ a ∈ (P.acts s : Set A), (P.law s a).expect '' Set.univ.pi fun o =>
        Set.range fun B => P.budget F C B n (P.move s a o)).Finite :=
      (P.acts s).finite_toSet.biUnion fun a _ => (Set.Finite.pi fun o => ih _).image _
    refine ((Set.finite_singleton (F s)).union h).subset ?_
    rintro _ ⟨B, rfl⟩
    rcases (P.within C B).best_attained F (P.budget F C B n) s with h | ⟨a, ha, h⟩
    · exact .inl h
    · exact .inr (Set.mem_biUnion (mem_within.1 ha).1
        ⟨fun o => P.budget F C B n (P.move s a o), fun o _ => ⟨B, rfl⟩, h.symm⟩)

/-- A price of gold on top of a limit: less by at most what the whole budget is worth. -/
theorem budget_le_family {l B : W} (hl : 0 ≤ l) (n : ℕ) (s : S) (hs : C s ≤ B) :
    P.budget F C B n s ≤ P.family F C l B n s + l * B := by
  induction n generalizing s with
  | zero =>
    have := mul_le_mul_of_nonneg_left hs hl
    simp only [budget, family, V]
    linarith
  | succ n ih =>
    refine best_le ?_ fun a ha => ?_
    · have h1 := mul_le_mul_of_nonneg_left hs hl
      have h2 := (P.within C B).stop_le_V (w := fun s => F s - l * C s) (n + 1) s
      simp only [family]
      linarith
    · calc (P.within C B).step ((P.within C B).V F n) s a
          ≤ (P.within C B).step (fun s' => P.family F C l B n s' + l * B) s a :=
            step_mono fun s' h' => ih s' ((mem_within.1 ha).2 s' h')
        _ = (P.within C B).step (P.family F C l B n) s a + l * B := step_add_const _
        _ ≤ _ := add_le_add_left (step_le_best (w := fun s => F s - l * C s) ha) _

/-- **The priced problem bounds the budget problem**, at every price. -/
theorem budget_le_priced {l B : W} (hl : 0 ≤ l) (n : ℕ) (s : S) (hs : C s ≤ B) :
    P.budget F C B n s ≤ P.priced F C l n s + l * B :=
  (budget_le_family hl n s hs).trans (add_le_add_left (V_restrict_le _ _ n s) _)

end Process

/-! ### The hard limit is the one of the statement -/

/-- Spending is never undone. -/
def CostGrows (P : Process W S A) (C : S → W) : Prop :=
  ∀ s, ∀ a ∈ P.acts s, ∀ s', P.Reach s a s' → C s ≤ C s'

namespace Strategy

variable {P : Process W S A} {C F : S → W} {B : W}

/-- The same policy in a process with fewer actions. -/
def toWithin (C : S → W) (B : W) : {n : ℕ} → Strategy P n → Strategy (P.within C B) n
  | _, stop => stop
  | _, act a next => act a fun o => (next o).toWithin C B

theorem eval_toWithin : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    (σ.toWithin C B).eval F s = σ.eval F s
  | _, stop, _ => rfl
  | _, act a next, s =>
    congrArg (P.law s a).expect (funext fun o => eval_toWithin (next o) (P.move s a o))

theorem cost_le_of_surely (hC : CostGrows P C) : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    σ.Legal s → σ.Surely (C · ≤ B) s → C s ≤ B
  | _, stop, _, _, h => h
  | _, act a next, s, hl, h => by
    obtain ⟨o, ho⟩ := exists_pos (P.law s a)
    exact (hC s a hl.1 _ ⟨o, ho, rfl⟩).trans
      (cost_le_of_surely hC (next o) _ (hl.2 o ho) (h o ho))

/-- Checking the limit at the end or before every action is the same. -/
theorem surely_iff_legal_within (hC : CostGrows P C) : ∀ {n : ℕ} (σ : Strategy P n) (s : S),
    C s ≤ B → (σ.Legal s ∧ σ.Surely (C · ≤ B) s ↔ (σ.toWithin C B).Legal s)
  | _, stop, _, hs => ⟨fun _ => trivial, fun _ => ⟨trivial, hs⟩⟩
  | _, act a next, s, hs => by
    constructor
    · rintro ⟨hl, h⟩
      refine ⟨Process.mem_within.2 ⟨hl.1, ?_⟩, fun o ho => ?_⟩
      · rintro _ ⟨o, ho, rfl⟩
        exact cost_le_of_surely hC (next o) _ (hl.2 o ho) (h o ho)
      · exact (surely_iff_legal_within hC (next o) _
          (cost_le_of_surely hC (next o) _ (hl.2 o ho) (h o ho))).1 ⟨hl.2 o ho, h o ho⟩
    · rintro ⟨ha, h⟩
      have ha := Process.mem_within.1 ha
      have := fun o ho => (surely_iff_legal_within hC (next o) _ (ha.2 _ ⟨o, ho, rfl⟩)).2 (h o ho)
      exact ⟨⟨ha.1, fun o ho => (this o ho).1⟩, fun o ho => (this o ho).2⟩

/-- A policy of the process with fewer actions, in the whole one. -/
def ofWithin {C : S → W} {B : W} : {n : ℕ} → Strategy (P.within C B) n → Strategy P n
  | _, stop => stop
  | _, act a next => act a fun o => (next o).ofWithin

theorem toWithin_ofWithin : ∀ {n : ℕ} (σ : Strategy (P.within C B) n),
    σ.ofWithin.toWithin C B = σ
  | _, stop => rfl
  | _, act a next => by simp only [ofWithin, toWithin, toWithin_ofWithin (next _)]

end Strategy

/-- **`budget` is equation (2)**: the greatest mean gain of a policy that ends within `B` with
probability 1. -/
theorem budget_isGreatest {P : Process W S A} {F C : S → W} {B : W} (hC : CostGrows P C) (n : ℕ)
    (s : S) (hs : C s ≤ B) :
    IsGreatest {v | ∃ σ : Strategy P n, σ.Legal s ∧ σ.Surely (C · ≤ B) s ∧ σ.eval F s = v}
      (P.budget F C B n s) := by
  constructor
  · obtain ⟨σ, hl, he⟩ := (P.within C B).exists_optimal F n s
    have h := (Strategy.surely_iff_legal_within hC σ.ofWithin s hs).2
      (by rwa [Strategy.toWithin_ofWithin])
    refine ⟨σ.ofWithin, h.1, h.2, ?_⟩
    rw [← Strategy.eval_toWithin (C := C) (B := B), Strategy.toWithin_ofWithin, he]
    rfl
  · rintro _ ⟨σ, hl, hB, rfl⟩
    rw [← Strategy.eval_toWithin (C := C) (B := B)]
    exact Process.eval_le_V _ _ _ ((Strategy.surely_iff_legal_within hC σ s hs).1 ⟨hl, hB⟩)

/-! ### What following a price loses -/

section Loss

variable {P : Process W S A} {F C : S → W} {B l : W} {n : ℕ} {s : S}

/-- **The loss is at most the leftover gold at its price**: a policy optimal at `l`, against the best within
`B`. Meant for a policy that stays within `B` itself, though the proof does not need it. -/
theorem budget_loss_le_leftover (hl : 0 ≤ l) (hs : C s ≤ B) (σ : Strategy P n)
    (h : σ.eval (fun s => F s - l * C s) s = P.priced F C l n s) :
    P.budget F C B n s - σ.eval F s ≤ l * (B - σ.eval C s) := by
  have := Process.budget_le_priced (P := P) (F := F) hl n s hs
  rw [← h, σ.eval_sub_mul] at this
  linarith

/-- **The loss is at most the next step up**: `τ`, optimal at the same price, costs `B` or more on average.
Then the budget is worth no more than `τ`, and `σ` loses at most what `τ` gains over it. -/
theorem budget_loss_le_next (hl : 0 ≤ l) (hs : C s ≤ B) (σ τ : Strategy P n)
    (h : τ.eval (fun s => F s - l * C s) s = P.priced F C l n s) (hτ : B ≤ τ.eval C s) :
    P.budget F C B n s - σ.eval F s ≤ τ.eval F s - σ.eval F s := by
  have := mul_nonneg hl (sub_nonneg.2 hτ)
  linarith [budget_loss_le_leftover (F := F) hl hs τ h]

end Loss

/-! ### The limit on average -/

/-- A policy picked at random before the first step. Randomising later gives no other means, as every
choice can be drawn beforehand. -/
structure Mixed (P : Process W S A) (n : ℕ) where
  m : ℕ
  chance : Findist W (Fin (m + 1))
  pick : Fin (m + 1) → Strategy P n

namespace Mixed

variable {P : Process W S A} {n : ℕ}

def eval (μ : Mixed P n) (w : S → W) (s : S) : W := μ.chance.expect fun i => (μ.pick i).eval w s

def Legal (μ : Mixed P n) (s : S) : Prop := ∀ i, (μ.pick i).Legal s

def pure (σ : Strategy P n) : Mixed P n := ⟨0, Findist.dirac 0, fun _ => σ⟩

@[simp] theorem eval_pure (σ : Strategy P n) (w : S → W) (s : S) : (pure σ).eval w s = σ.eval w s :=
  Findist.expect_const (P := Findist.dirac 0) (c := σ.eval w s)

/-- `σ` with chance `t`, else `τ`. -/
def two (t : W) (h0 : 0 ≤ t) (h1 : t ≤ 1) (σ τ : Strategy P n) : Mixed P n :=
  ⟨1, coin t h0 h1, ![σ, τ]⟩

theorem eval_two {t : W} {h0 : 0 ≤ t} {h1 : t ≤ 1} {σ τ : Strategy P n} (w : S → W) (s : S) :
    (two t h0 h1 σ τ).eval w s = t * σ.eval w s + (1 - t) * τ.eval w s :=
  expect_coin (h0 := h0) (h1 := h1) _

theorem eval_sub_mul (μ : Mixed P n) (F C : S → W) (l : W) (s : S) :
    μ.eval (fun s => F s - l * C s) s = μ.eval F s - l * μ.eval C s := by
  have h : (fun i => (μ.pick i).eval (fun s => F s - l * C s) s) =
      (fun i => (μ.pick i).eval F s) + (-l) • fun i => (μ.pick i).eval C s := by
    funext i
    simp only [Strategy.eval_sub_mul, Pi.add_apply, Pi.smul_apply, smul_eq_mul]
    ring
  simp only [eval, h, Findist.expect_add, Findist.expect_smul]
  ring

theorem eval_le_V (μ : Mixed P n) {w : S → W} {s : S} (h : μ.Legal s) : μ.eval w s ≤ P.V w n s :=
  (expect_mono_supp _ fun i _ => P.eval_le_V _ _ (h i)).trans_eq Findist.expect_const

end Mixed

/-- What randomised policies costing at most `B` on average can gain. -/
def averageGains (P : Process W S A) (F C : S → W) (B : W) (n : ℕ) (s : S) : Set W :=
  {v | ∃ μ : Mixed P n, μ.Legal s ∧ μ.eval C s ≤ B ∧ μ.eval F s = v}

/-- `v` is the best mean gain when the limit only has to hold on average (equation 5). -/
def IsAverage (P : Process W S A) (F C : S → W) (B : W) (n : ℕ) (s : S) (v : W) : Prop :=
  IsGreatest (averageGains P F C B n s) v

variable {P : Process W S A} {F C : S → W} {B : W} {n : ℕ} {s : S}

theorem budget_mem_averageGains (hC : CostGrows P C) (hs : C s ≤ B) :
    P.budget F C B n s ∈ averageGains P F C B n s := by
  obtain ⟨σ, hl, hB, he⟩ := (budget_isGreatest (F := F) hC n s hs).1
  refine ⟨.pure σ, fun _ => hl, ?_, by rw [Mixed.eval_pure, he]⟩
  rw [Mixed.eval_pure, ← σ.eval_const (P := P) B s]
  exact σ.eval_mono_surely s hB

/-- A limit on every play gives no more than one on average. -/
theorem budget_le_average {v : W} (hC : CostGrows P C) (hs : C s ≤ B) (h : IsAverage P F C B n s v) :
    P.budget F C B n s ≤ v :=
  h.2 (budget_mem_averageGains hC hs)

/-- Every price bounds the average budget. -/
theorem average_le_priced {v l : W} (hl : 0 ≤ l) (h : v ∈ averageGains P F C B n s) :
    v ≤ P.priced F C l n s + l * B := by
  obtain ⟨μ, hμ, hB, rfl⟩ := h
  have h1 := μ.eval_le_V (w := fun s => F s - l * C s) hμ
  rw [μ.eval_sub_mul] at h1
  have h2 := mul_le_mul_of_nonneg_left hB hl
  simp only [Process.priced]
  linarith

/-- A policy optimal at some price is optimal for the average budget it spends. -/
theorem average_of_priced_optimal {l : W} (hl : 0 ≤ l) (μ : Mixed P n) (hμ : μ.Legal s)
    (h : μ.eval (fun s => F s - l * C s) s = P.priced F C l n s) :
    IsAverage P F C (μ.eval C s) n s (μ.eval F s) := by
  refine ⟨⟨μ, hμ, le_rfl, rfl⟩, fun v hv => ?_⟩
  have := average_le_priced hl hv
  rw [← h, μ.eval_sub_mul] at this
  linarith

/-- Mean cost and mean gain of every policy. -/
def points (P : Process W S A) (F C : S → W) (n : ℕ) (s : S) : Set (W × W) :=
  {x | ∃ σ : Strategy P n, σ.Legal s ∧ (σ.eval C s, σ.eval F s) = x}

theorem points_finite (P : Process W S A) (F C : S → W) :
    ∀ (n : ℕ) (s : S), (points P F C n s).Finite
  | 0, s => (Set.finite_singleton (C s, F s)).subset (by rintro _ ⟨σ, -, rfl⟩; cases σ; rfl)
  | n + 1, s => by
    classical
    have h : (⋃ a ∈ (P.acts s : Set A), (fun f : P.Out a → W × W =>
        ((P.law s a).expect fun o => (f o).1, (P.law s a).expect fun o => (f o).2)) ''
        Set.univ.pi fun o => insert 0 (points P F C n (P.move s a o))).Finite :=
      (P.acts s).finite_toSet.biUnion fun a _ =>
        (Set.Finite.pi fun o => (points_finite P F C n _).insert 0).image _
    refine ((Set.finite_singleton (C s, F s)).union h).subset ?_
    rintro _ ⟨σ, hσ, rfl⟩
    cases σ with
    | stop => exact .inl rfl
    | act a next =>
      -- results that can't happen count as (0, 0)
      refine .inr (Set.mem_biUnion hσ.1 ⟨fun o => if 0 < (P.law s a).p o then
        ((next o).eval C (P.move s a o), (next o).eval F (P.move s a o)) else 0, fun o _ => ?_, ?_⟩)
      · dsimp only
        split_ifs with ho
        · exact .inr ⟨next o, hσ.2 o ho, rfl⟩
        · exact .inl rfl
      · exact Prod.ext (expect_congr_supp _ fun o ho => by simp [ho])
          (expect_congr_supp _ fun o ho => by simp [ho])

/-- **Two policies are enough**: for every average budget there is one price, and two policies without
randomising that are both optimal at it, such that picking between them with the right chance is optimal
for the budget. It is spent exactly, unless gold is worth nothing. -/
theorem average_two_policies (P : Process W S A) (F : S → W) (n : ℕ) (hs : C s ≤ B) :
    ∃ (l t : W) (h0 : 0 ≤ t) (h1 : t ≤ 1) (σ τ : Strategy P n), 0 ≤ l ∧
      (σ.Legal s ∧ σ.eval (fun s => F s - l * C s) s = P.priced F C l n s) ∧
      (τ.Legal s ∧ τ.eval (fun s => F s - l * C s) s = P.priced F C l n s) ∧
      (Mixed.two t h0 h1 σ τ).eval C s ≤ B ∧ (l = 0 ∨ (Mixed.two t h0 h1 σ τ).eval C s = B) ∧
      (Mixed.two t h0 h1 σ τ).eval F s = P.priced F C l n s + l * B ∧
      IsAverage P F C B n s ((Mixed.two t h0 h1 σ τ).eval F s) := by
  obtain ⟨l, t, hl, h0, h1, _, ⟨σ, hσ, rfl⟩, _, ⟨τ, hτ, rfl⟩, hσl, hτl, hB, hlB⟩ :=
    exists_price_and_mix (points_finite P F C n s) (B := B) ⟨_, ⟨.stop, trivial, rfl⟩, hs⟩
  obtain ⟨ρ, hρ, he⟩ := P.exists_optimal (fun s => F s - l * C s) n s
  have opt : ∀ σ : Strategy P n, σ.Legal s →
      (∀ z ∈ points P F C n s, z.2 - l * z.1 ≤ σ.eval F s - l * σ.eval C s) →
      σ.eval (fun s => F s - l * C s) s = P.priced F C l n s := fun σ hσ h =>
    (P.eval_le_V σ s hσ).antisymm (by
      rw [← he, ρ.eval_sub_mul, σ.eval_sub_mul]
      exact h _ ⟨ρ, hρ, rfl⟩)
  have hσ' := opt σ hσ hσl
  have hτ' := opt τ hτ hτl
  simp only [← Mixed.eval_two (h0 := h0) (h1 := h1)] at hB hlB
  have h : (Mixed.two t h0 h1 σ τ).eval F s = P.priced F C l n s + l * B := by
    have h := (Mixed.two t h0 h1 σ τ).eval_sub_mul F C l s
    rw [Mixed.eval_two, hσ', hτ'] at h
    rcases hlB with rfl | hB
    · linarith
    · rw [hB] at h
      linarith
  have legal : (Mixed.two t h0 h1 σ τ).Legal s := Fin.forall_fin_two.2 ⟨hσ, hτ⟩
  exact ⟨l, t, h0, h1, σ, τ, hl, ⟨hσ, hσ'⟩, ⟨hτ, hτ'⟩, hB, hlB, h, ⟨_, legal, hB, rfl⟩,
    fun v hv => (average_le_priced hl hv).trans_eq h.symm⟩

/-- **Proposition 1, the equality**: the average budget is worth the least of the priced bounds, and some
price reaches it. -/
theorem average_duality (hs : C s ≤ B) :
    ∃ v, IsAverage P F C B n s v ∧
      IsLeast {b | ∃ l, 0 ≤ l ∧ b = P.priced F C l n s + l * B} v := by
  obtain ⟨l, t, h0, h1, σ, τ, hl, -, -, -, -, he, hv⟩ := average_two_policies P F n hs
  refine ⟨_, hv, ⟨l, hl, he⟩, ?_⟩
  rintro _ ⟨l', hl', rfl⟩
  exact average_le_priced hl' hv.1

/-- More average budget is never worth more than the budget before it. -/
theorem average_concave {B' v v' v'' t : W} (ht : 0 ≤ t) (ht' : t ≤ 1) (hs : C s ≤ B) (hs' : C s ≤ B')
    (h : IsAverage P F C B n s v) (h' : IsAverage P F C B' n s v')
    (h'' : IsAverage P F C (t * B + (1 - t) * B') n s v'') : t * v + (1 - t) * v' ≤ v'' := by
  have ht1 : 0 ≤ 1 - t := sub_nonneg.2 ht'
  have hm : C s ≤ t * B + (1 - t) * B' := by
    linarith [mul_le_mul_of_nonneg_left hs ht, mul_le_mul_of_nonneg_left hs' ht1]
  obtain ⟨x, hx, ⟨l, hl, hxl⟩, _⟩ := average_duality (P := P) (F := F) (n := n) hm
  rw [IsGreatest.unique h'' hx, hxl]
  linarith [mul_le_mul_of_nonneg_left (average_le_priced hl h.1) ht,
    mul_le_mul_of_nonneg_left (average_le_priced hl h'.1) ht1]

end CPTheory
