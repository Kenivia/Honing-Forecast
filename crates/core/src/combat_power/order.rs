//! Plays a prescribed honing order against a gold budget and searches for a better order.
//! Special leaps go to the order's upgrades from the front until they run out, as the core's
//! free tap model has them. Normal honing only.
use super::CpModel;
use crate::honing_utils::state_bundle::StateBundle;
use crate::ui::gold_dist::{add_outcome, add_skipped, live_rows, spent, tap_map_generator};
use rand::Rng;
use std::ops::Range;

/// Every upgrade's luck in every sample, shared by all orders so they compare on the same luck.
pub struct Draws {
    pub n: usize,
    taps: Vec<Vec<u16>>,
    /// special leap attempts until one succeeds
    leaps: Vec<Vec<u16>>,
    rows: Vec<Vec<usize>>,
}

impl Draws {
    pub fn new<R: Rng>(sb: &StateBundle, n: usize, rng: &mut R) -> Draws {
        let mut draws = Draws {
            n,
            taps: Vec::new(),
            leaps: Vec::new(),
            rows: Vec::new(),
        };
        for upgrade in &sb.upgrade_arr {
            assert!(upgrade.is_normal_honing);
            let taps = tap_map_generator(n, &upgrade.normal_dist, rng);
            draws
                .taps
                .push(taps.into_iter().map(|t| t as u16).collect());
            let fail = (1.0 - upgrade.base_chance).ln();
            draws.leaps.push(
                (0..n)
                    .map(|_| {
                        let u = 1.0 - rng.random::<f64>();
                        (1.0 + (u.ln() / fail).floor()).min(u16::MAX as f64) as u16
                    })
                    .collect(),
            );
            draws.rows.push(live_rows(upgrade));
        }
        draws
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Objective {
    Mean,
    /// chance to reach the target; ties broken by shortfall
    Chance(f64),
    /// expected CP short of the target
    Shortfall(f64),
}

impl Objective {
    /// higher is better
    pub fn score(&self, cps: &[f64]) -> f64 {
        let n = cps.len() as f64;
        let short = |t: f64| cps.iter().map(|&c| (t - c).max(0.0)).sum::<f64>() / n;
        match *self {
            Objective::Mean => cps.iter().sum::<f64>() / n,
            Objective::Chance(t) => {
                cps.iter().filter(|&&c| c >= t - 1e-6).count() as f64 / n - 1e-3 * short(t) / t
            }
            Objective::Shortfall(t) => -short(t),
        }
    }
}

/// (CP reached, upgrades finished) in each sample of `samples`. An upgrade the budget runs out
/// during gives nothing; the order stops there.
fn play(
    sb: &StateBundle,
    model: &CpModel,
    draws: &Draws,
    order: &[usize],
    budget: f64,
    samples: Range<usize>,
) -> Vec<(f64, usize)> {
    let bands = &sb.prep_output.bands[0];
    let mut used = vec![0.0; sb.prep_output.table.len()];
    samples
        .map(|s| {
            used.fill(0.0);
            let mut levels = model.start;
            let mut leaps = sb.prep_output.special_budget;
            let mut free = true;
            let mut done = 0;
            for &u in order {
                let upgrade = &sb.upgrade_arr[u];
                let rows = &draws.rows[u];
                if free {
                    let need = draws.leaps[u][s] as i64 * upgrade.special_cost;
                    if need <= leaps {
                        leaps -= need;
                        add_skipped(upgrade, rows, &mut used);
                    } else {
                        free = false;
                    }
                }
                if !free {
                    add_outcome(upgrade, rows, (draws.taps[u][s] as usize, 0, 0), &mut used);
                }
                if spent(&used, bands) > budget {
                    break;
                }
                levels[upgrade.piece_index] = upgrade.upgrade_index + 1;
                done += 1;
            }
            (model.cp(&levels), done)
        })
        .collect()
}

/// play over `samples`, split across threads
pub fn play_all(
    sb: &StateBundle,
    model: &CpModel,
    draws: &Draws,
    order: &[usize],
    budget: f64,
    samples: Range<usize>,
) -> Vec<(f64, usize)> {
    let threads = std::thread::available_parallelism().map_or(1, |t| t.get());
    let chunk = samples.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> = samples
            .clone()
            .step_by(chunk)
            .map(|from| {
                let to = (from + chunk).min(samples.end);
                scope.spawn(move || play(sb, model, draws, order, budget, from..to))
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    })
}

/// Each step takes the next level of the piece with the most CP per gold, valued at market price.
pub fn greedy(sb: &StateBundle, model: &CpModel) -> Vec<usize> {
    let prices: Vec<f64> = sb
        .prep_output
        .materials
        .iter()
        .map(|m| m.market_price)
        .collect();
    let value = |u: usize| {
        let upgrade = &sb.upgrade_arr[u];
        let dist = &upgrade.normal_dist;
        (0..upgrade.cost_dist.len())
            .map(|row| {
                let support = &upgrade.cost_dist[row].support;
                let mean: f64 = (0..dist.len())
                    .map(|i| dist[i] * support[i.min(support.len() - 1)])
                    .sum();
                mean * prices[row]
            })
            .sum::<f64>()
    };
    let find = |piece: usize, level: usize| {
        (0..sb.upgrade_arr.len()).find(|&u| {
            sb.upgrade_arr[u].piece_index == piece && sb.upgrade_arr[u].upgrade_index + 1 == level
        })
    };
    let mut levels = model.start;
    let mut out = Vec::new();
    loop {
        let base = model.cp(&levels).ln();
        let next = (0..6)
            .filter_map(|p| find(p, levels[p] + 1).map(|u| (p, u)))
            .max_by(|&(p, u), &(q, v)| {
                let gain = |p: usize, u: usize| {
                    let mut up = levels;
                    up[p] += 1;
                    (model.cp(&up).ln() - base) / value(u)
                };
                gain(p, u).total_cmp(&gain(q, v))
            });
        let Some((p, u)) = next else { break };
        levels[p] += 1;
        out.push(u);
    }
    out
}

/// Moves one upgrade at a time to another place its piece's order allows, while that improves
/// the score over `samples`.
pub fn improve(
    sb: &StateBundle,
    model: &CpModel,
    draws: &Draws,
    order: &[usize],
    budget: f64,
    objective: Objective,
    samples: Range<usize>,
) -> Vec<usize> {
    let eval = |order: &[usize]| {
        let out = play_all(sb, model, draws, order, budget, samples.clone());
        let cps: Vec<f64> = out.iter().map(|x| x.0).collect();
        let reach = out.iter().map(|x| x.1).max().unwrap();
        (objective.score(&cps), reach)
    };
    let piece = |u: usize| sb.upgrade_arr[u].piece_index;
    let mut best = order.to_vec();
    let (mut best_score, mut reach) = eval(&best);
    let len = best.len();
    loop {
        let mut improved = false;
        for i in 0..len {
            let p = piece(best[i]);
            let lo = (0..i)
                .rev()
                .find(|&k| piece(best[k]) == p)
                .map_or(0, |k| k + 1);
            let hi = (i + 1..len)
                .find(|&k| piece(best[k]) == p)
                .map_or(len - 1, |k| k - 1);
            for j in lo..=hi {
                // positions past the furthest any sample got are never tried
                if j == i || (i > reach && j > reach) {
                    continue;
                }
                let mut candidate = best.clone();
                let u = candidate.remove(i);
                candidate.insert(j, u);
                let (score, r) = eval(&candidate);
                if score > best_score + 1e-12 {
                    (best, best_score, reach) = (candidate, score, r);
                    improved = true;
                    break;
                }
            }
        }
        if !improved {
            return best;
        }
    }
}
