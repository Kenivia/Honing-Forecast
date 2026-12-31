// Ark grid packer. ln CP is concave in what the cores and nodes add up to (`Stats`), so its tangent plane at
// a grid like the best one bounds it from above, and each effect's nodes lie under a line touching their
// concave hull. With both, a layout's bound is a sum of per-core set values (what the core gives at the set's
// points, weighed by the gradient, + slope . levels). A branch and bound in that additive value finds every
// layout whose bound beats the best exact score, and those are scored exactly. Once built, the gain from adding
// one gem only searches layouts holding it. Cores want the same gems, so most of the search would be for the best
// set without some gems: with few gems a side a table has it for any of them (`Lists::free`).
use super::*;
use rayon::prelude::*;
use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub(super) struct Set {
    pub m: u128,
    pub v: f64,
    pub pt: u32,
    st: [u32; 3],
    pub e: u32,
    pub n: u32,
}

// one core's sets by value, best first, with caches
#[derive(Clone)]
pub(super) struct Lists {
    pub sets: Vec<Set>,
    bypt: Vec<Vec<u32>>, // per point total: sets of < 4 gems, by value
    comp: Vec<OnceLock<(f64, u32, u32)>>, // per set: best disjoint pair of the side's other cores
    free: Vec<u16>,      // by the gems that may be used, as bits: the first set of those alone
}

/// most gems of a side that `Lists::free` is made for
const FEW: usize = 16;

impl Lists {
    pub fn new(sets: Vec<Set>, gems: usize) -> Lists {
        let mut bypt = vec![vec![]; 21];
        for (i, x) in sets.iter().enumerate() {
            if x.n < 4 {
                bypt[x.pt as usize].push(i as u32);
            }
        }
        let comp = (0..sets.len()).map(|_| OnceLock::new()).collect();
        let mut free = vec![];
        if gems <= FEW {
            free = vec![u16::MAX; 1 << gems];
            (sets.iter().enumerate()).for_each(|(i, s)| free[s.m as usize] = i as u16);
            // what a gem less can do can be done with it too
            for half in (0..gems).map(|i| 1 << i) {
                for both in free.chunks_exact_mut(2 * half) {
                    let (without, with) = both.split_at_mut(half);
                    (with.iter_mut().zip(without)).for_each(|(a, b)| *a = (*a).min(*b));
                }
            }
        }
        Lists {
            sets,
            bypt,
            comp,
            free,
        }
    }

    /// the first set, so the best, that has none of these gems
    pub fn without(&self, used: u128) -> usize {
        match self.free.is_empty() {
            true => self.sets.iter().position(|s| s.m & used == 0).unwrap(),
            false => self.free[!used as usize & (self.free.len() - 1)] as usize,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Side {
    st: [u32; 3],
    core: Stats,
}

#[derive(Clone, Copy, Default)]
struct Lay {
    v: f64,
    m: [u128; 3],
    side: Side,
}

/// The best grid of some gems: `gems[0]` in cores 0-2 (Order), `gems[1]` in cores 3-5 (Chaos).
#[derive(Clone)]
pub struct Pack<'a> {
    wearer: &'a Wearer,
    cores: [Core; 6],
    /// those that can be in a best grid (`prune`)
    pub gems: [Vec<Gem>; 2],
    cv: [[f64; 21]; 6], // each core's value by points under the current tangent
    cl: [Lists; 6],
    w: [f64; 3],
    k: f64,
    u: [f64; 2], // best additive value per side
    ub: [Lay; 2],
    pmax: [f64; 6],      // best pair of the other two cores on the side
    lays: [Vec<Lay>; 2], // side layouts above lthr, by value
    lthr: [f64; 2],
    log: f64, // best score
    best: [Lay; 2],
}

// upper concave hull of (level, value)
fn hull(values: impl Iterator<Item = f64>) -> Vec<(f64, f64)> {
    let mut h: Vec<(f64, f64)> = vec![];
    for p in values.enumerate().map(|(l, v)| (l as f64, v)) {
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
}

// hull value and a supergradient at l0
fn tangent(h: &[(f64, f64)], l0: u32) -> (f64, f64) {
    let x = l0 as f64;
    let i = h
        .partition_point(|p| p.0 <= x)
        .saturating_sub(1)
        .min(h.len() - 2);
    let (a, b) = (h[i], h[i + 1]);
    let slope = (b.1 - a.1) / (b.0 - a.0);
    (a.1 + slope * (x - a.0), slope)
}

fn dot(a: &Stats, b: &Stats) -> f64 {
    (0..6).map(|i| a[i] * b[i]).sum()
}

/// What bounds ln CP (orb left out) from above: a constant, an amount for every effect level, and what each core gives
/// by its points. Touches it at some levels and cores.
#[derive(Clone)]
pub struct Plane {
    pub k: f64,
    pub w: [f64; 3],
    pub cv: [[f64; 21]; 6],
}

impl Plane {
    /// touching at these levels and what the cores give together
    pub fn new(wearer: &Wearer, cores: &[Core; 6], l0: [u32; 3], core: Stats) -> Plane {
        let x = wearer.total(core, l0);
        let grad = wearer.gradient(x);
        let (mut k, mut w) = (wearer.score(x) - dot(&grad, &x), [0.0; 3]);
        for s in 0..3 {
            let h = hull(wearer.nodes[s].iter().map(|n| dot(&grad, n)));
            let (at, slope) = tangent(&h, l0[s]);
            w[s] = slope;
            k += at - slope * l0[s] as f64;
        }
        let cv = cores.map(|c| c.stats.map(|x| dot(&grad, &x)));
        Plane { k, w, cv }
    }
}

pub(super) fn enum_sets(cap: u32, gems: &[Gem]) -> Vec<Set> {
    fn rec(gems: &[Gem], start: usize, s: Set, cap: u32, out: &mut Vec<Set>) {
        out.push(s);
        if s.n == 4 {
            return;
        }
        for i in start..gems.len() {
            let g = &gems[i];
            // Of gems that are the same, copies in a row will do: another core can take the next ones.
            let skips = i > start
                && gems[i - 1] == *g
                && gems[..i - 1]
                    .iter()
                    .enumerate()
                    .any(|(j, x)| x == g && s.m >> j & 1 == 1);
            if s.e + g.req <= cap && !skips {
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
    l1: &Lists,
    l2: &Lists,
    x: u128,
    mut thr: f64,
    rule: Rule,
    f: &mut dyn FnMut(&Set, &Set) -> f64,
) -> f64 {
    let m2 = l2.sets[l2.without(x)].v;
    for b in &l1.sets[l1.without(x)..] {
        if b.v + m2 <= thr {
            break;
        }
        if b.m & x != 0 || rule.cap1.is_some_and(|a| gt(b, a)) {
            continue;
        }
        for c in &l2.sets[l2.without(x | b.m)..] {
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

/// the best disjoint pair without some gems, if it is any better than `over`; else that
pub(super) fn best_pair(l1: &Lists, l2: &Lists, x: u128, over: f64) -> (f64, u32, u32) {
    let mut best = (over, 0, 0);
    let m2 = l2.sets[l2.without(x)].v;
    for (i, b) in l1.sets.iter().enumerate().skip(l1.without(x)) {
        if b.v + m2 <= best.0 {
            break;
        }
        if b.m & x != 0 {
            continue;
        }
        let j = l2.without(x | b.m);
        let v = b.v + l2.sets[j].v;
        if v > best.0 {
            best = (v, i as u32, j as u32);
        }
    }
    best
}

// top: a bound on the best disjoint pair from l[1] x l[2]
// tw: identical cores (0-1, 1-2, 0-2); mirrored layouts are listed once
fn triples(
    l: [&Lists; 3],
    tw: [bool; 3],
    top: f64,
    mut thr: f64,
    f: &mut dyn FnMut([&Set; 3]) -> f64,
) -> f64 {
    for a in &l[0].sets {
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

impl<'a> Pack<'a> {
    pub fn new(wearer: &'a Wearer, cores: &[Core; 6], gems: &[Vec<Gem>; 2]) -> Pack<'a> {
        // move the tangent to the additive optimum's totals, then settle
        let core = cores.iter().fold([0.0; 6], |a, c| add(a, c.stats[17]));
        Pack::from(wearer, cores, gems, ([40; 3], core), 4)
    }

    /// The same for gems much like those of another grid: its tangent will do.
    pub fn near(&self, gems: &[Vec<Gem>; 2]) -> Pack<'a> {
        let at = |a: Side, b: Side| {
            let st = [0, 1, 2].map(|s| a.st[s] + b.st[s]);
            (st, add(a.core, b.core))
        };
        let at = at(self.best[0].side, self.best[1].side);
        Pack::from(self.wearer, &self.cores, gems, at, 1)
    }

    /// Without some gems of a side that the best grid doesn't use.
    pub fn drop_spares(&mut self, h: usize, spares: &[Gem]) {
        let mut out = 0u128;
        let used = self.best[h].m.iter().fold(0, |a, m| a | m);
        for g in spares {
            let of = |i: &usize| self.gems[h][*i] == *g && (used | out) >> i & 1 == 0;
            // or it was of no use from the start
            if let Some(i) = (0..self.gems[h].len()).rfind(of) {
                out |= 1 << i;
            }
        }
        if out == 0 {
            return;
        }
        // the places of the rest, closer together
        let on: Vec<usize> = (0..self.gems[h].len())
            .filter(|i| out >> i & 1 == 0)
            .collect();
        let place = |m: u128| -> u128 {
            let bits = on.iter().enumerate().filter(|(_, i)| m >> **i & 1 == 1);
            bits.map(|(k, _)| 1 << k).sum()
        };
        for c in 3 * h..3 * h + 3 {
            let mut sets = std::mem::take(&mut self.cl[c].sets);
            sets.retain(|s| s.m & out == 0);
            sets.iter_mut().for_each(|s| s.m = place(s.m));
            self.cl[c] = Lists::new(sets, on.len());
        }
        self.best[h].m = self.best[h].m.map(place);
        self.gems[h] = on.iter().map(|i| self.gems[h][*i]).collect();
        self.pmaxes(h);
        let (log, best) = (self.log, self.best);
        let mut b = self.ub;
        b[h] = self.side_best(h);
        self.top(b);
        if log > self.log {
            (self.log, self.best) = (log, best);
        }
        self.settle();
    }

    fn from(
        wearer: &'a Wearer,
        cores: &[Core; 6],
        gems: &[Vec<Gem>; 2],
        (mut l, mut core): ([u32; 3], Stats),
        rounds: usize,
    ) -> Pack<'a> {
        let mut gems = [prune(&gems[0]), prune(&gems[1])];
        gems.iter_mut().for_each(|g| g.sort());
        assert!(
            gems[0].len() <= 128 && gems[1].len() <= 128,
            "too many gems"
        );
        let cl = [0, 1, 2, 3, 4, 5].map(|c| {
            let mine = &gems[c / 3];
            Lists::new(enum_sets(cores[c].energy, mine), mine.len())
        });
        let dummy = Lay::default();
        let mut p = Pack {
            wearer,
            cores: *cores,
            gems,
            cv: [[0.0; 21]; 6],
            cl,
            w: [0.0; 3],
            k: 0.0,
            u: [0.0; 2],
            ub: [dummy; 2],
            pmax: [0.0; 6],
            lays: [vec![], vec![]],
            lthr: [0.0; 2],
            log: f64::NEG_INFINITY,
            best: [dummy; 2],
        };
        let mut b;
        let mut it = 0;
        loop {
            p.revalue(l, core);
            b = [0, 1].map(|h| p.side_best(h));
            let nl = [0, 1, 2].map(|s| b[0].side.st[s] + b[1].side.st[s]);
            let nc = add(b[0].side.core, b[1].side.core);
            it += 1;
            if (nl, nc) == (l, core) || it == rounds {
                break;
            }
            (l, core) = (nl, nc);
        }
        p.top(b);
        p.settle();
        p
    }

    /// ln of the wearer's CP with the best grid
    pub fn ln_cp(&self) -> f64 {
        self.wearer.with_orb(self.log)
    }

    /// node levels of the best grid
    pub fn levels(&self) -> [u32; 3] {
        [0, 1, 2].map(|s| self.best[0].side.st[s] + self.best[1].side.st[s])
    }

    fn worn(&self, c: usize) -> impl Iterator<Item = &Gem> {
        let m = self.best[c / 3].m[c % 3];
        let gems = self.gems[c / 3].iter().enumerate();
        gems.filter(move |(i, _)| m >> i & 1 == 1).map(|(_, g)| g)
    }

    /// points of each core in the best grid
    pub fn points(&self) -> [usize; 6] {
        std::array::from_fn(|c| self.worn(c).map(|g| g.pt as usize).sum())
    }

    /// the gems of the best grid, by side
    pub fn used(&self) -> [Vec<Gem>; 2] {
        [0, 1].map(|h| (0..3).flat_map(|c| self.worn(3 * h + c)).copied().collect())
    }

    /// what the best grid gives
    pub fn part(&self) -> Part {
        let points = self.points();
        let cores = (0..6).fold([0.0; 6], |a, c| add(a, self.cores[c].stats[points[c]]));
        part_of(self.wearer.total(cores, self.levels()))
    }

    fn revalue(&mut self, l0: [u32; 3], core: Stats) {
        let plane = Plane::new(self.wearer, &self.cores, l0, core);
        (self.k, self.w) = (plane.k, plane.w);
        for c in 0..6 {
            self.cv[c] = plane.cv[c];
            let (cv, w) = (self.cv[c], self.w);
            let mut sets = std::mem::take(&mut self.cl[c].sets);
            for s in sets.iter_mut() {
                s.v = cv[s.pt as usize] + (0..3).map(|k| w[k] * s.st[k] as f64).sum::<f64>();
            }
            sets.sort_unstable_by(|a, b| b.v.partial_cmp(&a.v).unwrap());
            self.cl[c] = Lists::new(sets, self.gems[c / 3].len());
        }
        self.pmaxes(0);
        self.pmaxes(1);
    }

    fn pmaxes(&mut self, h: usize) {
        for ci in 0..3 {
            let o: Vec<usize> = (0..3).filter(|&x| x != ci).map(|x| 3 * h + x).collect();
            self.pmax[3 * h + ci] = pairs(
                &self.cl[o[0]],
                &self.cl[o[1]],
                0,
                f64::NEG_INFINITY,
                Rule::default(),
                &mut |x, y| x.v + y.v,
            );
        }
    }

    fn lay(&self, h: usize, s: [&Set; 3]) -> Lay {
        let mut core = [0.0; 6];
        let mut st = [0; 3];
        for c in 0..3 {
            core = add(core, self.cores[3 * h + c].stats[s[c].pt as usize]);
            for k in 0..3 {
                st[k] += s[c].st[k];
            }
        }
        Lay {
            v: s[0].v + s[1].v + s[2].v,
            m: [s[0].m, s[1].m, s[2].m],
            side: Side { st, core },
        }
    }

    fn lists(&self, h: usize) -> [&Lists; 3] {
        [0, 1, 2].map(|c| &self.cl[3 * h + c])
    }

    // identical cores
    fn twin(&self, c: usize, d: usize) -> bool {
        self.cores[c] == self.cores[d]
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

    // exact score of two side layouts
    fn grid(&self, a: &Side, b: &Side) -> f64 {
        let levels = [0, 1, 2].map(|s| a.st[s] + b.st[s]);
        let wearer = self.wearer;
        wearer.score(wearer.total(add(a.core, b.core), levels))
    }

    // b: each side's additive optimum under the current values
    fn top(&mut self, b: [Lay; 2]) {
        self.u = [b[0].v, b[1].v];
        self.ub = b;
        self.best = b;
        self.log = self.grid(&b[0].side, &b[1].side);
    }

    fn settle(&mut self) {
        self.lthr = [0, 1].map(|h| self.log - self.k - self.u[1 - h]);
        let lays = [0, 1].map(|h| self.side_above(h, self.lthr[h]));
        let (log, best) = self.cross(&lays[0], &lays[1], self.log, self.best);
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
                let rise = self.cv[c][p + g.pt as usize] - self.cv[c][p] + wg;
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
                    let v = self.cv[c][pt as usize]
                        + (0..3).map(|k| self.w[k] * st[k] as f64).sum::<f64>();
                    if v + self.pmax[c] <= thr {
                        continue;
                    }
                    let (l1, l2) = (&self.cl[oc[0]], &self.cl[oc[1]]);
                    let (cv, xi, yi) =
                        *self.cl[c].comp[i].get_or_init(|| best_pair(l1, l2, r.m, f64::MIN));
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
                        let (mut j, others) = (0, [&l1.sets[xi as usize], &l2.sets[yi as usize]]);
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
                    pairs(l1, l2, r.m, thr - v, rule, &mut |x, y| {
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
                    });
                }
            }
        }
        dedup(out)
    }

    // score and best layout once g is added to side h
    fn after(&self, g: &Gem, h: usize) -> (f64, [Lay; 2]) {
        let o = 1 - h;
        let need = |log: f64| log - self.k - self.u[o];
        let top = self.holding(g, h, need(self.log), true);
        if top.is_empty() {
            return (self.log, self.best);
        }
        // the best additive layout with g, scored against the other side's best, sets the bar
        let (mut log, mut best) = (self.log, self.best);
        for q in [self.best[o], self.ub[o]] {
            let pair = if h == 0 { [top[0], q] } else { [q, top[0]] };
            let e = self.grid(&pair[0].side, &pair[1].side);
            if e > log {
                (log, best) = (e, pair);
            }
        }
        let cands = self.holding(g, h, need(log), false);
        if cands.is_empty() {
            return (log, best);
        }
        let thr_o = log - self.k - cands[0].v;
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
        self.cross(a, b, log, best)
    }

    /// %CP (100 . change in ln CP) from having one more gem on side h
    pub fn gain(&self, g: &Gem, h: usize) -> f64 {
        assert!(self.gems[h].len() < 128, "too many gems");
        100.0 * (self.wearer.with_orb(self.after(g, h).0) - self.ln_cp())
    }

    /// `gain` of each, those dominated by a gem of no gain (or by 12 on hand) skipped
    pub fn gains(&self, keys: &[Gem], side: usize) -> Vec<f64> {
        let mut order: Vec<usize> = (0..keys.len()).collect();
        order.sort_by_key(|&i| {
            let g = &keys[i];
            std::cmp::Reverse(g.pt + g.st.iter().sum::<u32>() + 10 - g.req)
        });
        let mut zero: Vec<Gem> = vec![];
        let mut out = vec![0.0; keys.len()];
        for some in order.chunks(32) {
            let gain = |&i: &usize| {
                let g = keys[i];
                let over = self.gems[side].iter().filter(|e| dominates(e, &g, 0, 1));
                if zero.iter().any(|z| dominates(z, &g, 0, 1)) || over.count() >= 12 {
                    0.0
                } else {
                    self.gain(&g, side).max(0.0)
                }
            };
            let v: Vec<f64> = some.par_iter().map(gain).collect();
            for (&i, v) in some.iter().zip(v) {
                if v <= 0.0 {
                    zero.push(keys[i]);
                }
                out[i] = v;
            }
        }
        out
    }

    /// `gains` a hundred times faster and never too high: under the tangent plane a gem's effects add the same wherever
    /// it goes, so its best place depends on its willpower and points only. That place is scored exactly.
    pub fn quick_gains(&self, keys: &[Gem], side: usize) -> Vec<f64> {
        assert!(self.gems[side].len() < 128, "too many gems");
        let o = 1 - side;
        let most = |f: fn(&Gem) -> u32| keys.iter().map(f).max().unwrap_or(0) as usize;
        let (reqs, pts) = (most(|g| g.req), most(|g| g.pt));
        let mut at: Vec<Option<Option<Lay>>> = vec![None; (reqs + 1) * (pts + 1)];
        // the two best effects of level 5
        let mut w = self.w;
        w.sort_by(f64::total_cmp);
        let thr = self.log - self.k - self.u[o] - 5.0 * (w[1] + w[2]);
        let now = self.ln_cp();
        let gain = |g: &Gem| {
            let bare = Gem { st: [0; 3], ..*g };
            let lay = at[g.req as usize * (pts + 1) + g.pt as usize]
                .get_or_insert_with(|| self.holding(&bare, side, thr, true).pop());
            let Some(lay) = lay else { return 0.0 };
            let own = Side {
                st: [0, 1, 2].map(|k| lay.side.st[k] + g.st[k]),
                ..lay.side
            };
            let with = |q: &Lay| self.grid(&own, &q.side);
            let log = with(&self.best[o]).max(with(&self.ub[o]));
            (100.0 * (self.wearer.with_orb(log) - now)).max(0.0)
        };
        keys.iter().map(gain).collect()
    }

    // best exact pair of side layouts, each list by value
    fn cross(&self, a: &[Lay], b: &[Lay], mut log: f64, mut best: [Lay; 2]) -> (f64, [Lay; 2]) {
        if a.is_empty() || b.is_empty() {
            return (log, best);
        }
        for p in a {
            if p.v + b[0].v + self.k <= log {
                break;
            }
            for q in b {
                if p.v + q.v + self.k <= log {
                    break;
                }
                let e = self.grid(&p.side, &q.side);
                if e > log {
                    log = e;
                    best = [*p, *q];
                }
            }
        }
        (log, best)
    }
}

// by value, one per side summary (equal summaries score the same)
fn dedup(mut v: Vec<Lay>) -> Vec<Lay> {
    v.sort_unstable_by(|a, b| b.v.partial_cmp(&a.v).unwrap());
    let mut seen = std::collections::HashSet::new();
    v.retain(|l| seen.insert((l.side.st, l.side.core.map(|x| (x * 1e9).round() as i64))));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astrogems::tests::wearer;
    use crate::parts;
    use crate::tables::Role;
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};
    use std::collections::{HashMap, HashSet};

    // every layout of both sides, scored by `parts` and `Part::cp`
    fn brute(w: &Wearer, names: &[&str; 6], grades: [usize; 6], gems: &[Vec<Gem>; 2]) -> f64 {
        let effects = match w.role {
            Role::Dps => ["attack", "additional", "boss"],
            Role::Support => ["ally_damage", "brand", "ally_attack"],
        };
        let nodes = effects.map(|n| {
            let at = |l| parts::nodes(w.role, &HashMap::from([(n.to_string(), l)]));
            (0..=120).map(at).collect::<Vec<_>>()
        });
        let sides = [0, 1].map(|h| {
            let g = &gems[h];
            let mut seen = HashSet::new();
            for code in 0..4usize.pow(g.len() as u32) {
                let (mut n, mut e, mut pt, mut st) = ([0; 3], [0; 3], [0; 3], [0; 3]);
                for (i, x) in g.iter().enumerate() {
                    let c = (code >> (2 * i)) & 3;
                    if c < 3 {
                        n[c] += 1;
                        e[c] += x.req;
                        pt[c] += x.pt as usize;
                        st = [0, 1, 2].map(|k| st[k] + x.st[k] as usize);
                    }
                }
                let energy = |c: usize| [9, 12, 15, 17][grades[3 * h + c]];
                if (0..3).all(|c| n[c] <= 4 && e[c] <= energy(c)) {
                    seen.insert((pt, st));
                }
            }
            let part = |pt: [usize; 3]| -> Part {
                let at = |c| parts::core(w.role, names[3 * h + c], grades[3 * h + c], pt[c]);
                (0..3).map(at).sum()
            };
            (seen.into_iter())
                .map(|(pt, st)| (part(pt), st))
                .collect::<Vec<_>>()
        });
        let mut best = f64::NEG_INFINITY;
        for (a, x) in &sides[0] {
            let a = w.rest + *a;
            for (b, y) in &sides[1] {
                let n = |k: usize| nodes[k][x[k] + y[k]];
                best = best.max((a + *b + n(0) + n(1) + n(2)).cp(w.orb));
            }
        }
        best.ln()
    }

    /// never too high, and hardly too low
    #[test]
    fn quick_gains_are_gains() {
        for role in [Role::Dps, Role::Support] {
            let w = wearer(role);
            for (seed, grade) in [(0, 0), (1, 2), (2, 3)] {
                let cores = crate::astrogems::tests::cores(&w, grade);
                let p = Pack::new(&w, &cores, &account(&w, &cores, 20 + 20 * grade, seed));
                for (side, base) in [(0, 0), (1, 1)] {
                    let gems = &crate::astrogems::ways::types(base).gems;
                    let (a, b) = (p.gains(gems, side), p.quick_gains(gems, side));
                    assert!(a.iter().zip(&b).all(|(a, b)| *b < a + 1e-9));
                    let (a, b): (f64, f64) = (a.iter().sum(), b.iter().sum());
                    assert!(b > 0.99 * a, "{role:?} {seed} {side}: {b} of {a}");
                }
            }
        }
    }

    // cut gems are mostly weak: these fill the cores and nodes further
    fn strong(rng: &mut StdRng) -> Gem {
        let mut st = [0; 3];
        let off = rng.random_range(0..3);
        for k in 0..3 {
            if k != off {
                st[k] = rng.random_range(1..=5);
            }
        }
        Gem {
            req: rng.random_range(3..=5),
            pt: rng.random_range(3..=5),
            st,
        }
    }

    /// a grid from another's, by one more gem or without its spares, is as if made anew; many gems the same too
    #[test]
    fn near_grids_are_the_same() {
        let mut rng = StdRng::seed_from_u64(5);
        let one = Gem {
            req: 4,
            pt: 5,
            st: [5, 5, 0],
        };
        for i in 0..40 {
            let w = wearer([Role::Dps, Role::Support][i % 2]);
            let cores = crate::astrogems::tests::cores(&w, 1 + i % 3);
            // up to three quarters the same
            let mut gems = [0, 1].map(|_| {
                let gem = |k: usize| if k < i / 4 { one } else { strong(&mut rng) };
                (0..14).map(gem).collect::<Vec<_>>()
            });
            let all = Pack::new(&w, &cores, &gems);
            let last = gems[i % 2].pop().unwrap();
            let less = Pack::new(&w, &cores, &gems);
            gems[i % 2].push(last);
            assert!((less.near(&gems).ln_cp() - all.ln_cp()).abs() < 1e-12);
            let (used, mut few) = (all.used(), less.near(&gems));
            for h in 0..2 {
                let mut spares = few.gems[h].clone();
                for g in &used[h] {
                    if let Some(k) = spares.iter().position(|x| x == g) {
                        spares.remove(k);
                    }
                }
                few.drop_spares(h, &spares);
            }
            assert!((few.ln_cp() - all.ln_cp()).abs() < 1e-12);
            assert!((few.ln_cp() - Pack::new(&w, &cores, &few.gems).ln_cp()).abs() < 1e-12);
        }
    }

    #[test]
    fn matches_brute_force() {
        let sets: [(Role, [&str; 3]); 5] = [
            (Role::Dps, ["현란한 공격", "불타는 일격", "흡수의 일격"]),
            (Role::Dps, ["안정적인 공격", "공격", "무기"]),
            (Role::Dps, ["공격", "무기", "현란한 공격"]),
            (Role::Support, ["신념의 강화", "낙인의 흔적", "무기"]),
            (Role::Support, ["무기", "강철의 흔적", "낙인의 흔적"]),
        ];
        let mut rng = StdRng::seed_from_u64(1);
        let (mut n, mut high) = (0, 0);
        for (role, [a, b, c]) in sets {
            let names = ["질서 해", "질서 달", "질서 별", a, b, c];
            for case in 0..6 {
                let mut w = wearer(role);
                if case % 3 == 2 {
                    // little weapon power: what stat cores give is far from linear
                    w.rest.weapon_power /= 20.0;
                }
                let grades = match case % 3 {
                    0 => [3; 6],
                    _ => std::array::from_fn(|_| rng.random_range(0..4)),
                };
                let gems: [Vec<Gem>; 2] = [0, 1].map(|_| {
                    let one = |_| match case < 2 {
                        true => random_gem(&mut rng),
                        false => strong(&mut rng),
                    };
                    (0..6).map(one).collect()
                });
                let six = std::array::from_fn(|i| w.core(names[i], grades[i]));
                let p = Pack::new(&w, &six, &gems);
                let want = brute(&w, &names, grades, &gems);
                high += p.points()[3..].iter().filter(|x| **x >= 17).count();
                assert!(
                    (p.ln_cp() - want).abs() < 1e-12,
                    "{a} {case}: {} {want}",
                    p.ln_cp()
                );
                for h in 0..2 {
                    let g = strong(&mut rng);
                    let mut more = gems.clone();
                    more[h].push(g);
                    let gain = 100.0 * (brute(&w, &names, grades, &more) - want);
                    let got = p.gain(&g, h);
                    assert!((got - gain).abs() < 1e-9, "{a} {case} {h}: {got} {gain}");
                    n += 1;
                }
            }
        }
        println!(
            "{} grids, {n} gains, {high} chaos cores at 17+",
            6 * sets.len()
        );
    }

    // ---------- against Part 1 (research/experiments/combat_power_crate) ----------

    // that crate's node weights and core tables, put in place of Part 2's
    fn part1(role: Role) -> Wearer {
        let mut w = wearer(role);
        let ks = match role {
            Role::Dps => [400, 700, 1000],
            Role::Support => [600, 1050, 1500],
        };
        for s in 0..3 {
            for l in 0..=120 {
                let bp = ((l * ks[s]) / 120) as f64;
                w.nodes[s][l] = stats_of(match (role, s) {
                    (Role::Dps, 0) => Part {
                        grid_attack: bp,
                        ..Part::default()
                    },
                    (Role::Dps, 1) => Part {
                        grid_additional: bp,
                        ..Part::default()
                    },
                    _ => Part::bp(bp),
                });
            }
        }
        w
    }

    fn part1_core(grade: usize, kind: usize) -> Core {
        let t = [
            [150., 400., 750., 767., 783., 800.],
            [100., 250., 450., 467., 483., 500.],
            [50., 100., 250., 267., 283., 300.],
            [0., 50., 150., 167., 183., 200.],
            [120., 120., 780., 798., 810., 822.],
            [0., 60., 210., 220., 230., 240.],
            [60., 120., 360., 378., 396., 420.],
            [60., 60., 180., 180., 180., 180.],
            [0., 48., 132., 148., 164., 180.],
        ][kind];
        let ancient = [100., 100., 100., 100., 120., 90., 180., 120., 120.][kind];
        Core {
            energy: [9, 12, 15, 17][grade],
            stats: std::array::from_fn(|p| {
                let Some(i) = [10, 14, 17, 18, 19, 20].iter().rposition(|x| p >= *x) else {
                    return [0.0; 6];
                };
                let mut v = t[i.min([0, 1, 5, 5][grade])];
                if grade == 3 && i >= 2 {
                    v += ancient;
                }
                stats_of(Part::bp(v))
            }),
        }
    }

    // by grid (even DPS, odd support): the old ln factor, the old %CP gain of 3 gems on each side, and for
    // the first of each role the old cutter's value of an epic cut against it
    #[rustfmt::skip]
    const OLD: [&[f64]; 20] = [
        &[0.12091995843905018, 6.393319804212661, 2.9760925334257338, 4.565202225908848, 1.014369847502608, 0.44727623770071945, 0.46306537468585873, 1.5328233980804806],
        &[0.08018772624593293, 0.7361392653551679, 0.8071070004226466, 0.8083254408454199, 1.056771869315075, 0.6226239415097881, 0.7696467565253426, 0.3249195141227126],
        &[0.09388831125964932, 3.005381072553355, 0.9504442235102204, 2.748481263052413, 0.8988164596509571, 0.5709961690515644, 0.3825656460665655],
        &[0.08205656057109523, 0.6759200854984784, 3.1745093803844617, 0.9195078959998062, 1.3312370600757655, 0.7833376475962175, 0.9615932203815097],
        &[0.06578528577510485, 3.390165354763107, 0.4544984318561318, 2.9158555618951394, 0.5216329365947805, 2.79980835204105, 0.3360455266406076],
        &[0.15967554565965436, 6.714678811092828, 1.0458577536450049, 6.953542531359005, 1.2834617325901243, 0.7614782620376986, 0.5464449871518035],
        &[0.08173169057056742, 1.8982906104773947, 2.876993557009773, 1.499989111909958, 1.1190856348269747, 0.9574584683356355, 0.8502691211838012],
        &[0.06876295767279603, 1.6714067405226518, 0.8460387692014446, 1.906175525628466, 1.0812998947213146, 0.5986885398577863, 0.45448657334714315],
        &[0.09722081827872266, 1.6883881948106318, 3.089713815187893, 1.7540993325024858, 2.7579987059161786, 0.5016907643081201, 0.3747972121266416],
        &[0.16269983554408335, 1.9989197671571424, 1.1961554917487238, 2.233995656419199, 1.2911989485156872, 1.7520723380892527, 0.7128616088010603],
        &[0.08391948962911229, 6.0702283363332405, 3.0639829376993113, 6.223149583993455, 3.22575515364308, 0.46178592915364775, 0.6258061779487054],
        &[0.08469397171666923, 1.0157834123538045, 1.274126348363258, 1.1555899007807666, 1.3354784383638005, 0.7115906568825131, 1.0616960050615978],
        &[0.051850852161981154, 2.781156823458285, 0.9140198019345194, 2.9444514534793047, 1.0674424248004883, 1.8602445329343353, 0.8408277297894493],
        &[0.07726827569848378, 1.7230920499517008, 0.6115541597104368, 1.8002876699322712, 0.8184653437492584, 1.5682141839719526, 0.5693224670051039],
        &[0.16775036947433855, 3.637318383456545, 0.4529875421856816, 3.614109581413383, 0.607616549899917, 3.3858879254260343, 0.3249154724004666],
        &[0.08087606240388627, 1.4795258937178009, 0.9867238853498119, 1.6284817314790214, 1.2238377899689388, 1.1554733068430925, 0.7837953944302811],
        &[0.0695125772014561, 4.185056346658181, 0.5044941955424973, 4.35857547014336, 0.6569951768064255, 0.42082146597961917, 0.4273270380561314],
        &[0.08797320341216262, 2.2654561044784916, 0.5811170129676149, 2.1965400662957464, 0.7197343727653571, 0.7171517002753286, 0.5490595066451429],
        &[0.06558548671142085, 3.799866514804405, 0.8451664436852093, 2.796317484436833, 0.9367701395233616, 1.5384788610838447, 0.8582890415608002],
        &[0.15458917171824363, 0.7905791933289191, 1.255041367042789, 1.0326030355897742, 1.496369940595585, 0.8036317457759901, 0.7542612189770648],
    ];

    #[test]
    fn part1_weights_give_the_old_gains() {
        let configs = [
            [3; 6],
            [2; 6],
            [3, 2, 1, 2, 1, 0],
            [1, 2, 3, 0, 2, 3],
            [2, 3, 2, 3, 3, 2],
        ];
        let extra = [(3, 5, [5, 5, 0]), (4, 5, [0, 5, 4]), (5, 4, [4, 0, 5])];
        let mut worst = 0.0f64;
        for (i, old) in OLD.iter().enumerate() {
            let role = [Role::Dps, Role::Support][i % 2];
            let mut w = part1(role);
            w.orb = 0.0; // a plain sum on top, which the old model didn't have
            let kinds = [[0, 0, 1, 3, 2, 2], [4, 4, 5, 6, 7, 8]][i % 2];
            let six = std::array::from_fn(|c| part1_core(configs[i / 2 % 5][c], kinds[c]));
            let mut rng = StdRng::seed_from_u64(1000 + i as u64);
            let grid = [0, 1].map(|_| (0..14).map(|_| random_gem(&mut rng)).collect());
            let p = Pack::new(&w, &six, &grid);
            let mut new = vec![p.ln_cp() - w.rest.cp(0.0).ln()];
            for (req, pt, st) in extra {
                for h in 0..2 {
                    new.push(p.gain(&Gem { req, pt, st }, h));
                }
            }
            // the first two end with a cut by Part 1's rules
            assert_eq!(new.len(), old.len() - (i < 2) as usize);
            for (a, b) in new.iter().zip(*old) {
                worst = worst.max((a - b).abs());
            }
        }
        println!("worst difference {worst:e}");
        assert!(worst < 1e-9);
    }
}
