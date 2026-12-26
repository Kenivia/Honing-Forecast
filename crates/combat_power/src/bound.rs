//! What no policy can beat, for a target (research/theory/problem.tex, Propositions 11 and 12; Lean: `Foresight.lean`,
//! `Owned.lean`). Owned materials are counted at one price each, the same for all that is planned, and the stock is
//! paid out at it. Two bounds on that:
//! - `by_price`: every system gains what it can at one price of CP.
//! - `foresight`: all luck is drawn beforehand, and the play that is best knowing it is taken, with its luck taken off by
//!   what each slot is worth at a price of CP. Never under the first but for noise, and much nearer. Infusion cores count
//!   at what they really cost there, honing materials at one price still.
//!
//! % CP added up over systems is too much where they share a percentage, which only makes the bounds lower, and too little
//! next to a plain sum such as the orb's: `sum_for` allows for that (Proposition 13, Lean: `Shared.lean`). What isn't
//! proved: a roll that trades one kind of line for another also makes the sum too low (`bounds sums`: 0.01% CP on the
//! median account, 0.1% at worst), and from the model that plans are made in, near sets of lines count as one, the
//! better lines are saved, a slot takes a scroll at most, and the owned pile of gems gives what the rule makes of it.
use crate::character::Character;
use crate::gate::{Bench, FINE, PARTS, Runs, Slot, Sure, core};
use crate::infusion::{CORES, Keep, Solved};
use crate::luck::Luck;
use crate::system::{Amounts, HONED, Market, Stock};

/// prices of 1% CP tried
const PRICES: usize = 33;
fn price(k: usize) -> f64 {
    1e4 * 1e3f64.powf(k as f64 / (PRICES - 1) as f64)
}

/// plays to pick prices by, on other luck than they are judged by
const PILOT: usize = 32;
/// infusions of a slot after which it is left even by who knows its luck
const LONG: usize = 20_000;
/// with owned cores, steps that a need and the use of cores are followed in
const CELLS: usize = 1000;
const BINS: usize = 128;

/// what sure upgrades cost at one set of material prices
struct Curve {
    /// by need every FINE, never too high
    gold: Vec<f64>,
    /// what the owned honing materials are worth at them
    owned: f64,
}

/// The prices of a bound: of 1% CP for slots and for gems, of honing materials (which of `curves`), and the part of
/// its market price that a core of either kind counts at (accessory, treasure).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub cp: f64,
    pub gems: f64,
    curve: usize,
    pub cores: [f64; 2],
}

/// The least % CP that systems scored apart must add up to for a character to gain this much. A plain sum, the share
/// `plain` of what it is added to, makes all others gain more together than apart.
pub fn sum_for(c: &Character, need: f64) -> f64 {
    let total = c.total();
    let plain =
        c.orb() / total.cp(c.orb()) + total.grid_flat / (total.base_attack() + total.grid_flat);
    need - plain / (1.0 - plain) * need * need / 200.0
}

pub struct Bounds<'a> {
    character: Character,
    curves: Vec<Curve>,
    slots: Vec<Slot>,
    runs: &'a Runs,
    market: &'a Market,
    stock: &'a Stock,
    /// by price of CP: the most that slots save, and the parts of core prices for it
    slots_save: Vec<(f64, [f64; 2])>,
}

/// a slot at some prices, ready to be played
struct Road<'a> {
    slot: &'a Slot,
    solved: Solved<'a>,
    /// mean value after a roll that comes to a layer
    rolled: Vec<Vec<f64>>,
    /// chances added up
    below: Vec<f64>,
}

impl<'a> Bounds<'a> {
    /// By the prices that `sure` tried. `slots` are the account's own, as for a plan.
    pub fn new(
        c: &Character,
        sure: &Sure,
        slots: Vec<Slot>,
        runs: &'a Runs,
        market: &'a Market,
        stock: &'a Stock,
    ) -> Bounds<'a> {
        let bench = Bench::new(c);
        let curve = |price: &Amounts| {
            let sets = bench.table(price, &Stock::default(), sure.far, None).sets;
            let mut gold = vec![f64::INFINITY; (sure.far / FINE).ceil() as usize + 1];
            let last = gold.len() - 1;
            for (gain, paid, _) in &sets {
                for p in &sure.purchases {
                    // up, so that nothing is said to cost more than it does
                    let k = ((gain + 100.0 * p.gain) / FINE).ceil() as usize;
                    gold[k.min(last)] = gold[k.min(last)].min(paid + p.gold);
                }
            }
            (0..last)
                .rev()
                .for_each(|k| gold[k] = gold[k].min(gold[k + 1]));
            let owned = (0..HONED).map(|m| price[m] * stock.0[m]).sum();
            Curve { gold, owned }
        };
        let mut all = Bounds {
            character: c.clone(),
            curves: sure.tried.iter().map(curve).collect(),
            slots,
            runs,
            market,
            stock,
            slots_save: vec![],
        };
        all.slots_save = (0..PRICES).map(|k| all.slots_at(price(k))).collect();
        all
    }

    /// gold that the owned cores of a kind come to at this part of their price
    fn cores(&self, treasure: bool, part: f64) -> f64 {
        let m = core(treasure);
        part * self.market.materials[m] * self.stock.0[m]
    }

    /// parts worth trying: with none owned a core costs what it costs
    fn parts(&self, treasure: bool) -> &'static [f64] {
        match self.stock.0[core(treasure)] > 0.0 {
            true => &PARTS,
            false => &PARTS[PARTS.len() - 1..],
        }
    }

    fn slots_at(&mut self, cp: f64) -> (f64, [f64; 2]) {
        let mut out = (0.0, [1.0; 2]);
        for treasure in [false, true] {
            let parts = self.parts(treasure);
            let save = |part: &f64| {
                let mut sum = self.cores(treasure, *part);
                for s in self.slots.iter_mut().filter(|s| s.treasure == treasure) {
                    s.at_price(cp, *part, self.market);
                    sum += s.chain.solve(Keep::Now).value(s.phase, 0, s.set);
                }
                (sum, *part)
            };
            let least = parts.iter().map(save).min_by(|a, b| a.0.total_cmp(&b.0));
            let (sum, part) = least.unwrap();
            out.0 += sum;
            out.1[treasure as usize] = part;
        }
        out
    }

    /// the most that gems save at a price of CP; the pile and what is bought don't get in each other's way here
    fn gems_save(&self, cp: f64) -> f64 {
        let of = |plays: &Vec<(f64, f64)>| {
            plays
                .iter()
                .map(|(gold, gain)| cp * gain - gold)
                .sum::<f64>()
                / plays.len() as f64
        };
        let pile = (self.runs.pile.iter()).map(|p| of(&p.1));
        self.runs.most(cp) + pile.fold(0.0, f64::max)
    }

    /// Every system at one price of CP, the best such price.
    pub fn by_price(&self, need: f64) -> (f64, At) {
        let need = sum_for(&self.character, need);
        let mut best = (0.0, None);
        for k in 0..PRICES {
            let cp = price(k);
            let save = |c: &Curve| {
                let of = |(i, gold): (usize, &f64)| cp * i as f64 * FINE - gold;
                c.gold.iter().enumerate().map(of).fold(0.0, f64::max) + c.owned
            };
            let sure = self.curves.iter().map(save).enumerate();
            let (curve, sure) = sure.min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            let (slots, cores) = self.slots_save[k];
            let gold = cp * need - sure - slots - self.gems_save(cp);
            if best.1.is_none() || gold > best.0 {
                let at = At {
                    cp,
                    gems: cp,
                    curve,
                    cores,
                };
                best = (gold, Some(at));
            }
        }
        (best.0.max(0.0), best.1.unwrap())
    }

    /// Mean and error of the hindsight bound at these prices, over so many plays of a case; owned cores at what they
    /// really cost if `real`, else at their one price.
    fn judge(&mut self, need: f64, at: At, plays: usize, case: u64, real: bool) -> (f64, f64) {
        let need = sum_for(&self.character, need);
        let curve = &self.curves[at.curve];
        // Gems cost whoever knows their luck at least their price a % CP, less the most they save at it, and never less
        // than nothing (`Places.lean`): so the first of it is free, and the rest as good as sold by the piece.
        let n = (need / FINE) as usize;
        let mut last = curve.gold[..=n].to_vec();
        if !self.runs.by.is_empty() || !self.runs.pile.is_empty() {
            (1..=n).for_each(|k| last[k] = last[k].min(last[k - 1] + at.gems * FINE));
            let free = (self.gems_save(at.gems) / at.gems / FINE).min(n as f64 + 1.0);
            let free = free.ceil() as usize;
            (0..=n)
                .rev()
                .for_each(|k| last[k] = if k > free { last[k - free] } else { 0.0 });
        }
        let kinds = [false, true].map(|treasure| {
            let m = core(treasure);
            let own = self.stock.0[m] / CORES;
            // as many infusions a step as twice the owned cores take
            let wide = match real && own > 0.0 {
                true => (2.0 * own / (BINS - 1) as f64).ceil() as usize,
                false => usize::MAX,
            };
            Kind {
                own,
                gold: CORES * self.market.materials[m],
                part: at.cores[treasure as usize],
                wide,
            }
        });
        let cell = match kinds.iter().any(|k| k.wide < usize::MAX) {
            true => need / CELLS as f64,
            false => FINE,
        };
        let cells = (need / cell + 1e-9) as usize;
        let last: Vec<f64> = (0..=cells)
            .map(|i| last[((i as f64 * cell / FINE + 1e-9) as usize).min(n)])
            .collect();
        let paid_out = curve.owned + self.cores(false, at.cores[0]) + self.cores(true, at.cores[1]);
        for s in self.slots.iter_mut() {
            s.at_price(at.cp, at.cores[s.treasure as usize], self.market);
        }
        let roads: Vec<Road> = self.slots.iter().map(Road::new).collect();
        // What costs more than the best play can't be in it, so a slot's luck is only followed as far. That is known
        // once it is found: tried with a likely figure first.
        let likely = 1.5 * (self.by_price(need).0 + paid_out);
        let worst = last[cells] + kinds.iter().map(|k| k.more(0, 0)).sum::<f64>();
        let all: Vec<f64> = (0..plays)
            .map(|play| {
                let luck = Luck::new(case, play as u64);
                let found = hindsight(&roads, &kinds, &last, cell, likely.min(worst), &luck);
                match found <= likely {
                    true => found,
                    false => hindsight(&roads, &kinds, &last, cell, worst, &luck),
                }
            })
            .collect();
        let mean = all.iter().sum::<f64>() / plays as f64;
        let var = all.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (plays - 1) as f64;
        ((mean - paid_out).max(0.0), (var / plays as f64).sqrt())
    }

    /// The hindsight bound and its error, at prices picked on other luck.
    pub fn foresight(&mut self, need: f64, plays: usize, case: u64) -> (f64, f64, At) {
        let mut best = self.by_price(need).1;
        let mut most = f64::NEG_INFINITY;
        let mut seen: Vec<At> = vec![];
        // honing materials: what bounds the sure upgrades alone best at parts of the need
        let mut curves: Vec<usize> = (1..=8)
            .map(|i| {
                let k = (need * i as f64 / 8.0 / FINE) as usize;
                let of = |c: &Curve| c.gold[k] - c.owned;
                let all = self.curves.iter().map(of).enumerate();
                all.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0
            })
            .collect();
        curves.sort_unstable();
        curves.dedup();
        for by in [2.5f64, 1.6, 1.25] {
            let mut tried = vec![best];
            for f in [by.powi(-2), 1.0 / by, by, by * by] {
                tried.push(At {
                    cp: best.cp * f,
                    ..best
                });
                if !self.runs.by.is_empty() {
                    let gems = best.gems * f;
                    tried.push(At { gems, ..best });
                    let cp = best.cp * f;
                    tried.push(At { cp, gems, ..best });
                }
            }
            tried.extend(curves.iter().map(|&curve| At { curve, ..best }));
            for treasure in [false, true] {
                for part in self.parts(treasure) {
                    let mut at = best;
                    at.cores[treasure as usize] = *part;
                    tried.push(at);
                }
            }
            for at in tried {
                if seen.contains(&at) {
                    continue;
                }
                seen.push(at);
                let gold = self.judge(need, at, PILOT, !case, false).0;
                if gold > most {
                    (most, best) = (gold, at);
                }
            }
        }
        // cores at what they really cost take longer, and other parts of their price may be best then
        let real = [false, true].map(|t| self.stock.0[core(t)] > 0.0);
        if real.contains(&true) {
            most = f64::NEG_INFINITY;
            for treasure in [false, true] {
                let k = treasure as usize;
                for part in self.parts(treasure).iter().filter(|_| real[k]) {
                    let mut at = best;
                    at.cores[k] = *part;
                    let gold = self.judge(need, at, PILOT / 2, !case, true).0;
                    if gold > most {
                        (most, best) = (gold, at);
                    }
                }
            }
        }
        let (gold, error) = self.judge(need, best, plays, case, real.contains(&true));
        (gold, error, best)
    }
}

/// Owned cores of a kind, in infusions' worth, each counted at a part of its price `gold` until all are added up.
struct Kind {
    own: f64,
    gold: f64,
    part: f64,
    /// infusions a step; all in one if cores stay at that part
    wide: usize,
}

impl Kind {
    /// What so many steps of infusions over some slots, each rounded down, cost over that at the least.
    fn more(&self, slots: usize, steps: usize) -> f64 {
        if self.wide == usize::MAX {
            return 0.0;
        }
        let from = (steps * self.wide) as f64;
        let to = match steps + 1 < BINS {
            true => from + (slots * (self.wide - 1)) as f64,
            false => f64::INFINITY,
        };
        let left = (self.own - to).max(0.0);
        let bought = (from - self.own).max(0.0);
        self.gold * (self.part * left + (1.0 - self.part) * bought)
    }
}

/// The least that slots, then what comes after them (`last`, by need every `cell` % CP), cost who knows the luck of the
/// slots, it taken off; no slot followed past `most` gold.
fn hindsight(
    roads: &[Road],
    kinds: &[Kind; 2],
    last: &[f64],
    cell: f64,
    most: f64,
    luck: &Luck,
) -> f64 {
    let n = last.len() - 1;
    let mut front = last.to_vec();
    for (treasure, kind) in [false, true].into_iter().zip(kinds) {
        let mine = roads.iter().enumerate();
        let mine: Vec<_> = mine.filter(|r| r.1.slot.treasure == treasure).collect();
        // by steps of infusions so far; empty where none comes
        let mut rows = vec![front];
        for (i, road) in &mine {
            // of the last slot only the whole need matters
            let from = if i + 1 == roads.len() && treasure {
                n
            } else {
                0
            };
            let mut next: Vec<Vec<f64>> = vec![];
            for (worth, steps, paid) in road.play(*i as u64, most, kind.wide, luck) {
                // up, as with sure upgrades
                let k = (worth / cell).ceil() as usize;
                for (b, row) in rows.iter().enumerate().filter(|r| !r.1.is_empty()) {
                    let to = (b + steps).min(BINS - 1);
                    if next.len() <= to {
                        next.resize(to + 1, vec![]);
                    }
                    let next = &mut next[to];
                    if next.is_empty() {
                        *next = vec![f64::INFINITY; n + 1];
                    }
                    (from..=n.min(k)).for_each(|x| next[x] = next[x].min(paid + row[0]));
                    let first = from.max(k + 1);
                    if first <= n {
                        (next[first..].iter_mut().zip(&row[first - k..]))
                            .for_each(|(a, b)| *a = a.min(b + paid));
                    }
                }
            }
            rows = next;
        }
        front = vec![f64::INFINITY; n + 1];
        for (b, row) in rows.iter().enumerate() {
            let more = kind.more(mine.len(), b);
            (front.iter_mut().zip(row)).for_each(|(a, b)| *a = a.min(b + more));
        }
    }
    front[n]
}

impl Slot {
    /// leaving it counts at this price of 1% CP, a core at this part of the market's
    fn at_price(&mut self, cp: f64, part: f64, market: &Market) {
        self.core_at(part, market);
        for (stop, worth) in self.chain.stop.iter_mut().zip(&self.chain.worth) {
            stop.iter_mut().zip(worth).for_each(|(s, w)| *s = cp * w);
        }
    }
}

impl<'a> Road<'a> {
    fn new(slot: &'a Slot) -> Road<'a> {
        let solved = slot.chain.solve(Keep::Now);
        let mut sum = 0.0;
        let below = slot.chain.prob.iter().map(|p| {
            sum += p;
            sum
        });
        Road {
            below: below.collect(),
            rolled: solved.rolled(),
            solved,
            slot,
        }
    }

    /// Every worth (% CP) that one play's luck comes to, the infusions by then (steps of so many, rounded down) and the
    /// gold paid by then with its luck taken off: as it is, and from each scroll on, which has luck of its own.
    fn play(&self, slot: u64, most: f64, wide: usize, luck: &Luck) -> Vec<(f64, usize, f64)> {
        let mut out = vec![(0.0, 0, 0.0)];
        let start = (0.0, self.slot.phase - 1, self.slot.set);
        self.walk(start, slot << 8, (most, wide), luck, &mut out);
        for (i, scroll) in self.slot.chain.scrolls.iter().enumerate() {
            if scroll.0 <= most {
                let what = slot << 8 | (i as u64 + 1);
                self.walk(*scroll, what, (most, wide), luck, &mut out);
            }
        }
        out.sort_by(|a, b| {
            let by = a.1.cmp(&b.1).then(b.0.total_cmp(&a.0));
            by.then(a.2.total_cmp(&b.2))
        });
        // nothing that costs more than what is worth more for as many infusions
        let mut least = (usize::MAX, f64::INFINITY);
        out.retain(|x| {
            if x.1 != least.0 {
                least = (x.1, f64::INFINITY);
            }
            let keep = x.2 < least.1;
            least.1 = least.1.min(x.2);
            keep
        });
        out
    }

    fn walk(
        &self,
        (mut paid, mut p, mut set): (f64, usize, usize),
        what: u64,
        (most, wide): (f64, usize),
        luck: &Luck,
        out: &mut Vec<(f64, usize, f64)>,
    ) {
        let chain = &self.slot.chain;
        let (mut x, mut last) = (0, (f64::NEG_INFINITY, 0));
        for nth in 0..LONG as u64 {
            // a slot left worse than it came can't be
            let now = (chain.worth[p][set], (nth as usize / wide).min(BINS - 1));
            if now.0 >= 0.0 && (now.0 > last.0 || now.1 > last.1) {
                out.push((now.0, now.1, paid));
                last = (now.0.max(last.0), now.1);
            }
            let rolled = |p: usize, x: usize| self.rolled[self.solved.place(p, x)][set];
            let (mean, up) = match chain.rise.get(p) {
                None => (rolled(p, 0), None),
                Some((count, _)) if x + 1 >= *count => (rolled(p + 1, 0), Some(true)),
                Some((_, chance)) => (
                    chance * rolled(p + 1, 0) + (1.0 - chance) * rolled(p, x + 1),
                    Some(luck.of(what, 2 * nth) < *chance),
                ),
            };
            match up {
                None => {}
                Some(true) => (p, x) = (p + 1, 0),
                Some(false) => x += 1,
            }
            let draw = luck.of(what, 2 * nth + 1) * self.below.last().unwrap();
            let new = self.below.partition_point(|b| *b <= draw);
            set = self.solved.keep(p + 1, x, set, new);
            paid += chain.cost - mean + self.solved.value(p + 1, x, set);
            // it never falls, so nothing later can matter
            if paid > most {
                return;
            }
        }
    }
}
