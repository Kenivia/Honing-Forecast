//! Cutting a gem with the later ones in mind (research/experiments/combat power/README.md): `CutRule::One`, and
//! end tables for `World::tables`. A way is one fixed policy for every gem still to come, as sampled finishes and
//! mean cost. A finished gem is worth what the grid holding it reaches by the best way, less what
//! the grid without it does. Nothing here uses rayon (`EndTable`).
use crate::astrogems::cut::{Cutter, gem_at, myopic_table, table_log};
use crate::astrogems::{Gem, pct_per_log};
use crate::{Action, CutRule, EndTable, Policy, State, Uncut, World};
use ahash::AHashMap;
use hf_core::eval::common::mix_hash;

/// samples behind `CutRule::One`'s tables
pub const SAMPLES: usize = 12;
/// plays behind a way's mean cost
const COST_PLAYS: usize = 1000;

#[derive(Clone)]
pub struct Way {
    /// by gem, then sample (None: left raw)
    fins: Vec<Vec<Option<Gem>>>,
    /// %CP, by gem
    cost: Vec<f64>,
}

/// how many ways, and what they are
#[derive(Clone, Copy, Debug)]
pub enum Kind {
    /// every gem cut myopically
    One,
    /// also cut against the others' finishes, those cut at their price and as if gold were free: two
    /// gems worth it only together are not seen otherwise
    Library,
}

fn left(s: &State, n: usize) -> impl Iterator<Item = usize> + '_ {
    (0..n).filter(|g| s.uncut >> g & 1 == 1)
}

/// the uncut gems of `s`, each cut against its table
fn way(
    world: &World,
    s: &State,
    samples: usize,
    free: bool,
    table: &dyn Fn(usize) -> Vec<f64>,
) -> Way {
    let uncut = &world.grid.as_ref().unwrap().uncut;
    let mut out = Way {
        fins: vec![vec![]; uncut.len()],
        cost: vec![0.0; uncut.len()],
    };
    for g in left(s, uncut.len()) {
        let u = &uncut[g];
        let price = if free { 0.0 } else { world.price(g) };
        let t = table(g);
        let mut c = Cutter::new(t, None, u.base, u.rarity, u.sl, price, world.reroll);
        if c.value < world.min_profit * price {
            out.fins[g] = vec![None; samples];
            continue;
        }
        for k in 0..COST_PLAYS.max(samples) {
            let cut = c.play(mix_hash(0x5EED + g as u64, k as u64));
            out.cost[g] += cut.gold * world.price(g) / COST_PLAYS.max(samples) as f64;
            if k < samples {
                out.fins[g].push(cut.gem);
            }
        }
    }
    out
}

/// the grid with sample `k` of every uncut gem but `gem`
fn with(world: &World, s: &State, way: &Way, gem: usize, k: usize) -> [Vec<Gem>; 2] {
    let uncut = &world.grid.as_ref().unwrap().uncut;
    let mut grid = s.grid.clone();
    for j in left(s, uncut.len()).filter(|&j| j != gem) {
        if let Some(f) = way.fins[j][k] {
            grid[uncut[j].side].push(f);
        }
    }
    grid
}

pub fn ways(world: &World, s: &State, kind: Kind, samples: usize) -> Vec<Way> {
    let grid = world.grid.as_ref().unwrap();
    let own = |g: usize| {
        let u = &grid.uncut[g];
        myopic_table(&grid.cores, &s.grid, u.base, u.side)
    };
    let react = |w: &Way, g: usize| {
        let u = &grid.uncut[g];
        let mut out = vec![0.0; 10000];
        for k in 0..samples {
            let t = myopic_table(&grid.cores, &with(world, s, w, g, k), u.base, u.side);
            for (o, x) in out.iter_mut().zip(t) {
                *o += x / samples as f64;
            }
        }
        out
    };
    let one = way(world, s, samples, false, &own);
    match kind {
        Kind::One => vec![one],
        Kind::Library => {
            let free = way(world, s, samples, true, &own);
            vec![
                way(world, s, samples, false, &|g| react(&one, g)),
                way(world, s, samples, false, &|g| react(&free, g)),
                one,
            ]
        }
    }
}

/// the end table of `gem`, and what the others add by the best way if it is left raw
pub fn table(world: &World, s: &State, gem: usize, ways: &[Way]) -> (Vec<f64>, f64) {
    let grid = world.grid.as_ref().unwrap();
    let u = &grid.uncut[gem];
    let (own, log0) = table_log(&grid.cores, &s.grid, u.base, u.side);
    if s.uncut.count_ones() == 1 {
        return (own, 0.0);
    }
    let mut best = vec![f64::NEG_INFINITY; own.len()];
    let mut raw = f64::NEG_INFINITY;
    for w in ways {
        let n = w.fins[left(s, grid.uncut.len()).find(|&j| j != gem).unwrap()].len();
        let cost: f64 = left(s, grid.uncut.len())
            .filter(|&j| j != gem)
            .map(|j| w.cost[j])
            .sum();
        let (mut v, mut r) = (vec![-cost; own.len()], -cost);
        for k in 0..n {
            let (t, log) = table_log(&grid.cores, &with(world, s, w, gem, k), u.base, u.side);
            let gain = pct_per_log(&grid.cores) * (log - log0);
            r += gain / n as f64;
            for (v, x) in v.iter_mut().zip(t) {
                *v += (gain + x) / n as f64;
            }
        }
        raw = raw.max(r);
        for (b, x) in best.iter_mut().zip(v) {
            *b = b.max(x);
        }
    }
    (best.iter().map(|x| x - raw).collect(), raw)
}

/// ways fixed at the start
pub fn fixed_ways(ways: Vec<Way>) -> EndTable {
    Box::new(move |w, s, g| table(w, s, g, &ways).0)
}

/// ways worked out again from every state
pub fn fresh_ways(kind: Kind, samples: usize) -> EndTable {
    Box::new(move |w, s, g| table(w, s, g, &ways(w, s, kind, samples)).0)
}

/// Cuts by `rule`, next the gem with the best value of everything still to cut. `World::gem_control`
/// must be unset or a lookahead table by `ways`: a solve per uncut gem and state.
pub struct NextGem {
    pub rule: CutRule,
    pub ways: Vec<Way>,
}

impl Policy for NextGem {
    fn next(&self, world: &World, s: &State) -> Action {
        let n = world.grid.as_ref().unwrap().uncut.len();
        if s.uncut.count_ones() == 0 {
            return Action::Stop;
        }
        let value = |g: usize| {
            let solved = world.cutter(s, g, self.rule);
            solved.get().unwrap().value + table(world, s, g, &self.ways).1
        };
        let best = match s.uncut.count_ones() {
            1 => s.uncut.trailing_zeros() as usize,
            _ => {
                (left(s, n).map(|g| (value(g), g)))
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap()
                    .1
            }
        };
        Action::Cut(best, self.rule)
    }
}

/// Two gems, exactly: `a`'s end table when `b` is cut next knowing how it came out, less `b`'s value
/// on the grid as it is, per gold price; and that value.
pub fn joint(
    world: &World,
    s: &State,
    a: &Uncut,
    b: &Uncut,
    prices: &[f64],
) -> Vec<(Vec<f64>, f64)> {
    let grid = world.grid.as_ref().unwrap();
    let own = myopic_table(&grid.cores, &s.grid, a.base, a.side);
    let tb = |g: Option<Gem>| {
        let mut x = s.grid.clone();
        x[a.side].extend(g);
        myopic_table(&grid.cores, &x, b.base, b.side)
    };
    let bits = |t: &[f64]| -> Vec<u64> { t.iter().map(|x| (x * 1e10).round() as u64).collect() };
    let mut tabs = vec![tb(None)];
    let mut seen = AHashMap::from([(bits(&tabs[0]), 0usize)]);
    let mut of: AHashMap<Gem, usize> = AHashMap::new();
    let idx: Vec<usize> = (0..own.len())
        .map(|i| {
            let Some(g) = gem_at(a.base, i) else { return 0 };
            *of.entry(g).or_insert_with(|| {
                let t = tb(Some(g));
                *seen.entry(bits(&t)).or_insert_with(|| {
                    tabs.push(t);
                    tabs.len() - 1
                })
            })
        })
        .collect();
    prices
        .iter()
        .map(|&p| {
            let v: Vec<f64> = (tabs.iter())
                .map(|t| {
                    Cutter::new(t.clone(), None, b.base, b.rarity, b.sl, p, world.reroll).value
                })
                .collect();
            let t = (own.iter().zip(&idx)).map(|(x, &i)| x + v[i] - v[0]);
            (t.collect(), v[0])
        })
        .collect()
}
