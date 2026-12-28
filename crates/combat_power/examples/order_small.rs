//! In which order with owned honing materials, solved exactly (research/combat-power-gate/README.md, "In which order"): two
//! real honing upgrades, one infusion slot and purchases for the rest of a target. Taps with none or all of the juice, several
//! infusions as one step, near sets of lines as one, the phase rising twice at most.
//! `order_small`: json lines, one for an account, a slot, a target and an amount owned. `order_small <runs file>`: gems, the relic
//! and the bracelet with nothing owned.
use hf_cp::accounts::Account;
use hf_cp::character::Character;
use hf_cp::cp::Part;
use hf_cp::gate::*;
use hf_cp::honing::{FULL, Upgrade};
use hf_cp::purchases;
use hf_cp::system::{HONED, Market, Stock};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use serde_json::json;
use std::collections::HashMap;

/// one upgrade: taps without and with juice so far, and whether it is done
struct Honing {
    gain: f64,
    stone: usize,
    states: Vec<(usize, usize, bool)>,
    used: Vec<[f64; HONED]>,
    gold: Vec<f64>,
    /// by state, without juice and with: chance, where success and failure lead
    taps: Vec<[Option<(f64, usize, usize)>; 2]>,
}

impl Honing {
    fn new(up: &Upgrade, gain: f64) -> Honing {
        let rate = up.rate_bp as f64 / 1e4;
        let full = FULL.div_ceil(up.rate_bp);
        let mut states = vec![];
        for done in [false, true] {
            for taps in 0..=full + 1 {
                states.extend((0..=taps).map(|b| (taps - b, b, done)));
            }
        }
        let half = states.len() / 2;
        let at = |a: usize, b: usize, done: bool| {
            (a + b) * (a + b + 1) / 2 + b + if done { half } else { 0 }
        };
        let used = states.iter().map(|&(a, b, _)| {
            let mut u = [0.0; HONED];
            u[up.stone_material] += (a + b) as f64 * up.stone;
            u[2] += (a + b) as f64 * up.fusion;
            u[up.juice_material] += (b * up.juice) as f64;
            u
        });
        let taps = states.iter().map(|&(a, b, done)| {
            if done || a + b > full {
                return [None, None];
            }
            if a + 2 * b >= full {
                return [Some((1.0, at(a + 1, b, true), 0)), None];
            }
            [
                Some((rate, at(a + 1, b, true), at(a + 1, b, false))),
                Some((2.0 * rate, at(a, b + 1, true), at(a, b + 1, false))),
            ]
        });
        Honing {
            gain,
            stone: up.stone_material,
            used: used.collect(),
            gold: states
                .iter()
                .map(|s| (s.0 + s.1) as f64 * up.gold)
                .collect(),
            taps: taps.collect(),
            states,
        }
    }
}

const PHASES: usize = 3;
/// chance of the best sets of a step, from the top
const TOP: [f64; 6] = [0.01, 0.04, 0.1, 0.2, 0.4, 0.7];

/// a slot by steps of so many infusions
struct Infusing {
    cost: f64,
    next: Vec<Vec<(usize, f64)>>,
    worth: Vec<f64>,
    start: usize,
}

impl Infusing {
    fn new(s: &Slot, step: usize) -> Infusing {
        let c = &s.chain;
        let from = s.phase - 1;
        let phases = PHASES.min(c.worth.len() - from);
        let mut order: Vec<usize> = (0..c.prob.len()).collect();
        order.sort_by(|a, b| c.worth[from][*a].total_cmp(&c.worth[from][*b]));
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
        let some: Vec<usize> = (0..prob.len()).filter(|b| prob[*b] > 0.0).collect();
        let mut worth: Vec<Vec<f64>> = (worth.iter())
            .map(|w| some.iter().map(|b| w[*b] / prob[*b]).collect())
            .collect();
        let mut prob: Vec<f64> = some.iter().map(|b| prob[*b]).collect();
        // what is worn has a place of its own
        let worn = worth[0].iter().filter(|w| **w < 0.0).count();
        prob.insert(worn, 0.0);
        (0..phases).for_each(|k| worth[k].insert(worn, c.worth[from + k][s.set]));
        let rise: Vec<(usize, f64)> = (c.rise[from..].iter().take(phases - 1))
            .map(|r| (r.0.div_ceil(step), 1.0 - (1.0 - r.1).powi(step as i32)))
            .collect();
        let sets = prob.len();
        let (mut next, mut value) = (vec![], vec![]);
        for k in 0..phases {
            let count = rise.get(k).map_or(1, |r| r.0);
            for x in 0..count {
                let layer = next.len() / sets;
                for s in 0..sets {
                    value.push(worth[k][s]);
                    let mut ways: Vec<(usize, f64)> = vec![];
                    let mut go = |to: usize, q: f64| {
                        ways.push((to * sets + s, q * prob[..=s].iter().sum::<f64>()));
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
                    ways.retain(|w| w.1 > 0.0);
                    next.push(ways);
                }
            }
        }
        Infusing {
            cost: c.cost * step as f64,
            next,
            worth: value,
            start: worn,
        }
    }

    /// Least gold from every state, leaving at a state costing this.
    fn solve(&self, leave: impl Fn(usize) -> f64) -> Vec<f64> {
        let mut v = vec![0.0; self.worth.len()];
        for i in (0..v.len()).rev() {
            v[i] = leave(i).min(self.on(i, |j| v[j]));
        }
        v
    }

    /// infusing once more, or until something comes of it
    fn on(&self, i: usize, v: impl Fn(usize) -> f64) -> f64 {
        let (mut gold, mut same) = (self.cost, 0.0);
        for &(to, p) in &self.next[i] {
            if to == i {
                same = p;
            } else {
                gold += p * v(to);
            }
        }
        if same < 1.0 {
            gold / (1.0 - same)
        } else {
            f64::INFINITY
        }
    }
}

struct Case<'a> {
    ups: [&'a Honing; 2],
    slot: &'a Infusing,
    bought: &'a Need,
    price: [f64; HONED],
    own: [f64; HONED],
    need: f64,
}

impl Case<'_> {
    fn paid(&self, h: [usize; 2]) -> f64 {
        let gold: f64 = (0..2).map(|k| self.ups[k].gold[h[k]]).sum();
        let used = |m: usize| (0..2).map(|k| self.ups[k].used[h[k]][m]).sum::<f64>();
        gold + (0..HONED)
            .map(|m| self.price[m] * (used(m) - self.own[m]).max(0.0))
            .sum::<f64>()
    }

    fn honed(&self, h: [usize; 2]) -> f64 {
        (0..2)
            .filter(|k| self.ups[*k].states[h[*k]].2)
            .map(|k| self.ups[k].gain)
            .sum()
    }

    fn rest(&self, gain: f64) -> f64 {
        self.bought.at((self.need - gain).max(0.0))
    }

    fn size(&self) -> [usize; 2] {
        self.ups.map(|u| u.states.len())
    }

    /// Least gold by state of both upgrades, leaving honing there costing this in all; only these may be tapped.
    fn hone(
        &self,
        leave: impl Fn([usize; 2]) -> f64,
        may: impl Fn([usize; 2], usize) -> bool,
    ) -> Vec<f64> {
        let [n, m] = self.size();
        let mut v = vec![0.0; n * m];
        for i in (0..n * m).rev() {
            let h = [i / m, i % m];
            v[i] = leave(h).min(self.tap(h, |k| may(h, k), |h| v[h[0] * m + h[1]]));
        }
        v
    }

    fn tap(
        &self,
        h: [usize; 2],
        may: impl Fn(usize) -> bool,
        v: impl Fn([usize; 2]) -> f64,
    ) -> f64 {
        let mut best = f64::INFINITY;
        for k in (0..2).filter(|k| may(*k)) {
            for (p, yes, no) in self.ups[k].taps[h[k]].iter().flatten() {
                let to = |s: usize| {
                    let mut to = h;
                    to[k] = s;
                    v(to)
                };
                let no = if *p < 1.0 { (1.0 - p) * to(*no) } else { 0.0 };
                best = best.min(p * to(*yes) + no);
            }
        }
        best
    }

    /// Any of the three at any time.
    fn free(&self) -> f64 {
        let ([n, m], s) = (self.size(), self.slot.worth.len());
        let mut v = vec![0.0f32; n * m * s];
        for i in (0..n * m).rev() {
            let h = [i / m, i % m];
            let (paid, gave) = (self.paid(h), self.honed(h));
            // a state of the slot at a time
            let mut now = vec![0.0f64; s];
            for j in (0..s).rev() {
                let stop = paid + self.rest(gave + self.slot.worth[j]);
                let tap = self.tap(h, |_| true, |h| v[(h[0] * m + h[1]) * s + j] as f64);
                now[j] = stop.min(tap).min(self.slot.on(j, |j| now[j]));
            }
            for j in 0..s {
                v[i * s + j] = now[j] as f32;
            }
        }
        v[self.slot.start] as f64
    }

    /// By state of honing: infusion from there on, then honing.
    fn infuse_now(&self) -> Vec<f64> {
        let mut by: Vec<Vec<f64>> = vec![];
        let mut place: HashMap<u64, usize> = Default::default();
        let of = |w: &f64| {
            *place.entry(w.to_bits()).or_insert_with(|| {
                by.push(self.hone(|h| self.paid(h) + self.rest(self.honed(h) + w), |_, _| true));
                by.len() - 1
            })
        };
        let place: Vec<usize> = self.slot.worth.iter().map(of).collect();
        (0..by[0].len())
            .map(|i| self.slot.solve(|j| by[place[j]][i])[self.slot.start])
            .collect()
    }

    fn honing_first(&self) -> f64 {
        let by = [0, 1, 2, 3].map(|k| {
            let gave = (0..2)
                .filter(|i| k >> i & 1 == 1)
                .map(|i| self.ups[i].gain)
                .sum::<f64>();
            self.slot.solve(|j| self.rest(gave + self.slot.worth[j]))[self.slot.start]
        });
        let done = |h: [usize; 2]| {
            (0..2)
                .map(|k| (self.ups[k].states[h[k]].2 as usize) << k)
                .sum::<usize>()
        };
        self.hone(|h| self.paid(h) + by[done(h)], |_, _| true)[0]
    }

    /// Free; infusion first; honing first; honing, infusion, honing; the same with an upgrade only begun at first while
    /// owned stones of its kind are left.
    fn all(&self) -> [f64; 5] {
        let m = self.size()[1];
        let then = self.infuse_now();
        let leave = |h: [usize; 2]| then[h[0] * m + h[1]];
        let owned = |h: [usize; 2], k: usize| {
            let up = &self.ups[k];
            h[k] > 0 || self.own[up.stone] > 0.0
        };
        [
            self.free(),
            then[0],
            self.honing_first(),
            self.hone(leave, |_, _| true)[0],
            self.hone(leave, owned)[0],
        ]
    }
}

/// Gems by what buying comes to by steps gained: gold, and chance of each gain in steps.
type Chain = Vec<Option<(f64, Vec<(usize, f64)>)>>;

/// one of three systems with luck
enum One<'a> {
    Gems(&'a Chain),
    Slot(&'a Infusing),
}

impl One<'_> {
    /// least gold from its start for this need, what comes after it costing `then` by need
    fn first(&self, need: f64, then: &mut dyn FnMut(f64) -> f64) -> f64 {
        match self {
            One::Gems(chain) => {
                let n = (need / STEP).ceil().max(0.0) as usize;
                let mut v = vec![0.0; n + 1];
                for x in (0..n).rev() {
                    v[x] = then(need - x as f64 * STEP);
                    if let Some((gold, ways)) = chain.get(x).and_then(|c| c.as_ref()) {
                        let on = ways.iter().map(|(k, p)| p * v[(x + k).min(n)]).sum::<f64>();
                        v[x] = v[x].min(gold + on);
                    }
                }
                v[0]
            }
            One::Slot(slot) => {
                let mut by: HashMap<u64, f64> = Default::default();
                for w in &slot.worth {
                    by.entry(w.to_bits()).or_insert_with(|| then(need - w));
                }
                slot.solve(|j| by[&slot.worth[j].to_bits()])[slot.start]
            }
        }
    }
}

/// Gems, the relic (or seal) and the bracelet, all else after them as planned: free to change over at any time, and one after
/// another in all six orders.
fn three(file: &str) {
    let market = Market::korea();
    let gems = Runs::read(file);
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let every: usize = std::env::var("EVERY").map_or(1, |x| x.parse().unwrap());
    let jobs: Vec<(usize, f64, f64)> = (0..accounts.len())
        .flat_map(|a| [0.0, 1e6, 3e6].map(|g| (a, g)))
        .flat_map(|(a, g)| [1.0, 2.0, 4.0].map(|n| (a, g, n)))
        .step_by(every)
        .collect();
    jobs.par_iter().with_max_len(1).for_each(|&(a, grown, need)| {
        let account = &accounts[a].character;
        let Some(runs) = gems.get(&(account.cp.round() as i64)).filter(|r| !r.by.is_empty()) else {
            return;
        };
        let c = match grown {
            0.0 => account.clone(),
            g => infused(account, &market, g, &mut StdRng::seed_from_u64(a as u64)),
        };
        let sure = Sure::new(&c, &market, &Stock::default(), 0, need);
        let mut own = slots(&c, &market, true);
        let mut rest = sure.need.clone();
        for k in (0..own.len()).rev().filter(|k| *k != 0 && *k != 7) {
            rest = own[k].over(&rest);
        }
        let (relic, bracelet) = (Infusing::new(&own[0], 5), Infusing::new(&own[7], 5));
        let end = (rest.0.len() - 1) as f64 * STEP;
        // a slot never ends worse than it came
        let after = |d: f64| if d <= 0.0 { 0.0 } else { rest.at(d.min(end)) };
        let mut rows = vec![];
        for by in &runs.by {
            let chain: Chain = (by.chain(0).iter())
                .map(|c| {
                    c.as_ref().map(|(gold, p)| {
                        let some = p.iter().enumerate().filter(|w| *w.1 > 0.0);
                        (*gold, some.map(|(k, p)| (k, *p)).collect())
                    })
                })
                .collect();
            let (n, r, b) = ((need / STEP).round() as usize, relic.worth.len(), bracelet.worth.len());
            let mut all: Vec<Vec<f32>> = vec![vec![]; n + 1];
            all[n] = vec![0.0; r * b];
            for x in (0..n).rev() {
                let mut now = vec![0.0f64; r * b];
                let left = need - x as f64 * STEP;
                let buy = chain.get(x).and_then(|c| c.as_ref()).map(|(gold, ways)| {
                    let mut v = vec![*gold as f32; r * b];
                    for (k, p) in ways {
                        (v.iter_mut().zip(&all[(x + k).min(n)])).for_each(|(v, w)| *v += *p as f32 * w);
                    }
                    v
                });
                for i in (0..r).rev() {
                    for j in (0..b).rev() {
                        let stop = after(left - relic.worth[i] - bracelet.worth[j]);
                        let gems = buy.as_ref().map_or(f64::INFINITY, |v| v[i * b + j] as f64);
                        let one = relic.on(i, |i| now[i * b + j]);
                        let two = bracelet.on(j, |j| now[i * b + j]);
                        now[i * b + j] = stop.min(gems).min(one).min(two);
                    }
                }
                all[x] = now.into_iter().map(|v| v as f32).collect();
            }
            let free = all[0][relic.start * b + bracelet.start] as f64;
            let one = [One::Gems(&chain), One::Slot(&relic), One::Slot(&bracelet)];
            let orders = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
            let gold = orders.map(|o| {
                let mut seen: [HashMap<i64, f64>; 2] = Default::default();
                let key = |d: f64| (d * 1e6).round() as i64;
                let [last, middle] = &mut seen;
                let mut third = |d: f64| {
                    if d <= 0.0 {
                        return 0.0;
                    }
                    *last.entry(key(d)).or_insert_with(|| one[o[2]].first(d, &mut |d| after(d)))
                };
                let mut second = |d: f64| {
                    if d <= 0.0 {
                        return 0.0;
                    }
                    *middle.entry(key(d)).or_insert_with(|| one[o[1]].first(d, &mut third))
                };
                one[o[0]].first(need, &mut second)
            });
            rows.push((free, gold));
        }
        // each by the rule for gems that suits it best
        let least = |of: &dyn Fn(&(f64, [f64; 6])) -> f64| rows.iter().map(of).fold(f64::INFINITY, f64::min);
        let gold: [f64; 6] = std::array::from_fn(|i| least(&|r| r.1[i]));
        println!("{}", json!({"cp": account.cp.round(), "grown": grown, "need": need, "free": least(&|r| r.0), "orders": ["grb", "gbr", "rgb", "rbg", "bgr", "brg"], "gold": gold}));
    });
}

fn main() {
    if let Some(file) = std::env::args().nth(1) {
        return three(&file);
    }
    let market = Market::korea();
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let every: usize = std::env::var("EVERY").map_or(1, |x| x.parse().unwrap());
    let jobs: Vec<(usize, &str, f64)> = (0..accounts.len())
        .flat_map(|a| ["relic", "ring1"].map(|s| (a, s)))
        .flat_map(|(a, s)| [0.0, 1e6].map(|g| (a, s, g)))
        .step_by(every)
        .collect();
    jobs.par_iter().with_max_len(1).for_each(|&(a, name, grown)| {
        let account = &accounts[a].character;
        let c = match grown {
            0.0 => account.clone(),
            g => infused(account, &market, g, &mut StdRng::seed_from_u64(a as u64)),
        };
        let gain = |part: Part| 100.0 * ((c.total() + part).cp(c.orb()) / c.total().cp(c.orb())).ln();
        // the weapon and an armour piece, no level under 12% a tap
        let ups = [("weapon", 0), ("helmet", 1)].map(|(piece, _)| {
            let level = c.slots[piece].1.min(14);
            let up = Upgrade::new(Character::honed(piece), (0..=level).rev().find(|l| Upgrade::new(Character::honed(piece), *l).rate_bp >= 1200).unwrap());
            let gain = gain(up.part);
            (Honing::new(&up, gain), up)
        });
        let bought = purchases::frontier(&c, &market);
        let bought = Need::of(bought.iter().map(|p| (100.0 * p.gain, p.gold)), 12.0);
        let slot = Slot::new(&c, name, &market, false, 2e-4);
        let slot = Infusing::new(&slot, if name == "relic" { 6 } else { 8 });
        // what both upgrades take with half the juice
        let mut mean = [0.0; HONED];
        for (_, up) in &ups {
            let step = up.step(&up.plan(0, |_| up.juice / 2));
            for o in &step.outcomes {
                (0..HONED).for_each(|m| mean[m] += o.p * o.used[m]);
            }
        }
        let all = ups[0].0.gain + ups[1].0.gain;
        for part in [0.5, 0.9, 1.4] {
            for own in [0.0, 0.25, 0.5, 1.0, 1.5, 3.0] {
                let case = Case {
                    ups: [&ups[0].0, &ups[1].0],
                    slot: &slot,
                    bought: &bought,
                    price: std::array::from_fn(|m| market.materials[m]),
                    own: mean.map(|x| x * own),
                    need: part * all,
                };
                println!("{}", json!({"cp": account.cp.round(), "slot": name, "grown": grown, "need": case.need, "part": part, "own": own,
                    "states": case.size().iter().product::<usize>() * slot.worth.len(), "gold": case.all().map(|x| x.round())}));
            }
        }
    });
}
