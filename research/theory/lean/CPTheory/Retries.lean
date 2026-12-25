import CPTheory.Measuring
import CPTheory.Places
import CPTheory.UnsureFirst

/-!
# Actions that can be tried again without end

Sections 8.2 and 8.3 of `../../problem.tex`. A gem that is no use leaves the grid as it was, so buying can go on for ever, and no
number of steps is enough. A value `Φ` is still right if no action betters it and some action keeps it up:

* `Process.V_ge_of_kept`: where not everything is done, some action keeps `Φ` on average and brings the end nearer with a
  chance of at least `p`. Then `n` steps are worth `Φ` less something that halves at a steady pace.
* `IsLimit`: a number is what steps without end are worth: never passed, and come as near as wanted.
* `retry_iff`: an action that changes nothing with some chance is as good as the same one done until it does something,
  at its cost over the chance of that. So a search counts as one step.
* `alike_places` (Proposition 9): if any thing goes in any of `m` places, the bound by prices is what buying without end
  is worth, and it is reached by keeping only what beats the price of a place, whatever is in the places now.
* `unsure_first_limit` (Proposition 10): Proposition 6 for projects that never have to end, as gems and infusion.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {S A : Type}

/-- `v` is what steps without end are worth from `s`. -/
structure IsLimit (P : Process W S A) (w : S → W) (s : S) (v : W) : Prop where
  le : ∀ n, P.V w n s ≤ v
  near : ∀ ε > 0, ∃ N, ∀ n, N ≤ n → v - ε ≤ P.V w n s

namespace Process

variable {P : Process W S A} {w Φ : S → W} {I : S → Prop}

/-- `miss s`: how much is not done yet. Stopping with something missing loses at most `x` for each. If an action keeps
`Φ` on average, never makes more missing, and leaves less with a chance of at least `p`, then what is lost by having
only `n` steps goes to 0. Only states with `I` count, if those actions never leave them. -/
theorem V_ge_of_kept {miss : S → ℕ} {x p : W} (hx : 0 ≤ x) (hp0 : 0 < p) (hp1 : p ≤ 1)
    (h0 : ∀ s, I s → Φ s - miss s * x ≤ w s)
    (h : ∀ s, I s → 0 < miss s → ∃ a ∈ P.acts s, Φ s ≤ P.step Φ s a ∧
      (∀ o, 0 < (P.law s a).p o → I (P.move s a o) ∧ miss (P.move s a o) ≤ miss s) ∧
      p ≤ (P.law s a).expect fun o => if miss (P.move s a o) < miss s then 1 else 0) :
    ∀ (n : ℕ) (s : S), I s → Φ s - x * 2 ^ miss s * (1 - p / 2) ^ n ≤ P.V w n s
  | 0, s, hI => by
    have h1 : (miss s : W) ≤ 2 ^ miss s := by exact_mod_cast (Nat.lt_two_pow_self (n := miss s)).le
    have h2 := mul_le_mul_of_nonneg_right h1 hx
    simp only [pow_zero, mul_one, V]
    linarith [h0 s hI, mul_comm x ((2 : W) ^ miss s)]
  | n + 1, s, hI => by
    have hr : 0 ≤ 1 - p / 2 := by linarith
    have hb : 0 ≤ x * 2 ^ miss s * (1 - p / 2) ^ n := by positivity
    rcases Nat.eq_zero_or_pos (miss s) with hm | hm
    · have h1 := h0 s hI
      have h2 : 0 ≤ x * 2 ^ miss s * (1 - p / 2) ^ (n + 1) := by positivity
      rw [hm] at h1
      simp only [Nat.cast_zero, zero_mul, sub_zero] at h1
      exact (by linarith : _ ≤ w s).trans (P.stop_le_V _ s)
    · obtain ⟨a, ha, hk, hle, hlt⟩ := h s hI hm
      refine le_trans ?_ (step_le_best ha)
      set b := x * 2 ^ miss s * (1 - p / 2) ^ n with hbdef
      -- after a result that brings the end nearer half as much is lost
      have h1 : (P.law s a).expect (fun o => Φ (P.move s a o) +
          (b / 2 * (if miss (P.move s a o) < miss s then 1 else 0) + -b)) ≤ P.step (P.V w n) s a := by
        refine expect_mono_supp _ fun o ho => ?_
        refine le_trans ?_ (V_ge_of_kept hx hp0 hp1 h0 h n (P.move s a o) (hle o ho).1)
        have hc : 0 ≤ x * (1 - p / 2) ^ n := by positivity
        split_ifs with hd
        · have : (2 : W) ^ miss (P.move s a o) * 2 ≤ 2 ^ miss s := by
            rw [← pow_succ]
            exact pow_le_pow_right₀ (by norm_num) hd
          have := mul_le_mul_of_nonneg_left this hc
          rw [hbdef]
          linarith [mul_right_comm x ((2 : W) ^ miss s) ((1 - p / 2) ^ n),
            mul_right_comm x ((2 : W) ^ miss (P.move s a o)) ((1 - p / 2) ^ n)]
        · have : (2 : W) ^ miss (P.move s a o) ≤ 2 ^ miss s := pow_le_pow_right₀ (by norm_num) (hle o ho).2
          have := mul_le_mul_of_nonneg_left this hc
          rw [hbdef]
          linarith [mul_right_comm x ((2 : W) ^ miss s) ((1 - p / 2) ^ n),
            mul_right_comm x ((2 : W) ^ miss (P.move s a o)) ((1 - p / 2) ^ n)]
      rw [expect_add', expect_add_const, expect_mul] at h1
      have h2 := mul_le_mul_of_nonneg_left hlt (by linarith : 0 ≤ b / 2)
      have h3 : x * 2 ^ miss s * (1 - p / 2) ^ (n + 1) = b - b / 2 * p := by rw [hbdef]; ring
      rw [h3]
      simp only [step] at hk
      linarith

/-- A value that no action betters, and that some action keeps up while anything is missing, is that of steps without
end. -/
theorem isLimit_of_kept {miss : S → ℕ} {x p : W} (hx : 0 ≤ x) (hp0 : 0 < p) (hp1 : p ≤ 1)
    (h1 : ∀ s, w s ≤ Φ s) (h2 : ∀ s, ∀ a ∈ P.acts s, P.step Φ s a ≤ Φ s)
    (h0 : ∀ s, I s → Φ s - miss s * x ≤ w s)
    (h : ∀ s, I s → 0 < miss s → ∃ a ∈ P.acts s, Φ s ≤ P.step Φ s a ∧
      (∀ o, 0 < (P.law s a).p o → I (P.move s a o) ∧ miss (P.move s a o) ≤ miss s) ∧
      p ≤ (P.law s a).expect fun o => if miss (P.move s a o) < miss s then 1 else 0) {s : S} (hs : I s) :
    IsLimit P w s (Φ s) where
  le n := V_le_of_super h1 h2 n s
  near ε hε := by
    have hc : 0 < x * 2 ^ miss s + 1 := by positivity
    obtain ⟨N, hN⟩ := exists_pow_lt_of_lt_one (div_pos hε hc) (by linarith : 1 - p / 2 < 1)
    refine ⟨N, fun n hn => le_trans ?_ (V_ge_of_kept hx hp0 hp1 h0 h n s hs)⟩
    have hr : 0 ≤ 1 - p / 2 := by linarith
    have h3 : (1 - p / 2) ^ n ≤ (1 - p / 2) ^ N := pow_le_pow_of_le_one hr (by linarith) hn
    have h4 : (x * 2 ^ miss s + 1) * (1 - p / 2) ^ n < ε := by
      have := h3.trans_lt hN
      rwa [lt_div_iff₀ hc, mul_comm] at this
    have h5 : 0 ≤ (1 - p / 2) ^ n := pow_nonneg hr n
    linarith

end Process

/-- An action that costs `c` and leaves all as it was, worth `v`, unless something comes of it (chance `p`, worth `m` on
average then): it betters `v` just if doing it until something comes, at `c / p`, does. -/
theorem retry_iff {v c p m : W} (hp : 0 < p) : (1 - p) * v + p * m - c ≤ v ↔ m - c / p ≤ v := by
  constructor <;> intro h
  · have := (le_div_iff₀' hp).2 (by linarith : p * (m - v) ≤ c)
    linarith
  · have := (le_div_iff₀' hp).1 (by linarith : m - v ≤ c / p)
    linarith

/-! ### Places that are all alike -/

section Alike

variable {X A K : Type} [DecidableEq X] {D : Finds W X A K} {v : X → W} {l r p : W} {m : ℕ} {F : Multiset X → W}

/-- **Proposition 9**: `m` places, each thing worth `v` in any of them. `r` is the price of a place: what a thing is worth
over it, `max (v - r) 0`, is fair, and some kind for sale is worth just its price so. Then buying without end is worth
`m r` and the prices of what is owned (if no more than `m` things beat `r`): a place that holds less than `r` brings up
the difference, as if it were alone. Reached by buying that kind until `m` things beat `r`. -/
theorem alike_places (hr : 0 ≤ r) (h : D.Fair (fun x => max (v x - r) 0) l)
    (hF : ∀ s, F s ≤ m * r + (s.map fun x => max (v x - r) 0).sum)
    (hF' : ∀ s T, T ≤ s → Multiset.card T ≤ m → (T.map v).sum ≤ F s)
    {k : K} (hk : k ∈ D.kinds) (hkv : l * D.price k = (D.law k).expect fun o => max (v (D.start k o) - r) 0)
    (hp0 : 0 < p) (hp1 : p ≤ 1) (hp : p ≤ (D.law k).expect fun o => if r < v (D.start k o) then 1 else 0)
    {s : Multiset X} (hs : Multiset.card (s.filter (r < v ·)) ≤ m) (d : W) :
    IsLimit D.process (fun s => F s.1 - l * s.2) (s, d)
      (m * r + (s.map fun x => max (v x - r) 0).sum - l * d) := by
  set φ : X → W := fun x => max (v x - r) 0 with hφ
  let good : Multiset X → ℕ := fun s => Multiset.card (s.filter (r < v ·))
  have sum_eq : ∀ s : Multiset X, (s.map φ).sum = ((s.filter (r < v ·)).map v).sum - good s * r := by
    intro s
    induction s using Multiset.induction_on with
    | empty => simp [good]
    | cons x s ih =>
      by_cases hx : r < v x
      · have h1 : φ x = v x - r := max_eq_left (by linarith)
        have h2 : (x ::ₘ s).filter (r < v ·) = x ::ₘ s.filter (r < v ·) := Multiset.filter_cons_of_pos s hx
        simp only [good, Multiset.map_cons, Multiset.sum_cons, h1, h2, ih, Multiset.card_cons, Nat.cast_add,
          Nat.cast_one]
        ring
      · have h1 : φ x = 0 := max_eq_right (by linarith [not_lt.1 hx])
        have h2 : (x ::ₘ s).filter (r < v ·) = s.filter (r < v ·) := Multiset.filter_cons_of_neg s hx
        simp only [good, Multiset.map_cons, Multiset.sum_cons, h1, h2, ih, zero_add]
  have good_cons : ∀ x s, good (x ::ₘ s) = good s + if r < v x then 1 else 0 := by
    intro x s
    by_cases hx : r < v x <;> simp [good, hx]
  have key := Process.isLimit_of_kept (P := D.process) (w := fun s => F s.1 - l * s.2)
    (Φ := fun s => m * r + (s.1.map φ).sum - l * s.2) (I := fun s => good s.1 ≤ m)
    (miss := fun s => m - good s.1) hr hp0 hp1 (fun s => sub_le_sub_right (hF s.1) _)
    (fun s a ha => by
      have := Finds.priced_le h hF 0 s
      exact Finds.step_le h s a ha)
    (fun s hI => by
      have h1 := hF' s.1 _ (Multiset.filter_le _ _) hI
      have h2 : ((m - good s.1 : ℕ) : W) = m - good s.1 := Nat.cast_sub hI
      have h3 := sum_eq s.1
      simp only [h2]
      linarith)
    (fun s hI hm => ⟨.inl k, by simpa [Finds.process] using hk, by
        obtain ⟨s, d⟩ := s
        have e : D.process.step (fun s => m * r + (s.1.map φ).sum - l * s.2) (s, d) (.inl k) =
            (D.law k).expect fun o => φ (D.start k o) + (m * r + (s.map φ).sum - l * (d + D.price k)) :=
          congrArg (D.law k).expect (funext fun o => by simp [Finds.process]; ring)
        rw [e, expect_add_const, ← hkv]
        apply le_of_eq
        ring, fun o _ => by
        obtain ⟨s, d⟩ := s
        change good (D.start k o ::ₘ s) ≤ m ∧ m - good (D.start k o ::ₘ s) ≤ m - good s
        change 0 < m - good s at hm
        rw [good_cons]
        split_ifs <;> omega, by
        obtain ⟨s, d⟩ := s
        refine hp.trans (expect_mono_supp _ fun o _ => ?_)
        change (if r < v (D.start k o) then (1 : W) else 0) ≤
          if m - good (D.start k o ::ₘ s) < m - good s then 1 else 0
        change 0 < m - good s at hm
        rw [good_cons]
        split_ifs <;> first | exact le_rfl | exact zero_le_one | (exfalso; omega)⟩)
    (s := (s, d)) hs
  exact key

end Alike

/-! ### Projects without end go first too -/

variable {M K : Type} [Fintype K] [DecidableEq K] {p : K → Project W M} {c : ∀ k, (p k).X → (p k).A → W}
  {S : ∀ k, Stages (p k) (c k)} {T B : Type} {Q : Process W T B} {D : T → W} {g : T → (K → ℕ) → W} {t : W}
  {h : ∀ q, (reaching S (g q) t).Nonempty} {x : ∀ k, (p k).X} {C : (M → W) → W} {U : Set (M → W)}

/-- **Proposition 10**, Proposition 6 without an end: `cost` is the least that `Q` and then the cheapest set cost, however long `Q` is
gone on with. No policy of any length costs less, and doing `Q` first comes as near as wanted. -/
theorem unsure_first_limit (hC : Flat p c C U) {rank : ∀ k, (p k).X → ℕ} (hE : ∀ k, (p k).Ends (rank k))
    (hg : ∀ q, Monotone (g q)) {u : M → W} (hu : u ∈ U) {cost : W}
    {q : T} (hQ : IsLimit Q (fun q => -(D q + rest S (g q) t (h q) x)) q (-cost)) :
    (∀ n, ∀ v ∈ reachCosts (Q.prod (combine p)) (fun s => g s.1 (levels S s.2.1)) (fun s => D s.1 + C s.2.2) t n
      (q, (x, u)), C u + cost ≤ v) ∧
    ∀ ε > 0, ∃ n, ∃ v ∈ reachCosts (Q.prod (combine p)) (fun s => g s.1 (levels S s.2.1))
      (fun s => D s.1 + C s.2.2) t n (q, (x, u)), v ≤ C u + cost + ε := by
  constructor
  · rintro n _ ⟨σ, hl, hr, rfl⟩
    have h1 := firstCost_le (D := D) (h := h) hC σ q x u hu hl hr
    have h2 := hQ.le n
    simp only [firstCost] at h1
    linarith
  · intro ε hε
    obtain ⟨N, hN⟩ := hQ.near ε hε
    obtain ⟨σ, hl, hr, hv⟩ := exists_unsure_first (Q := Q) (D := D) (S := S) (h := h) hC hE hg hu le_rfl N q
    refine ⟨_, _, ⟨σ, hl, hr, rfl⟩, ?_⟩
    rw [hv]
    have := hN N le_rfl
    simp only [firstCost]
    linarith

end CPTheory
