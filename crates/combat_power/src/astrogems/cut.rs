// One gem cut against a fixed grid (myopic), exactly: score = %CP gain of repacking the equipped
// 24 plus this gem, minus gold / G. After seeing the 4 options: process, reroll or stop.
// A process costs 900 gold, nothing after -100% and 1800 after +100%: the cost stacks n are 1, 0 and 2, and a
// change past either end is not offered (client, official odds page).
use super::packer::Pack;
use super::*;
use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};

const RC: usize = 6; // rerolls held are followed up to one less than this
const NN: usize = 3; // cost stacks 0..=2
// a process must beat stopping by this: at price 0 many draws tie up to rounding, and the DP's
// expectations must break ties as the plays do
const TIE: f64 = 1e-12;
// turns, rerolls
const RARITIES: [(usize, usize); 3] = [(9, 2), (7, 1), (5, 0)];

fn gold(n: usize) -> f64 {
    900.0 * n as f64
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
    some: OnceLock<Vec<[[u8; 4]; SOME]>>,
}

/// draws `expect_some` looks at, and how many samples of them there are
const SOME: usize = 128;
const SETS: usize = 16;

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

fn more(r: usize, k: usize) -> usize {
    (r + k).min(RC - 1)
}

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

fn sub(lv: [i32; 4], n: usize, last: bool) -> &'static Sub {
    static C: OnceLock<Vec<OnceLock<Sub>>> = OnceLock::new();
    let c = C.get_or_init(|| (0..625 * NN * 2).map(|_| OnceLock::new()).collect());
    c[(li(lv) * NN + n) * 2 + last as usize].get_or_init(|| build_sub(lv, n, last))
}

// 4 distinct ops drawn by weight without replacement, one of them applied
fn build_sub(lv: [i32; 4], n: usize, last: bool) -> Sub {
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
        if n + 1 < NN {
            its.push((1.75, Op::Up));
        }
        if n > 0 {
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
        some: OnceLock::new(),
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
        Op::Up => ([(lv, sl, n + 1, r); 2], 1),
        Op::Down => ([(lv, sl, n - 1, r); 2], 1),
        Op::Reroll(k) => ([(lv, sl, n, more(r, k)); 2], 1),
        Op::Nothing => ([s; 2], 1),
    }
}

fn slot_pairs() -> Vec<[usize; 2]> {
    (0..16)
        .map(|i| [i / 4, i % 4])
        .filter(|s| s[0] != s[1])
        .collect()
}

// a class: one of its (lv, sl), and the classes its stat ops (as `build_sub` lists them) and its two
// effect ops lead to
struct Class {
    lv: [i32; 4],
    ti: usize,
    stat: Vec<u32>,
    eff: [[u32; 2]; 2],
}

fn graph() -> &'static Vec<Class> {
    static G: OnceLock<Vec<Class>> = OnceLock::new();
    G.get_or_init(|| {
        let (cls, n) = classes();
        let mut rep = vec![None; *n];
        for i in 0..625 {
            for sl in slot_pairs() {
                rep[cls[ti(lv_of(i), sl)] as usize].get_or_insert((lv_of(i), sl));
            }
        }
        (rep.into_iter().map(Option::unwrap))
            .map(|(lv, sl)| {
                let (mut stat, mut eff) = (vec![], [[0; 2]; 2]);
                for &op in &sub(lv, 0, true).ops {
                    let k = kids(op, (lv, sl, 1, 0)).0.map(|k| cls[ti(k.0, k.1)]);
                    match op {
                        Op::Stat(..) => stat.push(k[0]),
                        Op::Eff(e) => eff[e] = k,
                        _ => {}
                    }
                }
                let ti = ti(lv, sl);
                Class { lv, ti, stat, eff }
            })
            .collect()
    })
}

// ub[k][class]: best terminal value within k more processes, ignoring gold
fn upper(term: &[f64], turns: usize) -> Vec<Vec<f64>> {
    let mut u: Vec<Vec<f64>> = vec![graph().iter().map(|c| term[c.ti]).collect()];
    for _ in 0..turns {
        let prev = u.last().unwrap();
        let next = (graph().iter().zip(prev)).map(|(c, &own)| {
            let to = c.stat.iter().chain(c.eff.iter().flatten());
            to.fold(own, |a, &k| a.max(prev[k as usize]))
        });
        let next = next.collect();
        u.push(next);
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
    let th = sg * 4.0 * (k.0 + c + TIE);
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

// The chance of a draw whose values add up to more than `least`, and of each op to be what comes of such a draw
fn processed(sb: &Sub, kv: &[f64], least: f64) -> (f64, [f64; 24]) {
    let n = kv.len();
    let mut o: Vec<usize> = (0..n).collect();
    o.sort_unstable_by(|&a, &b| kv[b].total_cmp(&kv[a]));
    let v: Vec<f64> = o.iter().map(|&j| kv[j]).collect();
    let c: Vec<usize> = o.iter().map(|&j| sb.cls[j]).collect();
    let (mut on, mut share) = (0.0, [0.0; 24]);
    for i in 0..n - 3 {
        if v[i] + v[i + 1] + v[i + 2] + v[i + 3] <= least {
            break;
        }
        for j in i + 1..n - 2 {
            if v[i] + v[j] + v[j + 1] + v[j + 2] <= least {
                break;
            }
            for k in j + 1..n - 1 {
                if v[i] + v[j] + v[k] + v[k + 1] <= least {
                    break;
                }
                let row = &sb.tab.p4[((c[i] * 8 + c[j]) * 8 + c[k]) * 8..][..8];
                let mut sum = 0.0;
                for l in k + 1..n {
                    if v[i] + v[j] + v[k] + v[l] <= least {
                        break;
                    }
                    let p = row[c[l]];
                    sum += p;
                    share[o[l]] += p / 4.0;
                }
                on += sum;
                [i, j, k].iter().for_each(|&x| share[o[x]] += sum / 4.0);
            }
        }
    }
    (on, share)
}

// even samples of the draws, each draw standing for an equal share of the chance
fn some(sb: &Sub) -> &[[[u8; 4]; SOME]] {
    sb.some.get_or_init(|| {
        let n = sb.cls.len();
        let mut all = vec![];
        for a in 0..n {
            for b in a + 1..n {
                for c in b + 1..n {
                    for d in c + 1..n {
                        let i = [a, b, c, d];
                        let p = i.iter().fold(0, |x, &j| x * 8 + sb.cls[j]);
                        all.push((sb.tab.p4[p], i.map(|j| j as u8)));
                    }
                }
            }
        }
        let set = |q| {
            let mut rng = StdRng::seed_from_u64(q as u64);
            let (mut i, mut sum) = (0, all[0].0);
            std::array::from_fn(|x| {
                let u = (x as f64 + rng.random::<f64>()) / SOME as f64;
                while sum < u && i + 1 < all.len() {
                    i += 1;
                    sum += all[i].0;
                }
                all[i].1
            })
        };
        (0..SETS).map(set).collect()
    })
}

// `expect` from a sample of the draws, put right by the true means of all. at: picks the sample,
// so that errors of different states cancel
fn expect_some(
    sb: &Sub,
    kv: &[(f64, f64)],
    c: f64,
    g: f64,
    k: (f64, f64),
    at: usize,
) -> (f64, f64) {
    let mut all = [(0.0, 0.0); 32];
    all[..kv.len()].copy_from_slice(kv);
    let mut ex = (0.0, 0.0);
    for (x, &m) in kv.iter().zip(&sb.cls) {
        ex.0 += sb.tab.incl[m] * x.0;
        ex.1 += sb.tab.incl[m] * x.1;
    }
    let th = 4.0 * (k.0 + c + TIE);
    // sums over the sample, then over its draws worth processing
    let (mut s, mut on, mut n) = ((0.0, 0.0), (0.0, 0.0), 0.0);
    let set = mix(at as u64, 1) as usize % SETS;
    for d in &some(sb)[set] {
        let d = d.map(|i| all[i as usize % 32]);
        let x = (
            d[0].0 + d[1].0 + d[2].0 + d[3].0,
            d[0].1 + d[1].1 + d[2].1 + d[3].1,
        );
        let w = (x.0 > th) as u8 as f64;
        s = (s.0 + x.0, s.1 + x.1);
        on = (on.0 + w * x.0, on.1 + w * x.1);
        n += w;
    }
    let m = 4.0 * SOME as f64;
    let q = n / SOME as f64;
    let v = k.0 + on.0 / m - q * (k.0 + c) + q * (ex.0 - s.0 / m);
    let gold = k.1 + on.1 / m - q * (k.1 - g) + q * (ex.1 - s.1 / m);
    // keeping is always open
    if v > k.0 { (v, gold) } else { k }
}

// Solved states, NaN where not. Cleared and kept for the thread's next solve when dropped.
struct Memo {
    v: Vec<(f64, f64)>,
    used: Vec<u32>,
}

type Buffers = (Vec<(f64, f64)>, Vec<u32>);
thread_local!(static SPARE: RefCell<Vec<Buffers>> = const { RefCell::new(vec![]) });

impl Memo {
    fn new() -> Memo {
        let (v, used) = SPARE.with_borrow_mut(|s| s.pop()).unwrap_or_default();
        Memo { v, used }
    }
}

impl Drop for Memo {
    fn drop(&mut self) {
        for i in self.used.drain(..) {
            self.v[i as usize].0 = f64::NAN;
        }
        let own = (std::mem::take(&mut self.v), std::mem::take(&mut self.used));
        SPARE.with_borrow_mut(|s| {
            if s.len() < 2 {
                s.push(own);
            }
        });
    }
}

// (score, gold) of the best policy
struct Exact<'a> {
    turns: usize,
    term: &'a [f64],
    ub: &'a [Vec<f64>],
    price: f64,
    /// all but the first process by `expect_some`
    near: bool,
    /// counted into the gold: what follows each finished gem, and a raw one
    after: Option<&'a (Vec<f64>, f64)>,
    memo: &'a mut Memo,
    cls: &'static [u32],
    graph: &'static [Class],
}

impl Exact<'_> {
    // c: class; t: processes left. All but the first (stopping there leaves the gem raw) are the
    // same whatever the gem's rarity and start effects.
    fn v(&mut self, c: usize, n: usize, r: usize, t: usize, first: bool) -> (f64, f64) {
        let graph = self.graph;
        let at = &graph[c];
        let fin = (self.term[at.ti], self.after.map_or(0.0, |a| a.0[at.ti]));
        if t == 0 {
            return fin;
        }
        let raw = (0.0, self.after.map_or(0.0, |a| a.1));
        let stop = if first { raw } else { fin };
        let g = gold(n);
        // even the best reachable gem doesn't pay for this process
        if self.ub[t][c] - g * self.price <= stop.0 {
            return stop;
        }
        let mi = ((t * graph.len() + c) * RC + r) * NN + n;
        if !first && !self.memo.v[mi].0.is_nan() {
            return self.memo.v[mi];
        }
        let sb = sub(at.lv, n, t == 1);
        let mut kv = [(0.0, 0.0); 24];
        let mut j = 0;
        // in the order of `build_sub`
        let mut add = |x: (f64, f64)| {
            kv[j] = x;
            j += 1;
        };
        for &k in &at.stat {
            add(self.v(k as usize, n, r, t - 1, false));
        }
        for e in at.eff {
            let [a, b] = e.map(|k| self.v(k as usize, n, r, t - 1, false));
            add(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0));
        }
        add(self.v(c, n, r, t - 1, false));
        if t > 1 {
            if n + 1 < NN {
                add(self.v(c, n + 1, r, t - 1, false));
            }
            if n > 0 {
                add(self.v(c, n - 1, r, t - 1, false));
            }
            for k in 1..3 {
                add(self.v(c, n, more(r, k), t - 1, false));
            }
        }
        let mut keep = stop;
        if r > 0 && !first {
            let x = self.v(c, n, r - 1, t, false);
            if x.0 > keep.0 {
                keep = x;
            }
        }
        let kv = &kv[..sb.ops.len()];
        let cost = g * self.price;
        let out = if self.near && !first {
            expect_some(sb, kv, cost, g, keep, mi)
        } else {
            expect(sb, kv, cost, g, keep)
        };
        if !first {
            self.memo.v[mi] = out;
            self.memo.used.push(mi as u32);
        }
        out
    }

    fn at(&mut self, (lv, sl, n, r): St, t: usize) -> f64 {
        let c = self.cls[ti(lv, sl)] as usize;
        self.v(c, n, r, t, false).0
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
        let sb = sub(lv, n, t == 1);
        let mut process = -gold(n) * self.price;
        for j in drawn {
            let (ks, m) = kids(sb.ops[j], s);
            for k in &ks[..m] {
                process += self.at(*k, t - 1) / (4 * m) as f64;
            }
        }
        let reroll = match r > 0 && done > 0 {
            true => self.at((lv, sl, n, r - 1), t),
            false => f64::NEG_INFINITY,
        };
        [process, reroll, stop]
    }

    /// What the policy found really does with all draws, not a sample: chance of each finished gem and the mean gold.
    fn law(&mut self, sl: [usize; 2], r0: usize) -> (Vec<f64>, f64) {
        let (graph, turns) = (self.graph, self.turns);
        let (mut fin, mut paid) = (vec![0.0; 10000], 0.0);
        // chance to be at each class and cost stack, by processes left and rerolls held
        let mut at = vec![vec![0.0; graph.len() * NN]; (turns + 1) * RC];
        at[turns * RC + r0][self.cls[ti([1; 4], sl)] as usize * NN + 1] = 1.0;
        for t in (0..=turns).rev() {
            for r in (0..RC).rev() {
                let here = std::mem::take(&mut at[t * RC + r]);
                for (i, &chance) in here.iter().enumerate().filter(|x| *x.1 > 0.0) {
                    let (c, n, first) = (i / NN, i % NN, t == turns);
                    let class = &graph[c];
                    let stop = if first { 0.0 } else { self.term[class.ti] };
                    let mut end = |p: f64| {
                        if !first {
                            fin[class.ti] += p;
                        }
                    };
                    if t == 0 || self.ub[t][c] - gold(n) * self.price <= stop {
                        end(chance);
                        continue;
                    }
                    let sb = sub(class.lv, n, t == 1);
                    // by op, in the order of `build_sub`: where it leads, evenly
                    let mut kids: Vec<Vec<(usize, usize, usize)>> = vec![];
                    kids.extend(class.stat.iter().map(|&k| vec![(k as usize, n, r)]));
                    kids.extend((class.eff).map(|e| e.map(|k| (k as usize, n, r)).to_vec()));
                    kids.push(vec![(c, n, r)]);
                    if t > 1 {
                        if n + 1 < NN {
                            kids.push(vec![(c, n + 1, r)]);
                        }
                        if n > 0 {
                            kids.push(vec![(c, n - 1, r)]);
                        }
                        kids.extend([1, 2].map(|k| vec![(c, n, more(r, k))]));
                    }
                    let worth = |e: &mut Self, k: &Vec<(usize, usize, usize)>| {
                        let all = k.iter().map(|&(c, n, r)| e.v(c, n, r, t - 1, false).0);
                        all.sum::<f64>() / k.len() as f64
                    };
                    let kv: Vec<f64> = kids.iter().map(|k| worth(self, k)).collect();
                    let again = match r > 0 && !first {
                        true => self.v(c, n, r - 1, t, false).0,
                        false => f64::NEG_INFINITY,
                    };
                    let least = 4.0 * (stop.max(again) + gold(n) * self.price + TIE);
                    let (on, share) = processed(sb, &kv, least);
                    paid += chance * on * gold(n);
                    for (kids, share) in kids.iter().zip(share) {
                        for &(c, n, r) in kids {
                            let to = &mut at[(t - 1) * RC + r][c * NN + n];
                            *to += chance * share / kids.len() as f64;
                        }
                    }
                    if again > stop {
                        at[t * RC + r - 1][i] += chance * (1.0 - on);
                    } else {
                        end(chance * (1.0 - on));
                    }
                }
            }
        }
        (fin, paid)
    }

    fn root(&mut self, sl: [usize; 2], r0: usize) -> (f64, f64) {
        let size = self.graph.len() * (self.turns + 1) * RC * NN;
        if self.memo.v.len() < size {
            self.memo.v.resize(size, (f64::NAN, 0.0));
        }
        let c = self.cls[ti([1; 4], sl)] as usize;
        self.v(c, 1, r0, self.turns, true)
    }
}

pub(super) fn gem_of(base: usize, lv: [i32; 4], sl: [usize; 2]) -> Gem {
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

/// The end table: %CP of adding each finished gem of this base cost (0-2: 8-10) to `side` of the grid, by
/// (levels, effect slots), and 0 for leaving it raw.
pub fn myopic_table(p: &Pack, base: usize, side: usize) -> Vec<f64> {
    seen_table(p, base, side, |g| g)
}

/// the same when a finished gem turns into another one
pub fn seen_table(p: &Pack, base: usize, side: usize, as_: fn(Gem) -> Gem) -> Vec<f64> {
    let mut keys: Vec<Gem> = vec![];
    let mut seen = std::collections::HashSet::new();
    for i in 0..625 {
        for sl in slot_pairs() {
            let g = as_(gem_of(base, lv_of(i), sl));
            if seen.insert(g) {
                keys.push(g);
            }
        }
    }
    let v = p.gains(&keys, side);
    // a gain by rounding is none
    let v = v.into_iter().map(|x| if x < 1e-9 { 0.0 } else { x });
    let of: HashMap<Gem, f64> = keys.into_iter().zip(v).collect();
    let mut t = vec![0.0; 10000];
    for i in 0..625 {
        for sl in slot_pairs() {
            t[ti(lv_of(i), sl)] = of[&as_(gem_of(base, lv_of(i), sl))];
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

/// One cut as it went.
#[derive(Clone, Copy, Default, Debug)]
pub struct Cut {
    /// None: left raw
    pub gem: Option<Gem>,
    pub gold: f64,
    pub worth: f64,
    pub taps: usize,
    pub rerolls: usize,
}

/// A gem being cut as the game does it, every choice left to the player and every draw to the caller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cutting {
    pub base: usize,
    pub rarity: usize,
    pub side: usize,
    /// the effects it was opened with, and all four levels and effects now
    start: [usize; 2],
    pub levels: [i32; 4],
    pub effects: [usize; 2],
    /// 1, or 2 after +100% and 0 after -100%
    stacks: usize,
    pub rerolls: usize,
    /// processes left
    pub left: usize,
    /// reset tickets that may still be used on it
    pub resets: usize,
    /// the options shown, as many as are drawn yet
    shown: [usize; 4],
    pub drawn: usize,
}

impl Cutting {
    pub fn new(side: usize, base: usize, rarity: usize, effects: [usize; 2]) -> Cutting {
        let (left, rerolls) = RARITIES[rarity];
        Cutting {
            base,
            rarity,
            side,
            start: effects,
            levels: [1; 4],
            effects,
            stacks: 1,
            rerolls,
            left,
            resets: 1,
            shown: [0; 4],
            drawn: 0,
        }
    }

    fn sub(&self) -> &'static Sub {
        sub(self.levels, self.stacks, self.left == 1)
    }

    /// chance of each option to be the next one shown
    pub fn next(&self) -> Vec<f64> {
        let sb = self.sub();
        let mut p: Vec<f64> = sb.cls.iter().map(|c| WS[*c]).collect();
        self.shown[..self.drawn].iter().for_each(|i| p[*i] = 0.0);
        let sum: f64 = p.iter().sum();
        p.iter().map(|x| x / sum).collect()
    }

    pub fn show(&mut self, option: usize) {
        self.shown[self.drawn] = option;
        self.drawn += 1;
    }

    /// whether it was processed before
    pub fn begun(&self) -> bool {
        self.left < RARITIES[self.rarity].0
    }

    pub fn gold(&self) -> f64 {
        gold(self.stacks)
    }

    /// what comes of a process that lands on one of the four shown, all as likely
    pub fn processed(&self, which: usize) -> Vec<Cutting> {
        let op = self.sub().ops[self.shown[which]];
        let (to, n) = kids(op, (self.levels, self.effects, self.stacks, 0));
        let more = match op {
            Op::Reroll(k) => k,
            _ => 0,
        };
        (to[..n].iter())
            .map(|s| Cutting {
                levels: s.0,
                effects: s.1,
                stacks: s.2,
                rerolls: self.rerolls + more,
                left: self.left - 1,
                drawn: 0,
                ..*self
            })
            .collect()
    }

    pub fn can_reroll(&self) -> bool {
        self.rerolls > 0 && self.begun() && self.left > 0
    }

    pub fn reroll(&mut self) {
        self.rerolls -= 1;
        self.drawn = 0;
    }

    pub fn can_reset(&self) -> bool {
        self.resets > 0 && self.begun() && self.left > 0
    }

    /// back to how it was opened; the options are drawn anew
    pub fn reset(&mut self) {
        *self = Cutting {
            resets: self.resets - 1,
            ..Cutting::new(self.side, self.base, self.rarity, self.start)
        };
    }

    pub fn finished(&self) -> Gem {
        gem_of(self.base, self.levels, self.effects)
    }
}

/// One gem's cutting DP, solved once against an end table, then asked for advice as draws come.
/// End tables give a finished gem's worth against leaving it raw (0).
pub struct Cutter {
    turns: usize,
    r0: usize,
    sl: [usize; 2],
    base: usize,
    term: Vec<f64>,
    ub: Vec<Vec<f64>>,
    price: f64,
    near: bool,
    after: Option<(Vec<f64>, f64)>,
    memo: Memo,
    /// expected worth minus gold · price, from the root
    pub value: f64,
    /// expected gold
    pub gold: f64,
}

impl Cutter {
    /// rarity: 0 epic, 1 rare, 2 uncommon; sl: start effects (slots of the base cost's four options);
    /// price: table units per gold
    pub fn new(term: Vec<f64>, base: usize, rarity: usize, sl: [usize; 2], price: f64) -> Cutter {
        Cutter::solved(term, base, (rarity, sl), price, false)
    }

    /// The same from a sample of the draws: 3 times as fast, its cuts lose 0.01% of a gem's worth.
    pub fn near(term: Vec<f64>, base: usize, rarity: usize, sl: [usize; 2], price: f64) -> Cutter {
        Cutter::solved(term, base, (rarity, sl), price, true)
    }

    fn solved(
        term: Vec<f64>,
        base: usize,
        (rarity, sl): (usize, [usize; 2]),
        price: f64,
        near: bool,
    ) -> Cutter {
        let mut out = Cutter {
            turns: 0,
            r0: 0,
            sl,
            base,
            ub: upper(&term, RARITIES[0].0),
            term,
            price,
            near,
            after: None,
            memo: Memo::new(),
            value: 0.0,
            gold: 0.0,
        };
        out.start(rarity, sl);
        out
    }

    /// The same cutting, but `gold` has added to it what follows each finished gem (by index) and a raw one:
    /// what a policy made for one end table costs by another.
    /// Call `start` before anything else.
    pub fn followed_by(mut self, after: Vec<f64>, raw: f64) -> Cutter {
        self.after = Some((after, raw));
        self.memo = Memo::new();
        self
    }

    /// Now for a gem of another rarity or start effects; most of its states are solved already.
    pub fn start(&mut self, rarity: usize, sl: [usize; 2]) {
        let (turns, free) = RARITIES[rarity];
        (self.turns, self.sl) = (turns, sl);
        self.r0 = free;
        (self.value, self.gold) = self.with(|e, sl, r0| e.root(sl, r0));
    }

    fn with<T>(&mut self, f: impl FnOnce(&mut Exact, [usize; 2], usize) -> T) -> T {
        let mut e = Exact {
            turns: self.turns,
            term: &self.term,
            ub: &self.ub,
            price: self.price,
            near: self.near,
            after: self.after.as_ref(),
            memo: &mut self.memo,
            cls: &classes().0,
            graph: graph(),
        };
        f(&mut e, self.sl, self.r0)
    }

    /// Whether to process, reroll or stop (0, 1, 2) with four options shown.
    pub fn advice(&mut self, c: &Cutting) -> usize {
        let s = (c.levels, c.effects, c.stacks, c.rerolls.min(RC - 1));
        let mut a = self.with(|e, _, _| e.advise(s, c.left, c.shown));
        a[0] -= TIE;
        (0..3).max_by(|x, y| a[*x].total_cmp(&a[*y])).unwrap()
    }

    /// Chance of each finished gem by index (what is missing to 1 is left raw) and the mean gold, really: worked out
    /// over all draws for `near` too.
    pub fn law(&mut self) -> (Vec<f64>, f64) {
        self.with(|e, sl, r0| e.law(sl, r0))
    }

    /// One cut played with the advice, each draw keyed by (seed, turn, draw at that turn), so the
    /// same gem has the same luck whatever comes before it; gold at gold prices.
    pub fn play(&mut self, seed: u64) -> Cut {
        self.retrail(seed, seed)
    }

    /// Mean worth less gold once the options `play` starts with are seen.
    pub fn opening(&mut self, seed: u64) -> f64 {
        self.with(|e, sl, r0| {
            let mut rng = StdRng::seed_from_u64(mix(seed, e.turns as u64 * 64));
            let drawn = draw4(sub([1; 4], 1, false), &mut rng);
            e.advise(([1; 4], sl, 1, r0), e.turns, drawn)[0].max(0.0)
        })
    }

    /// `play`, the options before the first tap drawn by one seed and the rest by another.
    pub fn retrail(&mut self, first: u64, rest: u64) -> Cut {
        let base = self.base;
        let mut out = Cut::default();
        let fin = self.with(|e, sl, r0| {
            let (mut s, mut t, mut k) = (([1; 4], sl, 1, r0), e.turns, 0u64);
            loop {
                if t == 0 {
                    return Some(ti(s.0, s.1));
                }
                let seed = if t == e.turns { first } else { rest };
                let mut rng = StdRng::seed_from_u64(mix(seed, t as u64 * 64 + k));
                let sb = sub(s.0, s.2, t == 1);
                let drawn = draw4(sb, &mut rng);
                let mut a = e.advise(s, t, drawn);
                a[0] -= TIE;
                let best = (0..3)
                    .max_by(|&x, &y| a[x].partial_cmp(&a[y]).unwrap())
                    .unwrap();
                if best == 2 {
                    return (t != e.turns).then(|| ti(s.0, s.1));
                }
                k += 1;
                if best == 1 {
                    s.3 -= 1;
                    out.rerolls += 1;
                    continue;
                }
                out.gold += gold(s.2);
                out.taps += 1;
                if t == e.turns && first != rest {
                    rng = StdRng::seed_from_u64(mix(rest, t as u64 * 64 + k));
                }
                let (ks, m) = kids(sb.ops[drawn[rng.random_range(0..4)]], s);
                s = ks[rng.random_range(0..m)];
                t -= 1;
                k = 0;
            }
        });
        out.gem = fin.map(|i| gem_at(base, i).unwrap());
        out.worth = fin.map_or(0.0, |i| self.term[i]);
        out
    }
}

/// the finished gem at an end table's index (None: no gem has both effects the same)
pub fn gem_at(base: usize, i: usize) -> Option<Gem> {
    let sl = [i / 4 % 4, i % 4];
    (sl[0] != sl[1]).then(|| gem_of(base, lv_of(i / 16), sl))
}

/// The best cut of a gem under a hard budget: by units of `unit` gold left, the most mean value when
/// ending with gem `i` and `y` units is worth `term[i] + after[y]` (raw: `after[y]`).
pub fn budgeted(term: &[f64], rarity: usize, sl: [usize; 2], unit: f64, after: &[f64]) -> Vec<f64> {
    use rayon::prelude::*;
    type Layer = HashMap<(u32, usize, usize), (St, Vec<f64>)>;
    let cls = &classes().0;
    let (turns, free) = RARITIES[rarity];
    let key = |s: &St| (cls[ti(s.0, s.1)], s.2, s.3);
    // an equal state may be there already, its effects the other way around
    let add = |l: &mut Layer, s: St| {
        l.entry(key(&s)).or_insert((s, vec![]));
    };
    // nothing within reach beats stopping
    let ub = upper(term, turns);
    let over = |s: &St, d: usize| {
        ub[turns - d][cls[ti(s.0, s.1)] as usize] <= if d == 0 { 0.0 } else { term[ti(s.0, s.1)] }
    };
    // every state after each number of processes
    let mut layers: Vec<Layer> = vec![Layer::new()];
    add(&mut layers[0], ([1; 4], sl, 1, free));
    for d in 0..turns {
        let mut next = Layer::new();
        for (s, _) in layers[d].values().filter(|x| !over(&x.0, d)) {
            for &op in &sub(s.0, s.2, d + 1 == turns).ops {
                let (ks, m) = kids(op, *s);
                for k in &ks[..m] {
                    let mut k = *k;
                    loop {
                        add(&mut next, k);
                        if k.3 == 0 {
                            break;
                        }
                        k.3 -= 1;
                    }
                }
            }
        }
        layers.push(next);
    }
    let fin = |s: &St, y: usize| term[ti(s.0, s.1)] + after[y];
    for (s, v) in layers[turns].values_mut() {
        *v = (0..after.len()).map(|y| fin(s, y)).collect();
    }
    for d in (0..turns).rev() {
        let (a, b) = layers.split_at_mut(d + 1);
        let (layer, next) = (&mut a[d], &b[0]);
        for r in 0..RC {
            let todo: Vec<St> = (layer.values().map(|x| x.0)).filter(|s| s.3 == r).collect();
            let done: Vec<Vec<f64>> = (todo.par_iter())
                .map(|s| {
                    if over(s, d) {
                        let stop = |y| if d == 0 { after[y] } else { fin(s, y) };
                        return (0..after.len()).map(stop).collect();
                    }
                    let sb = sub(s.0, s.2, d + 1 == turns);
                    let pay = (gold(s.2) / unit).round() as usize;
                    let ops: Vec<([&Vec<f64>; 2], usize)> = (sb.ops.iter())
                        .map(|&op| {
                            let (ks, m) = kids(op, *s);
                            (ks.map(|k| &next[&key(&k)].1), m)
                        })
                        .collect();
                    let again = (r > 0 && d > 0).then(|| &layer[&(key(s).0, s.2, r - 1)].1);
                    (0..after.len())
                        .map(|y| {
                            let mut keep = if d == 0 { after[y] } else { fin(s, y) };
                            if let Some(v) = again {
                                keep = keep.max(v[y]);
                            }
                            if y < pay {
                                return keep;
                            }
                            let mut kv = [(0.0, 0.0); 24];
                            for (o, (v, m)) in kv.iter_mut().zip(&ops) {
                                o.0 = v[..*m].iter().map(|v| v[y - pay]).sum::<f64>() / *m as f64;
                            }
                            expect(sb, &kv[..ops.len()], 0.0, 0.0, (keep, 0.0)).0
                        })
                        .collect()
                })
                .collect();
            for (s, v) in todo.iter().zip(done) {
                layer.get_mut(&key(s)).unwrap().1 = v;
            }
        }
        layers.truncate(d + 1);
    }
    layers.remove(0).into_values().next().unwrap().1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::Role;

    // the table of a made-up DPS account's grid for base cost 9 on the Order side
    fn term() -> Vec<f64> {
        let wearer = crate::astrogems::tests::wearer(Role::Dps);
        let cores = crate::astrogems::tests::cores(&wearer, 2);
        let grid = account(&wearer, &cores, 40, 1);
        myopic_table(&Pack::new(&wearer, &cores, &grid), 1, 0)
    }

    #[test]
    fn opening_is_the_mean_after_it() {
        let term = term();
        let price = 1.0 / 4e6;
        let mut c = Cutter::new(term, 1, 1, [0, 1], price);
        for first in 0..4 {
            let n = 20000;
            let all = (0..n).map(|i| c.retrail(first, 1000 + i));
            let all: Vec<f64> = all.map(|x| x.worth - price * x.gold).collect();
            let mean = all.iter().sum::<f64>() / n as f64;
            let sd = (all.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
            let off = (mean - c.opening(first)) / (sd / (n as f64).sqrt()).max(1e-12);
            assert!(
                off.abs() < 4.0,
                "{first}: {mean} {} {off}",
                c.opening(first)
            );
        }
    }

    /// the chances add up to the value and gold of the solver, and fit gems really cut
    #[test]
    fn law_is_what_is_played() {
        let term = term();
        for (rarity, g) in [(2, 4e5), (1, 4e6), (0, 1e6)] {
            let mut c = Cutter::new(term.clone(), 1, rarity, [0, 2], 1.0 / g);
            let (law, gold) = c.law();
            let mean = |l: &[f64]| l.iter().zip(&term).map(|(p, x)| p * x).sum::<f64>();
            assert!((gold - c.gold).abs() < 1e-6 * gold, "{gold} {}", c.gold);
            assert!((mean(&law) - gold / g - c.value).abs() < 1e-9);
            // the sampled one: its own policy, a little worse than it thinks
            let mut near = Cutter::near(term.clone(), 1, rarity, [0, 2], 1.0 / g);
            let (law, gold) = near.law();
            let real = mean(&law) - gold / g;
            assert!(
                real <= c.value + 1e-9 && real > 0.99 * c.value,
                "{real} {}",
                c.value
            );
            let n = 20000;
            let used = (0..n).filter(|&i| near.play(i).worth > 0.0).count() as f64;
            let p: f64 = (law.iter().zip(&term))
                .filter(|x| *x.1 > 0.0)
                .map(|x| x.0)
                .sum();
            let off = (used - n as f64 * p) / (n as f64 * p * (1.0 - p)).sqrt();
            assert!(off.abs() < 4.0, "{off}");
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
                        let p = sb.tab.p4
                            [((sb.cls[i] * 8 + sb.cls[j]) * 8 + sb.cls[kk]) * 8 + sb.cls[l]];
                        let x = (kv[i].0 + kv[j].0 + kv[kk].0 + kv[l].0) * 0.25 - c;
                        let gx = g + (kv[i].1 + kv[j].1 + kv[kk].1 + kv[l].1) * 0.25;
                        let b = if x > k.0 + TIE { (x, gx) } else { k };
                        out.0 += p * b.0;
                        out.1 += p * b.1;
                    }
                }
            }
        }
        out
    }

    #[test]
    fn expect_matches_brute() {
        let mut rng = StdRng::seed_from_u64(1);
        for i in 0..300 {
            let sb = sub(lv_of(i * 2), i % NN, i % 5 == 0);
            let kv: Vec<(f64, f64)> = (sb.ops.iter())
                .map(|_| (rng.random(), rng.random()))
                .collect();
            let k = (rng.random(), 0.5);
            let (a, b) = (
                expect(sb, &kv, 0.1, 1.0, k),
                expect_brute(sb, &kv, 0.1, 1.0, k),
            );
            assert!((a.0 - b.0).abs() + (a.1 - b.1).abs() < 1e-12);
        }
    }

    /// the sampled solver finds about the value of the exact one
    #[test]
    fn near_is_near() {
        let term = term();
        for (r, g) in [(0, 4e5), (1, 4e5), (1, 4e6), (2, 4e6)] {
            let a = Cutter::new(term.clone(), 1, r, [0, 1], 1.0 / g);
            let b = Cutter::near(term.clone(), 1, r, [0, 1], 1.0 / g);
            let off = (a.value - b.value).abs();
            assert!(
                off < 0.02 * a.value + 1e-3,
                "{r} {g}: {} {}",
                a.value,
                b.value
            );
        }
    }

    /// a gem solved after others on the same table is worth what it is alone
    #[test]
    fn start_matches_new() {
        let term = term();
        let new = |r, sl| Cutter::new(term.clone(), 1, r, sl, 1.0 / 4e5);
        let mut c = new(2, [0, 1]);
        for (r, sl) in [(1, [2, 0]), (0, [0, 1]), (2, [3, 2]), (1, [1, 3])] {
            c.start(r, sl);
            let alone = new(r, sl);
            assert!((c.value - alone.value).abs() < 1e-12);
            assert!((c.gold - alone.gold).abs() < 1e-6);
        }
    }

    /// with gold worth the same throughout and plenty of it, a budget changes nothing
    #[test]
    fn budgeted_matches_priced() {
        let term = term();
        let price = 1.0 / 4e5;
        let after: Vec<f64> = (0..1200).map(|y| y as f64 * 900.0 * price).collect();
        for rarity in [2, 1] {
            let v = budgeted(&term, rarity, [0, 1], 900.0, &after);
            let c = Cutter::new(term.clone(), 1, rarity, [0, 1], price);
            let gain = v[1199] - after[1199];
            assert!(
                (gain - c.value).abs() < 1e-9,
                "{rarity}: {gain} {}",
                c.value
            );
        }
    }
}
