//! What no policy can beat, for a target (research/theory/problem.tex, Propositions 11, 12 and 14; Lean:
//! `Foresight.lean`, `Owned.lean`, `Linked.lean`):
//! - `by_price`: every system gains what it can at one price of CP, owned materials counting at one price each, the same
//!   for all that is planned, and the stock paid out at it.
//! - `foresight`: the luck of slots is drawn beforehand, and the play that is best knowing it is taken, with its luck
//!   taken off by what each slot is worth at a price of CP. Infusion cores count at what they really cost. So do owned
//!   stones and juice: weapon and vambrace, and the armour, are each solved exactly with their stock (`groups.rs`), told
//!   what is to pay by what they gain. They may be told anything, so it is tuned; what the rest costs over it in each
//!   world is added (`Linked`). Gains by gems cost what the most fitting curve says at least (`least.rs`).
//!
//! % CP added up over systems is too much where they share a percentage, which only makes the bounds lower, and too little
//! next to a plain sum such as the orb's: `sum_for` allows for that (Proposition 13, Lean: `Shared.lean`). What isn't
//! proved: a roll that trades one kind of line for another also makes the sum too low (`bounds sums`: 0.01% CP on the
//! median account, 0.1% at worst), and from the model that plans are made in, near sets of lines count as one, the
//! better lines are saved, a slot takes a scroll at most, and the owned pile of gems gives what the rule makes of it. For
//! honing with owned materials: none or all of the juice on a tap, as the game's streaks have it, and an armour piece
//! given up halfway begins anew (against small cases solved in full that is worth nothing).
use crate::character::Character;
use crate::gate::{
    Bench, FINE, GEMS_FAR, LEAST, Levels, Need, PARTS, PIECES, Runs, STEP, Slot, Sure, core,
};
use crate::groups::{self, Given, Group, Steps};
use crate::infusion::{CORES, Keep, Solved};
use crate::luck::Luck;
use crate::purchases::Plan;
use crate::system::{Amounts, FUSION, HONED, Market, Stock};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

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

/// sets of material prices tried for a target
const TRIED: usize = 200;
/// steps of stones and of juice, to tune by and to judge by
const ROUGH: Steps = [8, 12, 20, 1000];
const CLOSE: Steps = [48, 48, 60, 1000];
/// rounds of tuning, and how far one moves, as a part of the gold in all
const ROUNDS: usize = 60;
const MOVE: f64 = 0.05;
/// states of honing are solved that cost no more than this part over the least at the prices, the others bounded
const FAR: f64 = 0.3;
/// what can't be
const NEVER: f64 = 1e12;

/// what sure upgrades cost at one set of material prices
struct Curve {
    prices: Amounts,
    /// by need every FINE, never too high
    gold: Vec<f64>,
    /// what the owned honing materials are worth at them
    owned: f64,
}

/// The prices of a bound: of 1% CP for slots, of finished gems (which curve of `gems`), of honing materials (which of
/// `curves`), and the part of its market price that a core of either kind counts at (accessory, treasure).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct At {
    pub cp: f64,
    pub gems: usize,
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
    bench: Bench,
    purchases: Vec<Plan>,
    /// % CP that can be asked for
    far: f64,
    curves: Vec<Curve>,
    /// The least that a gain by gems costs, every `LEAST` from none: at each price of CP by what they save at most, then
    /// by real grids, then mixed. All bound it. Empty without gems.
    gems: Vec<Vec<f64>>,
    slots: Vec<Slot>,
    runs: &'a Runs,
    market: &'a Market,
    stock: &'a Stock,
    /// Only gems bought by the rules: their runs are known in hindsight like slots, in place of `gems`, which are left for
    /// `by_price`.
    rules: bool,
    /// by price of CP: the most that slots save, and the parts of core prices for it
    slots_save: Vec<(f64, [f64; 2])>,
    /// by need, what `by_price` found
    found: Vec<(f64, (f64, At))>,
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
        let mut all = Bounds {
            character: c.clone(),
            bench: Bench::new(c),
            purchases: sure.purchases.clone(),
            far: sure.far,
            curves: vec![],
            gems: vec![],
            slots,
            rules: false,
            runs,
            market,
            stock,
            slots_save: vec![],
            found: vec![],
        };
        if !runs.by.is_empty() || !runs.pile.is_empty() {
            let count = (sure.far / LEAST).ceil() as usize + 1;
            let line = |k: usize| {
                let (cp, save) = (price(k), all.gems_save(price(k)));
                let of = |i: usize| (cp * i as f64 * LEAST - save).max(0.0);
                (0..count).map(of).collect()
            };
            all.gems = (0..PRICES).map(line).collect();
            // those are without a pile
            if runs.pile.is_empty() {
                let cut = |c: &Vec<f64>| c[..count].to_vec();
                all.gems.extend(runs.least.iter().map(cut));
            }
        }
        all.curves = vec![all.curve(&market.materials)];
        if stock.0[..HONED].iter().any(|x| *x > 0.0) {
            // the prices that planned best at a few targets, and those of a stock without end
            let mut prices = vec![[0.0; _]];
            for part in [0.125, 0.25, 0.5, 1.0] {
                prices.extend(sure.prices(part * sure.far, 6));
            }
            for p in prices {
                all.curves.push(all.curve(&p));
            }
        }
        all.slots_save = (0..PRICES).map(|k| all.slots_at(price(k))).collect();
        all
    }

    /// The same where gems are only bought by a rule of `run::RULES`, picked at any time: what no order of play can beat.
    pub fn by_rules(mut self) -> Bounds<'a> {
        assert!(self.runs.pile.is_empty());
        self.rules = true;
        self
    }

    /// the curves to choose from in hindsight
    fn gem_curves(&self) -> std::ops::Range<usize> {
        0..if self.rules { 0 } else { self.gems.len() }
    }

    /// By play, each stop of a run of gems: % CP and gold, its luck taken off by what gems are worth at a price of CP.
    fn walks(&self, rule: usize, cp: f64, (plays, case): (usize, u64)) -> Vec<Vec<(f64, f64)>> {
        let far = GEMS_FAR - 1.0;
        let line = (0..Need::len(far)).map(|i| cp * i as f64 * STEP);
        let runs = &self.runs.by[rule];
        let on = runs.left(0, &Need(line.collect(), vec![]), far).on;
        // the pilot (`!case`) picks prices, so it has runs that nothing is judged by
        let runs = if case > u64::MAX / 2 {
            &runs.plan
        } else {
            &runs.play
        };
        let worth = |gained: f64| {
            let x = (gained / STEP).min(on.len() as f64 - 1.001);
            on[x as usize] * (1.0 - x.fract()) + on[x as usize + 1] * x.fract()
        };
        let walk = |play: usize| {
            let k = Luck::new(case, play as u64).nth(runs.len()).unwrap();
            let (mut gold, mut gained) = (0.0, 0.0);
            let mut out = vec![(0.0, 0.0)];
            for s in &runs[k] {
                let mean: f64 = s.ways.iter().map(|w| w.0 * worth(gained + w.1)).sum();
                gold += s.gold - (worth(gained + s.ways[s.came].1) - mean);
                gained += s.gain;
                out.push((gained, gold));
            }
            out
        };
        (0..plays).map(walk).collect()
    }

    fn curve(&self, prices: &Amounts) -> Curve {
        let (from, most) = (self.levels(), self.units(self.far));
        let pieces = [0, 1].map(|g| groups::pieces(g, &from)).concat();
        let costs = groups::costs(&from, &pieces, prices, most);
        let honed = groups::cheapest(&from, &pieces, &costs, most);
        let mut gold = vec![f64::INFINITY; (self.far / FINE).ceil() as usize + 1];
        let last = gold.len() - 1;
        for (amplification, paid) in honed.iter().enumerate() {
            let gain = self.bench.gain(amplification as f64);
            for p in &self.purchases {
                // up, so that nothing is said to cost more than it does
                let k = ((gain + 100.0 * p.gain) / FINE).ceil() as usize;
                gold[k.min(last)] = gold[k.min(last)].min(paid + p.gold);
            }
        }
        (0..last)
            .rev()
            .for_each(|k| gold[k] = gold[k].min(gold[k + 1]));
        let owned = (0..HONED).map(|m| prices[m] * self.stock.0[m]).sum();
        Curve {
            prices: *prices,
            gold,
            owned,
        }
    }

    fn levels(&self) -> Levels {
        PIECES.map(|p| self.character.slots[p].1 as u8)
    }

    /// least amplification that gains this much
    fn units(&self, need: f64) -> usize {
        let (mut from, mut to) = (0, 100_000);
        while from < to {
            let x = (from + to) / 2;
            match self.bench.gain(x as f64) >= need - 1e-9 {
                true => to = x,
                false => from = x + 1,
            }
        }
        from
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

    /// The bound at these material prices, and the price of CP it is best at.
    fn at(&self, need: f64, curve: usize) -> (f64, At) {
        let need = sum_for(&self.character, need);
        // no more than is needed counts
        let n = (need / FINE).ceil() as usize;
        let c = &self.curves[curve];
        let of = |k: usize| {
            let cp = price(k);
            let save = |(i, gold): (usize, &f64)| cp * (i as f64 * FINE).min(need) - gold;
            let sure = c.gold[..=n]
                .iter()
                .enumerate()
                .map(save)
                .fold(0.0, f64::max)
                + c.owned;
            let (slots, cores) = self.slots_save[k];
            // by its own line, or by a curve
            let by = self.gems.iter().enumerate().skip(PRICES).map(|(i, c)| {
                let save = |(i, gold): (usize, &f64)| cp * (i as f64 * LEAST).min(need) - gold;
                let some = c.iter().take((need / LEAST) as usize + 2).enumerate();
                (some.map(save).fold(0.0, f64::max), i)
            });
            let by = by.fold(
                (self.gems_save(cp), k),
                |a, b| if b.0 < a.0 { b } else { a },
            );
            let at = At {
                cp,
                gems: by.1,
                curve,
                cores,
            };
            (cp * need - sure - slots - by.0, at)
        };
        let best = (0..PRICES).map(of).max_by(|a, b| a.0.total_cmp(&b.0));
        best.unwrap()
    }

    /// Every system at one price of CP and of each material, the best such prices.
    pub fn by_price(&mut self, need: f64) -> (f64, At) {
        if let Some(x) = self.found.iter().find(|x| x.0 == need) {
            return x.1;
        }
        let all = (0..self.curves.len()).map(|k| self.at(need, k));
        let mut best = all.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        // it bends down in the prices, so ever nearer to the best does
        if self.curves.len() > 1 {
            let market = self.market.materials;
            let mut rng = StdRng::seed_from_u64(1);
            for k in 0..TRIED {
                let wide = 0.4 * 0.01f64.powf(k as f64 / TRIED as f64);
                let mut prices = self.curves[best.1.curve].prices;
                for m in (0..HONED).filter(|m| self.stock.0[*m] > 0.0) {
                    if rng.random::<f64>() < 0.6 {
                        let by = market[m] * rng.random_range(-wide..wide);
                        prices[m] = (prices[m] + by).clamp(0.0, market[m]);
                    }
                }
                self.curves.push(self.curve(&prices));
                let new = self.at(need, self.curves.len() - 1);
                if new.0 > best.0 {
                    best = new;
                } else {
                    self.curves.pop();
                }
            }
        }
        best.0 = best.0.max(0.0);
        self.found.push((need, best));
        best
    }

    /// By play of a case: the least that the slots, then what comes after them (`last`, by need every FINE), cost who
    /// knows the luck of the slots, it taken off. The last of each is for the whole need, and with `most` they are for
    /// every part of it, evenly from none, but no more than that. Owned cores are at what they really cost if `real`,
    /// else at their one price; that they are owned is not taken off.
    fn worlds(
        &mut self,
        need: f64,
        at: At,
        last: &[f64],
        (plays, case): (usize, u64),
        real: bool,
        most: Option<f64>,
    ) -> Vec<Vec<f64>> {
        // Gems cost whoever knows their luck what the curve says at least (`Places.lean`), each gain up to the middle of
        // its step.
        let n = last.len() - 1;
        let mut last = last.to_vec();
        if let Some(curve) = self.gems.get(at.gems).filter(|_| !self.rules) {
            let (old, wide) = (last.clone(), (LEAST / FINE).round() as usize);
            for (i, gold) in curve.iter().enumerate().skip(1) {
                let by = i * wide + wide / 2;
                for (k, l) in last.iter_mut().enumerate().skip((by - wide).min(n)) {
                    *l = l.min(gold + old[k.saturating_sub(by)]);
                }
                if by > n + wide {
                    break;
                }
            }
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
        // after a known run of gems, by whichever rule is the best in that world
        let walks = |rule| self.walks(rule, at.cp, (plays, case));
        let walks: Vec<Vec<Vec<(f64, f64)>>> = match self.rules {
            true => (0..self.runs.by.len()).map(walks).collect(),
            false => vec![],
        };
        let after = |play: usize| {
            let mut out = last.clone();
            for (gain, gold) in walks.iter().flat_map(|w| &w[play][1..]) {
                let by = ((gain / cell).ceil() as usize).min(cells);
                for k in 0..=cells {
                    out[k] = out[k].min(gold + last[k.saturating_sub(by)]);
                }
            }
            out
        };
        // What costs more than the best play can't be in it, so a slot's luck is only followed as far. That is known
        // once it is found: tried with a likely figure first.
        let paid_out = self.curves[at.curve].owned + self.owned_cores(at);
        let likely = most.unwrap_or(1.5 * (self.by_price(need).0 + paid_out));
        for s in self.slots.iter_mut() {
            s.at_price(at.cp, at.cores[s.treasure as usize], self.market);
        }
        let roads: Vec<Road> = self.slots.iter().map(Road::new).collect();
        let worst = last[cells] + kinds.iter().map(|k| k.more(0, 0)).sum::<f64>();
        (0..plays)
            .map(|play| {
                let luck = Luck::new(case, play as u64);
                let last = after(play);
                // bad luck with gems comes out under nothing, and slots may cost as much more
                let low = last.iter().fold(0.0f64, |a, b| a.min(*b));
                let all = most.is_some();
                let by = |gold: f64| hindsight(&roads, &kinds, &last, cell, gold - low, all, &luck);
                match most {
                    Some(most) => by(most).into_iter().map(|x| x.min(most)).collect(),
                    None => {
                        let found = by(likely.min(worst));
                        match *found.last().unwrap() <= likely {
                            true => found,
                            false => by(worst),
                        }
                    }
                }
            })
            .collect()
    }

    /// gold that all owned cores come to at these parts of their price
    fn owned_cores(&self, at: At) -> f64 {
        self.cores(false, at.cores[0]) + self.cores(true, at.cores[1])
    }

    /// Mean and error of the hindsight bound at these prices, honing materials too, over so many plays of a case.
    fn judge(&mut self, need: f64, at: At, of: (usize, u64), real: bool) -> (f64, f64) {
        let need = sum_for(&self.character, need);
        let last = self.curves[at.curve].gold[..=(need / FINE) as usize].to_vec();
        let all = self.worlds(need, at, &last, of, real, None);
        let all: Vec<f64> = all.iter().map(|x| *x.last().unwrap()).collect();
        let (gold, error) = mean(&all);
        let paid_out = self.curves[at.curve].owned + self.owned_cores(at);
        ((gold - paid_out).max(0.0), error)
    }

    /// The same with owned stones and juice at what they really cost. `gold` is about what comes out, the scale to tune by:
    /// not by `by_price`, which is next to 0 where gems are cheap.
    fn judge_honed(
        &mut self,
        need: f64,
        at: At,
        (plays, case): (usize, u64),
        real: bool,
        gold: f64,
    ) -> (f64, f64) {
        let need = sum_for(&self.character, need);
        let mut last = vec![NEVER; (need / FINE) as usize + 1];
        for p in &self.purchases {
            // up, as before
            let k = (100.0 * p.gain / FINE).ceil() as usize;
            let k = k.min(last.len() - 1);
            last[k] = last[k].min(p.gold);
        }
        let n = last.len() - 1;
        (0..n)
            .rev()
            .for_each(|k| last[k] = last[k].min(last[k + 1]));
        let units = self.units(need);
        let left: Vec<f64> = (0..=units)
            .map(|x| (1.0 - self.bench.gain(x as f64) / need).max(0.0))
            .collect();
        let owned = self.owned_cores(at);
        let most = 4.0 * (gold + owned + self.curves[at.curve].owned);
        // by play and amplification from honing
        let mut rests = |of: (usize, u64)| -> Vec<Vec<f64>> {
            let all = self.worlds(need, at, &last, of, real, Some(most));
            let of = |by: &Vec<f64>| {
                let end = (by.len() - 1) as f64;
                left.iter().map(|x| by[(x * end + 1e-9) as usize]).collect()
            };
            all.iter().map(of).collect()
        };
        let (tune, all) = (rests((PILOT, !case)), rests((plays, case)));
        let prices = self.curves[at.curve].prices;
        let given = Given {
            levels: self.levels(),
            market: self.market,
            stock: self.stock,
            prices: &prices,
        };
        let linked = Linked::new(&given, &tune, gold);
        let (gold, error) = linked.judge(&all);
        let paid_out = owned + prices[FUSION] * self.stock.0[FUSION];
        ((gold - paid_out).max(0.0), error)
    }

    /// The hindsight bound and its error, at prices picked on other luck.
    pub fn foresight(&mut self, need: f64, plays: usize, case: u64) -> (f64, f64, At) {
        let mut best = self.by_price(need).1;
        let mut most = f64::NEG_INFINITY;
        let mut seen: Vec<At> = vec![];
        // honing materials: what is best for all at parts of the need
        let mut curves: Vec<usize> = [0.25, 0.5, 0.75, 1.0]
            .map(|part| self.by_price(part * need).1.curve)
            .to_vec();
        curves.sort_unstable();
        curves.dedup();
        for by in [2.5f64, 1.6, 1.25] {
            let mut tried = vec![best];
            for f in [by.powi(-2), 1.0 / by, by, by * by] {
                tried.push(At {
                    cp: best.cp * f,
                    ..best
                });
            }
            tried.extend(self.gem_curves().map(|gems| At { gems, ..best }));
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
                let gold = self.judge(need, at, (PILOT, !case), false).0;
                if gold > most {
                    (most, best) = (gold, at);
                }
            }
        }
        // between two curves for gems is one too
        for part in [0.5, 0.25] {
            for other in self.gem_curves() {
                let mix = |(a, b): (&f64, &f64)| (1.0 - part) * a + part * b;
                let both = self.gems[best.gems].iter().zip(&self.gems[other]);
                let curve = both.map(mix).collect();
                self.gems.push(curve);
                let gems = self.gems.len() - 1;
                let gold = self
                    .judge(need, At { gems, ..best }, (PILOT, !case), false)
                    .0;
                if other != best.gems && gold > most {
                    (most, best.gems) = (gold, gems);
                } else {
                    self.gems.pop();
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
                    let gold = self.judge(need, at, (PILOT / 2, !case), true).0;
                    if gold > most {
                        (most, best) = (gold, at);
                    }
                }
            }
        }
        // no run of gems twice
        let runs = self.runs.by.iter().filter(|_| self.rules);
        let plays = runs.map(|r| r.play.len()).fold(plays, usize::min);
        let (of, real) = ((plays, case), real.contains(&true));
        let (gold, error) = match self.stock.0[..HONED].iter().any(|x| *x > 0.0) {
            true => self.judge_honed(need, best, of, real, most.max(1.0)),
            false => self.judge(need, best, of, real),
        };
        (gold, error, best)
    }
}

fn mean(all: &[f64]) -> (f64, f64) {
    let n = all.len() as f64;
    let mean = all.iter().sum::<f64>() / n;
    let var = all.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (mean, (var / n).sqrt())
}

/// The two groups of honing, each told what is to pay by the amplification it gives. No policy pays less than both cost
/// then and what the rest really costs over what they were told (Proposition 14).
struct Linked {
    groups: [Group; 2],
    /// amplifications that they can come to
    ends: [Vec<usize>; 2],
    told: [Vec<f64>; 2],
}

impl Linked {
    /// Told by what the `rests` cost on average, and tuned on them; `gold` is about what all costs.
    fn new(given: &Given, rests: &[Vec<f64>], gold: f64) -> Linked {
        let n = rests[0].len() - 1;
        let mean: Vec<f64> = (0..=n)
            .map(|k| rests.iter().map(|r| r[k]).sum::<f64>() / rests.len() as f64)
            .collect();
        // by amplification, what each group costs at the prices, and the other and the rest
        let from = given.levels;
        let own = [0, 1].map(|g| {
            let pieces = groups::pieces(g, &from);
            let costs = groups::costs(&from, &pieces, given.prices, n);
            let v = groups::cheapest(&from, &pieces, &costs, n);
            v.into_iter().map(|x| x.min(NEVER)).collect::<Vec<f64>>()
        });
        let then = [1, 0].map(|other| -> Vec<f64> {
            let of = |a: usize| {
                let all = (0..=n).map(|b| own[other][b] + mean[(a + b).min(n)]);
                all.fold(NEVER, f64::min)
            };
            (0..=n).map(of).collect()
        });
        // the stock may make up for as much as it is worth
        let worth = groups::USES.map(|uses| {
            uses.iter()
                .map(|m| given.prices[*m] * given.stock.0[*m])
                .sum::<f64>()
        });
        let make = |steps| {
            [0, 1].map(|g| Group::new(g, given, &then[g], FAR * gold + worth[g], steps, false))
        };
        let rough = make(ROUGH);
        let ends = [0, 1].map(|g| rough[g].ends());
        // First as if the rest cost its mean. The armour is told as much as may be, given what the weapons are: also
        // which end of theirs that is for.
        let other = |told: &[f64]| -> (Vec<f64>, Vec<usize>) {
            let mut out = (vec![0.0; n + 1], vec![0; n + 1]);
            for b in &ends[1] {
                let of = |a: &usize| (mean[(a + b).min(n)] - told[*a], *a);
                let least = ends[0].iter().map(of);
                (out.0[*b], out.1[*b]) = least.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            }
            out
        };
        let step = MOVE * gold;
        let weapons = climb(then[0].clone(), &ends[0], step, |told, up| {
            let (armour, by) = other(told);
            let mut chance = vec![0.0; n + 1];
            let gold = rough[0].follow(told, up).0 + rough[1].follow(&armour, &mut chance).0;
            ends[1].iter().for_each(|b| up[by[*b]] -= chance[*b]);
            gold
        });
        let armour = other(&weapons).0;
        // Then by each of the rests. Told so, a group may end anywhere at no loss, and luck picks the end that the rest is
        // cheap for. Told less by what the end costs at the prices, all ends are alike to the group: that is the bound at
        // one price each. The best is between.
        let both = [weapons, armour].concat();
        let priced: Vec<f64> = own.iter().flatten().map(|x| -x).collect();
        let all_ends: Vec<usize> = (ends[0].iter().copied())
            .chain(ends[1].iter().map(|b| b + n + 1))
            .collect();
        let judge = |told: &[f64], up: &mut [f64]| {
            let (one, two) = told.split_at(n + 1);
            let (up_one, up_two) = up.split_at_mut(n + 1);
            let mut gold = rough[0].follow(one, up_one).0 + rough[1].follow(two, up_two).0;
            let part = 1.0 / rests.len() as f64;
            for rest in rests {
                let (more, [a, b]) = least(rest, [one, two], &ends);
                gold += part * more;
                up_one[a] -= part;
                up_two[b] -= part;
            }
            gold
        };
        let between = |part: &f64| -> Vec<f64> {
            let mix = |(a, b): (&f64, &f64)| (1.0 - part) * a + part * b;
            both.iter().zip(&priced).map(mix).collect()
        };
        let parts = [0.0, 0.03, 0.1, 0.25, 0.5, 1.0];
        let tried = parts
            .iter()
            .map(between)
            .map(|told| (judge(&told, &mut vec![0.0; 2 * n + 2]), told));
        let first = tried.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1;
        let told = climb(first, &all_ends, step / 2.0, judge);
        Linked {
            groups: make(CLOSE),
            ends,
            told: [told[..=n].to_vec(), told[n + 1..].to_vec()],
        }
    }

    fn judge(&self, rests: &[Vec<f64>]) -> (f64, f64) {
        let told = [0, 1].map(|g| self.told[g].as_slice());
        let honed = |g: usize| self.groups[g].solve(told[g]);
        let more = rests.iter().map(|r| least(r, told, &self.ends).0);
        let (gold, error) = mean(&more.collect::<Vec<_>>());
        (honed(0) + honed(1) + gold, error)
    }
}

/// The best of some rounds up a hill that bends down everywhere: `judge` gives its height and adds the slope. Steps go by
/// the sign of the slope more than by its size (Adam), ever shorter.
fn climb(
    mut now: Vec<f64>,
    ends: &[usize],
    step: f64,
    judge: impl Fn(&[f64], &mut [f64]) -> f64,
) -> Vec<f64> {
    let mut best = (f64::NEG_INFINITY, now.clone());
    let (mut slope, mut size) = (vec![0.0; now.len()], vec![0.0; now.len()]);
    for k in 0..ROUNDS {
        let mut up = vec![0.0; now.len()];
        let height = judge(&now, &mut up);
        if height > best.0 {
            best = (height, now.clone());
        }
        let step = step * (1.0 - k as f64 / ROUNDS as f64);
        for a in ends {
            slope[*a] = 0.8 * slope[*a] + 0.2 * up[*a];
            size[*a] = 0.95 * size[*a] + 0.05 * up[*a] * up[*a];
            let off = |by: f64| 1.0 - f64::powi(by, k as i32 + 1);
            let (slope, size) = (slope[*a] / off(0.8), size[*a] / off(0.95));
            now[*a] += step * slope / (size.sqrt() + 1e-3);
        }
    }
    best.1
}

/// the least that the rest costs over what both groups were told, and at which ends of theirs
fn least(rest: &[f64], told: [&[f64]; 2], ends: &[Vec<usize>; 2]) -> (f64, [usize; 2]) {
    let n = rest.len() - 1;
    let mut best = (f64::INFINITY, [0; 2]);
    for a in &ends[0] {
        for b in &ends[1] {
            let x = rest[(a + b).min(n)] - told[0][*a] - told[1][*b];
            if x < best.0 {
                best = (x, [*a, *b]);
            }
        }
    }
    best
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
/// slots, it taken off, by need; no slot followed past `most` gold. Only right for the whole need unless `all`.
fn hindsight(
    roads: &[Road],
    kinds: &[Kind; 2],
    last: &[f64],
    cell: f64,
    most: f64,
    all: bool,
    luck: &Luck,
) -> Vec<f64> {
    let n = last.len() - 1;
    let mut front = last.to_vec();
    for (treasure, kind) in [false, true].into_iter().zip(kinds) {
        let mine = roads.iter().enumerate();
        let mine: Vec<_> = mine.filter(|r| r.1.slot.treasure == treasure).collect();
        // by steps of infusions so far; empty where none comes
        let mut rows = vec![front];
        for (i, road) in &mine {
            // of the last slot only the whole need matters
            let from = if !all && i + 1 == roads.len() && treasure {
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
    front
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::groups::tests::{Small, bought};
    use crate::system::{ARMOUR_STONE, EMBER, NEEDLE, WEAPON_STONE};

    /// A weapon and an armour piece with their own stock and shared fusion, against every order of taps.
    #[test]
    fn linked_is_under_the_best_and_near() {
        let market = Market::korea();
        let levels: Levels = [12, 25, 11, 25, 25, 25, 25, 25];
        for (taps, dear) in [(0.0, 1.0), (3.0, 0.7), (5.0, 0.5), (6.0, 1.0)] {
            let after = bought(&levels, [0, 2], dear, &market);
            let mut small = Small::new(&levels, [0, 2], &after, &market.materials);
            let (weapon, armour) = (small.ups[0][0].clone(), small.ups[1][0].clone());
            let mut stock = Stock::default();
            stock.0[WEAPON_STONE] = (taps * weapon.stone).round();
            stock.0[EMBER] = taps * weapon.juice as f64;
            stock.0[ARMOUR_STONE] = (1.5 * taps * armour.stone).round();
            stock.0[NEEDLE] = 0.5 * (taps * armour.juice as f64).round();
            stock.0[FUSION] = (taps * weapon.fusion).round();
            let least = small.from(&stock);
            let mut best = f64::NEG_INFINITY;
            for part in [0.0, 0.5, 1.0] {
                let mut prices = market.materials;
                prices[FUSION] *= part;
                let given = Given {
                    levels,
                    market: &market,
                    stock: &stock,
                    prices: &prices,
                };
                let rests = [after.clone()];
                let gold = Linked::new(&given, &rests, least).judge(&rests).0;
                best = best.max(gold - prices[FUSION] * stock.0[FUSION]);
            }
            assert!(
                (-0.15..0.002).contains(&(best / least - 1.0)),
                "{taps}: {best} {least}"
            );
        }
    }
}
