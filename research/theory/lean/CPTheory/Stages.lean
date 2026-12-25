import CPTheory.Projects
import CPTheory.Target

/-!
# The target problem when luck only changes the cost

Section 6.2 of `../../problem.tex`. A project in stages (levels of a piece, items bought one after another)
gives nothing but its stages, each of which is sure to come in the end; luck decides what it costs. If a
failure never raises what a stage still costs on average, and a material's price does not change with use, then
the target problem is a choice of stages: the cheapest set that reaches the target, whatever the order.

* `Stages`: such a project, with the mean cost left on the stage at hand.
* `Stages.need`: mean cost from a state to a stage. `need_drop`: an action lowers it by no more than it lowers
  the stage at hand.
* `le_cost_of_reaches`: no policy, adapting as it likes, beats the cheapest set.
* `exists_follow`: a fixed set can be followed, at its cost.
* `cheapest_set`: so the target problem is worth the cheapest set.
* `cheapest_stays`: whatever happens while following it, it stays the cheapest.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {M : Type}

/-- A project in stages, `c` being the gold an action costs. -/
structure Stages (p : Project W M) (c : p.X → p.A → W) where
  top : ℕ
  /-- stages done -/
  level : p.X → ℕ
  /-- least mean gold left on the stage at hand -/
  left : p.X → W
  /-- the same before anything is spent on it -/
  full : ℕ → W
  left_nonneg : ∀ x, 0 ≤ left x
  full_nonneg : ∀ i, 0 ≤ full i
  level_le : ∀ x, level x ≤ top
  /-- **a failure never raises what is left**; a success opens the next stage -/
  next : ∀ x, ∀ a ∈ p.acts x, ∀ o, 0 < (p.law x a).p o →
    (level (p.move x a o) = level x ∧ left (p.move x a o) ≤ left x) ∨
      (level (p.move x a o) = level x + 1 ∧ left (p.move x a o) = full (level x + 1))
  /-- no action does better than `left` -/
  least : ∀ x, ∀ a ∈ p.acts x, left x ≤ c x a + (p.law x a).expect fun o =>
    if level (p.move x a o) = level x then left (p.move x a o) else 0
  /-- and some action does as well, until all stages are done -/
  go : ∀ x, level x < top → ∃ a ∈ p.acts x, left x = c x a + (p.law x a).expect fun o =>
    if level (p.move x a o) = level x then left (p.move x a o) else 0

namespace Stages

variable {p : Project W M} {c : p.X → p.A → W} (S : Stages p c)

/-- What is left of the stage that was at hand in `x`, after an action. -/
def rem (x : p.X) (a : p.A) (o : p.Out a) : W :=
  if S.level (p.move x a o) = S.level x then S.left (p.move x a o) else 0

/-- Mean gold from `x` until `j` stages are done. -/
def need (x : p.X) (j : ℕ) : W :=
  if j ≤ S.level x then 0 else S.left x + ∑ i ∈ Finset.Ico (S.level x + 1) j, S.full i

variable {S} {x : p.X} {a : p.A} {o : p.Out a} {j : ℕ}

theorem need_nonneg : 0 ≤ S.need x j := by
  unfold need
  split_ifs
  · exact le_rfl
  · exact add_nonneg (S.left_nonneg x) (Finset.sum_nonneg fun i _ => S.full_nonneg i)

theorem need_of_le (h : j ≤ S.level x) : S.need x j = 0 := ite_eq_left h

/-- For a stage still to come, an action changes what is needed exactly as it changes the stage at hand. -/
theorem need_move (ha : a ∈ p.acts x) (ho : 0 < (p.law x a).p o) (h : S.level x < j) :
    S.need (p.move x a o) j = S.need x j - (S.left x - S.rem x a o) := by
  rcases S.next x a ha o ho with ⟨h1, -⟩ | ⟨h1, h2⟩
  · simp only [need, rem, h1, ite_eq_right (not_le.2 h), ite_true]
    ring
  · have h3 : S.level x + 1 ≠ S.level x := by omega
    simp only [need, rem, h1, h2, ite_eq_right (not_le.2 h), ite_eq_right h3]
    split_ifs with hj
    · have : j = S.level x + 1 := by omega
      simp [this]
    · rw [Finset.sum_eq_sum_Ico_succ_bot (by omega : S.level x + 1 < j)]
      ring

theorem rem_le (ha : a ∈ p.acts x) (ho : 0 < (p.law x a).p o) : S.rem x a o ≤ S.left x := by
  unfold rem
  rcases S.next x a ha o ho with ⟨h1, h2⟩ | ⟨h1, -⟩
  · rwa [ite_eq_left h1]
  · rw [ite_eq_right (by omega)]
    exact S.left_nonneg x

/-- **An action lowers what any stage needs by no more than it lowers the stage at hand.** Here a rise in
what is left would break it: a set without this stage gains nothing from the rise. -/
theorem need_drop (ha : a ∈ p.acts x) (ho : 0 < (p.law x a).p o) :
    S.need x j - (S.left x - S.rem x a o) ≤ S.need (p.move x a o) j := by
  rcases lt_or_ge (S.level x) j with h | h
  · exact (need_move ha ho h).ge
  · rw [need_of_le h]
    linarith [rem_le (S := S) ha ho, need_nonneg (S := S) (x := p.move x a o) (j := j)]

end Stages

section Combine

variable {K : Type} [Fintype K] [DecidableEq K] {p : K → Project W M}
  {c : ∀ k, (p k).X → (p k).A → W} (S : ∀ k, Stages (p k) (c k))

/-- Mean gold until project `k` has `j k` stages done, for every `k`. -/
def needAll (x : ∀ k, (p k).X) (j : K → ℕ) : W := ∑ k, (S k).need (x k) (j k)

variable {S}

/-- Only the project acted on changes. -/
theorem needAll_update (x : ∀ k, (p k).X) (j : K → ℕ) (k : K) (y : (p k).X) :
    needAll S (Function.update x k y) j = needAll S x j - (S k).need (x k) (j k) + (S k).need y (j k) := by
  have h1 := Finset.add_sum_erase Finset.univ (fun i => (S i).need (x i) (j i)) (Finset.mem_univ k)
  have h2 := Finset.add_sum_erase Finset.univ
    (fun i => (S i).need (Function.update x k y i) (j i)) (Finset.mem_univ k)
  have h3 : ∑ i ∈ Finset.univ.erase k, (S i).need (Function.update x k y i) (j i) =
      ∑ i ∈ Finset.univ.erase k, (S i).need (x i) (j i) :=
    Finset.sum_congr rfl fun i hi => by rw [Function.update_of_ne (Finset.ne_of_mem_erase hi)]
  simp only [Function.update_self] at h2
  simp only [needAll]
  linarith

/-- What `C` makes of the materials used: each action adds its own cost, as long as use stays in `U`. So no
material's price changes with use there. -/
structure Flat (p : K → Project W M) (c : ∀ k, (p k).X → (p k).A → W) (C : (M → W) → W)
    (U : Set (M → W)) : Prop where
  stays : ∀ u ∈ U, ∀ k x a, u + (p k).use x a ∈ U
  adds : ∀ u ∈ U, ∀ k x a, C (u + (p k).use x a) = C u + c k x a

variable {C : (M → W) → W} {U : Set (M → W)} {f : (K → ℕ) → W} {t : W}

/-- Stages done in every project. -/
def levels (S : ∀ k, Stages (p k) (c k)) (x : ∀ k, (p k).X) : K → ℕ := fun k => (S k).level (x k)

/-- **No policy beats the cheapest set.** `m` is at most what any set that reaches the target needs. -/
theorem le_cost_of_reaches (hC : Flat p c C U) : ∀ {n : ℕ} (σ : Strategy (combine p) n)
    (x : ∀ k, (p k).X) (u : M → W) (m : W), u ∈ U → σ.Legal (x, u) →
    σ.Surely (fun s => t ≤ f (levels S s.1)) (x, u) →
    (∀ j, (∀ k, j k ≤ (S k).top) → t ≤ f j → m ≤ needAll S x j) →
    C u + m ≤ σ.eval (fun s => C s.2) (x, u)
  | _, .stop, x, u, m, _, _, hr, hm => by
    have h := hm (levels S x) (fun k => (S k).level_le _) hr
    have h0 : needAll S x (levels S x) = 0 :=
      Finset.sum_eq_zero fun k _ => Stages.need_of_le le_rfl
    change C u + m ≤ C u
    linarith
  | _, .act ⟨k, a⟩ next, x, u, m, hu, hl, hr, hm => by
    have ha : a ∈ (p k).acts (x k) := (mem_combine (s := (x, u)) (a := ⟨k, a⟩)).1 hl.1
    have step : ∀ o, 0 < ((p k).law (x k) a).p o →
        (S k).rem (x k) a o + (C u + c k (x k) a + m - (S k).left (x k)) ≤
          (next o).eval (fun s => C s.2) ((combine p).move (x, u) ⟨k, a⟩ o) := by
      intro o ho
      have ih := le_cost_of_reaches hC (next o) (Function.update x k ((p k).move (x k) a o))
        (u + (p k).use (x k) a) (m - ((S k).left (x k) - (S k).rem (x k) a o)) (hC.stays u hu _ _ _)
        (hl.2 o ho) (hr o ho) fun j hj ht => by
          rw [needAll_update]
          linarith [hm j hj ht, Stages.need_drop (S := S k) (j := j k) ha ho]
      rw [hC.adds u hu] at ih
      refine le_trans (le_of_eq ?_) ih
      ring
    have h1 := expect_mono_supp ((p k).law (x k) a) step
    rw [expect_add_const] at h1
    have h2 := (S k).least (x k) a ha
    refine le_trans ?_ h1
    change _ ≤ _ + ((p k).law (x k) a).expect ((S k).rem (x k) a) at h2
    linarith

/-- **A fixed set can be followed**, at its mean cost: go on with any stage of it that is not done. -/
theorem exists_follow (hC : Flat p c C U) {rank : ∀ k, (p k).X → ℕ} (hE : ∀ k, (p k).Ends (rank k))
    (j : K → ℕ) (hj : ∀ k, j k ≤ (S k).top) : ∀ (n : ℕ) (x : ∀ k, (p k).X) (u : M → W), u ∈ U →
    ∑ k, rank k (x k) ≤ n → ∃ σ : Strategy (combine p) n, σ.Legal (x, u) ∧
      σ.Surely (fun s => j ≤ levels S s.1) (x, u) ∧
      σ.eval (fun s => C s.2) (x, u) = C u + needAll S x j := by
  intro n
  induction n with
  | zero =>
    intro x u _ hn
    refine ⟨.stop, trivial, ?_, ?_⟩
    all_goals
      have done : ∀ k, j k ≤ (S k).level (x k) := by
        intro k
        by_contra h
        obtain ⟨a, ha, -⟩ := (S k).go (x k) ((not_le.1 h).trans_le (hj k))
        obtain ⟨o, ho⟩ := exists_pos ((p k).law (x k) a)
        have h1 := hE k _ a ha o ho
        have h2 := Finset.single_le_sum (f := fun k => rank k (x k)) (fun _ _ => Nat.zero_le _)
          (Finset.mem_univ k)
        omega
    · exact done
    · rw [needAll, Finset.sum_eq_zero fun k _ => Stages.need_of_le (done k), add_zero]
      rfl
  | succ n ih =>
    intro x u hu hn
    by_cases done : ∀ k, j k ≤ (S k).level (x k)
    · refine ⟨.stop, trivial, done, ?_⟩
      rw [needAll, Finset.sum_eq_zero fun k _ => Stages.need_of_le (done k), add_zero]
      rfl
    · push Not at done
      obtain ⟨k, hk⟩ := done
      obtain ⟨a, ha, he⟩ := (S k).go (x k) (hk.trans_le (hj k))
      have hm : (⟨k, a⟩ : Σ k, (p k).A) ∈ (combine p).acts (x, u) := mem_combine.2 ha
      have ih' : ∀ o : (p k).Out a, ∃ σ : Strategy (combine p) n, 0 < ((p k).law (x k) a).p o →
          σ.Legal ((combine p).move (x, u) ⟨k, a⟩ o) ∧
          σ.Surely (fun s => j ≤ levels S s.1) ((combine p).move (x, u) ⟨k, a⟩ o) ∧
          σ.eval (fun s => C s.2) ((combine p).move (x, u) ⟨k, a⟩ o) =
            C (u + (p k).use (x k) a) + needAll S (Function.update x k ((p k).move (x k) a o)) j := by
        intro o
        by_cases ho : 0 < ((p k).law (x k) a).p o
        · have lt := (combine_ends hE).lt (x, u) ⟨k, a⟩ hm _ ⟨o, ho, rfl⟩
          obtain ⟨σ, h⟩ := ih (Function.update x k ((p k).move (x k) a o)) (u + (p k).use (x k) a)
            (hC.stays u hu _ _ _) (Nat.le_of_lt_succ (lt.trans_le hn))
          exact ⟨σ, fun _ => h⟩
        · exact ⟨.stop, fun h => absurd h ho⟩
      choose next hnext using ih'
      refine ⟨.act ⟨k, a⟩ next, ⟨hm, fun o ho => (hnext o ho).1⟩, fun o ho => (hnext o ho).2.1, ?_⟩
      have h1 : (Strategy.act (P := combine p) ⟨k, a⟩ next).eval (fun s => C s.2) (x, u) =
          ((p k).law (x k) a).expect fun o =>
            (S k).rem (x k) a o + (C u + c k (x k) a + needAll S x j - (S k).left (x k)) := by
        refine expect_congr_supp ((p k).law (x k) a) fun o ho => ?_
        rw [(hnext o ho).2.2, hC.adds u hu, needAll_update, Stages.need_move ha ho hk]
        ring
      rw [h1, expect_add_const]
      change _ = _ + ((p k).law (x k) a).expect ((S k).rem (x k) a) at he
      linarith

/-- Costs of the sets of stages that reach the target. -/
def setCosts (S : ∀ k, Stages (p k) (c k)) (f : (K → ℕ) → W) (t : W) (x : ∀ k, (p k).X) : Set W :=
  {v | ∃ j, (∀ k, j k ≤ (S k).top) ∧ t ≤ f j ∧ needAll S x j = v}

/-- **Proposition 5**: the target problem is worth the cheapest set of stages that reaches the target. The
gain is any function of the stages done that more stages don't lower; it need not be a sum. -/
theorem cheapest_set (hC : Flat p c C U) {rank : ∀ k, (p k).X → ℕ} (hE : ∀ k, (p k).Ends (rank k))
    (hf : Monotone f) {n : ℕ} {x : ∀ k, (p k).X} {u : M → W} (hu : u ∈ U) (hn : ∑ k, rank k (x k) ≤ n)
    {v : W} (hv : IsLeast (setCosts S f t x) v) :
    IsTarget (combine p) (fun s => f (levels S s.1)) (fun s => C s.2) t n (x, u) (C u + v) := by
  constructor
  · obtain ⟨j, hj, ht, rfl⟩ := hv.1
    obtain ⟨σ, hl, hr, he⟩ := exists_follow (S := S) hC hE j hj n x u hu hn
    exact ⟨σ, hl, surely_imp (fun s h => ht.trans (hf h)) σ _ hr, he⟩
  · rintro _ ⟨σ, hl, hr, rfl⟩
    exact le_cost_of_reaches hC σ x u v hu hl hr fun j hj ht => hv.2 ⟨j, hj, ht, rfl⟩

/-- **No need to plan again**: if a set needs no more than another, it still does after any result of working
on it. -/
theorem cheapest_stays {x : ∀ k, (p k).X} {j i : K → ℕ} (h : needAll S x j ≤ needAll S x i) {k : K}
    {a : (p k).A} (ha : a ∈ (p k).acts (x k)) (hk : (S k).level (x k) < j k) {o : (p k).Out a}
    (ho : 0 < ((p k).law (x k) a).p o) :
    needAll S (Function.update x k ((p k).move (x k) a o)) j ≤
      needAll S (Function.update x k ((p k).move (x k) a o)) i := by
  rw [needAll_update, needAll_update, Stages.need_move ha ho hk]
  linarith [Stages.need_drop (S := S k) (j := i k) ha ho]

end Combine

namespace Setup

variable {K : Type} [Fintype K] [DecidableEq K] [Fintype M]

/-- Gold of an action when nothing is owned. -/
def bare (t : Setup W K M) (k : K) (x : (t.project k).X) (a : (t.project k).A) : W :=
  ∑ m, (t.stock m).buy * (t.project k).use x a m

/-- With nothing owned, every action adds its own cost. -/
theorem flat (t : Setup W K M) (h : ∀ m, (t.stock m).bound = 0 ∧ (t.stock m).tradable = 0)
    {c : ∀ k, (t.project k).X → (t.project k).A → W} (hc : ∀ k x a, t.bare k x a = c k x a) :
    Flat t.project c (totalCost t.stock) {u | 0 ≤ u} where
  stays u hu k x a := add_nonneg hu ((t.project k).use_nonneg x a)
  adds u hu k x a := by
    simp only [← hc, totalCost, bare, ← Finset.sum_add_distrib]
    refine Finset.sum_congr rfl fun m _ => ?_
    have h1 := (t.project k).use_nonneg x a m
    rw [Pi.add_apply, Stock.cost_of_none _ (h m).1 (h m).2 (hu m),
      Stock.cost_of_none _ (h m).1 (h m).2 (add_nonneg (hu m) h1)]
    ring

/-- Proposition 5 for a player who owns nothing. -/
theorem cheapest_set (t : Setup W K M) (h : ∀ m, (t.stock m).bound = 0 ∧ (t.stock m).tradable = 0)
    {c : ∀ k, (t.project k).X → (t.project k).A → W} (hc : ∀ k x a, t.bare k x a = c k x a)
    (S : ∀ k, Stages (t.project k) (c k)) {f : (K → ℕ) → W} (hf : Monotone f)
    (hF : ∀ x, t.gain x = f (levels S x)) {rank : ∀ k, (t.project k).X → ℕ}
    (hE : ∀ k, (t.project k).Ends (rank k)) {goal v : W} {n : ℕ} {x : ∀ k, (t.project k).X}
    (hn : ∑ k, rank k (x k) ≤ n) (hv : IsLeast (setCosts S f goal x) v) :
    IsTarget t.process t.F t.C goal n (x, 0) v := by
  have := CPTheory.cheapest_set (S := S) (t.flat h hc) hE hf (u := 0) (le_refl (0 : M → W)) hn hv
  rw [totalCost_zero, zero_add] at this
  have hg : t.F = fun s => f (levels S s.1) := funext fun s => hF s.1
  rw [hg]
  exact this

end Setup

end CPTheory
