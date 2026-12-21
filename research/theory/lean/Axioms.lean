import CPTheory

/-! What each main result rests on: `lake env lean Axioms.lean`. `sorryAx` means something is unproved. -/

open CPTheory

#print axioms Process.eval_le_V
#print axioms Process.exists_optimal
#print axioms Process.V_eq_of_rank_le
#print axioms budget_isGreatest
#print axioms Process.budget_le_priced
#print axioms Process.budget_finite
#print axioms budget_le_average
#print axioms average_le_priced
#print axioms average_of_priced_optimal
#print axioms average_duality
#print axioms average_concave
#print axioms Stock.cost_convex
#print axioms combine_ends
#print axioms Setup.budget_le_priced
#print axioms groups_value
#print axioms Process.V_le_of_super
#print axioms Process.V_close
#print axioms Process.loss_of_close
#print axioms Process.V_le_restrict_add
#print axioms Process.V_le_of_sim
#print axioms Rule.V_le_add
#print axioms Rule.greedy_loss
#print axioms logCP_split
#print axioms le_mix
#print axioms mix_le
#print axioms abs_logCP_sub_sum_le
#print axioms V_close_twoParts
