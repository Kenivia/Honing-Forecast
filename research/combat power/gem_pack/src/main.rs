// Ark grid packers compared: Airplaner's branch and bound (lostark-arkgrid-gem-locator-v2,
// solver.ts + solverWorker.ts) and a loseii-style greedy (per-core exact DP, 6 core orders,
// linear node weights; rebuilt from ark-grid.md since their code is not public).
// Reference: brute force on small pools, then Airplaner with goal 0 and its single-gem bug fixed.
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use std::collections::HashMap;
use std::time::Instant;

mod cut;
mod pack;

const KS: [u32; 3] = [400, 700, 1000]; // attack, additional damage, boss damage (DPS)

#[derive(Clone, Copy, Debug)]
struct Gem {
    req: u32,
    pt: u32,
    st: [u32; 3],
}

#[derive(Clone, Copy)]
struct Core {
    energy: u32,
    goal: u32,
    coeff: [f64; 21],
}

fn node(l: u32, s: usize) -> f64 {
    ((l * KS[s]) / 120) as f64 + 10000.0
}

// ---------- gem generation: cut every turn, no rerolls (cut_dp.py "simple" player) ----------

const STAT_CHANGES: [(i32, f64); 5] = [(1, 11.65), (2, 4.40), (3, 1.75), (4, 0.45), (-1, 3.00)];
// effect options per base cost: 0 att, 1 add, 2 boss, 3 support
const OPTS: [[usize; 4]; 3] = [[0, 1, 3, 3], [0, 2, 3, 3], [1, 2, 3, 3]];

enum It {
    Stat(usize, i32),
    Eff(usize),
    Cost(i32),
    Nothing,
}

fn cut(rng: &mut StdRng, turns: u32) -> Gem {
    let base = rng.gen_range(0..3usize);
    let mut lv = [1i32; 4]; // willpower efficiency, points, effect 1, effect 2
    let mut slots = [0usize; 2]; // indices into OPTS[base]
    slots[0] = rng.gen_range(0..4);
    slots[1] = loop {
        let s = rng.gen_range(0..4);
        if s != slots[0] {
            break s;
        }
    };
    let mut cm = 0;
    for t in (1..=turns).rev() {
        let mut its: Vec<(f64, It)> = vec![];
        for pos in 0..4 {
            for &(ch, w) in &STAT_CHANGES {
                if (1..=5).contains(&(lv[pos] + ch)) {
                    its.push((w, It::Stat(pos, ch)));
                }
            }
        }
        its.push((3.25, It::Eff(0)));
        its.push((3.25, It::Eff(1)));
        its.push((1.75, It::Nothing));
        if t > 1 {
            if cm < 100 {
                its.push((1.75, It::Cost(100)));
            }
            if cm > -100 {
                its.push((1.75, It::Cost(-100)));
            }
            its.push((2.5, It::Nothing));
            its.push((0.75, It::Nothing));
        }
        // 4 distinct by weight without replacement, one of them applied uniformly
        let mut left: Vec<usize> = (0..its.len()).collect();
        let mut drawn = vec![];
        for _ in 0..4 {
            let tot: f64 = left.iter().map(|&i| its[i].0).sum();
            let mut x = rng.r#gen::<f64>() * tot;
            let mut k = left.len() - 1;
            for (j, &i) in left.iter().enumerate() {
                x -= its[i].0;
                if x < 0.0 {
                    k = j;
                    break;
                }
            }
            drawn.push(left.remove(k));
        }
        match its[drawn[rng.gen_range(0..4)]].1 {
            It::Stat(p, c) => lv[p] += c,
            It::Eff(e) => {
                let other = slots[1 - e];
                slots[e] = loop {
                    let s = rng.gen_range(0..4);
                    if s != other && s != slots[e] {
                        break s;
                    }
                };
            }
            It::Cost(d) => cm = (cm + d).clamp(-100, 100),
            It::Nothing => {}
        }
    }
    let mut st = [0u32; 3];
    for e in 0..2 {
        let o = OPTS[base][slots[e]];
        if o < 3 {
            st[o] += lv[2 + e] as u32;
        }
    }
    Gem {
        req: 8 + base as u32 - lv[0] as u32,
        pt: lv[1] as u32,
        st,
    }
}

fn random_gem(rng: &mut StdRng) -> Gem {
    let x: f64 = rng.r#gen();
    cut(
        rng,
        if x < 0.5 {
            9
        } else if x < 0.85 {
            7
        } else {
            5
        },
    )
}

// ---------- cores ----------

// grade: 0 epic, 1 legendary, 2 relic, 3 ancient; kind: 0 order sun/moon, 1 order star, 2 chaos tier0, 3 chaos tier1
fn core(grade: u32, kind: usize) -> Core {
    let t = [
        [150., 400., 750., 767., 783., 800.],
        [100., 250., 450., 467., 483., 500.],
        [50., 100., 250., 267., 283., 300.],
        [0., 50., 150., 167., 183., 200.],
    ][kind];
    let mut c = [0.0; 21];
    for p in 10..=20 {
        let i = match p {
            10..=13 => 0,
            14..=16 => 1,
            17 => 2,
            18 => 3,
            19 => 4,
            _ => 5,
        };
        let cap = [0, 1, 5, 5][grade as usize];
        let mut v = t[i.min(cap)];
        if grade == 3 && i >= 2 {
            v += 100.0;
        }
        c[p] = v;
    }
    Core {
        energy: [9, 12, 15, 17][grade as usize],
        goal: [10, 14, 17, 17][grade as usize],
        coeff: c,
    }
}

fn configs() -> Vec<(&'static str, [Core; 6])> {
    let mk = |g: [u32; 6]| {
        [
            core(g[0], 0),
            core(g[1], 0),
            core(g[2], 1),
            core(g[3], 3),
            core(g[4], 2),
            core(g[5], 2),
        ]
    };
    vec![
        ("all ancient", mk([3; 6])),
        ("all relic", mk([2; 6])),
        ("mixed", mk([3, 2, 1, 2, 1, 0])),
    ]
}

// ---------- scoring ----------

// gem set bitmask, up to 256 gems per side
#[derive(Clone, Copy, Default, PartialEq)]
struct M([u64; 4]);

impl M {
    fn bit(i: usize) -> M {
        let mut m = M::default();
        m.0[i / 64] = 1 << (i % 64);
        m
    }
    fn has(&self, i: usize) -> bool {
        self.0[i / 64] >> (i % 64) & 1 == 1
    }
    fn none(&self) -> bool {
        self.0 == [0; 4]
    }
}

impl std::ops::BitAnd for M {
    type Output = M;
    fn bitand(self, o: M) -> M {
        M([0, 1, 2, 3].map(|i| self.0[i] & o.0[i]))
    }
}

impl std::ops::BitOr for M {
    type Output = M;
    fn bitor(self, o: M) -> M {
        M([0, 1, 2, 3].map(|i| self.0[i] | o.0[i]))
    }
}

impl std::ops::BitOrAssign for M {
    fn bitor_assign(&mut self, o: M) {
        *self = *self | o;
    }
}
#[derive(Clone, Copy, Default)]
struct Side {
    st: [u32; 3],
    cs: f64,
    masks: [M; 3],
}

fn side_of(cores: &[Core], gems: &[Gem], masks: [M; 3]) -> Side {
    let mut st = [0; 3];
    let mut cs = 1.0;
    for c in 0..3 {
        let mut pt = 0;
        for (i, g) in gems.iter().enumerate() {
            if masks[c].has(i) {
                pt += g.pt;
                for s in 0..3 {
                    st[s] += g.st[s];
                }
            }
        }
        cs = cs * (cores[c].coeff[pt as usize] + 10000.0) / 10000.0;
    }
    Side { st, cs, masks }
}

fn grid(a: &Side, b: &Side) -> f64 {
    let l = |s: usize| a.st[s] + b.st[s];
    (((a.cs * b.cs * node(l(0), 0)) / 10000.0 * node(l(1), 1)) / 10000.0 * node(l(2), 2)) / 10000.0
}

// ---------- Airplaner ----------

#[derive(Clone)]
struct GS {
    mask: M,
    st: [u32; 3],
    cc: f64,
    maxs: f64,
    mins: f64,
}

fn gs_new(idx: &[usize], gems: &[Gem], core: &Core) -> GS {
    let mut mask = M::default();
    let mut st = [0; 3];
    let mut pt = 0;
    for &i in idx {
        mask |= M::bit(i);
        pt += gems[i].pt;
        for s in 0..3 {
            st[s] += gems[i].st[s];
        }
    }
    GS {
        mask,
        st,
        cc: core.coeff[pt as usize],
        maxs: -1.0,
        mins: -1.0,
    }
}

fn possible_sets(core: &Core, gems: &[Gem], goal: u32, fixed: bool) -> Vec<GS> {
    let n = gems.len();
    let mut g: Vec<usize> = (0..n).collect();
    g.sort_by_key(|&i| gems[i].req);
    let (e, p) = (core.energy as i32, goal as i32);
    let r = |i: usize| gems[g[i]].req as i32;
    let q = |i: usize| gems[g[i]].pt as i32;
    let mut out = vec![];
    if p == 0 {
        out.push(gs_new(&[], gems, core));
    }
    for i in 0..n {
        let (ei, pi) = (e - r(i), q(i));
        if pi >= p && ei >= 0 {
            out.push(gs_new(&[g[i]], gems, core));
        }
        if fixed && ei < 0 {
            break;
        }
        if ei < 3 {
            if fixed {
                continue;
            }
            break;
        }
        if pi + 15 < p {
            continue;
        }
        for j in i + 1..n {
            let (ej, pj) = (ei - r(j), pi + q(j));
            if pj >= p && ej >= 0 {
                out.push(gs_new(&[g[i], g[j]], gems, core));
            }
            if ej < 0 {
                break;
            }
            if ej < 3 || pj + 10 < p {
                continue;
            }
            for k in j + 1..n {
                let (ek, pk) = (ej - r(k), pj + q(k));
                if pk >= p && ek >= 0 {
                    out.push(gs_new(&[g[i], g[j], g[k]], gems, core));
                }
                if ek < 0 {
                    break;
                }
                if ek < 3 || pk + 5 < p {
                    continue;
                }
                for m in k + 1..n {
                    let (el, pl) = (ek - r(m), pk + q(m));
                    if el < 0 {
                        break;
                    }
                    if pl >= p {
                        out.push(gs_new(&[g[i], g[j], g[k], g[m]], gems, core));
                    }
                }
            }
        }
    }
    out
}

fn score_map(k: u32, maxl: u32) -> Vec<(f64, f64)> {
    (0..=maxl)
        .map(|v| {
            let (mut lo, mut hi) = (100.0f64, 0.0f64);
            for base in 0..=maxl - v {
                let x = ((((base + v) * k) / 120) as f64 + 10000.0)
                    / (((base * k) / 120) as f64 + 10000.0);
                hi = hi.max(x);
                lo = lo.min(x);
            }
            (lo, hi)
        })
        .collect()
}

type Maps = [Vec<(f64, f64)>; 3];

fn bounds(maps: &Maps, st: [u32; 3], cs: f64) -> (f64, f64) {
    let hi = cs * maps[0][st[0] as usize].1 * maps[1][st[1] as usize].1 * maps[2][st[2] as usize].1;
    let lo = cs * maps[0][st[0] as usize].0 * maps[1][st[1] as usize].0 * maps[2][st[2] as usize].0;
    (lo, hi)
}

fn best_packs(mut gssl: Vec<Vec<GS>>, maps: &Maps) -> Vec<Side> {
    for gss in gssl.iter_mut() {
        gss.sort_by(|a, b| b.maxs.partial_cmp(&a.maxs).unwrap());
    }
    let (g1, g2, g3) = (&gssl[0], &gssl[1], &gssl[2]);
    let first = |gs: &Vec<GS>| if gs.is_empty() { 1.0 } else { gs[0].maxs };
    let (gm2, gm3) = (first(g2), first(g3));
    let end = |gss: &Vec<GS>, thr: f64| gss.partition_point(|g| g.maxs >= thr);
    let mut ans: HashMap<([u32; 3], u64), (Side, f64)> = HashMap::new();
    let mut tmin = 0.0f64;
    for a in g1 {
        if a.maxs * gm2 * gm3 < tmin {
            break;
        }
        for b in &g2[..end(g2, tmin / (a.maxs * gm3))] {
            if !(b.mask & a.mask).none() {
                continue;
            }
            if a.maxs * b.maxs * gm3 < tmin {
                break;
            }
            let ab = a.mask | b.mask;
            for c in &g3[..end(g3, tmin / (a.maxs * b.maxs))] {
                if !(c.mask & ab).none() {
                    continue;
                }
                if a.maxs * b.maxs * c.maxs < tmin {
                    break;
                }
                let st = [0, 1, 2].map(|s| a.st[s] + b.st[s] + c.st[s]);
                let cs = ((((a.cc + 10000.0) / 10000.0) * (b.cc + 10000.0)) / 10000.0
                    * (c.cc + 10000.0))
                    / 10000.0;
                let (lo, hi) = bounds(maps, st, cs);
                if hi > tmin {
                    ans.entry((st, cs.to_bits())).or_insert((
                        Side {
                            st,
                            cs,
                            masks: [a.mask, b.mask, c.mask],
                        },
                        hi,
                    ));
                }
                if lo > tmin {
                    tmin = lo;
                }
            }
        }
    }
    let mut v: Vec<(Side, f64)> = ans.into_values().filter(|e| e.1 >= tmin).collect();
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    v.into_iter().map(|e| e.0).collect()
}

struct Packed {
    score: f64,
    sides: [Side; 2],
    feasible: bool,
}

fn airplaner(cores: &[Core; 6], gems: &[Vec<Gem>; 2], use_goals: bool, fixed: bool) -> Packed {
    let gssl: Vec<Vec<GS>> = (0..6)
        .map(|c| {
            possible_sets(
                &cores[c],
                &gems[c / 3],
                if use_goals { cores[c].goal } else { 0 },
                fixed,
            )
        })
        .collect();
    let mut maxl = [0u32; 3];
    for gss in &gssl {
        for s in 0..3 {
            maxl[s] += gss.iter().map(|g| g.st[s]).max().unwrap_or(0);
        }
    }
    let maps: Maps = [0, 1, 2].map(|s| score_map(KS[s], maxl[s]));
    let mut gssl = gssl;
    for gss in gssl.iter_mut() {
        for g in gss.iter_mut() {
            let (lo, hi) = bounds(&maps, g.st, (g.cc + 10000.0) / 10000.0);
            g.mins = lo;
            g.maxs = hi;
        }
    }
    let chaos = gssl.split_off(3);
    let lists = [best_packs(gssl, &maps), best_packs(chaos, &maps)];
    let empty = Side {
        cs: 1.0,
        ..Default::default()
    };
    let pick = |l: &Vec<Side>| l.first().copied().unwrap_or(empty);
    let mut best = (
        grid(&pick(&lists[0]), &pick(&lists[1])),
        [pick(&lists[0]), pick(&lists[1])],
    );
    for a in &lists[0] {
        for b in &lists[1] {
            let s = grid(a, b);
            if s > best.0 {
                best = (s, [*a, *b]);
            }
        }
    }
    Packed {
        score: best.0,
        sides: best.1,
        feasible: !lists[0].is_empty() && !lists[1].is_empty(),
    }
}

// ---------- loseii-style greedy ----------

fn core_dp(core: &Core, gems: &[Gem], used: M, w: [f64; 3], tax: bool) -> (M, f64) {
    let e = core.energy as usize;
    let idx = |c: usize, en: usize, p: usize| (c * (e + 1) + en) * 21 + p;
    let size = 5 * (e + 1) * 21;
    let free: Vec<usize> = (0..gems.len()).filter(|&i| !used.has(i)).collect();
    let mut dp = vec![f64::NEG_INFINITY; size];
    dp[0] = 0.0;
    let mut take: Vec<Vec<bool>> = vec![];
    for &i in &free {
        let g = gems[i];
        let val: f64 = (0..3).map(|s| w[s] * g.st[s] as f64).sum();
        let mut t = vec![false; size];
        for c in (0..4).rev() {
            for en in (0..=e).rev() {
                for p in 0..21 - g.pt as usize {
                    let v = dp[idx(c, en, p)];
                    let ne = en + g.req as usize;
                    if v == f64::NEG_INFINITY || ne > e {
                        continue;
                    }
                    let j = idx(c + 1, ne, p + g.pt as usize);
                    if v + val > dp[j] {
                        dp[j] = v + val;
                        t[j] = true;
                    }
                }
            }
        }
        take.push(t);
    }
    let (mut bs, mut bv) = (0, f64::NEG_INFINITY);
    for c in 0..5 {
        for en in 0..=e {
            for p in 0..21 {
                // loseii's objective-only tax on cores under 17: -3% / -6% / -9% of total damage
                let t = if !tax || p >= 17 {
                    1.0
                } else if p >= 14 {
                    0.97
                } else if p >= 10 {
                    0.94
                } else {
                    0.91
                };
                let v = dp[idx(c, en, p)] + (t * (1.0 + core.coeff[p] / 10000.0)).ln();
                if v > bv {
                    bv = v;
                    bs = idx(c, en, p);
                }
            }
        }
    }
    // backtrack: the last gem that wrote a state is the one its final value came from
    let mut mask = M::default();
    let (mut c, mut en, mut p) = (bs / 21 / (e + 1), bs / 21 % (e + 1), bs % 21);
    for k in (0..free.len()).rev() {
        if c == 0 {
            break;
        }
        if take[k][idx(c, en, p)] {
            let g = gems[free[k]];
            mask |= M::bit(free[k]);
            c -= 1;
            en -= g.req as usize;
            p -= g.pt as usize;
        }
    }
    (mask, bv)
}

fn greedy_side(cores: &[Core], gems: &[Gem], w: [f64; 3], tax: bool) -> [M; 3] {
    let perms = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let mut best = (f64::NEG_INFINITY, [M::default(); 3]);
    for pm in perms {
        let (mut used, mut obj, mut masks) = (M::default(), 0.0, [M::default(); 3]);
        for &c in &pm {
            let (m, v) = core_dp(&cores[c], gems, used, w, tax);
            masks[c] = m;
            used |= m;
            obj += v;
        }
        if obj > best.0 {
            best = (obj, masks);
        }
    }
    best.1
}

fn weights(l: [u32; 3]) -> [f64; 3] {
    // smooth d ln(node)/d level at the given totals
    [0, 1, 2].map(|s| KS[s] as f64 / 120.0 / 1e4 / (1.0 + KS[s] as f64 * l[s] as f64 / 120.0 / 1e4))
}

fn greedy(cores: &[Core; 6], gems: &[Vec<Gem>; 2], passes: usize, tax: bool) -> Packed {
    let mut l = [60u32; 3];
    let mut best: Option<Packed> = None;
    for _ in 0..passes {
        let w = weights(l);
        let sides = [0, 1].map(|h| {
            side_of(
                &cores[h * 3..h * 3 + 3],
                &gems[h],
                greedy_side(&cores[h * 3..h * 3 + 3], &gems[h], w, tax),
            )
        });
        let score = grid(&sides[0], &sides[1]);
        l = [0, 1, 2].map(|s| sides[0].st[s] + sides[1].st[s]);
        if best.as_ref().is_none_or(|b| score > b.score) {
            best = Some(Packed {
                score,
                sides,
                feasible: true,
            });
        }
    }
    best.unwrap()
}

// ---------- brute force ----------

fn subsets(core: &Core, gems: &[Gem]) -> Vec<M> {
    fn rec(gems: &[Gem], start: usize, left: i32, cnt: usize, mask: M, out: &mut Vec<M>) {
        out.push(mask);
        if cnt == 4 {
            return;
        }
        for i in start..gems.len() {
            if gems[i].req as i32 <= left {
                rec(
                    gems,
                    i + 1,
                    left - gems[i].req as i32,
                    cnt + 1,
                    mask | M::bit(i),
                    out,
                );
            }
        }
    }
    let mut out = vec![];
    rec(gems, 0, core.energy as i32, 0, M::default(), &mut out);
    out
}

fn brute(cores: &[Core; 6], gems: &[Vec<Gem>; 2]) -> f64 {
    let sides: Vec<Vec<Side>> = (0..2)
        .map(|h| {
            let cs = &cores[h * 3..h * 3 + 3];
            let sets: Vec<Vec<M>> = cs.iter().map(|c| subsets(c, &gems[h])).collect();
            let mut seen: HashMap<([u32; 3], u64), Side> = HashMap::new();
            for &a in &sets[0] {
                for &b in &sets[1] {
                    if !(a & b).none() {
                        continue;
                    }
                    for &c in &sets[2] {
                        if !(c & (a | b)).none() {
                            continue;
                        }
                        let s = side_of(cs, &gems[h], [a, b, c]);
                        seen.entry((s.st, s.cs.to_bits())).or_insert(s);
                    }
                }
            }
            // Pareto filter: score rises in cs and every stat
            let mut v: Vec<Side> = seen.into_values().collect();
            v.sort_by(|a, b| b.cs.partial_cmp(&a.cs).unwrap());
            let mut keep: Vec<Side> = vec![];
            for s in v {
                if !keep
                    .iter()
                    .any(|k| k.cs >= s.cs && (0..3).all(|i| k.st[i] >= s.st[i]))
                {
                    keep.push(s);
                }
            }
            keep
        })
        .collect();
    let mut best = 0.0f64;
    for a in &sides[0] {
        for b in &sides[1] {
            best = best.max(grid(a, b));
        }
    }
    best
}

// ---------- experiments ----------

fn pool(rng: &mut StdRng, n: usize) -> [Vec<Gem>; 2] {
    [
        (0..n).map(|_| random_gem(rng)).collect(),
        (0..n).map(|_| random_gem(rng)).collect(),
    ]
}

fn equipped(cores: &[Core; 6], gems: &[Vec<Gem>; 2]) -> [Vec<Gem>; 2] {
    let p = airplaner(cores, gems, false, true);
    [0, 1].map(|h| {
        let m = p.sides[h].masks[0] | p.sides[h].masks[1] | p.sides[h].masks[2];
        gems[h]
            .iter()
            .enumerate()
            .filter(|(i, _)| m.has(*i))
            .map(|(_, g)| *g)
            .collect()
    })
}

fn check() {
    // per-core DP vs brute force over one core's subsets (value, and the mask it returns)
    for (_, cores) in configs() {
        for seed in 0..300u64 {
            let mut rng = StdRng::seed_from_u64(seed);
            let gems = pool(&mut rng, 9)[0].clone();
            let used = M([rng.r#gen::<u64>() & 0x1ff & rng.r#gen::<u64>(), 0, 0, 0]);
            let w = weights([
                rng.gen_range(0..120),
                rng.gen_range(0..120),
                rng.gen_range(0..120),
            ]);
            for c in &cores {
                let val = |m: M| {
                    let (mut v, mut p) = (0.0, 0);
                    for (i, g) in gems.iter().enumerate() {
                        if m.has(i) {
                            v += (0..3).map(|s| w[s] * g.st[s] as f64).sum::<f64>();
                            p += g.pt;
                        }
                    }
                    let t = if p >= 17 {
                        1.0
                    } else if p >= 14 {
                        0.97
                    } else if p >= 10 {
                        0.94
                    } else {
                        0.91
                    };
                    v + (t * (1.0 + c.coeff[p as usize] / 10000.0)).ln()
                };
                let best = subsets(c, &gems)
                    .into_iter()
                    .filter(|m| (*m & used).none())
                    .map(val)
                    .fold(f64::NEG_INFINITY, f64::max);
                let (m, v) = core_dp(c, &gems, used, w, true);
                assert!(
                    (v - best).abs() < 1e-12 && (val(m) - v).abs() < 1e-12 && (m & used).none(),
                    "core_dp mismatch"
                );
            }
        }
    }
    println!("core_dp matches brute force on 2700 cores");
    // brute force vs Airplaner (as written and fixed) on small random pools
    for (name, cores) in configs() {
        for n in [6usize, 8, 10] {
            let res: Vec<(f64, f64, f64, f64)> = (0..100u64)
                .into_par_iter()
                .map(|seed| {
                    let mut rng = StdRng::seed_from_u64(seed * 1000 + n as u64);
                    let gems = pool(&mut rng, n);
                    (
                        brute(&cores, &gems),
                        airplaner(&cores, &gems, false, false).score,
                        airplaner(&cores, &gems, false, true).score,
                        greedy(&cores, &gems, 2, true).score,
                    )
                })
                .collect();
            let bad = |f: fn(&(f64, f64, f64, f64)) -> f64| {
                res.iter()
                    .filter(|r| (f(r) / r.0 - 1.0).abs() > 1e-12)
                    .count()
            };
            let gl = res
                .iter()
                .map(|r| (1.0 - r.3 / r.0) * 100.0)
                .fold(0.0f64, f64::max);
            let gm = res.iter().map(|r| (1.0 - r.3 / r.0) * 100.0).sum::<f64>() / 100.0;
            println!(
                "{name:12} n={n:2}: as written off in {:3}/100, fixed off in {:3}/100, greedy off in {:3}/100 (mean {gm:.3}%, max {gl:.3}%)",
                bad(|r| r.1),
                bad(|r| r.2),
                bad(|r| r.3)
            );
        }
    }
}

fn stats(xs: &mut Vec<f64>) -> String {
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let exact = xs.iter().filter(|&&x| x < 1e-9).count() as f64 / n * 100.0;
    format!(
        "{exact:5.1}% exact, mean {mean:.4}, p95 {:.4}, max {:.4}",
        xs[(n * 0.95).ceil() as usize - 1],
        xs[xs.len() - 1]
    )
}

fn bench(args: &[String]) {
    let reps: u64 = args.first().map(|s| s.parse().unwrap()).unwrap_or(100);
    // scenarios: (label, history pool per side that the equipped grid came from, new gems per side, fresh pool)
    let scen: Vec<(String, usize, usize)> = vec![
        ("equipped + 1 new".into(), 40, 1),
        ("equipped + 5 new".into(), 40, 5),
        ("equipped + 15 new".into(), 40, 15),
        ("equipped + 30 new".into(), 40, 30),
        ("fresh 20".into(), 0, 20),
        ("fresh 40".into(), 0, 40),
        ("fresh 60".into(), 0, 60),
    ];
    for (name, cores) in configs() {
        println!("\n## {name}");
        println!(
            "loss = % of ark grid CP factor below the exact optimum; times are ms per solve (native, one thread)"
        );
        for (label, hist, k) in &scen {
            let rows: Vec<[f64; 8]> = (0..reps)
                .into_par_iter()
                .map(|seed| {
                    let mut rng =
                        StdRng::seed_from_u64(seed * 7919 + *k as u64 * 31 + *hist as u64);
                    let mut gems = if *hist > 0 {
                        equipped(&cores, &pool(&mut rng, *hist))
                    } else {
                        [vec![], vec![]]
                    };
                    for h in 0..2 {
                        gems[h].extend((0..*k).map(|_| random_gem(&mut rng)));
                    }
                    let t = Instant::now();
                    let ex = airplaner(&cores, &gems, false, true);
                    let t_ex = t.elapsed().as_secs_f64() * 1e3;
                    let t = Instant::now();
                    let asw = airplaner(&cores, &gems, false, false);
                    let t_asw = t.elapsed().as_secs_f64() * 1e3;
                    let t = Instant::now();
                    let goals = airplaner(&cores, &gems, true, false);
                    let t_goals = t.elapsed().as_secs_f64() * 1e3;
                    let t = Instant::now();
                    let g1 = greedy(&cores, &gems, 2, true);
                    let t_g1 = t.elapsed().as_secs_f64() * 1e3;
                    let g2 = greedy(&cores, &gems, 2, false);
                    let loss = |p: &Packed| (1.0 - p.score / ex.score) * 100.0;
                    [
                        loss(&asw),
                        if goals.feasible {
                            loss(&goals)
                        } else {
                            f64::NAN
                        },
                        loss(&g1),
                        loss(&g2),
                        t_ex,
                        t_asw,
                        t_goals,
                        t_g1,
                    ]
                })
                .collect();
            let col = |i: usize| {
                rows.iter()
                    .map(|r| r[i])
                    .filter(|x| !x.is_nan())
                    .collect::<Vec<_>>()
            };
            let tm = |i: usize| {
                let mut v = col(i);
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                format!("median {:.2}, max {:.1}", v[v.len() / 2], v[v.len() - 1])
            };
            let infeasible = rows.iter().filter(|r| r[1].is_nan()).count();
            println!(
                "\n### {label} ({} gems per side)",
                if *hist > 0 {
                    format!("<=12+{k}")
                } else {
                    k.to_string()
                }
            );
            println!("- Airplaner goal 0 as written: {}", stats(&mut col(0)));
            println!(
                "- Airplaner default goals (10/14/17): {} (no answer on {infeasible}/{reps})",
                if infeasible < reps as usize {
                    stats(&mut col(1))
                } else {
                    "-".into()
                }
            );
            println!("- loseii-style greedy (with tax): {}", stats(&mut col(2)));
            println!("- greedy without tax: {}", stats(&mut col(3)));
            println!(
                "- time exact (goal 0, fixed): {}; default goals: {}; greedy: {}",
                tm(4),
                tm(6),
                tm(7)
            );
        }
    }
}

// ---------- inventory: does keeping unequipped cut gems pay? ----------

// a dominates b: no worse on cost, points and every DPS stat; ties broken by index
fn dominates(a: &Gem, b: &Gem, ia: usize, ib: usize) -> bool {
    let ge = a.req <= b.req && a.pt >= b.pt && (0..3).all(|s| a.st[s] >= b.st[s]);
    let eq = a.req == b.req && a.pt == b.pt && a.st == b.st;
    ge && (!eq || ia < ib)
}

fn dom_counts(gems: &[Gem]) -> Vec<usize> {
    (0..gems.len())
        .map(|b| {
            (0..gems.len())
                .filter(|&a| a != b && dominates(&gems[a], &gems[b], a, b))
                .count()
        })
        .collect()
}

// a gem with 12+ dominators never appears in an optimal side (12 slots): exact
fn prune(gems: &[Gem]) -> Vec<Gem> {
    let d = dom_counts(gems);
    gems.iter()
        .zip(d)
        .filter(|(_, d)| *d < 12)
        .map(|(g, _)| *g)
        .collect()
}

// best `keep` by fewest dominators, then by stat total
fn top(gems: &[Gem], keep: usize) -> Vec<Gem> {
    let d = dom_counts(gems);
    let mut i: Vec<usize> = (0..gems.len()).collect();
    i.sort_by_key(|&k| {
        (
            d[k],
            std::cmp::Reverse(gems[k].pt + gems[k].st.iter().sum::<u32>()),
        )
    });
    i.into_iter().take(keep).map(|k| gems[k]).collect()
}

fn exact(cores: &[Core; 6], gems: &[Vec<Gem>; 2]) -> (f64, [Vec<Gem>; 2]) {
    let pr = [prune(&gems[0]), prune(&gems[1])];
    assert!(
        pr[0].len() <= 256 && pr[1].len() <= 256,
        "masks are 256 bits"
    );
    let p = airplaner(cores, &pr, false, true);
    let used = [0, 1].map(|h| {
        let m = p.sides[h].masks[0] | p.sides[h].masks[1] | p.sides[h].masks[2];
        pr[h]
            .iter()
            .enumerate()
            .filter(|(i, _)| m.has(*i))
            .map(|(_, g)| *g)
            .collect()
    });
    (p.score, used)
}

fn inventory(args: &[String]) {
    let reps: u64 = args.first().map(|s| s.parse().unwrap()).unwrap_or(100);
    let hist = 200usize;
    let keeps = [100usize, 50, 30];
    // pruning is exact: check against the unpruned packer on 40-gem pools first
    for (_, cores) in configs() {
        for seed in 0..50u64 {
            let gems = pool(&mut StdRng::seed_from_u64(seed), 40);
            let a = airplaner(&cores, &gems, false, true).score;
            assert!(
                (exact(&cores, &gems).0 / a - 1.0).abs() < 1e-12,
                "pruning changed the optimum"
            );
        }
    }
    println!("pruning (12 dominators) matches the unpruned optimum on 150 pools of 40 per side");
    for (name, cores) in configs() {
        println!(
            "\n## {name}: {hist} cut per side, keep the top 100 / 50 / 30 by fewest dominators"
        );
        for k in [5usize, 10, 20] {
            let rows: Vec<[f64; 8]> = (0..reps)
                .into_par_iter()
                .map(|seed| {
                    let mut rng = StdRng::seed_from_u64(seed * 104729 + k as u64);
                    let h = pool(&mut rng, hist);
                    let (old, eq) = exact(&cores, &h);
                    let survivors = (prune(&h[0]).len() + prune(&h[1]).len()) as f64 / 2.0;
                    let new: [Vec<Gem>; 2] =
                        [0, 1].map(|_| (0..k).map(|_| random_gem(&mut rng)).collect());
                    let with = |base: [Vec<Gem>; 2]| {
                        let g = [0, 1]
                            .map(|s| base[s].iter().chain(&new[s]).copied().collect::<Vec<_>>());
                        exact(&cores, &g).0
                    };
                    let all = with(h.clone());
                    let tk = keeps.map(|kp| with([top(&h[0], kp), top(&h[1], kp)]));
                    let equipped = with(eq);
                    [
                        old,
                        all,
                        equipped,
                        survivors,
                        (all > equipped * (1.0 + 1e-12)) as u8 as f64,
                        tk[0],
                        tk[1],
                        tk[2],
                    ]
                })
                .collect();
            let n = reps as f64;
            let mean = |f: &dyn Fn(&[f64; 8]) -> f64| rows.iter().map(|r| f(r)).sum::<f64>() / n;
            let max = |f: &dyn Fn(&[f64; 8]) -> f64| rows.iter().map(|r| f(r)).fold(0.0, f64::max);
            let pct = |a: f64, b: f64| (a / b - 1.0) * 100.0;
            let lost = |r: &[f64; 8]| pct(r[1], r[2]);
            let gain = |r: &[f64; 8]| pct(r[1], r[0]);
            let captured: f64 = rows.iter().map(|r| pct(r[2], r[0])).sum::<f64>()
                / rows.iter().map(|r| pct(r[1], r[0])).sum::<f64>();
            println!("\n### {k} new gems per side");
            println!(
                "- gems surviving the 12-dominator prune per side: mean {:.1}, max {:.0}",
                mean(&|r| r[3]),
                max(&|r| r[3])
            );
            println!(
                "- CP gain from the new gems, full inventory: mean {:.3}%, max {:.3}%",
                mean(&gain),
                max(&gain)
            );
            for (j, kp) in keeps.iter().enumerate() {
                let l = |r: &[f64; 8]| pct(r[1], r[5 + j]);
                println!(
                    "- top {kp} vs full inventory: mean loss {:.4}%, max {:.4}%, worse in {:.0}%",
                    mean(&l),
                    max(&l),
                    mean(&|r| (l(r) > 1e-10) as u8 as f64) * 100.0
                );
            }
            println!(
                "- equipped 24 only vs full inventory: mean loss {:.3}%, max {:.3}%, worse in {:.0}% of accounts; captures {:.1}% of the summed gain",
                mean(&lost),
                max(&lost),
                mean(&|r| r[4]) * 100.0,
                captured * 100.0
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("check") => check(),
        Some("bench") => bench(&args[1..]),
        Some("airplaner-prof") => pack_prof(),
        Some("pack-check") => pack::check(),
        Some("pack-chain") => pack::chain(),
        Some("pair-time") => cut::two::look::fast::pair_time(),
        Some("pack-use") => cut::two::look::fast::pack_use(),
        Some("pack-prof") => pack::prof(&args[1..]),
        Some("inventory") => inventory(&args[1..]),
        Some("cut-check") => cut::check(),
        Some("cut-prof") => cut::prof(),
        Some("cut-time") => cut::timing(&args[1..]),
        Some("two") => cut::two::run(&args[1..]),
        Some("two-check") => cut::two::check(),
        Some("look") => cut::two::look::run(&args[1..]),
        Some("look-sim") => cut::two::look::sim(&args[1..]),
        Some("sim-noise") => cut::two::look::noise(&args[1..]),
        Some("anchors") => cut::two::look::anchors(&args[1..]),
        Some("baseline") => cut::two::look::baseline(&args[1..]),
        Some("fast-prof") => cut::two::look::fast::prof(&args[1..]),
        _ => println!(
            "usage: gem-pack check | bench [reps] | inventory [reps] | cut-check | cut-time [seeds] | two [seeds] | two-check | look [seeds] | look-sim [plays] | sim-noise [plays] [max gems] | anchors [seeds] | baseline <gems> <plays> <G> [scenario] | fast-prof [all] | airplaner-prof | pack-check | pack-prof [tol] | pack-use | pair-time | pack-chain"
        ),
    }
}

// where Airplaner's time goes: per stage, on equipped grids plus k new gems per side
fn pack_prof() {
    for (name, cores) in configs() {
        for k in [1usize, 2, 15, 30, 100] {
            let mut t = [0.0f64; 3];
            let (mut nsets, mut nlist, mut ngems) = (0usize, 0usize, 0usize);
            let reps = 200u64;
            for seed in 0..reps {
                let mut rng = StdRng::seed_from_u64(seed * 31 + k as u64);
                let mut gems = equipped(&cores, &pool(&mut rng, 40));
                for h in 0..2 {
                    gems[h].extend((0..k).map(|_| random_gem(&mut rng)));
                    gems[h] = prune(&gems[h]);
                    ngems += gems[h].len();
                }
                let t0 = Instant::now();
                let gssl: Vec<Vec<GS>> = (0..6)
                    .map(|c| possible_sets(&cores[c], &gems[c / 3], 0, true))
                    .collect();
                let mut maxl = [0u32; 3];
                for gss in &gssl {
                    for s in 0..3 {
                        maxl[s] += gss.iter().map(|g| g.st[s]).max().unwrap_or(0);
                    }
                }
                let maps: Maps = [0, 1, 2].map(|s| score_map(KS[s], maxl[s]));
                let mut gssl = gssl;
                for gss in gssl.iter_mut() {
                    nsets += gss.len();
                    for g in gss.iter_mut() {
                        let (lo, hi) = bounds(&maps, g.st, (g.cc + 10000.0) / 10000.0);
                        g.mins = lo;
                        g.maxs = hi;
                    }
                }
                let t1 = Instant::now();
                let chaos = gssl.split_off(3);
                let lists = [best_packs(gssl, &maps), best_packs(chaos, &maps)];
                let t2 = Instant::now();
                let mut best = 0.0f64;
                for a in &lists[0] {
                    for b in &lists[1] {
                        best = best.max(grid(a, b));
                    }
                }
                nlist += lists[0].len() + lists[1].len();
                let t3 = Instant::now();
                assert!(
                    (best / airplaner(&cores, &gems, false, true).score - 1.0).abs() < 1e-12
                        || lists[0].is_empty()
                        || lists[1].is_empty()
                );
                t[0] += (t1 - t0).as_secs_f64();
                t[1] += (t2 - t1).as_secs_f64();
                t[2] += (t3 - t2).as_secs_f64();
            }
            let r = reps as f64;
            println!(
                "{name:12} equipped + {k:3} per side ({:.0} gems per side after prune): sets {:.3} ms ({:.0} sets over 6 cores), side B&B {:.3} ms, cross {:.3} ms ({:.0} side packs kept)",
                ngems as f64 / r / 2.0,
                t[0] / r * 1e3,
                nsets as f64 / r,
                t[1] / r * 1e3,
                t[2] / r * 1e3,
                nlist as f64 / r
            );
        }
    }
}
