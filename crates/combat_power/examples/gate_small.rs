//! Small cases with owned infusion cores, solved exactly in any order of play, against what `gate.rs` does
//! (research/combat-power-gate/README.md, "Middling stocks"). `gate_small <slots>`: json lines on stdout, one per
//! account, how far it is infused and kind of slot. Real slots and real costs of all else, but: several infusions
//! are one step, near sets of lines are one, and the phase rises twice at most. All gold is per infusion of a step.
use hf_cp::accounts::Account;
use hf_cp::gate::*;
use hf_cp::infusion::{Action, CORES, Chain, GOLD, Keep};
use hf_cp::system::{ACCESSORY_CORE, Market, Stock, TREASURE_CORE};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde_json::json;
use std::collections::HashMap;

const PHASES: usize = 3;
/// chance of the best sets of a step, from the top
const TOP: [f64; 8] = [0.004, 0.015, 0.04, 0.08, 0.15, 0.27, 0.45, 0.7];

/// one slot; its states are a layer (phase, steps since it rose) times a set, every step going up or staying
struct Small {
    slot: Slot,
    sets: usize,
    /// by state: phase, then the ways a step goes
    phase: Vec<usize>,
    next: Vec<Vec<(usize, f64)>>,
    /// by state, % CP
    worth: Vec<f64>,
    start: usize,
}

impl Small {
    fn new(s: Slot, step: usize) -> Small {
        let c = &s.chain;
        let from = s.phase - 1;
        let phases = PHASES.min(c.worth.len() - from);
        let mut order: Vec<usize> = (0..c.prob.len()).collect();
        order.sort_by(|a, b| c.worth[from][*a].total_cmp(&c.worth[from][*b]));
        // the best of a step's rolls, in bins; what is worn has one of its own
        let mut prob = vec![0.0; TOP.len() + 1];
        let mut worth = vec![vec![0.0; prob.len()]; phases];
        let mut below = 0.0;
        for i in order {
            let p = (below + c.prob[i]).min(1.0).powi(step as i32) - f64::powi(below, step as i32);
            let top = 1.0 - (below + c.prob[i] / 2.0).min(1.0).powi(step as i32);
            below += c.prob[i];
            let bin = TOP.iter().filter(|t| top < **t).count();
            prob[bin] += p;
            (0..phases).for_each(|k| worth[k][bin] += p * c.worth[from + k][i]);
        }
        for w in worth.iter_mut() {
            w.iter_mut()
                .zip(&prob)
                .filter(|x| *x.1 > 0.0)
                .for_each(|(w, p)| *w /= p);
        }
        for b in (0..prob.len())
            .rev()
            .filter(|b| prob[*b] == 0.0)
            .collect::<Vec<_>>()
        {
            prob.remove(b);
            worth.iter_mut().for_each(|w| {
                w.remove(b);
            });
        }
        let worn = worth[0].iter().filter(|w| **w < 0.0).count();
        prob.insert(worn, 0.0);
        (0..phases).for_each(|k| worth[k].insert(worn, c.worth[from + k][s.set]));
        let rise: Vec<(usize, f64)> = (c.rise[from..].iter().take(phases - 1))
            .map(|r| (r.0.div_ceil(step), 1.0 - (1.0 - r.1).powi(step as i32)))
            .collect();
        let sets = prob.len();
        let (mut phase, mut next, mut value) = (vec![], vec![], vec![]);
        for k in 0..phases {
            let count = rise.get(k).map_or(1, |r| r.0);
            for x in 0..count {
                let layer = phase.len() / sets;
                for s in 0..sets {
                    phase.push(k);
                    value.push(worth[k][s]);
                    let mut ways = vec![];
                    let mut go = |to: usize, q: f64| {
                        let stay: f64 = prob[..=s].iter().sum();
                        ways.push((to * sets + s, q * stay));
                        (s + 1..sets).for_each(|b| ways.push((to * sets + b, q * prob[b])));
                    };
                    match rise.get(k) {
                        None => go(layer, 1.0),
                        Some(_) if x + 1 == count => go(layer + 1, 1.0),
                        Some((_, q)) => {
                            go(layer + count - x, *q);
                            go(layer + 1, 1.0 - q);
                        }
                    }
                    next.push(ways);
                }
            }
        }
        let chain = Chain {
            cost: 0.0,
            rise,
            stop: worth.clone(),
            worth,
            scrolls: vec![],
            prob,
        };
        let slot = Slot {
            chain,
            bin: (0..sets).collect(),
            phase: 1,
            set: worn,
            worn,
            ..s
        };
        Small {
            slot,
            sets,
            phase,
            next,
            worth: value,
            start: worn,
        }
    }

    /// phase from 1, steps since it rose, set
    fn at(&self, state: usize) -> (usize, usize, usize) {
        let k = self.phase[state];
        let first = self.phase.iter().position(|p| *p == k).unwrap() / self.sets;
        (k + 1, state / self.sets - first, state % self.sets)
    }
}

struct Case<'a> {
    slots: Vec<Small>,
    after: &'a Need,
    /// gold of a step with owned cores, and more without
    gold: f64,
    unit: f64,
    /// most steps' worth of cores owned
    most: usize,
}

impl Case<'_> {
    fn cost(&self, n: usize) -> f64 {
        self.gold + if n == 0 { self.unit } else { 0.0 }
    }

    /// Any slot at any time: least gold, and steps it takes, by steps' worth of cores owned.
    fn any(&self, need: f64) -> Vec<(f64, f64)> {
        let count: Vec<usize> = self.slots.iter().map(|s| s.worth.len()).collect();
        let all: usize = count.iter().product();
        let by: Vec<usize> = (0..count.len())
            .map(|k| count[k + 1..].iter().product())
            .collect();
        let part = |i: usize, k: usize| i / by[k] % count[k];
        let stop: Vec<f64> = (0..all)
            .map(|i| {
                let worth: f64 = (0..by.len()).map(|k| self.slots[k].worth[part(i, k)]).sum();
                self.after.at(need - worth)
            })
            .collect();
        let start: usize = (0..by.len()).map(|k| self.slots[k].start * by[k]).sum();
        let mut old: Vec<(f64, f64)> = vec![];
        let mut out = vec![];
        for n in 0..=self.most {
            let mut now = vec![(0.0, 0.0); all];
            for i in (0..all).rev() {
                let mut best = (stop[i], 0.0);
                for k in 0..by.len() {
                    let s = part(i, k);
                    let from = if n == 0 { &now } else { &old };
                    let (mut v, mut steps, mut same) = (self.cost(n), 1.0, 0.0);
                    for &(to, p) in &self.slots[k].next[s] {
                        let j = i + (to - s) * by[k];
                        if n == 0 && j == i {
                            same = p;
                            continue;
                        }
                        v += p * from[j].0;
                        steps += p * from[j].1;
                    }
                    if v < best.0 * (1.0 - same) - 1e-9 {
                        best = (v / (1.0 - same), steps / (1.0 - same));
                    }
                }
                now[i] = best;
            }
            out.push(now[start]);
            old = now;
        }
        out
    }

    /// Slots from `k` on, one after another, by steps' worth of cores owned: the best way, or as `gate.rs` does.
    fn fixed(
        &self,
        k: usize,
        need: f64,
        priced: Option<&Vec<Vec<Need>>>,
        seen: &mut HashMap<(usize, u64), Vec<f64>>,
    ) -> Vec<f64> {
        if k == self.slots.len() || need <= 0.0 {
            return vec![self.after.at(need); self.most + 1];
        }
        let key = (k, need.to_bits());
        if let Some(v) = seen.get(&key) {
            return v.clone();
        }
        let s = &self.slots[k];
        let count = s.worth.len();
        let mut stops: HashMap<u64, Vec<f64>> = HashMap::new();
        for w in &s.worth {
            if !stops.contains_key(&w.to_bits()) {
                stops.insert(w.to_bits(), self.fixed(k + 1, need - w, priced, seen));
            }
        }
        // by part of the market price: value and whether to stop, by state
        let rules: Option<Vec<Vec<(f64, bool)>>> = priced.map(|by| {
            (0..PARTS.len())
                .map(|f| {
                    let mut chain = Slot {
                        chain: copy(&s.slot.chain),
                        bin: vec![],
                        ..s.slot
                    };
                    chain.chain.cost = self.gold + PARTS[f] * self.unit;
                    chain.set_rest(&by[f][k + 1], need);
                    let solved = chain.chain.solve(Keep::Now);
                    (0..count)
                        .map(|i| {
                            let (p, x, set) = s.at(i);
                            (
                                -solved.value(p, x, set),
                                solved.action(p, x, set) == Action::Stop,
                            )
                        })
                        .collect()
                })
                .collect()
        });
        let mut old: Vec<f64> = vec![];
        let mut out = vec![];
        for n in 0..=self.most {
            let mut now = vec![0.0; count];
            for i in (0..count).rev() {
                let stop = stops[&s.worth[i].to_bits()][n];
                let from = if n == 0 { &now } else { &old };
                let (mut v, mut same) = (self.cost(n), 0.0);
                for &(to, p) in &s.next[i] {
                    if n == 0 && to == i {
                        same = p;
                    } else {
                        v += p * from[to];
                    }
                }
                let on = if same < 1.0 {
                    v / (1.0 - same)
                } else {
                    f64::INFINITY
                };
                now[i] = match &rules {
                    None => on.min(stop),
                    Some(r) => {
                        let gold = |f: &usize| r[*f][i].0 - PARTS[*f] * self.unit * n as f64;
                        let f = match n {
                            0 => PARTS.len() - 1,
                            _ => (0..PARTS.len())
                                .max_by(|a, b| gold(a).total_cmp(&gold(b)))
                                .unwrap(),
                        };
                        if r[f][i].1 { stop } else { on }
                    }
                };
            }
            out.push(now[s.start]);
            old = now;
        }
        seen.insert(key, out.clone());
        out
    }

    /// what is to pay before each slot, by part of the market price of a core
    fn priced(&mut self) -> Vec<Vec<Need>> {
        (PARTS.iter())
            .map(|part| {
                let mut by = vec![self.after.clone()];
                for s in self.slots.iter_mut().rev() {
                    s.slot.chain.cost = self.gold + part * self.unit;
                    by.push(s.slot.over(by.last().unwrap()));
                }
                by.reverse();
                by
            })
            .collect()
    }

    /// under any order and any change of plan, by prices of CP and cores, finely
    fn bound(&mut self, sure: &Need, needs: &[f64]) -> Vec<Vec<f64>> {
        let mut best = vec![vec![0.0f64; self.most + 1]; needs.len()];
        for k in 0..120 {
            let g = 2e3 * 5e3f64.powf(k as f64 / 119.0);
            let sure = (sure.0.iter().enumerate())
                .map(|(i, b)| g * i as f64 * STEP - b)
                .fold(0.0, f64::max);
            for part in (0..=20).map(|x| x as f64 / 20.0) {
                let mut saved = sure;
                for s in self.slots.iter_mut() {
                    let c = &mut s.slot.chain;
                    c.cost = self.gold + part * self.unit;
                    for (stop, worth) in c.stop.iter_mut().zip(&c.worth) {
                        stop.iter_mut().zip(worth).for_each(|(s, w)| *s = g * w);
                    }
                    saved += c.solve(Keep::Now).value(1, 0, s.slot.set);
                }
                for (v, need) in best.iter_mut().zip(needs) {
                    for (n, v) in v.iter_mut().enumerate() {
                        *v = v.max(g * need - saved - part * self.unit * n as f64);
                    }
                }
            }
        }
        best
    }
}

/// The hindsight bound (`bound.rs`) with no cores owned, where the answer is known: mean and error.
mod hindsight {
    use super::*;

    /// what is to pay by state at a price of 1% CP
    fn priced(s: &Small, cost: f64, g: f64) -> Vec<f64> {
        let mut v = vec![0.0; s.worth.len()];
        for i in (0..v.len()).rev() {
            let (mut on, mut same) = (cost, 0.0);
            for &(to, p) in &s.next[i] {
                if to == i {
                    same += p;
                } else {
                    on += p * v[to];
                }
            }
            let on = if same < 1.0 {
                on / (1.0 - same)
            } else {
                f64::INFINITY
            };
            v[i] = on.min(-g * s.worth[i]);
        }
        v
    }

    /// one play's luck: by worth reached, the gold paid by then with its luck taken off
    fn walk(s: &Small, cost: f64, v: &[f64], most: f64, rng: &mut StdRng) -> Vec<(f64, f64)> {
        let (mut i, mut paid) = (s.start, 0.0);
        let mut out = vec![(s.worth[i], 0.0)];
        loop {
            let mean: f64 = s.next[i].iter().map(|x| x.1 * v[x.0]).sum();
            let mut x: f64 = rng.random();
            let came = s.next[i].iter().find(|w| {
                x -= w.1;
                x < 0.0
            });
            i = came.unwrap_or(s.next[i].last().unwrap()).0;
            paid += cost + mean - v[i];
            if paid > most {
                return out;
            }
            if s.worth[i] > out.last().unwrap().0 {
                out.push((s.worth[i], paid));
            }
        }
    }

    fn least(slots: &[Vec<(f64, f64)>], need: f64, after: &Need) -> f64 {
        match slots.split_first() {
            None => after.at(need),
            Some((first, rest)) => (first.iter())
                .map(|(worth, paid)| paid + least(rest, need - worth, after))
                .fold(f64::INFINITY, f64::min),
        }
    }

    pub fn bound(case: &Case, need: f64, plays: usize) -> [f64; 2] {
        let cost = case.cost(0);
        let judge = |g: f64, plays: usize, seed: u64| {
            let v: Vec<Vec<f64>> = case.slots.iter().map(|s| priced(s, cost, g)).collect();
            let of = |k: usize| {
                let mut rng = StdRng::seed_from_u64(seed + k as u64);
                let slots = case.slots.iter().zip(&v);
                let all: Vec<_> = slots
                    .map(|(s, v)| walk(s, cost, v, case.after.at(need), &mut rng))
                    .collect();
                least(&all, need, case.after)
            };
            let x: Vec<f64> = (0..plays).map(of).collect();
            let n = plays as f64;
            let mean = x.iter().sum::<f64>() / n;
            let var = x.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
            [mean, (var / n).sqrt()]
        };
        // the price is picked on other luck than it is judged by
        let price = |k: i32| 4e3 * 500f64.powf(k as f64 / 23.0);
        let best = (0..24).max_by(|a, b| {
            let of = |k: i32| judge(price(k), plays / 8, 0)[0];
            of(*a).total_cmp(&of(*b))
        });
        judge(price(best.unwrap()), plays, 1 << 40)
    }
}

fn copy(c: &Chain) -> Chain {
    Chain {
        cost: c.cost,
        rise: c.rise.clone(),
        prob: c.prob.clone(),
        stop: c.stop.clone(),
        worth: c.worth.clone(),
        scrolls: vec![],
    }
}

fn main() {
    let count: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let every: usize = std::env::var("EVERY").map_or(1, |x| x.parse().unwrap());
    let step = [0, 5, 5, 15][count];
    let market = Market::korea();
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let jobs: Vec<(usize, f64, bool)> = (0..accounts.len())
        .flat_map(|a| {
            [0.0, 1e6, 3e6]
                .into_iter()
                .flat_map(move |g| [(a, g, true), (a, g, false)])
        })
        .filter(|j| count < 3 || !j.2)
        .step_by(every)
        .collect();
    jobs.par_iter().for_each(|&(a, grown, treasure)| {
        let account = &accounts[a].character;
        let c = match grown {
            0.0 => account.clone(),
            g => infused(account, &market, g, &mut StdRng::seed_from_u64(a as u64)),
        };
        // states that can't be reached need more than is asked for
        let sure = Sure::new(&c, &market, &Stock::default(), 0, 24.0);
        let less = |n: &Need| Need(n.0.iter().map(|x| x / step as f64).collect(), vec![]);
        let (after, under) = (less(&sure.need), less(&sure.bound));
        let names = match treasure {
            true => &SLOTS[..2],
            false => &["ring1", "earring1", "necklace"][..count],
        };
        let slots: Vec<Small> = (names.iter())
            .map(|n| Small::new(Slot::new(&c, n, &market, false, 2e-4), step))
            .collect();
        let core = [ACCESSORY_CORE, TREASURE_CORE][treasure as usize];
        let mut case = Case {
            slots,
            after: &after,
            gold: GOLD[treasure as usize],
            unit: CORES * market.materials[core],
            most: 600 / step,
        };
        let needs = [0.5, 1.0, 2.0, 4.0];
        let by = case.priced();
        let bound = case.bound(&under, &needs);
        for (need, bound) in needs.iter().zip(bound) {
            let any = case.any(*need);
            let hindsight = hindsight::bound(&case, *need, 1000);
            let order = case.fixed(0, *need, None, &mut HashMap::new());
            let now = case.fixed(0, *need, Some(&by), &mut HashMap::new());
            let planned: Vec<f64> = (0..=case.most)
                .map(|n| {
                    let all = (0..PARTS.len())
                        .map(|f| by[f][0].at(*need) - PARTS[f] * case.unit * n as f64);
                    let all: Vec<f64> = all.collect();
                    match n {
                        0 => all[PARTS.len() - 1],
                        _ => all.into_iter().fold(0.0, f64::max),
                    }
                })
                .collect();
            let gold = |v: &[f64]| -> Vec<f64> {
                v.iter().map(|x| (x * step as f64).round()).collect()
            };
            println!(
                "{}",
                json!({"cp": account.cp, "grown": grown, "treasure": treasure, "slots": case.slots.len(), "need": need,
                    "step": step, "any": gold(&any.iter().map(|x| x.0).collect::<Vec<_>>()),
                    "steps": any.iter().map(|x| (x.1 * 100.0).round() / 100.0).collect::<Vec<_>>(),
                    "fixed": gold(&order), "now": gold(&now), "planned": gold(&planned), "bound": gold(&bound), "hindsight": hindsight.map(|x| x * step as f64)})
            );
        }
    });
}
