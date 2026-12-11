// Cheap lookahead for the first of two gems, scored exactly against the joint DP, and a paired
// simulator for any number of gems. The candidates sample B's finished gem under its myopic
// policy against today's grid (start effects averaged), and add to A's own gain what B then
// adds, minus what B adds to a raw A: `subst` treats A and B as rivals for one place,
// E[(t_B - t_A(a))+] (same side only); `pair` scores the pair exactly (as slow as the joint;
// it separates the two sources of error); `pairpos` packs the pair only where both gain alone.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub mod fast;

// B's finished gems (ti; None = left raw) under its myopic policy, start drawn by class chance
fn b_samples(term_b: &[f64], b: Kind, price: f64, n: usize, seed: u64) -> Vec<Option<usize>> {
    let (turns, r0, _) = RARITIES[b.rar];
    let ub = upper(term_b, turns);
    let mut e = Exact::new(turns, term_b, &ub, price);
    let mut rng = StdRng::seed_from_u64(seed);
    (0..n)
        .map(|_| {
            let x: f64 = rng.r#gen();
            let mut c = 0;
            let mut acc = STARTS[0].1;
            while x > acc && c < 3 {
                c += 1;
                acc += STARTS[c].1;
            }
            let sl = STARTS[c].0;
            e.root(sl, r0);
            play(&mut e, sl, r0, &mut rng).0
        })
        .collect()
}

fn subst(term_a: &[f64], term_b: &[f64], smp: &[Option<usize>], same_side: bool) -> Vec<f64> {
    if !same_side {
        return term_a.to_vec();
    }
    let mut tb: Vec<f64> = smp.iter().map(|s| s.map_or(0.0, |i| term_b[i])).collect();
    tb.sort_by(|x, y| x.partial_cmp(y).unwrap());
    // suffix sums for E[(tb - x)+]
    let mut suf = vec![0.0; tb.len() + 1];
    for k in (0..tb.len()).rev() {
        suf[k] = suf[k + 1] + tb[k];
    }
    let n = tb.len() as f64;
    term_a
        .iter()
        .map(|&x| {
            let k = tb.partition_point(|&v| v <= x);
            x + (suf[k] - x * (tb.len() - k) as f64) / n - suf[0] / n
        })
        .collect()
}

fn pair(term_a: &[f64], idx: &[usize], tabs: &[Vec<f64>], smp: &[Option<usize>]) -> Vec<f64> {
    let n = smp.len() as f64;
    let m: Vec<f64> = tabs
        .iter()
        .map(|t| smp.iter().map(|s| s.map_or(0.0, |i| t[i])).sum::<f64>() / n)
        .collect();
    (0..10000).map(|i| term_a[i] + m[idx[i]] - m[0]).collect()
}

// `pair`, packing only an A and a B that each gain alone; any other A leaves B as it is.
// Per A, Bs go best first and one dominated by a B that adds nothing adds nothing.
fn pairpos(
    cores: &[Core; 6],
    eq: &[Vec<Gem>; 2],
    a: Kind,
    b: Kind,
    term_a: &[f64],
    term_b: &[f64],
    smp: &[Option<usize>],
) -> (Vec<f64>, usize) {
    let n = smp.len() as f64;
    let mut bw: HashMap<Key, f64> = HashMap::new();
    let mut m0 = 0.0;
    for &i in smp.iter().flatten() {
        if term_b[i] > 0.0 {
            *bw.entry(key(&gem_of(b.base, lv_of(i / 16), [i / 4 % 4, i % 4])))
                .or_default() += 1.0 / n;
            m0 += term_b[i] / n;
        }
    }
    let mut bs: Vec<(Gem, f64)> = bw
        .into_iter()
        .map(|(k, w)| {
            (
                Gem {
                    req: k.0,
                    pt: k.1,
                    st: k.2,
                },
                w,
            )
        })
        .collect();
    bs.sort_by_key(|(g, _)| std::cmp::Reverse(g.pt + g.st.iter().sum::<u32>() + 10 - g.req));
    let mut packs = 0;
    let mut va: HashMap<Key, f64> = HashMap::new();
    let mut out = term_a.to_vec();
    for li in 0..625 {
        for sl in slot_pairs() {
            let i = ti(lv_of(li), sl);
            if term_a[i] <= 0.0 {
                continue;
            }
            let ga = gem_of(a.base, lv_of(li), sl);
            let v = *va.entry(key(&ga)).or_insert_with(|| {
                let mut e1 = eq.clone();
                e1[a.side].push(ga);
                let c1 = airplaner(cores, &e1, false, true).score;
                let mut zero: Vec<Gem> = vec![];
                let mut v = 0.0;
                for &(gb, w) in &bs {
                    if zero.iter().any(|z| dominates(z, &gb, 0, 1)) {
                        continue;
                    }
                    let mut e2 = e1.clone();
                    e2[b.side].push(gb);
                    packs += 1;
                    let x = 100.0 * (airplaner(cores, &e2, false, true).score / c1).ln();
                    if x <= 0.0 {
                        zero.push(gb);
                    }
                    v += w * x.max(0.0);
                }
                v
            });
            out[i] += v - m0;
        }
    }
    (out, packs)
}

const GL: [f64; 3] = [f64::INFINITY, 2e5, 5e4];

// rows: account, pair, G, order, first start, second start, joint, myopic, subst, pair
pub fn run(args: &[String]) {
    let seeds: u64 = args.first().map(|s| s.parse().unwrap()).unwrap_or(2);
    let mut f = std::fs::File::create("results/look.csv").unwrap();
    writeln!(
        f,
        "account,pair,G,order,i,j,joint,myopic,subst,pair,pairpos"
    )
    .unwrap();
    for hist in [40usize, 200] {
        for (name, cores) in configs() {
            for seed in 0..seeds {
                let eq = account(&cores, hist, seed);
                let acc = format!("{name} {hist} {seed}");
                for (pn, a, b) in pairs(seed).into_iter().take(2) {
                    for (o, (x, y)) in [(a, b), (b, a)].into_iter().enumerate() {
                        let t0 = Instant::now();
                        let (idx, tabs) = b_tables(&cores, &eq, x, y);
                        let term_a = terms(&cores, &eq, x.base, x.side);
                        let mut pp = vec![];
                        for &g in &GL {
                            let price = 1.0 / g;
                            let vb = b_values(y, &tabs, price);
                            let smp = b_samples(&tabs[0], y, price, 20000, seed * 13 + o as u64);
                            let t1 = Instant::now();
                            let (ppt, packs) = pairpos(&cores, &eq, x, y, &term_a, &tabs[0], &smp);
                            pp.push(format!("{:.2}s/{packs}", t1.elapsed().as_secs_f64()));
                            let cs = [
                                subst(&term_a, &tabs[0], &smp, x.side == y.side),
                                pair(&term_a, &idx, &tabs, &smp),
                                ppt,
                            ];
                            let cells: Vec<String> = (0..16)
                                .into_par_iter()
                                .map(|c| {
                                    let (i, j) = (c / 4, c % 4);
                                    let sl = STARTS[i].0;
                                    let tj = shifted(&term_a, &idx, &vb, Some(j));
                                    let base = vb[0][j];
                                    let v = |pol: &[f64], ev| solve(x, sl, pol, ev, price) + base;
                                    format!(
                                        "{acc},{pn},{g},{o},{i},{j},{},{},{},{},{}",
                                        v(&tj, None),
                                        v(&term_a, Some(&tj)),
                                        v(&cs[0], Some(&tj)),
                                        v(&cs[1], Some(&tj)),
                                        v(&cs[2], Some(&tj))
                                    )
                                })
                                .collect();
                            for c in cells {
                                writeln!(f, "{c}").unwrap();
                            }
                        }
                        f.flush().unwrap();
                        println!(
                            "{acc} | {pn} | order {o} | {} B tables | pairpos {} | {:.1}s",
                            tabs.len(),
                            pp.join(" "),
                            t0.elapsed().as_secs_f64()
                        );
                    }
                }
            }
        }
    }
}

// ---------- paired simulator ----------

#[derive(Clone, Copy)]
struct Raw {
    kind: Kind,
    sl: [usize; 2],
}

fn mix(a: u64, b: u64) -> u64 {
    let mut x = a ^ b.wrapping_mul(0x9E3779B97F4A7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58476D1CE4E5B9);
    x ^ (x >> 29)
}

// one gem played with the advice; each draw's randomness keyed by (seed, turn, draw at that turn)
fn play_crn(e: &mut Exact, sl: [usize; 2], r0: usize, seed: u64) -> (Option<usize>, f64) {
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
            return (
                if t == e.turns {
                    None
                } else {
                    Some(ti(s.0, s.1))
                },
                spent,
            );
        }
        k += 1;
        if best == 1 {
            s.3 -= 1;
            continue;
        }
        spent += gold(s.2);
        let (ks, m) = kids(sb.ops[drawn[rng.gen_range(0..4)]], s);
        s = ks[rng.gen_range(0..m)];
        t -= 1;
        k = 0;
    }
}

type Policy<'a> = dyn Fn(&[Vec<Gem>; 2], usize) -> Option<Vec<f64>> + Sync + 'a; // None: myopic

// Per play: the realized score (CP gain of the final grid - gold / G), and the same with each
// gem's luck replaced by its expectation: the sum over gems of the gem's expected gain against
// the grid it starts from, minus its expected gold (exact, by eval mode). Each replaced term has
// mean zero given that grid, so both are unbiased; the second only carries luck through the grid.
// Gems are cut in order, the policy giving gem k's end table; plays at one grid share one solve.
fn simulate(
    cores: &[Core; 6],
    eq: &[Vec<Gem>; 2],
    gems: &[Raw],
    price: f64,
    plays: usize,
    seed: u64,
    policy: &Policy,
) -> (Vec<(f64, f64)>, f64) {
    let g0 = airplaner(cores, eq, false, true).score;
    let cpu = AtomicU64::new(0);
    let mut st: Vec<([Vec<Gem>; 2], f64, f64)> =
        (0..plays).map(|_| (eq.clone(), 0.0, 0.0)).collect();
    for (k, gm) in gems.iter().enumerate() {
        let mut groups: HashMap<Vec<(usize, Key)>, Vec<usize>> = HashMap::new();
        for (p, s) in st.iter().enumerate() {
            let mut gk: Vec<(usize, Key)> = (0..2)
                .flat_map(|h| s.0[h][eq[h].len()..].iter().map(move |g| (h, key(g))))
                .collect();
            gk.sort();
            groups.entry(gk).or_default().push(p);
        }
        let groups: Vec<Vec<usize>> = groups.into_values().collect();
        let (turns, r0, _) = RARITIES[gm.kind.rar];
        let res: Vec<(usize, Option<usize>, f64, f64)> = groups
            .par_iter()
            .flat_map_iter(|ps| {
                let t0 = Instant::now();
                // the 12-dominator prune is exact, and keeps repacking cheap as the bench grows
                let grid = &[prune(&st[ps[0]].0[0]), prune(&st[ps[0]].0[1])];
                let m = terms(cores, grid, gm.kind.base, gm.kind.side);
                let t = policy(grid, k).unwrap_or_else(|| m.clone());
                let ub = upper(&t, turns);
                let mut e = Exact::new(turns, &t, &ub, price);
                e.eval = Some(&m);
                let ev = e.root(gm.sl, r0).1;
                let out: Vec<_> = ps
                    .iter()
                    .map(|&p| {
                        let (fin, spent) =
                            play_crn(&mut e, gm.sl, r0, mix(seed, (p as u64) << 8 | k as u64));
                        (p, fin, spent, ev)
                    })
                    .collect();
                cpu.fetch_add(t0.elapsed().as_nanos() as u64, Ordering::Relaxed);
                out
            })
            .collect();
        for (p, fin, spent, ev) in res {
            st[p].2 += ev;
            if let Some(i) = fin {
                let g = gem_of(gm.kind.base, lv_of(i / 16), [i / 4 % 4, i % 4]);
                st[p].0[gm.kind.side].push(g);
            }
            st[p].1 += spent;
        }
    }
    let r = st
        .par_iter()
        .map(|(grid, gold, ev)| {
            (
                100.0
                    * (airplaner(cores, &[prune(&grid[0]), prune(&grid[1])], false, true).score
                        / g0)
                        .ln()
                    - gold * price,
                *ev,
            )
        })
        .collect();
    (r, cpu.into_inner() as f64 * 1e-9)
}

// the simulator against the exact values on a few 2-gem cases, and the noise of paired differences
pub fn sim(args: &[String]) {
    let plays: usize = args.first().map(|s| s.parse().unwrap()).unwrap_or(4000);
    let (i, j) = (1, 2);
    for (hist, pi) in [(40usize, 0usize), (40, 1), (200, 0)]
        .into_iter()
        .take(args.get(1).map_or(3, |s| s.parse().unwrap()))
    {
        let (_, cores) = configs().remove(0);
        let eq = account(&cores, hist, 0);
        let (pn, a, b) = pairs(0)[pi];
        let g = 2e5;
        let price = 1.0 / g;
        let (idx, tabs) = b_tables(&cores, &eq, a, b);
        let term_a = terms(&cores, &eq, a.base, a.side);
        let vb = b_values(b, &tabs, price);
        let smp = b_samples(&tabs[0], b, price, 20000, 1);
        let tj = shifted(&term_a, &idx, &vb, Some(j));
        let pols: [(&str, Vec<f64>); 5] = [
            ("myopic", term_a.clone()),
            ("subst", subst(&term_a, &tabs[0], &smp, a.side == b.side)),
            ("pair", pair(&term_a, &idx, &tabs, &smp)),
            (
                "pairpos",
                pairpos(&cores, &eq, a, b, &term_a, &tabs[0], &smp).0,
            ),
            ("joint", tj.clone()),
        ];
        let gems = [
            Raw {
                kind: a,
                sl: STARTS[i].0,
            },
            Raw {
                kind: b,
                sl: STARTS[j].0,
            },
        ];
        println!("\nall ancient, best 24 of {hist}, {pn}, G 200k, {plays} paired plays");
        let mut base: Vec<f64> = vec![];
        let mut cbase: Vec<f64> = vec![];
        for (name, w) in &pols {
            let exact = solve(a, STARTS[i].0, w, Some(&tj), price) + vb[0][j];
            let t0 = Instant::now();
            let pol = |grid: &[Vec<Gem>; 2], k: usize| {
                let _ = grid;
                if k == 0 { Some(w.clone()) } else { None }
            };
            let rr = simulate(&cores, &eq, &gems, price, plays, 7, &pol).0;
            let r: Vec<f64> = rr.iter().map(|x| x.0).collect();
            let n = r.len() as f64;
            let cm = rr.iter().map(|x| x.1).sum::<f64>() / n;
            let cse = (rr.iter().map(|x| (x.1 - cm).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
            if cbase.is_empty() {
                cbase = rr.iter().map(|x| x.1).collect();
            }
            let cd: Vec<f64> = rr.iter().zip(&cbase).map(|(x, y)| x.1 - y).collect();
            let cdm = cd.iter().sum::<f64>() / n;
            let cdse = (cd.iter().map(|x| (x - cdm).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
            let n = r.len() as f64;
            let mean = r.iter().sum::<f64>() / n;
            let se = (r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
            if base.is_empty() {
                base = r.clone();
            }
            let d: Vec<f64> = r.iter().zip(&base).map(|(x, y)| x - y).collect();
            let dm = d.iter().sum::<f64>() / n;
            let dse = (d.iter().map(|x| (x - dm).powi(2)).sum::<f64>() / (n - 1.0) / n).sqrt();
            println!(
                "- {name}: exact {exact:.5}, simulated {mean:.5} ± {se:.5}, expectation-replaced {cm:.5} ± {cse:.5}; vs myopic {dm:+.5} ± {dse:.5}, replaced {cdm:+.5} ± {cdse:.5} ({:.0}s)",
                t0.elapsed().as_secs_f64()
            );
        }
    }
}

// noise and cost of simulating N random raw gems under the myopic policy (one solve per gem)
pub fn noise(args: &[String]) {
    let plays: usize = args.first().map(|s| s.parse().unwrap()).unwrap_or(200);
    let price = 1.0 / 2e5;
    let (_, cores) = configs().remove(0);
    for hist in [40usize, 200] {
        let eq = account(&cores, hist, 0);
        for n in [2usize, 5, 10, 30]
            .into_iter()
            .filter(|&n| n <= args.get(1).map_or(30, |s| s.parse().unwrap()))
        {
            let gems = raw_gems(n, n as u64);
            let solves = std::sync::atomic::AtomicUsize::new(0);
            let pol = |grid: &[Vec<Gem>; 2], k: usize| {
                solves.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let _ = (grid, k);
                None
            };
            let t0 = Instant::now();
            let (rr, cpu) = simulate(&cores, &eq, &gems, price, plays, 3, &pol);
            let wall = t0.elapsed().as_secs_f64();
            let r: Vec<f64> = rr.iter().map(|x| x.0).collect();
            let cv: Vec<f64> = rr.iter().map(|x| x.1).collect();
            let cm = cv.iter().sum::<f64>() / plays as f64;
            let csd =
                (cv.iter().map(|x| (x - cm).powi(2)).sum::<f64>() / (plays - 1) as f64).sqrt();
            let m = r.iter().sum::<f64>() / plays as f64;
            let sd = (r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (plays - 1) as f64).sqrt();
            let s = solves.into_inner();
            println!(
                "best 24 of {hist}, {n:2} gems: mean {m:.3} %CP, sd {sd:.3}, sd/mean {:.2}; expectation-replaced mean {cm:.3}, sd {csd:.3}, sd/mean {:.2}; {s} solves for {plays} plays, {:.2} s wall on 16 threads ({:.2} s per solve, threads busy)",
                sd / m,
                csd / cm,
                wall,
                cpu / s as f64
            );
        }
    }
}

// n raw gems: rarity by drop chance (epic 50%, rare 35%, uncommon 15%), type and start uniform
fn raw_gems(n: usize, seed: u64) -> Vec<Raw> {
    let mut rng = StdRng::seed_from_u64(seed);
    (0..n)
        .map(|_| {
            let x: f64 = rng.r#gen();
            let rar = if x < 0.5 {
                0
            } else if x < 0.85 {
                1
            } else {
                2
            };
            let kind = Kind {
                base: rng.gen_range(0..3),
                side: rng.gen_range(0..2),
                rar,
            };
            Raw {
                kind,
                sl: slot_pairs()[rng.gen_range(0..12)],
            }
        })
        .collect()
}

const BASE_SEED: u64 = 11;

// (label, best 24 of hist, config index, account seed)
const SCENARIOS: [(&str, usize, usize, u64); 3] = [
    ("mid", 40, 0, 0),
    ("mid mixed", 40, 2, 1),
    ("strong", 200, 0, 0),
];

// Reference N-gem runs for scoring later policies: myopic, realized and expectation-replaced
// score per play (results/baseline/n<N>_<G>.csv). A later policy run with the same raw gems
// (scenarios.csv) and simulator seed shares the luck play by play.
pub fn baseline(args: &[String]) {
    let n: usize = args[0].parse().unwrap();
    let plays: usize = args[1].parse().unwrap();
    let g: f64 = args[2].parse().unwrap();
    let only: Option<usize> = args.get(3).map(|s| s.parse().unwrap());
    std::fs::create_dir_all("results/baseline").unwrap();
    let mut f = std::fs::File::create(format!("results/baseline/n{n}_{g}.csv")).unwrap();
    writeln!(f, "scenario,play,realized,replaced").unwrap();
    let mut sf = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("results/baseline/scenarios.csv")
        .unwrap();
    for (si, &(label, hist, ci, seed)) in SCENARIOS.iter().enumerate() {
        if only.is_some_and(|o| o != si) {
            continue;
        }
        let cores = configs()[ci].1;
        let eq = account(&cores, hist, seed);
        let gems = raw_gems(n, 1000 + si as u64);
        for (k, r) in gems.iter().enumerate() {
            writeln!(
                sf,
                "{label},{n},{k},{},{},{},{},{}",
                r.kind.base, r.kind.side, r.kind.rar, r.sl[0], r.sl[1]
            )
            .unwrap();
        }
        let t0 = Instant::now();
        let pol = |_: &[Vec<Gem>; 2], _: usize| None;
        let (rr, _) = simulate(&cores, &eq, &gems, 1.0 / g, plays, BASE_SEED, &pol);
        for (p, x) in rr.iter().enumerate() {
            writeln!(f, "{label},{p},{},{}", x.0, x.1).unwrap();
        }
        f.flush().unwrap();
        let m = |v: &dyn Fn(&(f64, f64)) -> f64| rr.iter().map(v).sum::<f64>() / plays as f64;
        println!(
            "{label}, {n} gems, G {g}: realized {:.4}, replaced {:.4} ({plays} plays, {:.0}s)",
            m(&|x| x.0),
            m(&|x| x.1),
            t0.elapsed().as_secs_f64()
        );
    }
}

// Exact 2-gem references for scoring lookahead later. Per case and G: A's grid table and its joint
// end table for each B start class (anchors/<file>.bin: 5 x 10000 f64 little-endian, term_a then
// j = 0..3), indexed in anchors/index.csv with each start pair's exact joint, myopic and
// averaged-B value. A candidate end table W is scored by solve(a, start i, W, eval = table j) + vb0.
pub fn anchors(args: &[String]) {
    let seeds: u64 = args.first().map(|s| s.parse().unwrap()).unwrap_or(2);
    let gs = [f64::INFINITY, 1e6, 2e5, 5e4];
    std::fs::create_dir_all("results/anchors").unwrap();
    let mut f = std::fs::File::create("results/anchors/index.csv").unwrap();
    writeln!(
        f,
        "file,account,hist,config,seed,pair,order,a_base,a_side,a_rar,b_base,b_side,b_rar,G,i,j,vb0,joint,myopic,averaged"
    )
    .unwrap();
    let mut file_n = 0;
    for hist in [40usize, 200] {
        for (ci, (name, cores)) in configs().into_iter().enumerate() {
            for seed in 0..seeds {
                let eq = account(&cores, hist, seed);
                let mut ps = pairs(seed);
                ps.remove(2); // other side: lookahead is worth nothing
                let (_, a, _) = ps[0];
                ps.push((
                    "same type rare + rare",
                    Kind { rar: 1, ..a },
                    Kind { rar: 1, ..a },
                ));
                for (pn, a, b) in ps {
                    let same = (a.base, a.side, a.rar) == (b.base, b.side, b.rar);
                    for (o, (x, y)) in [(a, b), (b, a)].into_iter().enumerate() {
                        if same && o == 1 {
                            continue;
                        }
                        let t0 = Instant::now();
                        let (idx, tabs) = b_tables(&cores, &eq, x, y);
                        let term_a = terms(&cores, &eq, x.base, x.side);
                        for &g in &gs {
                            let price = 1.0 / g;
                            let vb = b_values(y, &tabs, price);
                            let tj: Vec<Vec<f64>> = (0..4)
                                .map(|j| shifted(&term_a, &idx, &vb, Some(j)))
                                .collect();
                            let tu = shifted(&term_a, &idx, &vb, None);
                            let mut bytes = vec![];
                            for t in std::iter::once(&term_a).chain(&tj) {
                                for v in t {
                                    bytes.extend(v.to_le_bytes());
                                }
                            }
                            std::fs::write(format!("results/anchors/{file_n}.bin"), bytes).unwrap();
                            let rows: Vec<String> = (0..16)
                                .into_par_iter()
                                .map(|c| {
                                    let (i, j) = (c / 4, c % 4);
                                    let sl = STARTS[i].0;
                                    let v = |pol: &[f64], ev| solve(x, sl, pol, ev, price) + vb[0][j];
                                    format!(
                                        "{file_n},{name},{hist},{ci},{seed},{pn},{o},{},{},{},{},{},{},{g},{i},{j},{},{},{},{}",
                                        x.base, x.side, x.rar, y.base, y.side, y.rar,
                                        vb[0][j],
                                        v(&tj[j], None),
                                        v(&term_a, Some(&tj[j])),
                                        v(&tu, Some(&tj[j]))
                                    )
                                })
                                .collect();
                            for r in rows {
                                writeln!(f, "{r}").unwrap();
                            }
                            file_n += 1;
                        }
                        f.flush().unwrap();
                        println!(
                            "{name} {hist} {seed} | {pn} | order {o} | {} B tables | {:.1}s",
                            tabs.len(),
                            t0.elapsed().as_secs_f64()
                        );
                    }
                }
            }
        }
    }
}
