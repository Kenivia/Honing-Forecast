//! Astrogems under a hard gold budget (research/experiments/combat_power_hard_budget/README.md, "Gems"). Each
//! gem is cut by the one-gem DP at one gold price, its end table taking in the gems still to come as
//! `CutRule::One` does. What changes is the price: what the last gold adds elsewhere, by a curve of
//! the most %CP the gems left (and honing, if it comes after) make of any amount of gold. The curve
//! comes from finishes sampled once, at ten prices, and is made again whenever the grid improves.
//! End tables and curves take the packer's shortcuts (`quick`, `near_gain`) and cuts the solver's
//! (`Cutter::near`); what a finished gem really adds is exact.
//! Every gem costs gold here; roster-bound ones don't compete for it.
//! One gem is one step of `steps`: `next` picks it and its price, `worth` values that, `cut` does it.
use super::Curve;
use crate::astrogems::cut::{Cut, Cutter, near_table};
use crate::astrogems::packer::Pack;
use crate::astrogems::{Core, Gem, Laid, pct_per_log, prune};
use crate::cp::Side;
use crate::{Grid, hash, par_map};
use ahash::AHashMap;
use hf_core::eval::common::mix_hash;
use rand::SeedableRng;
use rand::rngs::SmallRng;
use rand::seq::SliceRandom;
use rayon::prelude::*;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const PRICES: usize = 10;
/// sampled finishes of a gem at a price
const SAMPLES: usize = 12;
/// plays a gem's finishes are picked from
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

/// a grid packed exactly
fn packed(cores: &[Core; 6], grid: &[Vec<Gem>; 2]) -> Pack {
    Pack::new(cores, &[prune(&grid[0]), prune(&grid[1])], 0.0)
}

/// gold per 1% CP of price `k`
pub fn g(k: usize) -> f64 {
    5e4 * 100f64.powf(k as f64 / (PRICES - 1) as f64)
}

/// every gem cut at one price, as samples
#[derive(Clone)]
struct Way {
    /// best first by what a gold spent adds
    order: Vec<usize>,
    /// mean gold; 0: never tapped
    gold: Vec<f64>,
    /// [gem]: `SAMPLES`, then as many on other luck, then 4 times as many on that
    fins: Vec<Vec<Fin>>,
}

/// one sampled finish
#[derive(Clone)]
struct Fin {
    gem: Option<Gem>,
    gold: f64,
    /// %CP to add, so that the samples have the mean the DP knows
    add: f64,
    /// for every payment the gold spent by then, and the share of the worth kept if it stops before it
    pays: Vec<(f64, f64)>,
}

impl Fin {
    /// share of its worth a cut makes of some gold
    fn share(&self, gold: f64) -> f64 {
        (self.pays.iter().find(|p| p.0 > gold)).map_or(1.0, |p| p.1)
    }
}

/// `n` finishes that stand for equal shares of some plays from worst to best, in an order of their
/// own, with the mean worth and gold given
fn picked(plays: &[Trail], n: usize, (worth, gold): (f64, f64), seed: u64) -> Vec<Fin> {
    let mut by: Vec<&Trail> = plays.iter().collect();
    by.sort_by(|(a, _), (b, _)| a.worth.total_cmp(&b.worth).then(a.gold.total_cmp(&b.gold)));
    let mut out: Vec<&Trail> = (0..n)
        .map(|i| {
            let share = &by[i * by.len() / n..(i + 1) * by.len() / n];
            let mean = share.iter().map(|c| c.0.worth).sum::<f64>() / share.len() as f64;
            let off = |c: &Trail| (c.0.worth - mean).abs();
            *(share.iter().min_by(|a, b| off(a).total_cmp(&off(b)))).unwrap()
        })
        .collect();
    out.shuffle(&mut SmallRng::seed_from_u64(seed));
    let sum = |of: &dyn Fn(&Cut) -> f64| out.iter().map(|c| of(&c.0)).sum::<f64>();
    let (all, spent) = (sum(&|c| c.worth), sum(&|c| c.gold));
    let dear = if spent > 0.0 {
        gold * n as f64 / spent
    } else {
        1.0
    };
    // one that was never tapped adds nothing
    let tapped = out.iter().filter(|c| c.0.gold > 0.0).count().max(1);
    let add = (worth * n as f64 - all) / tapped as f64;
    (out.iter())
        .map(|(c, pays)| Fin {
            gem: c.gem,
            gold: c.gold * dear,
            add,
            pays: (pays.iter())
                .map(|&(gold, _, worth)| {
                    let share = if c.worth > 0.0 { worth / c.worth } else { 0.0 };
                    (gold * dear, share.clamp(0.0, 1.0))
                })
                .collect(),
        })
        .collect()
}

#[derive(Clone)]
pub struct Deck {
    pub grid: Grid,
    /// finishes looked at, and the plays a gem's worth is estimated on
    samples: Range<usize>,
    looks: Range<u64>,
    reroll: f64,
    ways: Vec<Way>,
    log0: f64,
    laid0: Laid,
    /// stat totals of the start grid's best layout
    totals0: [u32; 3],
}

/// the gems' side of a state
#[derive(Clone)]
pub struct Bag {
    pub grid: [Vec<Gem>; 2],
    pub uncut: u64,
    /// %CP over the start grid, as if nothing else changed
    pub pct: f64,
    laid: Laid,
    /// stat totals of its best layout
    totals: [u32; 3],
    /// the luck of each gem whose first options were seen
    luck: Vec<Option<u64>>,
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

/// What one thread's plays have worked out: gem tables, plays of a cut with the gem's mean worth less
/// gold, its mean gold, and the worth once its first options are seen,
/// and the gems left cut at each price, as samples.
#[derive(Default)]
pub struct Cuts {
    tables: AHashMap<(u64, u64, usize), Arc<Vec<f64>>>,
    plays: AHashMap<(u64, u64, usize, u64, [u64; 2]), ([f64; 3], Trail)>,
    look: Option<Look>,
    /// cuttings without one gem, for a state: its grid, gems left and gems declined, the gem, samples
    but: Option<((u64, u64, u64, usize, usize), Cuttings)>,
    /// the last gem solved: a step is valued, then made
    solved: Option<(SolvedKey, Cutter)>,
}

/// end table, start effects, gem, price
type SolvedKey = (u64, u64, usize, u64);

impl Cuts {
    /// for a state that doesn't follow the last one
    pub fn forget(&mut self) {
        self.look = None;
        self.but = None;
        // 80 kB each
        if self.tables.len() > 600 {
            self.tables.clear();
            self.plays.clear();
        }
    }
}

/// `cuttings` for a grid, at every price or only around the last one used
struct Look {
    pct: f64,
    last: usize,
    full: bool,
    cuttings: Cuttings,
}

/// how the price of gold is set
pub enum By {
    /// one price, gold per 1% CP (an index of `g`)
    Price(usize),
    /// what the last gold left adds, with what it does outside the gems (concave)
    Curve(Curve),
}

/// plays of a gem to value a step on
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
            points.push((x / way.len() as f64, y / way.len() as f64));
        }
    }
    Curve::hull(points)
}

/// the way at a price, or the next where gold is cheaper
fn way(price: f64) -> usize {
    (0..PRICES).find(|&k| 1.0 / g(k) <= price * 1.0001).unwrap()
}

/// a price (%CP per gold) within the range sampled
pub fn clamp(price: f64) -> f64 {
    price.clamp(1.0 / g(PRICES - 1), 1.0 / g(0))
}

impl Deck {
    /// The gems are sampled twice: cut for the start grid, then for what the first ones make of it.
    pub fn new(grid: Grid, reroll: f64) -> Deck {
        let start = packed(&grid.cores, &grid.start);
        let totals0 = start.totals();
        let tables: Vec<Vec<f64>> = (0..6)
            .into_par_iter()
            .map(|i| near_table(&grid.cores, &grid.start, totals0, i / 2, i % 2))
            .collect();
        let mut out = Deck {
            log0: start.log,
            laid0: start.laid(),
            totals0,
            samples: 0..SAMPLES,
            looks: 0..LOOKS,
            grid,
            reroll,
            ways: vec![],
        };
        out.ways = out.sampled(|_, i| {
            let u = &out.grid.uncut[i];
            tables[u.base * 2 + u.side].clone()
        });
        let bag = out.begin();
        out.ways = out.sampled(|k, i| out.table(&bag, i, k, &mut Cuts::default()).1.to_vec());
        out
    }

    /// every gem cut at every price, by its end table
    fn sampled(&self, table: impl Fn(usize, usize) -> Vec<f64> + Sync) -> Vec<Way> {
        let n = self.grid.uncut.len();
        let items: Vec<(usize, usize)> = (0..PRICES)
            .flat_map(|k| (0..n).map(move |i| (k, i)))
            .collect();
        let tables: Vec<Vec<f64>> = par_map(&items, |&(k, i)| table(k, i));
        // gems of one table and price are solved together
        let mut groups: Vec<Vec<usize>> = vec![];
        for x in 0..items.len() {
            let key = |x: usize| (items[x].0, self.grid.uncut[items[x].1].base, &tables[x]);
            let same = |y: usize| key(x) == key(y);
            match groups.iter_mut().find(|g| same(g[0])) {
                Some(g) => g.push(x),
                None => groups.push(vec![x]),
            }
        }
        let solved = par_map(&groups, |group| {
            let mut cutter: Option<Cutter> = None;
            let one = |&x: &usize| {
                let (k, i) = items[x];
                let u = &self.grid.uncut[i];
                assert!(!u.free);
                let price = 1.0 / g(k);
                let c = match &mut cutter {
                    Some(c) => {
                        c.start(u.rarity, u.sl);
                        c
                    }
                    None => cutter.insert(Cutter::near(
                        tables[x].clone(),
                        u.base,
                        u.rarity,
                        u.sl,
                        price,
                        self.reroll,
                    )),
                };
                let plays: Vec<Trail> = (0..2 * PLAYS as u64)
                    .map(|j| c.trail(mix_hash(0x5EED + i as u64, j)))
                    .collect();
                let mean = (c.value + c.gold * price, c.gold);
                let sets = [(0, SAMPLES), (PLAYS, SAMPLES), (PLAYS, 4 * SAMPLES)];
                let fins = (sets.iter().enumerate()).flat_map(|(s, &(from, n))| {
                    let seed = mix_hash(0xF1 + s as u64, i as u64);
                    picked(&plays[from..from + PLAYS], n, mean, seed)
                });
                (x, (c.value, c.gold, fins.collect::<Vec<Fin>>()))
            };
            group.iter().map(one).collect::<Vec<_>>()
        });
        let mut cut: Vec<_> = solved.into_iter().flatten().collect();
        cut.sort_by_key(|c| c.0);
        let cut: Vec<_> = cut.into_iter().map(|c| c.1).collect();
        (0..PRICES)
            .map(|k| {
                let c = &cut[k * n..(k + 1) * n];
                let mut order: Vec<usize> = (0..n).collect();
                let rate = |i: usize| if c[i].1 > 0.0 { c[i].0 / c[i].1 } else { -1.0 };
                order.sort_by(|&a, &b| rate(b).total_cmp(&rate(a)));
                Way {
                    order,
                    gold: c.iter().map(|x| x.1).collect(),
                    fins: c.iter().map(|x| x.2.clone()).collect(),
                }
            })
            .collect()
    }

    /// the same on other luck, with `times` the samples: 1 or 4
    pub fn again(&self, times: usize) -> Deck {
        let from = if times == 1 { 1 } else { 2 };
        Deck {
            samples: from * SAMPLES..(from + times) * SAMPLES,
            looks: LOOKS..(1 + times as u64) * LOOKS,
            ..self.clone()
        }
    }

    pub fn begin(&self) -> Bag {
        Bag {
            grid: self.grid.start.clone(),
            uncut: (1 << self.grid.uncut.len()) - 1,
            pct: 0.0,
            laid: self.laid0,
            totals: self.totals0,
            luck: vec![None; self.grid.uncut.len()],
            declined: vec![f64::INFINITY; self.grid.uncut.len()],
        }
    }

    /// what the grid has given since the start
    pub fn side(&self, bag: &Bag) -> Side {
        bag.laid.since(&self.laid0)
    }

    /// whether a gem may be worth a look at a price, by the way nearest below it
    fn live(&self, bag: &Bag, k: usize, price: f64, i: usize) -> bool {
        bag.uncut >> i & 1 == 1 && price < AGAIN * bag.declined[i] && self.ways[k].gold[i] > 0.0
    }

    /// what is left of some cuttings, without one more gem, gems adding what they did
    fn runs(&self, cuttings: &Cuttings, bag: &Bag) -> Runs {
        let run = |k: usize, sample: &Vec<(usize, f64, f64)>| {
            let mut out = vec![(0.0, 0.0)];
            for &(i, gold, pct) in sample {
                if self.live(bag, k, 1.0 / g(k), i) {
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

    /// the gems left (but one) cut as the samples at each price have it, each adding to those before
    fn cuttings(&self, bag: &Bag, ks: std::ops::Range<usize>, but: Option<usize>) -> Cuttings {
        let base = packed(&self.grid.cores, &bag.grid);
        let items: Vec<(usize, usize)> = ks
            .clone()
            .flat_map(|k| self.samples.clone().map(move |m| (k, m)))
            .collect();
        let mut all: Vec<Vec<(usize, f64, f64)>> = map(&items, |&(k, m)| {
            let (mut p, mut out) = (base.clone(), vec![]);
            for &i in &self.ways[k].order {
                let Fin { gem, gold, add, .. } = self.ways[k].fins[i][m];
                if Some(i) == but || !self.live(bag, k, 1.0 / g(k), i) || gold == 0.0 {
                    continue;
                }
                let before = p.log;
                if let Some(gem) = gem {
                    p = p.with(gem, self.grid.uncut[i].side);
                }
                out.push((
                    i,
                    gold,
                    pct_per_log(&self.grid.cores) * (p.log - before) + add,
                ));
            }
            out
        });
        let n = self.samples.len();
        ks.map(|k| (k, all.drain(..n).collect())).collect()
    }

    /// what gem `i` finished adds with the others cut as at price `k`, over leaving it raw
    fn table(&self, bag: &Bag, i: usize, k: usize, cuts: &mut Cuts) -> (u64, Arc<Vec<f64>>) {
        let u = &self.grid.uncut[i];
        let way = &self.ways[k];
        let others: Vec<usize> = (0..self.grid.uncut.len())
            .filter(|&j| j != i && bag.uncut >> j & 1 == 1)
            .filter(|&j| {
                way.fins[j][self.samples.clone()]
                    .iter()
                    .any(|f| f.gem.is_some())
            })
            .collect();
        let mask = others.iter().fold(0u64, |a, j| a | 1 << j);
        let key = (hash(&bag.grid), mask, (k * 3 + u.base) * 2 + u.side);
        let id = mix_hash(mix_hash(key.0, key.1), key.2 as u64);
        if let Some(t) = cuts.tables.get(&key) {
            return (id, t.clone());
        }
        let grids: Vec<[Vec<Gem>; 2]> = (self.samples.clone())
            .map(|m| {
                let mut grid = bag.grid.clone();
                for &j in &others {
                    grid[self.grid.uncut[j].side].extend(way.fins[j][m].gem);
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
            near_table(&self.grid.cores, s.0, bag.totals, u.base, u.side)
        });
        let mut out = vec![0.0; 10000];
        for (t, s) in tables.iter().zip(&seen) {
            for (o, x) in out.iter_mut().zip(t) {
                *o += x * s.1 / self.samples.len() as f64;
            }
        }
        let out = Arc::new(out);
        cuts.tables.insert(key, out.clone());
        (id, out)
    }

    /// Brings `cuts.look` up to the grid: every price if asked or nothing is known, else those around
    /// the last one used.
    fn look(&self, bag: &Bag, full: bool, cuts: &mut Cuts) {
        let old = cuts
            .look
            .as_ref()
            .map(|l| (l.pct == bag.pct, l.full, l.last));
        let ks = match old {
            Some((true, done, _)) if done || !full => return,
            Some((_, _, k)) if !full => k.saturating_sub(2)..(k + 3).min(PRICES),
            _ => 0..PRICES,
        };
        cuts.look = Some(Look {
            pct: bag.pct,
            last: old.map_or(0, |o| o.2),
            full: ks.len() == PRICES,
            cuttings: self.cuttings(bag, ks, None),
        });
    }

    /// the most mean %CP the gems left add (but one), by gold
    pub fn rest(&self, bag: &Bag, but: Option<usize>, cuts: &mut Cuts) -> Curve {
        hull(&self.runs(self.without(bag, but, cuts), bag))
    }

    /// The cuttings of the gems left at every price, but one: made again without it, as what the
    /// others add depends on it, while its own worth is what it adds to them.
    fn without<'c>(&self, bag: &Bag, but: Option<usize>, cuts: &'c mut Cuts) -> &'c Cuttings {
        let Some(i) = but else {
            self.look(bag, true, cuts);
            return &cuts.look.as_ref().unwrap().cuttings;
        };
        let declined = bag.declined.iter().fold(0, |a, d| mix_hash(a, d.to_bits()));
        let key = (hash(&bag.grid), bag.uncut, declined, i, self.samples.start);
        if cuts.but.as_ref().is_none_or(|b| b.0 != key) {
            cuts.but = Some((key, self.cuttings(bag, 0..PRICES, but)));
        }
        &cuts.but.as_ref().unwrap().1
    }

    /// The mean %CP the gems left add (but one) by a hard limit on their gold, at the best price: a cut
    /// the gold ends early keeps what the gem is worth by then. `rest` is for prices, this for worth.
    pub fn left(&self, bag: &Bag, but: Option<usize>, cuts: &mut Cuts) -> Curve {
        let cuttings = self.without(bag, but, cuts);
        let left = |k: usize, i: usize| self.live(bag, k, 1.0 / g(k), i);
        let total = |(k, way): &(usize, Vec<Vec<(usize, f64, f64)>>)| {
            let one = |s: &Vec<(usize, f64, f64)>| {
                let all = s.iter().filter(|x| left(*k, x.0));
                all.map(|x| x.1).sum::<f64>()
            };
            way.iter().map(one).fold(0.0, f64::max)
        };
        let most = cuttings.iter().map(total).fold(0.0, f64::max);
        let mut points = vec![(0.0, 0.0)];
        for j in 1..=if most > 0.0 { 60 } else { 0 } {
            let x = most * j as f64 / 60.0;
            let one = |k: usize, m: usize, sample: &[(usize, f64, f64)]| {
                let (mut gold, mut out) = (x, 0.0);
                for &(i, cost, pct) in sample.iter().filter(|s| left(k, s.0)) {
                    if cost > gold {
                        return out
                            + pct * self.ways[k].fins[i][self.samples.start + m].share(gold);
                    }
                    gold -= cost;
                    out += pct;
                }
                out
            };
            let way = |(k, way): &(usize, Vec<Vec<(usize, f64, f64)>>)| {
                let all = way.iter().enumerate().map(|(m, s)| one(*k, m, s));
                all.sum::<f64>() / way.len() as f64
            };
            let y = cuttings.iter().map(way).fold(points[j - 1].1, f64::max);
            points.push((x, y));
        }
        Curve::through(&points)
    }

    /// the gems worth a look at a price, best first
    pub fn top<'a>(&'a self, bag: &'a Bag, price: f64) -> impl Iterator<Item = usize> + 'a {
        let k = way(price);
        let order = self.ways[k].order.iter().copied();
        order.filter(move |&i| self.live(bag, k, price, i))
    }

    /// the next gem and its price, until none is worth it
    pub fn next(&self, bag: &Bag, gold: f64, by: &By, cuts: &mut Cuts) -> Option<(usize, f64)> {
        if gold < 900.0 {
            return None;
        }
        let outside = match by {
            By::Price(k) => return self.top(bag, 1.0 / g(*k)).next().map(|i| (i, 1.0 / g(*k))),
            By::Curve(c) => c,
        };
        let mut full = false;
        loop {
            self.look(bag, full, cuts);
            let look = cuts.look.as_mut().unwrap();
            let all = hull(&self.runs(&look.cuttings, bag));
            let slope = all.join(outside).slope(gold);
            let price = clamp(slope);
            let gem = self.top(bag, price).next();
            if (gem.is_none() || slope == 0.0) && !look.full {
                full = true;
                continue;
            }
            look.last = way(price);
            return gem.map(|i| (i, price));
        }
    }

    /// gem `i` solved at a price, from the cuts' `table`
    fn solve<'c>(
        &self,
        (i, price): (usize, f64),
        (id, table): &(u64, Arc<Vec<f64>>),
        solved: &'c mut Option<(SolvedKey, Cutter)>,
    ) -> &'c mut Cutter {
        let u = &self.grid.uncut[i];
        let key = (*id, hash(&u.sl), i, price.to_bits());
        if solved.as_ref().is_none_or(|s| s.0 != key) {
            let t = table.to_vec();
            let cutter = Cutter::near(t, u.base, u.rarity, u.sl, price, self.reroll);
            *solved = Some((key, cutter));
        }
        &mut solved.as_mut().unwrap().1
    }

    /// mean worth of cutting gem `i` at a price, its %CP and then what `after` makes of the gold left
    /// by how much was spent; luck the DP knows the mean of is taken out
    pub fn worth(
        &self,
        bag: &Bag,
        (i, price): (usize, f64),
        gold: f64,
        after: &dyn Fn(f64) -> f64,
        cuts: &mut Cuts,
    ) -> f64 {
        let table = self.table(bag, i, way(price), cuts);
        let c = self.solve((i, price), &table, &mut cuts.solved);
        let plays: Vec<_> = (self.looks.clone())
            .map(|j| c.trail(mix_hash(0x100C + i as u64, j)))
            .map(|t| (within(&t, gold), t.0))
            .collect();
        let most = plays.iter().map(|p| p.0.2).fold(0.0, f64::max);
        let points: Vec<(f64, f64)> = (0..=if most > 0.0 { 6 } else { 0 })
            .map(|j| most * j as f64 / 6.0)
            .map(|x| (x, after(x)))
            .collect();
        let curve = Curve::through(&points);
        let one = |((_, worth, spent), all): &((_, f64, f64), Cut)| {
            worth + curve.at(*spent) - (all.worth - price * all.gold)
        };
        points[0].1 + c.value + plays.iter().map(one).sum::<f64>() / plays.len() as f64
    }

    /// Cuts gem `i` at a price with up to `gold`. Left without a tap it stays uncut, for a lower
    /// price. `w`: %CP a gold is worth, only to take luck out.
    pub fn cut(
        &self,
        bag: &mut Bag,
        gold: f64,
        (i, price): (usize, f64),
        w: f64,
        seed: u64,
        cuts: &mut Cuts,
    ) -> Cutting {
        let u = &self.grid.uncut[i];
        let table = self.table(bag, i, way(price), cuts);
        let first = bag.luck[i].is_none();
        // options seen are kept, the rest is this play's
        let rest = mix_hash(seed, 1000 + i as u64);
        let luck = [*bag.luck[i].get_or_insert(rest), rest];
        let key = (table.0, hash(&u.sl), i, price.to_bits(), luck);
        let ([value, mean, seen], trail) = (cuts.plays.entry(key))
            .or_insert_with(|| {
                let c = self.solve((i, price), &table, &mut cuts.solved);
                (
                    [c.value, c.gold, c.opening(luck[0])],
                    c.retrail(luck[0], luck[1]),
                )
            })
            .clone();
        let (gem, _, spent) = within(&trail, gold);
        let mut out = Cutting {
            gem,
            gold: spent,
            swap: if first {
                value + (price - w) * mean - (trail.0.worth - w * trail.0.gold)
            } else {
                seen - (trail.0.worth - price * trail.0.gold)
            },
            ..Cutting::default()
        };
        if spent == 0.0 {
            bag.declined[i] = price;
            return out;
        }
        bag.uncut &= !(1 << i);
        if let Some(gem) = gem {
            bag.grid[u.side].push(gem);
            let pack = packed(&self.grid.cores, &bag.grid);
            bag.totals = pack.totals();
            let after = pct_per_log(&self.grid.cores) * (pack.log - self.log0);
            if after > bag.pct + 1e-9 {
                out.pct = after - bag.pct;
                bag.pct = after;
                bag.laid = pack.laid();
            }
        }
        out
    }
}

/// how one cut went
#[derive(Default, Clone, Copy, Debug)]
pub struct Cutting {
    /// None: left raw
    pub gem: Option<Gem>,
    /// %CP added
    pub pct: f64,
    /// the luck the cut's own value predicts, to add
    pub swap: f64,
    pub gold: f64,
}
