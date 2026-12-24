//! Everything together: the least mean gold to a target. ln CP is close to a sum over systems, so all that a plan
//! needs to know is how much CP is still needed: `Need`, gold by % CP (100 × ln) still to gain, one for every
//! target. Sure upgrades (honing, skill gems, books) make the first (`Sure`); a system of luck turns one into the
//! next (`Slot::over`, `Runs::over`), the last applied being played first.
use crate::astrogems::buy::Stretch;
use crate::character::{ACCESSORIES, ARMOUR, Character, TREASURES};
use crate::cp::Part;
use crate::honing::Upgrade;
use crate::infusion::{Action, CORES, Chain, GOLD, Keep, SETS};
use crate::parts::{self, Honed};
use crate::purchases::{self, Plan};
use crate::system::{ACCESSORY_CORE, Amounts, MATERIALS, Market, Rest, Stock, TREASURE_CORE};
use rand::Rng;
use rand::rngs::StdRng;
use std::collections::HashMap;

/// step of `Need` in % CP, and how far it goes
pub const STEP: f64 = 0.02;
pub const FAR: f64 = 9.0;
/// honing materials come first in `MATERIALS`
const HONED: usize = 5;
/// points an owned material's use is followed on
const GRID: usize = 64;

/// gold still to pay by % CP still needed, every STEP from 0
#[derive(Clone, Debug)]
pub struct Need(pub Vec<f64>);

impl Need {
    pub fn len() -> usize {
        (FAR / STEP).round() as usize + 1
    }

    /// between two steps on the line between them
    pub fn at(&self, need: f64) -> f64 {
        if need <= 0.0 {
            return 0.0;
        }
        let x = need / STEP;
        let i = x as usize;
        let last = self.0.len() - 1;
        if i >= last {
            return self.0[last];
        }
        let part = x - i as f64;
        if part < 1e-9 {
            return self.0[i];
        }
        self.0[i] * (1.0 - part) + self.0[i + 1] * part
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
        Need(v)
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
}

/// real mean cost: upgrades are independent, so each material's use is followed by itself up to what is owned
fn real(all: &[&Done], market: &Amounts, stock: &Stock) -> f64 {
    let mut gold: f64 = all.iter().map(|d| d.gold).sum();
    for m in 0..HONED {
        let mean: f64 = all.iter().map(|d| d.mean[m]).sum();
        let mut p = vec![0.0; GRID];
        p[0] = 1.0;
        for d in all.iter().filter_map(|d| d.short[m].as_ref()) {
            let mut next = vec![0.0; GRID];
            for (i, x) in p.iter().enumerate().filter(|x| *x.1 > 1e-12) {
                (next[i..].iter_mut().zip(d)).for_each(|(n, q)| *n += x * q);
            }
            p = next;
        }
        let unit = stock.0[m] / GRID as f64;
        let left: f64 = (p.iter().enumerate())
            .map(|(i, p)| p * (GRID - i) as f64 * unit)
            .sum();
        // bought: used less owned, plus what is left over
        gold += market[m] * (mean - stock.0[m] + left);
    }
    gold
}

/// the cheapest of each tiny step of gain, dearer ones that gain no more dropped
fn thin(mut all: Vec<(f64, f64, Levels)>, width: f64) -> Vec<(f64, f64, Levels)> {
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<(f64, f64, Levels)> = vec![];
    let mut least = f64::INFINITY;
    for x in all {
        if x.1 < least {
            least = x.1;
            match out.last_mut() {
                Some(l) if (l.0 / width).floor() == (x.0 / width).floor() => *l = x,
                _ => out.push(x),
            }
        }
    }
    out
}

impl Sure {
    /// `rounds` of tuning for each of a few targets
    pub fn new(c: &Character, market: &Market, stock: &Stock, rounds: usize) -> Sure {
        let purchases = purchases::frontier(c, market);
        Sure::with(c, market, stock, rounds, purchases)
    }

    pub fn with(
        c: &Character,
        market: &Market,
        stock: &Stock,
        rounds: usize,
        purchases: Vec<Plan>,
    ) -> Sure {
        let (total, orb) = (c.total(), c.orb());
        let start: Levels = PIECES.map(|p| c.slots[p].1 as u8);
        let gain = |amplification: f64| {
            let part = Part {
                amplification,
                ..Part::default()
            };
            100.0 * ((total + part).cp(orb) / total.cp(orb)).ln()
        };
        let bought = Need::of(purchases.iter().map(|p| (100.0 * p.gain, p.gold)));
        let n = Need::len();
        let mut sure = Sure {
            need: Need(vec![f64::INFINITY; n]),
            bound: Need(vec![0.0; n]),
            blind: Need(vec![f64::INFINITY; n]),
            honing: vec![],
            purchases,
            tried: vec![],
        };
        let mut seen: HashMap<(Levels, usize), ()> = HashMap::new();

        // one set of prices: the cheapest honing for every need at them, scored; mean use of the plan at each need
        let mut look = |price: Amounts, sure: &mut Sure| -> Vec<[f64; HONED]> {
            let at = sure.tried.len();
            sure.tried.push(price);
            let mut done: HashMap<(Honed, usize), Done> = HashMap::new();
            for (i, &from) in start.iter().enumerate() {
                for l in from as usize..25 {
                    let make = || Done::new(kind(i), l, &price, stock);
                    done.entry((kind(i), l)).or_insert_with(make);
                }
            }
            let cost = |d: &Done| d.gold + (0..HONED).map(|m| price[m] * d.mean[m]).sum::<f64>();
            let most = (0..).find(|a| gain(*a as f64) > FAR).unwrap() as f64;
            let mut sets = vec![(0.0, 0.0, start)];
            for i in 0..8 {
                let mut next = vec![];
                let base = parts::honing(kind(i), start[i] as usize).amplification;
                let mut gold = 0.0;
                for l in start[i] as usize..=25 {
                    if l > start[i] as usize {
                        gold += cost(&done[&(kind(i), l - 1)]);
                    }
                    let more = parts::honing(kind(i), l).amplification - base;
                    for (amp, paid, levels) in &sets {
                        let mut levels: Levels = *levels;
                        levels[i] = l as u8;
                        next.push((amp + more, paid + gold, levels));
                    }
                    if more > most {
                        break;
                    }
                }
                sets = thin(next, 0.5);
            }
            let sets: Vec<(f64, f64, Levels)> = (sets.into_iter())
                .map(|(a, g, l)| (gain(a), g, l))
                .collect();
            let owned: f64 = (0..HONED).map(|m| price[m] * stock.0[m]).sum();
            let of = |levels: &Levels| -> Vec<&Done> {
                (0..8)
                    .flat_map(|i| {
                        (start[i] as usize..levels[i] as usize).map(move |l| (kind(i), l))
                    })
                    .map(|k| &done[&k])
                    .collect()
            };
            let mut uses = vec![];
            let mut last = usize::MAX;
            for j in 0..n {
                let need = j as f64 * STEP;
                let of_set = |s: &(f64, f64, Levels)| {
                    // rounded up: the purchases must really reach it
                    let left = ((need - s.0) / STEP - 1e-9).ceil().max(0.0) as usize;
                    s.1 + bought.0[left]
                };
                let (best, gold) = (sets.iter().enumerate())
                    .map(|(i, s)| (i, of_set(s)))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap();
                sure.bound.0[j] = sure.bound.0[j].max(gold - owned);
                let s = &sets[best];
                if best != last {
                    last = best;
                    let all = of(&s.2);
                    let mut used = [0.0; HONED];
                    all.iter()
                        .for_each(|d| (0..HONED).for_each(|m| used[m] += d.mean[m]));
                    if seen.insert((s.2, at), ()).is_none() {
                        sure.honing.push(Honing {
                            gain: s.0,
                            gold: real(&all, &market.materials, stock),
                            levels: s.2,
                            at,
                        });
                    }
                    uses.push(used);
                } else {
                    uses.push(*uses.last().unwrap());
                }
            }
            uses
        };

        let join = |honing: &[Honing]| {
            let mut v = Need(vec![f64::INFINITY; n]);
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
            for need in [0.3, 0.7, 1.0, 1.5, 2.0, 3.0, 4.0, 5.5, 8.0] {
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
        sure.need = join(&sure.honing);
        sure
    }

    /// the cheapest set that really gives this much: honing and purchases by index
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

    /// its first infusions take owned cores
    pub fn owning(&mut self, stock: &Stock) {
        let t = self.treasure as usize;
        let cores = stock.0[[ACCESSORY_CORE, TREASURE_CORE][t]];
        self.chain.owned = (self.phase - 1, (cores / CORES) as usize, GOLD[t]);
    }

    /// against what comes after it, with this much needed
    pub fn set_rest(&mut self, after: &Need, need: f64) {
        for (stop, worth) in self.chain.stop.iter_mut().zip(&self.chain.worth) {
            for (s, w) in stop.iter_mut().zip(worth) {
                *s = -after.at(need - w);
            }
        }
    }

    /// what is to pay if this slot is worked at first, then the rest
    pub fn over(&mut self, after: &Need) -> Need {
        let of = |i: usize| {
            self.set_rest(after, i as f64 * STEP);
            -self.chain.solve(Keep::Now).value(self.phase, 0, self.set)
        };
        let mut v: Vec<f64> = (1..Need::len()).map(of).collect();
        v.insert(0, 0.0);
        Need(v)
    }
}

/// Played runs of buying astrogems, until they cost more than is ever worth it.
pub struct Runs(pub Vec<Vec<Stretch>>);

/// stretches of other runs that a state goes by, and how far off in % CP they may be
const NEAR: usize = 12;
const OFF: f64 = 0.7;

impl Runs {
    /// By steps gained: whether to go on, with this much needed at the start. Gems come in jumps, so what follows
    /// is taken from the nearest stretches of the other runs: no run knows its own luck.
    pub fn go(&self, run: usize, after: &Need, need: f64) -> Vec<bool> {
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
        go
    }

    /// Gold and % CP of a run that goes on by `go`; `fair` counts what a gain costs on average, not what it did:
    /// the same mean with far less luck.
    pub fn play(&self, run: usize, go: &[bool], fair: bool) -> (f64, f64) {
        let (mut gold, mut gained) = (0.0, 0.0);
        for s in &self.0[run] {
            if !go.get((s.from / STEP) as usize).is_some_and(|x| *x) {
                break;
            }
            gold += if fair { s.price * s.gain } else { s.gold };
            gained = s.from + s.gain;
        }
        (gold, gained)
    }

    /// what is to pay if gems are bought first, then the rest
    pub fn over(&self, after: &Need) -> Need {
        let of = |j: usize| {
            let need = j as f64 * STEP;
            let paid = |run: usize| {
                let (gold, gained) = self.play(run, &self.go(run, after, need), true);
                gold + after.at(need - gained)
            };
            (0..self.0.len()).map(paid).sum::<f64>() / self.0.len() as f64
        };
        let mut v: Vec<f64> = (1..Need::len()).map(of).collect();
        v.insert(0, 0.0);
        Need(v)
    }
}

/// Under what any order and any change of plan can do: every system gains what it can at one price of CP, and the
/// best such price is taken. The gems' part is of the break-even rule, not proved to be the most.
pub fn bound(sure: &Sure, slots: &mut [Slot], runs: &Runs) -> Need {
    let mut v = Need(vec![0.0; Need::len()]);
    for k in 0..=48 {
        let g = 1e4 * 10f64.powf(k as f64 / 16.0);
        let mut saved: f64 = (sure.bound.0.iter().enumerate())
            .map(|(i, b)| g * i as f64 * STEP - b)
            .fold(0.0, f64::max);
        for s in slots.iter_mut() {
            for (stop, worth) in s.chain.stop.iter_mut().zip(&s.chain.worth) {
                stop.iter_mut().zip(worth).for_each(|(s, w)| *s = g * w);
            }
            saved += s.chain.solve(Keep::Now).value(s.phase, 0, s.set);
        }
        let worth = |s: &Stretch| (g - s.price).max(0.0) * s.gain;
        let gems: f64 = runs.0.iter().flatten().map(worth).sum();
        saved += gems / runs.0.len().max(1) as f64;
        for (i, x) in v.0.iter_mut().enumerate() {
            *x = x.max(g * i as f64 * STEP - saved);
        }
    }
    v
}

/// one after another
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Slot(usize),
    Gems,
}

/// what is to pay before each turn, then after the last
pub fn curves(order: &[Turn], last: &Need, slots: &mut [Slot], runs: &Runs) -> Vec<Need> {
    let mut all = vec![last.clone()];
    for turn in order.iter().rev() {
        let after = all.last().unwrap();
        all.push(match turn {
            Turn::Slot(i) => slots[*i].over(after),
            Turn::Gems if runs.0.is_empty() => after.clone(),
            Turn::Gems => runs.over(after),
        });
    }
    all.reverse();
    all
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

/// Infuses a slot by its solved chain: phase, the full set of lines, gold for scrolls, infusions.
fn work_slot(slot: &Slot, set: usize, rng: &mut StdRng) -> (usize, usize, f64, usize) {
    let solved = slot.chain.solve(Keep::Now);
    let (mut phase, mut count, mut set) = (slot.phase, 0, set);
    let (mut gold, mut n) = (0.0, 0);
    loop {
        match solved.action(phase, count, slot.bin[set]) {
            Action::Stop => return (phase, set, gold, n),
            Action::Scroll(k) => {
                let (price, to, bin) = slot.chain.scrolls[k];
                gold += price;
                (phase, count) = (to + 1, 0);
                // a scroll's lines are a bin of their own
                set = slot.bin.iter().position(|b| *b == bin).unwrap();
            }
            Action::Infuse => {
                n += 1;
                let new = draw(&SETS.prob, rng);
                if let Some((most, chance)) = slot.chain.rise.get(phase - 1) {
                    count += 1;
                    if count == *most || rng.random::<f64>() < *chance {
                        (phase, count) = (phase + 1, 0);
                    }
                }
                let kept = solved.keep(phase, count, slot.bin[set], slot.bin[new]);
                if kept != slot.bin[set] {
                    set = new;
                }
            }
        }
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
        let (phase, set, _, _) = work_slot(&slot, slot.worn, rng);
        c.infuse(name, phase, &SETS.lines[set]);
    }
    c
}

/// Gold really paid for this much CP, counted on the whole character: the turns, then the cheapest sure set.
#[allow(clippy::too_many_arguments)]
pub fn play(
    c: &Character,
    market: &Market,
    stock: &Stock,
    order: &[Turn],
    curves: &[Need],
    sure: &Sure,
    slots: &mut [Slot],
    runs: &Runs,
    target: f64,
    rng: &mut StdRng,
) -> f64 {
    let (start, orb) = (c.total(), c.orb());
    let gained = |now: Part| 100.0 * (now.cp(orb) / start.cp(orb)).ln();
    let (mut now, mut gold, mut left) = (start, 0.0, *stock);
    for (turn, after) in order.iter().zip(&curves[1..]) {
        let need = target - gained(now);
        if need <= 0.0 {
            return gold;
        }
        match turn {
            Turn::Gems if runs.0.is_empty() => (),
            Turn::Gems => {
                let run = rng.random_range(0..runs.0.len());
                let (paid, gain) = runs.play(run, &runs.go(run, after, need), false);
                gold += paid;
                now.log += gain / 100.0;
            }
            Turn::Slot(i) => {
                let slot = &mut slots[*i];
                slot.set_rest(after, need);
                // what the slots before it left
                slot.owning(&left);
                let (phase, set, paid, n) = work_slot(slot, slot.worn, rng);
                if n == 0 && paid == 0.0 {
                    continue;
                }
                let part =
                    |phase, set: usize| parts::infusion(slot.treasure, phase, &SETS.lines[set]);
                now = now - part(slot.phase, slot.worn) + part(phase, set);
                let t = slot.treasure as usize;
                let core = [ACCESSORY_CORE, TREASURE_CORE][t];
                let used = CORES * n as f64;
                gold += paid + n as f64 * GOLD[t];
                gold += (used - left.0[core]).max(0.0) * market.materials[core];
                left.0[core] = (left.0[core] - used).max(0.0);
            }
        }
    }
    // the sums are not quite additive, so the set is tried on the character
    let mut need = target - gained(now);
    while target - gained(now) > 1e-9 {
        let Some((h, p, _)) = sure.plan(need.max(0.0)) else {
            return f64::INFINITY;
        };
        let mut then = now;
        for (i, piece) in PIECES.iter().enumerate() {
            then += parts::honing(kind(i), h.levels[i] as usize)
                - parts::honing(kind(i), c.slots[*piece].1);
        }
        // purchases as one factor: their gain is exact but for the orb
        then.log += p.gain;
        if target - gained(then) > 1e-9 {
            need += STEP / 2.0;
            continue;
        }
        let price = sure.tried[h.at];
        let mut used = Amounts::default();
        for (i, piece) in PIECES.iter().enumerate() {
            for l in c.slots[*piece].1..h.levels[i] as usize {
                let up = Upgrade::new(kind(i), l);
                let best = up.best(&price);
                let step = up.step(&up.plan(0, |a| best.juice(a)));
                let p: Vec<f64> = step.outcomes.iter().map(|o| o.p).collect();
                let o = &step.outcomes[draw(&p, rng)];
                gold += o.gold;
                (0..used.len()).for_each(|m| used[m] += o.used[m]);
            }
        }
        gold += left.cost(&used, &market.materials) + p.gold;
        now = then;
    }
    gold
}

/// all infusable slots of an account
pub fn slots(c: &Character, market: &Market, stock: &Stock, scrolls: bool) -> Vec<Slot> {
    let of = |name| Slot::new(c, name, market, scrolls, 2e-4);
    let mut all: Vec<Slot> = SLOTS.iter().map(|s| of(*s)).collect();
    // cores are shared: the first worked at of each kind has them
    all[0].owning(stock);
    all[2].owning(stock);
    all
}

const _: () = assert!(HONED < MATERIALS.len());

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Account;
    use rand::SeedableRng;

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
        let mut slots = slots(&a.character, &market, &stock, true);
        let runs = Runs(vec![]);
        let order = [Turn::Slot(0), Turn::Slot(5)];
        let curves = curves(&order, &sure.need, &mut slots, &runs);
        for i in 0..Need::len() {
            assert!(sure.bound.0[i] <= sure.need.0[i] + 1.0);
            assert!(sure.need.0[i] <= sure.blind.0[i] + 1.0);
            assert!(curves[0].0[i] <= sure.need.0[i] + 1.0);
        }
        let mut rng = StdRng::seed_from_u64(1);
        for need in [1.0, 4.0] {
            let paid: Vec<f64> = (0..400)
                .map(|_| {
                    play(
                        &a.character,
                        &market,
                        &stock,
                        &order,
                        &curves,
                        &sure,
                        &mut slots,
                        &runs,
                        need,
                        &mut rng,
                    )
                })
                .collect();
            let mean = paid.iter().sum::<f64>() / 400.0;
            let var = paid.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 400.0;
            let (plan, se) = (curves[0].at(need), (var / 400.0).sqrt());
            println!("{need}: planned {plan:.0}, paid {mean:.0} +- {se:.0}");
            assert!((mean - plan).abs() < 4.0 * se + 0.02 * plan);
        }
    }
}
