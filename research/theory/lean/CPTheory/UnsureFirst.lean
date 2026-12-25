import CPTheory.Independent
import CPTheory.Stages

/-!
# Projects whose gain is luck go first

Section 6.3 of `../../problem.tex`. Some projects are in stages (`Stages.lean`), the others can be anything: any
process `Q`, whose state `q` has cost `D q` so far. The gain is any function of `q` and the stages done. If the
stages can always reach the target, whatever comes of `Q`, then nothing beats finishing with `Q` before the
first stage: a stage's luck is only gold, so nothing learnt from it is worth having before.

What is left to solve is `Q` alone, an end in `q` costing `D q` and the cheapest set for what is missing
(`rest`): `firstCost`.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {M K : Type} [Fintype K] [DecidableEq K] {p : K → Project W M}
  {c : ∀ k, (p k).X → (p k).A → W}

/-- The sets of stages that reach the target. -/
def reaching (S : ∀ k, Stages (p k) (c k)) (f : (K → ℕ) → W) (t : W) : Finset (K → ℕ) :=
  (Fintype.piFinset fun k => Finset.range ((S k).top + 1)).filter (t ≤ f ·)

theorem mem_reaching {S : ∀ k, Stages (p k) (c k)} {f : (K → ℕ) → W} {t : W} {j : K → ℕ} :
    j ∈ reaching S f t ↔ (∀ k, j k ≤ (S k).top) ∧ t ≤ f j := by
  simp [reaching, Fintype.mem_piFinset]

/-- Mean cost of the cheapest set, from the stages as they are. -/
def rest (S : ∀ k, Stages (p k) (c k)) (f : (K → ℕ) → W) (t : W) (h : (reaching S f t).Nonempty)
    (x : ∀ k, (p k).X) : W := (reaching S f t).inf' h (needAll S x)

variable {S : ∀ k, Stages (p k) (c k)}

/-- An action on a stage lowers the cheapest set by no more than the stage. -/
theorem rest_drop {f : (K → ℕ) → W} {t : W} (h : (reaching S f t).Nonempty) {x : ∀ k, (p k).X} {k : K}
    {a : (p k).A} (ha : a ∈ (p k).acts (x k)) {o : (p k).Out a} (ho : 0 < ((p k).law (x k) a).p o) :
    rest S f t h x - ((S k).left (x k) - (S k).rem (x k) a o) ≤
      rest S f t h (Function.update x k ((p k).move (x k) a o)) := by
  refine Finset.le_inf' _ _ fun j hj => ?_
  rw [needAll_update]
  have h1 : rest S f t h x ≤ needAll S x j := Finset.inf'_le _ hj
  linarith [Stages.need_drop (S := S k) (j := j k) ha ho]

variable {T B : Type} {Q : Process W T B} {D : T → W} {g : T → (K → ℕ) → W} {t : W}

/-- Least mean cost of `Q` alone, an end in `q` costing the cheapest set for what is missing too. -/
def firstCost (Q : Process W T B) (D : T → W) (S : ∀ k, Stages (p k) (c k)) (g : T → (K → ℕ) → W) (t : W)
    (h : ∀ q, (reaching S (g q) t).Nonempty) (x : ∀ k, (p k).X) (n : ℕ) (q : T) : W :=
  -Q.V (fun q => -(D q + rest S (g q) t (h q) x)) n q

variable {h : ∀ q, (reaching S (g q) t).Nonempty} {x : ∀ k, (p k).X} {q : T}

theorem firstCost_drop {k : K} {a : (p k).A} (ha : a ∈ (p k).acts (x k)) {o : (p k).Out a}
    (ho : 0 < ((p k).law (x k) a).p o) (n : ℕ) :
    firstCost Q D S g t h x n q - ((S k).left (x k) - (S k).rem (x k) a o) ≤
      firstCost Q D S g t h (Function.update x k ((p k).move (x k) a o)) n q := by
  have h1 := Q.V_mono (w := fun q =>
      -(D q + rest S (g q) t (h q) (Function.update x k ((p k).move (x k) a o))))
    (w' := fun q => -(D q + rest S (g q) t (h q) x) + ((S k).left (x k) - (S k).rem (x k) a o))
    (fun q => by linarith [rest_drop (S := S) (h q) ha ho]) n q
  rw [Q.V_add_const] at h1
  simp only [firstCost]
  linarith

theorem expect_neg {Ω : Type} [FinEnum Ω] [Nonempty Ω] (P : Findist W Ω) (X : Ω → W) :
    (P.expect fun o => -X o) = -P.expect X := by
  change ∑ o, P.p o * -X o = -∑ o, P.p o * X o
  simp only [mul_neg, Finset.sum_neg_distrib]

variable {C : (M → W) → W} {U : Set (M → W)}

/-- **No order beats `Q` first**, then the cheapest set. -/
theorem firstCost_le (hC : Flat p c C U) : ∀ {n : ℕ} (σ : Strategy (Q.prod (combine p)) n) (q : T)
    (x : ∀ k, (p k).X) (u : M → W), u ∈ U → σ.Legal (q, (x, u)) →
    σ.Surely (fun s => t ≤ g s.1 (levels S s.2.1)) (q, (x, u)) →
    C u + firstCost Q D S g t h x n q ≤ σ.eval (fun s => D s.1 + C s.2.2) (q, (x, u))
  | n, .stop, q, x, u, _, _, hr => by
    have h1 := Q.stop_le_V (w := fun q => -(D q + rest S (g q) t (h q) x)) n q
    have h2 : rest S (g q) t (h q) x ≤ needAll S x (levels S x) :=
      Finset.inf'_le _ (mem_reaching.2 ⟨fun k => (S k).level_le _, hr⟩)
    have h0 : needAll S x (levels S x) = 0 :=
      Finset.sum_eq_zero fun k _ => Stages.need_of_le le_rfl
    change _ ≤ D q + C u
    simp only [firstCost]
    linarith
  | n + 1, .act (.inl b) next, q, x, u, hu, hl, hr => by
    have h1 := expect_mono_supp (Q.law q b) fun o ho =>
      firstCost_le hC (next o) (Q.move q b o) x u hu (hl.2 o ho) (hr o ho)
    rw [expect_const_add] at h1
    refine le_trans ?_ h1
    have h2 := Process.step_le_best (P := Q) (w := fun q => -(D q + rest S (g q) t (h q) x))
      (f := Q.V (fun q => -(D q + rest S (g q) t (h q) x)) n) (Process.mem_prod_inl.1 hl.1)
    simp only [firstCost, expect_neg]
    exact add_le_add_right (neg_le_neg h2) _
  | n + 1, .act (.inr ⟨k, a⟩) next, q, x, u, hu, hl, hr => by
    have ha : a ∈ (p k).acts (x k) :=
      (mem_combine (s := (x, u)) (a := ⟨k, a⟩)).1 (Process.mem_prod_inr.1 hl.1)
    have step : ∀ o, 0 < ((p k).law (x k) a).p o → (S k).rem (x k) a o +
        (C u + c k (x k) a + firstCost Q D S g t h x n q - (S k).left (x k)) ≤
          (next o).eval (fun s => D s.1 + C s.2.2) ((Q.prod (combine p)).move (q, (x, u)) (.inr ⟨k, a⟩) o) := by
      intro o ho
      have ih := firstCost_le hC (next o) q (Function.update x k ((p k).move (x k) a o))
        (u + (p k).use (x k) a) (hC.stays u hu _ _ _) (hl.2 o ho) (hr o ho)
      rw [hC.adds u hu] at ih
      refine le_trans ?_ ih
      linarith [firstCost_drop (Q := Q) (D := D) (S := S) (h := h) (q := q) ha ho n]
    have h1 := expect_mono_supp ((p k).law (x k) a) step
    rw [expect_add_const] at h1
    have h2 := (S k).least (x k) a ha
    change _ ≤ _ + ((p k).law (x k) a).expect ((S k).rem (x k) a) at h2
    have h3 := Q.V_le_succ (w := fun q => -(D q + rest S (g q) t (h q) x)) n q
    refine le_trans ?_ h1
    simp only [firstCost] at h1 ⊢
    linarith

/-- A policy for the second process, in both. -/
def Strategy.inr {S' A' : Type} {R : Process W S' A'} (Q : Process W T B) :
    {n : ℕ} → Strategy R n → Strategy (Q.prod R) n
  | _, .stop => .stop
  | _, .act a next => .act (.inr a) fun o => (next o).inr Q

theorem Strategy.inr_spec {S' A' : Type} {R : Process W S' A'} {w : T × S' → W} {r : T × S' → Prop} (q : T) :
    ∀ {n : ℕ} (σ : Strategy R n) (s : S'), (σ.Legal s → (σ.inr Q).Legal (q, s)) ∧
      (σ.Surely (fun s => r (q, s)) s → (σ.inr Q).Surely r (q, s)) ∧
      (σ.inr Q).eval w (q, s) = σ.eval (fun s => w (q, s)) s
  | _, .stop, _ => ⟨fun _ => trivial, fun h => h, rfl⟩
  | _, .act a next, s =>
    ⟨fun h => ⟨Process.mem_prod_inr.2 h.1, fun o ho => (inr_spec (w := w) (r := r) q (next o) _).1 (h.2 o ho)⟩,
      fun h o ho => (inr_spec (w := w) (r := r) q (next o) _).2.1 (h o ho),
      congrArg (R.law s a).expect (funext fun o => (inr_spec (w := w) (r := r) q (next o) _).2.2)⟩

/-- `Q` first, then the cheapest set, costs just that. -/
theorem exists_unsure_first (hC : Flat p c C U) {rank : ∀ k, (p k).X → ℕ} (hE : ∀ k, (p k).Ends (rank k))
    (hg : ∀ q, Monotone (g q)) {u : M → W} (hu : u ∈ U) {N : ℕ} (hN : ∑ k, rank k (x k) ≤ N) :
    ∀ (m : ℕ) (q : T), ∃ σ : Strategy (Q.prod (combine p)) (N + m), σ.Legal (q, (x, u)) ∧
      σ.Surely (fun s => t ≤ g s.1 (levels S s.2.1)) (q, (x, u)) ∧
      σ.eval (fun s => D s.1 + C s.2.2) (q, (x, u)) = C u + firstCost Q D S g t h x m q := by
  have follow : ∀ (m : ℕ) (q : T), ∃ σ : Strategy (Q.prod (combine p)) (N + m), σ.Legal (q, (x, u)) ∧
      σ.Surely (fun s => t ≤ g s.1 (levels S s.2.1)) (q, (x, u)) ∧
      σ.eval (fun s => D s.1 + C s.2.2) (q, (x, u)) = C u + (D q + rest S (g q) t (h q) x) := by
    intro m q
    obtain ⟨j, hj, he⟩ := Finset.exists_mem_eq_inf' (h q) (needAll S x)
    have hj := mem_reaching.1 hj
    obtain ⟨σ, hl, hr, hv⟩ := exists_follow (S := S) hC hE j hj.1 (N + m) x u hu (by omega)
    have spec := Strategy.inr_spec (Q := Q) (w := fun s => D s.1 + C s.2.2)
      (r := fun s => t ≤ g s.1 (levels S s.2.1)) q σ (x, u)
    refine ⟨σ.inr Q, spec.1 hl, spec.2.1 (surely_imp (fun s hs => hj.2.trans (hg q hs)) σ _ hr), ?_⟩
    rw [spec.2.2]
    change σ.eval (fun s => D q + C s.2) (x, u) = _
    rw [σ.eval_add, σ.eval_const, hv, rest, he]
    ring
  intro m
  induction m with
  | zero =>
    intro q
    obtain ⟨σ, hl, hr, hv⟩ := follow 0 q
    exact ⟨σ, hl, hr, by rw [hv]; simp [firstCost, Process.V]⟩
  | succ m ih =>
    intro q
    rcases Q.best_attained (fun q => -(D q + rest S (g q) t (h q) x))
      (Q.V (fun q => -(D q + rest S (g q) t (h q) x)) m) q with hb | ⟨b, hb, he⟩
    · obtain ⟨σ, hl, hr, hv⟩ := follow (m + 1) q
      exact ⟨σ, hl, hr, by rw [hv, firstCost, Process.V, hb, neg_neg]⟩
    · choose σ hl hr hv using ih
      refine ⟨.act (.inl b) fun o => σ (Q.move q b o), ⟨Process.mem_prod_inl.2 hb, fun o _ => hl _⟩,
        fun o _ => hr _, ?_⟩
      have e : (Strategy.act (P := Q.prod (combine p)) (.inl b) fun o => σ (Q.move q b o)).eval
          (fun s => D s.1 + C s.2.2) (q, (x, u)) =
            (Q.law q b).expect fun o => C u + firstCost Q D S g t h x m (Q.move q b o) :=
        congrArg (Q.law q b).expect (funext fun o => hv _)
      rw [e, expect_const_add]
      simp only [firstCost, expect_neg, Process.V, he]
      rfl

/-- **Proposition 6**: with projects in stages that can always reach the target, and any others (`Q`), the least
mean cost is that of `Q` first and then the cheapest set for what is missing. -/
theorem unsure_first (hC : Flat p c C U) {rank : ∀ k, (p k).X → ℕ} (hE : ∀ k, (p k).Ends (rank k))
    (hg : ∀ q, Monotone (g q)) {r : T → ℕ} (hQ : Q.Ends r) {u : M → W} (hu : u ∈ U) {n : ℕ}
    (hn : ∑ k, rank k (x k) + r q ≤ n) :
    IsTarget (Q.prod (combine p)) (fun s => g s.1 (levels S s.2.1)) (fun s => D s.1 + C s.2.2) t n
      (q, (x, u)) (C u + firstCost Q D S g t h x (r q) q) := by
  have same : ∀ m, r q ≤ m → firstCost Q D S g t h x m q = firstCost Q D S g t h x (r q) q :=
    fun m hm => congrArg Neg.neg (Process.V_eq_of_rank_le hQ m q hm)
  constructor
  · obtain ⟨m, rfl⟩ := Nat.exists_eq_add_of_le (show ∑ k, rank k (x k) ≤ n by omega)
    obtain ⟨σ, hl, hr, hv⟩ := exists_unsure_first (Q := Q) (D := D) (S := S) (h := h) hC hE hg hu le_rfl m q
    exact ⟨σ, hl, hr, by rw [hv, same m (by omega)]⟩
  · rintro _ ⟨σ, hl, hr, rfl⟩
    rw [← same n (by omega)]
    exact firstCost_le hC σ q x u hu hl hr

end CPTheory
