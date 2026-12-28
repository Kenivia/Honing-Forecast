import CPTheory.OrderRule

/-!
# Several systems one after another

Section 11.3 of `../../problem.tex`, Proposition 20: any number of systems with one target, all costs curving evenly. Each is a pair:
its flexibility `f` (how much more it gives per rise of the price) and its luck `v` (the mean square of what it gives over its plan).
What comes last has the flexibility `r` and no luck.

* `flex`: the flexibility of all from here on. `luckCost`: what luck costs in this order, `v` over twice that, added up.
* `Queue.least`, `Queue.attained`: no answers of the systems, each knowing the luck so far, cost less than that, and some cost just
  that.
* `luckCost_known`: with all luck known first it costs the least. `swap_iff`: which of two neighbours goes first.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]

/-- Flexibility of these and of what comes last. -/
def flex (r : W) : List (W × W) → W
  | [] => r
  | s :: l => s.1 + flex r l

/-- What luck costs, one after another. -/
def luckCost (r : W) : List (W × W) → W
  | [] => 0
  | s :: l => s.2 / (2 * flex r (s :: l)) + luckCost r l

theorem flex_pos {r : W} (hr : 0 < r) : ∀ {l : List (W × W)}, (∀ s ∈ l, 0 < s.1) → 0 < flex r l
  | [], _ => hr
  | s :: _, h => add_pos (h s (by simp)) (flex_pos hr fun t ht => h t (by simp [ht]))

theorem le_flex {r : W} : ∀ {l : List (W × W)}, (∀ s ∈ l, 0 < s.1) → r ≤ flex r l
  | [], _ => le_rfl
  | s :: _, h => (le_flex fun t ht => h t (by simp [ht])).trans (le_add_of_nonneg_left (h s (by simp)).le)

/-! ### One system's answer -/

/-- `m` more from a system, the rest for what comes after it: the least, and by how much another answer is dearer. -/
theorem answer_eq {f F x m : W} (hf : 0 < f) (hF : 0 < F) :
    m ^ 2 / (2 * f) + (x - m) ^ 2 / (2 * F) = x ^ 2 / (2 * (f + F)) + (f + F) / (2 * f * F) * (m - f * x / (f + F)) ^ 2 := by
  have h1 := hf.ne'
  have h2 := hF.ne'
  have h3 := (add_pos hf hF).ne'
  field_simp
  ring

/-- A system with its luck, whatever the systems before it have left missing. -/
structure Lucky (W : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] where
  Ω : Type
  [fin : FinEnum Ω]
  [some : Nonempty Ω]
  law : Findist W Ω
  luck : Ω → W
  f : W
  pos : 0 < f
  fair : law.expect luck = 0

attribute [instance] Lucky.fin Lucky.some

namespace Lucky

variable (s : Lucky W)

/-- its luck, as a mean square -/
def v : W := s.law.expect fun o => s.luck o ^ 2

/-- flexibility and luck -/
def pair : W × W := (s.f, s.v)

theorem mean_sq (x : W) : (s.law.expect fun o => (x + s.luck o) ^ 2) = x ^ 2 + s.v := by
  have e : (fun o => (x + s.luck o) ^ 2) = fun o => x ^ 2 + (2 * x * s.luck o + s.luck o ^ 2) := by
    funext o
    ring
  rw [e, expect_const_add, expect_add', Pair.mean_mul, show s.law.expect (fun o => s.luck o) = 0 from s.fair, mul_zero, zero_add]
  rfl

end Lucky

/-! ### All of them -/

/-- Answers of these systems, one after another, each knowing how much is missing and its own luck. -/
def Answers (W : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] : List (Lucky W) → Type
  | [] => Unit
  | s :: l => W → s.Ω → W × Answers W l

namespace Queue

/-- Mean cost over the plan with `x` missing at first, what is missing in the end costing `y² / (2 r)`. -/
def cost (r : W) : (l : List (Lucky W)) → Answers W l → W → W
  | [], _, x => x ^ 2 / (2 * r)
  | s :: l, a, x => s.law.expect fun o => (a x o).1 ^ 2 / (2 * s.f) + cost r l (a x o).2 (x + s.luck o - (a x o).1)

theorem least {r : W} (hr : 0 < r) : ∀ (l : List (Lucky W)) (a : Answers W l) (x : W),
    x ^ 2 / (2 * flex r (l.map Lucky.pair)) + luckCost r (l.map Lucky.pair) ≤ cost r l a x
  | [], _, x => by simp [flex, luckCost, cost]
  | s :: l, a, x => by
    have hF : 0 < flex r (l.map Lucky.pair) := flex_pos hr (by
      intro t ht
      obtain ⟨u, -, rfl⟩ := List.mem_map.1 ht
      exact u.pos)
    have h1 : (s.law.expect fun o => (x + s.luck o) ^ 2 / (2 * (s.f + flex r (l.map Lucky.pair))) + luckCost r (l.map Lucky.pair)) ≤
        cost r (s :: l) a x := by
      refine expect_mono_supp _ fun o _ => ?_
      have ih := least hr l (a x o).2 (x + s.luck o - (a x o).1)
      have e := answer_eq (x := x + s.luck o) (m := (a x o).1) s.pos hF
      have sq : 0 ≤ (s.f + flex r (l.map Lucky.pair)) / (2 * s.f * flex r (l.map Lucky.pair)) *
          ((a x o).1 - s.f * (x + s.luck o) / (s.f + flex r (l.map Lucky.pair))) ^ 2 :=
        mul_nonneg (div_nonneg (add_pos s.pos hF).le (mul_nonneg (mul_nonneg zero_le_two s.pos.le) hF.le)) (sq_nonneg _)
      linarith
    refine le_trans (le_of_eq ?_) h1
    rw [expect_add_const]
    have e : (s.law.expect fun o => (x + s.luck o) ^ 2 / (2 * (s.f + flex r (l.map Lucky.pair)))) =
        (x ^ 2 + s.v) / (2 * (s.f + flex r (l.map Lucky.pair))) := by
      rw [← s.mean_sq x, div_eq_inv_mul, ← Pair.mean_mul]
      exact congrArg _ (funext fun o => div_eq_inv_mul _ _)
    rw [e]
    simp only [List.map_cons, flex, luckCost, Lucky.pair]
    ring

/-- The answers that cost the least: each takes its part of what is missing. -/
def best (r : W) : (l : List (Lucky W)) → Answers W l
  | [] => ()
  | s :: l => fun x o => (s.f * (x + s.luck o) / (s.f + flex r (l.map Lucky.pair)), best r l)

theorem attained {r : W} (hr : 0 < r) : ∀ (l : List (Lucky W)) (x : W),
    cost r l (best r l) x = x ^ 2 / (2 * flex r (l.map Lucky.pair)) + luckCost r (l.map Lucky.pair)
  | [], x => by simp [flex, luckCost, cost]
  | s :: l, x => by
    have hF : 0 < flex r (l.map Lucky.pair) := flex_pos hr (by
      intro t ht
      obtain ⟨u, -, rfl⟩ := List.mem_map.1 ht
      exact u.pos)
    have e : cost r (s :: l) (best r (s :: l)) x = s.law.expect fun o =>
        (x + s.luck o) ^ 2 / (2 * (s.f + flex r (l.map Lucky.pair))) + luckCost r (l.map Lucky.pair) := by
      simp only [cost, best]
      refine congrArg _ (funext fun o => ?_)
      rw [attained hr l]
      have e := answer_eq (x := x + s.luck o) (m := s.f * (x + s.luck o) / (s.f + flex r (l.map Lucky.pair))) s.pos hF
      simp only [sub_self, ne_eq, OfNat.ofNat_ne_zero, not_false_eq_true, zero_pow, mul_zero, add_zero] at e
      linarith
    rw [e, expect_add_const]
    have e : (s.law.expect fun o => (x + s.luck o) ^ 2 / (2 * (s.f + flex r (l.map Lucky.pair)))) =
        (x ^ 2 + s.v) / (2 * (s.f + flex r (l.map Lucky.pair))) := by
      rw [← s.mean_sq x, div_eq_inv_mul, ← Pair.mean_mul]
      exact congrArg _ (funext fun o => div_eq_inv_mul _ _)
    rw [e]
    simp only [List.map_cons, flex, luckCost, Lucky.pair]
    ring

end Queue

/-- If all could answer all luck it would cost this, which no order beats. -/
theorem luckCost_known {r : W} (hr : 0 < r) : ∀ {l : List (W × W)}, (∀ s ∈ l, 0 < s.1) → (∀ s ∈ l, 0 ≤ s.2) → ∀ {F : W},
    flex r l ≤ F → (l.map Prod.snd).sum / (2 * F) ≤ luckCost r l
  | [], _, _, _, _ => by simp [luckCost]
  | s :: l, h, hv, F, hF => by
    have h' : ∀ t ∈ l, 0 < t.1 := fun t ht => h t (by simp [ht])
    have pos := flex_pos hr h
    have ih := luckCost_known hr h' (fun t ht => hv t (by simp [ht])) (F := F)
      ((le_add_of_nonneg_left (h s (by simp)).le).trans hF)
    have one : s.2 / (2 * F) ≤ s.2 / (2 * flex r (s :: l)) :=
      div_le_div_of_nonneg_left (hv s (by simp)) (mul_pos zero_lt_two pos) (mul_le_mul_of_nonneg_left hF zero_le_two)
    simp only [List.map_cons, List.sum_cons, luckCost, add_div]
    exact add_le_add one ih

/-- **Which of two neighbours goes first:** the one with more luck for its flexibility, and that over the flexibility from it on. -/
theorem swap_iff {r : W} (hr : 0 < r) {a b : W × W} {l : List (W × W)} (ha : 0 < a.1) (hb : 0 < b.1) (h : ∀ s ∈ l, 0 < s.1) :
    luckCost r (a :: b :: l) ≤ luckCost r (b :: a :: l) ↔
      b.2 / (b.1 * (b.1 + flex r l)) ≤ a.2 / (a.1 * (a.1 + flex r l)) := by
  have hF := flex_pos hr h
  set F := flex r l with hFe
  have p1 : 0 < a.1 + F := add_pos ha hF
  have p2 : 0 < b.1 + F := add_pos hb hF
  have p3 : 0 < a.1 + (b.1 + F) := add_pos ha p2
  have e : luckCost r (b :: a :: l) - luckCost r (a :: b :: l) =
      a.1 * b.1 / (2 * (a.1 + (b.1 + F))) * (a.2 / (a.1 * (a.1 + F)) - b.2 / (b.1 * (b.1 + F))) := by
    have e1 : b.1 + (a.1 + F) = a.1 + (b.1 + F) := by ring
    simp only [luckCost, flex, ← hFe, e1]
    have n1 := p1.ne'
    have n2 := p2.ne'
    have n3 := p3.ne'
    have n4 := ha.ne'
    have n5 := hb.ne'
    field_simp
    ring
  have pos : 0 < a.1 * b.1 / (2 * (a.1 + (b.1 + F))) := div_pos (mul_pos ha hb) (mul_pos zero_lt_two p3)
  constructor
  · intro h
    have := nonneg_of_mul_nonneg_right (by rw [← e]; linarith) pos
    linarith
  · intro h
    have := mul_nonneg pos.le (sub_nonneg.2 h)
    rw [← e] at this
    linarith

end CPTheory
