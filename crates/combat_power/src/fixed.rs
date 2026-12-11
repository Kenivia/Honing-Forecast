//! A honing-only world with every upgrade's juice plan fixed, fast enough to tune policies in
//! (research/combat power/README.md, "Tuning a policy on its results"). A plan's expected gold is
//! then a sum over materials of one function of what was used so far, so every plan's value is
//! tabulated once and looked up in microseconds.
//! A step is an upgrade with a tap cap: with juice fixed, all that is learnt inside an upgrade is
//! that it failed again, so bailing out part way is a cap chosen when it starts. A piece bailed out
//! of is left for good.
//! Plays are scored with `value` as a control variate: each step's realized change of it is
//! swapped for its mean. Unbiased for any policy, and nearly free of luck.
use crate::World;
use crate::cp::PIECES;
use crate::policy::{payload_at, solved};
use hf_core::eval::common::mix_hash;
use hf_core::ui::gold_dist::{add_outcome, live_rows};
use hf_core::upgrade::Upgrade;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

const GRID: usize = 1025;
/// order among steps the plan values can't tell apart
const ORDER: [usize; PIECES] = [5, 4, 0, 1, 2, 3];

/// What an upgrade uses and how likely it is to succeed, by taps made (index 0: one tap).
struct Outcomes {
    p: Vec<f64>,
    /// use of each curved row, by outcome
    used: Vec<Vec<f64>>,
    /// gold of the rows at one price, by outcome
    flat: Vec<f64>,
}

/// expected gold of one curved row, for every (levels done, goal) and amount used so far
struct Row {
    /// the last band's start: past it every unit costs `price`
    last: f64,
    price: f64,
    /// [done][grid][goal]
    table: Vec<Vec<f32>>,
    /// mean further use, [done][goal]
    mean: Vec<Vec<f64>>,
    bands: Vec<(f64, f64)>,
}

pub struct Fixed {
    pub g: f64,
    /// in reach, with their juice
    pub upgrades: Vec<Upgrade>,
    pub start: [usize; PIECES],
    sizes: [usize; PIECES],
    strides: [usize; PIECES],
    /// levels done per piece, by index
    boxes: Vec<[usize; PIECES]>,
    /// %CP over the start
    gain: Vec<f64>,
    /// [piece][levels done]
    steps: Vec<Vec<Outcomes>>,
    rows: Vec<Row>,
    /// mean gold of the flat rows, [done][goal]
    flat: Vec<Vec<f64>>,
}

#[derive(Clone)]
pub struct At {
    pub done: usize,
    /// bit p: piece p bailed out of
    pub dropped: u32,
    pub used: Vec<f64>,
    pub flat: f64,
}

/// What a whole remaining plan looks like from a state.
pub struct Best {
    pub goal: usize,
    pub value: f64,
}

impl Fixed {
    /// taps before the best fixed plan no longer finishes piece p's upgrade, asked after every tap
    fn patience(&self, s: &At, p: usize) -> usize {
        let o = &self.steps[p][self.boxes[s.done][p]];
        let n = o.p.len();
        let mut buf = Vec::new();
        // per goal, the value of going on from after each failed tap, times its chance
        let mut on = vec![0.0; self.boxes.len()];
        let (mut left, mut cap) = (0.0, n);
        for i in (1..n).rev() {
            self.plans(&self.apply(s, p, i), &mut buf);
            for (on, b) in on.iter_mut().zip(&buf) {
                *on += o.p[i] * b;
            }
            left += o.p[i];
            let go = on.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));
            if left > 0.0 && left * self.best(&self.bail(s, p, i), &mut buf).value > go + 1e-12 {
                cap = i;
            }
        }
        cap
    }

    /// The optimum: any piece at any tap, pieces resumable, every state solved. None when there
    /// are more than `most` states.
    pub fn optimum(&self, most: usize) -> Option<f64> {
        // each upgrade is at: t taps failed (t < n), or done at tap t + 1 (n + t)
        let ups: Vec<(usize, usize)> = (0..PIECES)
            .flat_map(|p| (0..self.steps[p].len()).map(move |l| (p, l)))
            .collect();
        let os: Vec<&Outcomes> = ups.iter().map(|&(p, l)| &self.steps[p][l]).collect();
        let mut strides = vec![1usize];
        for o in &os {
            strides.push(strides.last().unwrap().checked_mul(2 * o.p.len())?);
        }
        let total = strides.pop().unwrap();
        if total > most {
            return None;
        }
        // chance that each tap succeeds, given the ones before failed
        let hazard: Vec<Vec<f64>> = (os.iter())
            .map(|o| {
                let mut left = 1.0;
                let mut h: Vec<f64> = (o.p.iter())
                    .map(|p| {
                        let h = p / left;
                        left -= p;
                        h
                    })
                    .collect();
                *h.last_mut().unwrap() = 1.0;
                h
            })
            .collect();
        let mut v = vec![0f32; total];
        let mut used = vec![0.0; self.rows.len()];
        for i in (0..total).rev() {
            let at = |k: usize| i / strides[k] % (2 * os[k].p.len());
            let is_done = |k: usize| at(k) >= os[k].p.len();
            let open = |k: usize| ups[k].1 == 0 || is_done(k - 1);
            if (0..ups.len()).any(|k| at(k) > 0 && !open(k)) {
                continue;
            }
            let (mut flat, mut done) = (0.0, 0);
            used.fill(0.0);
            for k in 0..ups.len() {
                let (x, n) = (at(k), os[k].p.len());
                let taps = if x >= n { x - n + 1 } else { x };
                if x >= n {
                    done += self.strides[ups[k].0];
                }
                if taps > 0 {
                    flat += os[k].flat[taps - 1];
                    for (a, b) in used.iter_mut().zip(&os[k].used[taps - 1]) {
                        *a += b;
                    }
                }
            }
            let gold: f64 = (self.rows.iter().zip(&used))
                .map(|(r, &u)| cost(u, &r.bands))
                .sum();
            let mut best = self.gain[done] - (flat + gold) / self.g;
            for k in 0..ups.len() {
                let (x, n) = (at(k), os[k].p.len());
                if x >= n || !open(k) {
                    continue;
                }
                let h = hazard[k][x];
                let mut q = h * v[i + strides[k] * n] as f64;
                if x + 1 < n {
                    q += (1.0 - h) * v[i + strides[k]] as f64;
                }
                best = best.max(q);
            }
            v[i] = best as f32;
        }
        Some(v[0] as f64)
    }

    pub fn new(world: &World, top: [usize; PIECES]) -> Fixed {
        let s0 = world.start();
        let start = s0.levels;
        let ups = solved(payload_at(world, &s0, &top, 0.0)).upgrade_arr;
        let sizes: [usize; PIECES] = std::array::from_fn(|p| top[p] - start[p] + 1);
        let mut strides = [1; PIECES];
        for p in 1..PIECES {
            strides[p] = strides[p - 1] * sizes[p - 1];
        }
        let n: usize = sizes.iter().product();
        let boxes: Vec<[usize; PIECES]> = (0..n)
            .map(|i| std::array::from_fn(|p| i / strides[p] % sizes[p]))
            .collect();
        let gain = boxes
            .iter()
            .map(|b| world.model.pct(&std::array::from_fn(|p| start[p] + b[p])))
            .collect();

        // rows whose price changes with use keep their amounts; the rest fold into gold
        let curved: Vec<usize> = (0..world.rows())
            .filter(|&r| world.bands[r].len() > 1)
            .collect();
        let steps: Vec<Vec<Outcomes>> = (0..PIECES)
            .map(|p| {
                (start[p]..top[p])
                    .map(|level| {
                        let u = ups
                            .iter()
                            .find(|u| u.piece_index == p && u.upgrade_index == level)
                            .unwrap();
                        let live = live_rows(u);
                        let mut out = Outcomes {
                            p: vec![],
                            used: vec![],
                            flat: vec![],
                        };
                        let end = u.normal_dist.iter().rposition(|&p| p > 0.0).unwrap();
                        assert!(u.normal_dist[0] == 0.0);
                        for (taps, &prob) in u.normal_dist.iter().enumerate().take(end + 1).skip(1)
                        {
                            let mut used = vec![0.0; world.rows()];
                            add_outcome(u, &live, (taps, 0, 0), &mut used);
                            out.p.push(prob);
                            out.used.push(curved.iter().map(|&r| used[r]).collect());
                            out.flat.push(
                                (0..world.rows())
                                    .filter(|r| !curved.contains(r))
                                    .map(|r| used[r] * world.bands[r][0].1)
                                    .sum(),
                            );
                        }
                        let total: f64 = out.p.iter().sum();
                        out.p.iter_mut().for_each(|p| *p /= total);
                        out
                    })
                    .collect()
            })
            .collect();

        let mut out = Fixed {
            g: world.g,
            upgrades: ups,
            start,
            sizes,
            strides,
            boxes,
            gain,
            steps,
            rows: vec![],
            flat: vec![],
        };
        out.flat = out.means(|o, i| o.flat[i]);
        for (k, &r) in curved.iter().enumerate() {
            let bands = world.bands[r].clone();
            let row = out.tabulate(k, bands);
            out.rows.push(row);
        }
        out
    }

    fn reaches(&self, a: usize, b: usize) -> bool {
        (0..PIECES).all(|p| self.boxes[a][p] <= self.boxes[b][p])
    }

    /// the first upgrade on the way from a to b
    fn first(&self, a: usize, b: usize) -> Option<usize> {
        ORDER
            .into_iter()
            .find(|&p| self.boxes[a][p] < self.boxes[b][p])
    }

    /// mean of an outcome's amount summed over the upgrades between every pair
    fn means(&self, f: impl Fn(&Outcomes, usize) -> f64) -> Vec<Vec<f64>> {
        let n = self.boxes.len();
        let each: Vec<Vec<f64>> = self
            .steps
            .iter()
            .map(|s| {
                s.iter()
                    .map(|o| (0..o.p.len()).map(|i| o.p[i] * f(o, i)).sum())
                    .collect()
            })
            .collect();
        (0..n)
            .map(|a| {
                (0..n)
                    .map(|b| {
                        (0..PIECES)
                            .flat_map(|p| {
                                (self.boxes[a][p]..self.boxes[b][p].max(self.boxes[a][p]))
                                    .map(move |l| (p, l))
                            })
                            .map(|(p, l)| each[p][l])
                            .sum()
                    })
                    .collect()
            })
            .collect()
    }

    fn tabulate(&self, k: usize, bands: Vec<(f64, f64)>) -> Row {
        let n = self.boxes.len();
        let &(last, price) = bands.last().unwrap();
        let cost = |u: f64| cost(u, &bands);
        let at = |i: usize| last * i as f64 / (GRID - 1) as f64;
        // f[a][b]: expected cost by amount used, going from a to b
        let mut f: Vec<Vec<Vec<f64>>> = vec![vec![vec![]; n]; n];
        for a in (0..n).rev() {
            for b in a..n {
                if !self.reaches(a, b) {
                    continue;
                }
                f[a][b] = match self.first(a, b) {
                    None => (0..GRID).map(|i| cost(at(i))).collect(),
                    Some(p) => {
                        let o = &self.steps[p][self.boxes[a][p]];
                        let next = &f[a + self.strides[p]][b];
                        (0..GRID)
                            .map(|i| {
                                (0..o.p.len())
                                    .map(|j| o.p[j] * look(next, at(i) + o.used[j][k], last, price))
                                    .sum()
                            })
                            .collect()
                    }
                };
            }
        }
        let table = (0..n)
            .map(|a| {
                (0..GRID)
                    .flat_map(|i| f[a].iter().map(move |t| *t.get(i).unwrap_or(&0.0) as f32))
                    .collect()
            })
            .collect();
        Row {
            last,
            price,
            table,
            mean: self.means(|o, i| o.used[i][k]),
            bands,
        }
    }

    pub fn begin(&self) -> At {
        At {
            done: 0,
            dropped: 0,
            used: vec![0.0; self.rows.len()],
            flat: 0.0,
        }
    }

    pub fn score(&self, s: &At) -> f64 {
        let gold: f64 = (self.rows.iter().zip(&s.used))
            .map(|(r, &u)| cost(u, &r.bands))
            .sum();
        self.gain[s.done] - (s.flat + gold) / self.g
    }

    /// goals ask nothing more of a piece bailed out of
    fn allowed(&self, s: &At, b: usize) -> bool {
        s.dropped == 0
            || (0..PIECES)
                .all(|p| s.dropped >> p & 1 == 0 || self.boxes[b][p] == self.boxes[s.done][p])
    }

    /// expected final score of following each goal to its end (unreachable ones: −∞)
    pub fn plans(&self, s: &At, out: &mut Vec<f64>) {
        let n = self.boxes.len();
        out.clear();
        out.extend((0..n).map(|b| s.flat + self.flat[s.done][b]));
        for (r, &u) in self.rows.iter().zip(&s.used) {
            let x = (u / r.last).min(1.0) * (GRID - 1) as f64;
            let i = (x as usize).min(GRID - 2);
            let w = (x - i as f64) as f32;
            let over = (u - r.last).max(0.0) * r.price;
            let t = &r.table[s.done];
            let (lo, hi) = (&t[i * n..(i + 1) * n], &t[(i + 1) * n..(i + 2) * n]);
            for b in 0..n {
                out[b] += (lo[b] + w * (hi[b] - lo[b])) as f64 + over;
            }
        }
        for b in 0..n {
            out[b] = if self.reaches(s.done, b) && self.allowed(s, b) {
                self.gain[b] - out[b] / self.g
            } else {
                f64::NEG_INFINITY
            };
        }
    }

    pub fn best(&self, s: &At, buf: &mut Vec<f64>) -> Best {
        self.plans(s, buf);
        let mut goal = s.done;
        for b in 0..buf.len() {
            if buf[b] > buf[goal] + 1e-9 {
                goal = b;
            }
        }
        Best {
            goal,
            value: buf[goal],
        }
    }

    pub fn open(&self, s: &At) -> impl Iterator<Item = usize> {
        let done = self.boxes[s.done];
        let sizes = self.sizes;
        let dropped = s.dropped;
        ORDER
            .into_iter()
            .filter(move |&p| done[p] + 1 < sizes[p] && dropped >> p & 1 == 0)
    }

    fn apply(&self, s: &At, p: usize, i: usize) -> At {
        let o = &self.steps[p][self.boxes[s.done][p]];
        At {
            done: s.done + self.strides[p],
            dropped: s.dropped,
            used: s.used.iter().zip(&o.used[i]).map(|(a, b)| a + b).collect(),
            flat: s.flat + o.flat[i],
        }
    }

    /// piece p bailed out of after `taps` failed taps
    fn bail(&self, s: &At, p: usize, taps: usize) -> At {
        let next = self.apply(s, p, taps - 1);
        At {
            done: s.done,
            dropped: s.dropped | 1 << p,
            ..next
        }
    }

    /// mean of `v` over the ways a step can end
    pub fn after(&self, s: &At, step: Step, v: &mut dyn FnMut(&At) -> f64) -> f64 {
        let o = &self.steps[step.piece][self.boxes[s.done][step.piece]];
        let n = step.cap.min(o.p.len());
        let mut left = 1.0;
        let mut out = 0.0;
        for i in 0..n {
            out += o.p[i] * v(&self.apply(s, step.piece, i));
            left -= o.p[i];
        }
        if n < o.p.len() {
            out += left * v(&self.bail(s, step.piece, n));
        }
        out
    }

    /// the best tap cap for piece p's next upgrade and the mean of `v` under it
    pub fn capped(&self, s: &At, p: usize, v: &mut dyn FnMut(&At) -> f64) -> (usize, f64) {
        let o = &self.steps[p][self.boxes[s.done][p]];
        let n = o.p.len();
        // value from before each tap times the chance of getting there, last first
        let (mut on, mut left, mut cap) = (0.0, 0.0, n);
        for i in (0..n).rev() {
            if i + 1 < n {
                let bail = left * v(&self.bail(s, p, i + 1));
                if bail > on + 1e-12 {
                    (on, cap) = (bail, i + 1);
                }
            }
            on += o.p[i] * v(&self.apply(s, p, i));
            left += o.p[i];
        }
        (cap, on)
    }

    /// mean of `v` over piece p's next upgrade
    pub fn mean(&self, s: &At, p: usize, v: &mut dyn FnMut(&At) -> f64) -> f64 {
        let o = &self.steps[p][self.boxes[s.done][p]];
        (0..o.p.len())
            .map(|i| o.p[i] * v(&self.apply(s, p, i)))
            .sum()
    }

    /// Whole-plan features of a state, in %CP, that the best fixed plan's value leaves out:
    /// the best plan's loss to the curve of its costs, and the market value lost on owned stock it would leave
    /// unused (none once nothing is open).
    pub fn features(&self, s: &At, goal: usize) -> [f64; 2] {
        let (mut curve, mut left) = (0.0, 0.0);
        for (r, &u) in self.rows.iter().zip(&s.used) {
            let m = r.mean[s.done][goal];
            let n = self.boxes.len();
            let x = (u / r.last).min(1.0) * (GRID - 1) as f64;
            let i = (x as usize).min(GRID - 2);
            let w = x - i as f64;
            let t = &r.table[s.done];
            let (lo, hi) = (t[i * n + goal] as f64, t[(i + 1) * n + goal] as f64);
            let mean = lo + w * (hi - lo) + (u - r.last).max(0.0) * r.price;
            curve += mean - cost(u + m, &r.bands);
            let end = (u + m).min(r.last);
            left += (r.last - end) * r.price - (cost(r.last, &r.bands) - cost(end, &r.bands));
        }
        if self.open(s).next().is_none() {
            left = 0.0;
        }
        [curve / self.g, left / self.g]
    }

    /// number of goals, the start included
    pub fn size(&self) -> usize {
        self.boxes.len()
    }

    pub fn levels(&self, goal: usize) -> [usize; PIECES] {
        std::array::from_fn(|p| self.start[p] + self.boxes[goal][p])
    }
}

/// gold value of having used this much
fn cost(u: f64, bands: &[(f64, f64)]) -> f64 {
    let mut out = 0.0;
    for (i, &(from, price)) in bands.iter().enumerate() {
        let to = bands.get(i + 1).map_or(f64::INFINITY, |b| b.0);
        out += (u.min(to) - from).max(0.0) * price;
    }
    out
}

fn look(t: &[f64], u: f64, last: f64, price: f64) -> f64 {
    let x = (u / last).min(1.0) * (GRID - 1) as f64;
    let i = (x as usize).min(GRID - 2);
    t[i] + (x - i as f64) * (t[i + 1] - t[i]) + (u - last).max(0.0) * price
}

/// The next upgrade of a piece, for at most `cap` taps.
#[derive(Clone, Copy)]
pub struct Step {
    pub piece: usize,
    pub cap: usize,
}

const FINISH: usize = usize::MAX;

/// Picks the next step, or stops.
pub enum Player {
    /// the first step of the best fixed plan, re-planned at every state
    First,
    /// the step with the best mean, over its outcomes, of the value of the state it leaves
    Ahead(Eval),
    /// the same with `Ahead`'s own choice looked up at the next state: two steps ahead
    Deeper,
    /// `First`, re-planned after every tap
    FirstTaps,
    /// `Ahead` with the best tap cap for each step
    Capped(Eval),
    /// `Deeper` with the best tap caps at both steps
    CappedDeeper,
}

/// The value of a state: its best fixed plan's, plus weighted corrections. Every weight moves
/// with ln G: w = a + b·x, x from −1 at 200k to 1 at 1M. All zero is the best fixed plan's value.
#[derive(Clone, Default, Debug)]
pub struct Eval {
    /// soft maximum over plans: weight, then ln of its width in 0.1 %CP
    pub soft: [f64; 4],
    /// on `features`
    pub curve: [f64; 2],
    pub left: [f64; 2],
}

pub fn scale(g: f64) -> f64 {
    (g / 447_213.6).ln() / 5f64.ln() * 2.0
}

impl Eval {
    pub fn new(w: &[f64]) -> Eval {
        Eval {
            soft: [w[0], w[1], w[2], w[3]],
            curve: [w[4], w[5]],
            left: [w[6], w[7]],
        }
    }

    pub fn value(&self, f: &Fixed, s: &At, buf: &mut Vec<f64>) -> f64 {
        let best = f.best(s, buf);
        let x = scale(f.g);
        let [soft, curve, left] = [
            self.soft[0] + self.soft[1] * x,
            self.curve[0] + self.curve[1] * x,
            self.left[0] + self.left[1] * x,
        ];
        let mut v = best.value;
        if soft != 0.0 {
            let t = 0.1 * (self.soft[2] + self.soft[3] * x).clamp(-4.0, 4.0).exp();
            let sum: f64 = buf.iter().map(|b| ((b - best.value) / t).exp()).sum();
            v += soft * t * sum.ln();
        }
        if curve != 0.0 || left != 0.0 {
            let [c, l] = f.features(s, best.goal);
            v += curve * c + left * l;
        }
        v
    }
}

/// best step and its value, stopping included
fn choose(f: &Fixed, s: &At, caps: bool, v: &mut dyn FnMut(&At) -> f64) -> (Option<Step>, f64) {
    let mut best = (None, f.score(s));
    for piece in f.open(s) {
        let (cap, q) = if caps {
            f.capped(s, piece, v)
        } else {
            (FINISH, f.mean(s, piece, v))
        };
        if q > best.1 + 1e-9 {
            best = (Some(Step { piece, cap }), q);
        }
    }
    best
}

impl Player {
    pub fn next(&self, f: &Fixed, s: &At, buf: &mut Vec<f64>) -> Option<Step> {
        let mut two = |caps: bool| {
            let one = &mut |t: &At| choose(f, t, caps, &mut |t2| f.best(t2, buf).value).1;
            choose(f, s, caps, one).0
        };
        match self {
            Player::First | Player::FirstTaps => {
                let piece = f.first(s.done, f.best(s, buf).goal)?;
                let taps = matches!(self, Player::FirstTaps);
                let cap = if taps { f.patience(s, piece) } else { FINISH };
                Some(Step { piece, cap })
            }
            Player::Ahead(e) => choose(f, s, false, &mut |t| e.value(f, t, buf)).0,
            Player::Capped(e) => choose(f, s, true, &mut |t| e.value(f, t, buf)).0,
            Player::Deeper => two(false),
            Player::CappedDeeper => two(true),
        }
    }
}

pub struct Play {
    /// with the luck the value function predicts taken out
    pub score: f64,
    pub realized: f64,
    pub end: usize,
    /// upgrades bailed out of
    pub bails: u32,
}

/// One play; an upgrade's luck is keyed by (seed, index, the upgrade), whatever the order.
pub fn play(f: &Fixed, player: &Player, seed: u64, index: u64) -> Play {
    let mut buf = Vec::new();
    let mut s = f.begin();
    let mut luck = 0.0;
    let mut bails = 0;
    while let Some(step) = player.next(f, &s, &mut buf) {
        let p = step.piece;
        let level = f.boxes[s.done][p];
        let u: f64 =
            SmallRng::seed_from_u64(mix_hash(mix_hash(seed, index), (p * 64 + level) as u64))
                .random();
        let o = &f.steps[p][level];
        let mut cum = 0.0;
        let i = o.p.iter().position(|q| {
            cum += q;
            u < cum
        });
        let i = i.unwrap_or(o.p.len() - 1);
        let next = if i < step.cap {
            f.apply(&s, p, i)
        } else {
            bails += 1;
            f.bail(&s, p, step.cap)
        };
        luck +=
            f.best(&next, &mut buf).value - f.after(&s, step, &mut |t| f.best(t, &mut buf).value);
        s = next;
    }
    let realized = f.score(&s);
    Play {
        score: realized - luck,
        realized,
        end: s.done,
        bails,
    }
}
