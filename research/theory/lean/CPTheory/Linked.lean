import CPTheory.Foresight
import CPTheory.Independent
import CPTheory.Places

/-!
# Parts solved alone, the rest with its luck known

Section 9.4 of `../../problem.tex`, Proposition 14. Some parts of the game are solved alone, each told what is to pay
after it by where it ends. The other parts are played by one who knows their luck.

* `Solved`: a worth `U` of every state that no action raises above its mean: the least cost of a part solved alone.
* `Play.split`: in every world the luck taken off by `U` is worth at least what `U` moves.
* `linked_le`: so the start's `U` and the mean of the rest's best plays, paid back `U` at their ends, bound the target.
* `linked_groups_le`: with two groups of upgrades, each told a guess of what comes after.
* `Finds.solved`: fair prices of things are such a worth too, so gems count at what they are priced.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {κ D : Type} [Fintype κ] [DecidableEq κ] [FinEnum D] [Nonempty D] {ν : Findist W D}
variable {S T R A B E : Type}

/-- No action is worth less, on average, than what it starts from. -/
def Solved (P : Process W S A) (U : S → W) : Prop := ∀ s, ∀ a ∈ P.acts s, U s ≤ P.step U s a

variable {P : Process W S A} {w : World P κ ν} {U K : S → W}

theorem Solved.add {V : S → W} (h : Solved P U) (h' : Solved P V) : Solved P fun s => U s + V s := by
  intro s a ha
  have e : P.step (fun s => U s + V s) s a = P.step U s a + P.step V s a := expect_add' _ _ _
  rw [e]
  exact add_le_add (h s a ha) (h' s a ha)

/-- The luck of a play, taken off by `U + K`, is at least what `U` loses on the way and the luck by `K` alone. -/
theorem Play.split (h : Solved P U) {ω : κ → D} {s e : S} {l : W} (hp : Play w (fun s => U s + K s) ω s e l) :
    ∃ k, Play w K ω s e k ∧ U s - U e + k ≤ l := by
  induction hp with
  | stop s => exact ⟨0, .stop s, by simp⟩
  | @act s e a l ha _ ih =>
    obtain ⟨k, hk, hl⟩ := ih
    refine ⟨_, .act ha hk, ?_⟩
    have e : P.step (fun s => U s + K s) s a = P.step U s a + P.step K s a := expect_add' _ _ _
    have := h s a ha
    rw [e]
    linarith

/-- **Proposition 14**: `Y ω` at most what any play in world `ω` that reaches the target costs beyond `U` at its end, its
luck taken off by `K`. Then every policy that surely reaches the target costs at least `U` at the start and `Y`. -/
theorem linked_le (h : Solved P U) {F C : S → W} {t v : W} {n : ℕ} {s : S} {Y : (κ → D) → W}
    (hY : ∀ ω e k, Play w K ω s e k → t ≤ F e → Y ω ≤ C e - U e + k) (hv : v ∈ reachCosts P F C t n s) :
    U s + mean ν Y ≤ v := by
  rw [← mean_const_add]
  refine foresight_le (w := w) (J := fun s => U s + K s) (fun ω e l hp he => ?_) hv
  obtain ⟨k, hk, hl⟩ := hp.split h
  linarith [hY ω e k hk he]

/-! ### Two groups and the rest -/

variable {Q : Process W T B} {M : Process W R E}

theorem Solved.left {U : S → W} (h : Solved P U) : Solved (P.prod Q) fun x => U x.1 := by
  rintro ⟨s, t⟩ (a | b) hx
  · exact h s a (Process.mem_prod_inl.1 hx)
  · exact Findist.expect_const.ge

theorem Solved.right {U : T → W} (h : Solved Q U) : Solved (P.prod Q) fun x => U x.2 := by
  rintro ⟨s, t⟩ (a | b) hx
  · exact Findist.expect_const.ge
  · exact h t b (Process.mem_prod_inr.1 hx)

/-- Two groups, each solved alone and told `f`, `g` for what comes after its end. In every world the rest is left with
what it costs beyond the two guesses. Any order of play between the three is allowed. -/
theorem linked_groups_le {w : World ((P.prod Q).prod M) κ ν} {U f c : S → W} {V g d : T → W} {K m : R → W}
    (hU : Solved P U) (hf : ∀ s, U s ≤ c s + f s) (hV : Solved Q V) (hg : ∀ t, V t ≤ d t + g t)
    {F : (S × T) × R → W} {t v : W} {n : ℕ} {x : (S × T) × R} {Y : (κ → D) → W}
    (hY : ∀ ω e k, Play w (fun x => K x.2) ω x e k → t ≤ F e → Y ω ≤ m e.2 + k - f e.1.1 - g e.1.2)
    (hv : v ∈ reachCosts ((P.prod Q).prod M) F (fun x => c x.1.1 + d x.1.2 + m x.2) t n x) :
    U x.1.1 + V x.1.2 + mean ν Y ≤ v :=
  linked_le (U := fun x => U x.1.1 + V x.1.2) ((hU.left.add hV.right).left (P := P.prod Q))
    (fun ω e k hp he => by linarith [hY ω e k hp he, hf e.1.1, hg e.1.2]) hv

/-! ### Things at fair prices -/

namespace Finds

variable {X L : Type} [DecidableEq X] {Z : Finds W X A L} {φ : X → W}

/-- What is paid less the prices of what is owned: at fair prices no step lowers it on average. -/
theorem solved (h : Z.Fair φ 1) : Solved Z.process fun s => s.2 - (s.1.map φ).sum := by
  intro s a ha
  have h1 := step_le (κ := 0) h s a ha
  have e : Z.process.step (fun s => 0 + (s.1.map φ).sum - 1 * s.2) s a =
      0 - Z.process.step (fun s => s.2 - (s.1.map φ).sum) s a := by
    rw [← Findist.expect_const (P := Z.process.law s a) (c := 0)]
    unfold Process.step
    rw [← expect_sub]
    congr 1
    funext o
    simp only [Findist.expect_const]
    ring
  rw [e] at h1
  linarith

/-- What is used is worth at most what is owned: a least price of any grid with enough gain is a least cost. -/
theorem used_le (h0 : ∀ x, 0 ≤ φ x) {used s : Multiset X} (h : used ≤ s) : (used.map φ).sum ≤ (s.map φ).sum := by
  obtain ⟨r, rfl⟩ := Multiset.le_iff_exists_add.1 h
  have : 0 ≤ (r.map φ).sum := Multiset.sum_nonneg fun y hy => by
    obtain ⟨x, -, rfl⟩ := Multiset.mem_map.1 hy
    exact h0 x
  simp only [Multiset.map_add, Multiset.sum_add]
  linarith

end Finds

end CPTheory
