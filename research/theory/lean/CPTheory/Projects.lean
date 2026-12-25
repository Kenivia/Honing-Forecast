import CPTheory.Independent
import CPTheory.Materials
import CPTheory.Shortcuts

/-!
# Projects, and the player's whole problem

Sections 1 and 4 of `../../problem.tex`. A game system is added by giving its `Project`s; `combine` plays
them all from one stock of materials, and `Setup` is the whole problem: `Setup.priced` and
`Setup.budget`.

* `combine_ends`: if every project ends, so does the whole.
* `Setup.costGrows`: spending is never undone, so the results of `Problems.lean` hold.
* `groups_value`: Proposition 2 for two groups of projects.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]

/-- The smallest thing that moves on its own: one piece of gear, one gem, one line of items for sale.
Each action uses materials, known before its outcome is. -/
structure Project (W M : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] where
  X : Type
  A : Type
  acts : X → Finset A
  Out : A → Type
  [finOut : ∀ a, FinEnum (Out a)]
  [neOut : ∀ a, Nonempty (Out a)]
  law : X → (a : A) → Findist W (Out a)
  move : X → (a : A) → Out a → X
  use : X → A → M → W
  use_nonneg : ∀ x a, 0 ≤ use x a

attribute [instance] Project.finOut Project.neOut

variable {M : Type}

/-- Every action lowers the rank, so the project ends. -/
def Project.Ends (p : Project W M) (rank : p.X → ℕ) : Prop :=
  ∀ x, ∀ a ∈ p.acts x, ∀ o, 0 < (p.law x a).p o → rank (p.move x a o) < rank x

section Combine

variable {K : Type} [Fintype K] [DecidableEq K]

/-- All projects at once. The state is every project's, and everything used so far. -/
def combine (p : K → Project W M) : Process W ((∀ k, (p k).X) × (M → W)) (Σ k, (p k).A) where
  acts s := Finset.univ.sigma fun k => (p k).acts (s.1 k)
  Out a := (p a.1).Out a.2
  finOut a := (p a.1).finOut a.2
  neOut a := (p a.1).neOut a.2
  law s a := (p a.1).law (s.1 a.1) a.2
  move s a o := (Function.update s.1 a.1 ((p a.1).move (s.1 a.1) a.2 o), s.2 + (p a.1).use (s.1 a.1) a.2)

theorem mem_combine {p : K → Project W M} {s : (∀ k, (p k).X) × (M → W)} {a : Σ k, (p k).A} :
    a ∈ (combine p).acts s ↔ a.2 ∈ (p a.1).acts (s.1 a.1) := by simp [combine]

theorem combine_ends {p : K → Project W M} {rank : ∀ k, (p k).X → ℕ} (h : ∀ k, (p k).Ends (rank k)) :
    (combine p).Ends fun s => ∑ k, rank k (s.1 k) where
  lt := by
    rintro s a ha _ ⟨o, ho, rfl⟩
    have hk := h a.1 _ a.2 (mem_combine.1 ha) o ho
    refine Finset.sum_lt_sum (fun k _ => ?_) ⟨a.1, Finset.mem_univ _, ?_⟩
    · by_cases hka : k = a.1
      · subst hka
        simpa [combine] using hk.le
      · simp [combine, Function.update_of_ne hka]
    · simpa [combine] using hk

end Combine

/-! ### The whole problem -/

/-- A player's projects, what they own, and the gain of every way the projects can end. -/
structure Setup (W K M : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] where
  project : K → Project W M
  stock : M → Stock W
  /-- %CP over the start; any function, a table of rounded logarithms included -/
  gain : (∀ k, (project k).X) → W

namespace Setup

variable {K : Type} [Fintype K] [DecidableEq K] [Fintype M] (t : Setup W K M)

abbrev State := (∀ k, (t.project k).X) × (M → W)

def process : Process W t.State (Σ k, (t.project k).A) := combine t.project

def F (s : t.State) : W := t.gain s.1

def C (s : t.State) : W := totalCost t.stock s.2

/-- Equation (1): gold at `l = 1 / G` %CP each. -/
def priced (l : W) (n : ℕ) (x : ∀ k, (t.project k).X) : W := t.process.priced t.F t.C l n (x, 0)

/-- Equation (2): never more than `B`, the gold allowed and what the tradable stock would sell for. -/
def budget (B : W) (n : ℕ) (x : ∀ k, (t.project k).X) : W := t.process.budget t.F t.C B n (x, 0)

theorem costGrows : CostGrows t.process t.C := by
  rintro s a _ _ ⟨o, _, rfl⟩
  exact totalCost_mono _ (le_add_of_nonneg_right ((t.project a.1).use_nonneg _ _))

theorem cost_start (x : ∀ k, (t.project k).X) : t.C (x, 0) = 0 := totalCost_zero _

/-- The price bound for the player's problem. -/
theorem budget_le_priced {l B : W} (hl : 0 ≤ l) (hB : 0 ≤ B) (n : ℕ) (x : ∀ k, (t.project k).X) :
    t.budget B n x ≤ t.priced l n x + l * B :=
  Process.budget_le_priced hl n _ (by rwa [cost_start])

end Setup

/-! ### Groups of projects that don't affect each other -/

section Groups

variable {K₁ K₂ : Type} [Fintype K₁] [DecidableEq K₁] [Fintype K₂] [DecidableEq K₂]
variable {p : K₁ → Project W M} {q : K₂ → Project W M}

/-- The states of two groups as those of all their projects. -/
def join (x : ∀ k, (p k).X) (y : ∀ k, (q k).X) : ∀ k, (Sum.elim p q k).X
  | .inl k => x k
  | .inr k => y k

theorem join_update_inl (x : ∀ k, (p k).X) (y : ∀ k, (q k).X) (k : K₁) (z : (p k).X) :
    Function.update (join x y) (.inl k) z = join (Function.update x k z) y := by
  let β := fun k => (Sum.elim p q k).X
  funext i
  rcases i with i | i
  · by_cases h : i = k
    · subst h
      exact (Function.update_self (β := β) (.inl i) z (join x y)).trans
        (Function.update_self i z x).symm
    · exact (Function.update_of_ne (β := β) (fun e => h (Sum.inl.inj e)) z (join x y)).trans
        (show x i = Function.update x k z i from (Function.update_of_ne h z x).symm)
  · exact Function.update_of_ne (β := β) Sum.inr_ne_inl z (join x y)

theorem join_update_inr (x : ∀ k, (p k).X) (y : ∀ k, (q k).X) (k : K₂) (z : (q k).X) :
    Function.update (join x y) (.inr k) z = join x (Function.update y k z) := by
  let β := fun k => (Sum.elim p q k).X
  funext i
  rcases i with i | i
  · exact Function.update_of_ne (β := β) Sum.inl_ne_inr z (join x y)
  · by_cases h : i = k
    · subst h
      exact (Function.update_self (β := β) (.inr i) z (join x y)).trans
        (Function.update_self i z y).symm
    · exact (Function.update_of_ne (β := β) (fun e => h (Sum.inr.inj e)) z (join x y)).trans
        (show y i = Function.update y k z i from (Function.update_of_ne h z y).symm)

/-- The state of all projects is that of the two groups, use and all; `U₁` and `U₂` are what each can use. -/
def Joined (U₁ U₂ : AddSubmonoid (M → W)) (s : (∀ k, (Sum.elim p q k).X) × (M → W))
    (t : ((∀ k, (p k).X) × (M → W)) × ((∀ k, (q k).X) × (M → W))) : Prop :=
  s = (join t.1.1 t.2.1, t.1.2 + t.2.2) ∧ t.1.2 ∈ U₁ ∧ t.2.2 ∈ U₂

/-- **Proposition 2 for groups of projects.** The gain is a sum over the two groups. So is the cost, for
whatever the groups can use: they share no material, or only ones whose price does not change with use.
Then the priced value is the sum of the groups' own. -/
theorem groups_value {U₁ U₂ : AddSubmonoid (M → W)} (hU₁ : ∀ k x a, (p k).use x a ∈ U₁)
    (hU₂ : ∀ k x a, (q k).use x a ∈ U₂) {F : (∀ k, (Sum.elim p q k).X) → W} {F₁ : (∀ k, (p k).X) → W}
    {F₂ : (∀ k, (q k).X) → W} (hF : ∀ x y, F (join x y) = F₁ x + F₂ y) {C C₁ C₂ : (M → W) → W}
    (hC : ∀ u ∈ U₁, ∀ v ∈ U₂, C (u + v) = C₁ u + C₂ v)
    {r₁ : ∀ k, (p k).X → ℕ} {r₂ : ∀ k, (q k).X → ℕ} (h₁ : ∀ k, (p k).Ends (r₁ k))
    (h₂ : ∀ k, (q k).Ends (r₂ k)) (l : W) (x : ∀ k, (p k).X) (y : ∀ k, (q k).X) {n : ℕ}
    (hn : ∑ k, r₁ k (x k) + ∑ k, r₂ k (y k) ≤ n) :
    (combine (Sum.elim p q)).priced (fun s => F s.1) (fun s => C s.2) l n (join x y, 0) =
      (combine p).priced (fun s => F₁ s.1) (fun s => C₁ s.2) l n (x, 0) +
        (combine q).priced (fun s => F₂ s.1) (fun s => C₂ s.2) l n (y, 0) := by
  have hw : ∀ s t, Joined U₁ U₂ s t → F s.1 - l * C s.2 =
      (F₁ t.1.1 - l * C₁ t.1.2) + (F₂ t.2.1 - l * C₂ t.2.2) := by
    rintro _ ⟨⟨x, u⟩, ⟨y, v⟩⟩ ⟨rfl, hu, hv⟩
    simp only [hF, hC u hu v hv]
    ring
  have h0 : Joined U₁ U₂ (join x y, 0) (((x, 0), (y, 0)) : ((∀ k, (p k).X) × (M → W)) × _) :=
    ⟨by simp, U₁.zero_mem, U₂.zero_mem⟩
  have inl : ∀ (x : ∀ k, (p k).X) (y : ∀ k, (q k).X) (u v : M → W), u ∈ U₁ → v ∈ U₂ →
      ∀ (k : K₁) (a : (p k).A) (o : (p k).Out a),
      Joined U₁ U₂ ((combine (Sum.elim p q)).move (join x y, u + v) ⟨.inl k, a⟩ o)
        (((combine p).prod (combine q)).move ((x, u), (y, v)) (.inl ⟨k, a⟩) o) := by
    intro x y u v hu hv k a o
    refine ⟨Prod.ext (join_update_inl x y k _) ?_, U₁.add_mem hu (hU₁ k _ _), hv⟩
    exact add_right_comm u v _
  have inr : ∀ (x : ∀ k, (p k).X) (y : ∀ k, (q k).X) (u v : M → W), u ∈ U₁ → v ∈ U₂ →
      ∀ (k : K₂) (a : (q k).A) (o : (q k).Out a),
      Joined U₁ U₂ ((combine (Sum.elim p q)).move (join x y, u + v) ⟨.inr k, a⟩ o)
        (((combine p).prod (combine q)).move ((x, u), (y, v)) (.inr ⟨k, a⟩) o) := by
    intro x y u v hu hv k a o
    refine ⟨Prod.ext (join_update_inr x y k _) ?_, hu, U₂.add_mem hv (hU₂ k _ _)⟩
    exact add_assoc u v _
  have key : (combine (Sum.elim p q)).priced (fun s => F s.1) (fun s => C s.2) l n (join x y, 0) =
      ((combine p).prod (combine q)).V
        (fun t => (F₁ t.1.1 - l * C₁ t.1.2) + (F₂ t.2.1 - l * C₂ t.2.2)) n ((x, 0), (y, 0)) := by
    apply le_antisymm
    · refine Process.V_le_of_sim (Joined U₁ U₂) (fun s t h => (hw s t h).le) ?_ n _ _ h0
      rintro _ ⟨⟨x, u⟩, ⟨y, v⟩⟩ ⟨rfl, hu, hv⟩ ⟨k | k, a⟩ ha
      · have ha := (mem_combine (p := Sum.elim p q)).1 ha
        exact ⟨.inl ⟨k, a⟩, Process.mem_prod_inl.2
          ((mem_combine (s := (x, u)) (a := ⟨k, a⟩)).2 ha), fun f g h =>
          expect_mono_supp _ fun o _ => h _ _ (inl x y u v hu hv k a o)⟩
      · have ha := (mem_combine (p := Sum.elim p q)).1 ha
        exact ⟨.inr ⟨k, a⟩, Process.mem_prod_inr.2
          ((mem_combine (s := (y, v)) (a := ⟨k, a⟩)).2 ha), fun f g h =>
          expect_mono_supp _ fun o _ => h _ _ (inr x y u v hu hv k a o)⟩
    · refine Process.V_le_of_sim (fun t s => Joined U₁ U₂ s t) (fun t s h => (hw s t h).ge) ?_ n _ _ h0
      rintro ⟨⟨x, u⟩, ⟨y, v⟩⟩ _ ⟨rfl, hu, hv⟩ (⟨k, a⟩ | ⟨k, a⟩) ha
      · have ha := mem_combine.1 (Process.mem_prod_inl.1 ha)
        exact ⟨⟨.inl k, a⟩, (mem_combine (p := Sum.elim p q) (s := (join x y, u + v))).2 ha, fun f g h =>
          expect_mono_supp _ fun o _ => h _ _ (inl x y u v hu hv k a o)⟩
      · have ha := mem_combine.1 (Process.mem_prod_inr.1 ha)
        exact ⟨⟨.inr k, a⟩, (mem_combine (p := Sum.elim p q) (s := (join x y, u + v))).2 ha, fun f g h =>
          expect_mono_supp _ fun o _ => h _ _ (inr x y u v hu hv k a o)⟩
  have e₁ := combine_ends h₁
  have e₂ := combine_ends h₂
  rw [key, Process.prod_value (f := fun s => F₁ s.1 - l * C₁ s.2) (g := fun s => F₂ s.1 - l * C₂ s.2)
    e₁ e₂ (x, 0) (y, 0) hn]
  simp only [Process.priced]
  rw [Process.V_eq_of_rank_le e₁ n (x, 0) (by simp only; omega),
    Process.V_eq_of_rank_le e₂ n (y, 0) (by simp only; omega)]

end Groups

end CPTheory
