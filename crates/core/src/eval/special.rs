//! This evaluates the probability that we succeed n free taps
//!
//! We make the restriction that we must attempt one upgrade until we run out or succeed
//! This drastically reduces the number of metric evaluations we need to do (average or success prob)
//! If we allowed everything (attempt this, then that, then back to this), then not only would this special prob be much harder to comupte,
//! we'd have to do 2^n metric evaluations, with this restriction it's n
//!
//! Admittedly dynamic programming is one of these things that I never really understood so this is algorithm is vibe coded
//! but this matches experimental result so at least it's working
use crate::constants::{IGNORE_PROB_TOL, NUM_PIECES, SPECIAL_FLOOR};
use crate::honing_utils::state_bundle::StateBundle;
use num::Integer;
use std::f64;
use std::mem::swap;

impl StateBundle {
    pub fn special_probs(&self) -> &Vec<f64> {
        // we don't automatically call compute_special here cos that'd need &mut self
        &self.special_cache[&self.prep_output.special_budget][&self.special_state]
    }

    /// The free tap outcomes worth evaluating, with their weights. An outcome cut hands its chance
    /// to the nearest one kept. The cut shrinks with the chance of any but the likeliest outcome:
    /// where free taps cover nearly everything, the rare outcomes are the cost.
    pub fn skip_weights(&self) -> Vec<(usize, f64)> {
        let probs = self.special_probs();
        if probs.is_empty() {
            return Vec::new();
        }
        let likeliest = probs.iter().fold(0.0, |a: f64, &b| a.max(b));
        let tol = (self.tuning.special_tol * (1.0 - likeliest)).max(SPECIAL_FLOOR);
        let low = probs.iter().position(|&p| p >= tol).unwrap();
        let high = probs.iter().rposition(|&p| p >= tol).unwrap();
        let mut out: Vec<(usize, f64)> = (low..=high).map(|k| (k, probs[k])).collect();
        let last = out.len() - 1;
        out[0].1 += probs[..low].iter().sum::<f64>();
        out[last].1 += probs[high + 1..].iter().sum::<f64>();
        out
    }
    fn gcd_special(&self) -> i64 {
        let mut out: i64 = 1;
        for (index, upgrade) in self.upgrade_arr.iter().enumerate() {
            if !upgrade.is_normal_honing {
                continue;
            }
            if index == 0 {
                out = upgrade.special_cost;
            } else {
                out = out.gcd(&upgrade.special_cost);
            }
        }
        out
    }

    pub fn clean_special_state(&mut self) {
        let mut highest_upgrade_index_seen: Vec<i64> = vec![-1; NUM_PIECES];
        let mut valid_uindex: Vec<usize> = Vec::with_capacity(self.upgrade_arr.len());
        let mut invalid_uindex: Vec<usize> = Vec::with_capacity(self.upgrade_arr.len());
        for u_index in self.special_state.iter() {
            let upgrade = &self.upgrade_arr[*u_index];
            if !upgrade.is_normal_honing
                || highest_upgrade_index_seen[upgrade.piece_index] > upgrade.upgrade_index as i64
            {
                invalid_uindex.push(*u_index);
                continue;
            }
            valid_uindex.push(*u_index);
            highest_upgrade_index_seen[upgrade.piece_index] = upgrade.upgrade_index as i64;
        }
        invalid_uindex.sort();
        self.special_invalid_index = Some(valid_uindex.len());
        valid_uindex.extend_from_slice(&invalid_uindex);
        self.special_state = valid_uindex;
    }

    /// The preserve tail option is exclusively for UI purpose and does not write to special_cache
    pub fn compute_special_probs(&mut self, preserve_tail: bool) -> Option<Vec<f64>> {
        // the order last computed for is clean and in the cache
        let budget = self.prep_output.special_budget;
        if !preserve_tail
            && self
                .special_done
                .as_ref()
                .is_some_and(|done| done.0 == budget && done.1 == self.special_state)
        {
            return None;
        }
        self.clean_special_state();
        if !preserve_tail {
            self.special_done = Some((budget, self.special_state.clone()));
        }
        let cached = self
            .special_cache
            .get(&self.prep_output.special_budget)
            .is_some_and(|by_order| by_order.contains_key(&self.special_state));
        if cached && !preserve_tail {
            return None;
        }

        let prep_output = &self.prep_output;

        let m = self
            .upgrade_arr
            .iter()
            .take(self.special_invalid_index.unwrap())
            .count();
        if m == 0 {
            // no free taps for certain; one entry even with no upgrades
            let mut out = vec![0.0; self.special_state.len().max(1)];
            out[0] = 1.0;

            if preserve_tail {
                return Some(out);
            } else {
                self.special_cache
                    .entry(self.prep_output.special_budget)
                    .or_default()
                    .insert(self.special_state.clone(), out);
                return None;
            }
        }
        // 1. GCD Optimization: Scale the world down
        let gcd = self.gcd_special() as usize; // Ensure this returns 1 if no upgrades
        let raw_budget: usize = prep_output.special_budget as usize;
        let budget = raw_budget / gcd;

        // active[b] = probability we are running with 'b' SCALED budget left
        let mut active: Vec<f64> = vec![0.0; budget + 1];
        active[budget] = 1.0;

        // result[k] will store the cumulative probability of passing stage k
        let mut result = vec![0.0; m + 1];

        // We reuse this vector to avoid allocation in the loop
        let mut next_active = vec![0.0; budget + 1];
        // Cache for powers of (1-p). Size is budget + 1 to cover max possible attempts.
        let mut fail_probs = vec![0.0; budget + 1];

        let mut highest_upgrade_index_seen: Vec<i64> = vec![-1; NUM_PIECES];
        let mut invalid_index: usize = m + 1;
        // nothing is left above this much budget, and it only goes down
        let mut top: usize = budget;
        let mut dead = false;
        for (attempt_index, u_index) in self.special_state.iter().enumerate() {
            let upgrade = &self.upgrade_arr[*u_index];

            if !upgrade.is_normal_honing
                || highest_upgrade_index_seen[upgrade.piece_index] > upgrade.upgrade_index as i64
            {
                invalid_index = attempt_index + 1;
                break;
            }

            highest_upgrade_index_seen[upgrade.piece_index] = upgrade.upgrade_index as i64;

            let p = upgrade.base_chance;
            let one_minus_p = 1.0 - p;

            // Scale cost
            let cost = upgrade.special_cost as usize / gcd;

            // If cost is higher than total budget, we can't possibly succeed.
            if cost > budget {
                break;
            }
            // Nor once nothing left can afford an attempt, but a later upgrade may still be
            // one that cannot be free tapped
            if dead || cost > top {
                dead = true;
                continue;
            }

            // fail_probs[k] = (1-p)^k, as far as the attempts go
            let most_attempts = if cost > 0 { top / cost } else { 0 };
            fail_probs[0] = 1.0;
            for t in 1..=most_attempts {
                fail_probs[t] = fail_probs[t - 1] * one_minus_p;
            }

            // The mass that passes this stage: everything but failing every attempt, of
            // which a budget of b affords b / cost
            if cost > 0 {
                for attempts in 1..=most_attempts {
                    let pass = 1.0 - fail_probs[attempts];
                    let mut mass = 0.0;
                    for b in attempts * cost..((attempts + 1) * cost).min(top + 1) {
                        mass += active[b];
                    }
                    result[attempt_index + 1] += mass * pass;
                }
            } else {
                result[attempt_index + 1] += active[..=top].iter().sum::<f64>();
            }

            // Where the mass lands for the next upgrade:
            // next[b] = p * active[b + cost] + (1 - p) * next[b + cost]
            // which reads next[b + cost], so high to low. Above top - cost it is zero.
            let start_idx = top - cost;
            for b in (0..=start_idx).rev() {
                let source_idx = b + cost;
                let flow_from_above = if cost == 0 || source_idx > start_idx {
                    0.0
                } else {
                    next_active[source_idx]
                };
                next_active[b] = (p * active[source_idx]) + (one_minus_p * flow_from_above);
            }

            swap(&mut active, &mut next_active);
            top = start_idx;
        }

        // cdf to pdf here
        result[0] = 1.0 - result[1];
        let mut actual_out = Vec::with_capacity(result.len());
        for (index, &val) in result.iter().enumerate() {
            if index >= invalid_index {
                break;
            }
            if index == result.len() - 1 || index == 0 {
                actual_out.push(val);
            } else {
                actual_out.push(val - result[index + 1]);
            }
        }

        let sum: f64 = actual_out.iter().sum();
        let length = actual_out.len();
        actual_out[length - 1] += 1.0 - sum; // the prob that we fail everything is not included, we add it to the last entry
        // rounding leaves entries a hair under zero
        actual_out.iter_mut().for_each(|p| *p = p.max(0.0));

        if preserve_tail {
            return Some(
                actual_out
                    .iter()
                    .filter(|x| **x > IGNORE_PROB_TOL)
                    .copied()
                    .collect::<Vec<f64>>(),
            );
        } else {
            self.special_cache
                .entry(self.prep_output.special_budget)
                .or_default()
                .insert(self.special_state.clone(), actual_out);
            return None;
        }
    }
}
