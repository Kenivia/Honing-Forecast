//! Astrogems under a hard gold budget (research/combat_power_hard_budget/README.md, "Gems"). Each
//! gem is cut by the one-gem DP at one gold price, its end table taking in the gems still to come as
//! `CutRule::One` does. What changes is the price: what the last gold adds elsewhere, by a curve of
//! the most %CP the gems left (and honing, if it comes after) make of any amount of gold. The curve
//! comes from finishes sampled once, at ten prices, and is made again whenever the grid improves.
//! Every gem costs gold here; roster-bound ones don't compete for it.
use super::Curve;
use crate::astrogems::cut::{Cut, Cutter, myopic_table};
use crate::astrogems::packer::Pack;
use crate::astrogems::{Gem, grid_log, prune};
use crate::{Grid, hash, par_map};
use ahash::AHashMap;
use hf_core::eval::common::mix_hash;
use rayon::prelude::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const PRICES: usize = 10;
/// sampled finishes of a gem at a price
const SAMPLES: usize = 12;
/// plays behind a gem's mean gold
const PLAYS: usize = 200;
/// a gem left raw is looked at again once gold is worth this much less
const AGAIN: f64 = 0.7;

/// whether one play may use every core: not while there are other plays to run
pub static SPARE: AtomicBool = AtomicBool::new(true);

fn map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    if SPARE.load(Ordering::Relaxed) {
        par_map(items, f)
    } else {
        items.iter().map(f).collect()
    }
}

/// gold per 1% CP of price `k`
pub fn g(k: usize) -> f64 {
    5e4 * 100f64.powf(k as f64 / (PRICES - 1) as f64)
}

/// every gem cut at one price against the start grid, as samples
struct Way {
    /// best first by what a gold spent adds
    order: Vec<usize>,
    /// mean gold; 0: never tapped
    gold: Vec<f64>,
    fins: Vec<Vec<(Option<Gem>, f64)>>,
}

pub struct Deck {
    pub grid: Grid,
    reroll: f64,
    ways: Vec<Way>,
    log0: f64,
}

/// the gems' side of a state
#[derive(Clone)]
pub struct Bag {
    pub grid: [Vec<Gem>; 2],
    pub uncut: u64,
    /// bit i: gem i's first options were seen
    seen: u64,
    /// the price each gem was last left raw at
    declined: Vec<f64>,
}

type Trail = (Cut, Vec<(f64, Option<Gem>, f64)>);

/// a cut stopped before the first payment `gold` can't make: the gem, its worth, the gold spent
fn within((cut, pays): &Trail, gold: f64) -> (Option<Gem>, f64, f64) {
    match pays.iter().position(|p| p.0 > gold) {
        None => (cut.gem, cut.worth, cut.gold),
        Some(0) => (None, 0.0, 0.0),
        Some(j) => (pays[j].1, pays[j].2, pays[j - 1].0),
    }
}

/// solved cuts of one thread's plays: gem tables, and plays of a cut with its mean worth and gold
#[derive(Default)]
pub struct Cuts {
    tables: AHashMap<(u64, u64, usize), Arc<Vec<f64>>>,
    plays: AHashMap<(u64, u64, usize, u64, u64), ((f64, f64), Trail)>,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Cutting {
    /// %CP added
    pub pct: f64,
    /// the luck the cuts' own values predict, to add
    pub swap: f64,
    pub gold: f64,
    pub tapped: usize,
    pub curves: usize,
}

/// what a play of the gems goes by
pub enum By<'a> {
    /// one price, gold per 1% CP (an index of `g`)
    Price(usize),
    /// what the last gold left adds, with what it does outside the gems (concave)
    Curve(&'a Curve),
    /// the price whose whole plan (every gem left, then the gold left outside) is best
    Plans(&'a Curve),
    /// either of those prices or leaving the gem for later, the best by plays of this one gem
    /// (concave, as it is)
    Look(&'a Curve, &'a Curve),
}

/// plays of a gem to compare prices on
const LOOKS: u64 = 64;

/// (gem, its gold, %CP it adds) of every gem cut, by price, then sample
type Cuttings = Vec<(usize, Vec<Vec<(usize, f64, f64)>>)>;

/// (gold, %CP) after every gem cut, by price, then sample
type Runs = Vec<(usize, Vec<Vec<(f64, f64)>>)>;

/// %CP of a run stopped at some gold, and the gold it spent
fn stopped(run: &[(f64, f64)], x: f64) -> (f64, f64) {
    let i = run.partition_point(|a| a.0 <= x);
    match run.get(i) {
        None => (run[i - 1].1, run[i - 1].0),
        Some(b) => {
            let a = run[i - 1];
            (a.1 + (x - a.0) / (b.0 - a.0) * (b.1 - a.1), x)
        }
    }
}

/// the most mean %CP by gold, over the prices
fn hull(runs: &Runs) -> Curve {
    let mut points = vec![(0.0, 0.0)];
    for (_, way) in runs {
        let most = (way.iter().map(|r| r.last().unwrap().0)).fold(0.0, f64::max);
        for j in 1..=24 {
            let all = way.iter().map(|r| stopped(r, most * j as f64 / 24.0));
            let (y, x) = all.fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
            points.push((x / SAMPLES as f64, y / SAMPLES as f64));
        }
    }
    Curve::hull(points)
}

/// the best price for every gem left, then `outside` with the gold left, and what they add
fn best(runs: &Runs, outside: &Curve, gold: f64) -> (usize, f64) {
    let value = |way: &Vec<Vec<(f64, f64)>>| {
        let all = way.iter().map(|r| {
            let (y, x) = stopped(r, gold);
            y + outside.at(gold - x)
        });
        all.sum::<f64>() / SAMPLES as f64
    };
    (runs.iter())
        .map(|(k, way)| (*k, value(way)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap()
}

impl Deck {
    pub fn new(grid: Grid, reroll: f64) -> Deck {
        let tables: Vec<Vec<f64>> = (0..6)
            .into_par_iter()
            .map(|i| myopic_table(&grid.cores, &grid.start, i / 2, i % 2))
            .collect();
        let items: Vec<(usize, usize)> = (0..PRICES)
            .flat_map(|k| (0..grid.uncut.len()).map(move |i| (k, i)))
            .collect();
        let cut: Vec<_> = (items.par_iter().with_max_len(1))
            .map(|&(k, i)| {
                let u = &grid.uncut[i];
                assert!(!u.free);
                let table = tables[u.base * 2 + u.side].clone();
                let mut c = Cutter::new(table, None, u.base, u.rarity, u.sl, 1.0 / g(k), reroll);
                let plays: Vec<Cut> = (0..PLAYS as u64)
                    .map(|j| c.play(mix_hash(0x5EED + i as u64, j)))
                    .collect();
                let gold = plays.iter().map(|p| p.gold).sum::<f64>() / PLAYS as f64;
                let fins: Vec<_> = plays[..SAMPLES].iter().map(|p| (p.gem, p.gold)).collect();
                (c.value, gold, fins)
            })
            .collect();
        let ways = (cut.chunks(grid.uncut.len().max(1)))
            .map(|c| {
                let mut order: Vec<usize> = (0..c.len()).collect();
                let rate = |i: usize| if c[i].1 > 0.0 { c[i].0 / c[i].1 } else { -1.0 };
                order.sort_by(|&a, &b| rate(b).total_cmp(&rate(a)));
                Way {
                    order,
                    gold: c.iter().map(|x| x.1).collect(),
                    fins: c.iter().map(|x| x.2.clone()).collect(),
                }
            })
            .collect();
        Deck {
            log0: grid_log(&grid.cores, &grid.start),
            grid,
            reroll,
            ways,
        }
    }

    pub fn begin(&self) -> Bag {
        Bag {
            grid: self.grid.start.clone(),
            uncut: (1 << self.grid.uncut.len()) - 1,
            seen: 0,
            declined: vec![f64::INFINITY; self.grid.uncut.len()],
        }
    }

    pub fn pct(&self, bag: &Bag) -> f64 {
        100.0 * (grid_log(&self.grid.cores, &bag.grid) - self.log0)
    }

    /// whether a gem may be worth a look at a price, by the way nearest below it
    fn live(&self, bag: &Bag, k: usize, price: f64, i: usize) -> bool {
        bag.uncut >> i & 1 == 1 && price < AGAIN * bag.declined[i] && self.ways[k].gold[i] > 0.0
    }

    /// the most mean %CP the gems left add, by gold
    pub fn curve(&self, bag: &Bag) -> Curve {
        hull(&self.runs(&self.cuttings(bag, 0..PRICES), bag, None))
    }

    /// what the gems, then `outside`, are expected to add
    pub fn expect(&self, bag: &Bag, outside: &Curve, gold: f64) -> f64 {
        best(
            &self.runs(&self.cuttings(bag, 0..PRICES), bag, None),
            outside,
            gold,
        )
        .1
    }

    /// what is left of some cuttings, without one more gem, gems adding what they did
    fn runs(&self, cuttings: &Cuttings, bag: &Bag, but: Option<usize>) -> Runs {
        let run = |k: usize, sample: &Vec<(usize, f64, f64)>| {
            let mut out = vec![(0.0, 0.0)];
            for &(i, gold, pct) in sample {
                if Some(i) != but && self.live(bag, k, 1.0 / g(k), i) {
                    let last = out[out.len() - 1];
                    out.push((last.0 + gold, last.1 + pct));
                }
            }
            out
        };
        (cuttings.iter())
            .map(|(k, way)| (*k, way.iter().map(|s| run(*k, s)).collect()))
            .collect()
    }

    /// the gems left cut as the samples at each price have it
    fn cuttings(&self, bag: &Bag, ks: std::ops::Range<usize>) -> Cuttings {
        let base = Pack::new(
            &self.grid.cores,
            &[prune(&bag.grid[0]), prune(&bag.grid[1])],
            0.0,
        );
        let items: Vec<(usize, usize)> = ks
            .clone()
            .flat_map(|k| (0..SAMPLES).map(move |m| (k, m)))
            .collect();
        let mut all: Vec<Vec<(usize, f64, f64)>> = map(&items, |&(k, m)| {
            let (mut p, mut out) = (base.clone(), vec![]);
            for &i in &self.ways[k].order {
                let (gem, gold) = self.ways[k].fins[i][m];
                if !self.live(bag, k, 1.0 / g(k), i) || gold == 0.0 {
                    continue;
                }
                let before = p.log;
                if let Some(gem) = gem {
                    p = p.with(gem, self.grid.uncut[i].side);
                }
                out.push((i, gold, 100.0 * (p.log - before)));
            }
            out
        });
        ks.map(|k| (k, all.drain(..SAMPLES).collect())).collect()
    }

    /// what gem `i` finished adds with the others cut as at price `k`, over leaving it raw
    fn table(&self, bag: &Bag, i: usize, k: usize, cuts: &mut Cuts) -> (u64, Arc<Vec<f64>>) {
        let u = &self.grid.uncut[i];
        let way = &self.ways[k];
        let others: Vec<usize> = (0..self.grid.uncut.len())
            .filter(|&j| j != i && bag.uncut >> j & 1 == 1)
            .filter(|&j| way.fins[j].iter().any(|f| f.0.is_some()))
            .collect();
        let mask = others.iter().fold(0u64, |a, j| a | 1 << j);
        let key = (hash(&bag.grid), mask, (k * 3 + u.base) * 2 + u.side);
        let id = mix_hash(mix_hash(key.0, key.1), key.2 as u64);
        if let Some(t) = cuts.tables.get(&key) {
            return (id, t.clone());
        }
        let grids: Vec<[Vec<Gem>; 2]> = (0..SAMPLES)
            .map(|m| {
                let mut grid = bag.grid.clone();
                for &j in &others {
                    grid[self.grid.uncut[j].side].extend(way.fins[j][m].0);
                }
                grid.map(|g| prune(&g))
            })
            .collect();
        // the same grid again: one table
        let mut seen: Vec<(&[Vec<Gem>; 2], f64)> = vec![];
        for g in &grids {
            match seen.iter_mut().find(|s| s.0 == g) {
                Some(s) => s.1 += 1.0,
                None => seen.push((g, 1.0)),
            }
        }
        let tables = map(&seen, |s| {
            myopic_table(&self.grid.cores, s.0, u.base, u.side)
        });
        let mut out = vec![0.0; 10000];
        for (t, s) in tables.iter().zip(&seen) {
            for (o, x) in out.iter_mut().zip(t) {
                *o += x * s.1 / SAMPLES as f64;
            }
        }
        let out = Arc::new(out);
        cuts.tables.insert(key, out.clone());
        (id, out)
    }

    /// Cuts gems from `bag` with up to `gold`, each at a fixed price, until none is worth it. `worth`:
    /// what gold does besides (concave), only to take luck out.
    pub fn play(
        &self,
        bag: &mut Bag,
        mut gold: f64,
        (by, worth): (&By, &Curve),
        seed: u64,
        cuts: &mut Cuts,
    ) -> Cutting {
        let mut out = Cutting::default();
        let start = self.pct(bag);
        let mut now = start;
        let fixed = matches!(by, By::Price(_));
        // made again when the grid improves; only around the price in use, unless `full`
        let mut cuttings = if fixed {
            vec![]
        } else {
            self.cuttings(bag, 0..PRICES)
        };
        let mut full = true;
        while gold >= 900.0 {
            let runs = self.runs(&cuttings, bag, None);
            // the way at a price, or the next where gold is cheaper
            let way = |price: f64| (0..PRICES).find(|&k| 1.0 / g(k) <= price * 1.0001).unwrap();
            let slope = |c: &Curve| hull(&runs).join(c).slope(gold);
            let clamp = |price: f64| price.clamp(1.0 / g(PRICES - 1), 1.0 / g(0));
            let mut prices = match by {
                By::Price(k) => vec![1.0 / g(*k)],
                By::Curve(c) => vec![slope(c)],
                By::Plans(c) => vec![1.0 / g(best(&runs, c, gold).0)],
                By::Look(c, raw) => vec![slope(c), 1.0 / g(best(&runs, raw, gold).0)],
            };
            prices.dedup_by(|a, b| (clamp(*a) / clamp(*b)).ln().abs() < 0.05);
            let next = prices.iter().find_map(|&p| {
                let (p, k) = (clamp(p), way(clamp(p)));
                let i = (self.ways[k].order.iter()).find(|&&i| self.live(bag, k, p, i));
                i.map(|&i| (i, p, k))
            });
            if (next.is_none() || prices[0] == 0.0) && !full {
                cuttings = self.cuttings(bag, 0..PRICES);
                out.curves += 1;
                full = true;
                continue;
            }
            let Some((i, mut price, k)) = next else {
                break;
            };
            let u = &self.grid.uncut[i];
            let (id, table) = self.table(bag, i, k, cuts);
            let solve = |price: f64| {
                let t = table.to_vec();
                Cutter::new(t, None, u.base, u.rarity, u.sl, price, self.reroll)
            };
            if let By::Look(_, raw) = by {
                let runs = self.runs(&cuttings, bag, Some(i));
                // what the rest makes of the gold left
                let points = (0..=32).map(|j| {
                    let x = gold * j as f64 / 32.0;
                    (x, best(&runs, raw, x).1)
                });
                let points: Vec<(f64, f64)> = points.collect();
                let rest = Curve::through(&points);
                let mut top = rest.at(gold);
                let mut pick = None;
                // not at a price it was left raw at, so that every look ends in a lower one or a cut
                let open = prices.iter().map(|&p| clamp(p));
                let open: Vec<f64> = open.filter(|&p| self.live(bag, way(p), p, i)).collect();
                for &p in &open {
                    let mut c = solve(p);
                    let plays = (0..LOOKS).map(|j| {
                        let t = c.trail(mix_hash(0x100C + i as u64, j));
                        let (_, worth, spent) = within(&t, gold);
                        worth + rest.at(gold - spent)
                    });
                    let v = plays.sum::<f64>() / LOOKS as f64;
                    if v > top {
                        (top, pick) = (v, Some(p));
                    }
                }
                match pick {
                    Some(p) => price = p,
                    None => {
                        bag.declined[i] = open.iter().copied().fold(price, f64::min);
                        continue;
                    }
                }
            }
            let luck = mix_hash(seed, 1000 + i as u64);
            let key = (id, hash(&u.sl), i, price.to_bits(), luck);
            let (mean, trail) = (cuts.plays.entry(key))
                .or_insert_with(|| {
                    let mut c = solve(price);
                    ((c.value + price * c.gold, c.gold), c.trail(luck))
                })
                .clone();
            // a second look at the same gem has the same first draw: its value is no longer the mean
            if bag.seen >> i & 1 == 0 {
                let w = worth.slope(gold);
                out.swap += (mean.0 - w * mean.1) - (trail.0.worth - w * trail.0.gold);
            }
            bag.seen |= 1 << i;
            let (gem, _, spent) = within(&trail, gold);
            gold -= spent;
            out.gold += spent;
            if spent == 0.0 {
                bag.declined[i] = price;
                continue;
            }
            out.tapped += 1;
            bag.uncut &= !(1 << i);
            if let Some(gem) = gem {
                bag.grid[u.side].push(gem);
                let after = self.pct(bag);
                if after > now + 1e-9 {
                    now = after;
                    if !fixed && gold >= 900.0 {
                        let k = way(price);
                        cuttings = self.cuttings(bag, k.saturating_sub(2)..(k + 3).min(PRICES));
                        out.curves += 1;
                        full = false;
                    }
                }
            }
        }
        out.pct = now - start;
        out
    }
}
