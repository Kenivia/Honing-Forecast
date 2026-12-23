// Ark grid packer for incremental use. ln(node factor) lies under its concave hull, so a line
// touching the hull at the current stat totals bounds it; with that line a layout's bound is a sum
// of per-core set values (ln core factor + slope . stats). A branch and bound in that additive
// value finds every layout whose bound beats the best exact score (minus tol), and those are
// scored exactly. tol = 0 is exact; otherwise the answer is within tol (ln units) of the optimum.
// Once built, the gain from adding one gem only searches layouts holding it.
use crate::*;
use std::sync::{Arc, OnceLock};

// extra depth of the stored side layouts, so most gains reuse them
const MARGIN: f64 = 5e-4;
const LMAX: usize = 300; // above any node level (24 gems x 10 stats)

#[derive(Clone, Copy)]
struct Set {
    m: u128,
    v: f64,
    pt: u32,
    st: [u32; 3],
    e: u32,
    n: u32,
}

// one core's sets by value, best first, with caches
struct Lists {
    sets: Vec<Set>,
    bypt: Vec<Vec<u32>>, // per point total: sets of < 4 gems, by value
    comp: Vec<OnceLock<(f64, u32, u32)>>, // per set: best disjoint pair of the side's other cores
}

impl Lists {
    fn new(sets: Vec<Set>) -> Lists {
        let mut bypt = vec![vec![]; 21];
        for (i, x) in sets.iter().enumerate() {
            if x.n < 4 {
                bypt[x.pt as usize].push(i as u32);
            }
        }
        let comp = (0..sets.len()).map(|_| OnceLock::new()).collect();
        Lists { sets, bypt, comp }
    }
}

#[derive(Clone, Copy)]
pub struct Lay {
    v: f64,
    pub m: [u128; 3],
    side: Side,
}

#[derive(Clone)]
pub struct Pack {
    cores: [Core; 6],
    pub gems: [Vec<Gem>; 2],
    lf: [[f64; 21]; 6],
    cl: [Arc<Lists>; 6], // per core; shared with packers built from this one
    l0: [u32; 3],
    w: [f64; 3],
    k: f64,
    u: [f64; 2], // best additive value per side
    ub: [Lay; 2],
    pmax: [f64; 6],      // best pair of the other two cores on the side
    lays: [Vec<Lay>; 2], // side layouts above lthr, by value
    lthr: [f64; 2],
    pub log: f64, // ln of the best score
    pub best: [Lay; 2],
    tol: f64,
}

fn hulls() -> &'static [Vec<(f64, f64)>; 3] {
    static H: OnceLock<[Vec<(f64, f64)>; 3]> = OnceLock::new();
    H.get_or_init(|| {
        [0, 1, 2].map(|s| {
            let mut h: Vec<(f64, f64)> = vec![];
            for l in 0..=LMAX {
                let p = (l as f64, (node(l as u32, s) / 10000.0).ln());
                while h.len() >= 2 {
                    let (a, b) = (h[h.len() - 2], h[h.len() - 1]);
                    if (b.1 - a.1) * (p.0 - a.0) <= (p.1 - a.1) * (b.0 - a.0) {
                        h.pop();
                    } else {
                        break;
                    }
                }
                h.push(p);
            }
            h
        })
    })
}

// hull value and a supergradient at l0
fn tangent(s: usize, l0: u32) -> (f64, f64) {
    let h = &hulls()[s];
    let x = l0 as f64;
    let i = h
        .partition_point(|p| p.0 <= x)
        .saturating_sub(1)
        .min(h.len() - 2);
    let (a, b) = (h[i], h[i + 1]);
    let slope = (b.1 - a.1) / (b.0 - a.0);
    (a.1 + slope * (x - a.0), slope)
}

fn enum_sets(cap: u32, gems: &[Gem]) -> Vec<Set> {
    fn rec(gems: &[Gem], start: usize, s: Set, cap: u32, out: &mut Vec<Set>) {
        out.push(s);
        if s.n == 4 {
            return;
        }
        for i in start..gems.len() {
            let g = &gems[i];
            if s.e + g.req <= cap {
                let t = Set {
                    m: s.m | 1u128 << i,
                    v: 0.0,
                    pt: s.pt + g.pt,
                    st: [0, 1, 2].map(|k| s.st[k] + g.st[k]),
                    e: s.e + g.req,
                    n: s.n + 1,
                };
                rec(gems, i + 1, t, cap, out);
            }
        }
    }
    let mut out = vec![];
    let empty = Set {
        m: 0,
        v: 0.0,
        pt: 0,
        st: [0; 3],
        e: 0,
        n: 0,
    };
    rec(gems, 0, empty, cap, &mut out);
    out
}

// pairs from l1 x l2, disjoint from each other and from x, with value above thr; f gets each
// and returns the threshold to go on with
// set order used to list only one of two mirrored layouts across identical cores
fn gt(a: &Set, b: &Set) -> bool {
    a.v > b.v || (a.v == b.v && a.m > b.m)
}

// symmetry rules for a pair: b not above cap1, c not above cap2, c not above b
#[derive(Clone, Copy, Default)]
struct Rule<'a> {
    cap1: Option<&'a Set>,
    cap2: Option<&'a Set>,
    sym: bool,
}

fn pairs(
    l1: &[Set],
    l2: &[Set],
    x: u128,
    mut thr: f64,
    rule: Rule,
    f: &mut dyn FnMut(&Set, &Set) -> f64,
) -> f64 {
    let m2 = l2.iter().find(|c| c.m & x == 0).unwrap().v;
    for b in l1 {
        if b.v + m2 <= thr {
            break;
        }
        if b.m & x != 0 || rule.cap1.is_some_and(|a| gt(b, a)) {
            continue;
        }
        for c in l2 {
            if b.v + c.v <= thr {
                break;
            }
            if c.m & (x | b.m) != 0 || rule.cap2.is_some_and(|a| gt(c, a)) || (rule.sym && gt(c, b))
            {
                continue;
            }
            thr = f(b, c);
        }
    }
    thr
}

fn best_pair(l1: &[Set], l2: &[Set], x: u128) -> (f64, u32, u32) {
    let mut best = (f64::NEG_INFINITY, 0, 0);
    let m2 = l2.iter().find(|c| c.m & x == 0).unwrap().v;
    for (i, b) in l1.iter().enumerate() {
        if b.v + m2 <= best.0 {
            break;
        }
        if b.m & x != 0 {
            continue;
        }
        for (j, c) in l2.iter().enumerate() {
            if b.v + c.v <= best.0 {
                break;
            }
            if c.m & (x | b.m) != 0 {
                continue;
            }
            best = (b.v + c.v, i as u32, j as u32);
            break;
        }
    }
    best
}

// top: a bound on the best disjoint pair from l[1] x l[2]
// tw: identical cores (0-1, 1-2, 0-2); mirrored layouts are listed once
fn triples(
    l: [&[Set]; 3],
    tw: [bool; 3],
    top: f64,
    mut thr: f64,
    f: &mut dyn FnMut([&Set; 3]) -> f64,
) -> f64 {
    for a in l[0] {
        if a.v + top <= thr {
            break;
        }
        let rule = Rule {
            cap1: tw[0].then_some(a),
            cap2: tw[2].then_some(a),
            sym: tw[1],
        };
        let t = pairs(l[1], l[2], a.m, thr - a.v, rule, &mut |b, c| {
            f([a, b, c]) - a.v
        });
        thr = t + a.v;
    }
    thr
}

impl Pack {
    pub fn new(cores: &[Core; 6], gems: &[Vec<Gem>; 2], tol: f64) -> Pack {
        Pack::start(cores, gems, tol, None)
    }

    fn start(cores: &[Core; 6], gems: &[Vec<Gem>; 2], tol: f64, l0: Option<[u32; 3]>) -> Pack {
        assert!(gems[0].len() < 128 && gems[1].len() < 128, "prune first");
        let cl = [0, 1, 2, 3, 4, 5]
            .map(|c| Arc::new(Lists::new(enum_sets(cores[c].energy, &gems[c / 3]))));
        let lf = [0, 1, 2, 3, 4, 5].map(|c| cores[c].coeff.map(|x| ((x + 10000.0) / 10000.0).ln()));
        let dummy = Lay {
            v: 0.0,
            m: [0; 3],
            side: Side::default(),
        };
        let mut p = Pack {
            cores: *cores,
            gems: gems.clone(),
            lf,
            cl,
            l0: [0; 3],
            w: [0.0; 3],
            k: 0.0,
            u: [0.0; 2],
            ub: [dummy; 2],
            pmax: [0.0; 6],
            lays: [vec![], vec![]],
            lthr: [0.0; 2],
            log: f64::NEG_INFINITY,
            best: [dummy; 2],
            tol,
        };
        // move the tangent to the additive optimum's totals, then settle
        let mut l = l0.unwrap_or([60; 3]);
        let mut b;
        let mut it = 0;
        loop {
            p.revalue(l);
            b = [0, 1].map(|h| p.side_best(h));
            let nl = [0, 1, 2].map(|s| b[0].side.st[s] + b[1].side.st[s]);
            it += 1;
            if nl == l || l0.is_some() || it == 4 {
                break;
            }
            l = nl;
        }
        p.settle(b);
        p
    }

    fn revalue(&mut self, l0: [u32; 3]) {
        self.l0 = l0;
        let t = [0, 1, 2].map(|s| tangent(s, l0[s]));
        self.w = t.map(|x| x.1);
        self.k = (0..3).map(|s| t[s].0 - t[s].1 * l0[s] as f64).sum();
        for c in 0..6 {
            let (lf, w) = (self.lf[c], self.w);
            let mut sets = self.cl[c].sets.clone();
            for s in sets.iter_mut() {
                s.v = lf[s.pt as usize] + (0..3).map(|k| w[k] * s.st[k] as f64).sum::<f64>();
            }
            sets.sort_unstable_by(|a, b| b.v.partial_cmp(&a.v).unwrap());
            self.cl[c] = Arc::new(Lists::new(sets));
        }
        self.pmaxes(0);
        self.pmaxes(1);
    }

    fn pmaxes(&mut self, h: usize) {
        for ci in 0..3 {
            let o: Vec<usize> = (0..3).filter(|&x| x != ci).map(|x| 3 * h + x).collect();
            self.pmax[3 * h + ci] = pairs(
                &self.cl[o[0]].sets,
                &self.cl[o[1]].sets,
                0,
                f64::NEG_INFINITY,
                Rule::default(),
                &mut |x, y| x.v + y.v,
            );
        }
    }

    fn lay(&self, h: usize, s: [&Set; 3]) -> Lay {
        let mut cs = 1.0;
        let mut st = [0; 3];
        for c in 0..3 {
            cs = cs * (self.cores[3 * h + c].coeff[s[c].pt as usize] + 10000.0) / 10000.0;
            for k in 0..3 {
                st[k] += s[c].st[k];
            }
        }
        Lay {
            v: s[0].v + s[1].v + s[2].v,
            m: [s[0].m, s[1].m, s[2].m],
            side: Side {
                st,
                cs,
                masks: Default::default(),
            },
        }
    }

    fn lists(&self, h: usize) -> [&[Set]; 3] {
        [0, 1, 2].map(|c| &self.cl[3 * h + c].sets[..])
    }

    // identical cores (same willpower and coefficients)
    fn twin(&self, c: usize, d: usize) -> bool {
        self.cores[c].energy == self.cores[d].energy && self.cores[c].coeff == self.cores[d].coeff
    }

    fn tw(&self, h: usize) -> [bool; 3] {
        let b = 3 * h;
        [
            self.twin(b, b + 1),
            self.twin(b + 1, b + 2),
            self.twin(b, b + 2),
        ]
    }

    fn side_best(&self, h: usize) -> Lay {
        let mut best = None;
        triples(
            self.lists(h),
            self.tw(h),
            self.pmax[3 * h],
            f64::NEG_INFINITY,
            &mut |s| {
                let l = self.lay(h, s);
                let v = l.v;
                best = Some(l);
                v
            },
        );
        best.unwrap()
    }

    fn side_above(&self, h: usize, thr: f64) -> Vec<Lay> {
        let mut out = vec![];
        triples(self.lists(h), self.tw(h), self.pmax[3 * h], thr, &mut |s| {
            out.push(self.lay(h, s));
            thr
        });
        dedup(out)
    }

    // b: each side's additive optimum under the current values
    fn settle(&mut self, b: [Lay; 2]) {
        self.u = [b[0].v, b[1].v];
        self.ub = b;
        self.best = b;
        self.log = grid(&b[0].side, &b[1].side).ln();
        self.lthr = [0, 1].map(|h| self.log + self.tol - self.k - self.u[1 - h] - MARGIN);
        let lays = [0, 1].map(|h| self.side_above(h, self.lthr[h]));
        let (log, best) = cross(&lays[0], &lays[1], self.k, self.log, self.tol, self.best);
        self.log = log;
        self.best = best;
        self.lays = lays;
    }

    // side-h layouts holding the new gem g with additive value above thr (only the best one if
    // best_only, raising thr as it goes)
    fn holding(&self, g: &Gem, h: usize, mut thr: f64, best_only: bool) -> Vec<Lay> {
        let bit = 1u128 << self.gems[h].len();
        let mut out: Vec<Lay> = vec![];
        for ci in 0..3 {
            let c = 3 * h + ci;
            let cap = self.cores[c].energy;
            if g.req > cap {
                continue;
            }
            // g goes in the first of identical cores only (the rest mirror it)
            if (0..ci).any(|x| self.twin(3 * h + x, c)) {
                continue;
            }
            let oc: Vec<usize> = (0..3).filter(|&x| x != ci).map(|x| 3 * h + x).collect();
            let rule = Rule {
                sym: self.twin(oc[0], oc[1]),
                ..Default::default()
            };
            let wg = (0..3).map(|k| self.w[k] * g.st[k] as f64).sum::<f64>();
            for p in 0..=20 - g.pt as usize {
                // within one point total the rise from holding g is fixed: stop at the first miss
                let rise = self.lf[c][p + g.pt as usize] - self.lf[c][p] + wg;
                for &i in &self.cl[c].bypt[p] {
                    let i = i as usize;
                    let r = &self.cl[c].sets[i];
                    if r.v + rise + self.pmax[c] <= thr {
                        break;
                    }
                    if r.n == 4 || r.e + g.req > cap {
                        continue;
                    }
                    let pt = r.pt + g.pt;
                    let st = [0, 1, 2].map(|k| r.st[k] + g.st[k]);
                    let v = self.lf[c][pt as usize]
                        + (0..3).map(|k| self.w[k] * st[k] as f64).sum::<f64>();
                    if v + self.pmax[c] <= thr {
                        continue;
                    }
                    let (l1, l2) = (&self.cl[oc[0]].sets, &self.cl[oc[1]].sets);
                    let (cv, xi, yi) = *self.cl[c].comp[i].get_or_init(|| best_pair(l1, l2, r.m));
                    if v + cv <= thr {
                        continue;
                    }
                    let t = Set {
                        m: r.m | bit,
                        v,
                        pt,
                        st,
                        e: r.e + g.req,
                        n: r.n + 1,
                    };
                    if best_only {
                        let mut s = [&t; 3];
                        let (mut j, others) = (0, [&l1[xi as usize], &l2[yi as usize]]);
                        for k in 0..3 {
                            if k != ci {
                                s[k] = others[j];
                                j += 1;
                            }
                        }
                        out = vec![self.lay(h, s)];
                        thr = v + cv;
                        continue;
                    }
                    let t0 = thr;
                    pairs(
                        &self.cl[oc[0]].sets,
                        &self.cl[oc[1]].sets,
                        r.m,
                        thr - v,
                        rule,
                        &mut |x, y| {
                            let mut s = [x, x, x];
                            s[ci] = &t;
                            let (mut j, others) = (0, [x, y]);
                            for k in 0..3 {
                                if k != ci {
                                    s[k] = others[j];
                                    j += 1;
                                }
                            }
                            out.push(self.lay(h, s));
                            t0 - v
                        },
                    );
                }
            }
        }
        dedup(out)
    }

    // %CP from adding g to side h
    pub fn gain(&self, g: &Gem, h: usize) -> f64 {
        100.0 * (self.after(g, h).0 - self.log)
    }

    // ln score and best layout once g is added to side h
    fn after(&self, g: &Gem, h: usize) -> (f64, [Lay; 2]) {
        let o = 1 - h;
        let need = |log: f64| log + self.tol - self.k - self.u[o];
        let top = self.holding(g, h, need(self.log), true);
        if top.is_empty() {
            return (self.log, self.best);
        }
        // the best additive layout with g, scored against the other side's best, sets the bar
        let (mut log, mut best) = (self.log, self.best);
        for q in [self.best[o], self.ub[o]] {
            let pair = if h == 0 { [top[0], q] } else { [q, top[0]] };
            let e = grid(&pair[0].side, &pair[1].side).ln();
            if e > log {
                (log, best) = (e, pair);
            }
        }
        let cands = self.holding(g, h, need(log), false);
        if cands.is_empty() {
            return (log, best);
        }
        let thr_o = log + self.tol - self.k - cands[0].v;
        let fresh;
        let other = if thr_o < self.lthr[o] {
            fresh = self.side_above(o, thr_o);
            &fresh
        } else {
            &self.lays[o]
        };
        let (a, b) = if h == 0 {
            (&cands, other)
        } else {
            (other, &cands)
        };
        cross(a, b, self.k, log, self.tol, best)
    }

    // the packer with g added to side h (tangent kept): side h's lists gain the sets holding g;
    // the new optimum, side bests and stored layouts come from the layouts holding g
    pub fn with(&self, g: Gem, h: usize) -> Pack {
        assert!(self.gems[h].len() < 127, "prune first");
        let o = 1 - h;
        let mut p = self.clone();
        if let Some(t) = self.holding(&g, h, self.u[h], true).first() {
            p.u[h] = t.v;
            p.ub[h] = *t;
        }
        let (log, best) = self.after(&g, h);
        p.log = log;
        p.best = best;
        p.lthr = [0, 1].map(|x| log + self.tol - self.k - p.u[1 - x] - MARGIN);
        let mut lh: Vec<Lay> = self.lays[h]
            .iter()
            .filter(|l| l.v > p.lthr[h])
            .copied()
            .collect();
        lh.extend(self.holding(&g, h, p.lthr[h], false));
        p.lays[h] = dedup(lh);
        p.lays[o] = if p.lthr[o] >= self.lthr[o] {
            self.lays[o]
                .iter()
                .filter(|l| l.v > p.lthr[o])
                .copied()
                .collect()
        } else {
            self.side_above(o, p.lthr[o])
        };
        let bit = 1u128 << p.gems[h].len();
        p.gems[h].push(g);
        for ci in 0..3 {
            let c = 3 * h + ci;
            let cap = p.cores[c].energy;
            let (lf, w) = (p.lf[c], p.w);
            let old = &self.cl[c].sets;
            let mut add: Vec<Set> = old
                .iter()
                .filter(|r| r.n < 4 && r.e + g.req <= cap)
                .map(|r| {
                    let pt = r.pt + g.pt;
                    let st = [0, 1, 2].map(|k| r.st[k] + g.st[k]);
                    Set {
                        m: r.m | bit,
                        v: lf[pt as usize] + (0..3).map(|k| w[k] * st[k] as f64).sum::<f64>(),
                        pt,
                        st,
                        e: r.e + g.req,
                        n: r.n + 1,
                    }
                })
                .collect();
            add.sort_unstable_by(|a, b| b.v.partial_cmp(&a.v).unwrap());
            let mut merged = Vec::with_capacity(old.len() + add.len());
            let (mut i, mut j) = (0, 0);
            while i < old.len() || j < add.len() {
                if j == add.len() || (i < old.len() && old[i].v >= add[j].v) {
                    merged.push(old[i]);
                    i += 1;
                } else {
                    merged.push(add[j]);
                    j += 1;
                }
            }
            p.cl[c] = Arc::new(Lists::new(merged));
        }
        p.pmaxes(h);
        p
    }

    pub fn score(&self) -> f64 {
        self.log.exp()
    }
}

// by value, one per side summary (equal summaries score the same)
fn dedup(mut v: Vec<Lay>) -> Vec<Lay> {
    v.sort_unstable_by(|a, b| b.v.partial_cmp(&a.v).unwrap());
    let mut seen = std::collections::HashSet::new();
    v.retain(|l| seen.insert((l.side.st, (l.side.cs * 1e12).round() as i64)));
    v
}

// best exact pair of side layouts, each list by value
fn cross(
    a: &[Lay],
    b: &[Lay],
    k: f64,
    mut log: f64,
    tol: f64,
    mut best: [Lay; 2],
) -> (f64, [Lay; 2]) {
    if a.is_empty() || b.is_empty() {
        return (log, best);
    }
    for p in a {
        if p.v + b[0].v + k <= log + tol {
            break;
        }
        for q in b {
            if p.v + q.v + k <= log + tol {
                break;
            }
            let e = grid(&p.side, &q.side).ln();
            if e > log {
                log = e;
                best = [*p, *q];
            }
        }
    }
    (log, best)
}

// term[ti]-style table: %CP of each finished gem (base cost, side), dominance-skipped like terms()
pub fn gains(p: &Pack, keys: &[Gem], side: usize) -> Vec<f64> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by_key(|&i| {
        let g = &keys[i];
        std::cmp::Reverse(g.pt + g.st.iter().sum::<u32>() + 10 - g.req)
    });
    let mut zero: Vec<Gem> = vec![];
    let mut out = vec![0.0; keys.len()];
    for i in order {
        let g = keys[i];
        let v = if zero.iter().any(|z| dominates(z, &g, 0, 1))
            || p.gems[side]
                .iter()
                .filter(|e| dominates(e, &g, 0, 1))
                .count()
                >= 12
        {
            0.0
        } else {
            p.gain(&g, side)
        };
        if v <= 0.0 {
            zero.push(g);
        }
        out[i] = v.max(0.0);
    }
    out
}

fn rel(a: f64, b: f64) -> f64 {
    (a / b - 1.0).abs()
}

// against brute force and Airplaner: full solves, one-gem gains, incremental builds
pub fn check() {
    for (name, cores) in configs() {
        let bad = (0..300u64)
            .into_par_iter()
            .filter(|&seed| {
                let mut rng = StdRng::seed_from_u64(seed);
                let gems = pool(&mut rng, 6 + seed as usize % 5);
                rel(Pack::new(&cores, &gems, 0.0).score(), brute(&cores, &gems)) > 1e-12
            })
            .count();
        println!("{name:12} vs brute force, 6-10 gems per side: off in {bad}/300");
    }
    for (name, cores) in configs() {
        for (hist, k) in [
            (40usize, 0usize),
            (40, 1),
            (40, 2),
            (40, 5),
            (40, 15),
            (40, 30),
            (0, 40),
            (0, 60),
        ] {
            let r: Vec<(f64, f64, f64, f64)> = (0..200u64)
                .into_par_iter()
                .map(|seed| {
                    let mut rng = StdRng::seed_from_u64(seed * 7919 + k as u64 * 31 + hist as u64);
                    let mut gems = if hist > 0 {
                        equipped(&cores, &pool(&mut rng, hist))
                    } else {
                        [vec![], vec![]]
                    };
                    for h in 0..2 {
                        gems[h].extend((0..k).map(|_| random_gem(&mut rng)));
                        gems[h] = prune(&gems[h]);
                    }
                    let ex = airplaner(&cores, &gems, false, true).score;
                    let p = Pack::new(&cores, &gems, 0.0);
                    // one new gem, and the same through with()
                    let g = random_gem(&mut rng);
                    let h = rng.gen_range(0..2);
                    let mut g2 = gems.clone();
                    g2[h].push(g);
                    let ex2 = airplaner(&cores, &g2, false, true).score;
                    let gain = 100.0 * (ex2 / ex).ln();
                    let with = p.with(g, h).score();
                    (
                        rel(p.score(), ex),
                        (p.gain(&g, h) - gain).abs(),
                        rel(with, ex2),
                        gain,
                    )
                })
                .collect();
            let cnt = |f: &dyn Fn(&(f64, f64, f64, f64)) -> bool| r.iter().filter(|x| f(x)).count();
            println!(
                "{name:12} {}: full off in {}/200, gain off in {}/200 ({} gems gain), with() off in {}/200",
                if hist > 0 {
                    format!("equipped + {k:2}")
                } else {
                    format!("fresh {k}")
                },
                cnt(&|x| x.0 > 1e-12),
                cnt(&|x| x.1 > 1e-9),
                cnt(&|x| x.3 > 0.0),
                cnt(&|x| x.2 > 1e-12)
            );
        }
    }
}

// time per call on one thread, against Airplaner
pub fn prof(args: &[String]) {
    let tol: f64 = args.first().map_or(0.0, |s| s.parse().unwrap());
    println!("tol {tol} (ln units); ms per call, one thread; loss = % below Airplaner");
    for (name, cores) in configs() {
        for (hist, k) in [
            (40usize, 0usize),
            (40, 1),
            (40, 2),
            (40, 15),
            (40, 30),
            (0, 60),
        ] {
            let reps = 100u64;
            let mut t = [0.0f64; 5];
            let mut loss = [0.0f64; 2];
            for seed in 0..reps {
                let mut rng = StdRng::seed_from_u64(seed * 7919 + k as u64 * 31 + hist as u64);
                let mut gems = if hist > 0 {
                    equipped(&cores, &pool(&mut rng, hist))
                } else {
                    [vec![], vec![]]
                };
                for h in 0..2 {
                    gems[h].extend((0..k).map(|_| random_gem(&mut rng)));
                    gems[h] = prune(&gems[h]);
                }
                let new: Vec<(Gem, usize)> = (0..50)
                    .map(|_| (random_gem(&mut rng), rng.gen_range(0..2)))
                    .collect();
                let t0 = Instant::now();
                let ex = airplaner(&cores, &gems, false, true).score;
                t[0] += t0.elapsed().as_secs_f64();
                let t0 = Instant::now();
                let p = Pack::new(&cores, &gems, tol);
                t[1] += t0.elapsed().as_secs_f64();
                loss[0] = loss[0].max(100.0 * (1.0 - p.score() / ex));
                let t0 = Instant::now();
                let gs: Vec<f64> = new.iter().map(|(g, h)| p.gain(g, *h)).collect();
                t[2] += t0.elapsed().as_secs_f64() / 50.0;
                let t0 = Instant::now();
                let w = p.with(new[0].0, new[0].1);
                t[3] += t0.elapsed().as_secs_f64();
                let mut g2 = gems.clone();
                g2[new[0].1].push(new[0].0);
                let t0 = Instant::now();
                let ex2 = airplaner(&cores, &g2, false, true).score;
                t[4] += t0.elapsed().as_secs_f64();
                loss[1] = loss[1].max((gs[0] - 100.0 * (ex2 / ex).ln()).abs());
                let _ = w;
            }
            let r = reps as f64 / 1e3;
            println!(
                "{name:12} {}: Airplaner {:.3}, new {:.3}, gain {:.4}, with {:.3}; max loss full {:.4}%, max gain error {:.4} %CP",
                if hist > 0 {
                    format!("equipped + {k:2}")
                } else {
                    format!("fresh {k}")
                },
                (t[0] + t[4]) / r / 2.0,
                t[1] / r,
                t[2] / r,
                t[3] / r,
                loss[0],
                loss[1]
            );
        }
    }
}

// rollout-style chains: 30 gems added one at a time with with(), against Airplaner on the result
pub fn chain() {
    for (name, cores) in configs() {
        let r: Vec<(usize, f64, f64, f64)> = (0..50u64)
            .into_par_iter()
            .map(|seed| {
                let mut rng = StdRng::seed_from_u64(seed * 77 + 5);
                let gems = equipped(&cores, &pool(&mut rng, 40));
                let mut p = Pack::new(&cores, &gems, 0.0);
                let mut bad = 0;
                let (mut t_with, mut t_gain) = (0.0, 0.0);
                for _ in 0..30 {
                    let g = random_gem(&mut rng);
                    let h = rng.gen_range(0..2);
                    let t0 = Instant::now();
                    p.gain(&g, h);
                    t_gain += t0.elapsed().as_secs_f64();
                    let t0 = Instant::now();
                    p = p.with(g, h);
                    t_with += t0.elapsed().as_secs_f64();
                    let ex = airplaner(&cores, &p.gems, false, true).score;
                    if rel(p.score(), ex) > 1e-12 {
                        bad += 1;
                    }
                }
                (
                    bad,
                    t_with / 30.0,
                    t_gain / 30.0,
                    p.u[0] + p.u[1] + p.k - p.log,
                )
            })
            .collect();
        let n = r.len() as f64;
        println!(
            "{name:12}: 30-step chains, {} of 1500 steps off; mean ms per step: with {:.3}, gain {:.4}; mean bound gap at the end {:.1e}",
            r.iter().map(|x| x.0).sum::<usize>(),
            r.iter().map(|x| x.1).sum::<f64>() / n * 1e3,
            r.iter().map(|x| x.2).sum::<f64>() / n * 1e3,
            r.iter().map(|x| x.3).sum::<f64>() / n
        );
    }
}
