//! A honing-only world, fast enough to tune policies in (research/experiments/combat power/README.md, "Tuning
//! a policy on its results"). Whole plans keep juice solved beforehand, so a plan's expected gold
//! is a sum over materials of one function of what was used so far, tabulated once and looked up
//! in microseconds.
//! A step is an upgrade with its juice by tap and a tap cap: all that is learnt inside an upgrade
//! is that it failed again, so both are chosen when it starts. The juice is a plan's own, or chosen
//! exactly for the state (`Fixed::juiced`): the artisan and what was used depend only on how many
//! taps were made and how many had each juice. A piece bailed out of is left for good.
//! Plays are scored with `value` as a control variate: each step's realized change of it is
//! swapped for its mean. Unbiased for any policy, and nearly free of luck.
use crate::cp::PIECES;
use crate::policy::{payload_at, solved};
use crate::{FINISH, State, World};
use ahash::AHashMap;
use hf_core::constants::RATE_SCALE;
use hf_core::constants::juice_info::JuiceInfo;
use hf_core::eval::common::mix_hash;
use hf_core::honing_utils::materials::NUM_BASE_MATS;
use hf_core::honing_utils::update_normal::{Tap, chance};
use hf_core::ui::gold_dist::{add_outcome, live_rows};
use hf_core::upgrade::Upgrade;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::sync::{Arc, Mutex};

const GRID: usize = 1025;
/// order among steps the plan values can't tell apart
const ORDER: [usize; PIECES] = [6, 5, 4, 0, 1, 2, 3];

/// What an upgrade uses and how likely it is to succeed, by taps made (index 0: one tap).
#[derive(Default)]
pub struct Outcomes {
    pub p: Vec<f64>,
    /// use of each curved row, by outcome
    pub(crate) used: Vec<Vec<f64>>,
    /// gold of the rows at one price, by outcome
    pub(crate) flat: Vec<f64>,
    /// juice by tap: bit k is the level's k-th juice
    pub juice: Vec<u8>,
}

const NONE: u32 = u32::MAX;

/// an upgrade after `taps` failed taps, `juiced` of them with each juice
pub(crate) struct Node {
    pub taps: usize,
    pub juiced: [usize; 2],
    /// MAX where only a certain tap leads
    artisan: i64,
    /// the node after one more tap, by juice used on it
    to: [u32; 4],
}

/// every way through one upgrade, its nodes in order of taps
pub(crate) struct Ladder {
    tap: Tap,
    pub nodes: Vec<Node>,
    pub rates: [i64; 2],
    /// (use of each curved row, gold of the others)
    pub unlock: (Vec<f64>, f64),
    pub cost: (Vec<f64>, f64),
    pub juice: [(Vec<f64>, f64); 2],
}

impl Ladder {
    /// `only`: just the path of one juice list
    fn grow(&mut self, only: Option<&[u8]>) {
        let node = |taps, juiced, artisan| Node {
            taps,
            juiced,
            artisan,
            to: [NONE; 4],
        };
        self.nodes = vec![node(0, [0; 2], 0)];
        let mut at: AHashMap<(usize, [usize; 2]), u32> = AHashMap::new();
        let mut i = 0;
        while i < self.nodes.len() {
            let (taps, juiced, artisan) = {
                let n = &self.nodes[i];
                (n.taps, n.juiced, n.artisan)
            };
            let full = self.tap.full(artisan);
            for mask in 0..4u8 {
                let real = (0..2).all(|k| mask >> k & 1 == 0 || self.rates[k] > 0);
                let wanted = only.is_none_or(|j| j[taps.min(j.len() - 1)] == mask);
                if artisan == i64::MAX || !real || (full && mask > 0) || (!full && !wanted) {
                    continue;
                }
                let n = std::array::from_fn(|k| juiced[k] + (mask >> k & 1) as usize);
                let next = *at.entry((taps + 1, n)).or_insert(self.nodes.len() as u32);
                if next as usize == self.nodes.len() {
                    self.nodes.push(node(taps + 1, n, i64::MAX));
                }
                let rate = self.rate(taps, mask);
                if !full && rate < RATE_SCALE {
                    self.nodes[next as usize].artisan = self.tap.step(artisan, rate);
                }
                self.nodes[i].to[mask as usize] = next;
            }
            i += 1;
        }
    }

    /// the same upgrade on one juice list only
    pub fn path(&self, juice: &[u8]) -> Ladder {
        let mut out = Ladder {
            nodes: vec![],
            unlock: self.unlock.clone(),
            cost: self.cost.clone(),
            juice: self.juice.clone(),
            ..*self
        };
        out.grow(Some(juice));
        out
    }

    fn rate(&self, taps: usize, mask: u8) -> i64 {
        let extra = (0..2).map(|k| (mask >> k & 1) as i64 * self.rates[k]).sum();
        self.tap.rate(taps, extra)
    }

    /// (juice, chance, node after) of every tap open at a node
    pub fn taps(&self, i: usize) -> impl Iterator<Item = (u8, f64, usize)> {
        let n = &self.nodes[i];
        (0..4u8)
            .filter(|&m| n.to[m as usize] != NONE)
            .map(move |m| {
                let full = self.tap.full(n.artisan);
                let p = if full {
                    1.0
                } else {
                    chance(self.rate(n.taps, m))
                };
                (m, p, n.to[m as usize] as usize)
            })
    }

    /// what a node has used
    pub fn used(&self, i: usize) -> (Vec<f64>, f64) {
        let n = &self.nodes[i];
        if n.taps == 0 {
            return (vec![0.0; self.cost.0.len()], 0.0);
        }
        let (mut used, mut flat) = self.unlock.clone();
        for (m, times) in [
            (&self.cost, n.taps),
            (&self.juice[0], n.juiced[0]),
            (&self.juice[1], n.juiced[1]),
        ] {
            flat += m.1 * times as f64;
            for (a, b) in used.iter_mut().zip(&m.0) {
                *a += b * times as f64;
            }
        }
        (used, flat)
    }

    /// the outcomes of one tap choice per node
    fn follow(&self, pick: &[u8]) -> Outcomes {
        self.walk(|i| pick[i]).0
    }

    /// the outcomes of a juice list, without the juices this upgrade has no use for; and the node
    /// after each tap
    pub fn list(&self, juice: &[u8]) -> (Outcomes, Vec<usize>) {
        self.walk(|i| {
            let wanted = juice.get(self.nodes[i].taps).copied().unwrap_or(0);
            let open = |m: u8| self.nodes[i].to[m as usize] != NONE;
            [wanted, wanted & 1, wanted & 2, 0]
                .into_iter()
                .find(|&m| open(m))
                .unwrap()
        })
    }

    pub fn walk(&self, pick: impl Fn(usize) -> u8) -> (Outcomes, Vec<usize>) {
        let mut o = Outcomes::default();
        let mut nodes = vec![];
        let (mut i, mut left) = (0, 1.0);
        loop {
            let (mask, p, to) = self.taps(i).find(|t| t.0 == pick(i)).unwrap();
            nodes.push(to);
            let (used, flat) = self.used(to);
            o.p.push(left * p);
            o.used.push(used);
            o.flat.push(flat);
            o.juice.push(mask);
            left *= 1.0 - p;
            if p == 1.0 {
                return (o, nodes);
            }
            i = to;
        }
    }

    /// The best tap at every node, whether it is better to bail out there (`bail`, if given), and
    /// the value from the start, given what each node is worth done and bailed out of.
    pub fn choose(&self, win: &[f64], bail: Option<&[f64]>) -> (Vec<u8>, Vec<bool>, f64) {
        let n = self.nodes.len();
        let (mut on, mut pick, mut stop) = (vec![0.0; n], vec![0u8; n], vec![false; n]);
        for i in (0..n).rev() {
            let mut best = f64::NEG_INFINITY;
            for (mask, chance, to) in self.taps(i) {
                let x = chance * win[to] + (1.0 - chance) * on[to];
                if x > best + 1e-12 {
                    (best, pick[i]) = (x, mask);
                }
            }
            if let Some(bail) = bail
                && i > 0
                && best > f64::NEG_INFINITY
                && bail[i] > best + 1e-12
            {
                (best, stop[i]) = (bail[i], true);
            }
            // a node only a certain tap leads to is never gone on from
            on[i] = if best.is_finite() { best } else { 0.0 };
        }
        (pick, stop, on[0])
    }

    /// taps made before stopping, on the way `choose` goes
    pub fn cap(&self, juice: &[u8], stop: &[bool]) -> usize {
        let mut i = 0;
        for &mask in juice {
            if stop[i] {
                return self.nodes[i].taps;
            }
            i = self.nodes[i].to[mask as usize] as usize;
        }
        juice.len()
    }
}

/// expected gold of one curved row, for every (levels done, goal) and amount used so far
pub(crate) struct Row {
    /// the last band's start: past it every unit costs `price`
    pub last: f64,
    pub price: f64,
    /// [done][grid][plan]
    table: Vec<Vec<f32>>,
    /// mean further use, [done][plan]
    mean: Vec<Vec<f64>>,
    pub bands: Vec<(f64, f64)>,
}

#[derive(Clone)]
pub struct Fixed {
    pub g: f64,
    /// in reach, with their juice
    pub upgrades: Vec<Upgrade>,
    pub start: [usize; PIECES],
    sizes: [usize; PIECES],
    pub(crate) strides: [usize; PIECES],
    /// levels done per piece, by index
    pub(crate) boxes: Vec<[usize; PIECES]>,
    /// %CP over the start
    pub(crate) gain: Vec<f64>,
    /// whole plans: (goal, juice set). The first are every goal in order on set 0
    pub(crate) plans: Vec<(usize, usize)>,
    /// juice solved beforehand, [set][piece][levels done]; set 0 for everything in reach
    pub(crate) sets: Vec<Vec<Vec<Arc<Outcomes>>>>,
    /// [piece][levels done], the different juice lists in `sets`
    menu: Vec<Vec<Vec<Arc<Outcomes>>>>,
    pub(crate) ladders: Arc<Vec<Vec<Ladder>>>,
    /// rows whose price changes with use
    pub(crate) curved: Vec<usize>,
    /// where gold is among them, or their number: with the flat rows
    pub(crate) gold: usize,
    info: JuiceInfo,
    pub(crate) rows: Arc<Vec<Row>>,
    /// mean gold of the flat rows, [done][plan]
    flat: Arc<Vec<Vec<f64>>>,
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
    /// index in `plans`; below `size()` it is the goal itself
    pub plan: usize,
    pub value: f64,
}

impl Fixed {
    /// taps before the best fixed plan no longer finishes piece p's upgrade, asked after every tap
    fn patience(&self, s: &At, p: usize, o: &Outcomes) -> usize {
        let n = o.p.len();
        let mut buf = Vec::new();
        // per plan, the value of going on from after each failed tap, times its chance
        let mut on = vec![0.0; self.plans.len()];
        let (mut left, mut cap) = (0.0, n);
        for i in (1..n).rev() {
            self.values(&self.apply(s, p, o, i), &mut buf);
            for (on, b) in on.iter_mut().zip(&buf) {
                *on += o.p[i] * b;
            }
            left += o.p[i];
            let go = on.iter().fold(f64::NEG_INFINITY, |a, &b| a.max(b));
            if left > 0.0 && left * self.best(&self.bail(s, p, o, i), &mut buf).value > go + 1e-12 {
                cap = i;
            }
        }
        cap
    }

    /// the same world at another G; juice solves and tables don't depend on it
    pub fn with_g(&self, g: f64) -> Fixed {
        Fixed { g, ..self.clone() }
    }

    /// The optimum: any piece at any tap, pieces resumable, every state solved; juice free, or as
    /// in set 0. None when there are more than `most` states.
    pub fn optimum(&self, free: bool, most: usize) -> Option<f64> {
        self.optimum_by(free, most, |pct, gold| pct - gold / self.g)
    }

    /// the optimum where a play ends worth `end` of its %CP and gold
    pub fn optimum_by(
        &self,
        free: bool,
        most: usize,
        end: impl Fn(f64, f64) -> f64,
    ) -> Option<f64> {
        let ups: Vec<(usize, usize)> = (0..PIECES)
            .flat_map(|p| (0..self.ladders[p].len()).map(move |l| (p, l)))
            .collect();
        let locked: Vec<Ladder> = (ups.iter())
            .map(|&(p, l)| self.ladders[p][l].path(&self.sets[0][p][l].juice))
            .collect();
        let ls: Vec<&Ladder> = (ups.iter().zip(&locked))
            .map(|(&(p, l), path)| if free { &self.ladders[p][l] } else { path })
            .collect();
        // an upgrade is at node x, not done (x) or done (n + x)
        let mut strides = vec![1usize];
        for l in &ls {
            strides.push(strides.last().unwrap().checked_mul(2 * l.nodes.len())?);
        }
        let total = strides.pop().unwrap();
        if total > most {
            return None;
        }
        let uses: Vec<Vec<(Vec<f64>, f64)>> = (ls.iter())
            .map(|l| (0..l.nodes.len()).map(|i| l.used(i)).collect())
            .collect();
        let taps: Vec<Vec<Vec<(u8, f64, usize)>>> = (ls.iter())
            .map(|l| (0..l.nodes.len()).map(|i| l.taps(i).collect()).collect())
            .collect();
        let mut v = vec![0f32; total];
        let mut used = vec![0.0; self.rows.len()];
        let mut at = vec![(0, false); ups.len()];
        for i in (0..total).rev() {
            for k in 0..ups.len() {
                let n = ls[k].nodes.len();
                let x = i / strides[k] % (2 * n);
                at[k] = (x % n, x >= n);
            }
            let open = |k: usize| ups[k].1 == 0 || at[k - 1].1;
            if (0..ups.len()).any(|k| (at[k].0 > 0 || at[k].1) && !open(k)) {
                continue;
            }
            let (mut flat, mut done) = (0.0, 0);
            used.fill(0.0);
            for k in 0..ups.len() {
                let (u, f) = &uses[k][at[k].0];
                done += at[k].1 as usize * self.strides[ups[k].0];
                flat += f;
                for (a, b) in used.iter_mut().zip(u) {
                    *a += b;
                }
            }
            let gold: f64 = (self.rows.iter().zip(&used))
                .map(|(r, &u)| cost(u, &r.bands))
                .sum();
            let mut best = end(self.gain[done], flat + gold);
            for k in 0..ups.len() {
                if at[k].1 || !open(k) {
                    continue;
                }
                for &(_, p, to) in &taps[k][at[k].0] {
                    let next = i + strides[k] * (to - at[k].0);
                    let win = v[next + strides[k] * ls[k].nodes.len()] as f64;
                    best = best.max(p * win + (1.0 - p) * v[next] as f64);
                }
            }
            v[i] = best as f32;
        }
        Some(v[0] as f64)
    }

    /// Juice solved for everything in reach; also for each goal alone (`goals`), and for everything
    /// with a share of the stock gone already (`gone`).
    pub fn new(world: &World, top: [usize; PIECES], goals: bool, gone: &[f64]) -> Fixed {
        let s0 = world.start();
        let start = s0.levels;
        let first = solved(payload_at(world, &s0, &top, 0.0));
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
        let curved: Vec<usize> = (0..world.rows())
            .filter(|&r| world.bands[r].len() > 1)
            .collect();
        let mut out = Fixed {
            g: world.g,
            info: first.prep_output.juice_info.clone(),
            upgrades: first.upgrade_arr,
            start,
            sizes,
            strides,
            boxes,
            gain,
            plans: (0..n).map(|b| (b, 0)).collect(),
            sets: vec![],
            menu: vec![],
            ladders: Arc::default(),
            // the other rows fold into gold
            gold: (curved.iter().position(|&r| r == world.gold_row)).unwrap_or(curved.len()),
            curved,
            rows: Arc::default(),
            flat: Arc::default(),
        };
        let ladders = (0..PIECES)
            .map(|p| {
                (start[p]..top[p])
                    .map(|l| out.ladder(world, upgrade(&out.upgrades, p, l)))
                    .collect()
            })
            .collect();
        out.ladders = Arc::new(ladders);
        out.add_set(world, &out.upgrades.clone(), &top, 0..0);
        if goals {
            for b in 1..n - 1 {
                let goal = out.levels(b);
                let ups = solved(payload_at(world, &s0, &goal, 0.0)).upgrade_arr;
                out.add_set(world, &ups, &goal, b..b + 1);
            }
        }
        for share in gone {
            let used = world.bands.iter().map(|b| b.last().unwrap().0 * share);
            let s = State {
                used: used.collect(),
                ..s0.clone()
            };
            let ups = solved(payload_at(world, &s, &top, 0.0)).upgrade_arr;
            out.add_set(world, &ups, &top, 1..n);
        }
        out.menu = (0..PIECES)
            .map(|p| (0..sizes[p] - 1).map(|l| out.lists(p, l)).collect())
            .collect();
        out.flat = Arc::new(out.means(|o, i| o.flat[i]));
        let rows = (out.curved.iter().enumerate())
            .map(|(k, &r)| out.tabulate(k, world.bands[r].clone()))
            .collect();
        out.rows = Arc::new(rows);
        out
    }

    /// another juice set, with a plan for each of `goals` where it differs from set 0
    fn add_set(
        &mut self,
        world: &World,
        ups: &[Upgrade],
        top: &[usize; PIECES],
        goals: std::ops::Range<usize>,
    ) {
        let set: Vec<Vec<Arc<Outcomes>>> = (0..PIECES)
            .map(|p| {
                (self.start[p]..top[p])
                    .map(|l| Arc::new(self.outcomes(world, upgrade(ups, p, l))))
                    .collect()
            })
            .collect();
        for b in goals {
            let same = (0..PIECES).all(|p| {
                (0..self.boxes[b][p]).all(|l| set[p][l].juice == self.sets[0][p][l].juice)
            });
            if !same {
                self.plans.push((b, self.sets.len()));
            }
        }
        self.sets.push(set);
    }

    /// the different juice lists the sets have for an upgrade
    fn lists(&self, p: usize, l: usize) -> Vec<Arc<Outcomes>> {
        let mut seen: Vec<Arc<Outcomes>> = vec![];
        for o in self.sets.iter().filter_map(|s| s[p].get(l)) {
            if seen.iter().all(|x| x.juice != o.juice) {
                seen.push(o.clone());
            }
        }
        seen
    }

    /// an amount of every row as (curved rows, gold of the others)
    fn split(&self, world: &World, used: &[f64]) -> (Vec<f64>, f64) {
        let others = (0..world.rows()).filter(|r| !self.curved.contains(r));
        (
            self.curved.iter().map(|&r| used[r]).collect(),
            others.map(|r| used[r] * world.bands[r][0].1).sum(),
        )
    }

    /// an upgrade with its juice, as the optimizer's evaluator has it
    pub(crate) fn outcomes(&self, world: &World, u: &Upgrade) -> Outcomes {
        let live = live_rows(u);
        let ids = &self.info.normal_uindex_to_id[u.piece_type_usize][u.upgrade_index];
        let mut out = Outcomes::default();
        let end = u.normal_dist.iter().rposition(|&p| p > 0.0).unwrap();
        assert!(u.normal_dist[0] == 0.0);
        for (taps, &prob) in u.normal_dist.iter().enumerate().take(end + 1).skip(1) {
            let mut used = vec![0.0; world.rows()];
            add_outcome(u, &live, (taps, 0, 0), &mut used);
            let (used, flat) = self.split(world, &used);
            out.p.push(prob);
            out.used.push(used);
            out.flat.push(flat);
            // the last tap is certain, so never juiced
            let on =
                |id: &usize| taps < end && u.state.get(taps - 1).is_some_and(|s| s.contains(id));
            out.juice
                .push((0..ids.len()).map(|k| (on(&ids[k]) as u8) << k).sum());
        }
        let total: f64 = out.p.iter().sum();
        out.p.iter_mut().for_each(|p| *p /= total);
        out
    }

    fn ladder(&self, world: &World, u: &Upgrade) -> Ladder {
        assert!(u.start_artisan == 0 && u.starting_num_taps == 0 && !u.unlocked);
        let ids = &self.info.normal_uindex_to_id[u.piece_type_usize][u.upgrade_index];
        assert!(ids.len() <= 2);
        let juice = |k: usize| {
            let &id = ids.get(k)?;
            Some((
                id,
                self.info.access(id, u.piece_type_usize, u.upgrade_index),
            ))
        };
        let base = |m: &[f64]| {
            let mut used = vec![0.0; world.rows()];
            used[..NUM_BASE_MATS].copy_from_slice(&m[..NUM_BASE_MATS]);
            self.split(world, &used)
        };
        let mut out = Ladder {
            tap: u.tap,
            nodes: vec![],
            rates: std::array::from_fn(|k| juice(k).map_or(0, |j| j.1.normal_rate)),
            unlock: base(&u.unlock_costs),
            cost: base(&u.costs),
            juice: std::array::from_fn(|k| {
                let mut used = vec![0.0; world.rows()];
                if let Some((id, j)) = juice(k) {
                    used[NUM_BASE_MATS + id] = j.normal_amt_used as f64;
                }
                self.split(world, &used)
            }),
        };
        out.grow(None);
        out
    }

    /// an upgrade on a juice list, its distribution and cost supports ready to play
    pub fn with_juice(&self, piece: usize, level: usize, juice: &[u8]) -> Upgrade {
        let mut u = upgrade(&self.upgrades, piece, level).clone();
        let ids = &self.info.normal_uindex_to_id[u.piece_type_usize][level];
        for (t, state) in u.state.payload.iter_mut().enumerate() {
            let mask = juice.get(t).copied().unwrap_or(0);
            *state = (0..ids.len())
                .filter(|k| mask >> k & 1 == 1)
                .map(|k| ids[k])
                .collect();
        }
        u.state.update_hash();
        u.update_dist_normal(&self.info);
        u.update_support_normal(&self.info);
        u
    }

    /// a framework state as this world has it
    pub fn at(&self, world: &World, s: &State) -> At {
        let (used, flat) = self.split(world, &s.used);
        At {
            done: (0..PIECES)
                .map(|p| (s.levels[p] - self.start[p]) * self.strides[p])
                .sum(),
            dropped: s.dropped,
            used,
            flat,
        }
    }

    /// the best fixed plan's value from a framework state, honing only
    pub fn worth(&self, world: &World, s: &State) -> f64 {
        self.best(&self.at(world, s), &mut Vec::new()).value
    }

    /// largest relative difference between a step from the start and the optimizer's evaluator on
    /// its juice list
    pub fn check(&self, world: &World, step: &Step) -> f64 {
        let u = self.with_juice(step.piece, self.start[step.piece], &step.how.juice);
        let (a, b) = (self.outcomes(world, &u), &*step.how);
        assert_eq!(a.juice, b.juice);
        let near = |x: &[f64], y: &[f64]| {
            let d = x
                .iter()
                .zip(y)
                .map(|(x, y)| (x - y).abs() / (1.0 + y.abs()));
            d.fold(0.0, f64::max)
        };
        let rows = a.used.iter().zip(&b.used).map(|(x, y)| near(x, y));
        rows.fold(near(&a.p, &b.p).max(near(&a.flat, &b.flat)), f64::max)
    }

    /// largest difference between `capped` on set 0's juice and the same pass over its ladder path
    pub fn check_pass(&self, s: &At) -> f64 {
        let mut buf = Vec::new();
        let mut off = 0.0f64;
        for p in self.open(s) {
            let l = self.boxes[s.done][p];
            let o = &self.sets[0][p][l];
            let (cap, q) = self.capped(s, p, o, &mut |t| self.best(t, &mut buf).value);
            let path = self.ladders[p][l].path(&o.juice);
            let (step, r) = self.pass(&path, s, p, true, &mut |t| self.best(t, &mut buf).value);
            assert_eq!((cap, &o.juice), (step.cap, &step.how.juice));
            off = off.max((q - r).abs());
        }
        off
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

    /// mean of an outcome's amount summed over the upgrades from every state to every plan's goal
    fn means(&self, f: impl Fn(&Outcomes, usize) -> f64) -> Vec<Vec<f64>> {
        let mean = |o: &Arc<Outcomes>| -> f64 { (0..o.p.len()).map(|i| o.p[i] * f(o, i)).sum() };
        let each: Vec<Vec<Vec<f64>>> = (self.sets.iter())
            .map(|set| set.iter().map(|s| s.iter().map(mean).collect()).collect())
            .collect();
        (self.boxes.iter())
            .map(|a| {
                (self.plans.iter())
                    .map(|&(b, set)| {
                        (0..PIECES)
                            .flat_map(|p| (a[p]..self.boxes[b][p].max(a[p])).map(move |l| (p, l)))
                            .map(|(p, l)| each[set][p][l])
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
        // f[a][b]: expected cost by amount used, going from a to plan b's goal
        let mut f: Vec<Vec<Vec<f64>>> = vec![vec![vec![]; self.plans.len()]; n];
        for a in (0..n).rev() {
            for (b, &(goal, set)) in self.plans.iter().enumerate() {
                if !self.reaches(a, goal) {
                    continue;
                }
                f[a][b] = match self.first(a, goal) {
                    None => (0..GRID).map(|i| cost(at(i))).collect(),
                    Some(p) => {
                        let o = &self.sets[set][p][self.boxes[a][p]];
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

    /// expected final score of following each plan to its end (unreachable ones: −∞)
    pub fn values(&self, s: &At, out: &mut Vec<f64>) {
        let n = self.plans.len();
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
            let goal = self.plans[b].0;
            out[b] = if self.reaches(s.done, goal) && self.allowed(s, goal) {
                self.gain[goal] - out[b] / self.g
            } else {
                f64::NEG_INFINITY
            };
        }
    }

    pub fn best(&self, s: &At, buf: &mut Vec<f64>) -> Best {
        self.values(s, buf);
        let mut plan = s.done;
        for b in 0..buf.len() {
            if buf[b] > buf[plan] + 1e-9 {
                plan = b;
            }
        }
        Best {
            plan,
            value: buf[plan],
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

    /// piece p's next upgrade done at tap i + 1
    fn apply(&self, s: &At, p: usize, o: &Outcomes, i: usize) -> At {
        At {
            done: s.done + self.strides[p],
            dropped: s.dropped,
            used: s.used.iter().zip(&o.used[i]).map(|(a, b)| a + b).collect(),
            flat: s.flat + o.flat[i],
        }
    }

    /// piece p bailed out of after `taps` failed taps
    fn bail(&self, s: &At, p: usize, o: &Outcomes, taps: usize) -> At {
        At {
            done: s.done,
            dropped: s.dropped | 1 << p,
            ..self.apply(s, p, o, taps - 1)
        }
    }

    /// mean of `v` over the ways a step can end
    pub fn after(&self, s: &At, step: &Step, v: &mut dyn FnMut(&At) -> f64) -> f64 {
        let o = &*step.how;
        let n = step.cap.min(o.p.len());
        let mut left = 1.0;
        let mut out = 0.0;
        for i in 0..n {
            out += o.p[i] * v(&self.apply(s, step.piece, o, i));
            left -= o.p[i];
        }
        if n < o.p.len() {
            out += left * v(&self.bail(s, step.piece, o, n));
        }
        out
    }

    /// the best tap cap for piece p's next upgrade on one juice list, and the mean of `v` under it
    pub fn capped(
        &self,
        s: &At,
        p: usize,
        o: &Outcomes,
        v: &mut dyn FnMut(&At) -> f64,
    ) -> (usize, f64) {
        let n = o.p.len();
        // value from before each tap times the chance of getting there, last first
        let (mut on, mut left, mut cap) = (0.0, 0.0, n);
        for i in (0..n).rev() {
            if i + 1 < n {
                let bail = left * v(&self.bail(s, p, o, i + 1));
                if bail > on + 1e-12 {
                    (on, cap) = (bail, i + 1);
                }
            }
            on += o.p[i] * v(&self.apply(s, p, o, i));
            left += o.p[i];
        }
        (cap, on)
    }

    /// The best juice list for piece p's next upgrade, with the best tap cap (`caps`) or finishing
    /// it, and the mean of `v` under them.
    pub fn juiced(
        &self,
        s: &At,
        p: usize,
        caps: bool,
        v: &mut dyn FnMut(&At) -> f64,
    ) -> (Step, f64) {
        self.pass(&self.ladders[p][self.boxes[s.done][p]], s, p, caps, v)
    }

    /// one pass back over every node
    fn pass(
        &self,
        l: &Ladder,
        s: &At,
        p: usize,
        caps: bool,
        v: &mut dyn FnMut(&At) -> f64,
    ) -> (Step, f64) {
        let n = l.nodes.len();
        let (mut win, mut bail) = (vec![0.0; n], vec![0.0; n]);
        for i in 1..n {
            let (used, flat) = l.used(i);
            let mut at = At {
                done: s.done + self.strides[p],
                dropped: s.dropped,
                used: s.used.iter().zip(&used).map(|(a, b)| a + b).collect(),
                flat: s.flat + flat,
            };
            win[i] = v(&at);
            if caps && l.taps(i).next().is_some() {
                (at.done, at.dropped) = (s.done, s.dropped | 1 << p);
                bail[i] = v(&at);
            }
        }
        let (pick, stop, value) = l.choose(&win, caps.then_some(&bail[..]));
        let how = Arc::new(l.follow(&pick));
        let cap = l.cap(&how.juice, &stop);
        (Step { piece: p, cap, how }, value)
    }

    /// Whole-plan features of a state, in %CP, that the best fixed plan's value leaves out:
    /// the best plan's loss to the curve of its costs, and the market value lost on owned stock it would leave
    /// unused (none once nothing is open).
    pub fn features(&self, s: &At, plan: usize) -> [f64; 2] {
        let (mut curve, mut left) = (0.0, 0.0);
        for (r, &u) in self.rows.iter().zip(&s.used) {
            let m = r.mean[s.done][plan];
            let n = self.plans.len();
            let x = (u / r.last).min(1.0) * (GRID - 1) as f64;
            let i = (x as usize).min(GRID - 2);
            let w = x - i as f64;
            let t = &r.table[s.done];
            let (lo, hi) = (t[i * n + plan] as f64, t[(i + 1) * n + plan] as f64);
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

fn upgrade(ups: &[Upgrade], p: usize, level: usize) -> &Upgrade {
    ups.iter()
        .find(|u| u.piece_index == p && u.upgrade_index == level)
        .unwrap()
}

/// gold value of having used this much
pub(crate) fn cost(u: f64, bands: &[(f64, f64)]) -> f64 {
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

/// The next upgrade of a piece, its juice by tap, for at most `cap` taps.
#[derive(Clone)]
pub struct Step {
    pub piece: usize,
    pub cap: usize,
    pub how: Arc<Outcomes>,
}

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
    /// `Ahead` with the best juice for each step, and the best tap cap (true) or finishing it
    Juiced(bool),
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
            let [c, l] = f.features(s, best.plan);
            v += curve * c + left * l;
        }
        v
    }
}

/// best step and its value, stopping included; juice from the sets
fn choose(f: &Fixed, s: &At, caps: bool, v: &mut dyn FnMut(&At) -> f64) -> (Option<Step>, f64) {
    let mut best = (None, f.score(s));
    for piece in f.open(s) {
        for how in &f.menu[piece][f.boxes[s.done][piece]] {
            let how = how.clone();
            let (cap, q) = if caps {
                f.capped(s, piece, &how, v)
            } else {
                let cap = FINISH;
                let how = how.clone();
                (FINISH, f.after(s, &Step { piece, cap, how }, v))
            };
            if q > best.1 + 1e-9 {
                best = (Some(Step { piece, cap, how }), q);
            }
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
                let (goal, set) = f.plans[f.best(s, buf).plan];
                let piece = f.first(s.done, goal)?;
                let how = f.sets[set][piece][f.boxes[s.done][piece]].clone();
                let cap = match self {
                    Player::FirstTaps => f.patience(s, piece, &how),
                    _ => FINISH,
                };
                Some(Step { piece, cap, how })
            }
            Player::Ahead(e) => choose(f, s, false, &mut |t| e.value(f, t, buf)).0,
            Player::Capped(e) => choose(f, s, true, &mut |t| e.value(f, t, buf)).0,
            Player::Deeper => two(false),
            Player::CappedDeeper => two(true),
            Player::Juiced(caps) => {
                let mut best = (None, f.score(s));
                for piece in f.open(s) {
                    let (step, q) = f.juiced(s, piece, *caps, &mut |t| f.best(t, buf).value);
                    if q > best.1 + 1e-9 {
                        best = (Some(step), q);
                    }
                }
                best.0
            }
        }
    }
}

/// one player's steps in one world, by state
#[derive(Default)]
pub struct Cache(Mutex<AHashMap<u64, Option<Step>>>);

impl Cache {
    pub fn next(&self, f: &Fixed, player: &Player, s: &At, buf: &mut Vec<f64>) -> Option<Step> {
        let mut key = mix_hash(s.done as u64, s.dropped as u64);
        for x in s.used.iter().chain([&s.flat]) {
            key = mix_hash(key, x.to_bits());
        }
        if let Some(step) = self.0.lock().unwrap().get(&key) {
            return step.clone();
        }
        let step = player.next(f, s, buf);
        self.0.lock().unwrap().insert(key, step.clone());
        step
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
pub fn play(f: &Fixed, player: &Player, cache: &Cache, seed: u64, index: u64) -> Play {
    let mut buf = Vec::new();
    let mut s = f.begin();
    let mut luck = 0.0;
    let mut bails = 0;
    while let Some(step) = cache.next(f, player, &s, &mut buf) {
        let p = step.piece;
        let level = f.boxes[s.done][p];
        let u: f64 =
            SmallRng::seed_from_u64(mix_hash(mix_hash(seed, index), (p * 64 + level) as u64))
                .random();
        let o = &*step.how;
        let mut cum = 0.0;
        let i = o.p.iter().position(|q| {
            cum += q;
            u < cum
        });
        let i = i.unwrap_or(o.p.len() - 1);
        let next = if i < step.cap {
            f.apply(&s, p, o, i)
        } else {
            bails += 1;
            f.bail(&s, p, o, step.cap)
        };
        luck +=
            f.best(&next, &mut buf).value - f.after(&s, &step, &mut |t| f.best(t, &mut buf).value);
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
