import CPTheory

/-! What each main result rests on: `lake env lean Axioms.lean`. `sorryAx` means something is unproved. -/

open CPTheory

#print axioms Process.eval_le_V
#print axioms Process.exists_optimal
#print axioms Process.V_eq_of_rank_le
#print axioms budget_isGreatest
#print axioms Process.budget_le_priced
#print axioms Process.budget_finite
#print axioms budget_loss_le_leftover
#print axioms budget_loss_le_next
#print axioms Examples.Lumps.never_picked
#print axioms cut_eval_le_budget
#print axioms budget_loss_le_unfinished
#print axioms budget_loss_le_overspend
#print axioms overspend_le_spread
#print axioms budget_le_average
#print axioms average_le_priced
#print axioms average_of_priced_optimal
#print axioms average_two_policies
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
#print axioms exists_target
#print axioms target_ge_priced
#print axioms target_loss_le_overshoot
#print axioms target_ge_previous
#print axioms average_inverse
#print axioms missing_le_target
#print axioms missing_eq_target
#print axioms le_cost_of_reaches
#print axioms cheapest_set
#print axioms cheapest_stays
#print axioms Setup.cheapest_set
#print axioms Examples.Gear.target_four
#print axioms unsure_first
#print axioms Strategy.mean_score
#print axioms Strategy.mean_score_of_fair
#print axioms Strategy.score_of_knows
#print axioms Strategy.noise_eq
#print axioms Finds.priced_le
#print axioms Finds.target_ge_prices
#print axioms places_le
#print axioms Process.V_ge_of_kept
#print axioms retry_iff
#print axioms alike_places
#print axioms unsure_first_limit
