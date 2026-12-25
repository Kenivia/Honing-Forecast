//! How much a frozen honing plan loses against the exact adaptive policy, for "maximise mean CP
//! within a gold budget" (research/experiments/combat power/README.md, "Frozen plan loss").
//! arg: input JSON {cases: [Case]} from prep.py; prints one JSON line per case.
//! Costs are market gold rounded to `unit`; nothing is owned, no special leaps.
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::time::Instant;

const SCALE: i64 = 100_000;

#[derive(Deserialize, Clone)]
struct UpgradeIn {
    base: i64,
    bonus: i64,
    bonus_max: i64,
    threshold: i64,
    tap_gold: f64,
    unlock_gold: f64,
    /// (rate out of SCALE, gold per tap)
    juices: Vec<(i64, f64)>,
    start_artisan: i64,
    start_taps: usize,
}

#[derive(Deserialize)]
struct PieceIn {
    name: String,
    upgrades: Vec<UpgradeIn>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    unit: f64,
    budget_fracs: Vec<f64>,
    pieces: Vec<PieceIn>,
    /// CP by level vector (levels done per piece), last piece fastest
    cp: Vec<f64>,
    modes: Vec<String>,
    order_limit: usize,
    #[serde(default)]
    top_orders: Option<usize>,
}

#[derive(Deserialize)]
struct Input {
    cases: Vec<Case>,
}

#[derive(Clone, Copy)]
struct UAct {
    p: f64,
    cost: u32,
    fail: Option<u32>,
    mask: u8,
}

/// One upgrade's taps: states are (failed taps capped where the bonus stops, artisan); 0 is the start.
struct Upgrade {
    acts: Vec<Vec<UAct>>,
}

impl Upgrade {
    fn new(u: &UpgradeIn, unit: f64) -> Upgrade {
        let steps = if u.bonus > 0 {
            ((u.bonus_max + u.bonus - 1) / u.bonus) as usize
        } else {
            0
        };
        let full = (steps, u.threshold);
        let canon = |k: usize, a: i64| {
            if a >= u.threshold {
                full
            } else {
                (k.min(steps), a)
            }
        };
        let mut index: HashMap<(usize, i64), u32> = HashMap::new();
        let mut states = vec![canon(u.start_taps, u.start_artisan)];
        index.insert(states[0], 0);
        let mut acts = Vec::new();
        let mut i = 0;
        while i < states.len() {
            let (k, a) = states[i];
            let masks: Vec<u8> = if a >= u.threshold {
                vec![0]
            } else {
                (0..1u8 << u.juices.len()).collect()
            };
            let mut list = Vec::new();
            for mask in masks {
                let (mut rate, mut gold) = if a >= u.threshold {
                    (SCALE, u.tap_gold)
                } else {
                    (u.base + (u.bonus * k as i64).min(u.bonus_max), u.tap_gold)
                };
                for (j, &(jr, jg)) in u.juices.iter().enumerate() {
                    if mask >> j & 1 == 1 {
                        rate += jr;
                        gold += jg;
                    }
                }
                rate = rate.min(SCALE);
                if i == 0 {
                    gold += u.unlock_gold;
                }
                let fail = if rate >= SCALE {
                    None
                } else {
                    let next = canon(k + 1, a + rate);
                    let n = states.len() as u32;
                    Some(*index.entry(next).or_insert_with(|| {
                        states.push(next);
                        n
                    }))
                };
                list.push(UAct {
                    p: rate as f64 / SCALE as f64,
                    cost: ((gold / unit).round() as u32).max(1),
                    fail,
                    mask,
                });
            }
            acts.push(list);
            i += 1;
        }
        Upgrade { acts }
    }

    /// the frozen plan's single action at state w and tap k
    fn act(&self, w: u32, mask: u8) -> UAct {
        let list = &self.acts[w as usize];
        *list.iter().find(|a| a.mask == mask).unwrap_or(&list[0])
    }

    /// (cumulative cost, chance) of succeeding on each tap under a plan
    fn dist(&self, plan: &[u8]) -> Vec<(u32, f64)> {
        let (mut w, mut c, mut surv, mut k) = (0u32, 0u32, 1.0, 0);
        let mut out = Vec::new();
        loop {
            let a = self.act(w, *plan.get(k).unwrap_or(&0));
            c += a.cost;
            out.push((c, surv * a.p));
            surv *= 1.0 - a.p;
            match a.fail {
                Some(f) => w = f,
                None => return out,
            }
            k += 1;
        }
    }

    /// the plan of least mean cost and that cost
    fn mean_plan(&self) -> (Vec<u8>, f64) {
        let n = self.acts.len();
        let mut memo: Vec<Option<(f64, u8)>> = vec![None; n];
        fn go(up: &Upgrade, w: usize, memo: &mut Vec<Option<(f64, u8)>>) -> f64 {
            if let Some((v, _)) = memo[w] {
                return v;
            }
            let mut best = (f64::INFINITY, 0);
            for a in &up.acts[w] {
                let rest = a.fail.map_or(0.0, |f| go(up, f as usize, memo));
                let v = a.cost as f64 + (1.0 - a.p) * rest;
                if v < best.0 - 1e-12 {
                    best = (v, a.mask);
                }
            }
            memo[w] = Some(best);
            best.0
        }
        let v = go(self, 0, &mut memo);
        let mut plan = Vec::new();
        let mut w = 0u32;
        loop {
            let mask = memo[w as usize].unwrap().1;
            plan.push(mask);
            match self.act(w, mask).fail {
                Some(f) => w = f,
                None => return (plan, v),
            }
        }
    }

    /// the plan maximising sum over taps of P(success there) * g(cumulative cost); exact
    fn best_response(&self, g: &[f64]) -> (f64, Vec<u8>) {
        let b = g.len() as u32 - 1;
        let mut memo: HashMap<(u32, u32), (f64, u8)> = HashMap::new();
        fn go(
            up: &Upgrade,
            g: &[f64],
            b: u32,
            w: u32,
            c: u32,
            memo: &mut HashMap<(u32, u32), (f64, u8)>,
        ) -> f64 {
            if let Some(&(v, _)) = memo.get(&(w, c)) {
                return v;
            }
            let mut best = (-1.0, 0u8);
            for a in &up.acts[w as usize] {
                let c2 = c + a.cost;
                let v = if c2 > b {
                    0.0
                } else {
                    a.p * g[c2 as usize]
                        + (1.0 - a.p) * a.fail.map_or(0.0, |f| go(up, g, b, f, c2, memo))
                };
                if v > best.0 + 1e-15 {
                    best = (v, a.mask);
                }
            }
            memo.insert((w, c), best);
            best.0
        }
        let v = go(self, g, b, 0, 0, &mut memo);
        let mut plan = Vec::new();
        let (mut w, mut c) = (0u32, 0u32);
        while let Some(&(_, mask)) = memo.get(&(w, c)) {
            plan.push(mask);
            let a = self.act(w, mask);
            c += a.cost;
            match a.fail {
                Some(f) if c <= b => w = f,
                _ => break,
            }
        }
        (v, plan)
    }

    fn chain(&self, plan: &[u8]) -> Upgrade {
        let mut acts = Vec::new();
        let (mut w, mut k) = (0u32, 0usize);
        loop {
            let a = self.act(w, *plan.get(k).unwrap_or(&0));
            let n = acts.len() as u32;
            acts.push(vec![UAct {
                fail: a.fail.map(|_| n + 1),
                ..a
            }]);
            match a.fail {
                Some(f) => w = f,
                None => return Upgrade { acts },
            }
            k += 1;
        }
    }
}

#[derive(Clone, Copy)]
struct Act {
    cost: u32,
    p: f32,
    succ: u32,
    fail: u32,
}

/// A budgeted MDP: V(b, s) = max(cp[s], max over affordable actions of the expected V(b - cost, .)).
struct Mdp {
    cp: Vec<f64>,
    off: Vec<u32>,
    acts: Vec<Act>,
    /// (from, to): `from` may move to `to` at no cost; `to` has no free move itself
    free: Vec<(u32, u32)>,
}

impl Mdp {
    fn new() -> Mdp {
        Mdp {
            cp: Vec::new(),
            off: vec![0],
            acts: Vec::new(),
            free: Vec::new(),
        }
    }
    fn push_state(&mut self, cp: f64, acts: &[Act]) {
        self.cp.push(cp);
        self.acts.extend_from_slice(acts);
        self.off.push(self.acts.len() as u32);
    }

    /// V(b, s0) for every b up to bmax; layers are kept as f32 gains over the lowest cp
    fn curve(&self, s0: usize, bmax: usize) -> Vec<f64> {
        let n = self.cp.len();
        let r = self.acts.iter().map(|a| a.cost as usize).max().unwrap_or(0) + 1;
        let base = self.cp.iter().cloned().fold(f64::INFINITY, f64::min);
        let mut ring = vec![0.0f32; r * n];
        let mut cur = vec![0.0f64; n];
        let mut out = Vec::with_capacity(bmax + 1);
        for b in 0..=bmax {
            {
                let ring = &ring;
                cur.par_chunks_mut(2048)
                    .enumerate()
                    .for_each(|(ci, chunk)| {
                        for (k, v) in chunk.iter_mut().enumerate() {
                            let s = ci * 2048 + k;
                            let mut best = self.cp[s] - base;
                            for a in &self.acts[self.off[s] as usize..self.off[s + 1] as usize] {
                                let c = a.cost as usize;
                                if c <= b {
                                    let l = &ring[((b - c) % r) * n..];
                                    let p = a.p as f64;
                                    let val = p * l[a.succ as usize] as f64
                                        + (1.0 - p) * l[a.fail as usize] as f64;
                                    if val > best {
                                        best = val;
                                    }
                                }
                            }
                            *v = best;
                        }
                    });
            }
            for &(from, to) in &self.free {
                cur[from as usize] = cur[from as usize].max(cur[to as usize]);
            }
            out.push(cur[s0] + base);
            for (x, &v) in ring[(b % r) * n..(b % r + 1) * n].iter_mut().zip(&cur) {
                *x = v as f32;
            }
        }
        out
    }
}

struct Problem {
    ups: Vec<Vec<Upgrade>>,
    cp: Vec<f64>,
    /// levels per piece
    n: Vec<usize>,
}

impl Problem {
    fn cp_index(&self, levels: &[usize]) -> usize {
        levels
            .iter()
            .zip(&self.n)
            .fold(0, |acc, (&l, &n)| acc * (n + 1) + l)
    }

    /// any piece, any time: the state is every piece's (level, tap state). V(b, start) for every b
    /// up to bmax; actions are read from the pieces' tables, so memory is the f32 ring only.
    fn full_curve(&self, bmax: usize) -> Vec<f64> {
        let np = self.n.len();
        // per piece, per local state (level, tap state; then done): (cost, p, succ, fail) locally
        let locs: Vec<Vec<(usize, Vec<(u32, f32, u32, u32)>)>> = (0..np)
            .map(|p| {
                let mut first = vec![0usize];
                for l in 0..self.n[p] {
                    first.push(first[l] + self.ups[p][l].acts.len());
                }
                let mut v: Vec<(usize, Vec<(u32, f32, u32, u32)>)> = Vec::new();
                for l in 0..self.n[p] {
                    for list in &self.ups[p][l].acts {
                        let acts = list
                            .iter()
                            .map(|a| {
                                let succ = first[l + 1] as u32;
                                (
                                    a.cost,
                                    a.p as f32,
                                    succ,
                                    a.fail.map_or(succ, |f| (first[l] + f as usize) as u32),
                                )
                            })
                            .collect();
                        v.push((l, acts));
                    }
                }
                v.push((self.n[p], Vec::new()));
                v
            })
            .collect();
        let mut stride = vec![1usize; np];
        for p in (0..np.saturating_sub(1)).rev() {
            stride[p] = stride[p + 1] * locs[p + 1].len();
        }
        let n = stride[0] * locs[0].len();
        let base = self.cp[0];
        let cpj: Vec<f32> = (0..n)
            .map(|s| {
                let lv: Vec<usize> = (0..np)
                    .map(|p| locs[p][s / stride[p] % locs[p].len()].0)
                    .collect();
                (self.cp[self.cp_index(&lv)] - base) as f32
            })
            .collect();
        let r = locs
            .iter()
            .flatten()
            .flat_map(|x| &x.1)
            .map(|a| a.0 as usize)
            .max()
            .unwrap()
            + 1;
        eprintln!("full: {n} states, {r} layers kept");
        let mut ring = vec![0.0f32; r * n];
        let mut cur = vec![0.0f32; n];
        let mut out = Vec::with_capacity(bmax + 1);
        for b in 0..=bmax {
            {
                let ring = &ring;
                cur.par_chunks_mut(4096)
                    .enumerate()
                    .for_each(|(ci, chunk)| {
                        for (k, v) in chunk.iter_mut().enumerate() {
                            let s = ci * 4096 + k;
                            let mut best = cpj[s] as f64;
                            for p in 0..np {
                                let li = s / stride[p] % locs[p].len();
                                let rest = s - li * stride[p];
                                for &(c, prob, succ, fail) in &locs[p][li].1 {
                                    let c = c as usize;
                                    if c <= b {
                                        let l = &ring[((b - c) % r) * n..];
                                        let prob = prob as f64;
                                        let val = prob * l[rest + succ as usize * stride[p]] as f64
                                            + (1.0 - prob)
                                                * l[rest + fail as usize * stride[p]] as f64;
                                        if val > best {
                                            best = val;
                                        }
                                    }
                                }
                            }
                            *v = best as f32;
                        }
                    });
            }
            out.push(cur[0] as f64 + base);
            ring[(b % r) * n..(b % r + 1) * n].copy_from_slice(&cur);
        }
        out
    }

    /// an upgrade once started is tapped until it succeeds or the budget stops it
    fn commit(&self) -> Mdp {
        let np = self.n.len();
        let nl: usize = self.n.iter().map(|n| n + 1).product();
        let decode = |mut i: usize| {
            let mut lv = vec![0; np];
            for p in (0..np).rev() {
                lv[p] = i % (self.n[p] + 1);
                i /= self.n[p] + 1;
            }
            lv
        };
        // per level vector: idle state, then each unfinished piece's non-start tap states
        let mut base = vec![0usize; nl + 1];
        let mut block: Vec<Vec<usize>> = vec![vec![0; np]; nl];
        for li in 0..nl {
            let lv = decode(li);
            let mut at = base[li] + 1;
            for p in 0..np {
                block[li][p] = at;
                if lv[p] < self.n[p] {
                    at += self.ups[p][lv[p]].acts.len() - 1;
                }
            }
            base[li + 1] = at;
        }
        eprintln!("commit: {} states", base[nl]);
        let mut mdp = Mdp::new();
        let mut acts = Vec::new();
        for li in 0..nl {
            let lv = decode(li);
            let cp = self.cp[li];
            let succ_of = |p: usize| {
                let mut up = lv.clone();
                up[p] += 1;
                base[self.cp_index(&up)] as u32
            };
            let tap_state = |p: usize, f: Option<u32>, succ: u32| {
                f.map_or(succ, |f| (block[li][p] + f as usize - 1) as u32)
            };
            acts.clear();
            for p in 0..np {
                if lv[p] < self.n[p] {
                    let succ = succ_of(p);
                    for a in &self.ups[p][lv[p]].acts[0] {
                        acts.push(Act {
                            cost: a.cost,
                            p: a.p as f32,
                            succ,
                            fail: tap_state(p, a.fail, succ),
                        });
                    }
                }
            }
            mdp.push_state(cp, &acts);
            for p in 0..np {
                if lv[p] == self.n[p] {
                    continue;
                }
                let succ = succ_of(p);
                for w in 1..self.ups[p][lv[p]].acts.len() {
                    acts.clear();
                    for a in &self.ups[p][lv[p]].acts[w] {
                        acts.push(Act {
                            cost: a.cost,
                            p: a.p as f32,
                            succ,
                            fail: tap_state(p, a.fail, succ),
                        });
                    }
                    mdp.push_state(cp, &acts);
                }
            }
        }
        assert_eq!(mdp.cp.len(), base[nl]);
        mdp
    }

    /// commit, plus dropping the current upgrade for good: its piece is then done for this budget
    fn commit_drop(&self) -> Mdp {
        let np = self.n.len();
        let nl: usize = self.n.iter().map(|n| n + 1).product();
        let decode = |mut i: usize| {
            let mut lv = vec![0; np];
            for p in (0..np).rev() {
                lv[p] = i % (self.n[p] + 1);
                i /= self.n[p] + 1;
            }
            lv
        };
        let live = |lv: &[usize], a: usize, p: usize| a >> p & 1 == 0 && lv[p] < self.n[p];
        // per (levels, dropped): idle state, then each live piece's non-start tap states
        let mut base = vec![usize::MAX; nl << np];
        let mut block = vec![vec![0usize; np]; nl << np];
        let mut at = 0;
        for li in 0..nl {
            let lv = decode(li);
            for a in 0..1usize << np {
                if (0..np).any(|p| a >> p & 1 == 1 && lv[p] == self.n[p]) {
                    continue;
                }
                let key = li << np | a;
                base[key] = at;
                at += 1;
                for p in 0..np {
                    block[key][p] = at;
                    if live(&lv, a, p) {
                        at += self.ups[p][lv[p]].acts.len() - 1;
                    }
                }
            }
        }
        eprintln!("commit+drop: {at} states");
        let mut mdp = Mdp::new();
        let mut acts = Vec::new();
        for li in 0..nl {
            let lv = decode(li);
            for a in 0..1usize << np {
                let key = li << np | a;
                if base[key] == usize::MAX {
                    continue;
                }
                let cp = self.cp[li];
                let succ_of = |p: usize| {
                    let mut up = lv.clone();
                    up[p] += 1;
                    base[self.cp_index(&up) << np | a] as u32
                };
                let tap = |p: usize, f: Option<u32>, succ: u32| {
                    f.map_or(succ, |f| (block[key][p] + f as usize - 1) as u32)
                };
                acts.clear();
                for p in (0..np).filter(|&p| live(&lv, a, p)) {
                    let succ = succ_of(p);
                    for x in &self.ups[p][lv[p]].acts[0] {
                        acts.push(Act {
                            cost: x.cost,
                            p: x.p as f32,
                            succ,
                            fail: tap(p, x.fail, succ),
                        });
                    }
                }
                mdp.push_state(cp, &acts);
                for p in (0..np).filter(|&p| live(&lv, a, p)) {
                    let succ = succ_of(p);
                    let dropped = base[li << np | a | 1 << p] as u32;
                    for w in 1..self.ups[p][lv[p]].acts.len() {
                        acts.clear();
                        for x in &self.ups[p][lv[p]].acts[w] {
                            acts.push(Act {
                                cost: x.cost,
                                p: x.p as f32,
                                succ,
                                fail: tap(p, x.fail, succ),
                            });
                        }
                        mdp.free.push((mdp.cp.len() as u32, dropped));
                        mdp.push_state(cp, &acts);
                    }
                }
            }
        }
        assert_eq!(mdp.cp.len(), at);
        mdp
    }

    /// the levels after each prefix of an order of pieces
    fn prefix_cps(&self, order: &[usize]) -> Vec<f64> {
        let mut lv = vec![0; self.n.len()];
        let mut out = vec![self.cp[self.cp_index(&lv)]];
        for &p in order {
            lv[p] += 1;
            out.push(self.cp[self.cp_index(&lv)]);
        }
        out
    }

    /// the order's upgrades, each with the given model, played in turn
    fn ordered(&self, order: &[usize], models: &[&Upgrade]) -> Mdp {
        let cps = self.prefix_cps(order);
        let mut start = vec![0usize];
        for m in models {
            start.push(start.last().unwrap() + m.acts.len());
        }
        let mut mdp = Mdp::new();
        let mut acts = Vec::new();
        for (i, m) in models.iter().enumerate() {
            for list in &m.acts {
                acts.clear();
                let succ = start[i + 1] as u32;
                for a in list {
                    let fail = a.fail.map_or(succ, |f| (start[i] + f as usize) as u32);
                    acts.push(Act {
                        cost: a.cost,
                        p: a.p as f32,
                        succ,
                        fail,
                    });
                }
                mdp.push_state(cps[i], &acts);
            }
        }
        mdp.push_state(cps[order.len()], &[]);
        mdp
    }

    fn upgrades_of<'a>(&'a self, order: &[usize]) -> Vec<&'a Upgrade> {
        let mut lv = vec![0; self.n.len()];
        order
            .iter()
            .map(|&p| {
                lv[p] += 1;
                &self.ups[p][lv[p] - 1]
            })
            .collect()
    }
}

fn conv(a: &[f64], d: &[(u32, f64)]) -> Vec<f64> {
    let mut out = vec![0.0; a.len()];
    for &(c, p) in d {
        let c = c as usize;
        if c >= a.len() {
            continue;
        }
        for (o, x) in out[c..].iter_mut().zip(a) {
            *o += p * x;
        }
    }
    out
}

fn cdf(a: &[f64]) -> Vec<f64> {
    let mut s = 0.0;
    a.iter()
        .map(|x| {
            s += x;
            s
        })
        .collect()
}

/// E[CP] by budget for a frozen order and plans: upgrade i counts iff the spend through it fits
fn frozen_curve(cps: &[f64], dists: &[Vec<(u32, f64)>], bmax: usize) -> Vec<f64> {
    let mut out = vec![cps[0]; bmax + 1];
    let mut s = vec![0.0; bmax + 1];
    s[0] = 1.0;
    for (i, d) in dists.iter().enumerate() {
        s = conv(&s, d);
        let delta = cps[i + 1] - cps[i];
        for (o, f) in out.iter_mut().zip(cdf(&s)) {
            *o += delta * f;
        }
    }
    out
}

/// Coordinate ascent on the juice plans of a fixed order at budget b, each step an exact best response.
fn tune(models: &[&Upgrade], cps: &[f64], plans: &mut [Vec<u8>], b: usize) -> f64 {
    let m = models.len();
    let mut dists: Vec<_> = (0..m).map(|i| models[i].dist(&plans[i])).collect();
    let mut value = *frozen_curve(cps, &dists, b).last().unwrap();
    loop {
        let mut improved = false;
        for j in 0..m {
            // spend of the upgrades before j
            let mut t = vec![0.0; b + 1];
            t[0] = 1.0;
            let mut before = cps[0];
            for i in 0..j {
                t = conv(&t, &dists[i]);
                before += (cps[i + 1] - cps[i]) * t.iter().sum::<f64>();
            }
            // g(x): CP from j on if j's own spend is x
            let mut g = vec![0.0; b + 1];
            for i in j..m {
                if i > j {
                    t = conv(&t, &dists[i]);
                }
                let f = cdf(&t);
                let delta = cps[i + 1] - cps[i];
                for x in 0..=b {
                    g[x] += delta * f[b - x];
                }
            }
            let (v, plan) = models[j].best_response(&g);
            if before + v > value + 1e-9 {
                value = before + v;
                plans[j] = plan;
                dists[j] = models[j].dist(&plans[j]);
                improved = true;
            }
        }
        if !improved {
            return value;
        }
    }
}

/// A frozen plan with a skip rule: when the current upgrade's next tap is unaffordable, drop that
/// piece and go on with the order's next upgrade of another piece. Exact, by DP over the budget.
fn skip_value(pb: &Problem, order: &[usize], chains: &[Upgrade], b: usize) -> f64 {
    let m = order.len();
    // states by position: (tap, levels, dropped pieces)
    let mut keys: Vec<Vec<(usize, Vec<usize>, u32)>> = vec![Vec::new(); m + 1];
    let mut index: Vec<HashMap<(usize, Vec<usize>, u32), usize>> = vec![HashMap::new(); m + 1];
    let mut add =
        |keys: &mut Vec<Vec<(usize, Vec<usize>, u32)>>, i: usize, key: (usize, Vec<usize>, u32)| {
            let n = keys[i].len();
            *index[i].entry(key.clone()).or_insert_with(|| {
                keys[i].push(key);
                n
            })
        };
    add(&mut keys, 0, (0, vec![0; pb.n.len()], 0));
    // (local index at i) -> Edge with targets as (position, local index)
    enum Edge {
        Pass((usize, usize)),
        Tap(u32, f64, (usize, usize), (usize, usize), (usize, usize)),
        End(f64),
    }
    let mut edges: Vec<Vec<Edge>> = (0..=m).map(|_| Vec::new()).collect();
    for i in 0..=m {
        let mut j = 0;
        while j < keys[i].len() {
            let (k, lv, a) = keys[i][j].clone();
            let e = if i == m {
                Edge::End(pb.cp[pb.cp_index(&lv)])
            } else {
                let p = order[i];
                if a >> p & 1 == 1 {
                    Edge::Pass((i + 1, add(&mut keys, i + 1, (0, lv, a))))
                } else {
                    let act = chains[i].acts[k][0];
                    let mut up = lv.clone();
                    up[p] += 1;
                    let succ = (i + 1, add(&mut keys, i + 1, (0, up, a)));
                    let fail = act.fail.map_or(succ, |f| {
                        (i, add(&mut keys, i, (f as usize, lv.clone(), a)))
                    });
                    let skip = (i + 1, add(&mut keys, i + 1, (0, lv, a | 1 << p)));
                    Edge::Tap(act.cost, act.p, succ, fail, skip)
                }
            };
            edges[i].push(e);
            j += 1;
        }
    }
    let mut off = vec![0usize];
    for i in 0..=m {
        off.push(off[i] + keys[i].len());
    }
    let n = off[m + 1];
    let g = |(i, j): (usize, usize)| off[i] + j;
    let r = chains
        .iter()
        .flat_map(|c| c.acts.iter().flatten())
        .map(|a| a.cost as usize)
        .max()
        .unwrap_or(0)
        + 1;
    let mut ring = vec![0.0f64; r * n];
    for bb in 0..=b {
        let at = (bb % r) * n;
        for i in (0..=m).rev() {
            for (j, e) in edges[i].iter().enumerate() {
                let v = match *e {
                    Edge::End(cp) => cp,
                    Edge::Pass(t) => ring[at + g(t)],
                    Edge::Tap(c, p, succ, fail, skip) => {
                        let c = c as usize;
                        if c <= bb {
                            let l = ((bb - c) % r) * n;
                            p * ring[l + g(succ)] + (1.0 - p) * ring[l + g(fail)]
                        } else {
                            ring[at + g(skip)]
                        }
                    }
                };
                ring[at + off[i] + j] = v;
            }
        }
    }
    ring[(b % r) * n]
}

fn interleavings(n: &[usize], limit: usize) -> Option<Vec<Vec<usize>>> {
    fn go(
        left: &mut Vec<usize>,
        cur: &mut Vec<usize>,
        out: &mut Vec<Vec<usize>>,
        limit: usize,
    ) -> bool {
        if left.iter().all(|&x| x == 0) {
            out.push(cur.clone());
            return out.len() <= limit;
        }
        for p in 0..left.len() {
            if left[p] > 0 {
                left[p] -= 1;
                cur.push(p);
                let ok = go(left, cur, out, limit);
                cur.pop();
                left[p] += 1;
                if !ok {
                    return false;
                }
            }
        }
        true
    }
    let mut out = Vec::new();
    go(&mut n.to_vec(), &mut Vec::new(), &mut out, limit).then_some(out)
}

fn run(case: &Case) -> serde_json::Value {
    let t0 = Instant::now();
    let pb = Problem {
        ups: case
            .pieces
            .iter()
            .map(|p| {
                p.upgrades
                    .iter()
                    .map(|u| Upgrade::new(u, case.unit))
                    .collect()
            })
            .collect(),
        cp: case.cp.clone(),
        n: case.pieces.iter().map(|p| p.upgrades.len()).collect(),
    };
    let names: Vec<&str> = case.pieces.iter().map(|p| p.name.as_str()).collect();
    let mean_plans: Vec<Vec<(Vec<u8>, f64)>> = pb
        .ups
        .iter()
        .map(|ups| ups.iter().map(|u| u.mean_plan()).collect())
        .collect();
    let mean_total: f64 = mean_plans.iter().flatten().map(|x| x.1).sum();
    let budgets: Vec<usize> = case
        .budget_fracs
        .iter()
        .map(|f| (f * mean_total).round() as usize)
        .collect();
    let bmax = *budgets.iter().max().unwrap();
    let states: Vec<Vec<usize>> = pb
        .ups
        .iter()
        .map(|u| u.iter().map(|u| u.acts.len()).collect())
        .collect();
    eprintln!(
        "{}: tap states {states:?}, mean total {:.0} units, bmax {bmax}",
        case.name, mean_total
    );
    let order_str = |o: &[usize]| o.iter().map(|&p| names[p]).collect::<Vec<_>>().join(" ");

    let mut curves = serde_json::Map::new();
    let mut secs = serde_json::Map::new();
    let joint: usize = states.iter().map(|s| s.iter().sum::<usize>() + 1).product();
    let ring = pb
        .ups
        .iter()
        .flatten()
        .flat_map(|u| u.acts.iter().flatten())
        .map(|a| a.cost as usize)
        .max()
        .unwrap()
        + 1;
    for mode in ["full", "commit", "drop"] {
        if case.modes.iter().any(|m| m == mode) {
            if mode == "full" && joint * (ring + 2) * 4 > 2_600_000_000 {
                eprintln!("full skipped: {joint} states x {ring} layers");
                continue;
            }
            let t = Instant::now();
            let c = match mode {
                "full" => pb.full_curve(bmax),
                "commit" => pb.commit().curve(0, bmax),
                _ => pb.commit_drop().curve(0, bmax),
            };
            curves.insert(
                mode.into(),
                json!(budgets.iter().map(|&b| c[b]).collect::<Vec<_>>()),
            );
            secs.insert(mode.into(), json!(t.elapsed().as_secs_f64()));
        }
    }

    // frozen: every order with mean-cost plans, then the best few tuned per budget
    let t = Instant::now();
    let orders = interleavings(&pb.n, case.order_limit).expect("too many orders");
    let mean_of = |o: &[usize]| {
        let mut lv = vec![0; pb.n.len()];
        o.iter()
            .map(|&p| {
                lv[p] += 1;
                mean_plans[p][lv[p] - 1].0.clone()
            })
            .collect::<Vec<_>>()
    };
    let mean_curves: Vec<Vec<f64>> = orders
        .par_iter()
        .map(|o| {
            let models = pb.upgrades_of(o);
            let plans = mean_of(o);
            let dists: Vec<_> = models.iter().zip(&plans).map(|(m, p)| m.dist(p)).collect();
            frozen_curve(&pb.prefix_cps(o), &dists, bmax)
        })
        .collect();
    let top = case.top_orders.unwrap_or(usize::MAX);
    let mut rows = Vec::new();
    for (bi, &b) in budgets.iter().enumerate() {
        let mut ranked: Vec<usize> = (0..orders.len()).collect();
        ranked.sort_by(|&x, &y| mean_curves[y][b].total_cmp(&mean_curves[x][b]));
        let best_mean = ranked[0];
        let tuned: Vec<(f64, usize, Vec<Vec<u8>>)> = ranked
            .iter()
            .take(top)
            .collect::<Vec<_>>()
            .par_iter()
            .map(|&&oi| {
                let o = &orders[oi];
                let models = pb.upgrades_of(o);
                let mut plans = mean_of(o);
                let v = tune(&models, &pb.prefix_cps(o), &mut plans, b);
                (v, oi, plans)
            })
            .collect();
        // the skip rule on each tuned order's plans, and on its least-mean-gold plans
        let (skip, skip_order) = tuned
            .par_iter()
            .flat_map(|(_, oi, plans)| [(*oi, plans.clone()), (*oi, mean_of(&orders[*oi]))])
            .map(|(oi, plans)| {
                let o = &orders[oi];
                let chains: Vec<Upgrade> = pb
                    .upgrades_of(o)
                    .iter()
                    .zip(&plans)
                    .map(|(m, p)| m.chain(p))
                    .collect();
                (skip_value(&pb, o, &chains, b), oi)
            })
            .reduce(
                || (f64::NEG_INFINITY, 0),
                |x, y| if y.0 > x.0 { y } else { x },
            );
        let (fv, fo, fplans) = tuned
            .into_iter()
            .max_by(|x, y| x.0.total_cmp(&y.0))
            .unwrap();
        let o = &orders[fo];
        let models = pb.upgrades_of(o);
        // check: the frozen plan played by the MDP gives the same value
        let chains: Vec<Upgrade> = models
            .iter()
            .zip(&fplans)
            .map(|(m, p)| m.chain(p))
            .collect();
        let check = pb
            .ordered(o, &chains.iter().collect::<Vec<_>>())
            .curve(0, b)[b];
        assert!((check - fv).abs() < 1e-3, "frozen check {check} vs {fv}");
        // the same order with juice chosen on the fly
        let adaptive_juice = pb.ordered(o, &models).curve(0, b)[b];
        let juiced_taps: Vec<usize> = fplans
            .iter()
            .map(|p| p.iter().filter(|&&m| m != 0).count())
            .collect();
        let mean_juiced: Vec<usize> = mean_of(o)
            .iter()
            .map(|p| p.iter().filter(|&&m| m != 0).count())
            .collect();
        let mut row = json!({
            "frac": case.budget_fracs[bi], "budget_gold": b as f64 * case.unit,
            "frozen_mean_juice": mean_curves[best_mean][b], "frozen_mean_juice_order": order_str(&orders[best_mean]),
            "frozen": fv, "frozen_skip": skip, "frozen_skip_order": order_str(&orders[skip_order]), "frozen_order": order_str(o), "order_adaptive_juice": adaptive_juice,
            "juiced_taps": juiced_taps, "mean_juiced_taps": mean_juiced,
        });
        for (k, v) in &curves {
            row[k] = v[bi].clone();
        }
        rows.push(row);
    }
    secs.insert("frozen".into(), json!(t.elapsed().as_secs_f64()));
    json!({
        "name": case.name, "unit": case.unit, "cp0": pb.cp[0], "cp_all": *pb.cp.last().unwrap(),
        "mean_total_gold": mean_total * case.unit, "orders": orders.len(), "tap_states": states,
        "rows": rows, "secs": secs, "total_secs": t0.elapsed().as_secs_f64(),
    })
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let input: Input = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
    // the best responses recurse once per tap
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            rayon::ThreadPoolBuilder::new()
                .stack_size(64 << 20)
                .build_global()
                .unwrap();
            for case in &input.cases {
                println!("{}", run(case));
            }
        })
        .unwrap()
        .join()
        .unwrap();
}
