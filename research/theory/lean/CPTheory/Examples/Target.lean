import CPTheory.Stages

/-!
# Two targets: a set of stages is enough, and is not

`Gear`: two pieces of gear, where a failed attempt makes the next one sure. The target is worth the cheapest set
of levels (`Gear.target_four`), and the gain is not a sum. The template for a project in stages.

`Lucky`: a cheap first try that gets dear once it fails, so what is left can rise. There no fixed set is best.
-/

namespace CPTheory.Examples

namespace Gear

def chance (failed : Bool) : ℚ := if failed then 1 else 1 / 2

theorem chance_mem (b : Bool) : 0 ≤ chance b ∧ chance b ≤ 1 := by cases b <;> norm_num [chance]

/-- State: levels done, and whether the last attempt failed. An attempt costs `cost` and succeeds with chance
1/2, for sure after a failure. -/
def piece (top : ℕ) (cost : ℚ) (h : 0 ≤ cost) : Project ℚ Unit where
  X := Fin (top + 1) × Bool
  A := Unit
  acts x := if x.1 = Fin.last top then ∅ else {()}
  Out _ := Fin 2
  law x _ := coin (chance x.2) (chance_mem x.2).1 (chance_mem x.2).2
  move x _ o := if o = 0 then (x.1 + 1, false) else (x.1, true)
  use _ _ _ := cost
  use_nonneg _ _ _ := h

def top : Fin 2 → ℕ := ![2, 1]
def cost : Fin 2 → ℚ := ![1, 3]

/-- Gain by levels done: not a sum. -/
def gain (j : Fin 2 → ℕ) : ℚ := j 0 + 2 * j 1 + j 0 * j 1

def gear : Setup ℚ (Fin 2) Unit where
  project k := piece (top k) (cost k) (by fin_cases k <;> simp [cost])
  stock _ := ⟨0, 0, 1, 1, le_rfl, le_rfl, by norm_num, le_rfl⟩
  gain x := gain fun k => (x k).1

def start : ∀ k, (gear.project k).X := fun _ => (0, false)

#guard [2, 4, 6].map (fun t => gear.process.missing gear.F gear.C t 100 6 (start, 0)) = [3, 6, 15 / 2]

theorem ne_last {top : ℕ} {cost : ℚ} {h : 0 ≤ cost} {x : (piece top cost h).X} {a : (piece top cost h).A}
    (ha : a ∈ (piece top cost h).acts x) : x.1 ≠ Fin.last top := fun e => by
  rw [show (piece top cost h).acts x = ∅ from ite_eq_left e] at ha
  exact Finset.notMem_empty _ ha

/-- What each piece needs: `3 / 2 * cost` for a level on average, `cost` once an attempt has failed. -/
def stages (top : ℕ) (cost : ℚ) (h : 0 ≤ cost) : Stages (piece top cost h) fun _ _ => cost where
  top := top
  level x := x.1.val
  left x := if x.2 then cost else 3 / 2 * cost
  full _ := 3 / 2 * cost
  left_nonneg x := by split_ifs <;> positivity
  full_nonneg _ := by positivity
  level_le x := Nat.le_of_lt_succ x.1.isLt
  next := by
    rintro ⟨i, b⟩ a ha o ho
    have hi : i ≠ Fin.last top := ne_last ha
    have hv : (i + 1).val = i.val + 1 := Fin.val_add_one_of_lt (Fin.lt_last_iff_ne_last.2 hi)
    rcases (Fin.exists_fin_two (p := (o = ·))).1 ⟨o, rfl⟩ with rfl | rfl
    · exact .inr ⟨hv, rfl⟩
    · refine .inl ⟨rfl, ?_⟩
      cases b
      · simp only [piece]
        norm_num
        linarith
      · exact le_rfl
  least := by
    rintro ⟨i, b⟩ a ha
    exact (attempt h i b a ha).le
  go := by
    rintro ⟨i, b⟩ hi
    have ha : () ∈ (piece top cost h).acts (i, b) := by
      have : i ≠ Fin.last top := fun e => by simp [e] at hi
      rw [show (piece top cost h).acts (i, b) = {()} from ite_eq_right this]
      exact Finset.mem_singleton_self _
    exact ⟨(), ha, attempt h i b () ha⟩
where
  attempt {top : ℕ} {cost : ℚ} (h : 0 ≤ cost) (i : Fin (top + 1)) (b : Bool)
      (a : (piece top cost h).A)
      (ha : a ∈ (piece top cost h).acts (i, b)) :
      (if b then cost else 3 / 2 * cost) = cost + ((piece top cost h).law (i, b) a).expect fun o =>
        if ((piece top cost h).move (i, b) a o).1.val = i.val then
          (if ((piece top cost h).move (i, b) a o).2 then cost else 3 / 2 * cost) else 0 := by
    have hi : i ≠ Fin.last top := ne_last ha
    have hv : (i + 1).val = i.val + 1 := Fin.val_add_one_of_lt (Fin.lt_last_iff_ne_last.2 hi)
    refine Eq.trans ?_ (congrArg (cost + ·) (expect_coin (h0 := (chance_mem b).1) (h1 := (chance_mem b).2) _).symm)
    cases b <;> simp [piece, chance, hv]
    ring

theorem ends (top : ℕ) (cost : ℚ) (h : 0 ≤ cost) :
    (piece top cost h).Ends fun x => 2 * (top - x.1.val) + if x.2 then 0 else 1 := by
  rintro ⟨i, b⟩ a ha o ho
  have hi : i ≠ Fin.last top := ne_last ha
  have hl := Fin.lt_last_iff_ne_last.2 hi
  have hv : (i + 1).val = i.val + 1 := Fin.val_add_one_of_lt hl
  have hl : i.val < top := hl
  rcases (Fin.exists_fin_two (p := (o = ·))).1 ⟨o, rfl⟩ with rfl | rfl
  · simp only [piece, ite_true, hv]
    split_ifs <;> simp_all <;> omega
  · cases b
    · simp [piece]
    · simp [piece, coin, chance] at ho

/-- Proposition 5 at work: the least mean cost of a gain of 4, by any policy, is 6, one level of each. -/
theorem target_four : IsTarget gear.process gear.F gear.C 4 8 (start, 0) 6 := by
  refine gear.cheapest_set (c := fun k _ _ => cost k) (fun _ => ⟨rfl, rfl⟩) (fun k x a => ?_)
    (fun k => stages (top k) (cost k) _) (f := gain) (fun i j h => ?_) (fun _ => rfl)
    (fun k => ends (top k) (cost k) _) (by decide) ⟨⟨![1, 1], ?_, ?_, ?_⟩, ?_⟩
  · simp [Setup.bare, gear, piece]
  · have h0 : (i 0 : ℚ) ≤ j 0 := by exact_mod_cast h 0
    have h1 : (i 1 : ℚ) ≤ j 1 := by exact_mod_cast h 1
    simp only [gain]
    gcongr
  · decide
  · norm_num [gain]
  · decide +kernel
  · rintro _ ⟨j, hj, ht, rfl⟩
    have h0 : j 0 ≤ 2 := hj 0
    have h1 : j 1 ≤ 1 := hj 1
    have e : j = ![j 0, j 1] := by funext k; fin_cases k <;> rfl
    rw [e] at ht ⊢
    generalize j 0 = a at *
    generalize j 1 = b at *
    clear e hj
    revert ht
    interval_cases a <;> interval_cases b <;> decide +kernel

end Gear

namespace Lucky

/-- State: tries made, and whether one has succeeded. The first costs 1 and succeeds with chance 1/2, the second
costs 100 and is sure. -/
def gamble : Project ℚ Unit where
  X := Fin 3 × Bool
  A := Unit
  acts x := if x.2 then ∅ else {()}
  Out _ := Fin 2
  law x _ := coin (if x.1 = 0 then 1 / 2 else 1) (by split_ifs <;> norm_num) (by split_ifs <;> norm_num)
  move x _ o := (x.1 + 1, o == 0)
  use x _ _ := if x.1 = 0 then 1 else 100
  use_nonneg _ _ _ := by dsimp only; split_ifs <;> norm_num

/-- Bought for 20. -/
def item : Project ℚ Unit where
  X := Fin 3 × Bool
  A := Unit
  acts x := if x.2 then ∅ else {()}
  Out _ := Fin 2
  law _ _ := coin 1 (by norm_num) (by norm_num)
  move x _ _ := (x.1, true)
  use _ _ _ := 20
  use_nonneg _ _ _ := by norm_num

def either : Setup ℚ Bool Unit where
  project k := bif k then gamble else item
  stock _ := ⟨0, 0, 1, 1, le_rfl, le_rfl, by norm_num, le_rfl⟩
  gain x := match x true, x false with
    | (_, a), (_, b) => if a || b then 1 else 0

def start : ∀ k, (either.project k).X
  | true => ((0, false) : Fin 3 × Bool)
  | false => ((0, false) : Fin 3 × Bool)

-- one try, then the item: 1 + 20 / 2, against 20 for the item alone and 51 for the gamble alone
#guard either.process.missing either.F either.C 1 1000 3 (start, 0) = 11

end Lucky

end CPTheory.Examples
