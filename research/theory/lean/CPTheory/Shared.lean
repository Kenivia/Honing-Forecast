import CPTheory.TwoParts

/-!
# Sources that share a percentage, and a plain sum on top

Section 9.3 of `../../problem.tex`, Proposition 13. Systems that add to one percentage gain less together than each
alone; a part of CP that nothing multiplies makes all others gain more together than each alone.

* `sum_log_le`: added up, sources that share a percentage come out too high, by at most the products of every two.
* `mix_sum_le`: with a plain sum on top, adding up comes out too low, by at most `s (1 - s) g² / 2`.
-/

namespace CPTheory

open Real Finset

variable {I : Type} {x : I → ℝ}

/-- **Too high, and by how much**: `x i` is what source `i` adds, as a share of the whole percentage at the start. -/
theorem sum_log_le (s : Finset I) (hx : ∀ i ∈ s, 0 ≤ x i) :
    log (1 + ∑ i ∈ s, x i) ≤ ∑ i ∈ s, log (1 + x i) ∧
      ∑ i ∈ s, log (1 + x i) ≤ log (1 + ∑ i ∈ s, x i) + ((∑ i ∈ s, x i) ^ 2 - ∑ i ∈ s, x i ^ 2) / 2 := by
  classical
  induction s using Finset.induction_on with
  | empty => simp
  | insert i s hi ih =>
    obtain ⟨h1, h2⟩ := ih fun j hj => hx j (mem_insert_of_mem hj)
    have a : 0 ≤ x i := hx i (mem_insert_self i s)
    have b : 0 ≤ ∑ j ∈ s, x j := sum_nonneg fun j hj => hx j (mem_insert_of_mem hj)
    rw [sum_insert hi, sum_insert hi, sum_insert hi]
    set y := ∑ j ∈ s, x j
    have p : 0 < 1 + (x i + y) := by linarith
    have e : log (1 + x i) + log (1 + y) = log ((1 + x i) * (1 + y)) :=
      (log_mul (by linarith) (by linarith)).symm
    have low : log (1 + (x i + y)) ≤ log ((1 + x i) * (1 + y)) := log_le_log p (by nlinarith)
    have high : log ((1 + x i) * (1 + y)) ≤ log (1 + (x i + y)) + x i * y := by
      rw [← sub_le_iff_le_add', ← log_div (by nlinarith) p.ne']
      refine (log_le_sub_one_of_pos (by positivity)).trans ?_
      rw [sub_le_iff_le_add, div_le_iff₀ p]
      nlinarith [mul_nonneg a b, mul_nonneg (mul_nonneg a b) (add_nonneg a b)]
    constructor <;> nlinarith

/-- **Too low, and by how much**: a share `s` of CP, at least one half, is multiplied by all systems, the rest by none. -/
theorem mix_sum_le {s : ℝ} (hs : 1 / 2 ≤ s) (hs1 : s ≤ 1) (T : Finset I) (hx : ∀ i ∈ T, 0 ≤ x i) :
    mix s (∑ i ∈ T, x i) ≤ ∑ i ∈ T, mix s (x i) + s * (1 - s) * (∑ i ∈ T, x i) ^ 2 / 2 := by
  have h1 := mix_le hs hs1 (sum_nonneg hx)
  have h2 : ∑ i ∈ T, s * x i ≤ ∑ i ∈ T, mix s (x i) :=
    sum_le_sum fun i _ => le_mix (by linarith) hs1 (x i)
  rw [← mul_sum] at h2
  linarith

end CPTheory
