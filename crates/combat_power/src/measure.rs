//! What `order.rs` goes by, for the real systems: each played alone at many prices of CP.
use crate::character::Character;
use crate::gate::{Need, PIECES, Runs, STEP, Slot, Sure, core, kind};
use crate::groups;
use crate::honing::Upgrade;
use crate::infusion::{CORES, Keep, Stats};
use crate::order::Part;
use crate::system::{Market, Stock};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

/// gold for 1% CP, from next to nothing to more than is ever paid
pub const PRICES: usize = 80;
pub fn price(k: usize) -> f64 {
    1e2 * 2f64.powf(k as f64 / 4.0)
}
/// % CP that no system gives at these prices
const FAR: f64 = 25.0;
/// plays of honing at a price
const PLAYS: u64 = 100;

fn by_price(of: impl Fn(usize) -> (f64, f64)) -> Part {
    let (gain, luck) = (0..PRICES).map(of).unzip();
    Part { gain, luck }
}

/// Astrogems, by the better set of runs at each price: every run on file until the next gem costs more than it brings.
pub fn gems(runs: &Runs) -> Part {
    by_price(|k| {
        let worth = |i: usize| price(k) * i as f64 * STEP;
        let after = Need((0..Need::len(FAR)).map(worth).collect(), vec![]);
        let by = runs.by.iter().map(|r| {
            let on = r.left(0, &after, FAR).on;
            let then = |gained: f64| {
                let x = (gained / STEP).min(on.len() as f64 - 1.001);
                let line = on[x as usize] * (1.0 - x.fract()) + on[x as usize + 1] * x.fract();
                line.min(after.at(FAR - gained))
            };
            let (mut gold, mut gain, mut square) = (0.0, 0.0, 0.0);
            for run in &r.plan {
                let mut gained = 0.0;
                for s in run {
                    let mean: f64 = s.ways.iter().map(|w| w.0 * then(gained + w.1)).sum();
                    if s.gold + mean >= after.at(FAR - gained) {
                        break;
                    }
                    gold += s.gold;
                    gained += s.gain;
                }
                gain += gained;
                square += gained * gained;
            }
            let n = r.plan.len() as f64;
            let (gold, gain, square) = (gold / n, gain / n, square / n);
            (
                price(k) * gain - gold,
                (gain, (square - gain * gain).max(0.0)),
            )
        });
        by.max_by(|a, b| a.0.total_cmp(&b.0))
            .map_or((0.0, 0.0), |x| x.1)
    })
}

/// Slots that use the same cores, those owned at the price at which all of them are used.
pub fn infused(slots: &mut [Slot], treasure: bool, stock: &Stock, market: &Market) -> Part {
    let own = stock.0[core(treasure)] / CORES;
    let mut mine: Vec<&mut Slot> = slots
        .iter_mut()
        .filter(|s| s.treasure == treasure)
        .collect();
    let mut at = |k: usize, part: f64| -> Vec<Stats> {
        let one = |s: &mut &mut Slot| {
            s.core_at(part, market);
            let worth = |w: &Vec<f64>| w.iter().map(|w| price(k) * w).collect();
            s.chain.stop = s.chain.worth.iter().map(worth).collect();
            s.chain.solve(Keep::Now).stats(s.phase, 0, s.set)
        };
        mine.iter_mut().map(one).collect()
    };
    // infusions, gain and luck
    let sums = |all: Vec<Stats>| {
        all.iter().fold([0.0; 3], |a, x| {
            let luck = (x.square - x.worth * x.worth).max(0.0);
            [a[0] + x.infusions, a[1] + x.worth, a[2] + luck]
        })
    };
    let mut of = |k: usize| {
        let (mut dear, mut free) = (sums(at(k, 1.0)), sums(at(k, 0.0)));
        if dear[0] >= own || own == 0.0 {
            return (dear[1], dear[2]);
        }
        if free[0] <= own {
            return (free[1], free[2]);
        }
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..4 {
            let mid = (low + high) / 2.0;
            let x = sums(at(k, mid));
            if x[0] > own {
                (low, free) = (mid, x);
            } else {
                (high, dear) = (mid, x);
            }
        }
        // a slot gives up all at once, so as much of both as uses what is owned
        let part = (own - dear[0]) / (free[0] - dear[0]).max(1e-9);
        let mix = |i: usize| dear[i] + part * (free[i] - dear[i]);
        (mix(1), mix(2))
    };
    let (gain, luck) = (0..PRICES).map(&mut of).unzip();
    Part { gain, luck }
}

/// what sure upgrades give by price, honing with what is owned among them
pub fn sure(sure: &Sure) -> Vec<f64> {
    let of = |k: usize| {
        let net = |i: &usize| sure.need.0[*i] - price(k) * *i as f64 * STEP;
        let all = 0..sure.need.0.len();
        all.min_by(|a, b| net(a).total_cmp(&net(b))).unwrap() as f64 * STEP
    };
    (0..PRICES).map(of).collect()
}

/// Honing until it would begin a level on bought stones. Its gain is what is done by then; its luck is in how far honing
/// will go in the end, which depends on how long the stones last.
pub fn honed(sure: &Sure, gives: &[f64], c: &Character, market: &Market, stock: &Stock) -> Part {
    let start = PIECES.map(|p| c.slots[p].1);
    // by piece and level, the upgrade, its share of a % CP and its least gold with nothing owned
    let (now, orb) = (c.total(), c.orb());
    let ups: Vec<Vec<(Upgrade, f64, f64)>> = (0..8)
        .map(|i| {
            let of = |l: usize| {
                let up = Upgrade::new(kind(i), l);
                let gain = 100.0 * ((now + up.part).cp(orb) / now.cp(orb)).ln();
                let best = up.best(&market.materials);
                let step = up.step(&up.plan(0, |a| best.juice(a)));
                (up, gain, step.cost(&Stock::default(), &market.materials))
            };
            (0..25).map(of).collect()
        })
        .collect();
    // where nothing sure is worth it, as at the price below
    let mut last = (0.0, 0.0);
    let mut of = |k: usize| {
        let Some((h, ..)) = sure.plan(gives[k]) else {
            return last;
        };
        let at = &sure.tried[h.at];
        let steps: Vec<Vec<_>> = (0..8)
            .map(|i| {
                let of = |l: usize| {
                    let up = &ups[i][l].0;
                    let best = up.best(at);
                    up.step(&up.plan(0, |a| best.juice(a)))
                };
                (start[i]..h.levels[i] as usize).map(of).collect()
            })
            .collect();
        let (mut done, mut sum, mut square) = (0.0, 0.0, 0.0);
        for play in 0..PLAYS {
            let mut rng = StdRng::seed_from_u64(play);
            let (mut to, mut own, mut gain) = (start, *stock, 0.0);
            for g in 0..2 {
                loop {
                    // the cheapest next level of the plan
                    let open =
                        (0..8).filter(|i| (*i >= 2) == (g == 1) && to[*i] < h.levels[*i] as usize);
                    let cheap = |i: &usize| {
                        let step = &steps[*i][to[*i] - start[*i]];
                        step.cost(&Stock::default(), at) / ups[*i][to[*i]].1
                    };
                    let next = open.min_by(|a, b| cheap(a).total_cmp(&cheap(b)));
                    let Some(i) = next else { break };
                    if own.0[groups::USES[g][0]] < ups[i][to[i]].0.stone {
                        break;
                    }
                    let step = &steps[i][to[i] - start[i]];
                    let mut x: f64 = rng.random();
                    let came = step.outcomes.iter().find(|o| {
                        x -= o.p;
                        x < 0.0
                    });
                    own = own.less(&came.unwrap_or(&step.outcomes[0]).used);
                    gain += ups[i][to[i]].1;
                    to[i] += 1;
                }
            }
            done += gain;
            // on at market prices, or as planned where the stones are enough
            for i in 0..8 {
                let short =
                    own.0[groups::USES[(i >= 2) as usize][0]] < ups[i][to[i].min(24)].0.stone;
                let (mut best, mut net, mut more) = (0.0, 0.0, 0.0);
                for (_, gain, gold) in ups[i][to[i]..].iter().filter(|_| short) {
                    more += gain;
                    net += price(k) * gain - gold;
                    if net > 0.0 {
                        (best, net) = (more, 0.0);
                    }
                }
                gain += best;
            }
            sum += gain;
            square += gain * gain;
        }
        let n = PLAYS as f64;
        last = (done / n, (square / n - (sum / n).powi(2)).max(0.0));
        last
    };
    let (gain, luck) = (0..PRICES).map(&mut of).unzip();
    Part { gain, luck }
}
