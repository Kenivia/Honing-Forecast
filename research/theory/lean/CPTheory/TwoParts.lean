import CPTheory.Shortcuts
import Mathlib.Analysis.SpecialFunctions.ExpDeriv
import Mathlib.Analysis.SpecialFunctions.Log.Basic
import Mathlib.Analysis.Convex.SpecificFunctions.Basic

/-!
# CP with two parts

Section 5 of `../../problem.tex`: a support's CP is an attack part, a share `s` of it at the start, plus a
health part. In logs, `h` is what the systems touching both parts add to attack, `p` the factor they put on
health, and `g` what every system touching attack alone adds, all of them together.

* `logCP_split`: the exact gain is that of the first systems, plus `mix` at the share they leave.
* `le_mix`, `mix_le`: `mix s g` is between `s g` and `s g + s (1 - s) g² / 2`.
* `abs_logCP_sub_sum_le`: how far adding the systems up is from the truth.
* `V_close_twoParts`: the same for the value of any decision process.
-/

namespace CPTheory

open Real

/-- Log CP over the start. -/
noncomputable def logCP (s h p g : ℝ) : ℝ := log (s * exp (h + g) + (1 - s) * p)

/-- What scoring the systems apart and adding up gives: the attack-only ones count `s` times. -/
noncomputable def logCPSum (s h p g : ℝ) : ℝ := logCP s h p 0 + s * g

/-- The attack part's share once the systems touching both parts are done. -/
noncomputable def shareAfter (s h p : ℝ) : ℝ := s * exp h / (s * exp h + (1 - s) * p)

/-- Log CP gained by `g` on attack alone, from a share `s`. -/
noncomputable def mix (s g : ℝ) : ℝ := log (s * exp g + (1 - s))

section

variable {s h p g : ℝ}

theorem total_pos (hs : 0 < s) (hs1 : s ≤ 1) (hp : 0 < p) : 0 < s * exp h + (1 - s) * p := by
  have := mul_nonneg (sub_nonneg.2 hs1) hp.le
  positivity

theorem shareAfter_le_one (hs : 0 < s) (hs1 : s ≤ 1) (hp : 0 < p) : shareAfter s h p ≤ 1 := by
  rw [shareAfter, div_le_one (total_pos hs hs1 hp)]
  linarith [mul_nonneg (sub_nonneg.2 hs1) hp.le]

/-- The share doesn't fall if attack grows at least as much as health. -/
theorem le_shareAfter (hs : 0 < s) (hs1 : s ≤ 1) (hp : 0 < p) (h1 : p ≤ exp h) :
    s ≤ shareAfter s h p := by
  rw [shareAfter, le_div_iff₀ (total_pos hs hs1 hp)]
  nlinarith [mul_nonneg (mul_nonneg hs.le (sub_nonneg.2 hs1)) (sub_nonneg.2 h1)]

/-- **The exact gain, in two steps.** Attack-only systems matter through `g` and the share alone. -/
theorem logCP_split (hs : 0 < s) (hs1 : s ≤ 1) (hp : 0 < p) :
    logCP s h p g = logCP s h p 0 + mix (shareAfter s h p) g := by
  have ht := total_pos (h := h) hs hs1 hp
  have hm : shareAfter s h p * exp g + (1 - shareAfter s h p) =
      (s * exp (h + g) + (1 - s) * p) / (s * exp h + (1 - s) * p) := by
    rw [shareAfter, exp_add]
    field_simp
    ring
  rw [mix, hm, log_div (total_pos hs hs1 hp).ne' ht.ne', logCP, logCP, add_zero]
  ring

/-- Attack alone gains at least its share. -/
theorem le_mix (hs : 0 ≤ s) (hs1 : s ≤ 1) (g : ℝ) : s * g ≤ mix s g := by
  have h := convexOn_exp.2 (Set.mem_univ g) (Set.mem_univ 0) hs (sub_nonneg.2 hs1) (by ring)
  simp only [smul_eq_mul, mul_zero, add_zero, exp_zero, mul_one] at h
  exact (le_log_iff_exp_le ((exp_pos _).trans_le h)).2 h

/-- `tanh (g / 2) ≤ g / 2`, without the fraction. -/
theorem exp_sub_one_le (hg : 0 ≤ g) : exp g - 1 ≤ g * (exp g + 1) / 2 := by
  let k : ℝ → ℝ := fun x => x * (exp x + 1) / 2 - (exp x - 1)
  have hd : ∀ x, HasDerivAt k ((1 * (exp x + 1) + x * exp x) / 2 - exp x) x := fun x =>
    (((hasDerivAt_id x).mul ((hasDerivAt_exp x).add_const 1)).div_const 2).sub
      ((hasDerivAt_exp x).sub_const 1)
  have hk : MonotoneOn k (Set.Ici 0) := by
    refine monotoneOn_of_deriv_nonneg (convex_Ici 0) (fun x _ => (hd x).continuousAt.continuousWithinAt)
      (fun x _ => (hd x).differentiableAt.differentiableWithinAt) fun x _ => ?_
    rw [(hd x).deriv]
    have h1 := add_one_le_exp (-x)
    have h2 : exp (-x) * exp x = 1 := by rw [← exp_add]; simp
    nlinarith [exp_pos x, mul_le_mul_of_nonneg_right h1 (exp_pos x).le]
  have := hk Set.self_mem_Ici hg hg
  simp only [k, exp_zero] at this
  linarith

/-- **And at most a little more**, when attack is at least half of CP. -/
theorem mix_le (hs : 1 / 2 ≤ s) (hs1 : s ≤ 1) (hg : 0 ≤ g) :
    mix s g ≤ s * g + s * (1 - s) * g ^ 2 / 2 := by
  have pos : ∀ x, 0 < s * exp x + (1 - s) := fun x => by
    have := exp_pos x
    nlinarith
  let k : ℝ → ℝ := fun x => s * x + s * (1 - s) * x ^ 2 / 2 - log (s * exp x + (1 - s))
  have hd : ∀ x, HasDerivAt k
      (s * 1 + s * (1 - s) * (2 * x) / 2 - s * exp x / (s * exp x + (1 - s))) x := fun x => by
    have h2 : HasDerivAt (fun x : ℝ => x ^ 2) (2 * x) x := by simpa using hasDerivAt_pow 2 x
    exact (((hasDerivAt_id x).const_mul s).add ((h2.const_mul (s * (1 - s))).div_const 2)).sub
      ((((hasDerivAt_exp x).const_mul s).add_const (1 - s)).log (pos x).ne')
  have hk : MonotoneOn k (Set.Ici 0) := by
    refine monotoneOn_of_deriv_nonneg (convex_Ici 0) (fun x _ => (hd x).continuousAt.continuousWithinAt)
      (fun x _ => (hd x).differentiableAt.differentiableWithinAt) fun x hx => ?_
    rw [interior_Ici] at hx
    have hx : 0 < x := hx
    rw [(hd x).deriv, sub_nonneg, div_le_iff₀ (pos x)]
    have h1 := exp_sub_one_le hx.le
    have h2 : 1 ≤ exp x := one_le_exp hx.le
    -- e^x - 1 ≤ x (s e^x + 1 - s), the more so the larger s
    have h3 : exp x - 1 ≤ x * (s * exp x + (1 - s)) := by
      nlinarith [mul_nonneg (mul_nonneg hx.le (sub_nonneg.2 hs)) (sub_nonneg.2 h2)]
    have h4 := mul_le_mul_of_nonneg_left h3 (mul_nonneg (by linarith : 0 ≤ s) (sub_nonneg.2 hs1))
    nlinarith
  have := hk Set.self_mem_Ici hg hg
  simp only [k, exp_zero] at this
  have h0 : s * 1 + (1 - s) = 1 := by ring
  rw [h0, log_one] at this
  simp only [mix]
  linarith

/-- What adding up leaves out, exactly: what `mix` adds to its share, and the share having moved. -/
theorem logCP_sub_sum (hs : 0 < s) (hs1 : s ≤ 1) (hp : 0 < p) :
    logCP s h p g - logCPSum s h p g =
      (mix (shareAfter s h p) g - shareAfter s h p * g) + (shareAfter s h p - s) * g := by
  rw [logCP_split hs hs1 hp, logCPSum]
  ring

/-- **The error of adding up.** `a` is a floor on the share, at least one half; `d` the most it moves; `G`
the most that attack-only systems add. -/
theorem abs_logCP_sub_sum_le {a d G : ℝ} (hs : 0 < s) (hs1 : s ≤ 1) (hp : 0 < p) (ha : 1 / 2 ≤ a)
    (h1 : a ≤ shareAfter s h p) (h2 : |shareAfter s h p - s| ≤ d) (hg : 0 ≤ g) (hG : g ≤ G) :
    |logCP s h p g - logCPSum s h p g| ≤ a * (1 - a) * G ^ 2 / 2 + d * G := by
  have hq := shareAfter_le_one (h := h) hs hs1 hp
  set q := shareAfter s h p with hqdef
  have e1 := le_mix (by linarith : 0 ≤ q) hq g
  have e2 := mix_le (ha.trans h1) hq hg
  have e3 : q * (1 - q) ≤ a * (1 - a) := by nlinarith
  have e4 : q * (1 - q) * g ^ 2 ≤ a * (1 - a) * G ^ 2 :=
    mul_le_mul e3 (pow_le_pow_left₀ hg hG 2) (sq_nonneg g) (by nlinarith)
  have e5 : |(q - s) * g| ≤ d * G := by
    rw [abs_mul, abs_of_nonneg hg]
    exact mul_le_mul h2 hG hg ((abs_nonneg _).trans h2)
  rw [logCP_sub_sum hs hs1 hp, ← hqdef]
  refine (abs_add_le _ _).trans (add_le_add ?_ e5)
  rw [abs_of_nonneg (by linarith)]
  linarith

end

/-- **Adding up, for whole plays:** in %CP, the best achievable value is off by no more than the score of
any one end, however many steps there are. `Process.loss_of_close` turns it into what a policy loses. -/
theorem V_close_twoParts {S A : Type} (P : Process ℝ S A) {s a d G : ℝ} (h p g : S → ℝ) (hs : 0 < s)
    (hs1 : s ≤ 1) (ha : 1 / 2 ≤ a) (hp : ∀ x, 0 < p x) (h1 : ∀ x, a ≤ shareAfter s (h x) (p x))
    (h2 : ∀ x, |shareAfter s (h x) (p x) - s| ≤ d) (hg : ∀ x, 0 ≤ g x) (hG : ∀ x, g x ≤ G) (n : ℕ)
    (x : S) :
    |P.V (fun x => 100 * logCP s (h x) (p x) (g x)) n x -
      P.V (fun x => 100 * logCPSum s (h x) (p x) (g x)) n x| ≤
        100 * (a * (1 - a) * G ^ 2 / 2 + d * G) := by
  refine Process.V_close (fun x => ?_) n x
  rw [← mul_sub, abs_mul, abs_of_nonneg (by norm_num : (0 : ℝ) ≤ 100)]
  exact mul_le_mul_of_nonneg_left
    (abs_logCP_sub_sum_le hs hs1 (hp x) ha (h1 x) (h2 x) (hg x) (hG x)) (by norm_num)

end CPTheory
