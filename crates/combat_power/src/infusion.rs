//! Infusion and accessory scrolls, one slot exactly, against what is still to pay (`Rest`) for the rest of the
//! way; `Rest::Price` gives a price in gold per 1% CP. State: phase, infusions since it rose (without
//! alterations that is all xp is) and the saved set of 3 lines, one of `SETS`. A backward DP over phase and
//! count; phase 11 has no end and is a search with recall; a scroll is one value `w` open in every state.
use crate::cp::Part;
use crate::parts::{self, Kind, Line};
use crate::system::{ACCESSORY_CORE, Market, Rest, TREASURE_CORE};
use crate::tables::TABLES;
use std::collections::HashMap;
use std::sync::LazyLock;

/// tables.json, infusion.cost
pub const CORES: f64 = 10.0;
pub const GOLD: [f64; 2] = [1000.0, 3000.0];

pub const PHASES: usize = 11;
/// kinds 0-3 by grade 0-4, then every line without CP
const TYPES: usize = 21;

/// the sets of 3 lines, lines without CP as one, and the chance an infusion rolls each
pub struct Sets {
    pub lines: Vec<[Line; 3]>,
    pub prob: Vec<f64>,
    index: Vec<usize>,
}

fn line_type(Line(kind, grade): Line) -> usize {
    match kind {
        Kind::None => TYPES - 1,
        _ => kind as usize * 5 + grade,
    }
}

impl Sets {
    pub fn of(&self, lines: &[Line]) -> usize {
        let code = lines.iter().fold(0, |c, l| c * TYPES + line_type(*l));
        self.index[code]
    }

    /// three lines without CP, worth the same as none saved
    pub fn nothing(&self) -> usize {
        self.of(&[Line(Kind::None, 0); 3])
    }
}

pub static SETS: LazyLock<Sets> = LazyLock::new(|| {
    let t = &TABLES.infusion;
    let kinds = [
        (Kind::SkillPower, "skill_power"),
        (Kind::SkillDamage, "skill_damage"),
        (Kind::FlatAttack, "flat_attack"),
        (Kind::MainStat, "main_stat"),
    ];
    let mut types = Vec::new();
    for (kind, name) in kinds {
        for (grade, pct) in t.grade_pct_low_to_high.iter().enumerate() {
            types.push((Line(kind, grade), t.kind_pct[name] * pct / 1e4));
        }
    }
    let none = ["mana", "physical_defence", "magic_defence"];
    let none: f64 = none.iter().map(|k| t.kind_pct[*k] / 100.0).sum();
    types.push((Line(Kind::None, 0), none));
    let mut sets = Sets {
        lines: Vec::new(),
        prob: Vec::new(),
        index: vec![0; TYPES.pow(3)],
    };
    for code in 0..TYPES.pow(3) {
        let mut l = [code / TYPES / TYPES, code / TYPES % TYPES, code % TYPES];
        let p: f64 = l.iter().map(|i| types[*i].1).product();
        l.sort();
        // a sorted code comes before its other orders
        let first = (l[0] * TYPES + l[1]) * TYPES + l[2];
        if first == code {
            sets.index[code] = sets.lines.len();
            sets.lines.push(l.map(|i| types[i].0));
            sets.prob.push(0.0);
        }
        sets.index[code] = sets.index[first];
        sets.prob[sets.index[code]] += p;
    }
    sets
});

/// The problem of one slot. Phases are counted from 0 in the fields.
pub struct Chain {
    /// gold an infusion
    pub cost: f64,
    /// per phase below the top: infusions that surely raise it, and the chance of each to raise it at once
    pub rise: Vec<(usize, f64)>,
    pub prob: Vec<f64>,
    /// by phase and set: the value of stopping there
    pub stop: Vec<Vec<f64>>,
    /// by phase and set: how good the slot is (ln CP); what `Keep::Now` goes by
    pub worth: Vec<Vec<f64>>,
    /// price, phase and set
    pub scrolls: Vec<(f64, usize, usize)>,
}

/// infusions that surely raise a phase, and the chance of each to do it at once
pub fn rises() -> Vec<(usize, f64)> {
    let p = &TABLES.infusion.phase;
    (0..PHASES - 1)
        .map(|i| {
            let n = p.xp_needed_from_phase_1[i].div_ceil(p.infusion_xp[i]);
            (n as usize, p.infusion_instant_pct[i] / 100.0)
        })
        .collect()
}

impl Chain {
    /// `others` is every part of the character but this slot; `scrolls` is "necklace", "earring" or "ring"
    pub fn slot(
        treasure: bool,
        scrolls: Option<&str>,
        market: &Market,
        others: Part,
        orb: f64,
        rest: &Rest,
    ) -> Chain {
        let t = treasure as usize;
        let core = [ACCESSORY_CORE, TREASURE_CORE][t];
        let worth: Vec<Vec<f64>> = (1..=PHASES)
            .map(|at| {
                let base = others + parts::phase(treasure, at);
                let line = |l: &Line| parts::line(treasure, *l, at);
                (SETS.lines.iter())
                    .map(|s| (base + s.iter().map(line).sum()).cp(orb).ln())
                    .collect()
            })
            .collect();
        let stop = (worth.iter())
            .map(|w| w.iter().map(|c| -rest.at(*c)).collect())
            .collect();
        let scrolls = scrolls.map_or(Vec::new(), |kind| {
            (TABLES.scrolls.accessory.iter())
                .map(|s| {
                    let price = market.scrolls[kind][s.grade - 1];
                    (price, s.phase - 1, SETS.of(&s.lines))
                })
                .collect()
        });
        Chain {
            cost: GOLD[t] + CORES * market.materials[core],
            rise: rises(),
            prob: SETS.prob.clone(),
            stop,
            worth,
            scrolls,
        }
    }
}

impl Chain {
    /// A quicker chain of fewer sets: those within `width` of ln CP at phase 6 count as one, a scroll's
    /// lines stay on their own. Also which of them each set is.
    pub fn coarse(&self, width: f64) -> (Chain, Vec<usize>) {
        let mut keys = HashMap::new();
        let bin: Vec<usize> = (0..self.prob.len())
            .map(|s| {
                let alone = self.scrolls.iter().any(|x| x.2 == s);
                let near = (self.worth[5][s] / width).floor() as i64;
                let key = (alone, if alone { s as i64 } else { near });
                let next = keys.len();
                *keys.entry(key).or_insert(next)
            })
            .collect();
        let mut prob = vec![0.0; keys.len()];
        (self.prob.iter().zip(&bin)).for_each(|(p, b)| prob[*b] += p);
        let mean = |by_phase: &[Vec<f64>]| -> Vec<Vec<f64>> {
            (by_phase.iter())
                .map(|v| {
                    let mut out = vec![0.0; prob.len()];
                    for (s, b) in bin.iter().enumerate() {
                        out[*b] += self.prob[s] / prob[*b] * v[s];
                    }
                    out
                })
                .collect()
        };
        let chain = Chain {
            cost: self.cost,
            rise: self.rise.clone(),
            stop: mean(&self.stop),
            worth: mean(&self.worth),
            scrolls: (self.scrolls.iter())
                .map(|&(price, phase, set)| (price, phase, bin[set]))
                .collect(),
            prob,
        };
        (chain, bin)
    }
}

/// which of the saved and the new set is saved
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keep {
    /// whichever is worth more from here on: the exact solve
    Best,
    /// the better lines at the present phase: faster, and near enough to exact
    Now,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Stop,
    Infuse,
    /// index into `Chain::scrolls`
    Scroll(usize),
}

pub struct Solved<'a> {
    pub chain: &'a Chain,
    keep: Keep,
    /// first layer of each phase; a layer is a (phase, count) pair
    first: Vec<usize>,
    /// by phase: the sets from the worst lines up, and where each set is in that
    order: Vec<Vec<usize>>,
    at: Vec<Vec<usize>>,
    /// by layer, each in its phase's order
    values: Vec<f64>,
    /// value of the best scroll, and which it is
    w: f64,
    scroll: usize,
    pub passes: usize,
}

/// sets from the lowest value up
fn sorted(values: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
    order
}

/// an order that is nearly right already
fn resort(order: &mut [usize], values: &[f64]) {
    for i in 1..order.len() {
        let (s, v) = (order[i], values[order[i]]);
        let mut j = i;
        while j > 0 && values[order[j - 1]] > v {
            order[j] = order[j - 1];
            j -= 1;
        }
        order[j] = s;
    }
}

/// E value of the better of s and a new set, for every s; `order` is from worst to best
fn expect_best(prob: &[f64], order: &[usize], values: &[f64], out: &mut [f64]) {
    let mut below = 0.0;
    for &s in order {
        below += prob[s];
        out[s] = values[s] * below;
    }
    let mut above = 0.0;
    for &s in order.iter().rev() {
        out[s] += above;
        above += prob[s] * values[s];
    }
}

/// The value z of going on where infusions never end: E max(u(new) - z, 0) = cost.
fn reservation(prob: &[f64], u: &[f64], cost: f64) -> f64 {
    let mut order = sorted(u);
    order.reverse();
    let (mut mass, mut sum, mut z) = (0.0, 0.0, f64::NEG_INFINITY);
    for &s in &order {
        if u[s] <= z || u[s] == f64::NEG_INFINITY {
            break;
        }
        mass += prob[s];
        sum += prob[s] * u[s];
        z = (sum - cost) / mass;
    }
    z
}

impl Chain {
    pub fn solve(&self, keep: Keep) -> Solved<'_> {
        let mut first = vec![0];
        for (n, _) in &self.rise {
            first.push(first.last().unwrap() + n);
        }
        let layers = first.last().unwrap() + 1;
        let order: Vec<Vec<usize>> = self.worth.iter().map(|w| sorted(w)).collect();
        let at = (order.iter())
            .map(|o| {
                let mut at = vec![0; o.len()];
                o.iter().enumerate().for_each(|(i, s)| at[*s] = i);
                at
            })
            .collect();
        let mut solved = Solved {
            chain: self,
            keep,
            first,
            order,
            at,
            values: vec![0.0; layers * self.prob.len()],
            w: f64::NEG_INFINITY,
            scroll: 0,
            passes: 0,
        };
        // using a scroll and stopping, to begin with
        let and_stop = |&(price, phase, set): &(f64, usize, usize)| self.stop[phase][set] - price;
        (solved.w, solved.scroll) = best(self.scrolls.iter().map(and_stop));
        loop {
            solved.backward();
            solved.passes += 1;
            let found = self
                .scrolls
                .iter()
                .map(|&(price, phase, set)| solved.value(phase + 1, 0, set) - price);
            let (w, scroll) = best(found);
            // within a gold, or a millionth
            if w <= solved.w || w - solved.w <= (-1e-6 * w).max(1.0) {
                return solved;
            }
            (solved.w, solved.scroll) = (w, scroll);
        }
    }
}

impl Solved<'_> {
    /// the value of a state if this much could be had instead at any time, once
    pub fn or_once(&self, w: f64, (phase, count, set): (usize, usize, usize)) -> f64 {
        let mut with = Solved {
            chain: self.chain,
            keep: self.keep,
            first: self.first.clone(),
            order: self.order.clone(),
            at: self.at.clone(),
            values: self.values.clone(),
            w: self.w.max(w),
            scroll: 0,
            passes: 0,
        };
        with.backward();
        with.value(phase, count, set)
    }
}

/// the highest and where it is
fn best(values: impl Iterator<Item = f64>) -> (f64, usize) {
    values.enumerate().fold(
        (f64::NEG_INFINITY, 0),
        |a, (i, v)| {
            if v > a.0 { (v, i) } else { a }
        },
    )
}

impl Solved<'_> {
    fn backward(&mut self) {
        let chain = self.chain;
        let (n, w, top) = (chain.prob.len(), self.w, chain.rise.len());
        let in_order =
            |v: &[f64], p: usize| -> Vec<f64> { self.order[p].iter().map(|s| v[*s]).collect() };
        let u: Vec<f64> = chain.stop[top].iter().map(|s| s.max(w)).collect();
        let z = reservation(&chain.prob, &u, chain.cost);
        let at_top = &mut self.values[self.first[top] * n..];
        for (v, u) in at_top.iter_mut().zip(in_order(&u, top)) {
            *v = u.max(z);
        }
        let (mut risen, mut stay) = (vec![0.0; n], vec![0.0; n]);
        for p in (0..top).rev() {
            let (count, chance) = chain.rise[p];
            let (order, prob) = (&self.order[p + 1], in_order(&chain.prob, p + 1));
            let next = &self.values[self.first[p + 1] * n..][..n];
            let best: Vec<usize> = match self.keep {
                Keep::Best => sorted(next),
                Keep::Now => (0..n).collect(),
            };
            expect_best(&prob, &best, next, &mut stay);
            for s in 0..n {
                risen[self.at[p][order[s]]] = stay[s];
            }
            let prob = in_order(&chain.prob, p);
            let below: Vec<f64> = prob
                .iter()
                .scan(0.0, |sum, p| {
                    *sum += p;
                    Some(*sum)
                })
                .collect();
            let floor: Vec<f64> = in_order(&chain.stop[p], p)
                .iter()
                .map(|s| s.max(w))
                .collect();
            let mut best: Vec<usize> = (0..n).collect();
            for x in (0..count).rev() {
                let layer = self.first[p] + x;
                let (low, high) = self.values.split_at_mut((layer + 1) * n);
                let (now, same) = (&mut low[layer * n..], &high[..n]);
                if x == count - 1 {
                    for i in 0..n {
                        now[i] = floor[i].max(risen[i] - chain.cost);
                    }
                    continue;
                }
                let on = |i: usize, stay: f64| {
                    floor[i].max(chance * risen[i] + (1.0 - chance) * stay - chain.cost)
                };
                match self.keep {
                    // `expect_best` in one pass, as the order is that of the positions
                    Keep::Now => {
                        let (stay, fail) = (1.0 - chance, chain.cost);
                        let mut above = 0.0;
                        let each = (now.iter_mut().zip(same))
                            .zip(below.iter().zip(&prob))
                            .zip(risen.iter().zip(&floor));
                        for (((now, v), (below, prob)), (risen, floor)) in each.rev() {
                            let on = chance * risen + stay * (v * below + above) - fail;
                            *now = if on > *floor { on } else { *floor };
                            above += prob * v;
                        }
                    }
                    Keep::Best => {
                        resort(&mut best, same);
                        expect_best(&prob, &best, same, &mut stay);
                        for i in 0..n {
                            now[i] = on(i, stay[i]);
                        }
                    }
                }
            }
        }
    }

    fn layer(&self, phase: usize, count: usize) -> &[f64] {
        let n = self.chain.prob.len();
        &self.values[(self.first[phase] + count) * n..][..n]
    }

    /// values by set, not by position
    fn by_set(&self, phase: usize, count: usize) -> Vec<f64> {
        let layer = self.layer(phase, count);
        self.at[phase].iter().map(|i| layer[*i]).collect()
    }

    /// phase from 1, `count` infusions since it rose
    pub fn value(&self, phase: usize, count: usize, set: usize) -> f64 {
        self.layer(phase - 1, count)[self.at[phase - 1][set]]
    }

    pub fn action(&self, phase: usize, count: usize, set: usize) -> Action {
        let v = self.value(phase, count, set);
        if v <= self.chain.stop[phase - 1][set] {
            Action::Stop
        } else if v <= self.w {
            Action::Scroll(self.scroll)
        } else {
            Action::Infuse
        }
    }

    /// where a layer is in `rolled`, phase from 0
    pub fn place(&self, phase: usize, count: usize) -> usize {
        self.first[phase] + count
    }

    /// By layer and set saved before: the mean value once an infusion has come to that layer, the better set kept.
    pub fn rolled(&self) -> Vec<Vec<f64>> {
        let n = self.chain.prob.len();
        let same: Vec<usize> = (0..n).collect();
        let mut out = vec![];
        for (p, order) in self.order.iter().enumerate() {
            let prob: Vec<f64> = order.iter().map(|s| self.chain.prob[*s]).collect();
            let count = self.chain.rise.get(p).map_or(1, |r| r.0);
            for x in 0..count {
                let mut mean = vec![0.0; n];
                expect_best(&prob, &same, self.layer(p, x), &mut mean);
                out.push(self.at[p].iter().map(|i| mean[*i]).collect());
            }
        }
        out
    }

    /// The set to save, told the phase and count after the infusion.
    pub fn keep(&self, phase: usize, count: usize, old: usize, new: usize) -> usize {
        let better = match self.keep {
            Keep::Best => self.value(phase, count, new) > self.value(phase, count, old),
            Keep::Now => self.at[phase - 1][new] > self.at[phase - 1][old],
        };
        if better { new } else { old }
    }
}

/// A slot with owned cores: its infusions are cheap while they last, so what is left of them is part of the state.
/// Without any left it is a `Solved`. Followed in steps of `each` infusions.
pub struct Owned {
    pub each: usize,
    /// steps it takes for a phase, and the layers before each
    counts: Vec<usize>,
    first: Vec<usize>,
    sets: usize,
    /// by steps owned from 0; a phase's part is by set in its order, then steps since it rose
    values: Vec<Vec<f32>>,
    /// by steps owned from 1: value of the best scroll, and which
    scroll: Vec<(f64, usize)>,
    cost: f64,
    at: Vec<Vec<usize>>,
}

impl Chain {
    /// By steps of owned cores (`stops`: the value of stopping by phase and set, for each from 0): the value from a
    /// state, and all values if `record`. An infusion costs `cost`, or `cheap` while cores are owned.
    pub fn owned(
        &self,
        cheap: f64,
        each: usize,
        stops: &[Vec<Vec<f64>>],
        (phase, count, set): (usize, usize, usize),
        record: bool,
    ) -> (Vec<f64>, Owned) {
        let without = self.solve(Keep::Now);
        let (n, top) = (self.prob.len(), self.rise.len());
        let near = |x: usize| (x + each / 2) / each;
        let mut counts: Vec<usize> = self.rise.iter().map(|r| near(r.0).max(1)).collect();
        counts.push(1);
        let first: Vec<usize> = (0..=top).map(|p| counts[..p].iter().sum()).collect();
        let layers = first[top] + 1;
        // the best of a step's rolls
        let mut prob = vec![vec![0.0; n]; top + 1];
        let mut below = vec![vec![0.0; n]; top + 1];
        for p in 0..=top {
            let (mut sum, mut last) = (0.0f64, 0.0);
            for (i, s) in without.order[p].iter().enumerate() {
                sum += self.prob[*s];
                below[p][i] = sum.min(1.0).powi(each as i32);
                prob[p][i] = below[p][i] - last;
                last = below[p][i];
            }
        }
        // where a set is in the next phase's order
        let up: Vec<Vec<usize>> = (0..top)
            .map(|p| {
                without.order[p]
                    .iter()
                    .map(|s| without.at[p + 1][*s])
                    .collect()
            })
            .collect();
        let start = near(count).min(counts[phase - 1] - 1);
        let steps = stops.len() - 1;
        let mut old = vec![0.0; layers * n];
        for p in 0..=top {
            let most = self.rise.get(p).map_or(1, |r| r.0);
            for x in 0..counts[p] {
                let from = without.layer(p, (x * each).min(most - 1));
                for (i, v) in from.iter().enumerate() {
                    old[first[p] * n + i * counts[p] + x] = *v;
                }
            }
        }
        let mut now = old.clone();
        let mut values = vec![without.value(phase, count, set)];
        let mut out = Owned {
            each,
            sets: n,
            values: vec![],
            scroll: vec![],
            cost: cheap,
            at: without.at.clone(),
            counts,
            first,
        };
        let cost = cheap * each as f64;
        let kept = |v: &[f64]| v.iter().map(|x| *x as f32).collect::<Vec<f32>>();
        if record {
            out.values.push(kept(&old));
        }
        let (mut risen, mut floor) = (vec![0.0; n], vec![0.0; n]);
        for (k, stops) in stops.iter().enumerate().skip(1) {
            // what can be reached from the start by then
            let reach = |p: usize| (steps - k) + 2 + if p + 1 == phase { start } else { 0 };
            for p in (0..=top).rev() {
                (floor.iter_mut().zip(&without.order[p])).for_each(|(f, s)| *f = stops[p][*s]);
                if p < top {
                    let next = &old[out.first[p + 1] * n..];
                    let next = |i: usize| next[i * out.counts[p + 1]];
                    let mut above = 0.0;
                    let mut stay = vec![0.0; n];
                    for i in (0..n).rev() {
                        stay[i] = next(i) * below[p + 1][i] + above;
                        above += prob[p + 1][i] * next(i);
                    }
                    (risen.iter_mut().zip(&up[p])).for_each(|(r, i)| *r = stay[*i]);
                }
                let count = out.counts[p];
                let far = count.min(reach(p));
                let block = out.first[p] * n..(out.first[p] + count) * n;
                let chance = self
                    .rise
                    .get(p)
                    .map_or(0.0, |r| 1.0 - (1.0 - r.1).powi(each as i32));
                let stay = 1.0 - chance;
                // all but the step that surely rises, side by side; at the top a step stays where it is
                let (on, skip) = if p < top {
                    (far.min(count - 1), 1)
                } else {
                    (1, 0)
                };
                let mut above = vec![0.0; on];
                let rows = now[block.clone()]
                    .chunks_exact_mut(count)
                    .zip(old[block].chunks_exact(count));
                for (i, (to, same)) in rows.enumerate().rev() {
                    let (rise, keep) = (chance * risen[i] - cost, stay * below[p][i]);
                    let (floor, prob) = (floor[i], prob[p][i]);
                    for ((to, same), above) in
                        to[..on].iter_mut().zip(&same[skip..]).zip(&mut above)
                    {
                        let v = rise + keep * same + stay * *above;
                        *to = if v > floor { v } else { floor };
                        *above += prob * same;
                    }
                    if p < top && far == count {
                        to[count - 1] = (risen[i] - cost).max(floor);
                    }
                }
            }
            let used = self.scrolls.iter().map(|&(price, phase, set)| {
                now[out.first[phase] * n + without.at[phase][set] * out.counts[phase]] - price
            });
            let (w, scroll) = best(used);
            if w > f64::NEG_INFINITY {
                now.iter_mut().for_each(|v| *v = v.max(w));
            }
            let at = without.at[phase - 1][set] * out.counts[phase - 1] + start;
            values.push(now[out.first[phase - 1] * n + at]);
            out.scroll.push((w, scroll));
            if record {
                out.values.push(kept(&now));
            }
            std::mem::swap(&mut old, &mut now);
        }
        (values, out)
    }
}

impl Owned {
    /// infusions the steps cover
    pub fn covers(&self) -> usize {
        self.each * (self.values.len() - 1)
    }

    /// The value of a state (phase from 0, infusions since it rose, position in the phase's order) with cores left
    /// for so many infusions, between steps on lines.
    fn state(&self, chain: &Chain, left: usize, (p, count, i): (usize, usize, usize)) -> f64 {
        let k = left as f64 / self.each as f64;
        let (low, part) = (k as usize, k.fract());
        let most = chain.rise.get(p).map_or(1, |r| r.0);
        let x = count as f64 / most as f64 * self.counts[p] as f64;
        let at = |k: usize, x: usize| {
            let row = self.first[p] * self.sets + i * self.counts[p];
            self.values[k][row + x.min(self.counts[p] - 1)] as f64
        };
        let line = |k: usize| {
            let y = x.fract();
            at(k, x as usize) * (1.0 - y) + at(k, x as usize + 1) * y
        };
        match part {
            0.0 => line(low),
            _ => line(low) * (1.0 - part) + line(low + 1) * part,
        }
    }

    /// The same by phase from 1 and set.
    pub fn value(&self, chain: &Chain, left: usize, at: (usize, usize, usize)) -> f64 {
        let (phase, count, set) = at;
        self.state(chain, left, (phase - 1, count, self.at[phase - 1][set]))
    }

    /// The value of infusing once more with cores left for `left`, 1 to `covers`; and that of the best scroll, and
    /// which it is.
    pub fn on(&self, chain: &Chain, left: usize, at: (usize, usize, usize)) -> (f64, (f64, usize)) {
        let value = |p: usize, count: usize, i: usize| self.state(chain, left - 1, (p, count, i));
        let scroll =
            self.scroll[((left + self.each / 2) / self.each).clamp(1, self.scroll.len()) - 1];
        (expect(chain, &self.at, at, value) - self.cost, scroll)
    }
}

/// mean value after an infusion, `value` by phase from 0, infusions since it rose and position in the phase's order
fn expect(
    chain: &Chain,
    place: &[Vec<usize>],
    (phase, count, set): (usize, usize, usize),
    value: impl Fn(usize, usize, usize) -> f64,
) -> f64 {
    let p = phase - 1;
    let mean = |p: usize, count: usize| -> f64 {
        let (at, saved) = (&place[p], place[p][set]);
        let below: f64 = (at.iter().zip(&chain.prob))
            .filter(|x| *x.0 <= saved)
            .map(|x| x.1)
            .sum();
        let better = (at.iter().zip(&chain.prob)).filter(|x| *x.0 > saved);
        below * value(p, count, saved) + better.map(|(i, q)| q * value(p, count, *i)).sum::<f64>()
    };
    match chain.rise.get(p) {
        None => mean(p, 0),
        Some((most, _)) if count + 1 >= *most => mean(p + 1, 0),
        Some((_, q)) => q * mean(p + 1, 0) + (1.0 - q) * mean(p, count + 1),
    }
}

impl Solved<'_> {
    /// as `Owned::on`, without cores
    pub fn on(&self, at: (usize, usize, usize)) -> (f64, (f64, usize)) {
        let value = |p: usize, count: usize, i: usize| self.layer(p, count)[i];
        (
            expect(self.chain, &self.at, at, value) - self.chain.cost,
            (self.w, self.scroll),
        )
    }
}

/// What comes of playing the solved policy from a state, exactly.
#[derive(Debug)]
pub struct Stats {
    /// mean gold, scrolls included
    pub gold: f64,
    pub infusions: f64,
    /// mean uses of each of `Chain::scrolls`
    pub scrolls: Vec<f64>,
    /// chance to end at each phase from 1
    pub phase: Vec<f64>,
    /// mean `Chain::worth` and `Chain::stop` at the end, and the mean square of the first
    pub worth: f64,
    pub stop: f64,
    pub square: f64,
    /// mean scrolls used after at least one infusion, by the phase from 1 they are used at
    pub late_scrolls: Vec<f64>,
}

impl Solved<'_> {
    pub fn stats(&self, phase: usize, count: usize, set: usize) -> Stats {
        let chain = self.chain;
        let (n, top) = (chain.prob.len(), chain.rise.len());
        let layers = self.first[top] + 1;
        let mut mass = vec![0.0; layers * n];
        // what a scroll gave and no infusion has touched
        let mut fresh = vec![0.0; layers * n];
        let mut out = Stats {
            gold: 0.0,
            infusions: 0.0,
            scrolls: vec![0.0; chain.scrolls.len()],
            phase: vec![0.0; top + 1],
            worth: 0.0,
            stop: 0.0,
            square: 0.0,
            late_scrolls: vec![0.0; top + 1],
        };
        let start = (self.first[phase - 1] + count) * n + set;
        mass[start] = 1.0;
        fresh[start] = 1.0;
        let mut left = 1.0;
        while left > 1e-12 {
            for p in 0..=top {
                let counts = chain.rise.get(p).map_or(1, |r| r.0);
                for x in 0..counts {
                    let layer = self.first[p] + x;
                    let here: Vec<f64> = mass[layer * n..][..n].to_vec();
                    if here.iter().sum::<f64>() < 1e-15 {
                        continue;
                    }
                    let new: Vec<f64> = fresh[layer * n..][..n].to_vec();
                    mass[layer * n..][..n].fill(0.0);
                    fresh[layer * n..][..n].fill(0.0);
                    let mut going = vec![0.0; n];
                    for s in 0..n {
                        let m = here[s];
                        if m == 0.0 {
                            continue;
                        }
                        match self.action(p + 1, x, s) {
                            Action::Stop => {
                                out.phase[p] += m;
                                out.worth += m * chain.worth[p][s];
                                out.square += m * chain.worth[p][s].powi(2);
                                out.stop += m * chain.stop[p][s];
                            }
                            Action::Scroll(k) => {
                                let (price, to, set) = chain.scrolls[k];
                                out.scrolls[k] += m;
                                out.gold += m * price;
                                out.late_scrolls[p] += m - new[s].min(m);
                                let at = self.first[to] * n + set;
                                mass[at] += m;
                                fresh[at] += m;
                            }
                            Action::Infuse => going[s] = m,
                        }
                    }
                    let total: f64 = going.iter().sum();
                    if total == 0.0 {
                        continue;
                    }
                    if p == top {
                        // infuse until a set that is good enough to leave with
                        let good: Vec<usize> = (0..n)
                            .filter(|s| self.action(p + 1, 0, *s) != Action::Infuse)
                            .collect();
                        let chance: f64 = good.iter().map(|s| chain.prob[*s]).sum();
                        out.infusions += total / chance;
                        out.gold += total / chance * chain.cost;
                        for s in good {
                            // its action is carried out on the next pass
                            mass[layer * n + s] += total * chain.prob[s] / chance;
                        }
                        continue;
                    }
                    out.infusions += total;
                    out.gold += total * chain.cost;
                    let (count, chance) = chain.rise[p];
                    let q = if x == count - 1 { 1.0 } else { chance };
                    for (phase, to, count, share) in [
                        (p + 1, self.first[p + 1], 0, q),
                        (p, layer + 1, x + 1, 1.0 - q),
                    ] {
                        if share == 0.0 {
                            continue;
                        }
                        let sorted_by_value;
                        let order = match self.keep {
                            Keep::Best => {
                                sorted_by_value = sorted(&self.by_set(phase, count));
                                &sorted_by_value
                            }
                            Keep::Now => &self.order[phase],
                        };
                        let into = &mut mass[to * n..][..n];
                        let (mut below, mut under) = (0.0, 0.0);
                        for &s in order {
                            below += chain.prob[s];
                            into[s] += share * (going[s] * below + chain.prob[s] * under);
                            under += going[s];
                        }
                    }
                }
            }
            left = mass.iter().sum();
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_and_most_infusions_to_the_top() {
        let rise = rises();
        let mean: f64 = (rise.iter())
            .map(|&(n, q)| (1.0 - (1.0 - q).powi(n as i32)) / q)
            .sum();
        assert_eq!(rise.iter().map(|r| r.0).sum::<usize>(), 1121);
        assert!((mean - 516.06).abs() < 0.005, "{mean}");
    }

    #[test]
    fn sets_are_whole() {
        assert_eq!(SETS.lines.len(), 1771);
        assert!((SETS.prob.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        // at least one top-grade skill power line: each line is one with 4.5% x 5.5%
        let top = Line(Kind::SkillPower, 4);
        let found: f64 = (0..SETS.lines.len())
            .filter(|s| SETS.lines[*s].contains(&top))
            .map(|s| SETS.prob[s])
            .sum();
        let by_hand = 1.0 - (1.0 - 0.045 * 0.055f64).powi(3);
        assert!((found - by_hand).abs() < 1e-12, "{found} {by_hand}");
        for (s, lines) in SETS.lines.iter().enumerate() {
            assert_eq!(SETS.of(&[lines[2], lines[0], lines[1]]), s);
        }
    }

    /// one free scroll that can be held back, against value iteration with it and without
    #[test]
    fn one_scroll_once() {
        let worth = [
            [0.0, 1.0, 2.0, 5.0],
            [1.0, 2.6, 3.0, 7.0],
            [2.0, 5.0, 4.0, 10.0],
        ];
        let prob = [0.5, 0.25, 0.2, 0.05];
        let rise = vec![(3, 0.2), (4, 0.1)];
        for (gold, to) in [
            (10.0, (1, 2)),
            (100.0, (0, 2)),
            (100.0, (1, 1)),
            (1000.0, (1, 3)),
        ] {
            let stop = worth.iter().map(|p| p.iter().map(|w| gold * w).collect());
            let chain = Chain {
                cost: 40.0,
                rise: rise.clone(),
                prob: prob.to_vec(),
                stop: stop.collect(),
                worth: worth.iter().map(|w| w.to_vec()).collect(),
                scrolls: vec![],
            };
            // by set, place (phases one after the other) and whether the scroll is left
            let phase = [0, 0, 0, 1, 1, 1, 1, 2];
            let mut v = [[[0.0f64; 4]; 8]; 2];
            for _ in 0..3000 {
                for left in 0..2 {
                    for at in 0..8 {
                        for set in 0..4 {
                            let p: usize = phase[at];
                            let reach = |to: usize| -> f64 {
                                let best = |new: usize| v[left][to][set].max(v[left][to][new]);
                                (0..4).map(|new| prob[new] * best(new)).sum()
                            };
                            let up = phase.iter().position(|x| *x == p + 1);
                            let on = match up {
                                None => reach(at),
                                Some(up) if up == at + 1 => reach(up),
                                Some(up) => {
                                    rise[p].1 * reach(up) + (1.0 - rise[p].1) * reach(at + 1)
                                }
                            };
                            let used = phase.iter().position(|x| *x == to.0).unwrap();
                            let scroll = if left == 1 { v[0][used][to.1] } else { 0.0 };
                            let best = (gold * worth[p][set]).max(on - 40.0).max(scroll);
                            v[left][at][set] = best;
                        }
                    }
                }
            }
            let solved = chain.solve(Keep::Best);
            let with = solved.value(to.0 + 1, 0, to.1);
            for (at, set) in (0..8).flat_map(|a| (0..4).map(move |s| (a, s))) {
                let p = phase[at];
                let count = at - phase.iter().position(|x| *x == p).unwrap();
                let held = solved.or_once(with, (p + 1, count, set));
                let off = (held - v[1][at][set]).abs()
                    + (solved.value(p + 1, count, set) - v[0][at][set]).abs();
                assert!(
                    off < 1e-6,
                    "{gold} {to:?} {at} {set}: {held} {:?}",
                    v[1][at][set]
                );
            }
        }
    }

    /// three phases, a few sets and two scrolls, against value iteration over every state
    #[test]
    fn tiny_against_value_iteration() {
        let worth: Vec<Vec<f64>> = vec![
            vec![0.0, 1.0, 2.0, 5.0],
            vec![1.0, 2.6, 3.0, 7.0],
            // the middle two change places
            vec![2.0, 5.0, 4.0, 10.0],
        ];
        for (gold, scrolls) in [
            (10.0, vec![]),
            (100.0, vec![(30.0, 0, 2), (150.0, 1, 3)]),
            (1000.0, vec![(5.0, 0, 1), (900.0, 1, 2)]),
        ] {
            let chain = Chain {
                cost: 40.0,
                rise: vec![(3, 0.2), (4, 0.1)],
                prob: vec![0.5, 0.25, 0.2, 0.05],
                stop: (worth.iter())
                    .map(|p| p.iter().map(|w| gold * w).collect())
                    .collect(),
                worth: worth.clone(),
                scrolls,
            };
            let solved = chain.solve(Keep::Best);
            let counts = [3, 4, 1];
            let mut v = vec![[[0.0f64; 4]; 4]; 3];
            for _ in 0..5000 {
                for p in 0..3 {
                    for x in 0..counts[p] {
                        for s in 0..4 {
                            let mut best = chain.stop[p][s];
                            let mut on = -chain.cost;
                            for new in 0..4 {
                                let next = |p: usize, x: usize| v[p][x][s].max(v[p][x][new]);
                                on += chain.prob[new]
                                    * if p == 2 {
                                        next(2, 0)
                                    } else {
                                        let (n, q) = chain.rise[p];
                                        let q = if x == n - 1 { 1.0 } else { q };
                                        let stay = if q < 1.0 { next(p, x + 1) } else { 0.0 };
                                        q * next(p + 1, 0) + (1.0 - q) * stay
                                    };
                            }
                            best = best.max(on);
                            for &(price, to, set) in &chain.scrolls {
                                best = best.max(v[to][0][set] - price);
                            }
                            v[p][x][s] = best;
                        }
                    }
                }
            }
            for p in 0..3 {
                for x in 0..counts[p] {
                    for s in 0..4 {
                        let (a, b) = (solved.value(p + 1, x, s), v[p][x][s]);
                        // scrolls are settled within a gold
                        assert!((a - b).abs() < 1.5, "{gold} {p} {x} {s}: {a} {b}");
                    }
                }
            }
            let stats = solved.stats(1, 0, 0);
            assert!((stats.stop - stats.gold - solved.value(1, 0, 0)).abs() < 1.5);
        }
    }

    /// owned cores on a tiny chain, against the same worked out state by state
    #[test]
    fn owned_against_value_iteration() {
        let worth = vec![
            vec![0.0, 1.0, 2.0, 5.0],
            vec![1.0, 2.0, 3.0, 7.0],
            vec![2.0, 4.0, 5.0, 10.0],
        ];
        for scrolls in [vec![], vec![(30.0, 0, 2), (150.0, 1, 3)]] {
            let chain = Chain {
                cost: 40.0,
                rise: vec![(3, 0.2), (4, 0.1)],
                prob: vec![0.5, 0.25, 0.2, 0.05],
                stop: (worth.iter())
                    .map(|p| p.iter().map(|w| 100.0 * w).collect())
                    .collect(),
                worth: worth.clone(),
                scrolls,
            };
            // what is left over is worth something too
            let stops: Vec<Vec<Vec<f64>>> = (0..=9)
                .map(|n| {
                    let more = |w: &f64| 100.0 * w + 3.0 * n as f64;
                    worth.iter().map(|p| p.iter().map(more).collect()).collect()
                })
                .collect();
            let (values, owned) = chain.owned(10.0, 1, &stops, (1, 0, 0), true);
            let solved = chain.solve(Keep::Now);
            let mut old: Vec<Vec<Vec<f64>>> = (0..3)
                .map(|p| {
                    let at = |x| (0..4).map(|s| solved.value(p + 1, x, s)).collect();
                    (0..[3, 4, 1][p]).map(at).collect()
                })
                .collect();
            for n in 1..=9 {
                let mut now = old.clone();
                for p in 0..3 {
                    for x in 0..now[p].len() {
                        for s in 0..4 {
                            let mut on = -10.0;
                            for new in 0..4 {
                                let q = match p {
                                    2 => 0.0,
                                    _ if x + 1 == chain.rise[p].0 => 1.0,
                                    _ => chain.rise[p].1,
                                };
                                let b = s.max(new);
                                let up = if q > 0.0 { old[p + 1][0][b] } else { 0.0 };
                                let same = match p {
                                    2 => old[2][0][b],
                                    _ if q == 1.0 => 0.0,
                                    _ => old[p][x + 1][b],
                                };
                                on += chain.prob[new] * (q * up + (1.0 - q) * same);
                            }
                            now[p][x][s] = on.max(stops[n][p][s]);
                        }
                    }
                }
                let used = (chain.scrolls.iter()).map(|&(price, to, set)| now[to][0][set] - price);
                let w = used.fold(f64::NEG_INFINITY, f64::max);
                now.iter_mut()
                    .flatten()
                    .flatten()
                    .for_each(|v| *v = v.max(w));
                // scrolls without cores are settled within a gold
                assert!(
                    (values[n] - now[0][0][0]).abs() < 1.5,
                    "{n}: {} {}",
                    values[n],
                    now[0][0][0]
                );
                let (on, scroll) = owned.on(&chain, n, (1, 0, 0));
                let best = on.max(scroll.0).max(stops[n][0][0]);
                assert!((best - now[0][0][0]).abs() < 1.5, "{n}: {best}");
                old = now;
            }
        }
    }
}
