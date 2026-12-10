// One gem cut against a fixed grid (myopic): score = %CP gain of repacking the equipped 24 plus
// this gem, minus gold / G. Exact DP (process / reroll / stop after seeing the draw), the
// always-process player, and "give up if points <= x after step n" rules fitted per account.
// Mechanics follow ignored/astrogem/cut/cut_dp.py; the gem keeps its willpower, points and
// effect slots apart.
use crate::*;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
pub static CNT: [AtomicUsize; 4] = [AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0)];

const RC: usize = 6; // rerolls held, capped
const GOLD: f64 = 900.0; // per process at cost modifier 0
// turns, rerolls (the paid one treated as free), share of raw gems
const RARITIES: [(usize, usize, f64, &str); 3] = [
    (9, 3, 0.5, "epic"),
    (7, 2, 0.35, "rare"),
    (5, 1, 0.15, "uncommon"),
];

#[derive(Clone, Copy)]
enum Op {
    Stat(usize, i32),
    Eff(usize),
    Cost(i32),
    Reroll(usize),
    Nothing,
}

struct Sub {
    ops: Vec<Op>,
    idx: Vec<[u8; 4]>,
    p: Vec<f64>,
    incl: Vec<f64>, // chance each op is the one applied
}

// lv: willpower efficiency, points, effect 1, effect 2; sl: effect slots (indices into OPTS[base])
type St = ([i32; 4], [usize; 2], i32, usize); // lv, sl, cost modifier, rerolls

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

// same value: the two effects swapped, or the two support options (slots 2, 3) swapped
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

fn ci(cm: i32) -> usize {
    ((cm + 100) / 100) as usize
}

fn sub(lv: [i32; 4], cm: i32, last: bool) -> &'static Sub {
    static C: OnceLock<Vec<OnceLock<Sub>>> = OnceLock::new();
    let c = C.get_or_init(|| (0..625 * 6).map(|_| OnceLock::new()).collect());
    c[(li(lv) * 3 + ci(cm)) * 2 + last as usize].get_or_init(|| build_sub(lv, cm, last))
}

// 4 distinct ops drawn by weight without replacement; the subset's chance sums its 24 orders
fn build_sub(lv: [i32; 4], cm: i32, last: bool) -> Sub {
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
        if cm < 100 {
            its.push((1.75, Op::Cost(100)));
        }
        if cm > -100 {
            its.push((1.75, Op::Cost(-100)));
        }
        its.extend([(2.5, Op::Reroll(1)), (0.75, Op::Reroll(2))]);
    }
    let w: Vec<f64> = its.iter().map(|x| x.0).collect();
    let n = w.len();
    let tot: f64 = w.iter().sum();
    let (mut idx, mut p, mut incl) = (vec![], vec![], vec![0.0; n]);
    for a in 0..n {
        for b in a + 1..n {
            for c in b + 1..n {
                for d in c + 1..n {
                    let s = [a, b, c, d];
                    let mut q = 0.0;
                    for i in 0..4 {
                        for j in 0..4 {
                            for k in 0..4 {
                                if i == j || k == i || k == j {
                                    continue;
                                }
                                let (mut x, mut left) = (1.0, tot);
                                for m in [s[i], s[j], s[k], s[6 - i - j - k]] {
                                    x *= w[m] / left;
                                    left -= w[m];
                                }
                                q += x;
                            }
                        }
                    }
                    for m in s {
                        incl[m] += q / 4.0;
                    }
                    idx.push([a as u8, b as u8, c as u8, d as u8]);
                    p.push(q);
                }
            }
        }
    }
    Sub {
        ops: its.iter().map(|x| x.1).collect(),
        idx,
        p,
        incl,
    }
}

fn kids(op: Op, s: St) -> ([St; 2], usize) {
    let (mut lv, sl, cm, r) = s;
    match op {
        Op::Stat(p, c) => {
            lv[p] += c;
            ([(lv, sl, cm, r); 2], 1)
        }
        // the effect moves to one of the 2 options it and the other effect don't hold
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
        Op::Cost(d) => ([(lv, sl, (cm + d).clamp(-100, 100), r); 2], 1),
        Op::Reroll(k) => ([(lv, sl, cm, (r + k).min(RC - 1)); 2], 1),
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

// (score, gold) of the best policy
struct Exact<'a> {
    turns: usize,
    term: &'a [f64],
    ub: &'a [Vec<f64>],
    price: f64,
    reroll: bool,
    memo: Vec<(f64, f64)>,
}

impl Exact<'_> {
    fn new<'a>(
        turns: usize,
        term: &'a [f64],
        ub: &'a [Vec<f64>],
        price: f64,
        reroll: bool,
    ) -> Exact<'a> {
        Exact {
            turns,
            term,
            ub,
            price,
            reroll,
            memo: vec![(f64::NAN, 0.0); 10000 * (turns + 1) * RC * 3],
        }
    }

    fn v(&mut self, s: St, t: usize) -> (f64, f64) {
        let (lv, sl, cm, r) = s;
        let i = ti(lv, sl);
        if t == 0 {
            return (self.term[i], 0.0);
        }
        let n = self.turns - t;
        let stop = if n == 0 { 0.0 } else { self.term[i] };
        if self.ub[t][i] <= stop {
            return (stop, 0.0);
        }
        let mi = ((canon(lv, sl) * (self.turns + 1) + t) * RC + r) * 3 + ci(cm);
        if !self.memo[mi].0.is_nan() {
            return self.memo[mi];
        }
        CNT[0].fetch_add(1, Relaxed);
        let sb = sub(lv, cm, t == 1);
        let gold = GOLD * (1.0 + cm as f64 / 100.0);
        let kv: Vec<(f64, f64)> = sb
            .ops
            .iter()
            .map(|&op| {
                let (ks, m) = kids(op, s);
                let mut a = (0.0, 0.0);
                for k in &ks[..m] {
                    let mut k = *k;
                    if !self.reroll {
                        k.3 = 0;
                    }
                    let x = self.v(k, t - 1);
                    a.0 += x.0 / m as f64;
                    a.1 += x.1 / m as f64;
                }
                a
            })
            .collect();
        let mut keep = (stop, 0.0);
        if self.reroll && r > 0 && n > 0 {
            let x = self.v((lv, sl, cm, r - 1), t);
            if x.0 > keep.0 {
                keep = x;
            }
        }
        // all 4-option draws on one side of the alternative: no need to list them
        let mut sorted: Vec<f64> = kv.iter().map(|k| k.0).collect();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let k = sorted.len();
        if sorted[k - 4..].iter().sum::<f64>() * 0.25 - gold * self.price <= keep.0 {
            self.memo[mi] = keep;
            return keep;
        }
        if sorted[..4].iter().sum::<f64>() * 0.25 - gold * self.price > keep.0 {
            let mut out = (-gold * self.price, gold);
            for (j, x) in kv.iter().enumerate() {
                out.0 += sb.incl[j] * x.0;
                out.1 += sb.incl[j] * x.1;
            }
            self.memo[mi] = out;
            return out;
        }
        CNT[1].fetch_add(1, Relaxed);
        CNT[2].fetch_add(sb.p.len(), Relaxed);
        let mut out = (0.0, 0.0);
        for (q, ix) in sb.p.iter().zip(&sb.idx) {
            let mut a = (-gold * self.price, gold);
            for &j in ix {
                a.0 += kv[j as usize].0 * 0.25;
                a.1 += kv[j as usize].1 * 0.25;
            }
            let b = if a.0 > keep.0 { a } else { keep };
            out.0 += q * b.0;
            out.1 += q * b.1;
        }
        self.memo[mi] = out;
        out
    }

    fn root(&mut self, r0: usize) -> (f64, f64) {
        let ps = slot_pairs();
        let mut a = (0.0, 0.0);
        for &sl in &ps {
            let x = self.v(
                ([1; 4], sl, 0, if self.reroll { r0 } else { 0 }),
                self.turns,
            );
            a.0 += x.0 / ps.len() as f64;
            a.1 += x.1 / ps.len() as f64;
        }
        a
    }
}

// x[0] >= 4: don't cut; x[n], n >= 1: give up if the level sum is <= x[n] after n processes.
// Never rerolls. All x = 3 is the always-process player. Evaluated over every state, by layer.
type L = Vec<(f64, f64)>; // (score, gold) per state

fn states() -> &'static Vec<([i32; 4], [usize; 2], i32)> {
    static S: OnceLock<Vec<([i32; 4], [usize; 2], i32)>> = OnceLock::new();
    S.get_or_init(|| {
        let mut v = vec![];
        for i in 0..625 {
            for sl in slot_pairs() {
                for cm in [-100, 0, 100] {
                    v.push((lv_of(i), sl, cm));
                }
            }
        }
        v
    })
}

fn si(lv: [i32; 4], sl: [usize; 2], cm: i32) -> usize {
    ti(lv, sl) * 3 + ci(cm)
}

// value of processing once more at layer t (t turns left), given the next layer's values
fn cont(t: usize, price: f64, next: &L) -> L {
    let mut c = vec![(0.0, 0.0); 30000];
    for &(lv, sl, cm) in states() {
        let sb = sub(lv, cm, t == 1);
        let gold = GOLD * (1.0 + cm as f64 / 100.0);
        let mut o = (-gold * price, gold);
        for (j, &op) in sb.ops.iter().enumerate() {
            let (ks, m) = kids(op, (lv, sl, cm, 0));
            for k in &ks[..m] {
                let x = next[si(k.0, k.1, k.2)];
                o.0 += sb.incl[j] / m as f64 * x.0;
                o.1 += sb.incl[j] / m as f64 * x.1;
            }
        }
        c[si(lv, sl, cm)] = o;
    }
    c
}

fn decide(turns: usize, t: usize, x: &[i32], term: &[f64], c: L) -> L {
    let n = turns - t;
    let mut v = c;
    for &(lv, sl, cm) in states() {
        let s = si(lv, sl, cm);
        if n == 0 && x[0] >= 4 {
            v[s] = (0.0, 0.0);
        } else if n > 0 && lv.iter().sum::<i32>() <= x[n] {
            v[s] = (term[ti(lv, sl)], 0.0);
        }
    }
    v
}

fn last(term: &[f64]) -> L {
    let mut v = vec![(0.0, 0.0); 30000];
    for &(lv, sl, cm) in states() {
        v[si(lv, sl, cm)] = (term[ti(lv, sl)], 0.0);
    }
    v
}

fn root(v: &L) -> (f64, f64) {
    let ps = slot_pairs();
    ps.iter().fold((0.0, 0.0), |a, &sl| {
        let x = v[si([1; 4], sl, 0)];
        (a.0 + x.0 / ps.len() as f64, a.1 + x.1 / ps.len() as f64)
    })
}

fn rule_eval(turns: usize, terms: &[&[f64]], price: f64, x: &[i32]) -> (f64, f64) {
    let mut a = (0.0, 0.0);
    for term in terms {
        let mut v = last(term);
        for t in 1..=turns {
            v = decide(turns, t, x, term, cont(t, price, &v));
        }
        let r = root(&v);
        a.0 += r.0 / terms.len() as f64;
        a.1 += r.1 / terms.len() as f64;
    }
    a
}

// chance of each state at step n before the rule's decision (doesn't depend on the grid)
fn forward(turns: usize, x: &[i32]) -> Vec<Vec<f64>> {
    let mut p = vec![vec![0.0; 30000]; turns + 1];
    for sl in slot_pairs() {
        p[0][si([1; 4], sl, 0)] = 1.0 / 12.0;
    }
    for n in 0..turns {
        let t = turns - n;
        for &(lv, sl, cm) in states() {
            let q = p[n][si(lv, sl, cm)];
            if q == 0.0 || (n > 0 && lv.iter().sum::<i32>() <= x[n]) {
                continue;
            }
            let sb = sub(lv, cm, t == 1);
            for (j, &op) in sb.ops.iter().enumerate() {
                let (ks, m) = kids(op, (lv, sl, cm, 0));
                for k in &ks[..m] {
                    p[n + 1][si(k.0, k.1, k.2)] += q * sb.incl[j] / m as f64;
                }
            }
        }
    }
    p
}

// exact coordinate ascent: x[n] is the best threshold given the others, from the
// chance of each state at step n (earlier thresholds) and its value of going on (later ones)
fn fit_rule(turns: usize, terms: &[&[f64]], price: f64) -> (Vec<i32>, f64) {
    let mut x = vec![3; turns];
    for _ in 0..10 {
        let p = forward(turns, &x);
        let mut vs: Vec<L> = terms.iter().map(|t| last(t)).collect();
        let mut moved = false;
        for t in 1..=turns {
            let n = turns - t;
            let cs: Vec<L> = vs.iter().map(|v| cont(t, price, v)).collect();
            if n > 0 {
                let mut d = [0.0; 21];
                for (term, c) in terms.iter().zip(&cs) {
                    for &(lv, sl, cm) in states() {
                        let s = si(lv, sl, cm);
                        if p[n][s] > 0.0 {
                            d[lv.iter().sum::<i32>() as usize] +=
                                p[n][s] * (term[ti(lv, sl)] - c[s].0) / terms.len() as f64;
                        }
                    }
                }
                let cum = |y: i32| d[..=y as usize].iter().sum::<f64>();
                let mut best = (x[n], cum(x[n]));
                for y in 3..=20 {
                    if cum(y) > best.1 + 1e-13 {
                        best = (y, cum(y));
                    }
                }
                if best.0 != x[n] {
                    x[n] = best.0;
                    moved = true;
                }
            }
            vs = terms
                .iter()
                .zip(cs)
                .map(|(term, c)| decide(turns, t, &x, term, c))
                .collect();
        }
        if !moved {
            break;
        }
    }
    let v = rule_eval(turns, terms, price, &x).0;
    if v < 0.0 {
        x[0] = 4;
    }
    (x, v.max(0.0))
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

// terms[base * 2 + side][ti]: %CP gain of adding the finished gem to the equipped grid
fn terms(cores: &[Core; 6], eq: &[Vec<Gem>; 2]) -> Vec<Vec<f64>> {
    let g0 = airplaner(cores, eq, false, true).score;
    let key = |g: &Gem| (g.req, g.pt, g.st);
    let mut want: HashMap<(usize, (u32, u32, [u32; 3])), Gem> = HashMap::new();
    for b in 0..3 {
        for side in 0..2 {
            for i in 0..625 {
                for sl in slot_pairs() {
                    let g = gem_of(b, lv_of(i), sl);
                    want.insert((side, key(&g)), g);
                }
            }
        }
    }
    let want: Vec<_> = want.into_iter().collect();
    let val: HashMap<_, f64> = want
        .par_iter()
        .map(|&(k, g)| {
            let side = k.0;
            // 12 equipped gems all at least as good: it can't enter (exact, see prune)
            let doms = eq[side].iter().filter(|e| dominates(e, &g, 0, 1)).count();
            if doms >= 12 {
                return (k, 0.0);
            }
            let mut gs = eq.clone();
            gs[side].push(g);
            (
                k,
                100.0 * (airplaner(cores, &gs, false, true).score / g0).ln(),
            )
        })
        .collect();
    (0..6)
        .map(|bs| {
            let mut t = vec![0.0; 10000];
            for i in 0..625 {
                for sl in slot_pairs() {
                    let g = gem_of(bs / 2, lv_of(i), sl);
                    t[ti(lv_of(i), sl)] = val[&(bs % 2, key(&g))];
                }
            }
            t
        })
        .collect()
}

pub fn check() {
    // P(level sum >= 16) with free processing: cut_dp.py gives 13.57489% (simple),
    // 29.44954% (3 rerolls); loakraken 25.48% (2 rerolls)
    let mut term = vec![0.0; 10000];
    for i in 0..625 {
        for sl in slot_pairs() {
            term[ti(lv_of(i), sl)] = (lv_of(i).iter().sum::<i32>() >= 16) as u8 as f64;
        }
    }
    let ub = upper(&term, 9);
    for r0 in [3, 2] {
        let v = Exact::new(9, &term, &ub, 0.0, true).root(r0).0;
        println!("epic, {r0} rerolls, optimal P(16+) = {:.5}%", v * 100.0);
    }
    let v = rule_eval(9, &[&term], 0.0, &[3; 9]).0;
    println!("epic, always process P(16+) = {:.5}%", v * 100.0);
}

struct Row {
    exact: (f64, f64),
    noreroll: f64,
    simple: f64,
    rule: f64,
    rule_gem: f64,
    x: Vec<i32>,
}

pub fn run(args: &[String]) {
    let reps: u64 = args.first().map(|s| s.parse().unwrap()).unwrap_or(30);
    let gs = [f64::INFINITY, 1e6, 2e5, 5e4];
    println!(
        "Score per raw gem = %CP gain - gold / G (G = gold per 1% CP). {reps} accounts per row."
    );
    println!("Losses are the share of the exact policy's summed score.");
    for (name, cores) in configs() {
        for hist in [40usize, 200] {
            let t0 = Instant::now();
            // rows[account][g][rarity]
            let rows: Vec<Vec<Vec<Row>>> = (0..reps)
                .into_par_iter()
                .map(|seed| {
                    let mut rng = StdRng::seed_from_u64(seed * 7919 + hist as u64);
                    let eq = exact(&cores, &pool(&mut rng, hist)).1;
                    let tm = terms(&cores, &eq);
                    gs.iter()
                        .map(|&g| {
                            let price = 1.0 / g;
                            RARITIES
                                .iter()
                                .map(|&(turns, r0, _, _)| {
                                    let ubs: Vec<_> = tm.iter().map(|t| upper(t, turns)).collect();
                                    let mean6 = |f: &dyn Fn(usize) -> (f64, f64)| {
                                        (0..6).fold((0.0, 0.0), |a, i| {
                                            let x = f(i);
                                            (a.0 + x.0 / 6.0, a.1 + x.1 / 6.0)
                                        })
                                    };
                                    let exact = mean6(&|i| {
                                        Exact::new(turns, &tm[i], &ubs[i], price, true).root(r0)
                                    });
                                    let noreroll = mean6(&|i| {
                                        Exact::new(turns, &tm[i], &ubs[i], price, false).root(0)
                                    })
                                    .0;
                                    let all: Vec<&[f64]> =
                                        tm.iter().map(|t| t.as_slice()).collect();
                                    let simple = rule_eval(turns, &all, price, &vec![3; turns]).0;
                                    let (x, rule) = fit_rule(turns, &all, price);
                                    let rule_gem =
                                        mean6(&|i| (fit_rule(turns, &[&tm[i]], price).1, 0.0)).0;
                                    Row {
                                        exact,
                                        noreroll,
                                        simple,
                                        rule,
                                        rule_gem,
                                        x,
                                    }
                                })
                                .collect()
                        })
                        .collect()
                })
                .collect();
            println!(
                "\n## {name}, equipped = best 24 of {hist} per side ({:.0} s)",
                t0.elapsed().as_secs_f64()
            );
            println!(
                "| G | gem | exact score | its %CP | its gold | no reroll | always process | rule | rule per cost+side | typical rule (x0; x1..) |"
            );
            println!("|---|---|---|---|---|---|---|---|---|---|");
            for (gi, &g) in gs.iter().enumerate() {
                for (ri, &(_, _, _, rn)) in RARITIES.iter().enumerate() {
                    let rs: Vec<&Row> = rows.iter().map(|a| &a[gi][ri]).collect();
                    let n = rs.len() as f64;
                    let ex: f64 = rs.iter().map(|r| r.exact.0).sum();
                    let share = |f: &dyn Fn(&Row) -> f64| {
                        let s: f64 = rs.iter().map(|r| f(r)).sum();
                        format!("{:.1}%", (1.0 - s / ex) * 100.0)
                    };
                    let mut counts: HashMap<Vec<i32>, usize> = HashMap::new();
                    for r in &rs {
                        *counts.entry(r.x.clone()).or_default() += 1;
                    }
                    let (mx, mc) = counts.into_iter().max_by_key(|c| c.1).unwrap();
                    let gl = if g.is_infinite() {
                        "free".to_string()
                    } else {
                        format!("{:.0}k", g / 1000.0)
                    };
                    println!(
                        "| {gl} | {rn} | {:.4} | {:.4} | {:.0} | {} | {} | {} | {} | {:?} ({mc}/{}) |",
                        ex / n,
                        rs.iter().map(|r| r.exact.0 + r.exact.1 / g).sum::<f64>() / n,
                        rs.iter().map(|r| r.exact.1).sum::<f64>() / n,
                        share(&|r| r.noreroll),
                        share(&|r| r.simple),
                        share(&|r| r.rule),
                        share(&|r| r.rule_gem),
                        mx,
                        rs.len()
                    );
                }
            }
        }
    }
}

pub fn timing() {
    let (_, cores) = configs().remove(0);
    let mut rng = StdRng::seed_from_u64(1);
    let eq = exact(&cores, &pool(&mut rng, 40)).1;
    let t0 = Instant::now();
    let tm = terms(&cores, &eq);
    println!("terms {:.2}s", t0.elapsed().as_secs_f64());
    for g in [f64::INFINITY, 1e5] {
        let (turns, r0) = (9, 3);
        let t0 = Instant::now();
        let ub = upper(&tm[0], turns);
        println!("upper {:.2}s", t0.elapsed().as_secs_f64());
        let t0 = Instant::now();
        let e = Exact::new(turns, &tm[0], &ub, 1.0 / g, true).root(r0);
        println!("G {g}: exact {:?} {:.2}s states {:?}", e, t0.elapsed().as_secs_f64(), CNT.iter().map(|c| c.swap(0, Relaxed)).collect::<Vec<_>>());
        let t0 = Instant::now();
        let e = rule_eval(turns, &[&tm[0]], 1.0 / g, &[3; 9]);
        println!("simple {:?} {:.3}s", e, t0.elapsed().as_secs_f64());
        let t0 = Instant::now();
        let e = fit_rule(turns, &[&tm[0]], 1.0 / g);
        println!("fit {:?} {:.2}s", e, t0.elapsed().as_secs_f64());
    }
}
