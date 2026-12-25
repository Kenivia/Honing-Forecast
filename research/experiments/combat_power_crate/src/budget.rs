//! Honing under a hard gold budget (research/experiments/combat_power_hard_budget/README.md): the most mean
//! %CP without ever making a tap the gold left can't pay for.
//! The base policies are whole plans: upgrades in order, each with its juice by tap and a tap cap; a
//! piece is dropped at its cap or once its next tap is unaffordable, and the plan goes on. A plan is
//! valued from any state by playing it on fixed luck, each upgrade's success swapped for its
//! chance. A library of plans is tuned once; at every report `Budget::next` takes the step, with
//! the best juice and cap for the state, that leaves the best plan's value highest.
//! Gold left over, and the artisan of unfinished upgrades, can be worth something (`settle`), as can
//! everything else it still buys (`rest`). `steps` puts honing, gems and purchases in one play.
pub mod gems;
pub mod steps;

use crate::cp::{CpModel, PIECES, Side};
use crate::fixed::{At, Fixed, Ladder, Player};
use crate::{FINISH, State, World};
use ahash::AHashMap;
use hf_core::eval::common::mix_hash;
use rand::rngs::SmallRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use std::sync::{Arc, Mutex};

const ROWS: usize = 12;
/// a state past the budget
const NEVER: f64 = -1e30;
/// up to this many ways through an upgrade are each valued; more are interpolated
const EXACT: usize = 150;

/// use of each curved row, then gold of the others
type Use = [f64; ROWS];

fn plus(a: &Use, b: &Use) -> Use {
    std::array::from_fn(|i| a[i] + b[i])
}

#[derive(Clone, Copy)]
pub struct Spot {
    pub done: usize,
    /// bit p: piece p bailed out of
    pub dropped: u32,
    used: Use,
    /// what the artisan left on dropped pieces is worth
    kept: f64,
}

/// an upgrade on one juice list, by taps made (index 0: one tap)
pub struct How {
    /// chance of success by this tap
    cum: Vec<f64>,
    used: Vec<Use>,
    kept: Vec<f64>,
    pub juice: Vec<u8>,
}

#[derive(Clone)]
pub struct Task {
    pub piece: usize,
    /// levels done before it
    pub level: usize,
    pub cap: usize,
    pub how: Arc<How>,
}

pub type Plan = Vec<Task>;

/// Stratified luck of every upgrade, [piece][level][play].
pub struct Luck {
    n: usize,
    u: Vec<Vec<Vec<f64>>>,
}

#[derive(Clone)]
pub struct Budget<'a> {
    f: &'a Fixed,
    /// %CP over the start by upgrades done, with what else the character has by now (`having`)
    gain: Vec<f64>,
    pub purse: f64,
    /// %CP a gold left over is worth
    pub left: f64,
    /// gold that can't be traded
    bound: f64,
    /// (row, from, rise in price)
    kinks: Vec<(usize, f64, f64)>,
    /// worth of the artisan at every node, [piece][level]
    kept: Vec<Vec<Vec<f64>>>,
    /// %CP the gold left over still buys once honing is over, by amount
    pub rest: Curve,
}

/// A concave increasing function of gold, from (0, 0), flat past its last point.
#[derive(Clone, Default, Debug)]
pub struct Curve {
    x: Vec<f64>,
    y: Vec<f64>,
}

impl Curve {
    /// straight lines through some points, not concave: only `at` can be asked
    pub fn through(points: &[(f64, f64)]) -> Curve {
        Curve {
            x: points.iter().map(|p| p.0).collect(),
            y: points.iter().map(|p| p.1 - points[0].1).collect(),
        }
    }

    /// every %CP times a factor
    pub fn times(mut self, by: f64) -> Curve {
        self.y.iter_mut().for_each(|y| *y *= by);
        self
    }

    /// the concave hull of some points, less its value at 0
    pub fn hull(mut points: Vec<(f64, f64)>) -> Curve {
        points.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
        let mut out: Vec<(f64, f64)> = vec![];
        for p in points {
            if out.last().is_some_and(|l| p.1 <= l.1) {
                continue;
            }
            while out.len() > 1 {
                let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
                if (b.1 - a.1) * (p.0 - b.0) > (p.1 - b.1) * (b.0 - a.0) {
                    break;
                }
                out.pop();
            }
            out.push(p);
        }
        let y0 = out.first().map_or(0.0, |p| p.1);
        Curve {
            x: out.iter().map(|p| p.0).collect(),
            y: out.iter().map(|p| p.1 - y0).collect(),
        }
    }

    pub fn at(&self, x: f64) -> f64 {
        let i = self.x.partition_point(|&a| a < x);
        if i == 0 {
            return 0.0;
        }
        match self.x.get(i) {
            None => self.y[i - 1],
            Some(&b) => {
                let (a, ya) = (self.x[i - 1], self.y[i - 1]);
                ya + (self.y[i] - ya) * (x - a) / (b - a)
            }
        }
    }

    /// the gold past which no more is added
    pub fn most(&self) -> f64 {
        self.x.last().copied().unwrap_or(0.0)
    }

    /// what gold past `x` adds to `had`
    pub fn past(&self, x: f64, had: f64) -> Curve {
        let after = self.x.iter().zip(&self.y).filter(|p| *p.0 > x);
        let after = after.map(|(a, y)| (a - x, (y - had).max(0.0)));
        Curve::through(&std::iter::once((0.0, 0.0)).chain(after).collect::<Vec<_>>())
    }

    /// what the last gold of `x` adds
    pub fn slope(&self, x: f64) -> f64 {
        let i = self.x.partition_point(|&a| a < x).max(1);
        if i >= self.x.len() {
            return 0.0;
        }
        (self.y[i] - self.y[i - 1]) / (self.x[i] - self.x[i - 1])
    }

    /// the most two curves give together, the gold split between them
    pub fn join(&self, other: &Curve) -> Curve {
        let pieces = |c: &Curve| -> Vec<(f64, f64)> {
            (1..c.x.len())
                .map(|i| (c.x[i] - c.x[i - 1], c.y[i] - c.y[i - 1]))
                .collect()
        };
        let mut all = [pieces(self), pieces(other)].concat();
        all.sort_by(|a, b| (b.1 / b.0).total_cmp(&(a.1 / a.0)));
        let (mut x, mut y) = (vec![0.0], vec![0.0]);
        for (dx, dy) in all {
            x.push(x.last().unwrap() + dx);
            y.push(y.last().unwrap() + dy);
        }
        Curve { x, y }
    }
}

impl<'a> Budget<'a> {
    /// `f` from a `World::budgeted`, `purse` all the gold that can be spent
    pub fn new(f: &'a Fixed, purse: f64) -> Budget<'a> {
        let n = f.rows.len();
        assert!(n < ROWS);
        let mut kinks = vec![(n, 0.0, 1.0)];
        for (r, row) in f.rows.iter().enumerate() {
            let mut before = 0.0;
            for &(from, price) in &row.bands {
                if price != before {
                    kinks.push((r, from, price - before));
                }
                before = price;
            }
        }
        let kept = (f.ladders.iter())
            .map(|ls| ls.iter().map(|l| vec![0.0; l.nodes.len()]).collect())
            .collect();
        Budget {
            f,
            gain: f.gain.clone(),
            purse,
            left: 0.0,
            bound: kinks.iter().find(|k| k.0 == f.gold).unwrap().1,
            kinks,
            kept,
            rest: Curve::default(),
        }
    }

    /// Gold left over is worth `gold` of `rate` (%CP per gold), and an unfinished upgrade's artisan
    /// `artisan` of what it adds to finishing the upgrade at market prices and that rate.
    pub fn settle(mut self, rate: f64, gold: f64, artisan: f64) -> Budget<'a> {
        self.left = rate * gold;
        for p in 0..PIECES {
            for (k, l) in self.f.ladders[p].iter().enumerate() {
                let price = |m: &(Vec<f64>, f64)| -> f64 {
                    let rows = self.f.rows.iter().zip(&m.0);
                    m.1 + rows.map(|(r, u)| r.price * u).sum::<f64>()
                };
                let (tap, juice) = (price(&l.cost), [price(&l.juice[0]), price(&l.juice[1])]);
                // least mean gold to finish from each node
                let mut c = vec![0.0; l.nodes.len()];
                for i in (0..c.len()).rev() {
                    let ways = l.taps(i).map(|(m, p, to)| {
                        let j: f64 = (0..2).map(|k| (m >> k & 1) as f64 * juice[k]).sum();
                        tap + j + (1.0 - p) * c[to]
                    });
                    let best = ways.fold(f64::INFINITY, f64::min);
                    c[i] = if best.is_finite() { best } else { 0.0 };
                }
                let at = |x: usize| self.gain[x * self.f.strides[p]];
                let worth = |c: f64| (at(k + 1) - at(k) - rate * c).max(0.0);
                let fresh = worth(price(&l.unlock) + c[0]);
                self.kept[p][k] = c.iter().map(|&c| artisan * (worth(c) - fresh)).collect();
                self.kept[p][k][0] = 0.0;
            }
        }
        self
    }

    /// nothing owned: every material at one price
    pub fn bare(&self) -> bool {
        self.f.rows.is_empty()
    }

    pub fn spent(&self, s: &Spot) -> f64 {
        self.cash(&s.used)
    }

    fn cash(&self, u: &Use) -> f64 {
        (self.kinks.iter())
            .map(|&(r, from, rise)| rise * (u[r] - from).max(0.0))
            .sum()
    }

    pub fn begin(&self) -> Spot {
        Spot {
            done: 0,
            dropped: 0,
            used: [0.0; ROWS],
            kept: 0.0,
        }
    }

    /// what a play that ends here is worth
    pub fn end(&self, s: &Spot) -> f64 {
        self.gain[s.done] + s.kept + self.over(s)
    }

    /// what the gold left is worth
    fn over(&self, s: &Spot) -> f64 {
        self.left * (self.purse - self.spent(s)) + self.rest.at(self.gold(s))
    }

    /// gold spent on anything that isn't trading
    pub fn pay(&self, s: &mut Spot, gold: f64) {
        s.used[self.f.gold] += gold;
    }

    /// the most %CP a plan of `library` makes, by the gold left of what is left at `s`
    pub fn by_gold(
        &self,
        library: &[Plan],
        s: &Spot,
        luck: &Luck,
        points: usize,
    ) -> Vec<(f64, f64)> {
        let all = self.gold(s);
        let at = |i: usize| {
            let x = all * i as f64 / points as f64;
            let mut t = *s;
            self.pay(&mut t, all - x);
            let v = library.iter().map(|p| self.value(p, &t, luck));
            (x, v.fold(f64::NEG_INFINITY, f64::max))
        };
        (0..=points).map(at).collect()
    }

    /// gold spent on trading, which bound gold can't pay
    pub fn trade(&self, s: &mut Spot, gold: f64) {
        s.used[self.f.rows.len()] += gold;
    }

    /// the same, with gold left over buying that
    pub fn with(&self, rest: Curve) -> Budget<'a> {
        Budget {
            rest,
            ..self.clone()
        }
    }

    /// the same, with what other systems gave: %CP is then everything's, not honing's alone
    pub fn having(&self, model: &CpModel, side: &Side) -> Budget<'a> {
        let at = |b: &[usize; PIECES]| std::array::from_fn(|p| self.f.start[p] + b[p]);
        Budget {
            gain: (self.f.boxes.iter())
                .map(|b| model.total(&at(b), side))
                .collect(),
            ..self.clone()
        }
    }

    /// levels of each piece over the start
    pub fn levels(&self, s: &Spot) -> [usize; PIECES] {
        self.f.boxes[s.done]
    }

    /// what was used of each curved row, then gold of the others
    pub fn used<'b>(&self, s: &'b Spot) -> &'b [f64] {
        &s.used[..=self.f.rows.len()]
    }

    /// gold that can still be spent on anything that isn't trading
    pub fn gold(&self, s: &Spot) -> f64 {
        (self.bound - s.used[self.f.gold]).max(0.0) + self.purse - self.spent(s)
    }

    pub fn pct(&self, s: &Spot) -> f64 {
        self.gain[s.done]
    }

    fn pack(&self, (used, flat): (Vec<f64>, f64)) -> Use {
        let mut out = [0.0; ROWS];
        out[..used.len()].copy_from_slice(&used);
        out[used.len()] = flat;
        out
    }

    fn ladder(&self, piece: usize, level: usize) -> &Ladder {
        &self.f.ladders[piece][level]
    }

    /// an upgrade on a juice list (bit k of entry t: juice k on tap t + 1; none past its end)
    pub fn task(&self, piece: usize, level: usize, juice: &[u8], cap: usize) -> Task {
        let l = self.ladder(piece, level);
        let (o, nodes) = l.list(juice);
        let mut sum = 0.0;
        let mut cum: Vec<f64> = (o.p.iter())
            .map(|p| {
                sum += p;
                sum
            })
            .collect();
        *cum.last_mut().unwrap() = 1.0;
        Task {
            piece,
            level,
            cap,
            how: Arc::new(How {
                cum,
                used: nodes.iter().map(|&i| self.pack(l.used(i))).collect(),
                kept: nodes.iter().map(|&i| self.kept[piece][level][i]).collect(),
                juice: o.juice,
            }),
        }
    }

    /// taps of a step the gold left can pay for, up to its cap
    pub fn reach(&self, used: &Use, t: &Task) -> usize {
        let n = t.cap.min(t.how.used.len());
        let fits = |i: usize| self.cash(&plus(used, &t.how.used[i])) <= self.purse + 1e-6;
        if n == 0 || fits(n - 1) {
            return n;
        }
        let (mut lo, mut hi) = (0, n - 1);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if fits(mid) {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// the state after a step that gets `taps` taps and succeeds at the `i + 1`th, if it is one of them
    fn apply(&self, s: &Spot, t: &Task, taps: usize, i: usize) -> Spot {
        let mut s = *s;
        if i < taps {
            s.done += self.f.strides[t.piece];
            s.used = plus(&s.used, &t.how.used[i]);
        } else {
            s.dropped |= 1 << t.piece;
            if taps > 0 {
                s.used = plus(&s.used, &t.how.used[taps - 1]);
                s.kept += t.how.kept[taps - 1];
            }
        }
        s
    }

    fn open(&self, s: &Spot, t: &Task) -> bool {
        self.f.boxes[s.done][t.piece] == t.level && s.dropped >> t.piece & 1 == 0
    }

    /// mean worth of following a plan from a state
    pub fn value(&self, plan: &Plan, s: &Spot, luck: &Luck) -> f64 {
        let mut out = 0.0;
        for play in 0..luck.n {
            let mut s = *s;
            for t in plan {
                if !self.open(&s, t) {
                    continue;
                }
                let taps = self.reach(&s.used, t);
                if taps == 0 {
                    s.dropped |= 1 << t.piece;
                    continue;
                }
                let p = t.how.cum[taps - 1];
                let up = self.gain[s.done + self.f.strides[t.piece]] - self.gain[s.done];
                out += p * up + (1.0 - p) * t.how.kept[taps - 1];
                let u = luck.u[t.piece][t.level][play];
                s = self.apply(&s, t, taps, t.how.cum.partition_point(|&c| c <= u));
            }
            out += self.over(&s);
        }
        self.gain[s.done] + s.kept + out / luck.n as f64
    }

    pub fn luck(&self, n: usize, seed: u64) -> Luck {
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut one = || {
            let mut q: Vec<f64> = (0..n)
                .map(|i| (i as f64 + rng.random::<f64>()) / n as f64)
                .collect();
            q.shuffle(&mut rng);
            q
        };
        Luck {
            n,
            u: (self.f.ladders.iter())
                .map(|ls| ls.iter().map(|_| one()).collect())
                .collect(),
        }
    }

    /// every juice list a plan may use for an upgrade: none, all, and those solved for least gold
    fn menu(&self) -> Vec<Vec<Vec<Task>>> {
        let sets = |p: usize, k: usize| self.f.sets.iter().map(move |s| s[p][k].juice.clone());
        (0..PIECES)
            .map(|p| {
                (0..self.f.ladders[p].len())
                    .map(|k| {
                        let mut out: Vec<Task> = vec![];
                        let all = (0..4u8).map(|m| vec![m; 400]);
                        for juice in sets(p, k).chain(all) {
                            let t = self.task(p, k, &juice, FINISH);
                            if out.iter().all(|x| x.how.juice != t.how.juice) {
                                out.push(t);
                            }
                        }
                        out
                    })
                    .collect()
            })
            .collect()
    }

    /// Plans to start from: every upgrade, ordered by CP per gold, by each piece first, or as the
    /// best fixed plan at ten prices has it first, with each way of using juice.
    fn seeds(&self, menu: &[Vec<Vec<Task>>]) -> Vec<Plan> {
        let f = self.f;
        let ups: Vec<(usize, usize)> = (0..PIECES)
            .flat_map(|p| (0..f.ladders[p].len()).map(move |k| (p, k)))
            .collect();
        let market = |p: usize, k: usize| -> f64 {
            let t = &menu[p][k][0];
            let mut before = 0.0;
            (t.how.cum.iter().zip(&t.how.used))
                .map(|(&c, u)| {
                    let q = c - before;
                    before = c;
                    let rows = f.rows.iter().zip(u).map(|(r, u)| r.price * u);
                    q * (u[f.rows.len()] + rows.sum::<f64>())
                })
                .sum()
        };
        let rate = |&(p, k): &(usize, usize)| {
            (f.gain[(k + 1) * f.strides[p]] - f.gain[k * f.strides[p]]) / market(p, k)
        };
        let mut by_rate = ups.clone();
        by_rate.sort_by(|a, b| rate(b).total_cmp(&rate(a)));
        let mut orders = vec![by_rate.clone()];
        let mut first = |early: &dyn Fn(&(usize, usize)) -> bool| {
            let (mut a, b): (Vec<_>, Vec<_>) = by_rate.iter().partition(|u| early(u));
            a.extend(b);
            if !orders.contains(&a) {
                orders.push(a);
            }
        };
        for p in 0..PIECES {
            first(&|u| u.0 == p);
            first(&|u| u.0 != p);
        }
        for i in 0..10 {
            let g = f.with_g(5e4 * 100f64.powf(i as f64 / 9.0));
            let at = self.at(&self.begin());
            let goal = g.plans[g.best(&at, &mut vec![]).plan].0;
            first(&|u| u.1 < f.boxes[goal][u.0]);
        }
        let widest = menu.iter().flatten().map(|m| m.len()).max().unwrap();
        (orders.into_iter())
            .flat_map(|o| {
                (0..widest).map(move |j| {
                    let plan: Plan = (o.iter())
                        .map(|&(p, k)| menu[p][k][j.min(menu[p][k].len() - 1)].clone())
                        .collect();
                    straight(plan)
                })
            })
            .collect()
    }

    /// Hill climbing on a plan: moves a step, or changes its juice or its cap.
    fn climb(
        &self,
        s: &Spot,
        mut plan: Plan,
        menu: &[Vec<Vec<Task>>],
        tries: usize,
        luck: &Luck,
        rng: &mut SmallRng,
    ) -> Plan {
        let mut value = self.value(&plan, s, luck);
        const CAPS: [usize; 13] = [0, 1, 2, 3, 4, 5, 6, 8, 11, 15, 20, 30, FINISH];
        for _ in 0..tries {
            let mut next = plan.clone();
            let i = rng.random_range(0..next.len());
            match rng.random_range(0..3) {
                0 => {
                    let t = next.remove(i);
                    next.insert(rng.random_range(0..=next.len()), t);
                    next = straight(next);
                }
                1 => {
                    let m = &menu[next[i].piece][next[i].level];
                    next[i].how = m[rng.random_range(0..m.len())].how.clone();
                }
                _ => next[i].cap = CAPS[rng.random_range(0..CAPS.len())],
            }
            let v = self.value(&next, s, luck);
            if v > value + 1e-7 {
                (plan, value) = (next, v);
            }
        }
        plan
    }

    /// Plans to switch between: tuned for the whole purse (first) and for shares of it, then the
    /// seeds they came from.
    pub fn library(&self, tries: usize, seed: u64) -> Vec<Plan> {
        let menu = self.menu();
        let seeds = self.seeds(&menu);
        let luck = self.luck(256, mix_hash(seed, 1));
        let mut rng = SmallRng::seed_from_u64(seed);
        let mut out = vec![];
        for share in [1.0, 0.7, 0.5, 0.35, 0.2, 0.1] {
            let mut s = self.begin();
            s.used[self.f.rows.len()] = (1.0 - share) * self.purse;
            let mut best: Vec<(f64, &Plan)> = (seeds.iter())
                .map(|p| (self.value(p, &s, &luck), p))
                .collect();
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut tuned: Vec<(f64, Plan)> = (best.iter().take(3))
                .map(|b| self.climb(&s, b.1.clone(), &menu, tries, &luck, &mut rng))
                .map(|p| (self.value(&p, &s, &luck), p))
                .collect();
            tuned.sort_by(|a, b| b.0.total_cmp(&a.0));
            out.extend(tuned.into_iter().map(|t| t.1));
        }
        out.extend(seeds);
        out
    }

    /// The next step: of every open piece's upgrade, the one that leaves the best plan from here
    /// highest. None: stop.
    pub fn next(&self, library: &[Plan], s: &Spot, keep: usize, luck: &Luck) -> Option<Task> {
        let stop = self.end(s) + 1e-9;
        let all = self.offers(library, s, keep, luck).into_iter();
        // the first of equals
        all.filter(|o| o.1 > stop)
            .reduce(|a, b| if b.1 > a.1 { b } else { a })
            .map(|o| o.0)
    }

    /// Every open piece's next upgrade that can be paid for, with the best juice and cap, and its
    /// worth, the best of the `keep` plans best from here being followed after it.
    pub fn offers(&self, library: &[Plan], s: &Spot, keep: usize, luck: &Luck) -> Vec<(Task, f64)> {
        let v = self.after(library, s, keep, luck);
        let mut out = vec![];
        for p in 0..PIECES {
            let k = self.f.boxes[s.done][p];
            if s.dropped >> p & 1 == 1 || k >= self.f.ladders[p].len() {
                continue;
            }
            let l = self.ladder(p, k);
            let (win, bail) = self.ends(l, s, (p, k), &v, EXACT);
            let (pick, stop, q) = l.choose(&win, Some(&bail));
            let juice = l.walk(|i| pick[i]).0.juice;
            let task = self.task(p, k, &juice, l.cap(&juice, &stop));
            if self.reach(&s.used, &task) > 0 {
                out.push((task, q));
            }
        }
        out
    }

    /// what a state after `s` is worth by the best of the `keep` plans best at `s`
    fn after<'b>(
        &'b self,
        library: &'b [Plan],
        s: &Spot,
        keep: usize,
        luck: &'b Luck,
    ) -> impl Fn(&Spot) -> f64 + 'b {
        let mut top: Vec<(f64, &Plan)> = (library.iter())
            .map(|p| (self.value(p, s, luck), p))
            .collect();
        top.sort_by(|a, b| b.0.total_cmp(&a.0));
        // plans that do the same from here
        top.dedup_by(|a, b| a.0 == b.0);
        top.truncate(keep);
        move |t: &Spot| {
            (top.iter())
                .map(|p| self.value(p.1, t, luck))
                .fold(f64::NEG_INFINITY, f64::max)
        }
    }

    /// what one given upgrade is worth, valued as `offers` does
    pub fn offer(&self, library: &[Plan], s: &Spot, keep: usize, luck: &Luck, t: &Task) -> f64 {
        self.mean(s, t, &self.after(library, s, keep, luck))
    }

    /// mean of `v` over how a step can end
    fn mean(&self, s: &Spot, t: &Task, v: &dyn Fn(&Spot) -> f64) -> f64 {
        let taps = self.reach(&s.used, t);
        let (mut mean, mut before) = (0.0, 0.0);
        for i in 0..taps {
            let p = t.how.cum[i] - before;
            before = t.how.cum[i];
            mean += p * v(&self.apply(s, t, taps, i));
        }
        if before < 1.0 {
            mean += (1.0 - before) * v(&self.apply(s, t, taps, usize::MAX));
        }
        mean
    }

    /// what every node of an upgrade is worth done and dropped; `v` is asked at no more than
    /// `exact` nodes, or on a grid of taps and shares of them juiced
    fn ends(
        &self,
        l: &Ladder,
        s: &Spot,
        (p, k): (usize, usize),
        v: &dyn Fn(&Spot) -> f64,
        exact: usize,
    ) -> (Vec<f64>, Vec<f64>) {
        let n = l.nodes.len();
        let [unlock, cost] = [&l.unlock, &l.cost].map(|x| self.pack(x.clone()));
        let juice = [0, 1].map(|j| self.pack(l.juice[j].clone()));
        let at = |taps: f64, j: [f64; 2], win: bool| {
            let use_of = |i: usize| {
                s.used[i] + unlock[i] + taps * cost[i] + j[0] * juice[0][i] + j[1] * juice[1][i]
            };
            Spot {
                done: s.done + if win { self.f.strides[p] } else { 0 },
                dropped: s.dropped | if win { 0 } else { 1 << p },
                used: std::array::from_fn(use_of),
                kept: s.kept,
            }
        };
        let of = |i: usize| {
            let x = &l.nodes[i];
            (x.taps as f64, x.juiced.map(|j| j as f64))
        };
        let fits: Vec<usize> = (1..n)
            .filter(|&i| self.spent(&at(of(i).0, of(i).1, true)) <= self.purse + 1e-6)
            .collect();
        let (mut win, mut bail) = (vec![NEVER; n], vec![NEVER; n]);
        let kept = &self.kept[p][k];
        if fits.len() <= exact {
            for &i in &fits {
                let (t, j) = of(i);
                win[i] = v(&at(t, j, true));
                bail[i] = v(&at(t, j, false)) + kept[i];
            }
            return (win, bail);
        }
        let most = fits.iter().map(|&i| l.nodes[i].taps).max().unwrap();
        let mut taps: Vec<usize> = vec![1];
        while *taps.last().unwrap() < most {
            let t = *taps.last().unwrap();
            taps.push((t + 1).max(t * 5 / 4).min(most));
        }
        let shares = l.rates.map(|r| {
            if r > 0 {
                vec![0.0, 0.5, 1.0]
            } else {
                vec![0.0]
            }
        });
        let (a, b) = (shares[0].len(), shares[1].len());
        let mut grid = vec![[0.0; 2]; taps.len() * a * b];
        for (i, g) in grid.iter_mut().enumerate() {
            let t = taps[i / (a * b)] as f64;
            let j = [shares[0][i / b % a] * t, shares[1][i % b] * t];
            *g = [v(&at(t, j, true)), v(&at(t, j, false))];
        }
        for &i in &fits {
            let (t, j) = of(i);
            let hi = taps.partition_point(|&x| x < l.nodes[i].taps);
            let lo = hi.saturating_sub(1);
            let w = if hi == lo {
                0.0
            } else {
                (t - taps[lo] as f64) / (taps[hi] - taps[lo]) as f64
            };
            let cell = |share: f64, n: usize| {
                let x = share * (n - 1) as f64;
                let c = (x as usize).min(n.saturating_sub(2));
                (c, x - c as f64)
            };
            let ((x, wx), (y, wy)) = (cell(j[0] / t, a), cell(j[1] / t, b));
            let mut out = [0.0; 2];
            for (ti, wt) in [(lo, 1.0 - w), (hi, w)] {
                for (xi, wx) in [(x, 1.0 - wx), (x + 1, wx)] {
                    for (yi, wy) in [(y, 1.0 - wy), (y + 1, wy)] {
                        let w = wt * wx * wy;
                        if w > 0.0 {
                            let g = grid[(ti * a + xi) * b + yi];
                            out = [out[0] + w * g[0], out[1] + w * g[1]];
                        }
                    }
                }
            }
            win[i] = out[0];
            bail[i] = out[1] + kept[i];
        }
        (win, bail)
    }

    /// the state as the G framework has it
    fn at(&self, s: &Spot) -> At {
        let n = self.f.rows.len();
        At {
            done: s.done,
            dropped: s.dropped,
            used: s.used[..n].to_vec(),
            flat: s.used[n],
        }
    }

    /// the next step of a policy at a fixed G (`g` from `Fixed::with_g`), which knows no budget
    pub fn priced(&self, g: &Fixed, s: &Spot) -> Option<Task> {
        let step = Player::Juiced(true).next(g, &self.at(s), &mut vec![])?;
        let level = self.f.boxes[s.done][step.piece];
        Some(self.task(step.piece, level, &step.how.juice, step.cap))
    }

    /// the optimum: any piece at any tap, pieces resumable, no worth for artisan
    pub fn optimum(&self, most: usize) -> Option<f64> {
        self.f.optimum_by(true, most, |pct, gold| {
            if gold > self.purse + 1e-6 {
                NEVER
            } else {
                pct + self.left * (self.purse - gold)
            }
        })
    }

    /// The optimum where nothing is owned and a dropped piece stays dropped, with gems that don't
    /// affect each other (end table, rarity, start effects; an extra reroll at 11 x 900 gold) cut
    /// between any two upgrades; by gold, in `grid` steps up to the purse. Honing's gold is rounded up to purse / `grid` (a little under it)
    /// or down (a little over); with gems, purse / `grid` must divide 900.
    pub fn drop_optimum(
        &self,
        grid: usize,
        gems: &[(Vec<f64>, usize, [usize; 2])],
        up: bool,
    ) -> Vec<f64> {
        use rayon::prelude::*;
        assert!(self.bare());
        let unit = self.purse / grid as f64;
        let n = self.f.gain.len();
        let reroll = (9900.0 / unit).round() as usize;
        // [gems cut][done][dropped][gold left, in units]
        let mut all: Vec<Vec<Vec<Vec<f64>>>> = vec![];
        for cut in (0..1usize << gems.len()).rev() {
            let mut v: Vec<Vec<Vec<f64>>> = vec![vec![vec![]; 1 << PIECES]; n];
            for done in (0..n).rev() {
                for dropped in (0..1u32 << PIECES).rev() {
                    let shut = |p: usize| self.f.boxes[done][p] >= self.f.ladders[p].len();
                    if (0..PIECES).any(|p| dropped >> p & 1 == 1 && shut(p)) {
                        continue;
                    }
                    let mut row: Vec<f64> = (0..=grid)
                        .into_par_iter()
                        .map(|y| {
                            let mut s = self.begin();
                            s.done = done;
                            s.dropped = dropped;
                            s.used[0] = self.purse - y as f64 * unit;
                            let look = |t: &Spot| {
                                let y = (self.purse - t.used[0]) / unit;
                                let y = if up {
                                    (y + 1e-6).floor()
                                } else {
                                    (y - 1e-6).ceil()
                                };
                                let mut d = t.dropped;
                                for p in 0..PIECES {
                                    if self.f.boxes[t.done][p] >= self.f.ladders[p].len() {
                                        d &= !(1 << p);
                                    }
                                }
                                v[t.done][d as usize][y.max(0.0) as usize]
                            };
                            let open = (0..PIECES).filter(|&p| dropped >> p & 1 == 0 && !shut(p));
                            open.map(|p| {
                                let k = self.f.boxes[done][p];
                                let l = self.ladder(p, k);
                                let (win, bail) = self.ends(l, &s, (p, k), &look, usize::MAX);
                                l.choose(&win, Some(&bail)).2
                            })
                            .fold(self.end(&s), f64::max)
                        })
                        .collect();
                    for (i, (term, rarity, sl)) in gems.iter().enumerate() {
                        if cut >> i & 1 == 0 {
                            // masks are done from all cut down
                            let after = &all[(1 << gems.len()) - 1 - (cut | 1 << i)];
                            let after = &after[done][dropped as usize];
                            let with = crate::astrogems::cut::budgeted(
                                term, *rarity, *sl, reroll, unit, after,
                            );
                            row = row.iter().zip(with).map(|(a, b)| a.max(b)).collect();
                        }
                    }
                    v[done][dropped as usize] = row;
                }
            }
            all.push(v);
        }
        all.pop().unwrap().swap_remove(0).swap_remove(0)
    }

    /// a plan as the scorer's steps
    pub fn steps(&self, plan: &Plan) -> crate::policy::Ordered {
        let steps = plan.iter().map(|t| {
            let level = self.f.start[t.piece] + t.level;
            let u = self.f.with_juice(t.piece, level, &t.how.juice);
            crate::Action::Hone(Box::new(u), t.cap)
        });
        crate::policy::Ordered {
            steps: steps.collect(),
        }
    }

    /// a plan's exact %CP by the scorer, every outcome enumerated
    pub fn check(&self, world: &World, plan: &Plan) -> f64 {
        let start: State = world.start();
        crate::exact(world, &self.steps(plan), &start).0
    }
}

/// a plan with every piece's levels in order
fn straight(mut plan: Plan) -> Plan {
    for p in 0..PIECES {
        let at: Vec<usize> = (0..plan.len()).filter(|&i| plan[i].piece == p).collect();
        let mut own: Plan = at.iter().map(|&i| plan[i].clone()).collect();
        own.sort_by_key(|t| t.level);
        for (i, t) in at.into_iter().zip(own) {
            plan[i] = t;
        }
    }
    plan
}

pub struct Play {
    /// with the luck the control plan's value predicts taken out
    pub score: f64,
    pub realized: f64,
    pub pct: f64,
    pub spent: f64,
    pub steps: usize,
    pub end: Spot,
}

/// decisions already made, by state
#[derive(Default)]
pub struct Made(Mutex<AHashMap<u64, Option<Task>>>);

impl Budget<'_> {
    /// One step, its luck keyed by the upgrade: the state after, the taps made if it succeeded, and
    /// the luck `control`'s value predicts, to add.
    pub fn hone(
        &self,
        s: &Spot,
        t: &Task,
        (control, luck): (&Plan, &Luck),
        seed: u64,
    ) -> (Spot, Option<usize>, f64) {
        assert!(self.open(s, t));
        let id = (t.piece * 64 + t.level) as u64;
        let u: f64 = SmallRng::seed_from_u64(mix_hash(seed, id)).random();
        let taps = self.reach(&s.used, t);
        let i = t.how.cum.partition_point(|&c| c <= u);
        let next = self.apply(s, t, taps, i);
        let v = |s: &Spot| self.value(control, s, luck);
        let swap = self.mean(s, t, &v) - v(&next);
        (next, (i < taps).then_some(i + 1), swap)
    }

    /// One play of a policy; luck as `fixed::play` keys it. `control` is any plan.
    pub fn play(
        &self,
        from: &Spot,
        policy: &dyn Fn(&Spot) -> Option<Task>,
        made: &Made,
        (control, luck): (&Plan, &Luck),
        seed: u64,
        index: u64,
    ) -> Play {
        let mut s = *from;
        let (mut out, mut steps) = (0.0, 0);
        loop {
            let mut key = mix_hash(s.done as u64, s.dropped as u64);
            for x in s.used {
                key = mix_hash(key, x.to_bits());
            }
            let known = made.0.lock().unwrap().get(&key).cloned();
            let task = known.unwrap_or_else(|| {
                let t = policy(&s);
                made.0.lock().unwrap().insert(key, t.clone());
                t
            });
            let Some(t) = task else {
                break;
            };
            let (next, _, swap) = self.hone(&s, &t, (control, luck), mix_hash(seed, index));
            out += swap;
            s = next;
            steps += 1;
        }
        let realized = self.end(&s);
        Play {
            score: realized + out,
            realized,
            pct: self.pct(&s),
            spent: self.spent(&s),
            steps,
            end: s,
        }
    }
}
