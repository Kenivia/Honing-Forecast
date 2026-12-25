//! Everything together: the least mean gold to a target. ln CP is close to a sum over systems, so all that a plan
//! needs to know is how much CP is still needed: `Need`, gold by % CP (100 × ln) still to gain, one for every
//! target. Sure upgrades (honing, skill gems, books) make the first (`Sure`); a system of luck turns one into the
//! next (`Slot::over`, `Runs::over`), the last applied being played first.
use crate::astrogems::buy::Stretch;
use crate::character::{ACCESSORIES, ARMOUR, Character, TREASURES};
use crate::cp::Part;
use crate::honing::Upgrade;
use crate::infusion::{Action, CORES, Chain, GOLD, Keep, Owned, SETS};
use crate::luck::Luck;
use crate::parts::{self, Honed};
use crate::purchases::{self, Plan};
use crate::system::{
    ACCESSORY_CORE, Amounts, FUSION, HONED, MATERIALS, Market, Rest, Stock, TREASURE_CORE,
};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;

/// step of `Need` in % CP, and how far it goes
pub const STEP: f64 = 0.02;
pub const FAR: f64 = 9.0;
/// points an owned material's use is followed on
const GRID: usize = 64;

/// how finely the steps of sure upgrades are kept, in % CP
const FINE: f64 = 1e-3;

/// Gold still to pay by % CP still needed, every STEP from 0. Before luck it goes up in steps, some of millions, so
/// for sure upgrades alone it is also kept every FINE, never too low; empty otherwise.
#[derive(Clone, Debug)]
pub struct Need(pub Vec<f64>, pub Vec<f64>);

impl Need {
    pub fn len() -> usize {
        (FAR / STEP).round() as usize + 1
    }

    /// between two steps on the line between them
    pub fn at(&self, need: f64) -> f64 {
        if need <= 0.0 {
            return 0.0;
        }
        if !self.1.is_empty() {
            let i = (need / FINE - 1e-6).ceil() as usize;
            return self.1[i.min(self.1.len() - 1)];
        }
        let x = need / STEP;
        let i = x as usize;
        let last = self.0.len() - 1;
        if i >= last {
            return self.0[last];
        }
        // a hair short costs as much as the first step
        if i == 0 {
            return self.0[1];
        }
        let part = x - i as f64;
        if part < 1e-9 {
            return self.0[i];
        }
        self.0[i] * (1.0 - part) + self.0[i + 1] * part
    }

    /// this much of the other
    fn mixed(&self, o: &Need, part: f64) -> Need {
        let mix = |a: &[f64], b: &[f64]| {
            let line = |(a, b): (&f64, &f64)| {
                if part < 1.0 {
                    a * (1.0 - part) + b * part
                } else {
                    *b
                }
            };
            a.iter().zip(b).map(line).collect()
        };
        Need(mix(&self.0, &o.0), mix(&self.1, &o.1))
    }

    /// from (% CP, gold) of sure sets
    pub fn of(sets: impl Iterator<Item = (f64, f64)>) -> Need {
        let mut v = vec![f64::INFINITY; Need::len()];
        v[0] = 0.0;
        for (gain, gold) in sets {
            let i = ((gain / STEP + 1e-9) as usize).min(v.len() - 1);
            v[i] = v[i].min(gold);
        }
        for i in (1..v.len() - 1).rev() {
            v[i] = v[i].min(v[i + 1]);
        }
        Need(v, vec![])
    }
}

pub const PIECES: [&str; 8] = [
    "weapon", "vambrace", ARMOUR[0], ARMOUR[1], ARMOUR[2], ARMOUR[3], ARMOUR[4], ARMOUR[5],
];
pub type Levels = [u8; 8];

/// an upgrade done the best way at some prices, or several
#[derive(Clone)]
struct Done {
    gold: f64,
    mean: [f64; HONED],
    /// chance of each use short of what is owned, by material with any owned
    short: [Option<Vec<f64>>; HONED],
}

/// a set of honing, done as at prices `at` of `Sure::tried`
#[derive(Clone, Debug)]
pub struct Honing {
    /// % CP
    pub gain: f64,
    pub gold: f64,
    pub levels: Levels,
    pub at: usize,
}

/// % CP that prices are tuned for, and how many near those of the best plan are tried in how many passes
const NEEDS: [f64; 9] = [0.3, 0.7, 1.0, 1.5, 2.0, 3.0, 4.0, 5.5, 8.0];
const NEARBY: usize = 4;
const PASSES: i32 = 5;
/// how far apart in ln prices to plan again by are
const APART: f64 = 0.5;

/// The cheapest sets of sure upgrades with owned stock, by prices tuned to it: a material counted under its
/// market price is as good as partly owned. Every set met is scored at its real mean cost.
pub struct Sure {
    pub need: Need,
    /// no sure plan costs less, replanned after every tap or not
    pub bound: Need,
    /// at market prices, the stock only counted once the set is chosen
    pub blind: Need,
    pub honing: Vec<Honing>,
    pub purchases: Vec<Plan>,
    pub tried: Vec<Amounts>,
}

fn kind(piece: usize) -> Honed {
    Character::honed(PIECES[piece])
}

impl Done {
    fn new(kind: Honed, level: usize, price: &Amounts, stock: &Stock) -> Done {
        let up = Upgrade::new(kind, level);
        let best = up.best(price);
        let step = up.step(&up.plan(0, |a| best.juice(a)));
        let mut done = Done {
            gold: 0.0,
            mean: [0.0; HONED],
            short: Default::default(),
        };
        for o in &step.outcomes {
            done.gold += o.p * o.gold;
            (0..HONED).for_each(|m| done.mean[m] += o.p * o.used[m]);
        }
        for m in 0..HONED {
            if stock.0[m] == 0.0 || done.mean[m] == 0.0 {
                continue;
            }
            let mut p = vec![0.0; GRID + 1];
            for o in &step.outcomes {
                let x = o.used[m] / stock.0[m] * GRID as f64;
                let i = x as usize;
                if i < GRID {
                    p[i] += o.p * (1.0 - x.fract());
                    p[i + 1] += o.p * x.fract();
                }
            }
            p.truncate(GRID);
            done.short[m] = Some(p);
        }
        done
    }

    /// both, one after the other
    fn and(&self, o: &Done) -> Done {
        let short = |m: usize| match (&self.short[m], &o.short[m]) {
            (Some(a), Some(b)) => Some(join_uses(a, b)),
            (a, b) => a.as_ref().or(b.as_ref()).cloned(),
        };
        Done {
            gold: self.gold + o.gold,
            mean: std::array::from_fn(|m| self.mean[m] + o.mean[m]),
            short: std::array::from_fn(short),
        }
    }
}

fn join_uses(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut next = vec![0.0; GRID];
    for (i, x) in a.iter().enumerate().filter(|x| *x.1 > 1e-12) {
        (next[i..].iter_mut().zip(b)).for_each(|(n, q)| *n += x * q);
    }
    next
}

/// chance of each use of a material short of what is owned
fn use_of(all: &[&Done], m: usize) -> Vec<f64> {
    let mut all = all.iter().filter_map(|d| d.short[m].as_ref());
    let Some(first) = all.next() else {
        let mut p = vec![0.0; GRID];
        p[0] = 1.0;
        return p;
    };
    all.fold(first.clone(), |p, d| join_uses(&p, d))
}

/// real mean cost: upgrades are independent, so each material's use is followed by itself up to what is owned
fn real(all: &[&Done], market: &Amounts, stock: &Stock) -> f64 {
    let mut gold: f64 = all.iter().map(|d| d.gold).sum();
    for m in 0..HONED {
        let mean: f64 = all.iter().map(|d| d.mean[m]).sum();
        let p = use_of(all, m);
        let unit = stock.0[m] / GRID as f64;
        let left: f64 = (p.iter().enumerate())
            .map(|(i, p)| p * (GRID - i) as f64 * unit)
            .sum();
        // bought: used less owned, plus what is left over
        gold += market[m] * (mean - stock.0[m] + left);
    }
    gold
}

/// When an upgrade under way is planned again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Within {
    Never,
    /// When the game's streak of taps ends: one setting, no juice or all of it, until it succeeds or something
    /// owned runs out.
    Streak,
    Tap,
}

/// no tap
const NOTHING: [crate::system::Outcome; 1] = [crate::system::Outcome {
    p: 1.0,
    gold: 0.0,
    used: [0.0; MATERIALS.len()],
}];

/// What a set of honing will cost by the stock left when it is begun.
struct Later {
    gold: f64,
    mean: [f64; HONED],
    /// by material with any owned: mean left over from so much, every GRIDth of what is owned now
    over: [Option<Vec<f64>>; HONED],
    stock: Stock,
}

impl Later {
    fn new(all: &[&Done], stock: &Stock) -> Later {
        let over = |m: usize| {
            if stock.0[m] == 0.0 {
                return None;
            }
            let p = use_of(all, m);
            let unit = stock.0[m] / GRID as f64;
            let (mut below, mut over) = (0.0, vec![0.0]);
            for p in &p {
                below += p;
                over.push(over.last().unwrap() + below * unit);
            }
            Some(over)
        };
        Later {
            gold: all.iter().map(|d| d.gold).sum(),
            mean: std::array::from_fn(|m| all.iter().map(|d| d.mean[m]).sum()),
            over: std::array::from_fn(over),
            stock: *stock,
        }
    }

    /// gold for a material's use, and for so much of it first, with this much left
    fn cost(&self, m: usize, left: f64, first: f64) -> f64 {
        let over = match &self.over[m] {
            Some(over) if left > first => {
                let x = ((left - first) / self.stock.0[m] * GRID as f64).min(GRID as f64);
                let i = (x as usize).min(GRID - 1);
                over[i] + (over[i + 1] - over[i]) * (x - i as f64)
            }
            _ => 0.0,
        };
        first + self.mean[m] - left + over
    }

    /// and the gold in all if an upgrade goes one of these ways before it
    fn after(&self, first: &[crate::system::Outcome], left: &Stock, market: &Amounts) -> f64 {
        let of = |o: &crate::system::Outcome| {
            let bought = |m| market[m] * self.cost(m, left.0[m], o.used[m]);
            o.p * (o.gold + (0..HONED).map(bought).sum::<f64>())
        };
        self.gold + first.iter().map(of).sum::<f64>()
    }
}

/// by amplification, all of the most that can matter and over in the last: gold and the set
struct Cheapest {
    amplification: Vec<f64>,
    gold: Vec<f64>,
    levels: Vec<Levels>,
}

impl Cheapest {
    fn new(most: usize) -> Cheapest {
        Cheapest {
            amplification: vec![0.0; most + 1],
            gold: vec![f64::INFINITY; most + 1],
            levels: vec![[0; 8]; most + 1],
        }
    }

    fn add(&mut self, amplification: f64, gold: f64, levels: Levels) {
        let i = (amplification as usize).min(self.gold.len() - 1);
        if gold < self.gold[i] {
            (self.amplification[i], self.gold[i], self.levels[i]) = (amplification, gold, levels);
        }
    }

    /// from the most to the least, those dearer than one that gains more left out
    fn sets(&self) -> Vec<(f64, f64, Levels)> {
        let mut least = f64::INFINITY;
        let mut out = vec![];
        for i in (0..self.gold.len())
            .rev()
            .filter(|i| self.gold[*i].is_finite())
        {
            if self.gold[i] < least {
                least = self.gold[i];
                out.push((self.amplification[i], least, self.levels[i]));
            }
        }
        out
    }
}

/// Honing from some levels on: the whole character then, and the most a set may add.
struct Bench {
    total: Part,
    orb: f64,
    start: Levels,
}

/// everything at one set of prices
struct Table {
    /// by piece, from where it starts to each of its next levels
    done: [Vec<Done>; 8],
    start: Levels,
    /// % CP, gold at these prices, levels
    sets: Vec<(f64, f64, Levels)>,
}

impl Bench {
    fn gain(&self, amplification: f64) -> f64 {
        let part = Part {
            amplification,
            ..Part::default()
        };
        100.0 * ((self.total + part).cp(self.orb) / self.total.cp(self.orb)).ln()
    }

    /// the cheapest sets at these prices up to a gain, exactly, with one piece left alone or none
    fn table(&self, price: &Amounts, stock: &Stock, far: f64, alone: Option<usize>) -> Table {
        let mut one: HashMap<(Honed, usize), Done> = HashMap::new();
        let mut done: [Vec<Done>; 8] = Default::default();
        let most = (0..).find(|a| self.gain(*a as f64) > far).unwrap() as f64;
        let mut sets = vec![(0.0, 0.0, self.start)];
        for i in 0..8 {
            let from = self.start[i] as usize;
            let base = parts::honing(kind(i), from).amplification;
            // a piece may pass the most needed by itself
            let mut next = Cheapest::new(most as usize + 1);
            let mut gold = 0.0;
            for l in from..=25 {
                if l > from {
                    let d = (one.entry((kind(i), l - 1)))
                        .or_insert_with(|| Done::new(kind(i), l - 1, price, stock));
                    gold += d.gold + (0..HONED).map(|m| price[m] * d.mean[m]).sum::<f64>();
                    let all = done[i]
                        .last()
                        .map_or_else(|| d.clone(), |before| before.and(d));
                    done[i].push(all);
                }
                let more = parts::honing(kind(i), l).amplification - base;
                for (amp, paid, levels) in &sets {
                    let mut levels: Levels = *levels;
                    levels[i] = l as u8;
                    next.add(amp + more, paid + gold, levels);
                }
                if more > most || alone == Some(i) {
                    break;
                }
            }
            sets = next.sets();
        }
        let sets = sets.into_iter().map(|(a, g, l)| (self.gain(a), g, l));
        Table {
            done,
            start: self.start,
            sets: sets.collect(),
        }
    }

    fn upgrades(&self, to: &Levels) -> Vec<(Honed, usize)> {
        (0..8)
            .flat_map(|i| (self.start[i] as usize..to[i] as usize).map(move |l| (kind(i), l)))
            .collect()
    }
}

impl Table {
    /// the cheapest set and purchases for this need: index and gold at these prices
    fn best(&self, need: f64, bought: &Need) -> (usize, f64) {
        let gold = |s: &(f64, f64, Levels)| {
            // rounded up: the purchases must really reach it
            let left = ((need - s.0) / STEP - 1e-9).ceil().max(0.0) as usize;
            s.1 + bought.0[left]
        };
        (self.sets.iter().map(gold).enumerate())
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    }

    /// The same for every need, STEP by STEP from 0.
    fn every(&self, bought: &Need) -> Vec<(usize, f64)> {
        let n = Need::len();
        let mut by = vec![(f64::INFINITY, 0); n];
        for (i, s) in self.sets.iter().enumerate() {
            let k = ((s.0 / STEP + 1e-9) as usize).min(n - 1);
            if s.1 < by[k].0 {
                by[k] = (s.1, i);
            }
        }
        let mut best = vec![(0, f64::INFINITY); n];
        for (k, (gold, i)) in by.iter().enumerate().filter(|b| b.1.0.is_finite()) {
            for (b, more) in best[k..].iter_mut().zip(&bought.0) {
                if gold + more < b.1 {
                    *b = (*i, gold + more);
                }
            }
            // what gains more than is needed is enough too
            for b in &mut best[..k] {
                if *gold < b.1 {
                    *b = (*i, *gold);
                }
            }
        }
        best
    }

    /// by piece, all its levels up to these
    fn done(&self, to: &Levels) -> Vec<&Done> {
        (0..8)
            .filter(|i| to[*i] > self.start[*i])
            .map(|i| &self.done[i][(to[i] - self.start[i]) as usize - 1])
            .collect()
    }
}

impl Sure {
    /// `rounds` of tuning for each of a few targets
    pub fn new(c: &Character, market: &Market, stock: &Stock, rounds: usize) -> Sure {
        Sure::more(c, market, stock, rounds, &[])
    }

    /// The same, looking at these prices too: with those of the best plans for a smaller stock, more is never dearer.
    pub fn more(
        c: &Character,
        market: &Market,
        stock: &Stock,
        rounds: usize,
        also: &[Amounts],
    ) -> Sure {
        let bench = Bench {
            total: c.total(),
            orb: c.orb(),
            start: PIECES.map(|p| c.slots[p].1 as u8),
        };
        let purchases = purchases::frontier(c, market);
        let bought = Need::of(purchases.iter().map(|p| (100.0 * p.gain, p.gold)));
        let n = Need::len();
        let mut sure = Sure {
            need: Need(vec![f64::INFINITY; n], vec![]),
            bound: Need(vec![0.0; n], vec![]),
            blind: Need(vec![f64::INFINITY; n], vec![]),
            honing: vec![],
            purchases,
            tried: vec![],
        };
        // one set of prices: the cheapest honing for every need at them, scored; mean use of the plan at each need
        let look = |price: Amounts, sure: &mut Sure| -> Vec<[f64; HONED]> {
            let at = sure.tried.len();
            sure.tried.push(price);
            let table = bench.table(&price, stock, FAR, None);
            let owned: f64 = (0..HONED).map(|m| price[m] * stock.0[m]).sum();
            let mut uses: Vec<[f64; HONED]> = vec![];
            let mut seen: HashMap<usize, [f64; HONED]> = HashMap::new();
            for (j, (best, gold)) in table.every(&bought).into_iter().enumerate() {
                sure.bound.0[j] = sure.bound.0[j].max(gold - owned);
                uses.push(*seen.entry(best).or_insert_with(|| {
                    let s = &table.sets[best];
                    let all = table.done(&s.2);
                    sure.honing.push(Honing {
                        gain: s.0,
                        gold: real(&all, &market.materials, stock),
                        levels: s.2,
                        at,
                    });
                    std::array::from_fn(|m| all.iter().map(|d| d.mean[m]).sum())
                }));
            }
            uses
        };
        let join = |honing: &[Honing]| {
            let mut v = Need(vec![f64::INFINITY; n], vec![]);
            for h in honing {
                for (j, x) in v.0.iter_mut().enumerate() {
                    let left = ((j as f64 * STEP - h.gain) / STEP - 1e-9).ceil().max(0.0) as usize;
                    *x = x.min(h.gold + bought.0[left]);
                }
            }
            v
        };
        let first = look(market.materials, &mut sure);
        sure.blind = join(&sure.honing);
        if stock.0[..HONED].iter().any(|x| *x > 0.0) {
            for need in NEEDS {
                let j = (need / STEP) as usize;
                let mut price = market.materials;
                let mut used = first[j];
                for round in 0..rounds {
                    let by = 1.5 / (1.0 + round as f64 / 3.0);
                    for m in 0..HONED {
                        if stock.0[m] > 0.0 {
                            let over = (used[m] / stock.0[m]).clamp(0.05, 20.0).ln();
                            let p = price[m] * (by * over).clamp(-by, by).exp();
                            price[m] = p.clamp(1e-3 * market.materials[m], market.materials[m]);
                        }
                    }
                    used = look(price, &mut sure)[j];
                }
            }
        }
        for price in also {
            look(*price, &mut sure);
        }
        // Which sets come up jumps about with the prices, so those near the best are tried too, ever nearer, then
        // the best sets changed by a level or two.
        if rounds > 0 && stock.0[..HONED].iter().any(|x| *x > 0.0) {
            let mut rng = StdRng::seed_from_u64(1);
            for pass in 0..PASSES {
                for need in NEEDS {
                    let gold = |h: &&Honing| {
                        let left = ((need - h.gain) / STEP - 1e-9).ceil().max(0.0) as usize;
                        h.gold + bought.0[left]
                    };
                    let best = sure
                        .honing
                        .iter()
                        .min_by(|a, b| gold(a).total_cmp(&gold(b)));
                    let price = sure.tried[best.unwrap().at];
                    let wide = 0.5f64.powi(pass);
                    for _ in 0..NEARBY {
                        let near = std::array::from_fn(|m| match m < HONED && stock.0[m] > 0.0 {
                            true => (price[m] * rng.random_range(-wide..wide).exp())
                                .clamp(1e-3 * market.materials[m], market.materials[m]),
                            false => price[m],
                        });
                        look(near, &mut sure);
                    }
                }
            }
            for need in NEEDS {
                let better = sure.swapped(c, market, stock, need);
                sure.honing.extend(better);
            }
        }
        sure.need = join(&sure.honing);
        sure.need.1 = sure.steps();
        sure
    }

    /// what is to pay by need, every FINE
    fn steps(&self) -> Vec<f64> {
        let n = (FAR / FINE).round() as usize + 1;
        let at = |gain: f64| ((gain / FINE + 1e-6) as usize).min(n - 1);
        let mut honed = vec![f64::INFINITY; n];
        for h in &self.honing {
            honed[at(h.gain)] = honed[at(h.gain)].min(h.gold);
        }
        let mut least = f64::INFINITY;
        let mut v = vec![f64::INFINITY; n];
        for i in (0..n).rev().filter(|i| honed[*i].is_finite()) {
            if honed[i] >= least {
                continue;
            }
            least = honed[i];
            for p in &self.purchases {
                let k = at(i as f64 * FINE + 100.0 * p.gain);
                v[k] = v[k].min(least + p.gold);
            }
        }
        for i in (0..n - 1).rev() {
            v[i] = v[i].min(v[i + 1]);
        }
        v[0] = 0.0;
        v
    }

    /// the cheapest set that really gives this much: honing and purchases
    pub fn plan(&self, need: f64) -> Option<(&Honing, &Plan, f64)> {
        let mut best: Option<(&Honing, &Plan, f64)> = None;
        for h in &self.honing {
            let left = (need - h.gain) / 100.0;
            // by rising gold and gain
            let i = self.purchases.partition_point(|p| p.gain < left - 1e-12);
            let Some(p) = self.purchases.get(i) else {
                continue;
            };
            if best.is_none_or(|b| h.gold + p.gold < b.2) {
                best = Some((h, p, h.gold + p.gold));
            }
        }
        best
    }

    /// The cheapest set for this need made better by one or two pieces a level up or down and by the juice of other
    /// prices tried, for as long as that helps.
    fn swapped(&self, c: &Character, market: &Market, stock: &Stock, need: f64) -> Option<Honing> {
        let (h, _, first) = self.plan(need)?;
        let bench = Bench {
            total: c.total(),
            orb: c.orb(),
            start: PIECES.map(|p| c.slots[p].1 as u8),
        };
        let mut seen: HashMap<(Honed, usize, usize), Done> = HashMap::new();
        let mut cost = |to: &Levels, at: usize| {
            let ups = bench.upgrades(to);
            for u in &ups {
                (seen.entry((u.0, u.1, at)))
                    .or_insert_with(|| Done::new(u.0, u.1, &self.tried[at], stock));
            }
            let all: Vec<&Done> = ups.iter().map(|u| &seen[&(u.0, u.1, at)]).collect();
            let more: f64 = (0..8)
                .map(|i| {
                    let part = |l: u8| parts::honing(kind(i), l as usize).amplification;
                    part(to[i]) - part(bench.start[i])
                })
                .sum();
            let left = (need - bench.gain(more)) / 100.0;
            let i = self.purchases.partition_point(|p| p.gain < left - 1e-12);
            let bought = self.purchases.get(i).map_or(f64::INFINITY, |p| p.gold);
            real(&all, &market.materials, stock) + bought
        };
        let mut best = (first, h.levels, h.at);
        loop {
            let (gold, levels, at) = best;
            for i in 0..8 {
                for j in 0..8 {
                    for (up, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let mut to = levels;
                        to[i] += up;
                        to[j] = to[j].saturating_sub(down);
                        if to[i] > 25 || to[j] < bench.start[j] {
                            continue;
                        }
                        let new = cost(&to, at);
                        if new < best.0 - 1.0 {
                            best = (new, to, at);
                        }
                    }
                }
            }
            for other in 0..self.tried.len() {
                let new = cost(&best.1, other);
                if new < best.0 - 1.0 {
                    best = (new, best.1, other);
                }
            }
            if best.0 >= gold - 1.0 {
                let more: f64 = (0..8)
                    .map(|i| {
                        let part = |l: u8| parts::honing(kind(i), l as usize).amplification;
                        part(best.1[i]) - part(bench.start[i])
                    })
                    .sum();
                let all: Vec<Done> = (bench.upgrades(&best.1).iter())
                    .map(|u| Done::new(u.0, u.1, &self.tried[best.2], stock))
                    .collect();
                return Some(Honing {
                    gain: bench.gain(more),
                    gold: real(&all.iter().collect::<Vec<_>>(), &market.materials, stock),
                    levels: best.1,
                    at: best.2,
                });
            }
        }
    }

    /// mean use of materials by the honing planned for this need, from these levels
    pub fn uses(&self, start: Levels, need: f64) -> Amounts {
        let mut used = Amounts::default();
        if let Some((h, ..)) = self.plan(need) {
            for i in 0..8 {
                for l in start[i]..h.levels[i] {
                    let price = &self.tried[h.at];
                    let done = Done::new(kind(i), l as usize, price, &Stock::default());
                    (0..HONED).for_each(|m| used[m] += done.mean[m]);
                }
            }
        }
        used
    }

    /// Sets of prices to plan by again: those of the cheapest plans for this need.
    pub fn prices(&self, need: f64, count: usize) -> Vec<Amounts> {
        let mut by: HashMap<usize, f64> = HashMap::new();
        for h in &self.honing {
            let i = (self.purchases).partition_point(|p| 100.0 * p.gain < need - h.gain - 1e-9);
            if let Some(p) = self.purchases.get(i) {
                let gold = by.entry(h.at).or_insert(f64::INFINITY);
                *gold = gold.min(h.gold + p.gold);
            }
        }
        let mut by: Vec<(usize, f64)> = by.into_iter().collect();
        by.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut out: Vec<Amounts> = vec![];
        for (at, _) in by {
            let price = self.tried[at];
            let far = |o: &Amounts| (0..HONED).any(|m| (price[m] / o[m]).ln().abs() >= APART);
            if out.len() < count && out.iter().all(far) {
                out.push(price);
            }
        }
        out
    }

    /// Hones and buys what is needed from a state, for real. `again`: how many sets of prices the plan is made by
    /// again after every upgrade, 0 to keep the first; `within` one, its juice is chosen again too and whether to
    /// give it up. Gold paid, and mean gold saved by the changes of plan. What the plan costs from there is the guess
    /// luck is taken off by.
    #[allow(clippy::too_many_arguments)]
    fn finish(
        &self,
        now: Part,
        orb: f64,
        start: Levels,
        need: f64,
        market: &Market,
        stock: &Stock,
        (again, within): (usize, Within),
        luck: &mut Luck,
    ) -> (f64, f64) {
        let reached = |part: Part| 100.0 * (part.cp(orb) / now.cp(orb)).ln();
        let bought = |left: f64| {
            let i = (self.purchases).partition_point(|p| 100.0 * p.gain < left - 1e-9);
            self.purchases.get(i).map_or(f64::INFINITY, |p| p.gold)
        };
        let honed = |to: &Levels| -> Part {
            let more = |i: usize| {
                parts::honing(kind(i), to[i] as usize) - parts::honing(kind(i), start[i] as usize)
            };
            (0..8).map(more).sum()
        };
        // the first plan, by the curve; sums are not quite additive, so it is made to reach the need for real
        let left = |to: &Levels| need - reached(now + honed(to));
        let first = (self.honing.iter())
            .map(|h| (h, h.gold + bought(left(&h.levels))))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((h, _)) = first.filter(|f| f.1.is_finite()) else {
            return (f64::INFINITY, 0.0);
        };
        let (mut to, mut price) = (h.levels, self.tried[h.at]);
        let prices = self.prices(need, again);
        let (mut at, mut own) = (start, *stock);
        let (mut gold, mut saved) = (0.0, 0.0);
        // Artisan's of each piece, kept when it is given up
        let mut artisan = [0; 8];
        // chance that the piece's level had not come by now
        let mut kept = [1.0; 8];
        loop {
            if luck.over() {
                return (gold, saved);
            }
            let bench = Bench {
                total: now + honed(&at),
                orb,
                start: at,
            };
            let todo = bench.upgrades(&to);
            if todo.is_empty() {
                return (gold + bought(left(&at)), saved);
            }
            // the one whose cost varies most first: luck shows while there is something left to change
            let spread = |i: usize| {
                let up = Upgrade::new(kind(i), at[i] as usize);
                let best = up.best(&price);
                let plan = up.plan(artisan[i], |a| best.juice(a));
                let step = up.step(&plan);
                let cost = |o: &crate::system::Outcome| {
                    o.gold + (0..HONED).map(|m| price[m] * o.used[m]).sum::<f64>()
                };
                let mean: f64 = step.outcomes.iter().map(|o| o.p * cost(o)).sum();
                let var = step.outcomes.iter().map(|o| o.p * (cost(o) - mean).powi(2));
                (var.sum::<f64>(), plan)
            };
            // a piece's next level only
            let next = (0..8).filter(|i| at[*i] < to[*i]);
            let (i, (_, mut plan)) = next
                .map(|i| (i, spread(i)))
                .max_by(|a, b| a.1.0.total_cmp(&b.1.0))
                .unwrap();
            let up = Upgrade::new(kind(i), at[i] as usize);
            let uses = [up.stone_material, FUSION, up.juice_material];
            let owns = |own: &Stock| uses.iter().any(|m| own.0[*m] > 0.0);
            let mut done = false;
            let later = |ups: &[(Honed, usize)], price: &Amounts, own: &Stock| {
                let all: Vec<Done> = (ups.iter())
                    .map(|u| Done::new(u.0, u.1, price, own))
                    .collect();
                Later::new(&all.iter().collect::<Vec<_>>(), own)
            };
            let mut others = todo.clone();
            let this = (kind(i), at[i] as usize);
            others.remove(others.iter().position(|u| *u == this).unwrap());
            let (rest, end) = (later(&others, &price, &own), bought(left(&to)));
            // One luck a level, however it is tapped: it comes once the chance that it had not falls below `x`.
            let x = luck.of(i as u64, at[i] as u64);
            let even = |kept: f64| 1.0 - x / kept;
            // with nothing owned a plan by tap has nothing to change, but a streak has one setting only
            if again > 0 && (within == Within::Streak || within == Within::Tap && owns(&own)) {
                // the best plan without it, worked out when first needed
                let without = |own: &Stock| {
                    let still = left(&at);
                    let cheap = Need(
                        (0..Need::len()).map(|j| bought(j as f64 * STEP)).collect(),
                        vec![],
                    );
                    (prices.iter())
                        .map(|p| {
                            let table = bench.table(p, own, still + 0.5, Some(i));
                            let set = table.sets[table.best(still, &cheap).0].2;
                            let later = later(&bench.upgrades(&set), p, own);
                            (later, bought(left(&set)), set, *p)
                        })
                        .min_by(|a, b| {
                            let gold = |x: &(Later, f64, Levels, Amounts)| {
                                x.0.after(&NOTHING, own, &market.materials) + x.1
                            };
                            gold(a).total_cmp(&gold(b))
                        })
                        .unwrap()
                };
                let mut other = None;
                let ways: Vec<_> = prices.iter().map(|p| up.best(p)).collect();
                let (mut choose, mut tapped, mut gone) = (true, false, false);
                loop {
                    if choose {
                        let from = artisan[i];
                        let plans: Vec<Vec<usize>> = if within == Within::Tap {
                            ways.iter().map(|w| up.plan(from, |a| w.juice(a))).collect()
                        } else {
                            // none, all of it, and all as long as owned juice lasts
                            let last = (own.0[up.juice_material] / up.juice as f64) as usize;
                            let lasts = |n: usize| {
                                let k = std::cell::Cell::new(0);
                                up.plan(from, |_| up.juice * (k.replace(k.get() + 1) < n) as usize)
                            };
                            [0, last, usize::MAX].map(lasts).to_vec()
                        };
                        let cost = |plan: &Vec<usize>| {
                            let step = up.step(plan);
                            rest.after(&step.outcomes, &own, &market.materials) + end
                        };
                        let now = cost(&plan);
                        let (least, best) = (plans.into_iter().map(|p| (cost(&p), p)))
                            .min_by(|a, b| a.0.total_cmp(&b.0))
                            .unwrap();
                        if within == Within::Streak || least < now {
                            plan = best;
                        }
                        let go_on = if within == Within::Streak {
                            least
                        } else {
                            least.min(now)
                        };
                        // given up only after a tap, or two pieces could be given up for each other for ever
                        let quit = if tapped {
                            let w = other.get_or_insert_with(|| without(&own));
                            w.0.after(&NOTHING, &own, &market.materials) + w.1
                        } else {
                            f64::INFINITY
                        };
                        saved += now - go_on.min(quit);
                        if quit < go_on {
                            gone = true;
                            break;
                        }
                    }
                    if luck.over() {
                        return (gold, saved);
                    }
                    if !owns(&own) {
                        break;
                    }
                    // one tap: the first way it can go, or on from a fuller Artisan's
                    let o = up.step(&plan).outcomes[0].clone();
                    let had = own;
                    gold += o.gold + own.cost(&o.used, &market.materials);
                    own = own.less(&o.used);
                    plan = plan.get(1..).unwrap_or_default().to_vec();
                    let go_on = up.step(&plan).outcomes;
                    let guess = [&NOTHING[..], &go_on[..]]
                        .map(|then| rest.after(then, &own, &market.materials));
                    if luck.pick(even(kept[i]), &[o.p, 1.0 - o.p], &guess) == 0 {
                        done = true;
                        break;
                    }
                    kept[i] *= 1.0 - o.p;
                    artisan[i] += up.unit() * (up.juice + o.used[up.juice_material] as usize);
                    tapped = true;
                    choose = within == Within::Tap
                        || (uses.iter()).any(|m| own.0[*m] < o.used[*m] && had.0[*m] >= o.used[*m]);
                }
                if gone {
                    let w = other.unwrap();
                    (to, price) = (w.2, w.3);
                    continue;
                }
            }
            if !done {
                let step = up.step(&plan);
                let p: Vec<f64> = step.outcomes.iter().map(|o| o.p).collect();
                let guess = |o: &crate::system::Outcome| {
                    rest.after(
                        &[crate::system::Outcome { p: 1.0, ..*o }],
                        &own,
                        &market.materials,
                    )
                };
                let guess: Vec<f64> = step.outcomes.iter().map(guess).collect();
                let o = &step.outcomes[luck.pick(even(kept[i]), &p, &guess)];
                gold += o.gold + own.cost(&o.used, &market.materials);
                own = own.less(&o.used);
            }
            (artisan[i], kept[i]) = (0, 1.0);
            at[i] += 1;
            if again == 0 {
                continue;
            }
            let bench = Bench {
                total: now + honed(&at),
                orb,
                start: at,
            };
            let still = left(&at);
            let cost = |to: &Levels, price: &Amounts| {
                let all: Vec<Done> = (bench.upgrades(to).iter())
                    .map(|u| Done::new(u.0, u.1, price, &own))
                    .collect();
                real(&all.iter().collect::<Vec<_>>(), &market.materials, &own) + bought(left(to))
            };
            let keep = cost(&to, &price);
            let mut best = (keep, to, price);
            let cheap = Need(
                (0..Need::len()).map(|j| bought(j as f64 * STEP)).collect(),
                vec![],
            );
            for p in &prices {
                if still <= 0.0 {
                    best = (0.0, at, price);
                    break;
                }
                let table = bench.table(p, &own, still + 0.5, None);
                let set = table.sets[table.best(still, &cheap).0].2;
                let gold = cost(&set, p);
                if gold < best.0 {
                    best = (gold, set, *p);
                }
            }
            saved += keep - best.0;
            (to, price) = (best.1, best.2);
        }
    }
}

/// An infusable slot: its chain with near-equal line sets merged, `worth` in % CP over what is worn.
pub struct Slot {
    pub name: &'static str,
    pub treasure: bool,
    pub chain: Chain,
    pub bin: Vec<usize>,
    pub phase: usize,
    pub set: usize,
    /// the full set worn, in no bin
    pub worn: usize,
}

/// sets of lines this near in ln CP are taken for one
const WIDTH: f64 = 1e-3;

pub const SLOTS: [&str; 8] = [
    TREASURES[0],
    TREASURES[1],
    ACCESSORIES[0],
    ACCESSORIES[1],
    ACCESSORIES[2],
    ACCESSORIES[3],
    ACCESSORIES[4],
    ACCESSORIES[5],
];

fn core(treasure: bool) -> usize {
    [ACCESSORY_CORE, TREASURE_CORE][treasure as usize]
}

impl Slot {
    /// `scrolls`: whether they can be bought; `width` in ln CP: sets this near count as one
    pub fn new(
        c: &Character,
        name: &'static str,
        market: &Market,
        scrolls: bool,
        width: f64,
    ) -> Slot {
        let treasure = Character::treasure(name);
        let (phase, lines) = c.infused(name);
        let set = match lines.len() {
            3 => SETS.of(&lines),
            _ => SETS.nothing(),
        };
        let own = parts::infusion(treasure, phase, &SETS.lines[set]);
        let sold = match name {
            "necklace" => Some("necklace"),
            "earring1" | "earring2" => Some("earring"),
            "ring1" | "ring2" => Some("ring"),
            _ => None,
        };
        let sold = sold.filter(|_| scrolls);
        let others = c.total() - own;
        let full = Chain::slot(treasure, sold, market, others, c.orb(), &Rest::Price(0.0));
        let (mut chain, bin) = full.coarse(width);
        let now = chain.worth[phase - 1][bin[set]];
        (chain.worth.iter_mut().flatten()).for_each(|w| *w = 100.0 * (*w - now));
        let (worn, set) = (set, bin[set]);
        Slot {
            name,
            treasure,
            chain,
            bin,
            phase,
            set,
            worn,
        }
    }

    /// The slot with every set worth this by phase, in % CP over what is worn, for a turn with this much needed.
    /// Near sets are taken for one, but never one that reaches the need with one that falls short: the next sure
    /// upgrade may cost over a million.
    fn turn(&self, worth: &[Vec<f64>], need: f64) -> Slot {
        let sold: Vec<usize> = (self.chain.scrolls.iter())
            .map(|s| self.bin.iter().position(|b| *b == s.2).unwrap())
            .collect();
        let mut keys = HashMap::new();
        let bin: Vec<usize> = (0..SETS.lines.len())
            .map(|s| {
                let short = worth.iter().filter(|w| w[s] < need).count();
                let near = (worth[5][s] / (100.0 * WIDTH)).floor() as i64;
                let key = match sold.contains(&s) {
                    true => (usize::MAX, s as i64),
                    false => (short, near),
                };
                let next = keys.len();
                *keys.entry(key).or_insert(next)
            })
            .collect();
        let mut prob = vec![0.0; keys.len()];
        (SETS.prob.iter().zip(&bin)).for_each(|(p, b)| prob[*b] += p);
        let mean = |w: &Vec<f64>| {
            let mut out = vec![0.0; prob.len()];
            (0..bin.len()).for_each(|s| out[bin[s]] += SETS.prob[s] / prob[bin[s]] * w[s]);
            out
        };
        let worth: Vec<Vec<f64>> = worth.iter().map(mean).collect();
        let scrolls = (self.chain.scrolls.iter().zip(sold)).map(|(x, s)| (x.0, x.1, bin[s]));
        Slot {
            chain: Chain {
                cost: self.chain.cost,
                rise: self.chain.rise.clone(),
                stop: worth.clone(),
                worth,
                scrolls: scrolls.collect(),
                prob,
            },
            set: bin[self.worn],
            bin,
            ..*self
        }
    }

    /// a core at this part of its market price
    pub fn core_at(&mut self, part: f64, market: &Market) {
        let t = self.treasure as usize;
        self.chain.cost = GOLD[t] + part * CORES * market.materials[core(self.treasure)];
    }

    /// the value of leaving it by phase and set, with this much needed
    fn stops(&self, after: &Need, need: f64) -> Vec<Vec<f64>> {
        let of = |w: &Vec<f64>| w.iter().map(|w| -after.at(need - w)).collect();
        self.chain.worth.iter().map(of).collect()
    }

    /// against what comes after it, with this much needed
    pub fn set_rest(&mut self, after: &Need, need: f64) {
        self.chain.stop = self.stops(after, need);
    }

    /// what is to pay if this slot is worked at first, then the rest
    pub fn over(&mut self, after: &Need) -> Need {
        self.over_cores(std::slice::from_ref(after), &[0]).remove(0)
    }

    /// The same by owned cores left (`grid`, in infusions' worth): what is to pay after this slot comes that way
    /// and what is to pay before it leaves so. `chain.cost` is without cores.
    pub fn over_cores(&mut self, after: &[Need], grid: &[usize]) -> Vec<Need> {
        // every step while one upgrade more or less matters, then every fifth with a line between
        let close = (2.0 / STEP) as usize;
        let mut v = vec![vec![0.0; Need::len()]; after.len()];
        let (mut last, mut each) = (0, 1);
        for i in (1..Need::len()).filter(|i| *i <= close || i % 5 == 0) {
            let from = (self.phase, 0, self.set);
            let values = match after.len() {
                1 => {
                    self.set_rest(&after[0], i as f64 * STEP);
                    vec![self.chain.solve(Keep::Now).value(from.0, from.1, from.2)]
                }
                // a higher need never uses fewer cores by much, so the size of a step only grows
                _ => {
                    let most = *grid.last().unwrap();
                    let own = (after, grid, most);
                    let (values, owned) = self.owned(own, i as f64 * STEP, from, each, false);
                    each = owned.each;
                    let at = |n: &usize| {
                        let x = (*n as f64 / each as f64).min(values.len() as f64 - 1.0);
                        let k = (x as usize).min(values.len() - 2);
                        let part = x - k as f64;
                        values[k] * (1.0 - part) + values[k + 1] * part
                    };
                    grid.iter().map(at).collect()
                }
            };
            for (v, value) in v.iter_mut().zip(values) {
                v[i] = -value;
                for j in last + 1..i {
                    let part = (j - last) as f64 / (i - last) as f64;
                    v[j] = v[last] * (1.0 - part) + v[i] * part;
                }
            }
            last = i;
        }
        v.into_iter().map(|v| Need(v, vec![])).collect()
    }

    /// Solved from a state on (phase, count, bin) with so many infusions' worth of owned cores, followed in steps
    /// of `each`, or more if that many steps don't cover what is used.
    fn owned(
        &mut self,
        (after, grid, own): (&[Need], &[usize], usize),
        need: f64,
        from: (usize, usize, usize),
        mut each: usize,
        record: bool,
    ) -> (Vec<f64>, Owned) {
        self.set_rest(&after[0], need);
        loop {
            let steps = ((own + each / 2) / each).clamp(1, STEPS);
            let stops: Vec<Vec<Vec<f64>>> = (0..=steps)
                .map(|k| {
                    let n = (k * each).min(own);
                    let i = grid.partition_point(|g| *g < n);
                    let after = match i {
                        0 => after[0].clone(),
                        _ => {
                            let part = (n - grid[i - 1]) as f64 / (grid[i] - grid[i - 1]) as f64;
                            after[i - 1].mixed(&after[i], part)
                        }
                    };
                    self.stops(&after, need)
                })
                .collect();
            let cheap = GOLD[self.treasure as usize];
            let found = (self.chain).owned(cheap, each, &stops, from, record);
            // more cores than are followed must be worth next to nothing
            let v = &found.0;
            let more = (v[steps] - v[steps - 1]) * (own as f64 / each as f64 - steps as f64);
            if each * steps + each > own || more <= 1.0 - 1e-3 * v[steps] {
                return found;
            }
            each *= 2;
        }
    }
}

/// Owned uncut gems, played: by the price of 1% CP they are cut at, gold and % CP of each play.
pub type Pile = Vec<(f64, Vec<(f64, f64)>)>;

/// Played runs of buying astrogems, until they cost more than is ever worth it, and what is owned uncut. The pile is
/// cut first; buying then goes on as if what it gave had been bought.
pub struct Runs(pub Vec<Vec<Stretch>>, pub Pile);

/// stretches of other runs that a state goes by, and how far off in % CP they may be
const NEAR: usize = 12;
const OFF: f64 = 0.7;

impl Runs {
    /// By steps gained: whether to go on, with this much needed at the start, and gold still
    /// to pay. Gems come in jumps, so what follows
    /// is taken from the nearest stretches of the other runs: no run knows its own luck.
    pub fn go(&self, run: usize, after: &Need, need: f64) -> (Vec<bool>, Vec<f64>) {
        let n = (need / STEP).ceil() as usize;
        let mut near: Vec<&Stretch> = (self.0.iter().enumerate())
            .filter(|(r, _)| *r != run)
            .flat_map(|(_, r)| r)
            .collect();
        near.sort_by(|a, b| a.from.total_cmp(&b.from));
        let mut on = vec![0.0; n + 1];
        let mut go = vec![false; n + 1];
        for i in (0..n).rev() {
            let gained = i as f64 * STEP;
            let mut from = near.partition_point(|s| s.from < gained);
            let mut to = from;
            while to - from < NEAR {
                let below = from.checked_sub(1).map(|k| gained - near[k].from);
                let above = near.get(to).map(|s| s.from - gained);
                match (below, above) {
                    (Some(b), a) if b < OFF && a.is_none_or(|a| b <= a) => from -= 1,
                    (_, Some(a)) if a < OFF => to += 1,
                    _ => break,
                }
            }
            let stop = after.at(need - gained);
            on[i] = stop;
            if to - from < NEAR / 2 {
                continue;
            }
            // gold until a gem helps doesn't depend on how much it then helps
            let some = &near[from..to];
            let count = some.len() as f64;
            let price = some.iter().map(|s| s.price).sum::<f64>() / count;
            let then = |s: &&Stretch| {
                let j = i + (s.gain / STEP).round() as usize;
                price * s.gain + on[j.max(i + 1).min(n)]
            };
            let next = some.iter().map(then).sum::<f64>() / count;
            go[i] = next < stop;
            on[i] = next.min(stop);
        }
        (go, on)
    }

    /// Gold and % CP of a run that goes on by `go`; `fair` counts what a gain costs on average, not what it did:
    /// the same mean with far less luck. `from` is gained before any is bought.
    pub fn play(&self, run: usize, go: &[bool], fair: bool, from: f64) -> (f64, f64) {
        let (mut gold, mut gained) = (0.0, from);
        // on from the stretch that much lies in: right within 3% of real buying after a pile
        let first = self.0[run]
            .partition_point(|s| s.from <= from)
            .saturating_sub(1);
        for s in &self.0[run][first..] {
            if !go.get((gained / STEP) as usize).is_some_and(|x| *x) {
                break;
            }
            gold += if fair { s.price * s.gain } else { s.gold };
            gained += s.gain;
        }
        (gold, gained)
    }

    /// what is to pay if gems are bought first, then the rest, without the pile
    pub fn bought(&self, after: &Need) -> Need {
        if self.0.is_empty() {
            return after.clone();
        }
        self.each(after, |_| vec![(0.0, 0.0)])
    }

    /// The same with the pile cut before. `bought` is what is to pay without it.
    pub fn over(&self, after: &Need, bought: &Need) -> Need {
        self.each(after, |need| self.1[self.price(bought, need)].1.clone())
    }

    /// mean gold by need, after one of these (gold, % CP) by the need
    fn each(&self, after: &Need, first: impl Fn(f64) -> Vec<(f64, f64)>) -> Need {
        let of = |j: usize| {
            let need = j as f64 * STEP;
            let first = first(need);
            let mut gold = 0.0;
            for run in 0..self.0.len().max(1) {
                let go = self.go_or_not(run, after, need);
                for (paid, gain) in &first {
                    let (more, gained) = self.buy(run, &go, true, *gain);
                    gold += paid + more + after.at(need - gained);
                }
            }
            gold / (self.0.len().max(1) * first.len()) as f64
        };
        Need(
            (0..Need::len())
                .map(|j| if j == 0 { 0.0 } else { of(j) })
                .collect(),
            vec![],
        )
    }

    fn go_or_not(&self, run: usize, after: &Need, need: f64) -> Vec<bool> {
        match self.0.is_empty() {
            true => vec![],
            false => self.go(run, after, need).0,
        }
    }

    fn buy(&self, run: usize, go: &[bool], fair: bool, from: f64) -> (f64, f64) {
        match self.0.is_empty() {
            true => (0.0, from),
            false => self.play(run, go, fair, from),
        }
    }

    /// Which price of 1% CP to cut the pile at: what the last 1% of the need costs, once more with what the pile
    /// gives taken off it.
    pub fn price(&self, bought: &Need, need: f64) -> usize {
        let near = |need: f64| {
            let last = (bought.at(need) - bought.at(need - 1.0)) / need.min(1.0);
            let off = |i: &usize| (self.1[*i].0 / last.max(1.0)).ln().abs();
            (0..self.1.len())
                .min_by(|a, b| off(a).total_cmp(&off(b)))
                .unwrap()
        };
        let plays = &self.1[near(need)].1;
        let gain = plays.iter().map(|p| p.1).sum::<f64>() / plays.len() as f64;
        near((need - gain).max(0.1))
    }
}

/// parts of the market price an owned core is counted at in `bound`
pub const PARTS: [f64; 6] = [0.0, 0.1, 0.25, 0.45, 0.7, 1.0];

/// Under what any order and any change of plan can do: every system gains what it can at one price of CP and of
/// each material, and the best such prices are taken. The gems' part is of the break-even rule, not proved to be
/// the most.
pub fn bound(sure: &Sure, slots: &mut [Slot], runs: &Runs, market: &Market, stock: &Stock) -> Need {
    let mut v = Need(vec![0.0; Need::len()], vec![]);
    for k in 0..=32 {
        let g = 1e4 * 1e3f64.powf(k as f64 / 32.0);
        let mut saved: f64 = (sure.bound.0.iter().enumerate())
            .map(|(i, b)| g * i as f64 * STEP - b)
            .fold(0.0, f64::max);
        for treasure in [true, false] {
            let own = stock.0[core(treasure)];
            let unit = market.materials[core(treasure)];
            let at = |part: &f64| {
                let mine = slots.iter_mut().filter(|s| s.treasure == treasure);
                let each = mine.map(|s| {
                    s.core_at(*part, market);
                    for (stop, worth) in s.chain.stop.iter_mut().zip(&s.chain.worth) {
                        stop.iter_mut().zip(worth).for_each(|(s, w)| *s = g * w);
                    }
                    s.chain.solve(Keep::Now).value(s.phase, 0, s.set)
                });
                each.sum::<f64>() + part * unit * own
            };
            let parts = if own > 0.0 { &PARTS[..] } else { &PARTS[5..] };
            saved += parts.iter().map(at).fold(f64::INFINITY, f64::min);
        }
        let worth = |s: &Stretch| (g - s.price).max(0.0) * s.gain;
        let gems: f64 = runs.0.iter().flatten().map(worth).sum();
        saved += gems / runs.0.len().max(1) as f64;
        // the pile and what is bought don't get in each other's way here
        let pile = (runs.1.iter()).map(|p| {
            p.1.iter().map(|(gold, gain)| g * gain - gold).sum::<f64>() / p.1.len() as f64
        });
        saved += pile.fold(0.0, f64::max);
        for (i, x) in v.0.iter_mut().enumerate() {
            *x = x.max(g * i as f64 * STEP - saved);
        }
    }
    v
}

/// one after another
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// the relic and the seal, or the accessories, slot by slot; each kind has its own cores
    Slots(bool),
    Gems,
}

/// A turn as planned.
pub struct Stage {
    turn: Turn,
    after: Need,
    /// for gems, what is to pay before them without the pile
    bought: Need,
    /// before each slot and after the last, then by owned cores left
    by: Vec<Vec<Need>>,
    /// those, in infusions' worth
    grid: Vec<usize>,
}

/// most steps owned cores are followed in; fewer lose at the kink where they run out
const STEPS: usize = 48;

/// owned cores of a kind to plan for, in infusions' worth: every one at first, then ever further apart
fn grid(cores: f64) -> Vec<usize> {
    let most = (cores / CORES) as usize;
    let mut grid = vec![0];
    while *grid.last().unwrap() < most {
        let last = *grid.last().unwrap();
        grid.push((last + (last / STEPS).max(1)).min(most));
    }
    grid
}

/// The turns planned from the last to the first, and what is to pay before them all.
pub fn plan(
    order: &[Turn],
    last: &Need,
    slots: &mut [Slot],
    runs: &Runs,
    market: &Market,
    stock: &Stock,
) -> (Need, Vec<Stage>) {
    let (mut now, mut stages) = (last.clone(), vec![]);
    for turn in order.iter().rev() {
        let mut stage = Stage {
            turn: *turn,
            after: now.clone(),
            bought: now.clone(),
            by: vec![],
            grid: vec![],
        };
        match turn {
            Turn::Gems => {
                stage.bought = runs.bought(&now);
                now = match runs.1.is_empty() {
                    true => stage.bought.clone(),
                    false => runs.over(&now, &stage.bought),
                };
            }
            Turn::Slots(treasure) => {
                stage.grid = grid(stock.0[core(*treasure)]);
                stage.by = vec![vec![now.clone(); stage.grid.len()]];
                for s in slots.iter_mut().rev().filter(|s| s.treasure == *treasure) {
                    s.core_at(1.0, market);
                    let before = s.over_cores(stage.by.last().unwrap(), &stage.grid);
                    stage.by.push(before);
                }
                stage.by.reverse();
                now = stage.by[0].last().unwrap().clone();
            }
        }
        stages.push(stage);
    }
    stages.reverse();
    (now, stages)
}

/// one of these by its chance
fn draw(p: &[f64], rng: &mut StdRng) -> usize {
    let mut x: f64 = rng.random();
    (p.iter())
        .position(|p| {
            x -= p;
            x < 0.0
        })
        .unwrap_or(0)
}

/// where a slot is while it is worked at: phase, infusions since it rose, the full set of lines
type At = (usize, usize, usize);

/// What a slot is really worth on the character as it is by now, every set by itself, and what comes after it.
struct Here<'a> {
    /// by phase and set, % CP over what is worn
    worth: Vec<Vec<f64>>,
    need: f64,
    after: &'a [Need],
    grid: &'a [usize],
}

impl Here<'_> {
    /// the value of leaving the slot at this worth with cores for so many infusions
    fn stop(&self, left: usize, worth: f64) -> f64 {
        let need = self.need - worth;
        let i = self.grid.partition_point(|g| *g < left);
        if i == 0 {
            return -self.after[0].at(need);
        }
        let part = (left - self.grid[i - 1]) as f64 / (self.grid[i] - self.grid[i - 1]) as f64;
        -self.after[i - 1].at(need) * (1.0 - part) - self.after[i].at(need) * part
    }
}

/// Works at a slot until it is best left or the cores of `owned` are used up: where it is then, gold for scrolls,
/// infusions, and whether it is left. Every infusion is a choice anew, with the real CP of what is saved. `nth`:
/// which slot, and infusions before this. Luck is taken off by the solved slot.
fn work_slot(
    slot: &Slot,
    here: &Here,
    from: At,
    (mut left, owned): (usize, Option<&Owned>),
    nth: (u64, usize),
    luck: &mut Luck,
) -> (At, f64, usize, bool) {
    let solved = owned.is_none().then(|| slot.chain.solve(Keep::Now));
    let (mut phase, mut count, mut set) = from;
    let (mut gold, mut n) = (0.0, 0);
    // from bad sets to good ones, so that the same luck is about as good whatever is saved
    let mut order: Vec<usize> = (0..SETS.prob.len()).collect();
    let top = here.worth.last().unwrap();
    order.sort_by(|a, b| top[*a].total_cmp(&top[*b]));
    loop {
        if luck.over() {
            return ((phase, count, set), gold, n, true);
        }
        let at = (phase, count, slot.bin[set]);
        let (_, (scroll, k)) = match owned {
            Some(_) if left == 0 => return ((phase, count, set), gold, n, false),
            Some(o) => o.on(&slot.chain, left, at),
            None => solved.as_ref().unwrap().on(at),
        };
        let after = left.saturating_sub(1);
        // gold to pay from a state: its bin's, or if that is left there, what its own lines leave to pay
        let guess = |phase: usize, count: usize, set: usize| {
            let at = (phase, count, slot.bin[set]);
            let value = match owned {
                Some(o) => o.value(&slot.chain, after, at),
                None => solved.as_ref().unwrap().value(phase, count, at.2),
            };
            let stop = here.stop(after, slot.chain.worth[phase - 1][at.2]);
            let own = here.stop(after, here.worth[phase - 1][set]);
            -if value > stop + 1.0 {
                value.max(own)
            } else {
                own
            }
        };
        // whether the phase rises, then the lines: all that are no better than the saved ones are one result
        let (up, chance) = match slot.chain.rise.get(phase - 1) {
            Some((most, _)) if count + 1 >= *most => ((phase + 1, 0), 1.0),
            Some((_, chance)) => ((phase + 1, 0), *chance),
            None => ((phase, 0), 0.0),
        };
        let stay = match slot.chain.rise.get(phase - 1) {
            Some(_) => (phase, count + 1),
            None => (phase, 0),
        };
        let ways = [(up, chance), (stay, 1.0 - chance)].map(|((phase, count), chance)| {
            let (mut to, mut p, mut then) = (vec![set], vec![0.0], vec![0.0]);
            if chance > 0.0 {
                let worth = &here.worth[phase - 1];
                then[0] = guess(phase, count, set);
                for s in &order {
                    if worth[*s] > worth[set] {
                        to.push(*s);
                        p.push(SETS.prob[*s]);
                        then.push(guess(phase, count, *s));
                    } else {
                        p[0] += SETS.prob[*s];
                    }
                }
            }
            let mean: f64 = p.iter().zip(&then).map(|(p, v)| p * v).sum();
            (to, p, then, mean)
        });
        // once more, by what may really come: a bin's mean may be over a step of what is to pay that the set is under
        let cost = match owned {
            Some(_) => GOLD[slot.treasure as usize],
            None => slot.chain.cost,
        };
        let mean = |i: usize, p: f64| if p > 0.0 { p * ways[i].3 } else { 0.0 };
        let on = -mean(0, chance) - mean(1, 1.0 - chance) - cost;
        let stop = here.stop(left, here.worth[phase - 1][set]);
        if stop >= on.max(scroll) {
            return ((phase, count, set), gold, n, true);
        }
        if scroll > on {
            let (price, to, bin) = slot.chain.scrolls[k];
            gold += price;
            (phase, count) = (to + 1, 0);
            // a scroll's lines are a bin of their own
            set = slot.bin.iter().position(|b| *b == bin).unwrap();
            continue;
        }
        left = after;
        let what = 100 + 2 * nth.0;
        let nth = (nth.1 + n) as u64;
        let x = luck.of(what, nth);
        let rises = luck.pick(x, &[chance, 1.0 - chance], &[ways[0].3, ways[1].3]);
        (phase, count) = [up, stay][rises];
        let (to, p, then, _) = &ways[rises];
        let x = luck.of(what + 1, nth);
        set = to[luck.pick(x, p, then)];
        n += 1;
    }
}

/// phase and infusions since it rose after one more
fn risen(slot: &Slot, phase: usize, count: usize, rng: &mut StdRng) -> (usize, usize) {
    match slot.chain.rise.get(phase - 1) {
        Some((most, chance)) if count + 1 == *most || rng.random::<f64>() < *chance => {
            (phase + 1, 0)
        }
        Some(_) => (phase, count + 1),
        None => (phase, 0),
    }
}

/// The character with every slot infused, scrolls bought, for as long as 1% CP costs under `g`.
pub fn infused(c: &Character, market: &Market, g: f64, rng: &mut StdRng) -> Character {
    let mut c = c.clone();
    for name in SLOTS {
        let mut slot = Slot::new(&c, name, market, true, 2e-4);
        for (stop, worth) in slot.chain.stop.iter_mut().zip(&slot.chain.worth) {
            stop.iter_mut().zip(worth).for_each(|(s, w)| *s = g * w);
        }
        let solved = slot.chain.solve(Keep::Now);
        let (mut phase, mut count, mut set) = (slot.phase, 0, slot.worn);
        loop {
            match solved.action(phase, count, slot.bin[set]) {
                Action::Stop => break,
                Action::Scroll(k) => {
                    let (_, to, bin) = slot.chain.scrolls[k];
                    (phase, count) = (to + 1, 0);
                    set = slot.bin.iter().position(|b| *b == bin).unwrap();
                }
                Action::Infuse => {
                    let new = draw(&SETS.prob, rng);
                    (phase, count) = risen(&slot, phase, count, rng);
                    if solved.keep(phase, count, slot.bin[set], slot.bin[new]) != slot.bin[set] {
                        set = new;
                    }
                }
            }
        }
        c.infuse(name, phase, &SETS.lines[set]);
    }
    c
}

/// Gold really paid for this much CP (for gems what they cost on average: an account's few played runs would carry
/// their luck into every play), counted on the whole character: the turns, then the sure upgrades, and
/// what planning those again saves on average (`Sure::finish`). The plan may be by another stock than is owned.
/// Gems go by one of the account's played runs, so a play knows no more of their luck than those do.
#[allow(clippy::too_many_arguments)]
pub fn play(
    c: &Character,
    market: &Market,
    stock: &Stock,
    stages: &[Stage],
    sure: &Sure,
    slots: &mut [Slot],
    runs: &Runs,
    target: f64,
    again: (usize, Within),
    luck: &mut Luck,
) -> Paid {
    let mut along = vec![];
    let (gold, saved) = spend(
        c, market, stock, stages, sure, slots, runs, target, again, luck, &mut along,
    );
    Paid {
        gold,
        score: gold - luck.off,
        saved,
        along,
    }
}

/// What a play came to.
#[derive(Clone, Debug)]
pub struct Paid {
    /// luck and all
    pub gold: f64,
    /// the same mean with the luck taken off (`Luck::pick`)
    pub score: f64,
    /// by the changes of plan, as planned
    pub saved: f64,
    /// After the gems and after every slot: the score so far and what the plan says is still to pay. Where it moves
    /// on average, the plan is wrong about that turn.
    pub along: Vec<f64>,
}

#[allow(clippy::too_many_arguments)]
fn spend(
    c: &Character,
    market: &Market,
    stock: &Stock,
    stages: &[Stage],
    sure: &Sure,
    slots: &mut [Slot],
    runs: &Runs,
    target: f64,
    again: (usize, Within),
    luck: &mut Luck,
    along: &mut Vec<f64>,
) -> (f64, f64) {
    let (start, orb) = (c.total(), c.orb());
    let gained = |now: Part| 100.0 * (now.cp(orb) / start.cp(orb)).ln();
    let (mut now, mut gold, mut left) = (start, 0.0, *stock);
    for stage in stages {
        match stage.turn {
            Turn::Gems => {
                let need = target - gained(now);
                let none = [(0.0, 0.0)];
                let piles = match runs.1.is_empty() {
                    true => &none[..],
                    false => &runs.1[runs.price(&stage.bought, need)].1,
                };
                let mut ways = vec![];
                for run in 0..runs.0.len().max(1) {
                    let go = runs.go_or_not(run, &stage.after, need);
                    for (paid, from) in piles {
                        let (more, gain) = runs.buy(run, &go, true, *from);
                        ways.push((paid + more, gain));
                    }
                }
                let guess = ways.iter().map(|w| w.0 + stage.after.at(need - w.1));
                let guess: Vec<f64> = guess.collect();
                let p = vec![1.0 / ways.len() as f64; ways.len()];
                let (paid, gain) = ways[luck.pick(luck.of(99, 0), &p, &guess)];
                gold += paid;
                // its gain is of the whole CP, orb and all, which gems don't raise
                let cp = now.cp(orb);
                now.log += ((cp * (gain / 100.0).exp() - orb) / (cp - orb)).ln();
                along.push(gold - luck.off + stage.after.at(target - gained(now)));
            }
            Turn::Slots(treasure) => {
                let mine = slots.iter_mut().filter(|s| s.treasure == treasure);
                for (k, slot) in mine.enumerate() {
                    let need = target - gained(now);
                    if need <= 0.0 || luck.over() {
                        return (gold, 0.0);
                    }
                    let m = core(treasure);
                    // planned without cores, they are not counted either
                    let after = &stage.by[k + 1];
                    let own = ((left.0[m] / CORES) as usize).min(*stage.grid.last().unwrap());
                    let part =
                        |phase, set: usize| parts::infusion(treasure, phase, &SETS.lines[set]);
                    let others = now - part(slot.phase, slot.worn);
                    let here = Here {
                        worth: (1..=slot.chain.worth.len())
                            .map(|p| {
                                let of =
                                    |s| 100.0 * ((others + part(p, s)).cp(orb) / now.cp(orb)).ln();
                                (0..SETS.lines.len()).map(of).collect()
                            })
                            .collect(),
                        need,
                        after,
                        grid: &stage.grid,
                    };
                    slot.core_at(1.0, market);
                    let which = SLOTS.iter().position(|s| *s == slot.name).unwrap() as u64;
                    let mut slot = slot.turn(&here.worth, need);
                    let (mut at, mut paid, mut n) = ((slot.phase, 0, slot.worn), 0.0, 0);
                    loop {
                        slot.set_rest(&after[0], need);
                        let from = (at.0, at.1, slot.bin[at.2]);
                        let owned = (own > n).then(|| {
                            slot.owned((after, &stage.grid, own - n), need, from, 1, true)
                                .1
                        });
                        let left = owned.as_ref().map_or(0, |o| o.covers().min(own - n));
                        let (to, more, infused, done) =
                            work_slot(&slot, &here, at, (left, owned.as_ref()), (which, n), luck);
                        (at, paid, n) = (to, paid + more, n + infused);
                        if done {
                            break;
                        }
                    }
                    let used = CORES * n as f64;
                    gold += paid + n as f64 * GOLD[treasure as usize];
                    gold += (used - left.0[m]).max(0.0) * market.materials[m];
                    left.0[m] = (left.0[m] - used).max(0.0);
                    now = others + part(at.0, at.2);
                    let then = Here {
                        worth: vec![],
                        need: target - gained(now),
                        ..here
                    };
                    along.push(gold - luck.off - then.stop(own.saturating_sub(n), 0.0));
                }
            }
        }
    }
    let need = target - gained(now);
    if need <= 0.0 || luck.over() {
        return (gold, 0.0);
    }
    let start: Levels = PIECES.map(|p| c.slots[p].1 as u8);
    let (paid, saved) = sure.finish(now, orb, start, need, market, &left, again, luck);
    (gold + paid, saved)
}

/// all infusable slots of an account
pub fn slots(c: &Character, market: &Market, scrolls: bool) -> Vec<Slot> {
    let of = |name: &&'static str| Slot::new(c, name, market, scrolls, WIDTH);
    SLOTS.iter().map(of).collect()
}

const _: () = assert!(HONED < MATERIALS.len());

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Account;

    fn account(cp: f64) -> Account {
        let mut all = Account::read().into_iter();
        all.find(|a| a.character.cp.round() == cp).unwrap()
    }

    /// all pieces near the top: every set of levels and purchases, with nothing owned
    #[test]
    fn sure_matches_brute_force() {
        let (market, mut c) = (Market::korea(), account(3590.0).character);
        for (i, p) in PIECES.iter().enumerate() {
            c.slots.get_mut(*p).unwrap().1 = 23 + i % 2;
        }
        let sure = Sure::new(&c, &market, &Stock::default(), 0);
        let (total, orb) = (c.total(), c.orb());
        let mut sets = vec![(0.0, 0.0)];
        for (i, p) in PIECES.iter().enumerate() {
            let from = c.slots[*p].1;
            let mut next = vec![];
            for to in from..=25 {
                let gold =
                    (from..to).map(|l| Upgrade::new(kind(i), l).best(&market.materials).gold(0));
                let gold: f64 = gold.sum();
                let more = parts::honing(kind(i), to) - parts::honing(kind(i), from);
                next.extend(sets.iter().map(|s| (s.0 + more.amplification, s.1 + gold)));
            }
            sets = next;
        }
        for need in [0.5, 1.0, 2.0, 5.0] {
            let paid = |s: &(f64, f64)| {
                let part = Part {
                    amplification: s.0,
                    ..Part::default()
                };
                let gain = 100.0 * ((total + part).cp(orb) / total.cp(orb)).ln();
                let i = sure
                    .purchases
                    .partition_point(|p| 100.0 * p.gain < need - gain - 1e-9);
                sure.purchases
                    .get(i)
                    .map_or(f64::INFINITY, |p| s.1 + p.gold)
            };
            let brute = sets.iter().map(paid).fold(f64::INFINITY, f64::min);
            let found = sure.plan(need).unwrap().2;
            println!("{need}: brute {brute:.0}, found {found:.0}");
            assert!(found >= brute - 1.0 && found <= 1.002 * brute);
        }
    }

    /// the bound is under the plans, and gold really paid is what they say, with materials owned
    #[test]
    fn paid_as_planned() {
        let market = Market::korea();
        let a = account(5003.0);
        let stock = a
            .stocks
            .iter()
            .find(|s| s.name == "western")
            .unwrap()
            .stock();
        let sure = Sure::new(&a.character, &market, &stock, 4);
        let mut slots = slots(&a.character, &market, true);
        let runs = Runs(vec![], vec![]);
        let order = [Turn::Slots(true), Turn::Slots(false)];
        let (now, stages) = plan(&order, &sure.need, &mut slots, &runs, &market, &stock);
        let under = bound(&sure, &mut slots, &runs, &market, &stock);
        for i in 0..Need::len() {
            assert!(sure.bound.0[i] <= sure.need.0[i] + 1.0);
            assert!(under.0[i] <= now.0[i] + 1.0);
            assert!(sure.need.0[i] <= sure.blind.0[i] + 1.0);
            assert!(now.0[i] <= sure.need.0[i] + 1.0);
        }
        for need in [1.0, 4.0] {
            let paid: Vec<f64> = (0..400)
                .map(|k| {
                    play(
                        &a.character,
                        &market,
                        &stock,
                        &stages,
                        &sure,
                        &mut slots,
                        &runs,
                        need,
                        (0, Within::Never),
                        &mut Luck::new(1, k),
                    )
                    .gold
                })
                .collect();
            let mean = paid.iter().sum::<f64>() / 400.0;
            let var = paid.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 400.0;
            let (plan, se) = (now.at(need), (var / 400.0).sqrt());
            println!("{need}: planned {plan:.0}, paid {mean:.0} +- {se:.0}");
            assert!((mean - plan).abs() < 4.0 * se + 0.02 * plan);
        }
    }

    /// Gold paid, luck taken off, and what planning again says it saved add up to the first plan, so it does save it.
    #[test]
    fn planning_again_saves_what_it_says() {
        let market = Market::korea();
        let a = account(5003.0);
        let c = &a.character;
        let mut stock = a
            .stocks
            .iter()
            .find(|s| s.name == "enough")
            .unwrap()
            .stock();
        stock.0.iter_mut().for_each(|x| *x *= 0.7);
        let sure = Sure::new(c, &market, &stock, 4);
        let start: Levels = PIECES.map(|p| c.slots[p].1 as u8);
        let n = 40;
        for need in [1.0, 3.0] {
            let run = |again| {
                let all: Vec<(f64, f64)> = (0..n)
                    .map(|k| {
                        let luck = &mut Luck::new(1, k);
                        let (gold, saved) = sure.finish(
                            c.total(),
                            c.orb(),
                            start,
                            need,
                            &market,
                            &stock,
                            again,
                            luck,
                        );
                        (gold - luck.off, saved)
                    })
                    .collect();
                let mean =
                    |f: &dyn Fn(&(f64, f64)) -> f64| all.iter().map(f).sum::<f64>() / n as f64;
                let (paid, saved, both) = (mean(&|x| x.0), mean(&|x| x.1), mean(&|x| x.0 + x.1));
                let var = mean(&|x| (x.0 + x.1 - both).powi(2));
                (paid, saved, both, (var / n as f64).sqrt())
            };
            let plan = sure.plan(need).unwrap().2;
            for again in [
                (0, Within::Never),
                (4, Within::Never),
                (4, Within::Streak),
                (4, Within::Tap),
            ] {
                let (paid, saved, both, se) = run(again);
                println!(
                    "{need} {again:?}: plan {plan:.0}, paid {paid:.0}, saved {saved:.0}, both {both:.0} +- {se:.0}"
                );
                assert!((both - plan).abs() < 4.0 * se + 0.002 * plan);
            }
        }
    }
}
