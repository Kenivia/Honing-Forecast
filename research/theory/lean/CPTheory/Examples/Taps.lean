import CPTheory.Owned

/-!
# Taps with a guarantee

Section 10.1 of `../../problem.tex`, Proposition 14. A tap succeeds with chance `r`; failures add up until the next one is
sure. All the juice of a tap doubles its chance and what its failure adds. `c` is what a tap costs, `p` all its juice.

* `need_mono`: at any prices a failure never sets back.
* `juice_first`, `no_juice`: with none or all of the juice on a tap, the best is all of it on the first taps and
  none after, and never any if it costs more than the tap.
* `Piece.stages`: so a piece of gear honed this way is a project in stages at any prices, and Propositions 5, 6 and 12 hold
  for it.
-/

set_option linter.unusedSectionVars false

namespace CPTheory.Examples.Taps

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W]

/-- A tap without juice, `after` being what a failure leaves. -/
def plain (c r : W) (after : W) : W := c + (1 - r) * after
/-- A tap with all the juice: twice the chance, and twice the way to the sure tap. -/
def full (c p r : W) (after : W) : W := c + p + (1 - 2 * r) * after

/-- Least mean cost of a success with so many taps' worth of failures missing until it is sure. -/
def need (c p r : W) : ℕ → W
  | 0 => c
  | 1 => min (plain c r c) (full c p r c)
  | m + 2 => min (plain c r (need c p r (m + 1))) (full c p r (need c p r m))

/-- All the juice is right with one more than `m` missing. -/
def Juice (c p r : W) (m : ℕ) : Prop := full c p r (need c p r (m - 1)) ≤ plain c r (need c p r m)

variable {c p r : W}

theorem need_succ (m : ℕ) : need c p r (m + 1) =
    min (plain c r (need c p r m)) (full c p r (need c p r (m - 1))) := by
  cases m <;> rfl

theorem le_need (hc : 0 ≤ c) (hp : 0 ≤ p) (h1 : 2 * r ≤ 1) : ∀ m, c ≤ need c p r m := by
  intro m
  induction m using Nat.strong_induction_on with
  | _ m ih =>
    cases m with
    | zero => exact le_rfl
    | succ m =>
      rw [need_succ]
      have a := ih m (by omega)
      have b := ih (m - 1) (by omega)
      refine le_min ?_ ?_
      · simp only [plain]; nlinarith
      · simp only [full]; nlinarith

/-- **A failure never sets back**: the less is missing, the less a sure success costs. At any prices. -/
theorem need_mono (hc : 0 ≤ c) (hp : 0 ≤ p) (_ : 0 ≤ r) (h1 : 2 * r ≤ 1) : Monotone (need c p r) := by
  refine monotone_nat_of_le_succ fun m => ?_
  induction m using Nat.strong_induction_on with
  | _ m ih =>
    cases m with
    | zero => exact le_need hc hp h1 1
    | succ m =>
      rw [need_succ, need_succ]
      have a := ih m (by omega)
      refine min_le_min ?_ ?_
      · simp only [plain]; nlinarith
      · simp only [full]
        cases m with
        | zero => exact le_rfl
        | succ m => simp only [Nat.add_sub_cancel]; nlinarith [ih m (by omega)]

/-- **Juice first, then none**: where all the juice is right, it still is with one more missing. -/
theorem juice_first (hc : 0 ≤ c) (h0 : 0 ≤ r) (h1 : 2 * r ≤ 1) (hpc : p ≤ c) (m : ℕ)
    (h : Juice c p r m) : Juice c p r (m + 1) := by
  have e : need c p r (m + 1) = full c p r (need c p r (m - 1)) := by
    rw [need_succ, min_eq_right h]
  simp only [Juice, Nat.add_sub_cancel, e]
  cases m with
  | zero =>
    simp only [Juice, full, plain, need] at *
    simp only [Nat.zero_sub, need] at *
    nlinarith [mul_nonneg h0 (sub_nonneg.2 hpc), mul_nonneg hc (sq_nonneg (1 - r))]
  | succ m =>
    have h2 : need c p r (m + 1) ≤ plain c r (need c p r m) := by rw [need_succ]; exact min_le_left _ _
    simp only [Nat.add_sub_cancel, full, plain] at *
    nlinarith [mul_nonneg h0 (sub_nonneg.2 hpc)]

theorem need_le (hc : 0 ≤ c) (h0 : 0 ≤ r) (h1 : 2 * r ≤ 1) : ∀ m, r * need c p r m ≤ c := by
  intro m
  induction m with
  | zero => simp only [need]; nlinarith
  | succ m ih =>
    have : need c p r (m + 1) ≤ plain c r (need c p r m) := by rw [need_succ]; exact min_le_left _ _
    simp only [plain] at this
    nlinarith

/-- **Never where all the juice of a tap costs more than the tap.** -/
theorem no_juice (hc : 0 ≤ c) (h0 : 0 ≤ r) (h1 : 2 * r ≤ 1) (hpc : c ≤ p) (m : ℕ) :
    plain c r (need c p r m) ≤ full c p r (need c p r (m - 1)) := by
  cases m with
  | zero => simp only [plain, full, Nat.zero_sub, need]; nlinarith
  | succ m =>
    have h2 : need c p r (m + 1) ≤ plain c r (need c p r m) := by rw [need_succ]; exact min_le_left _ _
    have h3 := need_le (p := p) hc h0 h1 m
    simp only [plain, full, Nat.add_sub_cancel] at *
    nlinarith

/-! ### As a project in stages -/

variable [CharZero W] [Archimedean W] {M : Type} [Fintype M]

/-- A piece of gear: by level the chance of a tap, how many taps' worth of failures make it sure, and what a tap and all its
juice use. -/
structure Piece (W M : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] where
  top : ℕ
  rate : ℕ → W
  sure : ℕ → ℕ
  tap : ℕ → M → W
  juice : ℕ → M → W
  rate_nonneg : ∀ i, 0 ≤ rate i
  rate_le : ∀ i, 2 * rate i ≤ 1
  tap_nonneg : ∀ i, 0 ≤ tap i
  juice_nonneg : ∀ i, 0 ≤ juice i

namespace Piece

variable (g : Piece W M)

/-- Chance of a tap, juiced or not, with so much missing. -/
def chance (i m : ℕ) (a : Bool) : W := if m = 0 then 1 else if a then 2 * g.rate i else g.rate i

theorem chance_mem (i m : ℕ) (a : Bool) : 0 ≤ g.chance i m a ∧ g.chance i m a ≤ 1 := by
  have h0 := g.rate_nonneg i
  have h1 := g.rate_le i
  unfold chance
  split_ifs <;> constructor <;> linarith

/-- State: level, and taps' worth of failures missing. -/
@[reducible] def project : Project W M where
  X := Fin (g.top + 1) × ℕ
  A := Bool
  acts x := if x.1 = Fin.last g.top then ∅ else Finset.univ
  Out _ := Fin 2
  law x a := coin (g.chance x.1 x.2 a) (g.chance_mem _ _ _).1 (g.chance_mem _ _ _).2
  move x a o := if o = 0 then (x.1 + 1, g.sure (x.1 + 1 : Fin (g.top + 1))) else (x.1, x.2 - if a then 2 else 1)
  use x a := if a then g.tap x.1 + g.juice x.1 else g.tap x.1
  use_nonneg x a := by
    split_ifs
    · exact add_nonneg (g.tap_nonneg _) (g.juice_nonneg _)
    · exact g.tap_nonneg _

/-- Mean cost of the level at hand, at these prices. -/
def left (q : M → W) (i m : ℕ) : W := need (atPrices q (g.tap i)) (atPrices q (g.juice i)) (g.rate i) m

variable {g} {q : M → W}

theorem atPrices_nonneg (hq : 0 ≤ q) {u : M → W} (hu : 0 ≤ u) : 0 ≤ atPrices q u :=
  Finset.sum_nonneg fun m _ => mul_nonneg (hq m) (hu m)

theorem ne_last {x : g.project.X} {a : g.project.A} (h : a ∈ g.project.acts x) : x.1 ≠ Fin.last g.top := fun e => by
  rw [show g.project.acts x = ∅ from ite_eq_left e] at h
  exact Finset.notMem_empty _ h

theorem val_succ {x : g.project.X} (h : x.1 ≠ Fin.last g.top) : (x.1 + 1).val = x.1.val + 1 :=
  Fin.val_add_one_of_lt (Fin.lt_last_iff_ne_last.2 h)

/-- A tap and what a failure leaves, on average. -/
theorem after (x : g.project.X) (a : Bool) (h : x.1 ≠ Fin.last g.top) :
    (atPrices q (g.project.use x a) + (g.project.law x a).expect fun o =>
      if (g.project.move x a o).1.val = x.1.val then
        g.left q (g.project.move x a o).1 (g.project.move x a o).2 else 0) =
    atPrices q (g.tap x.1) + (if a then atPrices q (g.juice x.1) else 0) +
      (1 - g.chance x.1 x.2 a) * g.left q x.1 (x.2 - if a then 2 else 1) := by
  have h1 : (g.project.law x a).expect (fun o =>
      if (g.project.move x a o).1.val = x.1.val then
        g.left q (g.project.move x a o).1 (g.project.move x a o).2 else 0) =
      (1 - g.chance x.1 x.2 a) * g.left q x.1 (x.2 - if a then 2 else 1) := by
    refine (expect_coin (h0 := (g.chance_mem _ _ _).1) (h1 := (g.chance_mem _ _ _).2) _).trans ?_
    have := val_succ h
    simp [this]
  rw [h1]
  cases a <;> simp [atPrices, mul_add, Finset.sum_add_distrib]

/-- **A project in stages, at any prices.** -/
def stages (g : Piece W M) (q : M → W) (hq : 0 ≤ q) :
    Stages g.project fun x a => atPrices q (g.project.use x a) where
  top := g.top
  level x := x.1.val
  left x := g.left q x.1 x.2
  full i := g.left q i (g.sure i)
  left_nonneg x := (atPrices_nonneg hq (g.tap_nonneg _)).trans
    (le_need (atPrices_nonneg hq (g.tap_nonneg _)) (atPrices_nonneg hq (g.juice_nonneg _)) (g.rate_le _) _)
  full_nonneg i := (atPrices_nonneg hq (g.tap_nonneg _)).trans
    (le_need (atPrices_nonneg hq (g.tap_nonneg _)) (atPrices_nonneg hq (g.juice_nonneg _)) (g.rate_le _) _)
  level_le x := Nat.le_of_lt_succ x.1.isLt
  next x a ha o _ := by
    have hv := val_succ (ne_last ha)
    rcases (Fin.exists_fin_two (p := (o = ·))).1 ⟨o, rfl⟩ with rfl | rfl
    · refine .inr ⟨hv, ?_⟩
      change g.left q (x.1 + 1).val (g.sure (x.1 + 1).val) = _
      rw [hv]
    · exact .inl ⟨rfl, need_mono (atPrices_nonneg hq (g.tap_nonneg _)) (atPrices_nonneg hq (g.juice_nonneg _))
        (g.rate_nonneg _) (g.rate_le _) (Nat.sub_le _ _)⟩
  least x a ha := by
    rw [after x a (ne_last ha)]
    have hj := atPrices_nonneg hq (g.juice_nonneg x.1)
    rcases x with ⟨i, m⟩
    cases m with
    | zero => cases a <;> simp [chance, left, need, hj]
    | succ m =>
      simp only [left, need_succ]
      cases a
      · refine (min_le_left _ _).trans (le_of_eq ?_)
        simp [chance, plain]
      · refine (min_le_right _ _).trans (le_of_eq ?_)
        simp [chance, full]
  go x hx := by
    have hi : x.1 ≠ Fin.last g.top := fun e => by simp [e] at hx
    have ha : ∀ a : Bool, a ∈ g.project.acts x := fun a => by
      rw [show g.project.acts x = Finset.univ from ite_eq_right hi]
      exact Finset.mem_univ a
    have key : ∃ a : Bool, g.left q x.1 x.2 = atPrices q (g.tap x.1) +
        (if a then atPrices q (g.juice x.1) else 0) + (1 - g.chance x.1 x.2 a) * g.left q x.1 (x.2 - if a then 2 else 1) := by
      rcases x with ⟨i, m⟩
      cases m with
      | zero => exact ⟨false, by simp [chance, left, need]⟩
      | succ m =>
        rcases min_choice (plain (atPrices q (g.tap i)) (g.rate i) (g.left q i m))
          (full (atPrices q (g.tap i)) (atPrices q (g.juice i)) (g.rate i) (g.left q i (m - 1))) with h | h
        · refine ⟨false, ?_⟩
          simp only [left, need_succ] at h ⊢
          rw [h]
          simp [chance, plain]
        · refine ⟨true, ?_⟩
          simp only [left, need_succ] at h ⊢
          rw [h]
          simp [chance, full]
    obtain ⟨a, h⟩ := key
    exact ⟨a, ha a, h.trans (after x a hi).symm⟩

end Piece

end CPTheory.Examples.Taps
