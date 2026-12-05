//! What one played upgrade uses, by material row: shared by the arena's replays and the player simulation.
use super::materials::NUM_BASE_MATS;
use super::state_bundle::StateBundle;
use crate::advanced_honing::sim::one_sim;
use rand::Rng;

/// what a normal upgrade uses over this many paid taps on its state, the unlock included
pub fn normal_used(best: &StateBundle, index: usize, taps: usize) -> Vec<f64> {
    let this = &best.upgrade_arr[index];
    let prep = &best.prep_output;
    let mut used: Vec<f64> = vec![0.0; prep.table.len()];
    if !this.unlocked {
        used[..NUM_BASE_MATS].copy_from_slice(&this.unlock_costs);
    }
    for row in 0..NUM_BASE_MATS {
        used[row] += this.costs[row] * taps as f64;
    }
    // the pity tap takes no juice
    for count in (0..taps).filter(|count| count + 2 < this.normal_dist.len()) {
        for &id in this.state.get(count).into_iter().flatten() {
            used[prep.table.juice_row(id)] += prep
                .juice_info
                .access(id, this.piece_type_usize, this.upgrade_index)
                .normal_amt_used as f64;
        }
    }
    used
}

/// what one run of an advanced upgrade uses
pub fn adv_used<R: Rng>(best: &StateBundle, index: usize, rng: &mut R) -> Vec<f64> {
    let this = &best.upgrade_arr[index];
    let prep = &best.prep_output;
    let juice_info = &prep.juice_info;
    let mut used: Vec<f64> = vec![0.0; prep.table.len()];
    if this.adv_config.start_xp == 0 {
        used[..NUM_BASE_MATS].copy_from_slice(&this.unlock_costs);
    }
    let (taps, juice, scroll) = one_sim(rng, &this.adv_config);
    for row in 0..NUM_BASE_MATS {
        used[row] += this.costs[row] * taps as f64;
    }
    for &id in &juice_info.adv_uindex_to_id[this.piece_type_usize][this.upgrade_index] {
        let amount = juice_info
            .access(id, this.piece_type_usize, this.upgrade_index)
            .adv_amt_used;
        let times = if id <= 1 { juice } else { scroll };
        used[prep.table.juice_row(id)] += (amount * times as i64) as f64;
    }
    used
}
