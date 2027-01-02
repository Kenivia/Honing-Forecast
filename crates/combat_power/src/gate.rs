//! Everything together: the least mean gold to a target. ln CP is close to a sum over systems, so all that a plan
//! needs to know is how much CP is still needed: `Need`, gold by % CP (100 × ln) still to gain, one for every
//! target. Sure upgrades (honing, skill gems, books) make the first (`Sure`); a system of luck turns one into the
//! next (`Slot::over`, `Runs::over`), the last applied being played first.
use crate::astrogems::run::{Buyer, Own, Stretch};
use crate::astrogems::ways::Book;
use crate::astrogems::{Core, Wearer, buy};
use crate::character::{ACCESSORIES, ARMOUR, Character, TREASURES};
use crate::cp::Part;
use crate::game::Act;
use crate::groups::{self, Given, Going, Group, Steps};
use crate::honing::{FULL, Upgrade};
use crate::infusion::{Action, CORES, Chain, GOLD, Keep, Owned, PHASES, SETS};
use crate::luck::Luck;
use crate::measure;
use crate::order::Measured;
use crate::parts::{self, Honed};
use crate::purchases::{self, Plan};
use crate::sources::Closed;
use crate::system::{
    ACCESSORY_CORE, Amounts, FUSION, HONED, MATERIALS, Market, Rest, Stock, TREASURE_CORE,
};
use hf_core::eval::lattice::Coarse;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::LazyLock;

/// step of `Need` in % CP
pub const STEP: f64 = 0.02;
/// how far in % CP runs of buying gems are kept
pub const GEMS_FAR: f64 = 60.0;
/// step in % CP of the least that gains by gems cost
pub const LEAST: f64 = 0.005;
/// grid points a standard deviation that the use of an owned material is followed on
const CELLS: f64 = 8.0;

/// The needs worked out, as places in a `Need`: every one while one upgrade more or less matters, then ever fewer with
/// a line between.
fn needs(n: usize, close: f64) -> Vec<usize> {
    let of = |x: f64| (x / STEP) as usize;
    let some =
        |i: &usize| *i <= of(close) || i % 5 == 0 && *i <= of(10.0) || i % 25 == 0 || *i == n - 1;
    (1..n).filter(some).collect()
}

/// on the line between two; either may be infinite
fn between(a: f64, b: f64, part: f64) -> f64 {
    match part {
        0.0 => a,
        1.0 => b,
        _ => a * (1.0 - part) + b * part,
    }
}

/// how finely the steps of sure upgrades are kept, in % CP
pub const FINE: f64 = 1e-3;

/// Gold still to pay by % CP still needed, every STEP from 0 to the target; infinite where it can't be done. Before luck it goes up in steps, some of millions, so
/// for sure upgrades alone it is also kept every FINE, never too low; empty otherwise.
#[derive(Clone, Debug)]
pub struct Need(pub Vec<f64>, pub Vec<f64>);

impl Need {
    pub fn len(far: f64) -> usize {
        (far / STEP - 1e-9).ceil() as usize + 1
    }

    /// between two steps on the line between them
    pub fn at(&self, need: f64) -> f64 {
        if need <= 0.0 {
            return 0.0;
        }
        let end = (self.0.len() - 1) as f64 * STEP;
        assert!(
            need <= end + 1e-6,
            "{need}% CP is needed, planned only up to {end}%"
        );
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

    /// What is to pay once a slot is left at this worth. Never worse than it came, only a scroll could do that; its own
    /// group of near sets may be a little under it.
    fn left(&self, need: f64, worth: f64) -> f64 {
        if worth < -100.0 * WIDTH {
            return f64::INFINITY;
        }
        self.at((need - worth).min((self.0.len() - 1) as f64 * STEP))
    }

    /// this much of the other
    fn mixed(&self, o: &Need, part: f64) -> Need {
        let mix = |a: &[f64], b: &[f64]| {
            let line = |(a, b): (&f64, &f64)| between(*a, *b, part);
            a.iter().zip(b).map(line).collect()
        };
        Need(mix(&self.0, &o.0), mix(&self.1, &o.1))
    }

    /// from (% CP, gold) of sure sets
    pub fn of(sets: impl Iterator<Item = (f64, f64)>, far: f64) -> Need {
        let mut v = vec![f64::INFINITY; Need::len(far)];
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

/// an upgrade done the best way at some prices
struct Done {
    gold: f64,
    mean: [f64; HONED],
    /// each use and its chance, by material with any owned
    uses: [Vec<(f64, f64)>; HONED],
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

/// parts of the target that prices are tuned for, and how many near those of the best plan are tried in how many passes
const NEEDS: [f64; 9] = [0.04, 0.09, 0.125, 0.19, 0.25, 0.375, 0.5, 0.7, 1.0];
const NEARBY: usize = 4;
const PASSES: i32 = 5;
/// how far apart in ln prices to plan again by are
const APART: f64 = 0.5;

/// The cheapest sets of sure upgrades with owned stock, by prices tuned to it: a material counted under its
/// market price is as good as partly owned. Every set met is scored at its real mean cost.
#[derive(Clone)]
pub struct Sure {
    /// % CP planned up to
    pub far: f64,
    pub need: Need,
    /// no sure plan for this need costs less, replanned after every tap or not (Proposition 12), but for gains rounded
    /// down to STEP; `bound.rs` has it for a whole plan
    pub bound: Need,
    /// at market prices, the stock only counted once the set is chosen
    pub blind: Need,
    pub honing: Vec<Honing>,
    pub purchases: Vec<Plan>,
    /// skill gems worn and engravings' steps before any of them
    worn: (Vec<usize>, Vec<usize>),
    pub tried: Vec<Amounts>,
}

pub(crate) fn kind(piece: usize) -> Honed {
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
            uses: Default::default(),
        };
        for o in &step.outcomes {
            done.gold += o.p * o.gold;
            (0..HONED).for_each(|m| done.mean[m] += o.p * o.used[m]);
        }
        for m in (0..HONED).filter(|m| stock.0[*m] > 0.0 && done.mean[*m] > 0.0) {
            done.uses[m] = step.outcomes.iter().map(|o| (o.used[m], o.p)).collect();
        }
        done
    }
}

/// how much of a material all of them use, told up to what is owned
fn use_of(all: &[&Done], m: usize, own: f64) -> Coarse {
    let uses = all.iter().map(|d| &d.uses[m][..]);
    let uses: Vec<_> = uses.filter(|u| !u.is_empty()).collect();
    Coarse::sum(&uses, CELLS, own)
}

/// real mean cost: upgrades are independent, so each material's use is followed by itself up to what is owned
fn real(all: &[&Done], market: &Market, stock: &Stock) -> f64 {
    let mut gold: f64 = all.iter().map(|d| d.gold).sum();
    for m in 0..HONED {
        let mean: f64 = all.iter().map(|d| d.mean[m]).sum();
        gold += market.materials[m] * mean;
        let own = stock.0[m];
        if own > 0.0 {
            let uses = use_of(all, m, own);
            // of the units before a rise, those not left over
            let saved = |(units, by): (f64, f64)| by * (units - uses.left_over(units).0);
            gold -= market.rises(m, own).map(saved).sum::<f64>();
        }
    }
    gold
}

/// When an upgrade under way is planned again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Within {
    Never,
    /// When the game's streak of taps ends: one setting, no juice or all of it, until it succeeds or something
    /// owned runs out or gets dearer.
    Streak,
    Tap,
    /// By tables of the weapon and vambrace, and of the armour, one after the other (`groups.rs`); by streaks where
    /// nothing is owned or the first plan is clearly cheaper.
    Groups,
}

/// how groups are followed: to choose, and to play
const ROUGH: Steps = [8, 12, 20, 600];
const PLAYED: Steps = [16, 24, 20, 600];
/// states that cost over so much of a plan, and what the stock is worth, above the least at one price each aren't solved
const FAR: f64 = 0.1;
/// chance of an end under which what comes after it is only guessed
const RARE: f64 = 0.002;
/// most prices of fusion tried
const PRICED: usize = 3;
/// Tables are played that say they cost up to this part more than the first plan: they come out cheaper than they say, and
/// streaks can't play every plan.
const OVER: f64 = 0.02;
/// gold for what can't be done
const NEVER: f64 = 1e12;
/// parts of the furthest need that tables are asked for
const TABLED: [f64; 6] = [0.06, 0.125, 0.25, 0.5, 0.75, 1.0];

/// What honing by tables is for.
#[derive(Clone, Copy)]
enum Goal<'a> {
    /// all that is needed, when everything else is done
    Last,
    /// Before all else, which alone costs so much by need. Planned as if no honing followed, but only played until a level
    /// would be begun on bought stones: from there on it teaches nothing that the rest could use.
    First(&'a Need),
}

/// Where a play is: Artisan's of each piece, the chance that its next level had not come by now, and boxes still closed.
#[derive(Clone)]
struct Begun {
    artisan: [usize; 8],
    kept: [f64; 8],
    closed: Option<Closed>,
}

const FRESH: Begun = Begun {
    artisan: [0; 8],
    kept: [1.0; 8],
    closed: None,
};

impl Begun {
    /// Uses materials: gold for the boxes opened for it, which come before `at` in what is done.
    fn used(&mut self, used: &Amounts, market: &Market, luck: &mut Luck, at: usize) -> f64 {
        let closed = self.closed.as_mut();
        closed.map_or(0.0, |c| c.used(used, market, &mut luck.done, at))
    }

    /// Splits the closed boxes anew for these upgrades, if they come out cheaper then.
    fn split(&mut self, ups: &[(Honed, usize)], price: &Amounts, market: &Market, own: &mut Stock) {
        let Some(closed) = &self.closed else { return };
        let cost = |c: &Closed| {
            let stock = c.stock();
            let all: Vec<Done> = (ups.iter())
                .map(|u| Done::new(u.0, u.1, price, &stock))
                .collect();
            let gold = real(&all.iter().collect::<Vec<_>>(), market, &stock) + c.gold();
            (gold, all)
        };
        let (gold, all) = cost(closed);
        let mut still = Amounts::default();
        (0..HONED).for_each(|m| still[m] = all.iter().map(|d| d.mean[m]).sum());
        let new = closed.split(&still, market);
        if cost(&new).0 < gold - 1.0 {
            *own = new.stock();
            self.closed = Some(new);
        }
    }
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
    /// how much is used, by material with any owned
    uses: [Option<Coarse>; HONED],
    stock: Stock,
}

impl Later {
    fn new(all: &[&Done], stock: &Stock) -> Later {
        let uses = |m: usize| (stock.0[m] > 0.0).then(|| use_of(all, m, stock.0[m]));
        Later {
            gold: all.iter().map(|d| d.gold).sum(),
            mean: std::array::from_fn(|m| all.iter().map(|d| d.mean[m]).sum()),
            uses: std::array::from_fn(uses),
            stock: *stock,
        }
    }

    /// gold for a material's use, and for so much of it first, with this much left
    fn cost(&self, m: usize, left: f64, first: f64, market: &Market) -> f64 {
        let saved = |(units, by): (f64, f64)| {
            let over = match &self.uses[m] {
                Some(uses) if units > first => uses.left_over(units - first).0,
                _ => 0.0,
            };
            by * (units - over)
        };
        market.materials[m] * (first + self.mean[m]) - market.rises(m, left).map(saved).sum::<f64>()
    }

    /// What one more unit of a material costs on average with this much left, and all of them, if another plan uses so much
    /// of it on average and varies as this one does.
    fn short(&self, m: usize, mean: f64, left: f64, market: &Market) -> (f64, f64) {
        let varies = mean > 0.0 && self.mean[m] > 0.0;
        let uses = self.uses[m].as_ref().filter(|_| varies);
        // chance that so many units are enough, and those of them that are used
        let within = |units: f64| {
            let Some(uses) = uses else {
                return ((mean < units) as u8 as f64, mean.min(units));
            };
            let times = mean / self.mean[m];
            let units = (units / times).min(self.stock.0[m]);
            let (over, enough) = uses.left_over(units);
            (enough, times * (units - over))
        };
        let price = market.materials[m];
        market
            .rises(m, left)
            .fold((price, price * mean), |(one, all), (units, by)| {
                let (enough, used) = within(units);
                (one - by * enough, all - by * used)
            })
    }

    /// and the gold in all if an upgrade goes one of these ways before it
    fn after(&self, first: &[crate::system::Outcome], left: &Stock, market: &Market) -> f64 {
        let of = |o: &crate::system::Outcome| {
            let bought = |m| self.cost(m, left.0[m], o.used[m], market);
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
pub(crate) struct Bench {
    total: Part,
    orb: f64,
    start: Levels,
}

/// everything at one set of prices
pub(crate) struct Table {
    /// by kind of piece and level
    done: HashMap<(Honed, usize), Done>,
    start: Levels,
    /// % CP, gold at these prices, levels
    pub(crate) sets: Vec<(f64, f64, Levels)>,
}

impl Bench {
    pub(crate) fn new(c: &Character) -> Bench {
        Bench {
            total: c.total(),
            orb: c.orb(),
            start: PIECES.map(|p| c.slots[p].1 as u8),
        }
    }

    pub(crate) fn gain(&self, amplification: f64) -> f64 {
        let part = Part {
            amplification,
            ..Part::default()
        };
        100.0 * ((self.total + part).cp(self.orb) / self.total.cp(self.orb)).ln()
    }

    /// the cheapest sets at these prices up to a gain, exactly, with one piece left alone or none
    pub(crate) fn table(
        &self,
        price: &Amounts,
        stock: &Stock,
        far: f64,
        alone: Option<usize>,
    ) -> Table {
        let mut done: HashMap<(Honed, usize), Done> = HashMap::new();
        let all: f64 = (0..8)
            .map(|i| {
                let at = |l: usize| parts::honing(kind(i), l).amplification;
                at(25) - at(self.start[i] as usize)
            })
            .sum();
        let most = (0..=all as usize).find(|a| self.gain(*a as f64) > far);
        let most = most.map_or(all.ceil(), |a| a as f64);
        let mut sets = vec![(0.0, 0.0, self.start)];
        for i in 0..8 {
            let from = self.start[i] as usize;
            let base = parts::honing(kind(i), from).amplification;
            // a piece may pass the most needed by itself
            let mut next = Cheapest::new(most as usize + 1);
            let mut gold = 0.0;
            for l in from..=25 {
                if l > from {
                    let d = (done.entry((kind(i), l - 1)))
                        .or_insert_with(|| Done::new(kind(i), l - 1, price, stock));
                    gold += d.gold + (0..HONED).map(|m| price[m] * d.mean[m]).sum::<f64>();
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

/// By need, STEP by STEP from 0, the cheapest of these (% CP, gold) with what is bought to reach it: which, and gold.
fn joined(sets: impl Iterator<Item = (f64, f64)>, bought: &Need) -> Vec<(usize, f64)> {
    let n = bought.0.len();
    let mut by = vec![(f64::INFINITY, 0); n];
    for (i, (gain, gold)) in sets.enumerate() {
        let k = ((gain / STEP + 1e-9) as usize).min(n - 1);
        if gold < by[k].0 {
            by[k] = (gold, i);
        }
    }
    // what gains more than is needed is enough too
    let mut own = vec![true; n];
    for k in (0..n - 1).rev() {
        if by[k + 1].0 <= by[k].0 {
            (by[k], own[k]) = (by[k + 1], false);
        }
    }
    let mut best: Vec<(usize, f64)> = by.iter().map(|b| (b.1, b.0)).collect();
    for k in (0..n).filter(|k| own[*k]) {
        let (gold, i) = by[k];
        for (b, more) in best[k..].iter_mut().zip(&bought.0) {
            if gold + more < b.1 {
                *b = (i, gold + more);
            }
        }
    }
    best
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
        joined(self.sets.iter().map(|s| (s.0, s.1)), bought)
    }

    /// all levels up to these
    fn done(&self, to: &Levels) -> Vec<&Done> {
        (0..8)
            .flat_map(|i| (self.start[i] as usize..to[i] as usize).map(move |l| (kind(i), l)))
            .map(|up| &self.done[&up])
            .collect()
    }
}

impl Sure {
    /// `rounds` of tuning for each of a few targets
    pub fn new(c: &Character, market: &Market, stock: &Stock, rounds: usize, far: f64) -> Sure {
        Sure::more(c, market, stock, rounds, far, &[])
    }

    /// The same, looking at these prices too: with those of the best plans for a smaller stock, more is never dearer.
    pub fn more(
        c: &Character,
        market: &Market,
        stock: &Stock,
        rounds: usize,
        far: f64,
        also: &[Amounts],
    ) -> Sure {
        let bench = Bench::new(c);
        let purchases = purchases::frontier(c, market);
        let bought = Need::of(purchases.iter().map(|p| (100.0 * p.gain, p.gold)), far);
        let n = Need::len(far);
        let mut sure = Sure {
            far,
            need: Need(vec![f64::INFINITY; n], vec![]),
            bound: Need(vec![0.0; n], vec![]),
            blind: Need(vec![f64::INFINITY; n], vec![]),
            honing: vec![],
            purchases,
            worn: (
                purchases::worn(c),
                c.engravings.iter().map(|e| e.2).collect(),
            ),
            tried: vec![],
        };
        let place = |need: f64| ((need / STEP) as usize).max(1);
        let mut scored = vec![false; n];
        (needs(n, 10.0).into_iter()).for_each(|j| scored[j] = true);
        (NEEDS.iter()).for_each(|x| scored[place(x * far)] = true);
        // one set of prices: the cheapest honing for the needs at them, scored; mean use of the plan at each need
        let look = |price: Amounts, sure: &mut Sure| -> Vec<[f64; HONED]> {
            let at = sure.tried.len();
            sure.tried.push(price);
            let table = bench.table(&price, stock, far, None);
            let owned: f64 = (0..HONED).map(|m| stock.worth(m, price[m], market)).sum();
            let mut uses: Vec<[f64; HONED]> = vec![];
            let mut seen: HashMap<usize, [f64; HONED]> = HashMap::new();
            for (j, (best, gold)) in table.every(&bought).into_iter().enumerate() {
                sure.bound.0[j] = sure.bound.0[j].max(gold - owned);
                if !scored[j] || gold.is_infinite() {
                    uses.push([0.0; HONED]);
                    continue;
                }
                uses.push(*seen.entry(best).or_insert_with(|| {
                    let s = &table.sets[best];
                    let all = table.done(&s.2);
                    sure.honing.push(Honing {
                        gain: s.0,
                        gold: real(&all, market, stock),
                        levels: s.2,
                        at,
                    });
                    std::array::from_fn(|m| all.iter().map(|d| d.mean[m]).sum())
                }));
            }
            uses
        };
        let join = |honing: &[Honing]| {
            let all = joined(honing.iter().map(|h| (h.gain, h.gold)), &bought);
            Need(all.into_iter().map(|x| x.1).collect(), vec![])
        };
        let first = look(market.materials, &mut sure);
        sure.blind = join(&sure.honing);
        if stock.0[..HONED].iter().any(|x| *x > 0.0) {
            for need in NEEDS.map(|x| x * far) {
                let j = place(need);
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
        // the best sets changed by a level or two. With nothing left to hone or buy there are none.
        let owned = stock.0[..HONED].iter().any(|x| *x > 0.0);
        if rounds > 0 && owned && !sure.honing.is_empty() {
            let mut rng = StdRng::seed_from_u64(1);
            for pass in 0..PASSES {
                for need in NEEDS.map(|x| x * far) {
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
            for need in NEEDS.map(|x| x * far) {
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
        let n = (self.far / FINE).ceil() as usize + 1;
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
            real(&all, market, stock) + bought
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
                    gold: real(&all.iter().collect::<Vec<_>>(), market, stock),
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

    /// what is bought with the `i`th set of purchases
    fn log(&self, i: usize, done: &mut Vec<Act>) {
        let ((gems, books), to) = (&self.worn, &self.purchases[i]);
        if to.gems != *gems {
            done.push(Act::Gems(std::array::from_fn(|k| to.gems[k] as u8)));
        }
        for (k, (a, b)) in books.iter().zip(&to.books).enumerate() {
            done.extend((*a..*b).map(|_| Act::Book(k)));
        }
    }

    /// Hones by groups for real: levels in the end, gold paid, how much less than `planned` it was to cost, and the stock
    /// left; at the end nothing if clearly more. `after` is what is to pay by amplification, all that matters; `plan` what the
    /// first plan uses.
    #[allow(clippy::too_many_arguments)]
    fn by_groups(
        &self,
        start: Levels,
        after: &[f64],
        (planned, plan): (f64, &Later),
        prices: &[Amounts],
        market: &Market,
        stock: &Stock,
        goal: Goal,
        (begun, second): (&mut Begun, [Vec<(Honed, usize)>; 2]),
        luck: &mut Luck,
    ) -> Option<(Levels, f64, f64, Stock)> {
        let first_of_all = matches!(goal, Goal::First(_));
        let most = after.len() - 1;
        let from =
            |x: usize| -> Vec<f64> { (0..=most).map(|y| after[(x + y).min(most)]).collect() };
        // by group, what it costs at some prices by amplification, its stock taken off
        let alone = |price: &Amounts| {
            [0, 1].map(|g| -> Vec<f64> {
                let pieces = groups::pieces(g, &start);
                let costs = groups::costs(&start, &pieces, price, most);
                let own: f64 = groups::USES[g]
                    .iter()
                    .map(|m| stock.worth(*m, price[*m], market))
                    .sum();
                let all = groups::cheapest(&start, &pieces, &costs, most);
                all.into_iter().map(|x| x.min(NEVER) - own).collect()
            })
        };
        // what it and purchases cost after the other
        let then = |alone: &[f64]| -> Vec<f64> {
            let of = |a: usize| {
                let all = (0..=most).map(|b| alone[b] + after[(a + b).min(most)]);
                all.fold(NEVER, f64::min)
            };
            (0..=most).map(of).collect()
        };
        // the prices that say most, at one of fusion
        let priced = |fusion: f64| {
            let of = |price: &Amounts| {
                let mut price = *price;
                price[FUSION] = fusion;
                let alone = alone(&price);
                let armour = then(&alone[1]);
                let all = alone[0].iter().zip(&armour).map(|(a, b)| a + b);
                let least = all.fold(f64::INFINITY, f64::min);
                (least, price, [then(&alone[0]), armour])
            };
            let best = prices.iter().map(of).max_by(|a, b| a.0.total_cmp(&b.0));
            let (_, price, then) = best.unwrap();
            (price, then)
        };
        let make = |g: usize, price: &Amounts, then: &[f64], steps: Steps, stock: &Stock| {
            let given = Given {
                levels: start,
                market,
                stock,
                prices: price,
            };
            // the stock may make up for as much as it is worth
            let worth: f64 = groups::USES[g]
                .iter()
                .map(|m| stock.worth(*m, price[*m], market))
                .sum();
            Group::new(g, &given, then, FAR * planned + worth, steps, true)
        };
        // Fusion is shared, so it counts at what one more costs on average, which depends on how much is used. What so much
        // costs for real over that:
        let dear = market.materials[FUSION];
        let short = |used: f64, left: f64| plan.short(FUSION, used, left, market);
        let own = stock.0[FUSION];
        let more = |used: f64, fusion: f64| short(used, own).1 - fusion * used;
        // The first is told what the second really costs after every end that it comes to, with the fusion that is gone by
        // then. Ends not worked out yet are told too little, so that none is missed; those still left in the end are told
        // too much. Gold, use of fusion, and what it is told.
        let order = |first: usize, rough: &[Group; 2], then: &[f64], fusion: f64| {
            let usual = more(plan.mean[FUSION], fusion);
            let mut known: Vec<Option<(f64, f64)>> = vec![None; most + 1];
            // fusion used by the first, by end
            let mut gone = vec![0.0; most + 1];
            let cost = |k: (f64, f64), gone: f64| k.0 + more(gone + k.1, fusion) - usual;
            loop {
                let mut told = then.to_vec();
                for x in (0..=most).rev() {
                    // no less is to pay after less
                    let after = told.get(x + 1).map_or(told[x], |after| after.max(told[x]));
                    told[x] = known[x].map_or(after, |k| cost(k, gone[x]));
                }
                let mut chance = vec![0.0; most + 1];
                let used = rough[first].follow(&told, &mut chance).1;
                for x in (0..=most).filter(|x| chance[*x] > RARE) {
                    gone[x] = used[x] / chance[x];
                }
                let new = (0..=most).filter(|x| chance[*x] > RARE && known[*x].is_none());
                let new: Vec<usize> = new.collect();
                if new.is_empty() {
                    let mut least = f64::INFINITY;
                    for x in 0..=most {
                        let bought = least.min(after[x] - usual);
                        least = known[x].map_or(bought, |k| cost(k, gone[x]));
                        told[x] = least;
                    }
                    chance.fill(0.0);
                    let (gold, used) = rough[first].follow(&told, &mut chance);
                    let later = known.iter().zip(&chance);
                    let later = later.map(|(k, p)| p * k.map_or(0.0, |k| k.1));
                    let used = used.iter().sum::<f64>() + later.sum::<f64>();
                    return (gold + usual, used, told);
                }
                for x in new {
                    let (gold, used) = rough[1 - first].follow(&from(x), &mut vec![0.0; most + 1]);
                    known[x] = Some((gold, used.iter().sum()));
                }
            }
        };
        let mut fusion = short(plan.mean[FUSION], own).0;
        let mut best: Option<(f64, usize, Vec<f64>, Amounts, [Vec<f64>; 2], [Group; 2])> = None;
        for _ in 0..PRICED {
            let (price, then) = priced(fusion);
            let rough = [0, 1].map(|g| make(g, &price, &then[1 - g], ROUGH, stock));
            let [weapons, armour] = [0, 1].map(|g| order(g, &rough, &then[1 - g], fusion));
            let first = (armour.0 < weapons.0) as usize;
            let (gold, used, told) = if first == 0 { weapons } else { armour };
            let next = short(used, own).0;
            if best.as_ref().is_none_or(|b| gold < b.0) {
                best = Some((gold, first, told, price, then, rough));
            }
            if (next - fusion).abs() < 0.1 * dear {
                break;
            }
            fusion = (fusion + next) / 2.0;
        }
        let (_, first, mut told, price, then, rough) = best?;
        let (mut at, mut own, mut gold) = (start, *stock, 0.0);
        let (mut gave, mut saved) = (0, 0.0);
        for g in [first, 1 - first] {
            let group = if g == first {
                make(g, &price, &then[1 - g], PLAYED, stock)
            } else {
                // with the fusion that is left, and the boxes split by what this one needs
                let mut had = *stock;
                if !first_of_all && begun.closed.is_some() {
                    begun.split(&second[g], &price, market, &mut own);
                    had = own;
                }
                let used = rough[g].follow(&told, &mut vec![0.0; most + 1]).1;
                let price = priced(short(used.iter().sum(), own.0[FUSION]).0).0;
                make(g, &price, &told, PLAYED, &had)
            };
            let mut going = Going::new(&group, &told);
            if g == first {
                saved = planned - going.gold() - more(plan.mean[FUSION], price[FUSION]);
                if saved < -OVER * planned && !first_of_all {
                    return None;
                }
            }
            while let Some(streak) = going.next(&begun.artisan, &own) {
                let i = streak.piece;
                let up = Upgrade::new(kind(i), at[i] as usize);
                if first_of_all && begun.artisan[i] == 0 && own.0[groups::USES[g][0]] < up.stone {
                    break;
                }
                for guess in streak.then {
                    if luck.over() {
                        return Some((at, gold, saved, own));
                    }
                    let even = begun.artisan[i] < FULL;
                    let juice = if even { streak.juice } else { 0 };
                    let plan: &[usize] = if even { &[juice] } else { &[] };
                    let o = up.step(plan).outcomes[0].clone();
                    luck.done.push(Act::Tap(i, juice));
                    let here = luck.done.len() - 1;
                    gold += o.gold + own.cost(&o.used, market);
                    gold += begun.used(&o.used, market, luck, here);
                    own = own.less(&o.used);
                    let x = 1.0 - luck.of(i as u64, at[i] as u64) / begun.kept[i];
                    if luck.pick(x, &[o.p, 1.0 - o.p], &guess) == 0 {
                        (begun.artisan[i], begun.kept[i]) = (0, 1.0);
                        at[i] += 1;
                        going.done(i);
                        break;
                    }
                    begun.kept[i] *= 1.0 - o.p;
                    begun.artisan[i] += up.unit() * (up.juice + juice);
                }
            }
            gave += going.given();
            told = from(gave);
            if first_of_all {
                // this group can go on later, with what is left of its stock
                let pieces = groups::pieces(g, &at);
                let costs = groups::costs(&at, &pieces, &price, most);
                let left = groups::USES[g].map(|m| own.worth(m, price[m], market));
                let left = left.iter().sum::<f64>();
                let more = groups::cheapest(&at, &pieces, &costs, most);
                let of = |a: usize| {
                    let all = (0..=most - a).map(|b| more[b].min(NEVER) + told[a + b]);
                    all.fold(NEVER, f64::min) - left
                };
                told = (0..=most).map(of).collect();
            }
        }
        Some((at, gold, saved, own))
    }

    /// `by_groups` for a need: `after` and the first plan are worked out here.
    #[allow(clippy::too_many_arguments)]
    fn grouped(
        &self,
        (now, orb): (Part, f64),
        start: Levels,
        need: f64,
        (h, planned): (&Honing, f64),
        again: usize,
        market: &Market,
        stock: &Stock,
        goal: Goal,
        begun: &mut Begun,
        luck: &mut Luck,
    ) -> Option<(Levels, f64, f64, Stock)> {
        let reached = |part: Part| 100.0 * (part.cp(orb) / now.cp(orb)).ln();
        let buy = |from: Part| {
            let i = (self.purchases).partition_point(|p| reached(from + p.part) < need - 1e-9);
            self.purchases.get(i).map_or(f64::INFINITY, |p| p.gold)
        };
        let more = |i: usize| {
            let of = |l: usize| parts::honing(kind(i), l).amplification;
            of(25) - of(start[i] as usize)
        };
        let all = (0..8).map(more).sum::<f64>().round() as usize;
        let with = |x: usize| {
            let amplification = x as f64;
            now + Part {
                amplification,
                ..Part::default()
            }
        };
        let enough = (0..all).find(|x| reached(with(*x)) >= need - 1e-9);
        let then = |x: usize| match goal {
            Goal::First(rest) => {
                rest.at((need - reached(with(x))).min((rest.0.len() - 1) as f64 * STEP))
            }
            Goal::Last => buy(with(x)),
        };
        let after: Vec<f64> = (0..=enough.unwrap_or(all))
            .map(|x| then(x).min(NEVER))
            .collect();
        let prices = [vec![self.tried[h.at]], self.prices(need, again)].concat();
        let ups = [0..2, 2..8].map(|g: std::ops::Range<usize>| -> Vec<(Honed, usize)> {
            g.flat_map(|i| (start[i]..h.levels[i]).map(move |l| (kind(i), l as usize)))
                .collect()
        });
        let done: Vec<Done> = (ups.iter().flatten())
            .map(|u| Done::new(u.0, u.1, &prices[0], stock))
            .collect();
        let plan = Later::new(&done.iter().collect::<Vec<_>>(), stock);
        self.by_groups(
            start,
            &after,
            (planned, &plan),
            &prices,
            market,
            stock,
            goal,
            (begun, ups),
            luck,
        )
    }

    /// Honing before all else, by tables that are told what all else costs by need (`rest`): levels, gold paid and the stock
    /// left.
    #[allow(clippy::too_many_arguments)]
    fn first(
        &self,
        c: &Character,
        (rest, need): (&Need, f64),
        again: usize,
        market: &Market,
        stock: &Stock,
        begun: &mut Begun,
        luck: &mut Luck,
    ) -> Option<(Levels, f64, Stock)> {
        let start: Levels = PIECES.map(|p| c.slots[p].1 as u8);
        let (h, _, gold) = self.plan(need)?;
        let (now, plan) = ((c.total(), c.orb()), (h, gold));
        let goal = Goal::First(rest);
        let done = self.grouped(
            now, start, need, plan, again, market, stock, goal, begun, luck,
        )?;
        Some((done.0, done.1, done.3))
    }

    /// Ready for honing by tables (`Within::Groups`): with what needs cost so, which is less than by sets, by as much as
    /// the tables say for a few needs.
    pub fn tabled(mut self, c: &Character, market: &Market, stock: &Stock, again: usize) -> Sure {
        if !groups::owned(stock) {
            return self;
        }
        let start: Levels = PIECES.map(|p| c.slots[p].1 as u8);
        let now = (c.total(), c.orb());
        let part = |need: f64| {
            let (h, _, gold) = self.plan(need)?;
            let (goal, begun, luck) = (Goal::Last, &mut FRESH.clone(), &mut Luck::none());
            let first = (h, gold);
            let said = self.grouped(
                now, start, need, first, again, market, stock, goal, begun, luck,
            )?;
            Some(1.0 - said.2 / gold.max(1.0))
        };
        let parts: Vec<f64> = (TABLED.iter())
            .map(|x| part(x * self.far).unwrap_or(1.0))
            .collect();
        let by = |need: f64| {
            let x = need / self.far;
            let k = TABLED
                .partition_point(|t| *t < x)
                .clamp(1, TABLED.len() - 1);
            let (a, b) = (TABLED[k - 1], TABLED[k]);
            let f = ((x - a) / (b - a)).clamp(0.0, 1.0);
            parts[k - 1] * (1.0 - f) + parts[k] * f
        };
        for (step, gold) in [(STEP, &mut self.need.0), (FINE, &mut self.need.1)] {
            (gold.iter_mut().enumerate()).for_each(|(i, x)| *x *= by(i as f64 * step));
            // less is never dearer
            (1..gold.len())
                .rev()
                .for_each(|i| gold[i - 1] = gold[i - 1].min(gold[i]));
        }
        self
    }

    /// what is to pay by need with purchases alone
    pub fn bought(&self) -> Need {
        let all = self.purchases.iter().map(|p| (100.0 * p.gain, p.gold));
        Need::of(all, self.far)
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
        begun: &mut Begun,
        luck: &mut Luck,
    ) -> (f64, f64) {
        let reached = |part: Part| 100.0 * (part.cp(orb) / now.cp(orb)).ln();
        let bought = |left: f64| {
            let i = (self.purchases).partition_point(|p| 100.0 * p.gain < left - 1e-9);
            self.purchases.get(i).map_or(f64::INFINITY, |p| p.gold)
        };
        // the same by the real CP
        let place =
            |from: Part| (self.purchases).partition_point(|p| reached(from + p.part) < need - 1e-9);
        let buy = |from: Part| {
            let i = place(from);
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
            .map(|h| (h, h.gold + buy(now + honed(&h.levels))))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((h, planned)) = first.filter(|f| f.1.is_finite()) else {
            return (f64::INFINITY, 0.0);
        };
        // the boxes by what is needed now
        let mut own = *stock;
        if again > 0 {
            let ups =
                (0..8).flat_map(|i| (start[i]..h.levels[i]).map(move |l| (kind(i), l as usize)));
            begun.split(
                &ups.collect::<Vec<_>>(),
                &self.tried[h.at],
                market,
                &mut own,
            );
        }
        let stock = &own;
        if within == Within::Groups && groups::owned(stock) {
            let first = (h, planned);
            let grouped = self.grouped(
                (now, orb),
                start,
                need,
                first,
                again,
                market,
                stock,
                Goal::Last,
                begun,
                luck,
            );
            if let Some((at, mut gold, saved, _)) = grouped {
                if !luck.over() && left(&at) > 0.0 {
                    let i = place(now + honed(&at));
                    gold += self.purchases[i].gold;
                    self.log(i, &mut luck.done);
                }
                return (gold, saved);
            }
        }
        let within = match within {
            Within::Groups => Within::Streak,
            _ => within,
        };
        let (mut to, mut price) = (h.levels, self.tried[h.at]);
        let prices = self.prices(need, again);
        let (mut at, mut own) = (start, *stock);
        let (mut gold, mut saved) = (0.0, 0.0);
        loop {
            // a set may have a level more than it needs
            if luck.over() || left(&at) <= 0.0 {
                return (gold, saved);
            }
            let bench = Bench {
                total: now + honed(&at),
                orb,
                start: at,
            };
            let todo = bench.upgrades(&to);
            if todo.is_empty() {
                let i = place(now + honed(&at));
                let gold = gold + self.purchases[i].gold;
                self.log(i, &mut luck.done);
                return (gold, saved);
            }
            // the one whose cost varies most first: luck shows while there is something left to change
            let spread = |i: usize| {
                let up = Upgrade::new(kind(i), at[i] as usize);
                let best = up.best(&price);
                let plan = up.plan(begun.artisan[i], |a| best.juice(a));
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
            let (rest, end) = (later(&others, &price, &own), buy(now + honed(&to)));
            // One luck a level, however it is tapped: it comes once the chance that it had not falls below `x`.
            let x = luck.of(i as u64, at[i] as u64);
            let even = |kept: f64| 1.0 - x / kept;
            // with nothing owned a plan by tap has nothing to change, but a streak has one setting only
            if again > 0 && (within == Within::Streak || within == Within::Tap && owns(&own)) {
                // the best plan without it, worked out when first needed
                let without = |own: &Stock| {
                    let still = left(&at);
                    let cheap = Need(
                        (0..Need::len(still))
                            .map(|j| bought(j as f64 * STEP))
                            .collect(),
                        vec![],
                    );
                    (prices.iter())
                        .map(|p| {
                            let table = bench.table(p, own, still + 0.5, Some(i));
                            let set = table.sets[table.best(still, &cheap).0].2;
                            let later = later(&bench.upgrades(&set), p, own);
                            (later, buy(now + honed(&set)), set, *p)
                        })
                        .min_by(|a, b| {
                            let gold = |x: &(Later, f64, Levels, Amounts)| {
                                x.0.after(&NOTHING, own, market) + x.1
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
                        let from = begun.artisan[i];
                        let plans: Vec<Vec<usize>> = if within == Within::Tap {
                            ways.iter().map(|w| up.plan(from, |a| w.juice(a))).collect()
                        } else {
                            // none, all of it, and all until juice gets dearer
                            let m = up.juice_material;
                            let rises = market.rises(m, own.0[m]);
                            let last = rises.map(|r| (r.0 / up.juice as f64) as usize);
                            let last = [0].into_iter().chain(last).chain([usize::MAX]);
                            let lasts = |n: usize| {
                                let k = std::cell::Cell::new(0);
                                up.plan(from, |_| up.juice * (k.replace(k.get() + 1) < n) as usize)
                            };
                            last.map(lasts).collect()
                        };
                        let cost = |plan: &Vec<usize>| {
                            let step = up.step(plan);
                            rest.after(&step.outcomes, &own, market) + end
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
                            w.0.after(&NOTHING, &own, market) + w.1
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
                    (luck.done).push(Act::Tap(i, plan.first().copied().unwrap_or(0)));
                    let (had, here) = (own, luck.done.len() - 1);
                    gold += o.gold + own.cost(&o.used, market);
                    gold += begun.used(&o.used, market, luck, here);
                    own = own.less(&o.used);
                    plan = plan.get(1..).unwrap_or_default().to_vec();
                    let go_on = up.step(&plan).outcomes;
                    let guess =
                        [&NOTHING[..], &go_on[..]].map(|then| rest.after(then, &own, market));
                    if luck.pick(even(begun.kept[i]), &[o.p, 1.0 - o.p], &guess) == 0 {
                        done = true;
                        break;
                    }
                    begun.kept[i] *= 1.0 - o.p;
                    begun.artisan[i] += up.unit() * (up.juice + o.used[up.juice_material] as usize);
                    tapped = true;
                    let out = |m: &usize| {
                        let used = o.used[*m];
                        crate::system::runs_out(market.lots(*m), had.0[*m], used, used)
                    };
                    choose = within == Within::Tap || uses.iter().any(out);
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
                    rest.after(&[crate::system::Outcome { p: 1.0, ..*o }], &own, market)
                };
                let guess: Vec<f64> = step.outcomes.iter().map(guess).collect();
                let taps = luck.pick(even(begun.kept[i]), &p, &guess);
                let juice = |tap| plan.get(tap).copied().unwrap_or(0);
                let here = luck.done.len();
                (luck.done).extend((0..=taps).map(|tap| Act::Tap(i, juice(tap))));
                let o = &step.outcomes[taps];
                gold += o.gold + own.cost(&o.used, market);
                gold += begun.used(&o.used, market, luck, here);
                own = own.less(&o.used);
            }
            (begun.artisan[i], begun.kept[i]) = (0, 1.0);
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
            begun.split(&bench.upgrades(&to), &price, market, &mut own);
            let cost = |to: &Levels, price: &Amounts| {
                let all: Vec<Done> = (bench.upgrades(to).iter())
                    .map(|u| Done::new(u.0, u.1, price, &own))
                    .collect();
                real(&all.iter().collect::<Vec<_>>(), market, &own) + buy(now + honed(to))
            };
            let keep = cost(&to, &price);
            let mut best = (keep, to, price);
            let cheap = Need(
                (0..Need::len(still))
                    .map(|j| bought(j as f64 * STEP))
                    .collect(),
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

pub(crate) fn core(treasure: bool) -> usize {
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
        let mut full = Chain::slot(treasure, sold, market, others, c.orb(), &Rest::Price(0.0));
        for (_, grade, price) in market.whole.scrolls.iter().filter(|x| x.0 == name) {
            full.scrolls[grade - 1].0 = *price;
        }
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
        let of = |w: &Vec<f64>| w.iter().map(|w| -after.left(need, *w)).collect();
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
        let n = after[0].0.len();
        let mut v = vec![vec![0.0; n]; after.len()];
        let (mut last, mut each) = (0, 1);
        for i in needs(n, 2.0) {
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
                        between(values[k], values[k + 1], x - k as f64)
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

/// Played runs of cutting the astrogems that are owned and then buying more.
#[derive(Clone, Default)]
pub struct Runs {
    /// by price of CP that owned gems are cut at (`Buyer::played`): the one that is cheaper for a target is taken
    pub by: Vec<Played>,
    /// the most that gems can save (`Cap::certain`), by rising price of CP
    pub most: Vec<(f64, f64)>,
    /// curves of the least that a gain by gems costs (`least::curves`), every `LEAST` from 0; each bounds it
    pub least: Vec<Vec<f64>>,
}

/// Runs of one kind, until they cost more than is ever worth it.
#[derive(Clone)]
pub struct Played {
    /// To plan by, and others to be played: a plan must not know the luck of a play.
    pub plan: Vec<Vec<Stretch>>,
    pub play: Vec<Vec<Stretch>>,
    /// what buying comes to by steps gained, from each half of `plan`: a run is planned by the other half
    ahead: [Vec<Option<Ahead>>; 2],
    /// by steps, mean % CP gained at the first stretch that starts there or later
    starts: Vec<f64>,
    /// by how many owned gems are still to be cut, mean % CP and gold of those
    still: Vec<(f64, f64)>,
}

/// Buying until a gem is kept, once this much is gained: mean gold, and the chance of each gain in steps.
type Ahead = (f64, Vec<f64>);

/// By steps gained by gems: mean gold still to pay, and where buying is likely to stop and what 1% CP costs there.
pub struct Left {
    pub on: Vec<f64>,
    pub stops: Vec<(usize, f64)>,
}

/// stretches that a state goes by, if there are as many this near in % CP, and the fewest
const NEAR: usize = 48;
const OFF: f64 = 0.7;
const FEWEST: usize = 4;
/// how far off the end, in % CP, what a gem is worth then tells more than its gain
const FAR_OFF: f64 = 0.3;
/// fewest runs that weights are fitted to
const FITTED: f64 = 20.0;

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// runs of gems to plan by, of every rule
pub const PLANNED: u64 = 64;

impl Runs {
    /// Runs for a character as it is, so many to be played, with these owned gems, until 1% CP costs `most` or so much is
    /// gained. Some 5 ms a gem kept, and 10 s for the prices, of one thread.
    pub fn made(
        c: &Character,
        market: &Market,
        book: &Book,
        own: Own,
        play: u64,
        (most, far): (f64, f64),
        seed: u64,
    ) -> Runs {
        let (wearer, cores, worn) = buy::worn(c);
        if cores.iter().all(|c| *c == Core::NONE) {
            return Runs::default();
        }
        let mut buyer = Buyer::new(&wearer, cores, &worn, buy::prices(market), book);
        buyer.far = far.min(GEMS_FAR);
        buyer.epics = market.whole.epics.clone();
        let all = buyer.played(&worn, own, most, (PLANNED, play), seed);
        let by = all.into_iter().map(|[plan, play]| Played::new(plan, play));
        Runs {
            by: by.collect(),
            ..Default::default()
        }
    }

    /// From a file of `gate runs`, `gate caps` and `gate least`, by CP: the first runs to plan by, half of them at most
    /// (`RUNS=32`: so many), the others to play.
    pub fn read(file: &str) -> HashMap<i64, Runs> {
        let some = std::env::var("RUNS").map_or(PLANNED as usize, |x| x.parse().unwrap());
        #[derive(Deserialize)]
        struct Line {
            cp: f64,
            #[serde(default)]
            rule: usize,
            #[serde(default)]
            seed: u64,
            #[serde(default)]
            run: Option<Vec<([f64; 5], usize, Vec<(f64, f64)>, Vec<f64>)>>,
            #[serde(default)]
            most: Vec<(f64, f64)>,
            #[serde(default)]
            least: Vec<Vec<f64>>,
        }
        // by rule, runs and their numbers
        type Sets = BTreeMap<usize, Vec<(u64, Vec<Stretch>)>>;
        type Of = (Sets, Vec<(f64, f64)>, Vec<Vec<f64>>);
        let mut by: HashMap<i64, Of> = HashMap::new();
        for l in std::fs::read_to_string(file).unwrap().lines() {
            let line: Line = serde_json::from_str(l).unwrap();
            let mine = by.entry(line.cp.round() as i64).or_default();
            mine.1.extend(line.most);
            mine.2.extend(line.least);
            let Some(run) = line.run else { continue };
            let stretch = |(x, came, mut ways, luck): ([f64; 5], _, Vec<(f64, f64)>, _)| {
                let sum: f64 = ways.iter().map(|w| w.0).sum();
                ways.iter_mut().for_each(|w| w.0 /= sum);
                let [price, from, gain, gems, gold] = x;
                Stretch {
                    price,
                    from,
                    gain,
                    gems,
                    gold,
                    ways,
                    came,
                    lucky: luck,
                    ..Default::default()
                }
            };
            let set = mine.0.entry(line.rule).or_default();
            set.push((line.seed, run.into_iter().map(stretch).collect()));
        }
        let set = |mut runs: Vec<(u64, Vec<Stretch>)>| {
            // short ones are first in the file
            runs.sort_by_key(|r| r.0);
            let mut runs: Vec<_> = runs.into_iter().map(|r| r.1).collect();
            let play = runs.split_off(some.min(runs.len() / 2));
            Played::new(runs, play)
        };
        let runs = |(cp, (sets, mut most, least)): (i64, Of)| {
            most.sort_by(|a, b| a.0.total_cmp(&b.0));
            let by = sets.into_values().map(set).collect();
            (cp, Runs { by, most, least })
        };
        by.into_iter().map(runs).collect()
    }

    /// what is to pay if gems are played first, then the rest
    pub fn over(&self, after: &Need) -> Need {
        if self.by.is_empty() {
            return after.clone();
        }
        let of = |j: usize| {
            let by = self.by.iter().map(|r| r.mean(after, j as f64 * STEP));
            by.fold(f64::INFINITY, f64::min)
        };
        let mut v = vec![0.0; after.0.len()];
        let mut last = 0;
        for i in needs(v.len(), 10.0) {
            v[i] = of(i);
            for j in last + 1..i {
                v[j] = between(v[last], v[i], (j - last) as f64 / (i - last) as f64);
            }
            last = i;
        }
        Need(v, vec![])
    }

    /// The runs that are cheaper from this much gained on, by the plan, and how much of either luck to take off them.
    fn best(&self, after: &Need, need: f64, from: f64) -> Option<(usize, [f64; 2])> {
        let of = |(i, r): (usize, &Played)| {
            let all = Played::followed(r, None, after, need, from);
            let take = Played::weights(&all);
            let mean = all.iter().map(|x| x.0 - dot(take, x.1)).sum::<f64>() / all.len() as f64;
            (mean, (i, take))
        };
        let all = self.by.iter().enumerate().map(of);
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }

    /// The most that buying can save at a price of CP. It bends upwards in the price, so between two it is under the line.
    pub(crate) fn most(&self, g: f64) -> f64 {
        let Some(k) = self.most.iter().position(|x| x.0 >= g) else {
            // no core, no gems
            return if self.by.is_empty() {
                0.0
            } else {
                f64::INFINITY
            };
        };
        let (b, a) = (
            self.most[k],
            if k > 0 { self.most[k - 1] } else { (0.0, 0.0) },
        );
        a.1 + (b.1 - a.1) * (g - a.0) / (b.0 - a.0)
    }
}

impl Played {
    pub fn new(plan: Vec<Vec<Stretch>>, play: Vec<Vec<Stretch>>) -> Played {
        let bought = |r: &&Stretch| !r.owned;
        let half =
            |half: usize| (plan.iter().skip(half).step_by(2).flatten().filter(bought)).collect();
        let ahead = [0, 1].map(|h| Played::ahead(half(h)));
        let start = |i: usize| {
            let first = |r: &Vec<Stretch>| {
                let mut from = r.iter().filter(bought).map(|s| s.from);
                from.find(|x| *x >= i as f64 * STEP)
            };
            let all: Vec<f64> = plan.iter().filter_map(first).collect();
            all.iter().sum::<f64>() / all.len() as f64
        };
        let starts = (0..Need::len(GEMS_FAR)).map(start).collect();
        let own = plan.first().map_or(0, |r| Played::owned(r));
        let still = |left: usize| {
            let some = plan.iter().flat_map(|r| &r[own - left..own]);
            let (gain, gold) = some.fold((0.0, 0.0), |a, s| (a.0 + s.gain, a.1 + s.gold));
            (gain / plan.len() as f64, gold / plan.len() as f64)
        };
        let still = (0..=own).map(still).collect();
        Played {
            plan,
            play,
            ahead,
            starts,
            still,
        }
    }

    /// stretches of a run, from here on, that cut an owned gem; they come first, as many in every run
    fn owned(run: &[Stretch]) -> usize {
        run.iter().take_while(|s| s.owned).count()
    }

    /// What buying comes to by steps gained, as one half of the runs to plan by has it; none where no run was.
    pub fn chain(&self, half: usize) -> &[Option<(f64, Vec<f64>)>] {
        &self.ahead[half]
    }

    /// From where on a run is joined with this much gained: at the first stretch that starts there, which is this far on
    /// average. Not at the one that much lies in: that one tends to be a long one, picked by its own luck.
    pub fn enter(&self, gained: f64) -> f64 {
        let on = self.starts.partition_point(|x| *x <= gained + 1e-9);
        on.saturating_sub(1) as f64 * STEP
    }

    fn ahead(mut near: Vec<&Stretch>) -> Vec<Option<Ahead>> {
        near.sort_by(|a, b| a.from.total_cmp(&b.from));
        let at = |i: usize| {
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
            // gains come in jumps: hardly a run stops here, but it reads as one that does
            let (first, last) = (near.first()?.from, near.last()?.from);
            if to - from < FEWEST && first <= gained && gained <= last {
                let off = |s: &&Stretch| (s.from - gained).abs();
                while to - from < FEWEST.min(near.len()) {
                    let below = from.checked_sub(1).map(|k| off(&near[k]));
                    match (below, near.get(to).map(off)) {
                        (Some(b), a) if a.is_none_or(|a| b <= a) => from -= 1,
                        _ => to += 1,
                    }
                }
            }
            if to - from < FEWEST {
                return None;
            }
            let some = &near[from..to];
            let all = Need::len(GEMS_FAR);
            let mut chance = vec![0.0; all + 1];
            for (p, gain) in some.iter().flat_map(|s| &s.ways) {
                let x = (gain / STEP).min(all as f64 - 1.0);
                chance[x as usize] += p * (1.0 - x.fract());
                chance[x as usize + 1] += p * x.fract();
            }
            let n = some.len() as f64;
            // what leaves all as it was is only done again
            let on = n - chance[0];
            chance[0] = 0.0;
            chance.iter_mut().for_each(|p| *p /= on);
            chance.truncate(chance.iter().rposition(|p| *p > 0.0).map_or(0, |i| i + 1));
            Some((some.iter().map(|s| s.gold).sum::<f64>() / on, chance))
        };
        (0..Need::len(GEMS_FAR)).map(at).collect()
    }

    /// What is still to pay by gain, going on or not, whichever is less, with this much needed at the start; by the other
    /// half than the run's.
    pub fn left(&self, run: usize, after: &Need, need: f64) -> Left {
        let n = (need / STEP).ceil() as usize;
        let mut left = Left {
            on: vec![0.0; n + 1],
            stops: vec![(n, 0.0); n + 1],
        };
        let mut buys = vec![false; n + 1];
        for i in (0..n).rev() {
            // going back, less than was gained by then isn't asked for, and may not be planned
            let far = (after.0.len() - 1) as f64 * STEP;
            left.on[i] = after.at((need - i as f64 * STEP).min(far));
            left.stops[i].0 = i;
            let Some(Some((gold, chance))) = self.ahead[1 - run % 2].get(i) else {
                continue;
            };
            let ways = || chance.iter().enumerate().filter(|w| *w.1 > 0.0);
            let then = ways().map(|(k, p)| p * left.on[(i + k).min(n)]);
            let going = gold + then.sum::<f64>();
            let gain = ways().map(|(k, p)| p * k as f64).sum::<f64>().max(1.0);
            let price = gold / (gain * STEP);
            left.stops[i].1 = price;
            if going < left.on[i] {
                (left.on[i], buys[i]) = (going, true);
                let next = (i + gain.round() as usize).min(n);
                left.stops[i] = if buys[next] {
                    left.stops[next]
                } else {
                    (next, price)
                };
            }
        }
        left
    }

    /// Buys as a run did for as long as that looks worth it, from `from` gained on, joined at the first stretch that
    /// starts at `begin` or later. Gold, % CP gained, and the luck in it,
    /// how much more is to pay after the gems that came than on average, told in two ways: by their gain, which knows
    /// the target; and by what they are worth in the end, which knows more than the gain, while that is far off.
    fn follow(
        &self,
        run: &[Stretch],
        left: &Left,
        after: &Need,
        need: f64,
        (from, begin): (f64, f64),
    ) -> (f64, f64, [f64; 2]) {
        let first = match begin > 0.0 {
            true => (run.partition_point(|s| s.from < begin)).max(Played::owned(run)),
            false => 0,
        };
        self.go_on(&run[first..], left, after, need, from).0
    }

    /// `follow` from the first stretch given, and how many were bought. A stretch may gain nothing, so a place in a run
    /// is not told by the gain.
    fn go_on(
        &self,
        run: &[Stretch],
        left: &Left,
        after: &Need,
        need: f64,
        from: f64,
    ) -> ((f64, f64, [f64; 2]), usize) {
        let (mut gold, mut gained, mut luck) = (0.0, from, [0.0; 2]);
        let on = |i: usize| left.on.get(i).copied().unwrap_or(0.0);
        // what is to pay with this much gained, once so many more owned gems are cut
        let then = |gained: f64, owned: usize| {
            let (gain, gold) = self.still[owned];
            let x = (gained + gain) / STEP;
            let line = between(on(x as usize), on(x as usize + 1), x.fract());
            (gold + line.min(after.at(need - gained - gain))).min(after.at(need - gained))
        };
        let (mut count, mut owned) = (0, Played::owned(run));
        for s in run {
            owned = owned.saturating_sub(1);
            let mean: f64 = s.ways.iter().map(|w| w.0 * then(gained + w.1, owned)).sum();
            let (go_on, stop) = (s.gold + mean, after.at(need - gained));
            // a free cut that may bring nothing is still made
            if gained >= need || go_on > stop || (go_on == stop && !s.owned) {
                break;
            }
            gold += s.gold;
            // no guess where one has no end
            if mean.is_finite() {
                luck[0] += then(gained + s.ways[s.came].1, owned) - mean;
            }
            let (end, price) = left.stops[((gained / STEP) as usize).min(left.stops.len() - 1)];
            let far = 1.0 - (-(end as f64 * STEP - gained).max(0.0) / FAR_OFF).exp();
            if !s.lucky.is_empty() {
                luck[1] -= far * s.lucky_at(price);
            }
            gained += s.gain;
            count += 1;
        }
        ((gold, gained, luck), count)
    }

    /// How much of either luck to take off, for the least noise (control variates by regression). By other runs than it is
    /// used on: each luck is 0 on average, so whatever they say the mean stays right.
    fn weights(runs: &[(f64, [f64; 2])]) -> [f64; 2] {
        let n = runs.len() as f64;
        let mean = runs.iter().map(|r| r.0).sum::<f64>() / n;
        // or some never get there
        if n < FITTED || !mean.is_finite() {
            return [1.0, 0.0];
        }
        let sum = |f: &dyn Fn(&(f64, [f64; 2])) -> f64| runs.iter().map(f).sum::<f64>();
        let of = |i: usize, j: usize| sum(&|r| r.1[i] * r.1[j]);
        let to = |i: usize| sum(&|r| (r.0 - mean) * r.1[i]);
        let (a, b, c, x, y) = (of(0, 0), of(0, 1), of(1, 1), to(0), to(1));
        let det = a * c - b * b;
        // under a gold luck is rounding, as where what comes after is flat, and any weight would fit it
        match (a > n, c > n) {
            (true, true) if det > 1e-6 * a * c => [(x * c - y * b) / det, (y * a - x * b) / det],
            (true, _) => [x / a, 0.0],
            (_, true) => [0.0, y / c],
            _ => [0.0; 2],
        }
    }

    /// the runs of a half of the plan, or all, followed from this much gained: gold in all and luck
    fn followed(
        &self,
        half: Option<usize>,
        after: &Need,
        need: f64,
        from: f64,
    ) -> Vec<(f64, [f64; 2])> {
        let left = [0, 1].map(|run| self.left(run, after, need));
        (self.plan.iter().enumerate())
            .filter(|(r, _)| half.is_none_or(|h| r % 2 == h))
            .map(|(r, run)| {
                let from = (from, self.enter(from));
                let (gold, gained, luck) = self.follow(run, &left[r % 2], after, need, from);
                (gold + after.at(need - gained), luck)
            })
            .collect()
    }

    /// mean gold, followed from the start
    fn mean(&self, after: &Need, need: f64) -> f64 {
        let take = [1, 0].map(|half| Played::weights(&self.followed(Some(half), after, need, 0.0)));
        let all = self.followed(None, after, need, 0.0);
        let of = |(r, x): (usize, &(f64, [f64; 2]))| x.0 - dot(take[r % 2], x.1);
        // where next to nothing is to pay, luck taken off few runs can be more
        (all.iter().enumerate().map(of).sum::<f64>() / all.len() as f64).max(0.0)
    }
}

/// parts of the market price an owned core is counted at in `bound.rs`
pub const PARTS: [f64; 6] = [0.0, 0.1, 0.25, 0.45, 0.7, 1.0];

/// one after another
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Turn {
    /// Honing for as long as owned stones last, then all else planned anew; the rest of it is done last.
    Honing,
    /// the relic and the seal, or the accessories, slot by slot; each kind has its own cores
    Slots(bool),
    Gems,
}

/// A turn as planned; not honing, which is planned by itself (`Sure::first`).
struct Stage {
    /// what is to pay after it
    after: Need,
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

/// What a plan is made with, and what is owned.
pub type With<'a> = (&'a Sure, &'a Runs, &'a Market, &'a Stock);

/// A turn planned by what is to pay after it, and what is to pay before it.
fn planned(
    turn: Turn,
    after: Need,
    slots: &mut [Slot],
    (_, runs, market, _): With,
    stock: &Stock,
) -> (Need, Stage) {
    let Turn::Slots(treasure) = turn else {
        let now = runs.over(&after);
        let (by, grid) = (vec![], vec![]);
        return (now, Stage { after, by, grid });
    };
    let grid = grid(stock.0[core(treasure)]);
    let mut by = vec![vec![after.clone(); grid.len()]];
    for s in slots.iter_mut().rev().filter(|s| s.treasure == treasure) {
        s.core_at(1.0, market);
        by.push(s.over_cores(by.last().unwrap(), &grid));
    }
    by.reverse();
    let now = by[0].last().unwrap().clone();
    (now, Stage { after, by, grid })
}

/// The next turn by measurement (`order.rs`), asked anew after each, and what is to pay after it by the order that the
/// rest would have now.
pub struct Rule {
    parts: Vec<(Turn, crate::order::Part)>,
    sure: Vec<f64>,
    /// in the order of `parts` instead, to compare with
    fixed: bool,
    /// what it is planned for; a play may own something else
    stock: Stock,
    /// boxes that are in that stock and not opened yet
    pub closed: Option<Closed>,
    /// turns planned from the last to the first, by what comes after them: purchases alone, or honing too
    known: RefCell<HashMap<(bool, Vec<Turn>), Rc<(Need, Stage)>>>,
}

impl Rule {
    pub fn new(c: &Character, slots: &mut [Slot], (sure, runs, market, stock): With) -> Rule {
        let gives = measure::sure(sure);
        let mut parts = vec![];
        if groups::owned(stock) {
            parts.push((Turn::Honing, measure::honed(sure, &gives, c, market, stock)));
        }
        for treasure in [true, false] {
            let part = measure::infused(slots, treasure, stock, market);
            parts.push((Turn::Slots(treasure), part));
        }
        if !runs.by.is_empty() {
            parts.push((Turn::Gems, measure::gems(runs)));
        }
        Rule {
            parts,
            sure: gives,
            fixed: false,
            stock: *stock,
            closed: None,
            known: RefCell::default(),
        }
    }

    pub fn fixed(order: &[Turn], stock: &Stock) -> Rule {
        Rule {
            parts: order.iter().map(|t| (*t, Default::default())).collect(),
            sure: vec![],
            fixed: true,
            stock: *stock,
            closed: None,
            known: RefCell::default(),
        }
    }

    /// after honing: the rest as it was measured
    fn honed(&self, sure: &Sure, stock: Stock) -> Rule {
        let parts = self.parts.iter().filter(|p| p.0 != Turn::Honing).cloned();
        Rule {
            parts: parts.collect(),
            sure: measure::sure(sure),
            fixed: self.fixed,
            stock,
            closed: None,
            known: RefCell::default(),
        }
    }

    pub fn turns(&self) -> Vec<Turn> {
        self.parts.iter().map(|p| p.0).collect()
    }

    /// what is left in order, the next one first
    pub fn order(&self, left: &[Turn], need: f64) -> Vec<Turn> {
        let some: Vec<&(Turn, crate::order::Part)> =
            self.parts.iter().filter(|p| left.contains(&p.0)).collect();
        if self.fixed {
            return some.iter().map(|p| p.0).collect();
        }
        // what is honed on owned stones is not sure any more
        let first = some.iter().find(|p| p.0 == Turn::Honing);
        let sure = |k: usize| self.sure[k] - first.map_or(0.0, |p| p.1.gain[k]);
        let m = Measured {
            prices: (0..measure::PRICES).map(measure::price).collect(),
            parts: some.iter().map(|p| p.1.clone()).collect(),
            sure: (0..measure::PRICES).map(sure).collect(),
        };
        m.order(need).into_iter().map(|k| some[k].0).collect()
    }

    /// what is to pay before these turns, and the first of them as planned
    fn stage(
        &self,
        bought: bool,
        order: &[Turn],
        slots: &mut [Slot],
        with: With,
    ) -> Rc<(Need, Stage)> {
        let key = (bought, order.to_vec());
        if let Some(x) = self.known.borrow().get(&key) {
            return x.clone();
        }
        let after = self.before(bought, &order[1..], slots, with);
        let x = Rc::new(planned(order[0], after, slots, with, &self.stock));
        self.known.borrow_mut().insert(key, x.clone());
        x
    }

    /// what is to pay before these turns
    fn before(&self, bought: bool, order: &[Turn], slots: &mut [Slot], with: With) -> Need {
        match (order.is_empty(), bought) {
            (true, true) => with.0.bought(),
            (true, false) => with.0.need.clone(),
            _ => self.stage(bought, order, slots, with).0.clone(),
        }
    }

    /// What is to pay with purchases as the only sure upgrades, in whichever order is cheapest: some end on a system that
    /// may not get there.
    fn alone(&self, some: &[Turn], slots: &mut [Slot], with: With) -> Need {
        let mut least = self.before(true, some, slots, with);
        for i in 0..some.len() {
            // each of them last, or first of two
            let mut other = some.to_vec();
            let last = other.remove(i);
            other.push(last);
            let gold = self.before(true, &other, slots, with);
            (least.0.iter_mut().zip(&gold.0)).for_each(|(a, b)| *a = a.min(*b));
        }
        least
    }

    /// what the plan says is to pay for a need
    pub fn gold(&self, need: f64, slots: &mut [Slot], with: With) -> f64 {
        let mut order = self.order(&self.turns(), need);
        order.retain(|t| *t != Turn::Honing);
        self.before(false, &order, slots, with).at(need)
    }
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

/// Sets of lines from the worst to the best, by what each is worth; as good ones (to rounding) by number, so that
/// all who ask get the same order.
pub fn by_worth(worth: &[f64]) -> Vec<usize> {
    let mut order: Vec<(i64, usize)> = (worth.iter().enumerate())
        .map(|(s, w)| ((w * 1e8).round() as i64, s))
        .collect();
    order.sort_unstable();
    order.into_iter().map(|x| x.1).collect()
}

/// infusions of a slot, over 700M gold, after which a play has failed
const TOO_MANY: usize = 100_000;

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
        let of = |after: &Need| after.left(self.need, worth);
        let i = self.grid.partition_point(|g| *g < left);
        if i == 0 {
            return -of(&self.after[0]);
        }
        let part = (left - self.grid[i - 1]) as f64 / (self.grid[i] - self.grid[i - 1]) as f64;
        -between(of(&self.after[i - 1]), of(&self.after[i]), part)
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
    let order = by_worth(here.worth.last().unwrap());
    // at the last phase most infusions change nothing
    let mut last = None;
    loop {
        if luck.over() {
            return ((phase, count, set), gold, n, true);
        }
        if n > TOO_MANY {
            return ((phase, count, set), f64::INFINITY, n, true);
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
        let all = || {
            [(up, chance), (stay, 1.0 - chance)].map(|((phase, count), chance)| {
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
            })
        };
        let ways = match last.take() {
            Some((same, ways)) if owned.is_none() && same == (phase, count, set) => ways,
            _ => all(),
        };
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
            luck.done.push(Act::Scroll(nth.0 as usize, k + 1));
            (phase, count) = (to + 1, 0);
            // a scroll's lines are a bin of their own
            set = slot.bin.iter().position(|b| *b == bin).unwrap();
            continue;
        }
        left = after;
        let from = (phase, count, set);
        let (which, what) = (nth.0 as usize, 100 + 2 * nth.0);
        let nth = (nth.1 + n) as u64;
        let x = luck.of(what, nth);
        let rises = luck.pick(x, &[chance, 1.0 - chance], &[ways[0].3, ways[1].3]);
        (phase, count) = [up, stay][rises];
        let (to, p, then, _) = &ways[rises];
        let x = luck.of(what + 1, nth);
        let came = luck.pick(x, p, then);
        luck.done.push(Act::Infuse(which));
        if came > 0 {
            luck.done.push(Act::Save(which));
        }
        set = to[came];
        last = Some((from, ways));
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

/// A plan for one target.
pub struct Planned {
    pub sure: Sure,
    pub slots: Vec<Slot>,
    pub rule: Rule,
    /// what is to pay in all
    pub gold: f64,
}

/// plays that show what the slots give, and how many times it is planned by them
const SHOWN: u64 = 12;
const AGAIN: usize = 2;
/// plays the last plan is checked by over this part of the most CP there is, where some may fall short
const CLOSE: (f64, u64) = (0.8, 64);

/// The most CP there is with everything in the model at its best, however dear: every piece at 25, all purchases, every
/// slot with the best lines at the last phase, and the best gems there can be in the cores worn, if any are bought.
pub fn most_cp(c: &Character, market: &Market, gems: bool) -> f64 {
    let orb = c.orb();
    let mut all = c.total();
    for p in PIECES {
        let k = Character::honed(p);
        all += parts::honing(k, 25) - parts::honing(k, c.slots[p].1);
    }
    for name in SLOTS {
        let treasure = Character::treasure(name);
        let (phase, lines) = c.infused(name);
        let others = all - parts::infusion(treasure, phase, &lines);
        let sets = (SETS.lines.iter()).map(|l| others + parts::infusion(treasure, PHASES, l));
        all = sets.max_by(|a, b| a.cp(orb).total_cmp(&b.cp(orb))).unwrap();
    }
    all += purchases::frontier(c, market).last().unwrap().part;
    if !gems {
        return all.cp(orb);
    }
    let wearer = Wearer::new(c.role(), all - c.grid(), orb);
    wearer.most(&buy::worn(c).1).exp()
}

/// Planned for a target of any size. Percentages of slots don't add up over much CP, so
/// each is planned on the character as those before it leave it on average, and the sure upgrades as all do; found
/// by playing the plan and planning again. An error if the target can't be reached. The runs of gems have to go on to the
/// target, whatever 1% CP costs there (`Runs::made`): one that ends before it makes the target look out of reach.
pub fn plan_to(
    c: &Character,
    market: &Market,
    stock: &Stock,
    runs: &Runs,
    target: f64,
    rounds: usize,
) -> Result<Planned, String> {
    let (goal, most) = (
        c.cp * (target / 100.0).exp(),
        most_cp(c, market, !runs.by.is_empty()),
    );
    if goal > most {
        return Err(format!(
            "{goal:.0} CP can't be reached from {:.0}: {most:.0} is the most with everything at its best",
            c.cp
        ));
    }
    let near = || {
        Err(format!(
            "{goal:.0} CP is too near the most there is, {most:.0}, or the runs of gems end too early: plays never end or fall short"
        ))
    };
    // by slot, and the slots as they are worked at
    let mut gave = [Part::default(); SLOTS.len()];
    let mut order: Vec<usize> = (0..SLOTS.len()).collect();
    let mut again = 0;
    loop {
        let on = |before: &[usize]| {
            let mut c = c.clone();
            c.more = before.iter().map(|k| gave[*k]).sum();
            c
        };
        let all = on(&order);
        let sure = Sure::new(&all, market, stock, rounds, target);
        let sure = sure.tabled(&all, market, stock, rounds);
        let mut slots: Vec<Slot> = (SLOTS.iter().enumerate())
            .map(|(k, name)| {
                let before = order.split(|o| *o == k).next().unwrap();
                Slot::new(&on(before), name, market, true, WIDTH)
            })
            .collect();
        let with = (&sure, runs, market, stock);
        let rule = Rule::new(&all, &mut slots, with);
        let gold = rule.gold(target, &mut slots, with);
        if !gold.is_finite() {
            return near();
        }
        again += 1;
        let mut sum = [Part::default(); SLOTS.len()];
        let close = again > AGAIN && goal > CLOSE.0 * most;
        for k in 0..if close { CLOSE.1 } else { SHOWN } {
            let luck = &mut Luck::new(u64::MAX, k);
            let kept = (0, Within::Never);
            let p = play(c, &rule, &mut slots, with, target, kept, luck);
            // the first plans may count on more than there is, not the last
            if again > AGAIN && !p.gold.is_finite() {
                return near();
            }
            (sum.iter_mut().zip(&p.gave)).for_each(|(s, g)| *s += *g);
        }
        if again > AGAIN {
            return Ok(Planned {
                sure,
                slots,
                rule,
                gold,
            });
        }
        gave = sum.map(|s| s * (1.0 / SHOWN as f64));
        let turns = rule.order(&rule.turns(), target);
        let of = |t: Turn| {
            (0..SLOTS.len()).filter(move |k| t == Turn::Slots(Character::treasure(SLOTS[*k])))
        };
        order = turns.into_iter().flat_map(of).collect();
    }
}

/// Gold really paid for this much CP, counted on the whole character: the turns, then the sure upgrades, and
/// what planning those again saves on average (`Sure::finish`). `with` has the stock that is owned; the
/// rule may be planned for another.
/// Each play has a run of buying gems of its own (`Played::play`), as long as there are as many.
pub fn play(
    c: &Character,
    rule: &Rule,
    slots: &mut [Slot],
    with: With,
    target: f64,
    again: (usize, Within),
    luck: &mut Luck,
) -> Paid {
    let mut paid = Paid::default();
    (paid.gold, paid.saved) = spend(c, rule, slots, with, target, again, luck, &mut paid);
    paid.score = paid.gold - luck.off;
    paid
}

/// What a play came to.
#[derive(Clone, Debug, Default)]
pub struct Paid {
    /// luck and all
    pub gold: f64,
    /// the same mean with the luck taken off (`Luck::pick`)
    pub score: f64,
    /// By run of gems that could have been played: gold for those and planned after them, luck taken off. The score has
    /// their mean, so plays that are scored by the same runs share an error (`judged`).
    /// Empty where one of them falls short of the target.
    pub runs: Vec<f64>,
    /// by the changes of plan, as planned
    pub saved: f64,
    /// After the gems and after every slot: the score so far and what the plan says is still to pay. Where it moves
    /// on average, the plan is wrong about that turn.
    pub along: Vec<(&'static str, f64)>,
    /// by `SLOTS`, what each gave
    pub gave: [Part; SLOTS.len()],
    pub back: Vec<Back>,
    /// % CP that infusion and gems left to the sure upgrades
    pub left: f64,
}

/// Mean score of some plays and its error: that of the plays, and that of the runs of gems they share.
pub fn judged(plays: &[Paid]) -> (f64, f64) {
    let of = |v: &[f64]| {
        let n = v.len() as f64;
        let mean = v.iter().sum::<f64>() / n;
        let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
        (mean, var / (n - 1.0).max(1.0))
    };
    let (mean, alone) = of(&plays.iter().map(|p| p.score).collect::<Vec<_>>());
    let runs = by_run(plays);
    let shared = if runs.is_empty() { 0.0 } else { of(&runs).1 };
    (mean, (alone + shared).sqrt())
}

/// `Paid::runs`, the mean over plays; a play without gems counts as 0
pub fn by_run(plays: &[Paid]) -> Vec<f64> {
    let mut all = vec![0.0; plays.iter().map(|p| p.runs.len()).max().unwrap_or(0)];
    for p in plays {
        (all.iter_mut().zip(&p.runs)).for_each(|(a, x)| *a += x / plays.len() as f64);
    }
    all
}

/// Going back once: to which slot in the order they were worked at, or the gems after them; infusions, % CP it gave, and
/// gold it was to save on average.
pub type Back = (usize, usize, f64, f64);

/// `BACK=0`: what was left is left for good
static BACK: LazyLock<bool> = LazyLock::new(|| std::env::var("BACK").map_or(true, |x| x != "0"));

/// A slot as it was left: which, where it is, and infusions so far.
struct Seen {
    slot: usize,
    at: At,
    n: usize,
}

/// what is to pay after a slot by owned cores left, and those
type After<'a> = (&'a [Need], &'a [usize]);

impl Seen {
    /// the slot for a turn from here, and the character without it
    fn here<'a>(
        &self,
        slot: &mut Slot,
        (after, grid): After<'a>,
        need: f64,
        (now, orb): (Part, f64),
        market: &Market,
    ) -> (Slot, Here<'a>, Part) {
        let treasure = slot.treasure;
        let part = |phase, set: usize| parts::infusion(treasure, phase, &SETS.lines[set]);
        let others = now - part(self.at.0, self.at.2);
        let worth = |p: usize| {
            let of = |s| 100.0 * ((others + part(p, s)).cp(orb) / now.cp(orb)).ln();
            (0..SETS.lines.len()).map(of).collect()
        };
        let here = Here {
            worth: (1..=slot.chain.worth.len()).map(worth).collect(),
            need,
            after,
            grid,
        };
        slot.core_at(1.0, market);
        (slot.turn(&here.worth, need), here, others)
    }

    /// owned cores left, in infusions' worth
    fn own(slot: &Slot, grid: &[usize], left: &Stock) -> usize {
        ((left.0[core(slot.treasure)] / CORES) as usize).min(*grid.last().unwrap())
    }

    /// what is to pay if it is worked at once more, then the rest
    fn cost(
        &self,
        slot: &mut Slot,
        rest: After,
        need: f64,
        now: (Part, f64),
        left: &Stock,
        market: &Market,
    ) -> f64 {
        let own = Seen::own(slot, rest.1, left);
        let (mut slot, ..) = self.here(slot, rest, need, now, market);
        let from = (self.at.0, self.at.1, slot.bin[self.at.2]);
        slot.set_rest(&rest.0[0], need);
        let (on, scroll) = if own > 0 {
            let owned = slot.owned((rest.0, rest.1, own), need, from, 1, true).1;
            owned.on(&slot.chain, owned.covers().min(own), from)
        } else {
            slot.chain.solve(Keep::Now).on(from)
        };
        -on.max(scroll.0)
    }

    /// Works at it until it is best left: gold, cores and all.
    #[allow(clippy::too_many_arguments)]
    fn work(
        &mut self,
        slot: &mut Slot,
        (after, grid): After,
        need: f64,
        (now, orb): (&mut Part, f64),
        (left, begun): (&mut Stock, &mut Begun),
        market: &Market,
        luck: &mut Luck,
    ) -> f64 {
        let (own, first) = (Seen::own(slot, grid, left), luck.done.len());
        let (mut slot, here, others) = self.here(slot, (after, grid), need, (*now, orb), market);
        let which = SLOTS.iter().position(|s| *s == slot.name).unwrap() as u64;
        let (mut paid, mut n) = (0.0, 0);
        loop {
            slot.set_rest(&after[0], need);
            let from = (self.at.0, self.at.1, slot.bin[self.at.2]);
            let owned =
                (own > n).then(|| slot.owned((after, grid, own - n), need, from, 1, true).1);
            let cores = owned.as_ref().map_or(0, |o| o.covers().min(own - n));
            let nth = (which, self.n + n);
            let (to, more, infused, done) =
                work_slot(&slot, &here, self.at, (cores, owned.as_ref()), nth, luck);
            (self.at, paid, n) = (to, paid + more, n + infused);
            if done {
                break;
            }
        }
        self.n += n;
        let (used, m) = (CORES * n as f64, core(slot.treasure));
        paid += n as f64 * GOLD[slot.treasure as usize];
        paid += (used - left.0[m]).max(0.0) * market.materials[m];
        let mut all = Amounts::default();
        all[m] = used;
        paid += begun.used(&all, market, luck, first);
        left.0[m] = (left.0[m] - used).max(0.0);
        *now = others + parts::infusion(slot.treasure, self.at.0, &SETS.lines[self.at.2]);
        paid
    }
}

/// Once honing on owned stones is over: the character, and what the rest is planned by.
struct Anew {
    c: Character,
    rule: Rule,
    sure: Sure,
}

#[allow(clippy::too_many_arguments)]
fn spend(
    c: &Character,
    rule: &Rule,
    slots: &mut [Slot],
    with: With,
    target: f64,
    again: (usize, Within),
    luck: &mut Luck,
    seen: &mut Paid,
) -> (f64, f64) {
    let (sure, runs, market, stock) = with;
    let (start, orb) = (c.total(), c.orb());
    let gained = |now: Part| 100.0 * (now.cp(orb) / start.cp(orb)).ln();
    let (mut now, mut gold, mut left) = (start, 0.0, *stock);
    let begun = &mut Begun {
        closed: rule.closed.clone(),
        ..FRESH
    };
    // where the run of gems and every slot were left
    let mut bought: Option<(usize, usize, f64, usize)> = None;
    let mut worked: Vec<Seen> = vec![];
    let mut honed: Option<Anew> = None;
    let mut todo = rule.turns();
    // tables alone can stop where stones have to be bought
    todo.retain(|t| *t != Turn::Honing || again.1 == Within::Groups);
    while !todo.is_empty() {
        let need = target - gained(now);
        if need <= 1e-9 || luck.over() {
            return (gold, 0.0);
        }
        let (rule, with) = match &honed {
            Some(h) => (&h.rule, (&h.sure, runs, market, stock)),
            None => (rule, with),
        };
        let mut order = rule.order(&todo, need);
        let turn = order[0];
        todo.retain(|t| *t != turn);
        if turn == Turn::Honing {
            // with nothing to learn it for, it is done with the sure upgrades
            if todo.is_empty() {
                break;
            }
            let told = (&rule.alone(&order[1..], slots, with), need);
            let mut all = c.clone();
            all.more = now - c.total();
            let done = with
                .0
                .first(&all, told, again.0, market, &left, begun, luck);
            // nothing tapped, nothing to plan anew
            let Some((to, paid, own)) = done.filter(|d| d.2.0 != left.0) else {
                continue;
            };
            // on the character without what else was gained: `hone` counts all it sees into the base attack
            let mut c = c.clone();
            (PIECES.iter().zip(to)).for_each(|(p, l)| c.hone(p, l as usize));
            now += c.total() - start;
            c.more = now - c.total();
            (gold, left) = (gold + paid, own);
            let need = target - gained(now);
            if need <= 1e-9 || luck.over() {
                return (gold, 0.0);
            }
            // a roll can leave a little more to do
            let sure = Sure::new(&c, market, &left, again.0, need + 0.5);
            honed = Some(Anew {
                rule: rule.honed(&sure, left),
                c,
                sure,
            });
            continue;
        }
        // honing that is still to come is planned with the sure upgrades
        order.retain(|t| *t != Turn::Honing);
        let known = rule.stage(false, &order, slots, with);
        let stage = &known.1;
        let Turn::Slots(treasure) = turn else {
            let (paid, gain) = if let Some((set, take)) = runs.best(&stage.after, need, 0.0) {
                let runs = &runs.by[set];
                let left = runs.left(0, &stage.after, need);
                let go = |run: &[Stretch]| runs.go_on(run, &left, &stage.after, need, 0.0);
                if let Some(k) = luck.nth(runs.play.len()) {
                    let ((gold, gain, off), n) = go(&runs.play[k]);
                    // The mean over all runs, from here to what is to pay after the gems, instead of what this one comes to.
                    let each = runs.play.iter().map(|r| {
                        let (gold, gain, off) = go(r).0;
                        gold - dot(take, off) + stage.after.at(need - gain)
                    });
                    seen.runs = each.collect();
                    let mean = seen.runs.iter().sum::<f64>() / seen.runs.len() as f64;
                    luck.off += dot(take, off);
                    // some run falls short, so the mean has no end: noisier without it, and as right
                    if mean.is_finite() {
                        luck.off += seen.runs[k] - mean;
                    } else {
                        seen.runs.clear();
                    }
                    bought = Some((set, k, gain, n));
                    luck.done.extend((0..n).map(|_| Act::Run(set)));
                    (gold, gain)
                } else {
                    // every way is walked through: a few runs stand for all
                    let ways: Vec<_> = runs.play.iter().take(16).map(|r| go(r).0).collect();
                    let guess = ways.iter().map(|w| w.0 + stage.after.at(need - w.1));
                    let guess: Vec<f64> = guess.collect();
                    let p = vec![1.0 / ways.len() as f64; ways.len()];
                    let way = ways[luck.pick(luck.of(99, 1), &p, &guess)];
                    (way.0, way.1)
                }
            } else {
                (0.0, 0.0)
            };
            gold += paid;
            // its gain is of the whole CP, orb and all, which gems don't raise
            let cp = now.cp(orb);
            now.log += ((cp * (gain / 100.0).exp() - orb) / (cp - orb)).ln();
            let still = stage.after.at(target - gained(now));
            seen.along.push(("gems", gold - luck.off + still));
            continue;
        };
        let mine = (0..slots.len()).filter(|i| slots[*i].treasure == treasure);
        for (k, i) in mine.collect::<Vec<_>>().into_iter().enumerate() {
            let need = target - gained(now);
            if need <= 0.0 || luck.over() {
                return (gold, 0.0);
            }
            // planned without cores, they are not counted either
            let after = &stage.by[k + 1];
            let slot = &mut slots[i];
            let at = (slot.phase, 0, slot.worn);
            let mut one = Seen { slot: i, at, n: 0 };
            let before = now;
            let rest = (&after[..], &stage.grid[..]);
            gold += one.work(
                slot,
                rest,
                need,
                (&mut now, orb),
                (&mut left, begun),
                market,
                luck,
            );
            seen.gave[i] += now - before;
            worked.push(one);
            let then = Here {
                worth: vec![],
                need: target - gained(now),
                after,
                grid: &stage.grid,
            };
            let own = Seen::own(slot, &stage.grid, &left);
            let still = -then.stop(own, 0.0);
            seen.along.push((slot.name, gold - luck.off + still));
        }
    }
    // Back to what was left, for as long as that costs less than the sure upgrades alone: to the slot, or the gems, that
    // saves most by itself. One best left as it is waits until something else has changed.
    let (c, sure) = honed.as_ref().map_or((c, sure), |h| (&h.c, &h.sure));
    let last = [sure.need.clone(), sure.need.clone()];
    let rest = (&last[..], &[0, usize::MAX / 4][..]);
    let mut idle = vec![false; worked.len() + 1];
    while *BACK {
        let need = target - gained(now);
        if need <= 0.0 || luck.over() {
            return (gold, 0.0);
        }
        let stop = sure.need.at(need);
        let mut best = (stop - 1.0, None);
        for (k, one) in worked.iter().enumerate().filter(|x| !idle[x.0]) {
            let cost = one.cost(&mut slots[one.slot], rest, need, (now, orb), &left, market);
            if cost < best.0 {
                best = (cost, Some(k));
            }
        }
        if let Some((rule, k, from, _)) = bought.filter(|_| !idle[worked.len()]) {
            let on = runs.by[rule].left(k, &sure.need, need + from).on;
            let cost = on.get((from / STEP) as usize).map_or(stop, |x| *x);
            if cost < best.0 {
                best = (cost, Some(worked.len()));
            }
        }
        let Some(k) = best.1 else { break };
        let (before, mut n) = (now, 0);
        if k < worked.len() {
            let one = &mut worked[k];
            n = one.n;
            let slot = &mut slots[one.slot];
            gold += one.work(
                slot,
                rest,
                need,
                (&mut now, orb),
                (&mut left, begun),
                market,
                luck,
            );
            seen.gave[one.slot] += now - before;
            n = one.n - n;
        } else {
            let (rule, k, from, at) = bought.unwrap();
            let (runs, need) = (&runs.by[rule], need + from);
            let left = runs.left(k, &sure.need, need);
            // the very run goes on where it was left
            let run = &runs.play[k][at..];
            let ((more, gain, off), n) = runs.go_on(run, &left, &sure.need, need, from);
            let all = runs.followed(None, &sure.need, need, from);
            luck.off += dot(Played::weights(&all), off);
            gold += more;
            let cp = now.cp(orb);
            now.log += ((cp * ((gain - from) / 100.0).exp() - orb) / (cp - orb)).ln();
            bought = Some((rule, k, gain, at + n));
            luck.done.extend((0..n).map(|_| Act::Run(rule)));
        }
        let gave = gained(now) - gained(before);
        seen.back.push((k, n, gave, stop - best.0));
        if gave > 0.0 {
            idle.fill(false);
        }
        idle[k] = true;
    }
    let need = target - gained(now);
    if need <= 0.0 || luck.over() {
        return (gold, 0.0);
    }
    seen.left = need;
    let start: Levels = PIECES.map(|p| c.slots[p].1 as u8);
    let (paid, saved) = sure.finish(now, orb, start, need, market, &left, again, begun, luck);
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
    use crate::bound::Bounds;
    use rayon::prelude::*;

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
        let sure = Sure::new(&c, &market, &Stock::default(), 0, 5.0);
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

    /// What a set costs with lots at rising prices, against every way that two upgrades can go.
    #[test]
    fn lots_cost_what_they_do() {
        let korea = Market::korea();
        let step = |l: usize| {
            let up = Upgrade::new(kind(0), l);
            let best = up.best(&korea.materials);
            up.step(&up.plan(0, |a| best.juice(a)))
        };
        let steps = [step(12), step(13)];
        for (taps, free) in [(5.0, 0.3), (20.0, 0.3), (20.0, 0.0), (20.0, 1.0)] {
            let up = Upgrade::new(kind(0), 12);
            let mut stock = Stock::default();
            stock.0[up.stone_material] = taps * up.stone;
            stock.0[up.juice_material] = taps * up.juice as f64;
            stock.0[FUSION] = taps * up.fusion;
            let (market, stock) = groups::tests::in_lots(&korea, &stock, free);
            let mut gold = 0.0;
            for a in &steps[0].outcomes {
                for b in &steps[1].outcomes {
                    let used = std::array::from_fn(|m| a.used[m] + b.used[m]);
                    gold += a.p * b.p * (a.gold + b.gold + stock.cost(&used, &market));
                }
            }
            let done = [12, 13].map(|l| Done::new(kind(0), l, &korea.materials, &stock));
            let done: Vec<&Done> = done.iter().collect();
            let found = real(&done, &market, &stock);
            let later = Later::new(&done, &stock).after(&NOTHING, &stock, &market);
            assert!(
                (found / gold - 1.0).abs() < 1e-3,
                "{taps} {free}: {found} {gold}"
            );
            assert!((later / found - 1.0).abs() < 1e-9);
        }
    }

    /// Luck that is only rounding fits any weight, which would ruin the runs that it is used on.
    #[test]
    fn rounding_has_no_weight() {
        let run = |i: usize| {
            let x = (i % 7) as f64 - 3.0;
            (1e6 + 1e4 * x, [1e-9 * x, 1e3 * x])
        };
        let [first, second] = Played::weights(&(0..42).map(run).collect::<Vec<_>>());
        assert!(first == 0.0 && (second - 10.0).abs() < 1e-6);
    }

    /// Gems in a made-up market, dearer by what is gained and nothing else: chance and steps of gain, gold of a stretch by
    /// steps gained.
    const WAYS: [(f64, usize); 3] = [(0.5, 5), (0.3, 15), (0.2, 40)];
    fn gold(i: usize) -> f64 {
        5e4 * (1.0 + (i as f64 * STEP).powi(2) / 3.0)
    }

    /// one run from these steps gained on
    fn made_up_from(mut i: usize, seed: u64) -> Vec<Stretch> {
        let (mut rng, mut out) = (StdRng::seed_from_u64(seed), vec![]);
        while i < Need::len(9.0) {
            let x: f64 = rng.random();
            let came = (x > 0.5) as usize + (x > 0.8) as usize;
            out.push(Stretch {
                from: i as f64 * STEP,
                gain: WAYS[came].1 as f64 * STEP,
                gold: gold(i),
                ways: WAYS.map(|(p, k)| (p, k as f64 * STEP)).to_vec(),
                came,
                ..Default::default()
            });
            i += WAYS[came].1;
        }
        out
    }

    /// Runs of buying there, to plan by and to play.
    fn made_up(plan: usize, play: usize) -> Runs {
        let mut rng = StdRng::seed_from_u64(1);
        let mut run = || made_up_from(0, rng.random());
        let mut some = |n: usize| (0..n).map(|_| run()).collect::<Vec<_>>();
        // the most they save at a price of CP
        let most = |cp: f64| {
            let n = Need::len(9.0);
            let mut save = vec![0.0; n + 41];
            for i in (0..n).rev() {
                let on = WAYS.map(|(p, k)| p * (cp * k as f64 * STEP + save[i + k]));
                save[i] = f64::max(on.iter().sum::<f64>() - gold(i), 0.0);
            }
            (cp, save[0])
        };
        Runs {
            by: vec![Played::new(some(plan), some(play))],
            most: (0..33).map(|k| most(1e4 * 1.25f64.powi(k))).collect(),
            ..Default::default()
        }
    }

    /// With gems bought by a rule, what no order of play can beat is under both orders of gems and one slot, and near.
    #[test]
    fn known_runs_are_under_any_order() {
        let (market, c) = (Market::korea(), account(5003.0).character);
        let (stock, runs) = (Stock::default(), made_up(200, 2000));
        let sure = Sure::new(&c, &market, &stock, 4, 8.0);
        for name in ["relic", "bracelet"] {
            let mut one = slots(&c, &market, true);
            one.retain(|s| s.name == name);
            let slot = Turn::Slots(one[0].treasure);
            let with = (&sure, &runs, &market, &stock);
            let mut by = |order: &[Turn]| {
                let rule = Rule::fixed(order, &stock);
                [1.0, 2.0, 4.0].map(|need| rule.gold(need, &mut one, with))
            };
            let both = [by(&[Turn::Gems, slot]), by(&[slot, Turn::Gems])];
            let mut under = Bounds::new(&c, &sure, one, &runs, &market, &stock).by_rules();
            for (k, need) in [1.0, 2.0, 4.0].into_iter().enumerate() {
                let least = f64::min(both[0][k], both[1][k]);
                let (gold, error, _) = under.foresight(need, 1000, 1);
                println!(
                    "{name} +{need}%: {:.0?}, no less than {gold:.0} +- {error:.0}",
                    both.map(|b| b[k])
                );
                assert!(gold < least + 4.0 * error && gold > 0.85 * least);
            }
        }
    }

    /// What buying first comes to there is known: plans from runs find it, plays pay it, and taking luck off leaves the
    /// mean alone.
    #[test]
    fn runs_are_worth_what_they_are() {
        // elsewhere: 300k a % CP and 400k more from 3% on
        let after = |need: f64| 3e5 * need.max(0.0) + if need > 3.0 { 4e5 } else { 0.0 };
        let after = Need(
            (0..Need::len(8.0))
                .map(|i| after(i as f64 * STEP))
                .collect(),
            vec![],
        );
        let runs = made_up(200, 4000);
        let planned = runs.over(&after);
        for need in [1.0, 3.2, 4.0, 8.0] {
            let n = (need / STEP).round() as usize;
            let mut exact = vec![0.0; n + 41];
            for i in (0..n).rev() {
                let on = gold(i) + WAYS.iter().map(|(p, k)| p * exact[i + k]).sum::<f64>();
                exact[i] = on.min(after.at(need - i as f64 * STEP));
            }
            let left = runs.by[0].left(0, &after, need);
            let of = |r: &Vec<Stretch>| {
                let (gold, gained, luck) = runs.by[0].follow(r, &left, &after, need, (0.0, 0.0));
                (gold + after.at(need - gained), luck)
            };
            // left early, as all else looked cheap, and gone on with
            let cheap = Need(after.0.iter().map(|x| 0.6 * x).collect(), vec![]);
            let early = runs.by[0].left(0, &cheap, need);
            let (mut on, mut stopped) = (vec![], 0);
            for r in &runs.by[0].play {
                let at = runs.by[0].follow(r, &early, &cheap, need, (0.0, 0.0)).1;
                let i = (at / STEP).round() as usize;
                stopped += (i < n) as usize;
                let (gold, gained, _) = runs.by[0].follow(r, &left, &after, need, (at, at - 1e-6));
                on.push(gold + after.at(need - gained) - exact[i]);
            }
            let m = on.iter().sum::<f64>() / on.len() as f64;
            let se = on.iter().map(|x| (x - m).powi(2)).sum::<f64>().sqrt() / on.len() as f64;
            println!(
                "+{need}%: {stopped} left early, gone on with {m:.0} +- {se:.0} of {:.0}",
                exact[0]
            );
            assert!(m.abs() < 4.0 * se + 0.01 * exact[0]);
            let all: Vec<_> = runs.by[0].play.iter().map(of).collect();
            let mean = |f: &dyn Fn(&(f64, [f64; 2])) -> f64| {
                let m = all.iter().map(f).sum::<f64>() / 4000.0;
                (
                    m,
                    (all.iter().map(|x| (f(x) - m).powi(2)).sum::<f64>()).sqrt() / 4000.0,
                )
            };
            let (raw, luck, score) = (mean(&|x| x.0), mean(&|x| x.1[0]), mean(&|x| x.0 - x.1[0]));
            println!(
                "{need}: exact {:.0}, planned {:.0}, paid {raw:.0?}, luck {luck:.0?}, less it {score:.0?}",
                exact[0],
                planned.at(need)
            );
            assert!((planned.at(need) / exact[0] - 1.0).abs() < 0.01);
            assert!((score.0 / exact[0] - 1.0).abs() < 0.01 && luck.0.abs() <= 4.0 * luck.1 + 1.0);
            assert!((raw.0 - exact[0]).abs() < 4.0 * raw.1 + 0.005 * exact[0]);
            assert!(raw.1 == 0.0 || score.1 < 0.5 * raw.1);
        }
    }

    /// Runs that begin with three owned gems, cut for nothing or for some gold: played so, they cost next to no more than the
    /// best there is with every state solved, and the luck taken off is fair.
    #[test]
    fn owned_gems_are_cut_first() {
        for fee in [0.0, 2e4] {
            let mut rng = StdRng::seed_from_u64(2);
            let mut with = |runs: &Vec<Vec<Stretch>>| -> Vec<Vec<Stretch>> {
                let mut one = |run: &Vec<Stretch>| {
                    let (mut from, mut out) = (0.0, vec![]);
                    for _ in 0..3 {
                        // half of them add nothing
                        let ways = vec![(0.5, 0.0), (0.5, 0.4)];
                        let came = rng.random_bool(0.5) as usize;
                        let gain = ways[came].1;
                        out.push(Stretch {
                            from,
                            gain,
                            gold: fee,
                            ways,
                            came,
                            owned: true,
                            ..Default::default()
                        });
                        from += gain;
                    }
                    // dearer by what is gained, whatever it came from
                    let i = (from / STEP).round() as usize;
                    let on = made_up_from(i, run.len() as u64 ^ rng.random::<u64>());
                    out.into_iter().chain(on).collect()
                };
                runs.iter().map(&mut one).collect()
            };
            let some = made_up(200, 4000);
            let runs = Played::new(with(&some.by[0].plan), with(&some.by[0].play));
            let after = Need(
                (0..Need::len(8.0)).map(|i| 3e5 * i as f64 * STEP).collect(),
                vec![],
            );
            for need in [1.0, 4.0, 8.0] {
                let n = (need / STEP).round() as usize;
                let stop = |i: usize| after.at(need - i.min(n) as f64 * STEP);
                let mut exact: Vec<f64> = vec![0.0; n + 41];
                for i in (0..n).rev() {
                    let on = gold(i) + WAYS.iter().map(|(p, k)| p * exact[i + k]).sum::<f64>();
                    exact[i] = on.min(stop(i));
                }
                for _ in 0..3 {
                    let then = exact.clone();
                    for i in 0..n {
                        exact[i] = (fee + 0.5 * then[i] + 0.5 * then[i + 20]).min(stop(i));
                    }
                }
                let left = runs.left(0, &after, need);
                let of = |r: &Vec<Stretch>| {
                    let (gold, gained, luck) = runs.follow(r, &left, &after, need, (0.0, 0.0));
                    (gold + after.at(need - gained), luck[0])
                };
                let all: Vec<_> = runs.play.iter().map(of).collect();
                let mean = |f: &dyn Fn(&(f64, f64)) -> f64| {
                    let m = all.iter().map(f).sum::<f64>() / 4000.0;
                    (
                        m,
                        all.iter().map(|x| (f(x) - m).powi(2)).sum::<f64>().sqrt() / 4000.0,
                    )
                };
                let (luck, score) = (mean(&|x| x.1), mean(&|x| x.0 - x.1));
                println!(
                    "fee {fee}, +{need}%: exact {:.0}, score {score:.0?}, luck {luck:.0?}",
                    exact[0]
                );
                assert!(luck.0.abs() < 4.0 * luck.1 + 1.0);
                assert!(score.0 > exact[0] - 4.0 * score.1 - 1.0);
                assert!(score.0 < 1.02 * exact[0] + 4.0 * score.1 + 1.0);
            }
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
        let sure = Sure::new(&a.character, &market, &stock, 4, 8.0);
        let mut slots = slots(&a.character, &market, true);
        let runs = Runs::default();
        let with = (&sure, &runs, &market, &stock);
        let rule = Rule::fixed(&[Turn::Slots(true), Turn::Slots(false)], &stock);
        let mut now = |need: f64| rule.gold(need, &mut slots, with);
        let fresh = super::slots(&a.character, &market, true);
        let mut under = Bounds::new(&a.character, &sure, fresh, &runs, &market, &stock);
        for i in 0..sure.need.0.len() {
            assert!(sure.bound.0[i] <= sure.need.0[i] + 1.0);
            assert!(sure.need.0[i] <= sure.blind.0[i] + 1.0);
            assert!(now(i as f64 * STEP) <= sure.need.0[i] + 1.0);
        }
        for (need, plan) in [1.0, 4.0].map(|need| (need, now(need))) {
            let price = under.by_price(need).0;
            let (hindsight, error, _) = under.foresight(need, 200, 1);
            println!(
                "{need}: at least {price:.0} by price, {hindsight:.0} +- {error:.0} in hindsight"
            );
            assert!(price < hindsight + 4.0 * error && hindsight < plan + 4.0 * error);
            let paid: Vec<f64> = (0..400)
                .map(|k| {
                    let (kept, luck) = ((0, Within::Never), &mut Luck::new(1, k));
                    play(&a.character, &rule, &mut slots, with, need, kept, luck).gold
                })
                .collect();
            let mean = paid.iter().sum::<f64>() / 400.0;
            let var = paid.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 400.0;
            let se = (var / 400.0).sqrt();
            println!("{need}: planned {plan:.0}, paid {mean:.0} +- {se:.0}");
            assert!((mean - plan).abs() < 4.0 * se + 0.02 * plan);
        }
    }

    /// What slots gave is told by slot, whichever are worked at first.
    #[test]
    fn gains_are_by_slot() {
        let (c, market) = (account(1979.0).character, Market::korea());
        let (stock, runs) = (Stock::default(), Runs::default());
        let sure = Sure::new(&c, &market, &stock, 2, 8.0);
        let mut slots = slots(&c, &market, true);
        for treasure in [true, false] {
            let rule = Rule::fixed(&[Turn::Slots(treasure)], &stock);
            let (with, kept) = ((&sure, &runs, &market, &stock), (0, Within::Never));
            let gave = play(&c, &rule, &mut slots, with, 8.0, kept, &mut Luck::new(1, 0)).gave;
            let gains = |k: usize| (c.total() + gave[k]).cp(c.orb()) > c.total().cp(c.orb());
            assert!((0..SLOTS.len()).any(gains));
            let mut others =
                (0..SLOTS.len()).filter(|k| Character::treasure(SLOTS[*k]) != treasure);
            assert!(!others.any(gains));
        }
    }

    /// With nothing sure left, owned materials or not, nothing sure gets anywhere.
    #[test]
    fn nothing_left_to_hone() {
        let a = account(5003.0);
        let mut c = a.character.clone();
        PIECES.iter().for_each(|p| c.hone(p, 25));
        c.wear_gems(vec![12; 11]);
        c.engrave(|e| e.iter_mut().for_each(|e| e.2 = 4));
        for stock in [Stock::default(), enough(&a)] {
            let sure = Sure::new(&c, &Market::korea(), &stock, 4, 8.0);
            let sure = sure.tabled(&c, &Market::korea(), &stock, 4);
            assert!(sure.need.at(0.0) == 0.0 && sure.need.at(0.1).is_infinite());
        }
    }

    /// Gold paid by some plays of honing alone, luck taken off, what they say was saved, and both with its error
    fn honed(
        a: &Account,
        sure: &Sure,
        need: f64,
        stock: &Stock,
        again: (usize, Within),
        n: u64,
    ) -> [f64; 4] {
        let c = &a.character;
        let start: Levels = PIECES.map(|p| c.slots[p].1 as u8);
        let play = |k| {
            let (market, luck) = (&Market::korea(), &mut Luck::new(1, k));
            let (now, orb) = (c.total(), c.orb());
            let begun = &mut FRESH.clone();
            let (gold, saved) =
                sure.finish(now, orb, start, need, market, stock, again, begun, luck);
            (gold - luck.off, saved)
        };
        let all: Vec<(f64, f64)> = (0..n).into_par_iter().map(play).collect();
        let mean = |f: &dyn Fn(&(f64, f64)) -> f64| all.iter().map(f).sum::<f64>() / n as f64;
        let both = mean(&|x| x.0 + x.1);
        let var = mean(&|x| (x.0 + x.1 - both).powi(2));
        let error = (var / n as f64).sqrt();
        [mean(&|x| x.0), mean(&|x| x.1), both, error]
    }

    fn enough(a: &Account) -> Stock {
        let mut all = a.stocks.iter();
        all.find(|s| s.name == "enough").unwrap().stock()
    }

    /// What planning again says it saved and gold paid add up to the first plan, so it does save it.
    #[test]
    fn planning_again_saves_what_it_says() {
        let market = Market::korea();
        let a = account(5003.0);
        let stock = Stock(enough(&a).0.map(|x| x * 0.7));
        let sure = Sure::new(&a.character, &market, &stock, 4, 8.0);
        for need in [1.0, 3.0] {
            let plan = sure.plan(need).unwrap().2;
            for again in [
                (0, Within::Never),
                (4, Within::Never),
                (4, Within::Streak),
                (4, Within::Tap),
                (4, Within::Groups),
            ] {
                let [paid, saved, both, se] = honed(&a, &sure, need, &stock, again, 40);
                println!(
                    "{need} {again:?}: plan {plan:.0}, paid {paid:.0}, saved {saved:.0}, both {both:.0} +- {se:.0}"
                );
                // tables may turn out a little cheaper than they say
                let under = if again.1 == Within::Groups {
                    0.025
                } else {
                    0.002
                };
                assert!(both < plan + 4.0 * se + 0.002 * plan);
                assert!(both > plan - 4.0 * se - under * plan);
            }
        }
    }

    /// The same by tables where fusion, which both share, is what runs out.
    #[test]
    fn tables_keep_their_word_without_fusion() {
        let market = Market::korea();
        for (cp, need) in [(2665.0, 3.0), (4519.0, 2.0), (9183.0, 4.0)] {
            let a = account(cp);
            for part in [0.0, 0.1, 0.3, 0.6] {
                let mut stock = Stock(enough(&a).0.map(|x| x * 3.0));
                stock.0[FUSION] *= part;
                let sure = Sure::new(&a.character, &market, &stock, 4, 8.0);
                let plan = sure.plan(need).unwrap().2;
                let again = (4, Within::Groups);
                let [paid, saved, both, se] = honed(&a, &sure, need, &stock, again, 48);
                println!(
                    "{cp} {part}: plan {plan:.0}, paid {paid:.0}, saved {saved:.0}, both {both:.0} +- {se:.0}"
                );
                assert!(both < plan + 4.0 * se + 0.002 * plan);
                assert!(both > plan - 4.0 * se - 0.025 * plan);
            }
        }
    }
}
