import CPTheory.Measuring
import CPTheory.Target

/-!
# A bound from plays with their luck taken off

Section 9.1 of `../../problem.tex`, Proposition 11. All luck is drawn before the play, each piece of it for one
action only. A play that knows it all, scored as in `Measuring.lean`, may then do better than any policy, so the
mean of the best such play is under what every policy costs.

* `World`: how a process reads its luck from draws made beforehand (`mean`: over all of them).
* `mean_inWorld`: a policy played on such luck costs what it does otherwise, scored or not.
* `Play`: a play that may look at the luck to come. `foresight_le`: the best of them, on average, bounds the target.
* `certificate_le_play`: with a guess that is itself a bound, no play in any world scores less than it. So this is
  never worse than the price bound, and exact with the right guess.
-/

set_option linter.unusedSectionVars false

namespace CPTheory

variable {W : Type} [Field W] [LinearOrder W] [IsStrictOrderedRing W] [CharZero W] [Archimedean W]
variable {κ D : Type} [Fintype κ] [DecidableEq κ] [FinEnum D] [Nonempty D]

/-- The mean over all worlds, every place in `κ` having its own draw. -/
def mean (ν : Findist W D) (f : (κ → D) → W) : W := ∑ ω, (∏ k, ν.p (ω k)) * f ω

variable {ν : Findist W D} {f g : (κ → D) → W}

theorem weight_nonneg (ω : κ → D) : 0 ≤ ∏ k, ν.p (ω k) := Finset.prod_nonneg fun _ _ => ν.nonneg _

theorem mean_mono (h : ∀ ω, f ω ≤ g ω) : mean ν f ≤ mean ν g :=
  Finset.sum_le_sum fun ω _ => mul_le_mul_of_nonneg_left (h ω) (weight_nonneg ω)

theorem sum_p (ν : Findist W D) : ∑ d, ν.p d = 1 := by
  have := ν.sum_eq_one
  simpa [dotProduct] using this

theorem mean_const_add (c : W) : (mean ν fun ω => c + f ω) = c + mean ν f := by
  have h : ∑ ω : κ → D, ∏ k, ν.p (ω k) = 1 := by
    rw [← Fintype.prod_sum fun (_ : κ) d => ν.p d]
    simp [sum_p]
  simp only [mean, mul_add, Finset.sum_add_distrib, ← Finset.sum_mul, h, one_mul]

/-- One draw may be made anew, apart from the rest. -/
theorem mean_resample (k : κ) (f : (κ → D) → W) :
    mean ν f = ν.expect fun d => mean ν fun ω => f (Function.update ω k d) := by
  have hw : ∀ (ω : κ → D) (d : D),
      ν.p d * ∏ i, ν.p (ω i) = ν.p (ω k) * ∏ i, ν.p (Function.update ω k d i) := by
    intro ω d
    have h : ∏ i ∈ Finset.univ.erase k, ν.p (Function.update ω k d i) = ∏ i ∈ Finset.univ.erase k, ν.p (ω i) :=
      Finset.prod_congr rfl fun i hi => by rw [Function.update_of_ne (Finset.ne_of_mem_erase hi)]
    rw [← Finset.mul_prod_erase _ (fun i => ν.p (ω i)) (Finset.mem_univ k),
      ← Finset.mul_prod_erase _ (fun i => ν.p (Function.update ω k d i)) (Finset.mem_univ k), h,
      Function.update_self]
    ring
  let g : D × (κ → D) → W := fun x => ν.p x.1 * ((∏ i, ν.p (x.2 i)) * f x.2)
  -- swap the new draw with the old one
  let e : D × (κ → D) ≃ D × (κ → D) :=
    { toFun := fun x => (x.2 k, Function.update x.2 k x.1)
      invFun := fun x => (x.2 k, Function.update x.2 k x.1)
      left_inv := fun x => by simp
      right_inv := fun x => by simp }
  have right : (ν.expect fun d => mean ν fun ω => f (Function.update ω k d)) = ∑ x, g (e x) := by
    rw [Fintype.sum_prod_type]
    change ∑ d, ν.p d * mean ν (fun ω => f (Function.update ω k d)) = _
    refine Finset.sum_congr rfl fun d _ => ?_
    change ν.p d * ∑ ω : κ → D, (∏ i, ν.p (ω i)) * f (Function.update ω k d) = _
    rw [Finset.mul_sum]
    refine Finset.sum_congr rfl fun ω _ => ?_
    change _ = ν.p (ω k) * ((∏ i, ν.p (Function.update ω k d i)) * f (Function.update ω k d))
    rw [← mul_assoc, ← mul_assoc, hw]
  rw [right, Equiv.sum_comp e g, Fintype.sum_prod_type]
  have h : ∀ d, ∑ ω, g (d, ω) = ν.p d * mean ν f := fun d => by
    change ∑ ω : κ → D, ν.p d * ((∏ i, ν.p (ω i)) * f ω) = _
    rw [← Finset.mul_sum]
    rfl
  rw [Finset.sum_congr rfl fun d _ => h d, ← Finset.sum_mul, sum_p, one_mul]

variable {S A : Type} {P : Process W S A}

/-- Luck drawn beforehand: an action in a state reads the draw at its place, and no place is read twice in a play. -/
structure World (P : Process W S A) (κ : Type) (ν : Findist W D) where
  key : S → A → κ
  read : S → (a : A) → D → P.Out a
  /-- places not read yet -/
  fresh : S → Set κ
  /-- the draws give what the action does, chance by chance -/
  law_eq : ∀ s a (X : P.Out a → W), (P.law s a).expect X = ν.expect fun d => X (read s a d)
  read_pos : ∀ s a d, 0 < (P.law s a).p (read s a d)
  key_fresh : ∀ s, ∀ a ∈ P.acts s, key s a ∈ fresh s
  used : ∀ s, ∀ a ∈ P.acts s, ∀ d, fresh (P.move s a (read s a d)) ⊆ fresh s \ {key s a}

variable (w : World P κ ν) (J : S → W) (C : S → W)

/-- Where an action leads in a world. -/
def World.next (ω : κ → D) (s : S) (a : A) : S := P.move s a (w.read s a (ω (w.key s a)))

/-- What a policy costs in a world, its luck taken off by the guess `J`. -/
def Strategy.inWorld (ω : κ → D) : {n : ℕ} → Strategy P n → S → W
  | _, .stop, s => C s
  | _, .act a next, s => (P.step J s a - J (w.next ω s a)) +
      (next (w.read s a (ω (w.key s a)))).inWorld ω (w.next ω s a)

variable {w J C}

theorem inWorld_congr {ω ω' : κ → D} : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.Legal s →
    (∀ k ∈ w.fresh s, ω k = ω' k) → σ.inWorld w J C ω s = σ.inWorld w J C ω' s
  | _, .stop, _, _, _ => rfl
  | _, .act a next, s, hl, h => by
    have e := h _ (w.key_fresh s a hl.1)
    simp only [Strategy.inWorld, World.next, e]
    rw [inWorld_congr (next _) _ (hl.2 _ (w.read_pos s a _)) fun k hk => h k (w.used s a hl.1 _ hk).1]

/-- **Luck drawn beforehand changes no mean,** nor does taking it off by any guess. -/
theorem mean_inWorld : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.Legal s →
    (mean ν fun ω => σ.inWorld w J C ω s) = σ.eval C s
  | _, .stop, s, _ => by
    have := mean_const_add (κ := κ) (ν := ν) (f := fun _ => 0) (C s)
    simpa [Strategy.inWorld, Strategy.eval, mean] using this
  | _, .act a next, s, hl => by
    rw [mean_resample (w.key s a)]
    have step : ∀ d, (mean ν fun ω => (Strategy.act a next).inWorld w J C (Function.update ω (w.key s a) d) s) =
        (P.step J s a - J (P.move s a (w.read s a d))) + (next (w.read s a d)).eval C (P.move s a (w.read s a d)) := by
      intro d
      have hn := hl.2 _ (w.read_pos s a d)
      rw [← mean_inWorld (next (w.read s a d)) _ hn, ← mean_const_add]
      congr 1
      funext ω
      simp only [Strategy.inWorld, World.next, Function.update_self]
      congr 1
      refine inWorld_congr _ _ hn fun k hk => Function.update_of_ne ?_ _ _
      exact fun e => (w.used s a hl.1 d hk).2 e
    simp only [step]
    rw [expect_add', expect_sub, Findist.expect_const, ← w.law_eq s a fun o => J (P.move s a o),
      ← w.law_eq s a fun o => (next o).eval C (P.move s a o)]
    simp only [Strategy.eval, Process.step, sub_self, zero_add]

variable (w J) in
/-- A play that may know the whole world: where it ends, and the luck taken off on the way. -/
inductive Play (ω : κ → D) : S → S → W → Prop
  | stop (s : S) : Play ω s s 0
  | act {s e : S} {a : A} {l : W} (ha : a ∈ P.acts s) (h : Play ω (w.next ω s a) e l) :
      Play ω s e (P.step J s a - J (w.next ω s a) + l)

theorem exists_play (q : S → Prop) (ω : κ → D) : ∀ {n : ℕ} (σ : Strategy P n) (s : S), σ.Legal s → σ.Surely q s →
    ∃ e l, Play w J ω s e l ∧ q e ∧ σ.inWorld w J C ω s = C e + l
  | _, .stop, s, _, hq => ⟨s, 0, .stop s, hq, by simp [Strategy.inWorld]⟩
  | _, .act a next, s, hl, hq => by
    have ho := w.read_pos s a (ω (w.key s a))
    obtain ⟨e, l, hp, he, hv⟩ := exists_play q ω (next _) _ (hl.2 _ ho) (hq _ ho)
    refine ⟨e, _, .act hl.1 hp, he, ?_⟩
    simp only [Strategy.inWorld]
    rw [show (next (w.read s a (ω (w.key s a)))).inWorld w J C ω (w.next ω s a) = C e + l from hv]
    ring

/-- **Proposition 11**: `Y ω` at most what any play in world `ω` that reaches the target costs, its luck taken off by
any guess `J`. Then no policy that surely reaches the target costs less than `Y` does on average. -/
theorem foresight_le {F : S → W} {t v : W} {n : ℕ} {s : S} {Y : (κ → D) → W}
    (hY : ∀ ω e l, Play w J ω s e l → t ≤ F e → Y ω ≤ C e + l) (hv : v ∈ reachCosts P F C t n s) :
    mean ν Y ≤ v := by
  obtain ⟨σ, hl, hr, rfl⟩ := hv
  rw [← mean_inWorld (w := w) (J := J) σ s hl]
  refine mean_mono fun ω => ?_
  obtain ⟨e, l, hp, he, h⟩ := exists_play (w := w) (J := J) (C := C) (t ≤ F ·) ω σ s hl hr
  rw [h]
  exact hY ω e l hp he

/-- **Never worse than its guess**: if `J` is under what ending at the target costs, and no action raises it by more
than chance, then in every world every play that reaches the target scores at least `J` at the start. With the prices of
Proposition 4 that is the price bound; with the true least costs it is the answer itself. -/
theorem certificate_le_play {F : S → W} {t : W} (h0 : ∀ s, t ≤ F s → J s ≤ C s)
    (h : ∀ s, ∀ a ∈ P.acts s, J s ≤ P.step J s a) {ω : κ → D} {s e : S} {l : W} (hp : Play w J ω s e l)
    (he : t ≤ F e) : J s ≤ C e + l := by
  induction hp with
  | stop s => simpa using h0 s he
  | act ha _ ih => linarith [ih he, h _ _ ha]

/-- The guess of a price of CP `G`: `J` under `C - G F` at every end. The start is then worth at least `G t + J`. -/
theorem price_le_play {F : S → W} {t G : W} (hG : 0 ≤ G) (h0 : ∀ s, J s ≤ C s - G * F s)
    (h : ∀ s, ∀ a ∈ P.acts s, J s ≤ P.step J s a) {ω : κ → D} {s e : S} {l : W} (hp : Play w J ω s e l)
    (he : t ≤ F e) : G * t + J s ≤ C e + l := by
  have key : G * F e + J s ≤ C e + l := by
    clear he
    induction hp with
    | stop s => linarith [h0 s]
    | act ha _ ih => linarith [h _ _ ha]
  linarith [mul_le_mul_of_nonneg_left he hG]

end CPTheory
