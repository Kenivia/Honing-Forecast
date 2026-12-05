//! Buying players, one-character rosters, at observed prices. Each character carries its gear (weapon and five armour
//! pieces: tier, level, advanced level); its item level follows from it as in the game. Each week an active character
//! moves its T4 pieces that are ready (+20, advanced 40) to Serca as the thorns earned since the launch allow (weapon
//! first), earns its income (scaled by its multiplier; by its 10-ilvl bin), then commits while the q-th percentile of
//! the next commitment's gold cost, after what it owns, fits its tradable gold; a commitment is rolled and paid in full.
//! A commitment is the next k upgrades (one level on one piece) the gear lacks within the current path step, k a share
//! `size` of the step's upgrades (0: one piece, 1: the whole step); `size` is fixed per player by `commit`.
//! Starting gear from the inputs' states; starting stock either guesses (a uniform share of pity, uniform weeks of
//! gold) or the time since the last commitment (uniform up to the weeks the commit rule takes from nothing). Parked
//! characters never hone again: a share at the start by item level, then a weekly drop-out; arrivals at a weekly rate.
//! `full` runs that rule (model c); `paired` replays its commitments with players picked regardless of stock (b), the
//! expected shortfall at the step's mean stock (a) and the expected use with nothing owned (0).
use crate::prep::{Inputs, Pool, Pools, STARTING, Unit, index, labels, units};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde::Deserialize;
use smallvec::SmallVec;
use std::collections::HashMap;

/// thorns a week from the launch, and what moving the weapon and each armour piece to Serca takes
const THORNS: f64 = 50.0;
const THORN_COST: [f64; 2] = [40.0, 15.0];
/// Serca level of a T4 piece at +20..+25 (advanced 40)
const TO_SERCA: [u8; 6] = [11, 12, 13, 14, 16, 18];
/// 10-ilvl bins from 1640 (the last from 1800)
pub const BINS: usize = 17;
/// offset between the pieces of one upgrade drawn from a unit pool
const NEXT: usize = 7919;

#[derive(Deserialize, Clone)]
pub struct Config {
    pub inputs: String,
    pub out: String,
    pub agents: usize,
    pub seed: u64,
    /// (q, share of players)
    pub q_mix: Vec<(f64, f64)>,
    /// (income multiplier, share of players), drawn independently of q
    pub income_mix: Vec<(f64, f64)>,
    pub pool: usize,
    pub check: usize,
    /// commitment size per player: "step" (1), "piece" (0), "q" (its q), "inverse" (1 - q), "uniform" (uniform 0 to 1 in
    /// steps of 0.05, independent of q)
    #[serde(default = "step")]
    pub commit: String,
    /// starting stock and gold: "uniform" (the guesses) or "age" (time since the last commitment)
    #[serde(default = "uniform")]
    pub start_rule: String,
    /// uniform rule: gold uniform from 0 to this many weeks of the player's gold income
    pub start_gold_weeks: f64,
    /// age rule: most weeks, and labels left at 0
    #[serde(default = "age_cap")]
    pub age_cap: f64,
    #[serde(default)]
    pub zero_labels: Vec<String>,
    /// parked at the start: 1 - scale * lostark.bible's active share, the scale below 1730 and from 1730 ...
    #[serde(default)]
    pub active_scale: Option<f64>,
    #[serde(default)]
    pub active_top: Option<f64>,
    /// ... or without it, linear in item level from 1640 to 1730, flat above
    #[serde(default)]
    pub park_1640: f64,
    #[serde(default)]
    pub park_1730: f64,
    /// weekly chance an active character parks
    #[serde(default)]
    pub dropout: f64,
    /// characters arriving each week, as a share of the starting characters
    #[serde(default)]
    pub arrivals: f64,
    /// where arrivals start: unset at 1640, never parked on arrival; else a starting state from this item level up
    /// by the starting shares, parked on arrival like the starting characters
    #[serde(default)]
    pub arrive_from: Option<f64>,
    /// tradable gold income multiplier from 1730 (a main's roster gold)
    #[serde(default = "one")]
    pub top_gold: f64,
    /// every this many characters, holdings at the start of each active week and gold around each commitment
    #[serde(default = "fifty")]
    pub sample_every: usize,
    pub regions: Vec<String>,
}

fn step() -> String {
    "step".into()
}

fn uniform() -> String {
    "uniform".into()
}

fn age_cap() -> f64 {
    52.0
}

fn one() -> f64 {
    1.0
}

fn fifty() -> usize {
    50
}

/// labels whose stock is sampled
pub const HELD: [&str; 9] = [
    "Red",
    "Blue",
    "Leaps",
    "Serca Red",
    "Serca Blue",
    "Serca Leaps",
    "Shards",
    "Fusion",
    "Serca Fusion",
];

#[derive(Clone, Copy)]
pub struct Piece {
    tier: u8,
    level: u8,
    adv: u8,
}

pub type Gear = [Piece; 6];

/// six times the item level, an integer
fn ilvl6(g: &Gear) -> i32 {
    g.iter()
        .map(|p| {
            if p.tier == 0 {
                1590 + 5 * p.level as i32 + p.adv as i32
            } else {
                1675 + 5 * p.level as i32
            }
        })
        .sum()
}

fn bin(g: &Gear) -> usize {
    ((ilvl6(g) - 6 * 1640).max(0) / 60).min(BINS as i32 - 1) as usize
}

fn pieces(u: &Unit) -> std::ops::Range<usize> {
    if u.weapon { 0..1 } else { 1..6 }
}

fn done(p: &Piece, u: &Unit) -> bool {
    p.tier > u.tier
        || (p.tier == u.tier
            && if u.advanced {
                p.adv >= 10 * (u.level + 1)
            } else {
                p.level >= u.level
            })
}

fn upgrade(p: &mut Piece, u: &Unit) {
    if u.advanced {
        p.adv = 10 * (u.level + 1);
    } else {
        p.level = u.level;
    }
}

/// a whole path step, or (step, [(unit, pieces)])
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Commit {
    Step(usize),
    Pairs(usize, SmallVec<[(u16, u8); 8]>),
}

impl Commit {
    pub fn step(&self) -> usize {
        match self {
            Commit::Step(s) | Commit::Pairs(s, _) => *s,
        }
    }
}

/// moves ready T4 pieces to Serca, weapon first, as `budget` thorns allow (pieces already moved paid for theirs)
fn transfer(g: &mut Gear, mut budget: f64) {
    for (p, piece) in g.iter_mut().enumerate() {
        let cost = THORN_COST[(p > 0) as usize];
        if piece.tier == 1 {
            budget -= cost;
        } else if piece.level >= 20 && piece.adv >= 40 && budget >= cost {
            budget -= cost;
            *piece = Piece {
                tier: 1,
                level: TO_SERCA[(piece.level - 20) as usize],
                adv: 0,
            };
        }
    }
}

pub struct World<'a> {
    pub pools: &'a Pools,
    pub units: Vec<Unit>,
    /// units of each step, and its (unit, piece) pairs in honing order (by level, weapon then armour)
    step_units: Vec<std::ops::Range<usize>>,
    order: Vec<Vec<(usize, usize)>>,
    /// gold per unit by week and label, 0 where unpriced (never bought)
    pub prices: Vec<Vec<f64>>,
    /// units a week by week, bin and label: [bound, tradable]; `pre` the week before the window
    pub income: Vec<Vec<Vec<[f64; 2]>>>,
    pub pre: Vec<Vec<[f64; 2]>>,
    pub states: Vec<(Gear, f64, f64, f64)>,
    /// weeks the commit rule takes from nothing, by (starting state, q, income multiplier, size)
    pub ages: HashMap<(usize, u64, u64, u64), f64>,
    pub gold: usize,
    pub labels: usize,
    pub steps: usize,
    pub weeks: usize,
}

fn table(rows: &[HashMap<String, [f64; 2]>], all: &[&str]) -> Vec<Vec<[f64; 2]>> {
    rows.iter()
        .map(|r| {
            all.iter()
                .map(|l| *r.get(*l).unwrap_or(&[0.0, 0.0]))
                .collect()
        })
        .collect()
}

impl<'a> World<'a> {
    pub fn new(inputs: &Inputs, pools: &'a Pools, region: &str) -> Self {
        let all = labels();
        let units = units(inputs);
        let steps = inputs.steps.len();
        let step_units: Vec<_> = (0..steps)
            .map(|s| {
                let a = units.iter().position(|u| u.step == s).unwrap();
                a..a + inputs.steps[s].upgrades.len()
            })
            .collect();
        let order = step_units
            .iter()
            .map(|r| {
                let mut o: Vec<(usize, usize)> = r
                    .clone()
                    .flat_map(|u| pieces(&units[u]).map(move |p| (u, p)))
                    .collect();
                o.sort_by_key(|&(u, p)| (units[u].level, p));
                o
            })
            .collect();
        let states = inputs
            .start_states
            .iter()
            .map(|s| {
                let mut g = [Piece {
                    tier: 0,
                    level: 0,
                    adv: 0,
                }; 6];
                for (p, x) in g.iter_mut().zip(&s.gear) {
                    *p = Piece {
                        tier: x[0],
                        level: x[1],
                        adv: x[2],
                    };
                }
                (g, s.ilvl, s.share, s.active)
            })
            .collect();
        World {
            pools,
            units,
            step_units,
            order,
            prices: inputs.prices[region]
                .iter()
                .map(|p| all.iter().map(|l| *p.get(*l).unwrap_or(&0.0)).collect())
                .collect(),
            income: inputs.income.iter().map(|w| table(w, &all)).collect(),
            pre: table(&inputs.pre_income, &all),
            states,
            ages: HashMap::new(),
            gold: index(&all, "Gold"),
            labels: all.len(),
            steps,
            weeks: inputs.weeks.len(),
        }
    }

    /// the step of the next upgrade the gear lacks (`steps` when the path is done)
    fn step_of(&self, g: &Gear) -> usize {
        (0..self.steps)
            .find(|&s| {
                self.step_units[s]
                    .clone()
                    .any(|u| pieces(&self.units[u]).any(|p| !done(&g[p], &self.units[u])))
            })
            .unwrap_or(self.steps)
    }

    /// the next commitment of a player of a given size, and whether a piece in it still waits for its transfer
    fn next(&self, g: &Gear, size: f64) -> Option<(Commit, bool)> {
        let s = self.step_of(g);
        if s == self.steps {
            return None;
        }
        let n = self.order[s].len();
        let k = ((size * n as f64).round() as usize).max(1);
        let (mut pairs, mut blocked, mut taken): (SmallVec<[(u16, u8); 8]>, bool, usize) =
            (SmallVec::new(), false, 0);
        for &(u, p) in &self.order[s] {
            if taken == k {
                break;
            }
            if done(&g[p], &self.units[u]) {
                continue;
            }
            taken += 1;
            blocked |= g[p].tier < self.units[u].tier;
            match pairs.last_mut() {
                Some(last) if last.0 == u as u16 => last.1 += 1,
                _ => pairs.push((u as u16, 1)),
            }
        }
        Some((
            if taken == n {
                Commit::Step(s)
            } else {
                Commit::Pairs(s, pairs)
            },
            blocked,
        ))
    }

    /// the gear after a commitment: each unit on the first pieces that lack it
    fn apply(&self, g: &mut Gear, c: &Commit) {
        let one = |g: &mut Gear, u: usize, k: usize| {
            let unit = &self.units[u];
            for p in pieces(unit)
                .filter(|&p| !done(&g[p], unit))
                .take(k)
                .collect::<Vec<_>>()
            {
                upgrade(&mut g[p], unit);
            }
        };
        match c {
            Commit::Step(s) => self.step_units[*s].clone().for_each(|u| one(g, u, 5)),
            Commit::Pairs(_, pairs) => pairs
                .iter()
                .for_each(|&(u, k)| one(g, u as usize, k as usize)),
        }
    }

    /// outcome i of a commitment, added to `buf` (units by global label)
    fn fill(&self, w: usize, c: &Commit, i: usize, buf: &mut [f64]) {
        let add = |buf: &mut [f64], pool: &Pool, j: usize| {
            for (&g, &x) in pool.rows.iter().zip(pool.draw(j)) {
                buf[g] += x as f64;
            }
        };
        match c {
            Commit::Step(s) => add(buf, &self.pools.step[w][*s], i),
            Commit::Pairs(_, pairs) => {
                for &(u, k) in pairs {
                    for j in 0..k as usize {
                        add(buf, &self.pools.unit[w][u as usize], i + j * NEXT);
                    }
                }
            }
        }
    }

    /// every upgrade of a commitment at its most taps, by global label
    fn pity(&self, w: usize, c: &Commit) -> Vec<f64> {
        let mut out = vec![0.0; self.labels];
        let mut add = |pool: &Pool, k: f64| {
            for (&g, &x) in pool.rows.iter().zip(&pool.pity) {
                out[g] += x * k;
            }
        };
        match c {
            Commit::Step(s) => add(&self.pools.step[w][*s], 1.0),
            Commit::Pairs(_, pairs) => pairs
                .iter()
                .for_each(|&(u, k)| add(&self.pools.unit[w][u as usize], k as f64)),
        }
        out
    }

    /// expected use of a commitment, by global label
    fn mean_use(&self, w: usize, c: &Commit) -> Vec<f64> {
        let mut out = vec![0.0; self.labels];
        let mut add = |pool: &Pool, k: f64| {
            for (&g, &x) in pool.rows.iter().zip(&pool.mean) {
                out[g] += x * k;
            }
        };
        match c {
            Commit::Step(s) => add(&self.pools.step[w][*s], 1.0),
            Commit::Pairs(_, pairs) => pairs
                .iter()
                .for_each(|&(u, k)| add(&self.pools.unit[w][u as usize], k as f64)),
        }
        out
    }

    /// the first `check` outcomes of a commitment, over the labels it uses
    fn outcomes(&self, cfg: &Config, w: usize, c: &Commit) -> Outcomes {
        let n = cfg.check.min(cfg.pool);
        let mut buf = vec![0.0; self.labels];
        let mut all = Vec::with_capacity(n);
        for i in 0..n {
            buf.fill(0.0);
            self.fill(w, c, i, &mut buf);
            all.push(buf.clone());
        }
        let rows: Vec<usize> = (0..self.labels)
            .filter(|&k| all.iter().any(|d| d[k] > 0.0))
            .collect();
        Outcomes {
            draws: all
                .iter()
                .flat_map(|d| rows.iter().map(|&k| d[k] as f32))
                .collect(),
            rows,
        }
    }

    /// upgrades (one level on one piece) in a commitment
    fn size_of(&self, c: &Commit) -> usize {
        match c {
            Commit::Step(s) => self.order[*s].len(),
            Commit::Pairs(_, pairs) => pairs.iter().map(|p| p.1 as usize).sum(),
        }
    }

    fn tier(&self, c: &Commit) -> usize {
        self.units[self.step_units[c.step()].start].tier as usize
    }

    /// tradable gold income multiplier at an item level
    fn gold_scale(&self, cfg: &Config, g: &Gear) -> f64 {
        if ilvl6(g) >= 6 * 1730 {
            cfg.top_gold
        } else {
            1.0
        }
    }

    /// stock, bound and tradable gold after `weeks` of a starting state's income (the week before the window) from nothing
    fn aged(&self, cfg: &Config, s: usize, income: f64, weeks: f64) -> (Vec<f64>, f64, f64) {
        let all = labels();
        let zero: Vec<usize> = cfg.zero_labels.iter().map(|l| index(&all, l)).collect();
        let g = &self.states[s].0;
        let mut own = vec![0.0; self.labels];
        let (mut bound, mut gold) = (0.0, 0.0);
        for (k, [b, t]) in self.pre[bin(g)].iter().enumerate() {
            if k == self.gold {
                bound = b * income * weeks;
                gold = t * income * weeks * self.gold_scale(cfg, g);
            } else if !zero.contains(&k) {
                own[k] = (b + t) * income * weeks;
            }
        }
        (own, bound, gold)
    }

    /// the age rule's weeks for every starting state (as its first commitment after its transfer), q and multiplier
    pub fn fill_ages(&mut self, cfg: &Config) {
        if cfg.start_rule != "age" {
            return;
        }
        let mut keys = vec![];
        for s in 0..self.states.len() {
            for &(q, _) in &cfg.q_mix {
                for &(m, _) in &cfg.income_mix {
                    for size in sizes(cfg, q) {
                        keys.push((s, q, m, size));
                    }
                }
            }
        }
        let ages: Vec<_> = keys
            .par_iter()
            .map(|&(s, q, m, size)| {
                let mut g = self.states[s].0;
                transfer(&mut g, f64::INFINITY);
                let key = (s, q.to_bits(), m.to_bits(), size.to_bits());
                let Some((c, _)) = self.next(&g, size) else {
                    return (key, 0.0);
                };
                let o = self.outcomes(cfg, 0, &c);
                let ok = |a: f64| {
                    let (own, bound, gold) = self.aged(cfg, s, m, a);
                    passes(self, 0, &o, q, &own, bound, gold)
                };
                let (mut lo, mut hi) = (0.0, cfg.age_cap);
                if !ok(hi) {
                    return (key, hi);
                }
                for _ in 0..14 {
                    let mid = (lo + hi) / 2.0;
                    if ok(mid) { hi = mid } else { lo = mid }
                }
                (key, hi)
            })
            .collect();
        self.ages = ages.into_iter().collect();
    }
}

/// the first outcomes of a commitment over the labels it uses (`draws` rows of `rows.len()`)
pub struct Outcomes {
    rows: Vec<usize>,
    draws: Vec<f32>,
}

/// commitment outcomes already drawn, by (week, commitment)
type Cache = HashMap<(usize, Commit), Outcomes>;

/// the commitment sizes a player of a given q can have
fn sizes(cfg: &Config, q: f64) -> Vec<f64> {
    match cfg.commit.as_str() {
        "step" => vec![1.0],
        "piece" => vec![0.0],
        "q" => vec![q],
        "inverse" => vec![1.0 - q],
        "uniform" => (0..=20).map(|i| i as f64 / 20.0).collect(),
        x => panic!("commit {x}"),
    }
}

pub struct Agent {
    /// the week it appears, and the week it parks for good
    arrive: usize,
    park: usize,
    gear: Gear,
    q: f64,
    /// commitment size, 0 (one piece) to 1 (the whole step)
    size: f64,
    income: f64,
    own: Vec<f64>,
    bound: f64,
    gold: f64,
    rng: StdRng,
}

/// per-character totals of one model
#[derive(Clone)]
pub struct Acc {
    pub bought: Vec<f64>,
    pub spent: Vec<f64>,
    pub commits: Vec<f64>,
    /// upgrades (one level on one piece) committed, by week and step
    pub upgrades: Vec<f64>,
    /// characters (and parked ones) on each step and in each bin at the start of each week
    pub at: Vec<f64>,
    pub parked: Vec<f64>,
    pub bin_at: Vec<f64>,
    pub bin_parked: Vec<f64>,
    /// active characters in each bin at the start of each week, and those of them that commit that week
    pub bin_active: Vec<f64>,
    pub bin_committing: Vec<f64>,
    /// commitments by (week, commitment)
    pub made: HashMap<(usize, Commit), f64>,
    /// sampled characters: (week, character, bin, income multiplier, tradable gold, stock of `HELD`) at the start of
    /// each active week, and (week, character, bin, upgrades, gold before, gold after) for each commitment
    pub held: Vec<(usize, usize, usize, f64, f64, [f64; 9])>,
    pub hones: Vec<(usize, usize, usize, usize, f64, f64)>,
}

impl Acc {
    fn new(world: &World) -> Self {
        Acc {
            bought: vec![0.0; world.weeks * world.labels],
            spent: vec![0.0; world.weeks],
            commits: vec![0.0; world.weeks * world.steps],
            upgrades: vec![0.0; world.weeks * world.steps],
            at: vec![0.0; world.weeks * (world.steps + 1)],
            parked: vec![0.0; world.weeks * (world.steps + 1)],
            bin_at: vec![0.0; world.weeks * BINS],
            bin_parked: vec![0.0; world.weeks * BINS],
            bin_active: vec![0.0; world.weeks * BINS],
            bin_committing: vec![0.0; world.weeks * BINS],
            made: HashMap::new(),
            held: vec![],
            hones: vec![],
        }
    }

    fn vectors(&mut self) -> [&mut Vec<f64>; 10] {
        [
            &mut self.bin_active,
            &mut self.bin_committing,
            &mut self.bought,
            &mut self.spent,
            &mut self.commits,
            &mut self.upgrades,
            &mut self.at,
            &mut self.parked,
            &mut self.bin_at,
            &mut self.bin_parked,
        ]
    }

    fn merge(mut self, mut other: Acc) -> Acc {
        for (a, b) in self.vectors().into_iter().zip(other.vectors()) {
            for (x, y) in a.iter_mut().zip(b.iter()) {
                *x += y;
            }
        }
        self.held.append(&mut other.held);
        self.hones.append(&mut other.hones);
        for (k, v) in other.made {
            *self.made.entry(k).or_default() += v;
        }
        self
    }

    pub fn per_character(mut self, n: usize) -> Acc {
        for v in self.vectors() {
            v.iter_mut().for_each(|x| *x /= n as f64);
        }
        self
    }
}

/// a value from a (value, share) mix
fn pick(rng: &mut StdRng, mix: &[(f64, f64)]) -> f64 {
    let total: f64 = mix.iter().map(|m| m.1).sum();
    let mut r = rng.random::<f64>() * total;
    mix.iter()
        .find(|m| {
            r -= m.1;
            r < 0.0
        })
        .unwrap_or(mix.last().unwrap())
        .0
}

/// the week each character appears: the starting ones, then `arrivals` a week from week 1
pub fn arrivals(world: &World, cfg: &Config) -> Vec<usize> {
    let a = cfg.arrivals * cfg.agents as f64;
    let mut out = vec![0; cfg.agents];
    for w in 1..world.weeks {
        let n = (w as f64 * a).floor() - ((w - 1) as f64 * a).floor();
        out.extend(std::iter::repeat_n(w, n as usize));
    }
    out
}

/// a starting state by the starting shares among those from item level `from`, at quantile u
fn state_at(world: &World, from: f64, u: f64) -> usize {
    let ok = |s: &(Gear, f64, f64, f64)| s.1 >= from;
    let total: f64 = world.states.iter().filter(|s| ok(s)).map(|s| s.2).sum();
    let mut cum = 0.0;
    world
        .states
        .iter()
        .position(|s| {
            if ok(s) {
                cum += s.2 / total;
            }
            ok(s) && u < cum
        })
        .unwrap_or(world.states.len() - 1)
}

/// starting state (arrivals by `arrive_from`), q and income from their mixes, starting stock and gold, parking
fn init(world: &World, cfg: &Config, i: usize, arrive: usize) -> Agent {
    let mut rng = StdRng::seed_from_u64(cfg.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ i as u64);
    let s = match (arrive, cfg.arrive_from) {
        (0, _) => state_at(world, 0.0, (i as f64 + 0.5) / cfg.agents as f64),
        (_, None) => 0,
        (_, Some(from)) => state_at(world, from, rng.random()),
    };
    let q = pick(&mut rng, &cfg.q_mix);
    let income = pick(&mut rng, &cfg.income_mix);
    let options = sizes(cfg, q);
    let size = options[if options.len() > 1 {
        rng.random_range(0..options.len())
    } else {
        0
    }];
    let (gear, il, _, active) = world.states[s];
    let mut agent = Agent {
        arrive,
        park: usize::MAX,
        gear,
        q,
        size,
        income,
        own: vec![0.0; world.labels],
        bound: 0.0,
        gold: 0.0,
        rng,
    };
    if cfg.start_rule == "age" {
        let a = agent.rng.random::<f64>()
            * world.ages[&(s, q.to_bits(), income.to_bits(), size.to_bits())];
        (agent.own, agent.bound, agent.gold) = world.aged(cfg, s, income, a);
    } else {
        let mut g = gear;
        transfer(&mut g, f64::INFINITY);
        if let Some((c, _)) = world.next(&g, size) {
            // red, blue and leaps: one uniform share of the first commitment's pity amount for all three
            let pity = world.pity(arrive, &c);
            let all = labels();
            let share: f64 = agent.rng.random();
            for name in STARTING[world.tier(&c)] {
                let k = index(&all, name);
                agent.own[k] = share * pity[k];
            }
        }
        let weeks = agent.rng.random::<f64>() * cfg.start_gold_weeks * income;
        let [b, t] = world.income[arrive][bin(&gear)][world.gold];
        agent.bound = b * weeks;
        agent.gold = t * weeks * world.gold_scale(cfg, &gear);
    }
    let parked = match cfg.active_scale {
        Some(k) => {
            1.0 - if il >= 1730.0 {
                cfg.active_top.unwrap_or(k)
            } else {
                k
            } * active
        }
        None => {
            cfg.park_1640 + (cfg.park_1730 - cfg.park_1640) * ((il - 1640.0) / 90.0).clamp(0.0, 1.0)
        }
    };
    let u: f64 = agent.rng.random();
    if (arrive == 0 || cfg.arrive_from.is_some()) && agent.rng.random::<f64>() < parked {
        agent.park = arrive;
    } else if cfg.dropout > 0.0 {
        agent.park = arrive + 1 + (u.ln() / (1.0 - cfg.dropout).ln()).floor() as usize;
    }
    agent
}

/// counts the character where it stands; true if it is active this week
fn count(world: &World, agent: &Agent, w: usize, acc: &mut Acc) -> bool {
    if w < agent.arrive {
        return false;
    }
    let (s, b) = (world.step_of(&agent.gear), bin(&agent.gear));
    acc.at[w * (world.steps + 1) + s] += 1.0;
    acc.bin_at[w * BINS + b] += 1.0;
    if w >= agent.park {
        acc.parked[w * (world.steps + 1) + s] += 1.0;
        acc.bin_parked[w * BINS + b] += 1.0;
        return false;
    }
    acc.bin_active[w * BINS + b] += 1.0;
    true
}

/// the week's transfer and income
fn earn(world: &World, cfg: &Config, agent: &mut Agent, w: usize) {
    transfer(&mut agent.gear, THORNS * w as f64);
    let scale = world.gold_scale(cfg, &agent.gear);
    for (k, [b, t]) in world.income[w][bin(&agent.gear)].iter().enumerate() {
        if k == world.gold {
            agent.bound += b * agent.income;
            agent.gold += t * agent.income * scale;
        } else {
            agent.own[k] += (b + t) * agent.income;
        }
    }
}

/// the q-th percentile of a commitment's gold cost after what is owned fits the tradable gold: tap gold past the bound
/// gold, and shortfalls bought
fn passes(
    world: &World,
    w: usize,
    o: &Outcomes,
    q: f64,
    own: &[f64],
    bound: f64,
    gold: f64,
) -> bool {
    let prices = &world.prices[w];
    let mut costs: Vec<f64> = o
        .draws
        .chunks(o.rows.len().max(1))
        .map(|d| {
            o.rows
                .iter()
                .zip(d)
                .map(|(&k, &u)| {
                    let u = u as f64;
                    if k == world.gold {
                        (u - bound).max(0.0)
                    } else {
                        prices[k] * (u - own[k]).max(0.0)
                    }
                })
                .sum()
        })
        .collect();
    let k = ((costs.len() - 1) as f64 * q).round() as usize;
    *costs.select_nth_unstable_by(k, |a, b| a.total_cmp(b)).1 <= gold
}

/// one rolled outcome of a commitment, paid (debt allowed), and the gear moves on
fn play(world: &World, cfg: &Config, agent: &mut Agent, c: &Commit, w: usize, acc: &mut Acc) {
    let mut buf = vec![0.0; world.labels];
    world.fill(w, c, agent.rng.random_range(0..cfg.pool), &mut buf);
    let prices = &world.prices[w];
    for (k, &u) in buf.iter().enumerate() {
        if u == 0.0 {
            continue;
        }
        if k == world.gold {
            let from_bound = u.min(agent.bound);
            agent.bound -= from_bound;
            agent.gold -= u - from_bound;
            continue;
        }
        let take = u.min(agent.own[k]);
        agent.own[k] -= take;
        if prices[k] > 0.0 {
            let short = u - take;
            acc.bought[w * world.labels + k] += short;
            acc.spent[w] += short * prices[k];
            agent.gold -= short * prices[k];
        }
    }
    acc.commits[w * world.steps + c.step()] += 1.0;
    acc.upgrades[w * world.steps + c.step()] += world.size_of(c) as f64;
    *acc.made.entry((w, c.clone())).or_default() += 1.0;
    world.apply(&mut agent.gear, c);
}

/// model c: the q rule; fixed chunks merged in order, so a seed repeats exactly
pub fn full(world: &World, cfg: &Config, arrive: &[usize]) -> Acc {
    let chunks: Vec<Acc> = (0..arrive.len().div_ceil(1000))
        .into_par_iter()
        .map(|chunk| {
            let mut acc = Acc::new(world);
            let mut cache = Cache::new();
            for i in chunk * 1000..((chunk + 1) * 1000).min(arrive.len()) {
                let mut agent = init(world, cfg, i, arrive[i]);
                for w in 0..world.weeks {
                    if !count(world, &agent, w, &mut acc) {
                        continue;
                    }
                    let b = bin(&agent.gear);
                    let sampled = i % cfg.sample_every == 0;
                    if sampled {
                        let own = HELD.map(|l| agent.own[index(&labels(), l)]);
                        acc.held.push((w, i, b, agent.income, agent.gold, own));
                    }
                    earn(world, cfg, &mut agent, w);
                    let mut any = false;
                    while let Some((c, false)) = world.next(&agent.gear, agent.size) {
                        let o = cache
                            .entry((w, c.clone()))
                            .or_insert_with(|| world.outcomes(cfg, w, &c));
                        if !passes(world, w, o, agent.q, &agent.own, agent.bound, agent.gold) {
                            break;
                        }
                        let (before, at) = (agent.gold, bin(&agent.gear));
                        play(world, cfg, &mut agent, &c, w, &mut acc);
                        any = true;
                        if sampled {
                            acc.hones
                                .push((w, i, at, world.size_of(&c), before, agent.gold));
                        }
                    }
                    if any {
                        acc.bin_committing[w * BINS + b] += 1.0;
                    }
                }
            }
            acc
        })
        .collect();
    chunks.into_iter().fold(Acc::new(world), Acc::merge)
}

/// models b, a and 0 on model c's commitments (totals, not per character)
pub fn paired(world: &World, cfg: &Config, arrive: &[usize], c: &Acc) -> [Acc; 3] {
    let mut agents: Vec<Agent> = (0..arrive.len())
        .map(|i| init(world, cfg, i, arrive[i]))
        .collect();
    let mut made: Vec<(&(usize, Commit), &f64)> = c.made.iter().collect();
    made.sort_by(|x, y| x.0.cmp(y.0));
    let mut rng = StdRng::seed_from_u64(cfg.seed ^ 0xB0B);
    let [mut b, mut a, mut zero] = [Acc::new(world), Acc::new(world), Acc::new(world)];
    let mut buf = vec![0.0; world.labels];
    for w in 0..world.weeks {
        let mut on = vec![world.steps; agents.len()];
        for (i, x) in agents.iter_mut().enumerate() {
            if count(world, x, w, &mut b) {
                earn(world, cfg, x, w);
                on[i] = world.step_of(&x.gear);
            }
        }
        // models a and 0: c's commitments at the mean stock of the active players on their step, and with nothing
        let mut mean = vec![vec![0.0; world.labels]; world.steps + 1];
        let mut n_on = vec![0.0f64; world.steps + 1];
        for (i, x) in agents.iter().enumerate() {
            n_on[on[i]] += 1.0;
            for (m, v) in mean[on[i]].iter_mut().zip(&x.own) {
                *m += v;
            }
        }
        for (m, n) in mean.iter_mut().zip(&n_on) {
            m.iter_mut().for_each(|v| *v /= n.max(1.0));
        }
        // model a buys a commitment's share (by expected use) of the whole step's expected shortfall at that mean stock,
        // so its purchases do not depend on how the step is split
        let prices = &world.prices[w];
        let mut short: HashMap<usize, Vec<f64>> = HashMap::new();
        for &(key, &n) in made.iter().filter(|(k, _)| k.0 == w) {
            let (commit, s) = (&key.1, key.1.step());
            let sh = short.entry(s).or_insert_with(|| {
                let mut out = vec![0.0; world.labels];
                for i in 0..cfg.pool {
                    buf.fill(0.0);
                    world.fill(w, &Commit::Step(s), i, &mut buf);
                    for (k, &u) in buf.iter().enumerate() {
                        out[k] += (u - mean[s][k]).max(0.0) / cfg.pool as f64;
                    }
                }
                out
            });
            let (part, whole) = (
                world.mean_use(w, commit),
                world.mean_use(w, &Commit::Step(s)),
            );
            for k in 0..world.labels {
                if part[k] == 0.0 || k == world.gold || prices[k] <= 0.0 {
                    continue;
                }
                let x = n * part[k] / whole[k] * sh[k];
                a.bought[w * world.labels + k] += x;
                a.spent[w] += x * prices[k];
                zero.bought[w * world.labels + k] += n * part[k];
                zero.spent[w] += n * part[k] * prices[k];
            }
        }
        // model b: as many upgrades on each step, in commitments by players picked at random among those on it
        for s in 0..world.steps {
            let n = c.upgrades[w * world.steps + s].round() as usize;
            let mut here: Vec<usize> = (0..agents.len()).filter(|&i| on[i] == s).collect();
            let mut k = 0;
            while k < n && !here.is_empty() {
                let j = rng.random_range(0..here.len());
                let i = here[j];
                match world.next(&agents[i].gear, agents[i].size) {
                    Some((commit, false)) if commit.step() == s => {
                        play(world, cfg, &mut agents[i], &commit, w, &mut b);
                        k += world.size_of(&commit);
                        if world.step_of(&agents[i].gear) != s {
                            here.swap_remove(j);
                        }
                    }
                    _ => {
                        here.swap_remove(j);
                    }
                }
            }
        }
    }
    [b, a, zero]
}
