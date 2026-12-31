//! Honing in two groups that share nothing but fusion: weapon and vambrace, and the armour. Each is solved with its own
//! stones and juice in the state, told what is to pay after it by the amplification it gives (`Group::solve`). Two such
//! groups bound all honing together (research/theory/problem.tex, Proposition 14; `bound.rs`), and played one after
//! the other they are a policy (`gate.rs`).
//!
//! Fusion counts at one price. None or all of the juice goes on a tap, and an upgrade may be given up, but its Artisan's
//! is lost then. For a bound both are chosen after every tap and what is left out is bounded by prices; to be played by,
//! only where the game's streak of taps ends, and what is left out is closed. Stock is followed on a grid, and long
//! upgrades by several taps at once.
use crate::gate::{Levels, kind};
use crate::honing::{FULL, Upgrade};
use crate::parts;
use crate::system::{
    ARMOUR_STONE, Amounts, EMBER, FUSION, Lots, Market, NEEDLE, Stock, WEAPON_STONE, runs_out,
    spent, worth,
};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

/// gold for what can't be done
const NEVER: f32 = 1e12;
/// How finely a group is followed: most steps of owned stones, of juice, and of the taps of an upgrade, and most states
/// that are solved.
pub type Steps = [usize; 4];

/// of `PIECES`
const PIECES: [std::ops::Range<usize>; 2] = [0..2, 2..8];
/// stones and juice of each
pub const USES: [[usize; 2]; 2] = [[WEAPON_STONE, EMBER], [ARMOUR_STONE, NEEDLE]];

/// whether any stones or juice are owned
pub fn owned(stock: &Stock) -> bool {
    USES.concat().iter().any(|m| stock.0[*m] > 0.0)
}

/// some taps' use of the stock, on the grid
struct Shift {
    gold: f32,
    /// by stones left: from which row, how far to the next, and gold for those bought
    rows: Vec<(usize, f32, f32)>,
    /// the same by juice left, while that is little; then always this many cells down
    few: Vec<(usize, f32)>,
    /// by juice left, gold for that used, if any is
    paid: Vec<f32>,
    juice: f32,
}

/// taps with one setting until they succeed or a step is over
struct Taps {
    chance: f32,
    /// how many: on average until they succeed, and in all
    mean: f64,
    all: f64,
    hit: Shift,
    miss: Shift,
    /// by cell, whether something owned runs out or gets dearer on them: the game's streak ends there
    out: Vec<bool>,
}

/// One upgrade: with none and with all of the juice, then the sure tap; Artisan's in steps.
struct Level {
    up: Upgrade,
    ways: [Taps; 2],
    sure: Shift,
    full: usize,
    /// Artisan's a step
    step: f64,
}

struct State {
    levels: Vec<u8>,
    amplification: usize,
    /// by piece, where its next level leads
    next: Vec<Option<usize>>,
    /// If it isn't followed on: by amplification, least gold at the prices for any levels from these on.
    over: Option<Vec<f64>>,
}

/// What is owned of stones and juice, in steps from none to all. Those of juice count down from all of it, by `unit`, so
/// that taps lead from step to step.
struct Grid {
    own: [f64; 2],
    cells: [usize; 2],
    unit: f64,
    price: [f64; 2],
    /// and those of fusion
    lots: [Lots; 3],
}

fn common(a: usize, b: usize) -> usize {
    if b == 0 { a } else { common(b, a % b) }
}

pub struct Group {
    grid: Grid,
    /// by piece and level
    levels: Vec<Vec<Level>>,
    /// from nothing done on, every state after those that lead to it
    states: Vec<State>,
    /// by cell, what the stock left is worth at the prices
    worth: Vec<f32>,
    /// all that matters
    most: usize,
    /// Played by streaks, and what isn't solved may not be entered: then what it comes to can be had. Else juice is chosen
    /// at every step and what isn't solved is bounded by the prices, and all is a bound.
    closed: bool,
    /// of `PIECES`, the armour from the lowest level on
    pieces: Vec<usize>,
    from: Levels,
    uses: [usize; 2],
    fusion: f64,
    longest: usize,
}

impl Grid {
    fn width(&self) -> usize {
        self.cells[1] + 1
    }

    fn len(&self) -> usize {
        (self.cells[0] + 1) * self.width()
    }

    /// juice left at a step
    fn juice(&self, j: usize) -> f64 {
        match j {
            0 => 0.0,
            _ => self.own[1] - (self.cells[1] - j) as f64 * self.unit,
        }
    }

    /// `taps` with so much gold, stones and juice each
    fn shift(&self, taps: f64, gold: f64, stones: f64, juice: f64) -> Shift {
        let rows = |i: usize| {
            let had = match self.cells[0] {
                0 => 0.0,
                n => self.own[0] * i as f64 / n as f64,
            };
            let left = (had - taps * stones).max(0.0);
            let x = if left > 0.0 {
                left / self.own[0] * self.cells[0] as f64
            } else {
                0.0
            };
            let k = (x as usize).min(self.cells[0].saturating_sub(1));
            let bought = spent(self.price[0], &self.lots[0], had, taps * stones);
            (k, (x - k as f64) as f32, bought as f32)
        };
        let used = taps * juice;
        let few = |j: &usize| {
            let left = self.juice(*j) - used;
            // past the first step they are alike
            (self.cells[1] == 0 || left < self.juice(1)).then(|| {
                let part = if left > 0.0 {
                    left / self.juice(1)
                } else {
                    0.0
                };
                (0, part as f32)
            })
        };
        let paid = |j| spent(self.price[1], &self.lots[1], self.juice(j), used) as f32;
        let all = 0..if used > 0.0 { self.width() } else { 0 };
        Shift {
            gold: (taps * gold) as f32,
            rows: (0..=self.cells[0]).map(rows).collect(),
            paid: all.clone().map(paid).collect(),
            few: all.collect::<Vec<_>>().iter().map_while(few).collect(),
            juice: if self.cells[1] == 0 {
                0.0
            } else {
                (used / self.unit) as f32
            },
        }
    }

    /// between the cells, with this much left
    fn at(&self, values: &[f32], left: [f64; 2]) -> f64 {
        let place = |x: f64, cells: usize| {
            let k = (x as usize).min(cells.saturating_sub(1));
            (k, x - k as f64)
        };
        let (i, f) = match self.cells[0] {
            0 => (0, 0.0),
            n => place(left[0] / self.own[0] * n as f64, n),
        };
        let (j, e) = match self.cells[1] {
            0 => (0, 0.0),
            _ if left[1] < self.juice(1) => (0, left[1] / self.juice(1)),
            n => place((n as f64 - (self.own[1] - left[1]) / self.unit).max(1.0), n),
        };
        let of = |i: usize, j: usize| values[i * self.width() + j] as f64;
        let row = |i: usize| {
            of(i, j)
                + if e > 0.0 {
                    e * (of(i, j + 1) - of(i, j))
                } else {
                    0.0
                }
        };
        row(i)
            + if f > 0.0 {
                f * (row(i + 1) - row(i))
            } else {
                0.0
            }
    }

    /// adds `weight` times what is to pay from every cell on, `then` being that after the shift
    fn add(&self, s: &Shift, then: &[f32], weight: f32, line: &mut [f32], out: &mut [f32]) {
        let w = self.width();
        let (whole, part) = (s.juice as usize, s.juice.fract());
        for ((k, f, bought), out) in s.rows.iter().zip(out.chunks_exact_mut(w)) {
            let gold = s.gold + bought;
            let from = &then[k * w..][..w];
            let to = if *f > 0.0 {
                &then[(k + 1) * w..][..w]
            } else {
                from
            };
            (line.iter_mut().zip(from.iter().zip(to))).for_each(|(l, (a, b))| *l = a + (b - a) * f);
            if s.few.is_empty() {
                (out.iter_mut().zip(&*line)).for_each(|(o, l)| *o += weight * (gold + l));
                continue;
            }
            let short = s.few.len();
            for (((k, f), bought), o) in s.few.iter().zip(&s.paid).zip(&mut out[..short]) {
                let next = if *f > 0.0 { line[k + 1] } else { line[*k] };
                *o += weight * (gold + bought + line[*k] + (next - line[*k]) * f);
            }
            if short < w {
                let high = &line[short - whole..][..w - short];
                let low = if part > 0.0 {
                    &line[short - whole - 1..][..w - short]
                } else {
                    high
                };
                (out[short..].iter_mut().zip(&s.paid[short..]))
                    .zip(high.iter().zip(low))
                    .for_each(|((o, bought), (h, l))| {
                        *o += weight * (gold + bought + h + (l - h) * part)
                    });
            }
        }
    }

    /// the other way round: where a play goes that is in each cell with such a chance
    fn go(&self, s: &Shift, chance: &[f32], weight: f32, line: &mut [f32], to: &mut [f32]) {
        let w = self.width();
        let (whole, part) = (s.juice as usize, s.juice.fract());
        for ((k, f, _), chance) in s.rows.iter().zip(chance.chunks_exact(w)) {
            if chance.iter().all(|c| *c == 0.0) {
                continue;
            }
            line.fill(0.0);
            let short = s.few.len();
            for ((k, f), c) in s.few.iter().zip(chance) {
                line[*k] += c * (1.0 - f);
                if *f > 0.0 {
                    line[k + 1] += c * f;
                }
            }
            for (j, c) in chance.iter().enumerate().skip(short) {
                line[j - whole] += c * (1.0 - part);
                if part > 0.0 {
                    line[j - whole - 1] += c * part;
                }
            }
            (to[k * w..][..w].iter_mut().zip(&*line))
                .for_each(|(t, l)| *t += weight * (1.0 - f) * l);
            if *f > 0.0 {
                (to[(k + 1) * w..][..w].iter_mut().zip(&*line))
                    .for_each(|(t, l)| *t += weight * f * l);
            }
        }
    }
}

impl Level {
    /// `streaks`: a setting is kept until it succeeds or something runs out, else it is chosen at every step
    fn new(up: &Upgrade, fusion: f64, grid: &Grid, most: usize, streaks: bool) -> Level {
        let taps = FULL.div_ceil(up.rate_bp);
        let each = taps.div_ceil(most);
        let gold = up.gold + fusion * up.fusion;
        let ways = [0, 1].map(|juiced| {
            let (rate, juice) = (
                (up.rate_bp * (1 + juiced)) as f64 / 1e4,
                (up.juice * juiced) as f64,
            );
            let (mut left, mut mean) = (1.0, 0.0);
            for tap in 1..=each {
                mean += tap as f64 * left * rate;
                left *= 1.0 - rate;
            }
            let out = |x: usize| {
                let (i, j) = (x / grid.width(), x % grid.width());
                let stones = grid.own[0] * i as f64 / grid.cells[0].max(1) as f64;
                let all = [(stones, up.stone), (grid.juice(j), juice)];
                let runs = |((had, tap), lots): (&(f64, f64), &Lots)| {
                    runs_out(lots, *had, *tap, each as f64 * tap)
                };
                !streaks || all.iter().zip(&grid.lots).any(runs)
            };
            Taps {
                out: (0..grid.len()).map(out).collect(),
                chance: (1.0 - left) as f32,
                mean: mean / (1.0 - left),
                all: each as f64,
                hit: grid.shift(mean / (1.0 - left), gold, up.stone, juice),
                miss: grid.shift(each as f64, gold, up.stone, juice),
            }
        });
        Level {
            up: up.clone(),
            ways,
            sure: grid.shift(1.0, gold, up.stone, 0.0),
            full: taps.div_ceil(each),
            step: (each * up.rate_bp) as f64,
        }
    }
}

/// none or all of the juice on the next taps, or giving the upgrade up
const NONE: u8 = 0;
const ALL: u8 = 1;
const LEAVE: u8 = 2;

/// the least sum of both, and where
fn least(over: &[f64], after: &[f64]) -> (f64, usize) {
    let sums = over.iter().zip(after).enumerate();
    let sums = sums.map(|(x, (a, b))| (a + b, x));
    sums.fold((f64::INFINITY, 0), |a, b| if b.0 < a.0 { b } else { a })
}

/// what is needed to work an upgrade out, kept from one to the next
struct Room {
    /// by Artisan's, where the next taps are chosen
    values: Vec<Vec<f32>>,
    /// the best there: `NONE`, `ALL` or `LEAVE`
    choice: Vec<Vec<u8>>,
    /// and where they go on without and with juice
    on: [Vec<Vec<f32>>; 2],
    sum: Vec<f32>,
    line: Vec<f32>,
}

impl Room {
    fn new(grid: &Grid, most: usize) -> Room {
        let values = vec![vec![0.0; grid.len()]; most + 1];
        Room {
            on: [values.clone(), values.clone()],
            values,
            choice: vec![vec![NONE; grid.len()]; most + 1],
            sum: vec![0.0; grid.len()],
            line: vec![0.0; grid.width()],
        }
    }

    /// what is to pay from every Artisan's on, `done` being that once it succeeded and `left` once it is given up
    fn work(&mut self, grid: &Grid, level: &Level, done: &[f32], left: &[f32]) {
        for a in (0..=level.full).rev() {
            for (k, taps) in level.ways.iter().enumerate() {
                let (now, later) = self.on[k][a..].split_first_mut().unwrap();
                now.fill(0.0);
                if a == level.full {
                    grid.add(&level.sure, done, 1.0, &mut self.line, now);
                    continue;
                }
                let to = (k + 1).min(level.full - a);
                self.sum.fill(0.0);
                grid.add(
                    &taps.miss,
                    &self.values[a + to],
                    1.0 - taps.chance,
                    &mut self.line,
                    &mut self.sum,
                );
                if taps.out.contains(&false) {
                    grid.add(
                        &taps.miss,
                        &later[to - 1],
                        1.0 - taps.chance,
                        &mut self.line,
                        now,
                    );
                }
                for ((n, s), out) in now.iter_mut().zip(&self.sum).zip(&taps.out) {
                    *n = if *out { *s } else { *n };
                }
                grid.add(&taps.hit, done, taps.chance, &mut self.line, now);
            }
            let (now, choice) = (&mut self.values[a], &mut self.choice[a]);
            let both = self.on[0][a].iter().zip(&self.on[1][a]);
            for ((n, c), (none, all)) in now.iter_mut().zip(&mut *choice).zip(both) {
                (*n, *c) = if all < none {
                    (*all, ALL)
                } else {
                    (*none, NONE)
                };
            }
            if a > 0 {
                leave(now, left, choice);
            }
        }
    }
}

fn leave(now: &mut [f32], left: &[f32], choice: &mut [u8]) {
    for ((n, l), c) in now.iter_mut().zip(left).zip(choice) {
        *c = if l < n { LEAVE } else { *c };
        *n = n.min(*l);
    }
}

/// levels, prices, market and stock that a group is made for
pub struct Given<'a> {
    pub levels: Levels,
    pub market: &'a Market,
    pub stock: &'a Stock,
    /// what materials count at where a state isn't solved, and fusion everywhere
    pub prices: &'a Amounts,
}

/// pieces of a group that can still be honed
pub fn pieces(which: usize, from: &Levels) -> Vec<usize> {
    PIECES[which].clone().filter(|i| from[*i] < 25).collect()
}

fn upgrade(from: &Levels, piece: usize, more: usize) -> Upgrade {
    Upgrade::new(kind(piece), from[piece] as usize + more)
}

fn added(from: &Levels, piece: usize, more: usize) -> usize {
    let of = |l: usize| parts::honing(kind(piece), l).amplification;
    let level = from[piece] as usize;
    (of(level + more) - of(level)).round() as usize
}

/// by amplification from these pieces, at least so much: least gold
pub fn cheapest(from: &Levels, pieces: &[usize], cost: &[Vec<f64>], most: usize) -> Vec<f64> {
    let mut v = vec![f64::INFINITY; most + 1];
    v[0] = 0.0;
    for (piece, cost) in pieces.iter().zip(cost) {
        let mut next = v.clone();
        let mut gold = 0.0;
        for (l, more) in cost.iter().enumerate() {
            gold += more;
            let a = added(from, *piece, l + 1);
            for x in 0..=most {
                let to = (x + a).min(most);
                next[to] = next[to].min(v[x] + gold);
            }
            if a >= most {
                break;
            }
        }
        v = next;
    }
    (0..most).rev().for_each(|x| v[x] = v[x].min(v[x + 1]));
    v
}

/// gold of every next level of these pieces at some prices, until one alone gives this much
pub fn costs(from: &Levels, pieces: &[usize], prices: &Amounts, most: usize) -> Vec<Vec<f64>> {
    let of = |piece: &usize| {
        let left = 0..25 - from[*piece] as usize;
        left.take_while(|l| added(from, *piece, *l) < most)
            .map(|l| upgrade(from, *piece, l).best(prices).gold(0))
            .collect()
    };
    pieces.iter().map(of).collect()
}

impl Group {
    /// `after`: what is to pay by amplification given, up to all that matters. States are solved from the cheapest at the
    /// prices on, up to `more` above the least and as many as `steps` allows.
    pub fn new(
        which: usize,
        given: &Given,
        after: &[f64],
        more: f64,
        steps: Steps,
        closed: bool,
    ) -> Group {
        let (from, most) = (given.levels, after.len() - 1);
        let mut pieces = pieces(which, &from);
        pieces.sort_by_key(|i| (*i > 1, from[*i]));
        // by piece and levels: gold so far and amplification
        let costs = costs(&from, &pieces, given.prices, most);
        let sums: Vec<Vec<(f64, usize)>> = (pieces.iter().zip(&costs))
            .map(|(i, costs)| {
                let gold = |l: usize| costs[..l].iter().sum::<f64>();
                let of = |l| (gold(l), added(&from, *i, l));
                (0..=costs.len()).map(of).collect()
            })
            .collect();
        let over = |levels: &[u8]| {
            let mut v = vec![f64::INFINITY; most + 1];
            v[0] = 0.0;
            for (l, sums) in levels.iter().zip(&sums) {
                let mut next = vec![f64::INFINITY; most + 1];
                for (gold, a) in &sums[*l as usize..] {
                    for (x, v) in v.iter().enumerate() {
                        let to = (x + a).min(most);
                        next[to] = next[to].min(v + gold);
                    }
                }
                v = next;
            }
            v
        };
        // armour pieces are kept in order: which of them has a level doesn't matter
        let level = |to: &[u8], i: usize| from[pieces[i]] + to[i];
        let tidy = |to: &[u8], i: usize| {
            i + 1 == pieces.len() || pieces[i] < 2 || level(to, i) <= level(to, i + 1)
        };
        // in gold, whole
        let total = |over: &[f64]| least(over, after).0 as i64;
        let first = vec![0u8; pieces.len()];
        let mut heap = BinaryHeap::from([(Reverse(i64::MIN), first.clone())]);
        let (mut found, mut cut) = (
            HashMap::from([(first, over(&vec![0; pieces.len()]))]),
            i64::MAX,
        );
        let mut states: Vec<State> = vec![];
        let mut solved = 0;
        while let Some((Reverse(gold), levels)) = heap.pop() {
            let mut on = std::mem::take(found.get_mut(&levels).unwrap());
            if solved == 0 {
                cut = total(&on) + more as i64;
            }
            let at = |i: usize| sums[i][levels[i] as usize];
            let amplification = (0..pieces.len()).map(|i| at(i).1).sum::<usize>().min(most);
            let done = amplification == most;
            let follow = !done && gold <= cut && solved < steps[3];
            if follow {
                solved += 1;
                for i in 0..pieces.len() {
                    let mut to = levels.clone();
                    to[i] += 1;
                    if to[i] as usize == sums[i].len() || !tidy(&to, i) || found.contains_key(&to) {
                        continue;
                    }
                    let on = over(&to);
                    heap.push((Reverse(total(&on)), to.clone()));
                    found.insert(to, on);
                }
            }
            on.iter_mut()
                .for_each(|x| *x -= (0..pieces.len()).map(|i| at(i).0).sum::<f64>());
            states.push(State {
                levels,
                amplification,
                next: vec![],
                over: (!done && !follow).then_some(on),
            });
        }
        states.sort_by_key(|s| s.levels.iter().map(|l| *l as usize).sum::<usize>());
        let place: HashMap<Vec<u8>, usize> = (states.iter().enumerate())
            .map(|(k, s)| (s.levels.clone(), k))
            .collect();
        for s in states.iter_mut() {
            let of = |i: usize| {
                let mut to = s.levels.clone();
                to[i] += 1;
                (place.get(&to).copied()).filter(|_| s.amplification < most && s.over.is_none())
            };
            s.next = (0..pieces.len()).map(of).collect();
        }
        // the upgrades that are followed
        let all = |i: usize| states.iter().filter(move |s| s.next[i].is_some());
        let tops: Vec<usize> = (0..pieces.len())
            .map(|i| all(i).map(|s| s.levels[i] as usize + 1).max().unwrap_or(0))
            .collect();
        let ups = pieces.iter().zip(&tops);
        let ups: Vec<Vec<Upgrade>> = ups
            .map(|(i, top)| (0..*top).map(|l| upgrade(&from, *i, l)).collect())
            .collect();
        // juice in steps that fit every tap, if that isn't too many
        let [stones, juice] = USES[which];
        let own = [stones, juice].map(|m| given.stock.0[m]);
        let step = ups.iter().flatten().map(|u| u.juice).fold(0, common).max(1) as f64;
        let step = step * (own[1] / step / steps[1] as f64).ceil().max(1.0);
        let grid = Grid {
            own,
            cells: [
                if own[0] > 0.0 { steps[0] } else { 0 },
                (own[1] / step).ceil() as usize,
            ],
            unit: step,
            price: USES[which].map(|m| given.market.materials[m]),
            lots: [stones, juice, FUSION].map(|m| given.market.lots[m].clone()),
        };
        let fusion = given.prices[FUSION];
        let level = |u: &Upgrade| Level::new(u, fusion, &grid, steps[2], closed);
        let prices = USES[which].map(|m| given.prices[m]);
        let w = grid.width();
        let cell = |x: usize| -> f32 {
            let stones = own[0] * (x / w) as f64 / grid.cells[0].max(1) as f64;
            let had = [stones, grid.juice(x % w)];
            let of = |k: usize| worth(prices[k], &grid.lots[k], had[k]);
            (of(0) + of(1)) as f32
        };
        Group {
            levels: ups.iter().map(|u| u.iter().map(level).collect()).collect(),
            worth: (0..grid.len()).map(cell).collect(),
            grid,
            states,
            most,
            closed,
            pieces,
            from,
            uses: USES[which],
            longest: steps[2],
            fusion,
        }
    }

    /// how many states there are, and are solved
    pub fn size(&self) -> (usize, usize) {
        let solved = self.states.iter().filter(|s| s.over.is_none()).count();
        (self.states.len(), solved)
    }

    /// the amplifications it can come to
    pub fn ends(&self) -> Vec<usize> {
        let mut any = vec![false; self.most + 1];
        for s in &self.states {
            any[s.amplification] = true;
            for over in s.over.iter().filter(|_| !self.closed) {
                (any.iter_mut().zip(over)).for_each(|(a, gold)| *a |= gold.is_finite());
            }
        }
        (0..=self.most).filter(|x| any[*x]).collect()
    }

    /// Least mean gold from the start, all stock owned, `after` being what is to pay by the amplification it gives.
    pub fn solve(&self, after: &[f64]) -> f64 {
        *self.values(after)[0].last().unwrap() as f64
    }

    /// The same. Adds to `ends` the chance of each, and gives the mean use of fusion of those that end there, times that
    /// chance, if it is to be played by.
    pub fn follow(&self, after: &[f64], ends: &mut [f64]) -> (f64, Vec<f64>) {
        let values = self.values(after);
        let fusion = self.play(after, &values, ends);
        (*values[0].last().unwrap() as f64, fusion)
    }

    /// what is to pay from every state on, by cell
    fn values(&self, after: &[f64]) -> Vec<Vec<f32>> {
        let n = self.grid.len();
        let mut room = Room::new(&self.grid, self.longest);
        let mut values: Vec<Vec<f32>> = vec![vec![]; self.states.len()];
        for (k, s) in self.states.iter().enumerate().rev() {
            let end = after[s.amplification] as f32;
            if let Some(over) = &s.over {
                // never less than at the prices, with the stock left paid out
                let on = least(over, after).0 as f32;
                let of = |w: &f32| {
                    if self.closed {
                        end.max(NEVER)
                    } else {
                        (on - w).min(end)
                    }
                };
                values[k] = self.worth.iter().map(of).collect();
                continue;
            }
            let left = vec![end; n];
            let mut v = left.clone();
            for (i, to) in s.next.iter().enumerate() {
                let Some(to) = to else { continue };
                let level = &self.levels[i][s.levels[i] as usize];
                room.work(&self.grid, level, &values[*to], &left);
                v.iter_mut()
                    .zip(&room.values[0])
                    .for_each(|(v, x)| *v = v.min(*x));
            }
            values[k] = v;
        }
        values
    }

    /// The chance of every end, followed from the start, and fusion used times it. Both go side by side: by cell the
    /// chance, then if closed the fusion.
    fn play(&self, after: &[f64], values: &[Vec<f32>], ends: &mut [f64]) -> Vec<f64> {
        let n = self.grid.len();
        let all = if self.closed { 2 * n } else { n };
        let mut fusion = vec![0.0; self.most + 1];
        let mut room = Room::new(&self.grid, self.longest);
        let mut chance: Vec<Vec<f32>> = vec![vec![]; self.states.len()];
        chance[0] = vec![0.0; all];
        chance[0][n - 1] = 1.0;
        let mut stop = |a: usize, x: usize, from: &[f32]| {
            ends[a] += from[x] as f64;
            fusion[a] += from.get(x + n).map_or(0.0, |f| *f as f64);
        };
        // some taps that use so much fusion
        let go =
            |s: &Shift, from: &[f32], weight: f32, used: f64, line: &mut [f32], to: &mut [f32]| {
                let (from, more) = from.split_at(n);
                let (to, more_to) = to.split_at_mut(n);
                self.grid.go(s, from, weight, line, to);
                if self.closed {
                    let more = more.iter().zip(from).map(|(f, c)| f + c * used as f32);
                    let more: Vec<f32> = more.collect();
                    self.grid.go(s, &more, weight, line, more_to);
                }
            };
        let take = |x: usize, from: &mut [f32], to: &mut [f32]| {
            for x in (x..all).step_by(n) {
                to[x] += std::mem::take(&mut from[x]);
            }
        };
        for (k, s) in self.states.iter().enumerate() {
            let mut here = std::mem::take(&mut chance[k]);
            if here.iter().take(n).sum::<f32>() < 1e-7 {
                continue;
            }
            let end = after[s.amplification] as f32;
            if let Some(over) = &s.over {
                let on = least(over, after).1;
                for (x, v) in values[k].iter().enumerate() {
                    stop(if *v < end { on } else { s.amplification }, x, &here);
                }
                continue;
            }
            for (i, to) in s.next.iter().enumerate() {
                let Some(to) = *to else { continue };
                let level = &self.levels[i][s.levels[i] as usize];
                room.work(&self.grid, level, &values[to], &vec![end; n]);
                // the cells where this piece is as good as it gets
                let mut at = vec![vec![0.0; all]; level.full + 1];
                let mut any = false;
                for x in 0..n {
                    if here[x] > 0.0 && room.values[0][x] <= values[k][x] && values[k][x] < end {
                        take(x, &mut here, &mut at[0]);
                        any = true;
                    }
                }
                if !any {
                    continue;
                }
                if chance[to].is_empty() {
                    chance[to] = vec![0.0; all];
                }
                let done = &mut chance[to];
                // going on without and with juice
                let mut on = [0, 1].map(|_| vec![vec![0.0; all]; level.full + 1]);
                for a in 0..=level.full {
                    for x in 0..n {
                        match room.choice[a][x] {
                            _ if at[a][x] <= 0.0 => {}
                            LEAVE => stop(s.amplification, x, &at[a]),
                            way => take(x, &mut at[a], &mut on[way as usize][a]),
                        }
                    }
                    let each = level.up.fusion;
                    for (k, taps) in level.ways.iter().enumerate() {
                        let (now, later) = on[k][a..].split_first_mut().unwrap();
                        if a == level.full {
                            go(&level.sure, now, 1.0, each, &mut room.line, done);
                            continue;
                        }
                        let to = (k + 1).min(level.full - a);
                        let used = taps.mean * each;
                        go(&taps.hit, now, taps.chance, used, &mut room.line, done);
                        let mut out = vec![0.0; all];
                        for x in (0..n).filter(|x| taps.out[*x]) {
                            take(x, now, &mut out);
                        }
                        let (miss, used) = (1.0 - taps.chance, taps.all * each);
                        go(
                            &taps.miss,
                            &out,
                            miss,
                            used,
                            &mut room.line,
                            &mut at[a + to],
                        );
                        go(
                            &taps.miss,
                            now,
                            miss,
                            used,
                            &mut room.line,
                            &mut later[to - 1],
                        );
                    }
                }
            }
            for x in 0..n {
                stop(s.amplification, x, &here);
            }
        }
        fusion
    }
}

/// A group as it is played: the best streak at every choice, by what is solved. Juice and stones are counted as they are,
/// a piece left half way keeps its Artisan's.
pub struct Going<'a> {
    group: &'a Group,
    after: &'a [f64],
    values: Vec<Vec<f32>>,
    at: usize,
    /// what each piece really has
    levels: Levels,
    /// by piece, its next upgrade worked out nearly tap by tap, once needed
    rooms: Vec<Option<(Level, Room)>>,
}

/// most steps of an upgrade under way
const TAPS: usize = 100;

/// One setting of the game's streak of taps, until it succeeds or something owned runs out.
pub struct Streak {
    pub piece: usize,
    pub juice: usize,
    /// what is to pay after each tap, if it succeeds and if not
    pub then: Vec<[f64; 2]>,
}

impl<'a> Going<'a> {
    pub fn new(group: &'a Group, after: &'a [f64]) -> Going<'a> {
        Going {
            group,
            after,
            values: group.values(after),
            at: 0,
            levels: group.from,
            rooms: group.pieces.iter().map(|_| None).collect(),
        }
    }

    /// what is to pay from the start on, all stock owned
    pub fn gold(&self) -> f64 {
        *self.values[0].last().unwrap() as f64
    }

    /// amplification so far
    pub fn given(&self) -> usize {
        self.group.states[self.at].amplification
    }

    /// whether a piece may stand for the `i`th here
    fn is(&self, i: usize, piece: usize) -> bool {
        let g = self.group;
        let level = g.from[g.pieces[i]] + g.states[self.at].levels[i];
        level == self.levels[piece] && (g.pieces[i] == piece || g.pieces[i].min(piece) > 1)
    }

    /// The best streak with this Artisan's (bp) by piece and stock left, or nothing if the group is best left.
    pub fn next(&mut self, artisan: &[usize; 8], stock: &Stock) -> Option<Streak> {
        let g = self.group;
        let state = &g.states[self.at];
        let mut best = (self.after[state.amplification], None);
        for (i, to) in state.next.iter().enumerate() {
            let Some(to) = *to else { continue };
            // of those with this level the one that is furthest
            let piece = (g.pieces.iter().copied())
                .filter(|p| self.is(i, *p))
                .max_by_key(|p| artisan[*p])
                .unwrap();
            let (level, room) = self.rooms[i].get_or_insert_with(|| {
                let up = &g.levels[i][state.levels[i] as usize].up;
                let level = Level::new(up, g.fusion, &g.grid, TAPS, g.closed);
                let mut room = Room::new(&g.grid, TAPS);
                room.work(&g.grid, &level, &self.values[to], &self.values[self.at]);
                (level, room)
            });
            let up = &level.up;
            for juice in [0, up.juice] {
                let mut own = [g.uses[0], g.uses[1], FUSION].map(|m| stock.0[m]);
                let mut now = artisan[piece];
                // by tap: gold, its chance, and what is to pay if it succeeds
                let mut taps = vec![];
                let mut end = 0.0;
                loop {
                    let full = now >= FULL;
                    let used = [up.stone, if full { 0.0 } else { juice as f64 }, up.fusion];
                    let had = own;
                    own = [0, 1, 2].map(|k| (own[k] - used[k]).max(0.0));
                    let bought =
                        (0..2).map(|k| spent(g.grid.price[k], &g.grid.lots[k], had[k], used[k]));
                    let gold = up.gold + g.fusion * up.fusion + bought.sum::<f64>();
                    let rate = up.unit() * (up.juice + juice);
                    let p = if full { 1.0 } else { rate as f64 / 1e4 };
                    taps.push((gold, p, g.grid.at(&self.values[to], [own[0], own[1]])));
                    if full {
                        break;
                    }
                    now += rate;
                    if (0..3).any(|k| runs_out(&g.grid.lots[k], had[k], used[k], used[k])) {
                        // chosen again from there
                        let x = (now as f64 / level.step).min(level.full as f64);
                        let of = |a: usize| g.grid.at(&room.values[a], [own[0], own[1]]);
                        let (a, f) = (x as usize, x.fract());
                        end = of(a)
                            + if f > 0.0 {
                                f * (of(a + 1) - of(a))
                            } else {
                                0.0
                            };
                        break;
                    }
                }
                let mut then = vec![[0.0; 2]; taps.len()];
                for (then, (gold, p, hit)) in then.iter_mut().zip(taps).rev() {
                    *then = [hit, end];
                    end = gold + p * hit + (1.0 - p) * end;
                }
                if end < best.0 {
                    best = (end, Some(Streak { piece, juice, then }));
                }
            }
        }
        best.1
    }

    /// the piece has its next level
    pub fn done(&mut self, piece: usize) {
        let next = &self.group.states[self.at].next;
        let of = |i: &usize| next[*i].filter(|_| self.is(*i, piece));
        self.at = (0..next.len()).find_map(|i| of(&i)).unwrap();
        self.levels[piece] += 1;
        self.rooms.fill_with(|| None);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::luck::Luck;
    use crate::system::HONED;

    /// levels done and Artisan's of two pieces, and what is left of all materials
    type At = ([usize; 2], [usize; 2], [i64; HONED]);

    /// Two pieces solved exactly: any order of taps, none or all of the juice on each, progress always kept.
    pub(crate) struct Small<'a> {
        pub ups: [Vec<Upgrade>; 2],
        after: &'a [f64],
        market: &'a Market,
        seen: HashMap<At, f64>,
    }

    impl<'a> Small<'a> {
        /// with every level that one piece alone may need
        pub fn new(
            from: &Levels,
            two: [usize; 2],
            after: &'a [f64],
            market: &'a Market,
        ) -> Small<'a> {
            let of = |i: usize| -> Vec<Upgrade> {
                let some =
                    (0..25 - from[i] as usize).take_while(|l| added(from, i, *l) + 1 < after.len());
                some.map(|l| upgrade(from, i, l)).collect()
            };
            Small {
                ups: two.map(of),
                after,
                market,
                seen: HashMap::new(),
            }
        }

        /// the least that is to pay with this stock, in whole units
        pub fn from(&mut self, stock: &Stock) -> f64 {
            self.least(([0; 2], [0; 2], std::array::from_fn(|m| stock.0[m] as i64)))
        }

        fn least(&mut self, at: At) -> f64 {
            if let Some(x) = self.seen.get(&at) {
                return *x;
            }
            let (levels, artisan, own) = at;
            let amplification: f64 = (0..2)
                .flat_map(|i| &self.ups[i][..levels[i]])
                .map(|u| u.part.amplification)
                .sum();
            let mut least = self.after[(amplification.round() as usize).min(self.after.len() - 1)];
            for i in 0..2 {
                let Some(up) = self.ups[i].get(levels[i]).cloned() else {
                    continue;
                };
                let full = artisan[i] >= FULL;
                for juice in [0, up.juice].into_iter().take(if full { 1 } else { 2 }) {
                    let mut left = own;
                    let mut gold = up.gold;
                    let uses = [
                        (up.stone_material, up.stone as i64),
                        (FUSION, up.fusion as i64),
                        (up.juice_material, juice as i64),
                    ];
                    for (m, used) in uses {
                        let price = self.market.materials[m];
                        gold += spent(price, self.market.lots(m), own[m] as f64, used as f64);
                        left[m] = (own[m] - used).max(0);
                    }
                    let rate = up.unit() * (up.juice + juice);
                    let p = if full { 1.0 } else { rate as f64 / 1e4 };
                    let (mut to, mut a) = (levels, artisan);
                    (to[i], a[i]) = (levels[i] + 1, 0);
                    let mut cost = gold + p * self.least((to, a, left));
                    if p < 1.0 {
                        a[i] = artisan[i] + rate;
                        cost += (1.0 - p) * self.least((levels, a, left));
                    }
                    least = least.min(cost);
                }
            }
            self.seen.insert(at, least);
            least
        }
    }

    /// a stock of which only a part is free, half of the rest at 0.4 and half at 0.8 of the market's price
    pub(crate) fn in_lots(market: &Market, stock: &Stock, free: f64) -> (Market, Stock) {
        let part = |m: usize| (stock.0[m] * free).round();
        let lots = std::array::from_fn(|m| {
            let half = ((stock.0[m] - part(m)) / 2.0).round();
            [(half, 0.4), (stock.0[m] - part(m) - half, 0.8)]
                .into_iter()
                .filter(|lot| lot.0 > 0.0)
                .map(|(units, by)| (units, by * market.materials[m]))
                .collect()
        });
        let part = |m: usize| if m < HONED { part(m) } else { stock.0[m] };
        market.with(&Stock(std::array::from_fn(part)), lots)
    }

    /// what amplification can be bought for instead, for two pieces to give a level or two each
    pub(crate) fn bought(from: &Levels, two: [usize; 2], dear: f64, market: &Market) -> Vec<f64> {
        let most = added(from, two[0], 1) + added(from, two[1], 2);
        let gold = |i: usize, l: usize| upgrade(from, i, l).best(&market.materials).gold(0);
        let all = dear * (gold(two[0], 0) + gold(two[1], 0) + gold(two[1], 1));
        let of = |x: usize| all * (1.0 - x as f64 / most as f64).powf(1.3);
        (0..=most).map(of).collect()
    }

    /// A group against every way to play it, and played by itself.
    #[test]
    fn against_every_order_of_taps() {
        let market = Market::korea();
        let levels: Levels = [12, 11, 25, 25, 25, 25, 25, 25];
        let price = market.materials;
        // the last ones with most of it at rising prices
        for (taps, dear, free) in [
            (0.0, 1.0, 1.0),
            (3.0, 0.7, 1.0),
            (8.0, 1.0, 1.0),
            (15.0, 0.4, 1.0),
            (8.0, 1.0, 0.25),
            (15.0, 0.7, 0.4),
        ] {
            let after = bought(&levels, [0, 1], dear, &market);
            let most = after.len() - 1;
            let up = upgrade(&levels, 0, 0);
            let mut stock = Stock::default();
            stock.0[WEAPON_STONE] = (taps * up.stone).round();
            stock.0[EMBER] = taps * up.juice as f64;
            let (market, stock) = in_lots(&market, &stock, free);
            let mut small = Small::new(&levels, [0, 1], &after, &market);
            let least = small.from(&stock);
            let given = Given {
                levels,
                market: &market,
                stock: &stock,
                prices: &price,
            };
            let group = Group::new(0, &given, &after, 1e9, [48, 48, 100, 1000], false);
            let mut chance = vec![0.0; most + 1];
            let (gold, _) = group.follow(&after, &mut chance);
            // giving an upgrade up half way loses its progress here, and stock is on a grid
            assert!(
                (-0.002..0.002).contains(&(gold / least - 1.0)),
                "{taps}: {gold} {least}"
            );
            assert!((chance.iter().sum::<f64>() - 1.0).abs() < 1e-3);
            // by streaks, on real stock
            let group = Group::new(0, &given, &after, 1e9, [48, 48, 100, 1000], true);
            let hoped = group.solve(&after);
            let play = |k: u64| {
                let luck = &mut Luck::new(3, k);
                let mut going = Going::new(&group, &after);
                let (mut own, mut paid, mut artisan, mut at) = (stock, 0.0, [0; 8], [0; 2]);
                let mut tap = 0;
                while let Some(streak) = going.next(&artisan, &own) {
                    let i = streak.piece;
                    for guess in streak.then {
                        let up = &small.ups[i][at[i]];
                        let juice = [streak.juice];
                        let o = up.step(if artisan[i] < FULL { &juice } else { &[] });
                        let o = &o.outcomes[0];
                        paid += o.gold + own.cost(&o.used, &market);
                        own = own.less(&o.used);
                        tap += 1;
                        if luck.pick(luck.of(0, tap), &[o.p, 1.0 - o.p], &guess) == 0 {
                            (at[i], artisan[i]) = (at[i] + 1, 0);
                            going.done(i);
                            break;
                        }
                        artisan[i] += up.unit() * (up.juice + streak.juice);
                    }
                }
                paid + after[going.given()] - luck.off
            };
            let played = (0..300).map(play).sum::<f64>() / 300.0;
            assert!(
                (-0.002..0.015).contains(&(played / least - 1.0)),
                "{taps}: {played} {least}"
            );
            assert!(
                (played / hoped - 1.0).abs() < 0.005,
                "{taps}: {played} {hoped}"
            );
        }
    }
}
