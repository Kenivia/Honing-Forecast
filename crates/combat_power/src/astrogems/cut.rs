// One gem cut against a fixed grid (myopic), exactly: score = %CP gain of repacking the equipped
// 24 plus this gem, minus gold / G. After seeing the 4 options: process, reroll or stop.
// Mechanics as ignored/astrogem/cut/cut_dp.py except the cost stack: n starts at 1, a process
// costs 900 * 2^(n-1) gold (0 at n = 0), +100% adds a stack, -100% removes one (not offered at 0).
use super::*;
use std::sync::{Mutex, OnceLock};

const RC: usize = 6; // rerolls held, capped
const NN: usize = 10; // cost stacks 0..=9 (at most 8 increases in 9 turns)
// turns, rerolls (the paid one treated as free)
const RARITIES: [(usize, usize, &str); 3] = [(9, 3, "epic"), (7, 2, "rare"), (5, 1, "uncommon")];

fn gold(n: usize) -> f64 {
    if n == 0 {
        0.0
    } else {
        900.0 * (1u64 << (n - 1)) as f64
    }
}

#[derive(Clone, Copy)]
enum Op {
    Stat(usize, i32),
    Eff(usize),
    Up,
    Down,
    Reroll(usize),
    Nothing,
}

// per draw-table signature: the ops on offer, their weight class, and the class tables
struct Sub {
    ops: Vec<Op>,
    cls: Vec<usize>,
    tab: &'static Tab,
}

// A 4-subset's chance depends only on its 4 weights and the total, and there are 8 weights.
// p4[((a * 8 + b) * 8 + c) * 8 + d]: chance of a given set of items of those classes;
// incl[k]: chance a given item of class k is the one applied.
struct Tab {
    p4: Vec<f64>,
    incl: [f64; 8],
}

const WS: [f64; 8] = [11.65, 4.40, 1.75, 0.45, 3.00, 3.25, 2.5, 0.75];

// lv: willpower efficiency, points, effect 1, effect 2; sl: effect slots (indices into OPTS[base])
type St = ([i32; 4], [usize; 2], usize, usize); // lv, sl, cost stacks, rerolls

fn li(lv: [i32; 4]) -> usize {
    lv.iter().fold(0, |a, &l| a * 5 + (l - 1) as usize)
}

fn lv_of(mut i: usize) -> [i32; 4] {
    let mut lv = [0; 4];
    for p in (0..4).rev() {
        lv[p] = (i % 5) as i32 + 1;
        i /= 5;
    }
    lv
}

fn ti(lv: [i32; 4], sl: [usize; 2]) -> usize {
    li(lv) * 16 + sl[0] * 4 + sl[1]
}

// Same value under relabelling: the two effects swapped (levels with them), or the two support
// options (slots 2, 3) swapped. Rerolling an effect lands on one of the two options neither
// effect holds, which only depends on which labels are held, so both maps keep the dynamics.
fn canon(lv: [i32; 4], sl: [usize; 2]) -> usize {
    let sw = |x: usize| [0, 1, 3, 2][x];
    let l2 = [lv[0], lv[1], lv[3], lv[2]];
    [
        ti(lv, sl),
        ti(lv, sl.map(sw)),
        ti(l2, [sl[1], sl[0]]),
        ti(l2, [sw(sl[1]), sw(sl[0])]),
    ]
    .into_iter()
    .min()
    .unwrap()
}

// dense class id of each (lv, sl) under `canon`, and the class count
fn classes() -> &'static (Vec<u32>, usize) {
    static C: OnceLock<(Vec<u32>, usize)> = OnceLock::new();
    C.get_or_init(|| {
        let mut id = vec![u32::MAX; 10000];
        let mut n = 0;
        for i in 0..625 {
            for sl in slot_pairs() {
                let c = canon(lv_of(i), sl);
                if id[c] == u32::MAX {
                    id[c] = n as u32;
                    n += 1;
                }
                id[ti(lv_of(i), sl)] = id[c];
            }
        }
        (id, n)
    })
}

fn seq4(w: [f64; 4], tot: f64) -> f64 {
    let mut q = 0.0;
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                if a == b || c == a || c == b {
                    continue;
                }
                let (mut x, mut left) = (1.0, tot);
                for m in [w[a], w[b], w[c], w[6 - a - b - c]] {
                    x *= m / left;
                    left -= m;
                }
                q += x;
            }
        }
    }
    q
}

// chance a given item is never drawn, with `cnt` other items per class left
fn miss(cnt: &mut [usize; 8], left: f64, depth: usize) -> f64 {
    if depth == 4 {
        return 1.0;
    }
    let mut out = 0.0;
    for m in 0..8 {
        if cnt[m] > 0 {
            let q = cnt[m] as f64 * WS[m] / left;
            cnt[m] -= 1;
            out += q * miss(cnt, left - WS[m], depth + 1);
            cnt[m] += 1;
        }
    }
    out
}

fn tab(counts: [usize; 8]) -> &'static Tab {
    static T: OnceLock<Mutex<HashMap<[usize; 8], &'static Tab>>> = OnceLock::new();
    let m = T.get_or_init(Default::default);
    if let Some(t) = m.lock().unwrap().get(&counts) {
        return t;
    }
    let tot: f64 = (0..8).map(|k| counts[k] as f64 * WS[k]).sum();
    let mut p4 = vec![0.0; 4096];
    for (i, p) in p4.iter_mut().enumerate() {
        let c = [i >> 9, (i >> 6) & 7, (i >> 3) & 7, i & 7];
        if (0..8).all(|k| c.iter().filter(|&&x| x == k).count() <= counts[k]) {
            *p = seq4(c.map(|k| WS[k]), tot);
        }
    }
    let mut incl = [0.0; 8];
    for k in 0..8 {
        if counts[k] > 0 {
            let mut cnt = counts;
            cnt[k] -= 1;
            incl[k] = (1.0 - miss(&mut cnt, tot, 0)) / 4.0;
        }
    }
    let t = Box::leak(Box::new(Tab { p4, incl }));
    m.lock().unwrap().insert(counts, t);
    t
}

fn sub(lv: [i32; 4], down: bool, last: bool) -> &'static Sub {
    static C: OnceLock<Vec<OnceLock<Sub>>> = OnceLock::new();
    let c = C.get_or_init(|| (0..625 * 4).map(|_| OnceLock::new()).collect());
    c[(li(lv) * 2 + down as usize) * 2 + last as usize].get_or_init(|| build_sub(lv, down, last))
}

// 4 distinct ops drawn by weight without replacement, one of them applied
fn build_sub(lv: [i32; 4], down: bool, last: bool) -> Sub {
    let mut its: Vec<(f64, Op)> = vec![];
    for p in 0..4 {
        for &(ch, w) in &STAT_CHANGES {
            if (1..=5).contains(&(lv[p] + ch)) {
                its.push((w, Op::Stat(p, ch)));
            }
        }
    }
    its.extend([(3.25, Op::Eff(0)), (3.25, Op::Eff(1)), (1.75, Op::Nothing)]);
    if !last {
        its.push((1.75, Op::Up));
        if down {
            its.push((1.75, Op::Down));
        }
        its.extend([(2.5, Op::Reroll(1)), (0.75, Op::Reroll(2))]);
    }
    let cls: Vec<usize> = its
        .iter()
        .map(|x| WS.iter().position(|&w| w == x.0).unwrap())
        .collect();
    let mut counts = [0; 8];
    for &k in &cls {
        counts[k] += 1;
    }
    Sub {
        ops: its.iter().map(|x| x.1).collect(),
        cls,
        tab: tab(counts),
    }
}

fn kids(op: Op, s: St) -> ([St; 2], usize) {
    let (mut lv, sl, n, r) = s;
    match op {
        Op::Stat(p, c) => {
            lv[p] += c;
            ([(lv, sl, n, r); 2], 1)
        }
        // the effect moves to one of the 2 options neither effect holds
        Op::Eff(e) => {
            let mut out = [s; 2];
            let mut k = 0;
            for x in 0..4 {
                if x != sl[0] && x != sl[1] {
                    out[k].1[e] = x;
                    k += 1;
                }
            }
            (out, 2)
        }
        Op::Up => ([(lv, sl, (n + 1).min(NN - 1), r); 2], 1),
        Op::Down => ([(lv, sl, n - 1, r); 2], 1),
        Op::Reroll(k) => ([(lv, sl, n, (r + k).min(RC - 1)); 2], 1),
        Op::Nothing => ([s; 2], 1),
    }
}

fn slot_pairs() -> Vec<[usize; 2]> {
    (0..16)
        .map(|i| [i / 4, i % 4])
        .filter(|s| s[0] != s[1])
        .collect()
}

// ub[k][ti]: best terminal value within k more processes, ignoring gold
fn upper(term: &[f64], turns: usize) -> Vec<Vec<f64>> {
    let mut u = vec![term.to_vec()];
    for _ in 0..turns {
        let prev = u.last().unwrap();
        let mut cur = prev.clone();
        for i in 0..625 {
            let lv = lv_of(i);
            for sl in slot_pairs() {
                let t = ti(lv, sl);
                for p in 0..4 {
                    for &(ch, _) in &STAT_CHANGES {
                        if (1..=5).contains(&(lv[p] + ch)) {
                            let mut l = lv;
                            l[p] += ch;
                            cur[t] = cur[t].max(prev[ti(l, sl)]);
                        }
                    }
                }
                for e in 0..2 {
                    for x in 0..4 {
                        if x != sl[0] && x != sl[1] {
                            let mut s = sl;
                            s[e] = x;
                            cur[t] = cur[t].max(prev[ti(lv, s)]);
                        }
                    }
                }
            }
        }
        u.push(cur);
    }
    u
}

// E[max(X, K)] over the draw, X = mean of the 4 drawn children - cost. Equal to
// K + E[(X - K)+] or E[X] + E[(K - X)+]: only the draws on the smaller side are listed,
// in sorted order with early breaks.
fn expect(sb: &Sub, kv: &[(f64, f64)], c: f64, g: f64, k: (f64, f64)) -> (f64, f64) {
    let n = kv.len();
    let mut ex = (-c, g);
    for j in 0..n {
        let q = sb.tab.incl[sb.cls[j]];
        ex.0 += q * kv[j].0;
        ex.1 += q * kv[j].1;
    }
    let asc = k.0 < ex.0;
    let sg = if asc { -1.0 } else { 1.0 };
    let mut o = [0usize; 24];
    for j in 0..n {
        o[j] = j;
    }
    o[..n].sort_unstable_by(|&a, &b| (sg * kv[b].0).partial_cmp(&(sg * kv[a].0)).unwrap());
    let mut w = [0.0; 24];
    for j in 0..n {
        w[j] = sg * kv[o[j]].0;
    }
    let th = sg * 4.0 * (k.0 + c);
    let mut wg = [0.0; 24];
    let mut wc = [0usize; 24];
    for j in 0..n {
        wg[j] = kv[o[j]].1;
        wc[j] = sb.cls[o[j]];
    }
    // sums over the listed draws of p, p * value sum, p * gold sum
    let (mut sp, mut sv, mut sgd) = (0.0, 0.0, 0.0);
    for a in 0..n.saturating_sub(3) {
        if w[a] + w[a + 1] + w[a + 2] + w[a + 3] <= th {
            break;
        }
        for b in a + 1..n - 2 {
            if w[a] + w[b] + w[b + 1] + w[b + 2] <= th {
                break;
            }
            for cc in b + 1..n - 1 {
                if w[a] + w[b] + w[cc] + w[cc + 1] <= th {
                    break;
                }
                let row = &sb.tab.p4[((wc[a] * 8 + wc[b]) * 8 + wc[cc]) * 8..][..8];
                let w3 = w[a] + w[b] + w[cc];
                let g3 = wg[a] + wg[b] + wg[cc];
                for d in cc + 1..n {
                    let s = w3 + w[d];
                    if s <= th {
                        break;
                    }
                    let p = row[wc[d]];
                    sp += p;
                    sv += p * s;
                    sgd += p * (g3 + wg[d]);
                }
            }
        }
    }
    // listed draws: X = sg * s / 4 - c, gold g + gsum / 4
    let x = sg * sv * 0.25 - c * sp;
    let gx = g * sp + sgd * 0.25;
    if asc {
        (ex.0 + k.0 * sp - x, ex.1 + k.1 * sp - gx)
    } else {
        (k.0 + x - k.0 * sp, k.1 + gx - k.1 * sp)
    }
}

// every draw listed (reference for `expect`)
fn expect_brute(sb: &Sub, kv: &[(f64, f64)], c: f64, g: f64, k: (f64, f64)) -> (f64, f64) {
    let n = kv.len();
    let mut out = (0.0, 0.0);
    for l in 0..n {
        for kk in 0..l {
            for j in 0..kk {
                for i in 0..j {
                    let p =
                        sb.tab.p4[((sb.cls[i] * 8 + sb.cls[j]) * 8 + sb.cls[kk]) * 8 + sb.cls[l]];
                    let x = (kv[i].0 + kv[j].0 + kv[kk].0 + kv[l].0) * 0.25 - c;
                    let gx = g + (kv[i].1 + kv[j].1 + kv[kk].1 + kv[l].1) * 0.25;
                    let b = if x > k.0 { (x, gx) } else { k };
                    out.0 += p * b.0;
                    out.1 += p * b.1;
                }
            }
        }
    }
    out
}

// (score, gold) of the best policy; with `eval`, (score, score of the same policy when a
// finished gem is worth eval[ti] instead).
struct Exact<'a> {
    turns: usize,
    term: &'a [f64],
    eval: Option<&'a [f64]>,
    ub: &'a [Vec<f64>],
    price: f64,
    sym: bool,
    brute: bool,
    memo: Vec<(f64, f64)>,
    cls: &'static [u32],
    states: usize,
}

impl Exact<'_> {
    fn new<'a>(turns: usize, term: &'a [f64], ub: &'a [Vec<f64>], price: f64) -> Exact<'a> {
        Exact {
            turns,
            term,
            eval: None,
            ub,
            price,
            sym: true,
            brute: false,
            memo: vec![],
            cls: classes().0.as_slice(),
            states: 0,
        }
    }

    fn v(&mut self, s: St, t: usize) -> (f64, f64) {
        let (lv, sl, n, r) = s;
        let i = ti(lv, sl);
        let fin = (self.term[i], self.eval.map_or(0.0, |e| e[i]));
        if t == 0 {
            return fin;
        }
        let done = self.turns - t;
        let stop = if done == 0 { (0.0, 0.0) } else { fin };
        let g = gold(n);
        // even the best reachable gem doesn't pay for this process
        if self.ub[t][i] - g * self.price <= stop.0 {
            return stop;
        }
        let key = if self.sym { self.cls[i] as usize } else { i };
        let mi = ((key * (self.turns + 1) + t) * RC + r) * NN + n;
        if !self.memo[mi].0.is_nan() {
            return self.memo[mi];
        }
        self.states += 1;
        let sb = sub(lv, n > 0, t == 1);
        let mut kv = [(0.0, 0.0); 24];
        for (j, &op) in sb.ops.iter().enumerate() {
            let (ks, m) = kids(op, s);
            for k in &ks[..m] {
                let x = self.v(*k, t - 1);
                kv[j].0 += x.0 / m as f64;
                kv[j].1 += x.1 / m as f64;
            }
        }
        let mut keep = stop;
        if r > 0 && done > 0 {
            let x = self.v((lv, sl, n, r - 1), t);
            if x.0 > keep.0 {
                keep = x;
            }
        }
        let kv = &kv[..sb.ops.len()];
        let aux = if self.eval.is_some() {
            -g * self.price
        } else {
            g
        };
        let out = if self.brute {
            expect_brute(sb, kv, g * self.price, aux, keep)
        } else {
            expect(sb, kv, g * self.price, aux, keep)
        };
        self.memo[mi] = out;
        out
    }

    // after seeing the draw (indices into the state's ops): values of process, reroll, stop
    fn advise(&mut self, s: St, t: usize, drawn: [usize; 4]) -> [f64; 3] {
        let (lv, sl, n, r) = s;
        let done = self.turns - t;
        let stop = if done == 0 {
            0.0
        } else {
            self.term[ti(lv, sl)]
        };
        let sb = sub(lv, n > 0, t == 1);
        let mut process = -gold(n) * self.price;
        for j in drawn {
            let (ks, m) = kids(sb.ops[j], s);
            for k in &ks[..m] {
                process += self.v(*k, t - 1).0 / (4 * m) as f64;
            }
        }
        let reroll = if r > 0 && done > 0 {
            self.v((lv, sl, n, r - 1), t).0
        } else {
            f64::NEG_INFINITY
        };
        [process, reroll, stop]
    }

    fn root(&mut self, sl: [usize; 2], r0: usize) -> (f64, f64) {
        if self.memo.is_empty() {
            let keys = if self.sym { classes().1 } else { 10000 };
            self.memo = vec![(f64::NAN, 0.0); keys * (self.turns + 1) * RC * NN];
        }
        self.v(([1; 4], sl, 1, r0), self.turns)
    }
}

fn gem_of(base: usize, lv: [i32; 4], sl: [usize; 2]) -> Gem {
    let mut st = [0u32; 3];
    for e in 0..2 {
        let o = OPTS[base][sl[e]];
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

// term[ti]: %CP gain of adding the finished gem (this base cost and side) to the equipped grid,
// by the incremental packer
fn terms(cores: &[Core; 6], eq: &[Vec<Gem>; 2], base: usize, side: usize) -> Vec<f64> {
    terms_of(&super::packer::Pack::new(cores, eq, 0.0), base, side)
}

fn terms_of(p: &super::packer::Pack, base: usize, side: usize) -> Vec<f64> {
    let mut keys: Vec<Gem> = vec![];
    let mut seen = std::collections::HashSet::new();
    for i in 0..625 {
        for sl in slot_pairs() {
            let g = gem_of(base, lv_of(i), sl);
            if seen.insert((g.req, g.pt, g.st)) {
                keys.push(g);
            }
        }
    }
    let v = super::packer::gains(p, &keys, side);
    let of: HashMap<(u32, u32, [u32; 3]), f64> = keys
        .iter()
        .zip(&v)
        .map(|(g, &x)| ((g.req, g.pt, g.st), x))
        .collect();
    let mut t = vec![0.0; 10000];
    for i in 0..625 {
        for sl in slot_pairs() {
            let g = gem_of(base, lv_of(i), sl);
            t[ti(lv_of(i), sl)] = of[&(g.req, g.pt, g.st)];
        }
    }
    t
}

// 4 distinct ops by weight without replacement (indices into sb.ops)
fn draw4(sb: &Sub, rng: &mut StdRng) -> [usize; 4] {
    let mut left: Vec<usize> = (0..sb.ops.len()).collect();
    let mut drawn = [0; 4];
    for d in &mut drawn {
        let tot: f64 = left.iter().map(|&j| WS[sb.cls[j]]).sum();
        let mut x = rng.random::<f64>() * tot;
        let mut k = left.len() - 1;
        for (q, &j) in left.iter().enumerate() {
            x -= WS[sb.cls[j]];
            if x < 0.0 {
                k = q;
                break;
            }
        }
        *d = left.remove(k);
    }
    drawn
}

fn mix(a: u64, b: u64) -> u64 {
    let mut x = a ^ b.wrapping_mul(0x9E3779B97F4A7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58476D1CE4E5B9);
    x ^ (x >> 29)
}

pub const RARITY_NAMES: [&str; 3] = ["epic", "rare", "uncommon"];

/// One gem's cutting DP, solved once against an end table, then asked for advice as draws come.
pub struct Cutter {
    turns: usize,
    r0: usize,
    sl: [usize; 2],
    base: usize,
    term: Vec<f64>,
    ub: Vec<Vec<f64>>,
    price: f64,
    memo: Vec<(f64, f64)>,
    /// expected end table value minus gold · price, from the root
    pub value: f64,
}

impl Cutter {
    /// rarity: index into RARITIES (0 epic, 1 rare, 2 uncommon); sl: start effects; price: per gold
    pub fn new(term: Vec<f64>, base: usize, rarity: usize, sl: [usize; 2], price: f64) -> Cutter {
        let (turns, r0, _) = RARITIES[rarity];
        let ub = upper(&term, turns);
        let mut c = Cutter {
            turns,
            r0,
            sl,
            base,
            term,
            ub,
            price,
            memo: vec![],
            value: 0.0,
        };
        c.value = c.with(|e, sl, r0| e.root(sl, r0).0);
        c
    }

    fn with<T>(&mut self, f: impl FnOnce(&mut Exact, [usize; 2], usize) -> T) -> T {
        let mut e = Exact::new(self.turns, &self.term, &self.ub, self.price);
        e.memo = std::mem::take(&mut self.memo);
        let out = f(&mut e, self.sl, self.r0);
        self.memo = e.memo;
        out
    }

    /// One cut played with the advice, each draw keyed by (seed, turn, draw at that turn), so the
    /// same gem has the same luck whatever comes before it: (the finished gem, or None if left
    /// raw; gold spent).
    pub fn play(&mut self, seed: u64) -> (Option<Gem>, f64) {
        let base = self.base;
        let (fin, gold) = self.with(|e, sl, r0| {
            let (mut s, mut t, mut spent, mut k) = (([1; 4], sl, 1, r0), e.turns, 0.0, 0u64);
            loop {
                if t == 0 {
                    return (Some(ti(s.0, s.1)), spent);
                }
                let mut rng = StdRng::seed_from_u64(mix(seed, t as u64 * 64 + k));
                let sb = sub(s.0, s.2 > 0, t == 1);
                let drawn = draw4(sb, &mut rng);
                let a = e.advise(s, t, drawn);
                let best = (0..3)
                    .max_by(|&x, &y| a[x].partial_cmp(&a[y]).unwrap())
                    .unwrap();
                if best == 2 {
                    let fin = (t != e.turns).then(|| ti(s.0, s.1));
                    return (fin, spent);
                }
                k += 1;
                if best == 1 {
                    s.3 -= 1;
                    continue;
                }
                spent += gold(s.2);
                let (ks, m) = kids(sb.ops[drawn[rng.random_range(0..4)]], s);
                s = ks[rng.random_range(0..m)];
                t -= 1;
                k = 0;
            }
        });
        (
            fin.map(|i| gem_of(base, lv_of(i / 16), [i / 4 % 4, i % 4])),
            gold,
        )
    }
}

/// the myopic end table: %CP of adding each finished gem of this base cost to `side` of the grid
pub fn myopic_table(cores: &[Core; 6], grid: &[Vec<Gem>; 2], base: usize, side: usize) -> Vec<f64> {
    terms(cores, &[prune(&grid[0]), prune(&grid[1])], base, side)
}
