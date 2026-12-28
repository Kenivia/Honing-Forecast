import CPTheory.Measuring
import CPTheory.Order

/-!
# Which of two goes first

Section 11.3 of `../../problem.tex`, Proposition 19: two systems where all costs curve evenly. Each has luck in what it gives
(`α`, `β`: mean 0, mean squares `a2`, `b2`) and can then give more or less at a price: `m` more costs `m² / (2 f)`, `f` being
how much more it gives per rise of the price. What is left to pay curves by `kA`, `kB` in what each gives and by `h` in both:
through a shared target, a shared stat, or anything else.

* `Pair.known`: the least cost of a system's answer when the other's part is known.
* `Pair.first_le`, `Pair.first_attained`: `A` first costs `first`, exactly. The same for `free` (each answers all luck) and `alone`
  (each only its own).
* `Pair.goes_first`: `A` goes first just if `a2 / (fA (1 + kA fA))` is the larger. The tie `h` is not in it, but with a shared
  target `kA` and `kB` are the same number as `h`.
* `Pair.stakes`: what the order is worth. `Pair.two_orders`: what no way back loses in one order is
  what the luck of the second is worth in the other.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]

/-! ### Squares completed -/

theorem known_aux {f k h x β n q : W} (hf : f ≠ 0) (hq : q ≠ 0) (e : q = 1 + k * f) :
    n ^ 2 / (2 * f) + (2 * h * x * (β + n) + k * (β + n) ^ 2) / 2 =
      (k * β ^ 2 + 2 * h * x * β - f * h ^ 2 * x ^ 2) / (2 * q) +
        q / (2 * f) * (n - -f * (h * x + k * β) / q) ^ 2 := by
  field_simp
  rw [e]
  ring

theorem own_aux {f k h g q D α m : W} (hf : f ≠ 0) (hq : q ≠ 0) (hD : D ≠ 0) (e : D = (1 + k * f) * q - h ^ 2 * f * g) :
    m ^ 2 / (2 * f) + k * (α + m) ^ 2 / 2 - g * h ^ 2 * (α + m) ^ 2 / (2 * q) =
      α ^ 2 * (k * q - h ^ 2 * g) / (2 * D) + D / (2 * f * q) * (m - -f * (k * q - h ^ 2 * g) / D * α) ^ 2 := by
  field_simp
  rw [e]
  ring

theorem stakes_aux {f g k l h a b p q D : W} (hf : f ≠ 0) (hg : g ≠ 0) (hp : p ≠ 0) (hq : q ≠ 0) (hD : D ≠ 0)
    (e : D = p * q - h ^ 2 * f * g) (ep : p = 1 + k * f) (eq : q = 1 + l * g) :
    b * (l * p - h ^ 2 * f) / (2 * D) + a * k / (2 * p) - (a * (k * q - h ^ 2 * g) / (2 * D) + b * l / (2 * q)) =
      h ^ 2 * f * g / (2 * D) * (a / (f * p) - b / (g * q)) := by
  field_simp
  rw [e, ep, eq]
  ring

theorem free_aux {f g k l h a b m n p q D : W} (hf : f ≠ 0) (hg : g ≠ 0) (hq : q ≠ 0) (hD : D ≠ 0) (ep : p = 1 + k * f)
    (eq : q = 1 + l * g) (e : D = p * q - h ^ 2 * f * g) :
    m ^ 2 / (2 * f) + n ^ 2 / (2 * g) + (k * (a + m) ^ 2 + 2 * h * (a + m) * (b + n) + l * (b + n) ^ 2) / 2 =
      a ^ 2 * ((k * q - h ^ 2 * g) / (2 * D)) + (a * (h / D) * b + (l * p - h ^ 2 * f) / (2 * D) * b ^ 2) +
        (q / (2 * g) * (n - -g * (h * (a + m) + l * b) / q) ^ 2 +
          D / (2 * f * q) * (m - -f * ((k * q - h ^ 2 * g) * a + h * b) / D) ^ 2) := by
  field_simp
  rw [e, ep, eq]
  ring

theorem alone_aux {f k a m q : W} (hf : f ≠ 0) (hq : q ≠ 0) (e : q = 1 + k * f) :
    m ^ 2 / (2 * f) + k * (a + m) ^ 2 / 2 = k / (2 * q) * a ^ 2 + q / (2 * f) * (m + f * k / q * a) ^ 2 := by
  field_simp
  rw [e]
  ring

theorem form_aux {f g h M N p q D : W} (hf : f ≠ 0) (hg : g ≠ 0) (hp : p ≠ 0) (e : D = p * q - h ^ 2 * f * g) :
    p / (2 * f) * M ^ 2 + q / (2 * g) * N ^ 2 + h * (M * N) =
      p / (2 * f) * (M + h * f / p * N) ^ 2 + D / (2 * g * p) * N ^ 2 := by
  field_simp
  rw [e]
  ring

theorem over_aux (h a b p q : W) : h * a / (p * q) * b = h * (a / p) * (b / q) := by ring

theorem split_aux {k h x β c d t q f : W} (hq : q ≠ 0) :
    c + k * x ^ 2 / 2 + ((d * β ^ 2 + 2 * h * x * β - f * h ^ 2 * x ^ 2) / (2 * q) + t) =
      c + k * x ^ 2 / 2 - f * h ^ 2 * x ^ 2 / (2 * q) + (d / (2 * q) * β ^ 2 + (h * x / q * β + t)) := by
  field_simp
  ring

/-- How two systems and what is left to pay curve. -/
structure Pair (W : Type) [Field W] [LinearOrder W] [IsStrictOrderedRing W] where
  (fA fB kA kB h : W)
  hfA : 0 < fA
  hfB : 0 < fB
  hA : 0 < 1 + kA * fA
  hB : 0 < 1 + kB * fB
  /-- there is a best answer for both together -/
  hD : 0 < (1 + kA * fA) * (1 + kB * fB) - h ^ 2 * fA * fB

namespace Pair

variable (p : Pair W)

/-- What is to pay if `A` came out `α` over its plan and then gives `m` more, `B` `β` and `n`. -/
def cost (α β m n : W) : W :=
  m ^ 2 / (2 * p.fA) + n ^ 2 / (2 * p.fB) +
    (p.kA * (α + m) ^ 2 + 2 * p.h * (α + m) * (β + n) + p.kB * (β + n) ^ 2) / 2

/-- The two seen the other way round. -/
def swap : Pair W where
  fA := p.fB
  fB := p.fA
  kA := p.kB
  kB := p.kA
  h := p.h
  hfA := p.hfB
  hfB := p.hfA
  hA := p.hB
  hB := p.hA
  hD := by have := p.hD; linarith

def D : W := (1 + p.kA * p.fA) * (1 + p.kB * p.fB) - p.h ^ 2 * p.fA * p.fB

/-- Mean cost of the luck of both with `A` first: `B` can answer both, `A` its own only. -/
def first (a2 b2 : W) : W :=
  a2 * (p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D) + b2 * p.kB / (2 * (1 + p.kB * p.fB))

/-- The same if each answers all luck there is. -/
def free (a2 b2 : W) : W :=
  a2 * (p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D) +
    b2 * (p.kB * (1 + p.kA * p.fA) - p.h ^ 2 * p.fA) / (2 * p.D)

/-- And if each answers only its own. -/
def alone (a2 b2 : W) : W := a2 * p.kA / (2 * (1 + p.kA * p.fA)) + b2 * p.kB / (2 * (1 + p.kB * p.fB))

/-- What `B` answers, knowing that `A` is at `x`. -/
def answer (x β : W) : W := -p.fB * (p.h * x + p.kB * β) / (1 + p.kB * p.fB)

/-- `B`'s part once `A` is at `x`: its least, and by how much any other answer is dearer. -/
theorem known (x β n : W) :
    n ^ 2 / (2 * p.fB) + (2 * p.h * x * (β + n) + p.kB * (β + n) ^ 2) / 2 =
      (p.kB * β ^ 2 + 2 * p.h * x * β - p.fB * p.h ^ 2 * x ^ 2) / (2 * (1 + p.kB * p.fB)) +
        (1 + p.kB * p.fB) / (2 * p.fB) * (n - p.answer x β) ^ 2 :=
  known_aux p.hfB.ne' p.hB.ne' rfl

/-- what `A` answers to its own luck, `B` coming after it -/
def lead (α : W) : W := -p.fA * (p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / p.D * α

theorem own (α m : W) :
    m ^ 2 / (2 * p.fA) + p.kA * (α + m) ^ 2 / 2 - p.fB * p.h ^ 2 * (α + m) ^ 2 / (2 * (1 + p.kB * p.fB)) =
      α ^ 2 * (p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D) +
        p.D / (2 * p.fA * (1 + p.kB * p.fB)) * (m - p.lead α) ^ 2 :=
  own_aux p.hfA.ne' p.hB.ne' p.hD.ne' rfl

variable {Ω Ω' : Type} [FinEnum Ω] [Nonempty Ω] [FinEnum Ω'] [Nonempty Ω'] {P : Findist W Ω} {Q : Findist W Ω'}
  {α : Ω → W} {β : Ω' → W} {a2 b2 : W}

theorem mean_mul (c : W) (X : Ω → W) : (P.expect fun o => c * X o) = c * P.expect X := Findist.expect_smul

/-- Mean cost with `A` first: its answer `m` knows its own luck, `B`'s answer `n` that of both. -/
def play (P : Findist W Ω) (Q : Findist W Ω') (α : Ω → W) (β : Ω' → W) (m : Ω → W) (n : Ω → Ω' → W) : W :=
  P.expect fun o => Q.expect fun o' => p.cost (α o) (β o') (m o) (n o o')

theorem play_eq (hβ : Q.expect β = 0) (hb : Q.expect (fun o => β o ^ 2) = b2) (ha : P.expect (fun o => α o ^ 2) = a2)
    (m : Ω → W) (n : Ω → Ω' → W) : p.play P Q α β m n = p.first a2 b2 +
      ((P.expect fun o => p.D / (2 * p.fA * (1 + p.kB * p.fB)) * (m o - p.lead (α o)) ^ 2) +
        P.expect fun o => Q.expect fun o' =>
          (1 + p.kB * p.fB) / (2 * p.fB) * (n o o' - p.answer (α o + m o) (β o')) ^ 2) := by
  have inner : ∀ o, (Q.expect fun o' => p.cost (α o) (β o') (m o) (n o o')) =
      (α o ^ 2 * ((p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D)) + b2 * p.kB / (2 * (1 + p.kB * p.fB))) +
        (p.D / (2 * p.fA * (1 + p.kB * p.fB)) * (m o - p.lead (α o)) ^ 2 +
        Q.expect fun o' => (1 + p.kB * p.fB) / (2 * p.fB) * (n o o' - p.answer (α o + m o) (β o')) ^ 2) := by
    intro o
    set x := α o + m o with hx
    have e : (fun o' => p.cost (α o) (β o') (m o) (n o o')) = fun o' =>
        (m o ^ 2 / (2 * p.fA) + p.kA * x ^ 2 / 2 - p.fB * p.h ^ 2 * x ^ 2 / (2 * (1 + p.kB * p.fB))) +
          (p.kB / (2 * (1 + p.kB * p.fB)) * β o' ^ 2 + (p.h * x / (1 + p.kB * p.fB) * β o' +
            (1 + p.kB * p.fB) / (2 * p.fB) * (n o o' - p.answer x (β o')) ^ 2)) := by
      funext o'
      have k := p.known x (β o') (n o o')
      unfold cost
      rw [← hx]
      have s : m o ^ 2 / (2 * p.fA) + n o o' ^ 2 / (2 * p.fB) +
          (p.kA * x ^ 2 + 2 * p.h * x * (β o' + n o o') + p.kB * (β o' + n o o') ^ 2) / 2 =
          m o ^ 2 / (2 * p.fA) + p.kA * x ^ 2 / 2 +
            (n o o' ^ 2 / (2 * p.fB) + (2 * p.h * x * (β o' + n o o') + p.kB * (β o' + n o o') ^ 2) / 2) := by ring
      rw [s, k]
      exact split_aux p.hB.ne'
    rw [e, expect_const_add]
    have a1 : (Q.expect fun o' => p.kB / (2 * (1 + p.kB * p.fB)) * β o' ^ 2 + (p.h * x / (1 + p.kB * p.fB) * β o' +
        (1 + p.kB * p.fB) / (2 * p.fB) * (n o o' - p.answer x (β o')) ^ 2)) =
        p.kB / (2 * (1 + p.kB * p.fB)) * b2 +
          Q.expect fun o' => (1 + p.kB * p.fB) / (2 * p.fB) * (n o o' - p.answer x (β o')) ^ 2 := by
      rw [expect_add', expect_add', mean_mul, mean_mul, hb, show Q.expect (fun o' => β o') = 0 from hβ, mul_zero, zero_add]
    rw [a1, hx, p.own (α o) (m o)]
    ring
  unfold play
  simp only [inner]
  rw [expect_add', expect_add', expect_add', Findist.expect_const]
  have u : (P.expect fun o => α o ^ 2 * ((p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D))) =
      (p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D) * a2 := by
    rw [← ha, ← mean_mul]
    exact congrArg _ (funext fun o => mul_comm _ _)
  rw [u]
  unfold first
  ring

theorem expect_nonneg' {X : Ω → W} (h : ∀ o, 0 ≤ X o) : 0 ≤ P.expect X := by
  have := expect_mono_supp P (X := fun _ => 0) (Y := X) fun o _ => h o
  rwa [Findist.expect_const] at this

/-- With `A` first nothing costs less than `first`. -/
theorem first_le (hβ : Q.expect β = 0) (hb : Q.expect (fun o => β o ^ 2) = b2) (ha : P.expect (fun o => α o ^ 2) = a2)
    (m : Ω → W) (n : Ω → Ω' → W) : p.first a2 b2 ≤ p.play P Q α β m n := by
  rw [p.play_eq hβ hb ha]
  have h1 : 0 ≤ p.D / (2 * p.fA * (1 + p.kB * p.fB)) :=
    div_nonneg p.hD.le (mul_nonneg (mul_nonneg zero_le_two p.hfA.le) p.hB.le)
  have h2 : 0 ≤ (1 + p.kB * p.fB) / (2 * p.fB) := div_nonneg p.hB.le (mul_nonneg zero_le_two p.hfB.le)
  have h3 := expect_nonneg' (P := P) fun o => mul_nonneg h1 (sq_nonneg (m o - p.lead (α o)))
  have h4 := expect_nonneg' (P := P) fun o =>
    expect_nonneg' (P := Q) fun o' => mul_nonneg h2 (sq_nonneg (n o o' - p.answer (α o + m o) (β o')))
  linarith

/-- And some answers cost just that. -/
theorem first_attained (hβ : Q.expect β = 0) (hb : Q.expect (fun o => β o ^ 2) = b2)
    (ha : P.expect (fun o => α o ^ 2) = a2) : ∃ m n, p.play P Q α β m n = p.first a2 b2 := by
  refine ⟨fun o => p.lead (α o), fun o o' => p.answer (α o + p.lead (α o)) (β o'), ?_⟩
  rw [p.play_eq hβ hb ha]
  simp [Findist.expect_const]

/-- Mean cost where both answers know all luck. -/
def playFree (P : Findist W Ω) (Q : Findist W Ω') (α : Ω → W) (β : Ω' → W) (m n : Ω → Ω' → W) : W :=
  P.expect fun o => Q.expect fun o' => p.cost (α o) (β o') (m o o') (n o o')

theorem playFree_eq (hβ : Q.expect β = 0) (hb : Q.expect (fun o => β o ^ 2) = b2) (ha : P.expect (fun o => α o ^ 2) = a2)
    (m n : Ω → Ω' → W) : p.playFree P Q α β m n = p.free a2 b2 + P.expect fun o => Q.expect fun o' =>
      ((1 + p.kB * p.fB) / (2 * p.fB) * (n o o' - -p.fB * (p.h * (α o + m o o') + p.kB * β o') / (1 + p.kB * p.fB)) ^ 2 +
        p.D / (2 * p.fA * (1 + p.kB * p.fB)) *
          (m o o' - -p.fA * ((p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) * α o + p.h * β o') / p.D) ^ 2) := by
  have inner : ∀ o, (Q.expect fun o' => p.cost (α o) (β o') (m o o') (n o o')) =
      (α o ^ 2 * ((p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D)) +
        (p.kB * (1 + p.kA * p.fA) - p.h ^ 2 * p.fA) / (2 * p.D) * b2) + Q.expect fun o' =>
      ((1 + p.kB * p.fB) / (2 * p.fB) * (n o o' - -p.fB * (p.h * (α o + m o o') + p.kB * β o') / (1 + p.kB * p.fB)) ^ 2 +
        p.D / (2 * p.fA * (1 + p.kB * p.fB)) *
          (m o o' - -p.fA * ((p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) * α o + p.h * β o') / p.D) ^ 2) := by
    intro o
    have e := fun o' => free_aux (a := α o) (b := β o') (m := m o o') (n := n o o') p.hfA.ne' p.hfB.ne' p.hB.ne' p.hD.ne' rfl rfl
      (h := p.h) (k := p.kA) (l := p.kB) rfl
    have e : (fun o' => p.cost (α o) (β o') (m o o') (n o o')) = _ := funext e
    rw [e, expect_add', expect_const_add, expect_add', mean_mul, mean_mul, hb, show Q.expect (fun o' => β o') = 0 from hβ,
      mul_zero, zero_add]
    rfl
  unfold playFree
  simp only [inner]
  rw [expect_add', expect_add_const]
  have u : (P.expect fun o => α o ^ 2 * ((p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D))) =
      (p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) / (2 * p.D) * a2 := by
    rw [← ha, ← mean_mul]
    exact congrArg _ (funext fun o => mul_comm _ _)
  rw [u]
  unfold free
  ring

/-- Changing over at will, all luck known: nothing costs less than `free`. -/
theorem free_le (hβ : Q.expect β = 0) (hb : Q.expect (fun o => β o ^ 2) = b2) (ha : P.expect (fun o => α o ^ 2) = a2)
    (m n : Ω → Ω' → W) : p.free a2 b2 ≤ p.playFree P Q α β m n := by
  rw [p.playFree_eq hβ hb ha]
  have h1 : 0 ≤ p.D / (2 * p.fA * (1 + p.kB * p.fB)) :=
    div_nonneg p.hD.le (mul_nonneg (mul_nonneg zero_le_two p.hfA.le) p.hB.le)
  have h2 : 0 ≤ (1 + p.kB * p.fB) / (2 * p.fB) := div_nonneg p.hB.le (mul_nonneg zero_le_two p.hfB.le)
  exact le_add_of_nonneg_right (expect_nonneg' fun o => expect_nonneg' fun o' =>
    add_nonneg (mul_nonneg h2 (sq_nonneg _)) (mul_nonneg h1 (sq_nonneg _)))

theorem free_attained (hβ : Q.expect β = 0) (hb : Q.expect (fun o => β o ^ 2) = b2)
    (ha : P.expect (fun o => α o ^ 2) = a2) : ∃ m n, p.playFree P Q α β m n = p.free a2 b2 := by
  refine ⟨fun o o' => -p.fA * ((p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) * α o + p.h * β o') / p.D,
    fun o o' => -p.fB * (p.h * (α o + -p.fA * ((p.kA * (1 + p.kB * p.fB) - p.h ^ 2 * p.fB) * α o + p.h * β o') / p.D) +
      p.kB * β o') / (1 + p.kB * p.fB), ?_⟩
  rw [p.playFree_eq hβ hb ha]
  simp [Findist.expect_const]

theorem sq_mean_le (X : Ω → W) : P.expect X ^ 2 ≤ P.expect fun o => X o ^ 2 := by
  have h := expect_nonneg' (P := P) fun o => sq_nonneg (X o - P.expect X)
  have e : (fun o => (X o - P.expect X) ^ 2) = fun o => X o ^ 2 + (-(2 * P.expect X) * X o + P.expect X ^ 2) := by
    funext o
    ring
  rw [e, expect_add', expect_add_const, mean_mul] at h
  nlinarith

/-- Neither sees how the other goes: nothing costs less than `alone`. -/
theorem alone_le (hα : P.expect α = 0) (hβ : Q.expect β = 0) (hb : Q.expect (fun o => β o ^ 2) = b2)
    (ha : P.expect (fun o => α o ^ 2) = a2) (m : Ω → W) (n : Ω' → W) :
    p.alone a2 b2 ≤ p.play P Q α β m fun _ => n := by
  -- each by itself, and what their means do to each other
  have one : ∀ {Ω : Type} [FinEnum Ω] [Nonempty Ω] {P : Findist W Ω} {α m : Ω → W} {a2 f k : W}, 0 < f → 0 < 1 + k * f →
      P.expect α = 0 → P.expect (fun o => α o ^ 2) = a2 →
      a2 * k / (2 * (1 + k * f)) + (1 + k * f) / (2 * f) * P.expect m ^ 2 ≤
        P.expect fun o => m o ^ 2 / (2 * f) + k * (α o + m o) ^ 2 / 2 := by
    intro Ω _ _ P α m a2 f k hf hq hα ha
    have e : (fun o => m o ^ 2 / (2 * f) + k * (α o + m o) ^ 2 / 2) = fun o =>
        k / (2 * (1 + k * f)) * α o ^ 2 + (1 + k * f) / (2 * f) * (m o + f * k / (1 + k * f) * α o) ^ 2 :=
      funext fun o => alone_aux hf.ne' hq.ne' rfl
    rw [e, expect_add', mean_mul, mean_mul, ha]
    have j := sq_mean_le (P := P) fun o => m o + f * k / (1 + k * f) * α o
    rw [expect_add', mean_mul, show P.expect (fun o => α o) = 0 from hα, mul_zero, add_zero] at j
    have := mul_le_mul_of_nonneg_left j (div_nonneg hq.le (mul_nonneg zero_le_two hf.le))
    have e2 : a2 * k / (2 * (1 + k * f)) = k / (2 * (1 + k * f)) * a2 := by ring
    rw [e2]
    exact add_le_add le_rfl this
  have split : p.play P Q α β m (fun _ => n) =
      (P.expect fun o => m o ^ 2 / (2 * p.fA) + p.kA * (α o + m o) ^ 2 / 2) +
        ((Q.expect fun o' => n o' ^ 2 / (2 * p.fB) + p.kB * (β o' + n o') ^ 2 / 2) + p.h * (P.expect m * Q.expect n)) := by
    have inner : ∀ o, (Q.expect fun o' => p.cost (α o) (β o') (m o) (n o')) =
        (m o ^ 2 / (2 * p.fA) + p.kA * (α o + m o) ^ 2 / 2) +
          ((Q.expect fun o' => n o' ^ 2 / (2 * p.fB) + p.kB * (β o' + n o') ^ 2 / 2) + p.h * Q.expect n * (α o + m o)) := by
      intro o
      have e : (fun o' => p.cost (α o) (β o') (m o) (n o')) = fun o' =>
          (m o ^ 2 / (2 * p.fA) + p.kA * (α o + m o) ^ 2 / 2) +
            ((n o' ^ 2 / (2 * p.fB) + p.kB * (β o' + n o') ^ 2 / 2) + p.h * (α o + m o) * (β o' + n o')) := by
        funext o'
        unfold cost
        ring
      have z : (Q.expect fun o' => β o' + n o') = Q.expect n := by
        rw [expect_add', show Q.expect (fun o' => β o') = 0 from hβ, zero_add]
      rw [e, expect_const_add, expect_add' (X := fun o' => n o' ^ 2 / (2 * p.fB) + p.kB * (β o' + n o') ^ 2 / 2), mean_mul, z]
      ring
    have z : (P.expect fun o => α o + m o) = P.expect m := by
      rw [expect_add', show P.expect (fun o => α o) = 0 from hα, zero_add]
    unfold play
    simp only [inner]
    rw [expect_add' (X := fun o => m o ^ 2 / (2 * p.fA) + p.kA * (α o + m o) ^ 2 / 2), expect_const_add, mean_mul, z]
    ring
  rw [split]
  have hA := one (P := P) (m := m) p.hfA p.hA hα ha
  have hB := one (P := Q) (m := n) p.hfB p.hB hβ hb
  have form := form_aux (M := P.expect m) (N := Q.expect n) (h := p.h) (q := 1 + p.kB * p.fB) p.hfA.ne' p.hfB.ne' p.hA.ne' (rfl : p.D = _)
  have h1 : 0 ≤ (1 + p.kA * p.fA) / (2 * p.fA) * (P.expect m + p.h * p.fA / (1 + p.kA * p.fA) * Q.expect n) ^ 2 :=
    mul_nonneg (div_nonneg p.hA.le (mul_nonneg zero_le_two p.hfA.le)) (sq_nonneg _)
  have h2 : 0 ≤ p.D / (2 * p.fB * (1 + p.kA * p.fA)) * Q.expect n ^ 2 :=
    mul_nonneg (div_nonneg p.hD.le (mul_nonneg (mul_nonneg zero_le_two p.hfB.le) p.hA.le)) (sq_nonneg _)
  unfold alone
  linarith

theorem alone_attained (hβ : Q.expect β = 0) (hb : Q.expect (fun o => β o ^ 2) = b2)
    (ha : P.expect (fun o => α o ^ 2) = a2) :
    ∃ (m : Ω → W) (n : Ω' → W), p.play P Q α β m (fun _ => n) = p.alone a2 b2 := by
  refine ⟨fun o => -(p.fA * p.kA / (1 + p.kA * p.fA)) * α o, fun o' => -(p.fB * p.kB / (1 + p.kB * p.fB)) * β o', ?_⟩
  have h1 := p.hA.ne'
  have h2 := p.hB.ne'
  have h3 := p.hfA.ne'
  have h4 := p.hfB.ne'
  have inner : ∀ o, (Q.expect fun o' => p.cost (α o) (β o') (-(p.fA * p.kA / (1 + p.kA * p.fA)) * α o)
      (-(p.fB * p.kB / (1 + p.kB * p.fB)) * β o')) =
      p.kA / (2 * (1 + p.kA * p.fA)) * α o ^ 2 + p.kB / (2 * (1 + p.kB * p.fB)) * b2 := by
    intro o
    have e : (fun o' => p.cost (α o) (β o') (-(p.fA * p.kA / (1 + p.kA * p.fA)) * α o)
        (-(p.fB * p.kB / (1 + p.kB * p.fB)) * β o')) = fun o' => p.kA / (2 * (1 + p.kA * p.fA)) * α o ^ 2 +
          (p.kB / (2 * (1 + p.kB * p.fB)) * β o' ^ 2 +
            p.h * α o / ((1 + p.kA * p.fA) * (1 + p.kB * p.fB)) * β o') := by
      funext o'
      have a1 := alone_aux (a := α o) (m := -(p.fA * p.kA / (1 + p.kA * p.fA)) * α o) h3 h1 rfl
      have a2 := alone_aux (a := β o') (m := -(p.fB * p.kB / (1 + p.kB * p.fB)) * β o') h4 h2 rfl
      have z1 : -(p.fA * p.kA / (1 + p.kA * p.fA)) * α o + p.fA * p.kA / (1 + p.kA * p.fA) * α o = 0 := by ring
      have z2 : -(p.fB * p.kB / (1 + p.kB * p.fB)) * β o' + p.fB * p.kB / (1 + p.kB * p.fB) * β o' = 0 := by ring
      rw [z1] at a1
      rw [z2] at a2
      have x1 : α o + -(p.fA * p.kA / (1 + p.kA * p.fA)) * α o = α o / (1 + p.kA * p.fA) := by
        rw [eq_div_iff h1]
        have : p.fA * p.kA / (1 + p.kA * p.fA) * (1 + p.kA * p.fA) = p.fA * p.kA := div_mul_cancel₀ _ h1
        linear_combination (-α o) * this
      have x2 : β o' + -(p.fB * p.kB / (1 + p.kB * p.fB)) * β o' = β o' / (1 + p.kB * p.fB) := by
        rw [eq_div_iff h2]
        have : p.fB * p.kB / (1 + p.kB * p.fB) * (1 + p.kB * p.fB) = p.fB * p.kB := div_mul_cancel₀ _ h2
        linear_combination (-β o') * this
      have x3 : p.h * α o / ((1 + p.kA * p.fA) * (1 + p.kB * p.fB)) * β o' =
          p.h * (α o / (1 + p.kA * p.fA)) * (β o' / (1 + p.kB * p.fB)) := over_aux _ _ _ _ _
      rw [x3, ← x1, ← x2]
      unfold cost
      linear_combination a1 + a2
    rw [e, expect_const_add, expect_add', mean_mul, mean_mul, hb, show Q.expect (fun o' => β o') = 0 from hβ, mul_zero, add_zero]
  unfold play
  simp only [inner]
  rw [expect_add_const, mean_mul, ha]
  unfold alone
  ring

/-- What the order is worth. -/
theorem stakes (a2 b2 : W) : p.swap.first b2 a2 - p.first a2 b2 =
    p.h ^ 2 * p.fA * p.fB / (2 * p.D) * (a2 / (p.fA * (1 + p.kA * p.fA)) - b2 / (p.fB * (1 + p.kB * p.fB))) := by
  have e' : p.swap.D = p.D := by simp only [D, swap]; ring
  unfold first
  rw [e']
  exact stakes_aux p.hfA.ne' p.hfB.ne' p.hA.ne' p.hB.ne' p.hD.ne' rfl rfl rfl

/-- **Proposition 19**: `A` goes first just if its luck, over its flexibility times one more than that curves, is the larger.
With the curvatures as they are, the tie `h` says how much it matters, not which. -/
theorem goes_first (h0 : p.h ≠ 0) (a2 b2 : W) : p.first a2 b2 ≤ p.swap.first b2 a2 ↔
    b2 / (p.fB * (1 + p.kB * p.fB)) ≤ a2 / (p.fA * (1 + p.kA * p.fA)) := by
  have e := p.stakes a2 b2
  have pos : 0 < p.h ^ 2 * p.fA * p.fB / (2 * p.D) :=
    div_pos (mul_pos (mul_pos (sq_pos_of_ne_zero h0) p.hfA) p.hfB) (mul_pos zero_lt_two p.hD)
  constructor
  · intro h
    have : 0 ≤ p.h ^ 2 * p.fA * p.fB / (2 * p.D) *
        (a2 / (p.fA * (1 + p.kA * p.fA)) - b2 / (p.fB * (1 + p.kB * p.fB))) := by rw [← e]; linarith
    have := nonneg_of_mul_nonneg_right this pos
    linarith
  · intro h
    have : 0 ≤ p.h ^ 2 * p.fA * p.fB / (2 * p.D) *
        (a2 / (p.fA * (1 + p.kA * p.fA)) - b2 / (p.fB * (1 + p.kB * p.fB))) := mul_nonneg pos.le (by linarith)
    rw [← e] at this
    linarith

/-- What no way back loses in one order is what the luck of the second would be worth to the first in the other. -/
theorem two_orders (a2 b2 : W) : p.first a2 b2 - p.free a2 b2 = p.alone a2 b2 - p.swap.first b2 a2 := by
  have e' : p.swap.D = p.D := by simp only [D, swap]; ring
  unfold first free alone
  rw [e']
  simp only [swap]
  ring

end Pair

end CPTheory
