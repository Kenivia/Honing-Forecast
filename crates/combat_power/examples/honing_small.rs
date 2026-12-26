//! Three real honing upgrades with owned materials, and purchases for the rest of a target: solved exactly tap by
//! tap (any order, juice or none on each tap, giving up on any of them at any time), against the best fixed plan
//! and against the best fixed plan made again after every upgrade (research/combat-power-gate/README.md,
//! "Middling stocks"). `honing_small > <file>`: json lines.
use hf_cp::accounts::Account;
use hf_cp::character::Character;
use hf_cp::cp::Part;
use hf_cp::gate::{Need, PIECES};
use hf_cp::honing::{FULL, Upgrade};
use hf_cp::purchases;
use hf_cp::system::{Amounts, Market};
use rayon::prelude::*;
use serde_json::json;
use std::collections::HashMap;

const M: usize = 5;

/// chance of every state done at
type Way = Vec<(f64, usize)>;

/// one upgrade: taps without juice, taps with, done; every step goes up in this order
struct Small {
    gain: f64,
    states: Vec<(usize, usize, bool)>,
    used: Vec<[f64; M]>,
    gold: Vec<f64>,
    /// by state, for no juice and all of it: chance, where success and failure lead
    taps: Vec<[Option<(f64, usize, usize)>; 2]>,
    /// ways to finish it from a state: juice on the first tap, then the chance of every state done at
    from: Vec<Vec<(usize, Way)>>,
    /// from the start
    ways: Vec<Way>,
}

impl Small {
    fn new(up: &Upgrade, gain: f64, price: &Amounts) -> Small {
        let rate = up.rate_bp as f64 / 1e4;
        let full = FULL.div_ceil(up.rate_bp);
        let mut states = vec![];
        for done in [false, true] {
            for taps in 0..=full + 1 {
                states.extend((0..=taps).map(|b| (taps - b, b, done)));
            }
        }
        let at = |a: usize, b: usize, done: bool| {
            let i = (a + b) * (a + b + 1) / 2 + b;
            i + if done { states.len() / 2 } else { 0 }
        };
        let used: Vec<[f64; M]> = (states.iter())
            .map(|&(a, b, _)| {
                let mut u = [0.0; M];
                u[up.stone_material] += (a + b) as f64 * up.stone;
                u[2] += (a + b) as f64 * up.fusion;
                u[up.juice_material] += (b * up.juice) as f64;
                u
            })
            .collect();
        let gold = states
            .iter()
            .map(|s| (s.0 + s.1) as f64 * up.gold)
            .collect();
        let taps: Vec<[Option<(f64, usize, usize)>; 2]> = (states.iter())
            .map(|&(a, b, done)| {
                let artisan = a + 2 * b;
                if done || a + b > full {
                    return [None, None];
                }
                if artisan >= full {
                    return [Some((1.0, at(a + 1, b, true), 0)), None];
                }
                [
                    Some((rate, at(a + 1, b, true), at(a + 1, b, false))),
                    Some((2.0 * rate, at(a, b + 1, true), at(a, b + 1, false))),
                ]
            })
            .collect();
        // the best by juice prices from cheap to dear
        let mut from: Vec<Vec<(usize, Way)>> = vec![vec![]; states.len()];
        for scale in [0.0, 0.1, 0.25, 0.5, 0.75, 1.0, 1.5, 3.0, 1e3] {
            let mut p = *price;
            p[up.juice_material] *= scale;
            let tap = up.gold + up.stone * p[up.stone_material] + up.fusion * p[2];
            let juice = up.juice as f64 * p[up.juice_material];
            let mut v = vec![tap; full + 3];
            let mut with = vec![false; full + 3];
            for x in (0..full).rev() {
                let (no, yes) = (
                    tap + (1.0 - rate) * v[x + 1],
                    tap + juice + (1.0 - 2.0 * rate) * v[x + 2],
                );
                (v[x], with[x]) = (no.min(yes), yes < no);
            }
            for (s, all) in from.iter_mut().enumerate() {
                let (mut a, mut b, done) = states[s];
                if done || a + b > full {
                    continue;
                }
                let first = a + 2 * b < full && with[a + 2 * b];
                let (mut left, mut way) = (1.0, vec![]);
                while a + 2 * b < full {
                    let j = with[a + 2 * b];
                    if j {
                        b += 1
                    } else {
                        a += 1
                    }
                    let p = rate * (1 + j as usize) as f64;
                    way.push((left * p, at(a, b, true)));
                    left *= 1.0 - p;
                }
                way.push((left, at(a + 1, b, true)));
                let way = (first as usize, way);
                if !all.contains(&way) {
                    all.push(way);
                }
            }
        }
        let ways = from[0].iter().map(|w| w.1.clone()).collect();
        Small {
            gain,
            states,
            used,
            gold,
            taps,
            from,
            ways,
        }
    }
}

struct Case<'a> {
    ups: &'a [Small; 3],
    bought: &'a Need,
    price: Amounts,
    own: [f64; M],
    need: f64,
}

/// a piece and its juice
type Kept = Option<(usize, usize)>;
type Seen = HashMap<([usize; 3], Kept), f64>;

/// what is done of each: a done state or nothing
type Done = [Option<usize>; 3];

impl Case<'_> {
    /// gold for all used so far
    fn paid(&self, at: &[usize; 3]) -> f64 {
        let mut gold = 0.0;
        for m in 0..M {
            let used: f64 = (0..3).map(|k| self.ups[k].used[at[k]][m]).sum();
            gold += self.price[m] * (used - self.own[m]).max(0.0);
        }
        gold + (0..3).map(|k| self.ups[k].gold[at[k]]).sum::<f64>()
    }

    fn rest(&self, done: impl Fn(usize) -> bool) -> f64 {
        let gain: f64 = (0..3).filter(|k| done(*k)).map(|k| self.ups[k].gain).sum();
        self.bought.at(self.need - gain)
    }

    fn exact(&self) -> f64 {
        let n = self.ups.each_ref().map(|u| u.states.len());
        let mut v = vec![0.0f64; n[0] * n[1] * n[2]];
        let index = |s: &[usize; 3]| (s[0] * n[1] + s[1]) * n[2] + s[2];
        let mut out = 0.0;
        for i in (0..v.len()).rev() {
            let at = [i / n[1] / n[2], i / n[2] % n[1], i % n[2]];
            let mut best = self.paid(&at) + self.rest(|k| self.ups[k].states[at[k]].2);
            for k in 0..3 {
                for (p, yes, no) in self.ups[k].taps[at[k]].iter().flatten() {
                    let mut to = at;
                    to[k] = *yes;
                    let mut gold = p * v[index(&to)];
                    if *p < 1.0 {
                        to[k] = *no;
                        gold += (1.0 - p) * v[index(&to)];
                    }
                    best = best.min(gold);
                }
            }
            v[i] = best;
            out = best;
        }
        out
    }

    /// Whether something owned no longer pays for a tap after this one: the game's streak of taps ends there.
    fn out(&self, at: &[usize; 3], to: &[usize; 3], k: usize) -> bool {
        (0..M).any(|m| {
            let used = |s: &[usize; 3]| (0..3).map(|k| self.ups[k].used[s[k]][m]).sum::<f64>();
            let tap = self.ups[k].used[to[k]][m] - self.ups[k].used[at[k]][m];
            tap > 0.0 && used(to) <= self.own[m] && used(to) + tap > self.own[m]
        })
    }

    /// The best play when a piece is tapped with one setting until it succeeds (`out`: or something owned runs
    /// out), chosen anew only then. `free`: after any tap. Mean gold, and how often the setting is chosen.
    fn streaks(&self, out: bool, free: bool) -> (f64, f64) {
        let n = self.ups.each_ref().map(|u| u.states.len());
        let index = |s: &[usize; 3]| (s[0] * n[1] + s[1]) * n[2] + s[2];
        let size = n[0] * n[1] * n[2];
        // by state: to choose now; and going on with each piece and juice
        let mut v = vec![(0.0f64, 0.0f64, usize::MAX); size];
        let mut on = vec![[(f64::INFINITY, 0.0f64); 6]; size];
        for i in (0..size).rev() {
            let at = [i / n[1] / n[2], i / n[2] % n[1], i % n[2]];
            let stop = self.paid(&at) + self.rest(|k| self.ups[k].states[at[k]].2);
            let mut best = (stop, 0.0, usize::MAX);
            for k in 0..3 {
                for (j, tap) in self.ups[k].taps[at[k]].iter().enumerate() {
                    let Some((p, yes, no)) = tap else { continue };
                    let way = 2 * k + j;
                    let mut to = at;
                    to[k] = *yes;
                    let then = v[index(&to)];
                    let mut go = (p * then.0, p * then.1);
                    if *p < 1.0 {
                        to[k] = *no;
                        let anew = v[index(&to)];
                        // full Artisan's takes no juice
                        let keep = match on[index(&to)][way] {
                            x if x.0 < f64::INFINITY => x,
                            _ => on[index(&to)][2 * k],
                        };
                        let next = if free {
                            (
                                anew.0,
                                anew.1
                                    - (anew.2 == way
                                        || anew.2 == 2 * k && keep == on[index(&to)][2 * k])
                                        as u8 as f64,
                            )
                        } else if out && self.out(&at, &to, k) && anew.0 < keep.0 - 1e-6 {
                            (anew.0, anew.1)
                        } else {
                            keep
                        };
                        go = (go.0 + (1.0 - p) * next.0, go.1 + (1.0 - p) * next.1);
                    }
                    on[i][way] = go;
                    if go.0 < best.0 - 1e-6 {
                        best = (go.0, go.1 + 1.0, way);
                    }
                }
            }
            v[i] = best;
        }
        (v[0].0, v[0].1)
    }

    /// the best fixed plan from here: mean gold in all, and each upgrade's way
    fn plan(&self, done: &Done) -> (f64, [Option<usize>; 3]) {
        let mut best = (f64::INFINITY, [None; 3]);
        let count = |k: usize| {
            if done[k].is_some() {
                1
            } else {
                self.ups[k].ways.len() + 1
            }
        };
        for i in 0..count(0) * count(1) * count(2) {
            let at = [
                i / count(1) / count(2),
                i / count(2) % count(1),
                i % count(2),
            ];
            let way = at.map(|x| x.checked_sub(1));
            let of = |k: usize| -> Vec<(f64, usize)> {
                match (done[k], way[k]) {
                    (Some(s), _) => vec![(1.0, s)],
                    (_, Some(w)) => self.ups[k].ways[w].clone(),
                    _ => vec![(1.0, 0)],
                }
            };
            let all = [of(0), of(1), of(2)];
            let mut gold = self.rest(|k| done[k].is_some() || way[k].is_some());
            // materials add up, so each is followed by itself
            for m in 0..M {
                if self.price[m] == 0.0 {
                    continue;
                }
                for a in &all[0] {
                    let x = self.ups[0].used[a.1][m] - self.own[m];
                    for b in &all[1] {
                        let (x, p) = (x + self.ups[1].used[b.1][m], a.0 * b.0);
                        for c in &all[2] {
                            let over = (x + self.ups[2].used[c.1][m]).max(0.0);
                            gold += p * c.0 * self.price[m] * over;
                        }
                    }
                }
                if gold > best.0 {
                    break;
                }
            }
            for k in 0..3 {
                gold += all[k]
                    .iter()
                    .map(|s| s.0 * self.ups[k].gold[s.1])
                    .sum::<f64>();
            }
            if gold < best.0 {
                best = (gold, way);
            }
        }
        best
    }

    /// The plan made again after every tap, giving up on an upgrade or changing over included.
    /// `streaks`: only no juice or all of it to the end, made again only when the streak ends; `kept` is the one
    /// going on.
    fn tap(&self, at: [usize; 3], streaks: bool, kept: Kept, seen: &mut Seen) -> f64 {
        if let Some(v) = seen.get(&(at, kept)) {
            return *v;
        }
        let ups = self.ups;
        let done: [bool; 3] = std::array::from_fn(|k| ups[k].states[at[k]].2);
        let price = |k: usize, s: usize| {
            ups[k].gold[s]
                + (0..M)
                    .map(|m| ups[k].used[s][m] * self.price[m])
                    .sum::<f64>()
        };
        // giving up on all, to begin with
        let mut best = (self.paid(&at) + self.rest(|k| done[k]), None);
        let count: [usize; 3] = std::array::from_fn(|k| match ups[k].from[at[k]].len() {
            0 => 1,
            n if streaks => n.min(2) + 1,
            n => n + 1,
        });
        let all_ways = if kept.is_some() {
            1
        } else {
            count.iter().product()
        };
        for i in 1..all_ways {
            let way = [
                i / count[1] / count[2],
                i / count[2] % count[1],
                i % count[2],
            ];
            let mut way = way.map(|x: usize| x.checked_sub(1));
            if streaks {
                // all the juice is first, none last
                (0..3)
                    .filter(|k| way[*k] == Some(1))
                    .collect::<Vec<_>>()
                    .iter()
                    .for_each(|&k| way[k] = Some(ups[k].from[at[k]].len() - 1));
            }
            let one = |k: usize| vec![(1.0, at[k])];
            let all: [Way; 3] = std::array::from_fn(|k| {
                way[k].map_or_else(|| one(k), |w| ups[k].from[at[k]][w].1.clone())
            });
            let mut gold = self.rest(|k| done[k] || way[k].is_some());
            for k in 0..3 {
                gold += all[k].iter().map(|s| s.0 * ups[k].gold[s.1]).sum::<f64>();
            }
            for m in 0..M {
                if gold > best.0 {
                    break;
                }
                for a in &all[0] {
                    let x = ups[0].used[a.1][m] - self.own[m];
                    for b in &all[1] {
                        let (x, p) = (x + ups[1].used[b.1][m], a.0 * b.0);
                        for c in &all[2] {
                            let over = (x + ups[2].used[c.1][m]).max(0.0);
                            gold += p * c.0 * self.price[m] * over;
                        }
                    }
                }
            }
            if gold < best.0 - 1e-6 {
                // the one whose cost varies most next
                let spread = |k: usize| {
                    let mean: f64 = all[k].iter().map(|s| s.0 * price(k, s.1)).sum();
                    let off = |s: &(f64, usize)| s.0 * (price(k, s.1) - mean).powi(2);
                    all[k].iter().map(off).sum::<f64>()
                };
                let k = (0..3)
                    .filter(|k| way[*k].is_some())
                    .max_by(|a, b| spread(*a).total_cmp(&spread(*b)))
                    .unwrap();
                best = (gold, Some((k, ups[k].from[at[k]][way[k].unwrap()].0)));
            }
        }
        let gold = match kept.or(best.1) {
            None => best.0,
            Some((k, juice)) => {
                let (p, yes, no) = ups[k].taps[at[k]][juice].or(ups[k].taps[at[k]][0]).unwrap();
                let mut to = at;
                to[k] = yes;
                let mut gold = p * self.tap(to, streaks, None, seen);
                if p < 1.0 {
                    to[k] = no;
                    let kept = (streaks && !self.out(&at, &to, k)).then_some((k, juice));
                    gold += (1.0 - p) * self.tap(to, streaks, kept, seen);
                }
                gold
            }
        };
        seen.insert((at, kept), gold);
        gold
    }

    /// the plan made again after every upgrade; the one whose cost varies most is done first
    fn again(&self, done: Done) -> f64 {
        let (_, ways) = self.plan(&done);
        let spread = |k: usize, w: usize| {
            let way = &self.ups[k].ways[w];
            let gold = |s: usize| {
                let used = self.ups[k].used[s];
                self.ups[k].gold[s] + (0..M).map(|m| used[m] * self.price[m]).sum::<f64>()
            };
            let mean: f64 = way.iter().map(|s| s.0 * gold(s.1)).sum();
            way.iter()
                .map(|s| s.0 * (gold(s.1) - mean).powi(2))
                .sum::<f64>()
        };
        let next = (0..3)
            .filter_map(|k| ways[k].map(|w| (k, w)))
            .max_by(|a, b| spread(a.0, a.1).total_cmp(&spread(b.0, b.1)));
        let Some((k, w)) = next else {
            return self.paid(&done.map(|d| d.unwrap_or(0))) + self.rest(|k| done[k].is_some());
        };
        let each = self.ups[k].ways[w].iter().map(|&(p, s)| {
            let mut then = done;
            then[k] = Some(s);
            p * self.again(then)
        });
        each.sum()
    }
}

fn main() {
    let every: usize = std::env::var("EVERY").map_or(1, |x| x.parse().unwrap());
    let market = Market::korea();
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let jobs: Vec<(usize, [usize; 3])> = (0..accounts.len())
        .flat_map(|a| [[0, 1, 2], [0, 3, 4]].map(|p| (a, p)))
        .collect();
    jobs.par_iter().step_by(every).for_each(|&(a, pieces)| {
        let c = &accounts[a].character;
        let (total, orb) = (c.total(), c.orb());
        let gain = |p: Part| 100.0 * ((total + p).cp(orb) / total.cp(orb)).ln();
        // dearer levels take too many taps to follow
        let ups = pieces.map(|i| {
            let level = c.slots[PIECES[i]].1.min(24);
            let kind = Character::honed(PIECES[i]);
            let level = (0..=level)
                .rev()
                .find(|l| Upgrade::new(kind, *l).rate_bp >= 1200);
            Upgrade::new(kind, level.unwrap())
        });
        let small = ups
            .each_ref()
            .map(|u| Small::new(u, gain(u.part), &market.materials));
        let bought = purchases::frontier(c, &market);
        let bought = Need::of(bought.iter().map(|p| (100.0 * p.gain, p.gold)), 9.0);
        let all: f64 = small.iter().map(|s| s.gain).sum();
        // mean use of all three with half of the juice
        let unit: [f64; M] = std::array::from_fn(|m| {
            let of = |s: &Small| -> f64 {
                let w = &s.ways[s.ways.len() / 2];
                w.iter().map(|x| x.0 * s.used[x.1][m]).sum()
            };
            small.iter().map(of).sum()
        });
        for need in [0.4, 0.8, 1.2] {
            for size in [0.0, 0.25, 0.5, 0.75, 1.0, 1.5, 3.0] {
                let mut case = Case {
                    ups: &small,
                    bought: &bought,
                    price: market.materials,
                    own: unit.map(|u| u * size),
                    need: need * all,
                };
                let (plan, _) = case.plan(&[None; 3]);
                let (exact, again) = (case.exact(), case.again([None; 3]));
                let tap = case.tap([0; 3], false, None, &mut HashMap::new());
                let streak = case.tap([0; 3], true, None, &mut HashMap::new());
                let (free, out, success) = (
                    case.streaks(true, true),
                    case.streaks(true, false),
                    case.streaks(false, false),
                );
                assert!(!exact.is_finite() || (free.0 - exact).abs() < 1e-3 * exact.max(1.0));
                // planned at market prices, then paid with the stock
                let own = case.own;
                case.own = [0.0; M];
                let (_, ways) = case.plan(&[None; 3]);
                case.own = own;
                let mut fixed = case.rest(|k| ways[k].is_some());
                let of = |k: usize| ways[k].map_or(vec![(1.0, 0)], |w| small[k].ways[w].clone());
                for x in of(0) {
                    for y in of(1) {
                        for z in of(2) {
                            fixed += x.0 * y.0 * z.0 * case.paid(&[x.1, y.1, z.1]);
                        }
                    }
                }
                println!(
                    "{}",
                    json!({"cp": c.cp, "pieces": pieces, "need": need, "size": size, "exact": exact,
                        "again": again, "tap": tap, "streak": streak,
                        "best out": out.0, "best success": success.0, "presses": [free.1, out.1, success.1], "plan": plan, "ignored": fixed})
                );
            }
        }
    });
}
