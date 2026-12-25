//! Two upgrades with owned materials (leftovers worthless): exact adaptive DP against frozen plans,
//! for least mean gold to finish both (today's objective) and most mean CP within a gold budget.
//! The state is each upgrade's (taps, juiced taps, done), which fixes what has been used.
//! arg: input JSON {cases: [Case]} from prep.py owned; prints one JSON line per case.
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::time::Instant;

const SCALE: i64 = 100_000;
const NM: usize = 9;
type Mats = [f64; NM];

#[derive(Deserialize)]
struct UpIn {
    base: i64,
    bonus: i64,
    bonus_max: i64,
    threshold: i64,
    tap: Mats,
    unlock: Mats,
    juice_rate: i64,
    juice: Mats,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    ups: [UpIn; 2],
    /// the second is the next level of the first's piece
    sequential: bool,
    price: Mats,
    owned: Mats,
    /// by done set: bit 0 first upgrade, bit 1 second
    cp: [f64; 4],
    budget_fracs: Vec<f64>,
}

#[derive(Deserialize)]
struct Input {
    cases: Vec<Case>,
}

#[derive(Clone, Copy)]
struct Act {
    p: f64,
    d: u8,
    succ: u32,
    fail: u32,
}

/// Not-done states (k taps, j juiced) in order of k, then done states; every move goes up in index.
struct Local {
    done: Vec<bool>,
    usage: Vec<Mats>,
    acts: Vec<Vec<Act>>,
}

impl Local {
    fn new(u: &UpIn) -> Local {
        let mut index: HashMap<(u32, u32), u32> = HashMap::new();
        let mut states = vec![(0u32, 0u32, 0i64)];
        index.insert((0, 0), 0);
        let mut raw: Vec<Vec<(f64, u8, (u32, u32), bool)>> = Vec::new();
        let mut i = 0;
        while i < states.len() {
            let (k, j, a) = states[i];
            let mut list = Vec::new();
            let ds: &[u8] = if a >= u.threshold { &[0] } else { &[0, 1] };
            for &d in ds {
                let rate = if a >= u.threshold {
                    SCALE
                } else {
                    (u.base + (u.bonus * k as i64).min(u.bonus_max) + d as i64 * u.juice_rate)
                        .min(SCALE)
                };
                let next = (k + 1, j + d as u32);
                let can_fail = rate < SCALE;
                if can_fail && !index.contains_key(&next) {
                    index.insert(next, states.len() as u32);
                    states.push((next.0, next.1, a + rate));
                }
                list.push((rate as f64 / SCALE as f64, d, next, can_fail));
            }
            raw.push(list);
            i += 1;
        }
        let n = states.len();
        let mut done_index: HashMap<(u32, u32), u32> = HashMap::new();
        let mut done_keys = Vec::new();
        for list in &raw {
            for &(_, _, next, _) in list {
                done_index.entry(next).or_insert_with(|| {
                    done_keys.push(next);
                    (n + done_keys.len() - 1) as u32
                });
            }
        }
        let acts = raw
            .iter()
            .map(|list| {
                list.iter()
                    .map(|&(p, d, next, can_fail)| {
                        let succ = done_index[&next];
                        Act {
                            p,
                            d,
                            succ,
                            fail: if can_fail { index[&next] } else { succ },
                        }
                    })
                    .collect()
            })
            .collect();
        let use_of = |k: u32, j: u32| {
            let mut m = [0.0; NM];
            for x in 0..NM {
                m[x] = if k > 0 { u.unlock[x] } else { 0.0 }
                    + k as f64 * u.tap[x]
                    + j as f64 * u.juice[x];
            }
            m
        };
        let mut usage: Vec<Mats> = states.iter().map(|&(k, j, _)| use_of(k, j)).collect();
        usage.extend(done_keys.iter().map(|&(k, j)| use_of(k, j)));
        let mut done = vec![false; n];
        done.extend(vec![true; done_keys.len()]);
        Local { done, usage, acts }
    }

    fn act(&self, s: usize, d: u8) -> Act {
        let list = &self.acts[s];
        *list.iter().find(|a| a.d == d).unwrap_or(&list[0])
    }

    /// (done state, chance) under a plan
    fn outcomes(&self, plan: &[u8]) -> Vec<(usize, f64)> {
        let (mut s, mut surv, mut k) = (0usize, 1.0, 0);
        let mut out = Vec::new();
        loop {
            let a = self.act(s, *plan.get(k).unwrap_or(&0));
            out.push((a.succ as usize, surv * a.p));
            surv *= 1.0 - a.p;
            if a.fail == a.succ || surv == 0.0 {
                return out;
            }
            s = a.fail as usize;
            k += 1;
        }
    }

    /// the plan maximising the mean of g over the done state; exact
    fn best_response(&self, g: &dyn Fn(usize) -> f64) -> (f64, Vec<u8>) {
        let n = self.acts.len();
        let mut val = vec![0.0; n];
        let mut pick = vec![0u8; n];
        for s in (0..n).rev() {
            let mut best = f64::NEG_INFINITY;
            for a in &self.acts[s] {
                let rest = if a.fail == a.succ {
                    0.0
                } else {
                    val[a.fail as usize]
                };
                let v = a.p * g(a.succ as usize) + (1.0 - a.p) * rest;
                if v > best + 1e-12 {
                    best = v;
                    pick[s] = a.d;
                }
            }
            val[s] = best;
        }
        let (mut s, mut plan) = (0usize, Vec::new());
        loop {
            let a = self.act(s, pick[s]);
            plan.push(pick[s]);
            if a.fail == a.succ {
                return (val[0], plan);
            }
            s = a.fail as usize;
        }
    }
}

struct Pb<'a> {
    case: &'a Case,
    l: [Local; 2],
}

impl Pb<'_> {
    fn spend(&self, a: &Mats, b: &Mats) -> f64 {
        (0..NM)
            .map(|x| self.case.price[x] * (a[x] + b[x] - self.case.owned[x]).max(0.0))
            .sum()
    }

    /// exact adaptive value; budget None means finish both at least mean gold
    fn adaptive(&self, budget: Option<f64>) -> f64 {
        let (l0, l1) = (&self.l[0], &self.l[1]);
        let (n0, n1) = (l0.done.len(), l1.done.len());
        let mut v = vec![0.0f64; n0 * n1];
        let seq = self.case.sequential;
        for i0 in (0..n0).rev() {
            for i1 in (0..n1).rev() {
                let (d0, d1) = (l0.done[i0], l1.done[i1]);
                let idx = i0 * n1 + i1;
                let mut best = match budget {
                    None if d0 && d1 => {
                        v[idx] = self.spend(&l0.usage[i0], &l1.usage[i1]);
                        continue;
                    }
                    None => f64::INFINITY,
                    Some(_) => self.case.cp[d0 as usize + 2 * d1 as usize],
                };
                let mut consider = |a: &Act, succ: usize, fail: usize, post: f64| {
                    if let Some(b) = budget {
                        if post > b {
                            return;
                        }
                        best = best.max(a.p * v[succ] + (1.0 - a.p) * v[fail]);
                    } else {
                        best = best.min(a.p * v[succ] + (1.0 - a.p) * v[fail]);
                    }
                };
                if !d0 {
                    for a in &l0.acts[i0] {
                        let post = if budget.is_some() {
                            self.spend(&l0.usage[a.fail as usize], &l1.usage[i1])
                        } else {
                            0.0
                        };
                        consider(
                            a,
                            a.succ as usize * n1 + i1,
                            a.fail as usize * n1 + i1,
                            post,
                        );
                    }
                }
                if !d1 && (!seq || d0) {
                    for a in &l1.acts[i1] {
                        let post = if budget.is_some() {
                            self.spend(&l0.usage[i0], &l1.usage[a.fail as usize])
                        } else {
                            0.0
                        };
                        consider(
                            a,
                            idx - i1 + a.succ as usize,
                            idx - i1 + a.fail as usize,
                            post,
                        );
                    }
                }
                v[idx] = best;
            }
        }
        v[0]
    }

    fn frozen_gold(&self, plans: &[Vec<u8>; 2]) -> f64 {
        let (o0, o1) = (self.l[0].outcomes(&plans[0]), self.l[1].outcomes(&plans[1]));
        let mut e = 0.0;
        for &(s0, p0) in &o0 {
            for &(s1, p1) in &o1 {
                e += p0 * p1 * self.spend(&self.l[0].usage[s0], &self.l[1].usage[s1]);
            }
        }
        e
    }

    /// E[CP] of doing `first` then the other, each counted iff the spend through it fits
    fn frozen_cp(&self, plans: &[Vec<u8>; 2], first: usize, b: f64) -> f64 {
        let cp = &self.case.cp;
        let (da, db) = (cp[1 << first] - cp[0], cp[3] - cp[1 << first]);
        let zero = [0.0; NM];
        let (oa, ob) = (
            self.l[first].outcomes(&plans[first]),
            self.l[1 - first].outcomes(&plans[1 - first]),
        );
        let mut e = cp[0];
        for &(sa, pa) in &oa {
            let ua = &self.l[first].usage[sa];
            if self.spend(ua, &zero) > b {
                continue;
            }
            e += pa * da;
            for &(sb, pb) in &ob {
                if self.spend(ua, &self.l[1 - first].usage[sb]) <= b {
                    e += pa * pb * db;
                }
            }
        }
        e
    }

    /// coordinate ascent of exact best responses; score is maximised
    fn tune(
        &self,
        mut plans: [Vec<u8>; 2],
        first: usize,
        budget: Option<f64>,
    ) -> (f64, [Vec<u8>; 2]) {
        let score = |plans: &[Vec<u8>; 2]| match budget {
            None => -self.frozen_gold(plans),
            Some(b) => self.frozen_cp(plans, first, b),
        };
        let mut value = score(&plans);
        let cp = &self.case.cp;
        let zero = [0.0; NM];
        loop {
            let mut improved = false;
            for u in 0..2 {
                let o = self.l[1 - u].outcomes(&plans[1 - u]);
                let ou: Vec<(&Mats, f64)> = o
                    .iter()
                    .map(|&(s, p)| (&self.l[1 - u].usage[s], p))
                    .collect();
                let lu = &self.l[u];
                let g: Box<dyn Fn(usize) -> f64> = match budget {
                    None => Box::new(|s| {
                        -ou.iter()
                            .map(|&(m, p)| p * self.spend(&lu.usage[s], m))
                            .sum::<f64>()
                    }),
                    Some(b) => {
                        let (da, db) = (cp[1 << first] - cp[0], cp[3] - cp[1 << first]);
                        if u == first {
                            Box::new(move |s| {
                                if self.spend(&lu.usage[s], &zero) > b {
                                    return 0.0;
                                }
                                da + db
                                    * ou.iter()
                                        .filter(|&&(m, _)| self.spend(&lu.usage[s], m) <= b)
                                        .map(|x| x.1)
                                        .sum::<f64>()
                            })
                        } else {
                            Box::new(move |s| {
                                db * ou
                                    .iter()
                                    .filter(|&&(m, _)| self.spend(&lu.usage[s], m) <= b)
                                    .map(|x| x.1)
                                    .sum::<f64>()
                            })
                        }
                    }
                };
                let (_, plan) = lu.best_response(&*g);
                let mut cand = plans.clone();
                cand[u] = plan;
                let v = score(&cand);
                if v > value + 1e-9 {
                    (value, plans, improved) = (v, cand, true);
                }
            }
            if !improved {
                return (value, plans);
            }
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let input: Input = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
    for case in &input.cases {
        let t = Instant::now();
        let pb = Pb {
            case,
            l: [Local::new(&case.ups[0]), Local::new(&case.ups[1])],
        };
        eprintln!(
            "{}: local states {} x {}",
            case.name,
            pb.l[0].done.len(),
            pb.l[1].done.len()
        );
        let long = |l: &Local| vec![1u8; l.acts.len()];
        let starts = |pb: &Pb| {
            [
                [vec![0u8; 1], vec![0u8; 1]],
                [long(&pb.l[0]), long(&pb.l[1])],
            ]
        };
        // least mean gold, both finished
        let gold_adaptive = pb.adaptive(None);
        let (gold_frozen, gold_plans) = starts(&pb)
            .into_iter()
            .map(|p| pb.tune(p, 0, None))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        let gold_frozen = -gold_frozen;
        let firsts: Vec<usize> = if case.sequential { vec![0] } else { vec![0, 1] };
        let mut rows = Vec::new();
        for &f in &case.budget_fracs {
            let b = f * gold_frozen;
            let adaptive = pb.adaptive(Some(b));
            let mut frozen = f64::NEG_INFINITY;
            let mut frozen_gold_plans = f64::NEG_INFINITY;
            let mut order = 0;
            for &first in &firsts {
                frozen_gold_plans = frozen_gold_plans.max(pb.frozen_cp(&gold_plans, first, b));
                for p in starts(&pb).into_iter().chain([gold_plans.clone()]) {
                    let (v, _) = pb.tune(p, first, Some(b));
                    if v > frozen {
                        (frozen, order) = (v, first);
                    }
                }
            }
            rows.push(
                json!({"frac": f, "budget_gold": b, "adaptive": adaptive, "frozen": frozen,
                "frozen_gold_plans": frozen_gold_plans, "frozen_first": order}),
            );
        }
        println!(
            "{}",
            json!({"name": case.name, "cp0": case.cp[0], "cp_all": case.cp[3],
            "gold_adaptive": gold_adaptive, "gold_frozen": gold_frozen, "rows": rows,
            "states": [pb.l[0].done.len(), pb.l[1].done.len()], "secs": t.elapsed().as_secs_f64()})
        );
    }
}
