// Making `pair` cheap: per anchor case, the full matrix of B's gain against eq + A (A key x sampled
// B key) is packed once; `pair` and cheaper variants (fewer As, fewer Bs, fewer samples) are read
// off it and scored exactly against the stored joint, with the packs each variant needs.
use super::*;

struct Anchor {
    file: usize,
    g: f64,
    cells: [[(f64, f64, f64); 4]; 4], // vb0, joint, myopic
}

struct Case {
    hist: usize,
    ci: usize,
    seed: u64,
    pair: String,
    order: usize,
    a: Kind,
    b: Kind,
    gs: Vec<Anchor>,
}

fn load() -> Vec<Case> {
    let txt = std::fs::read_to_string("results/anchors/index.csv").unwrap();
    let mut cases: Vec<Case> = vec![];
    for l in txt.lines().skip(1) {
        let f: Vec<&str> = l.split(',').collect();
        let n = f.len();
        let pair = f[5..n - 14].join(",");
        let t = &f[n - 14..];
        let p = |s: &str| s.parse::<f64>().unwrap();
        let u = |s: &str| s.parse::<usize>().unwrap();
        let file = u(f[0]);
        let (hist, ci, seed) = (u(f[2]), u(f[3]), u(f[4]) as u64);
        let order = u(t[0]);
        let k = |o: usize| Kind {
            base: u(t[o]),
            side: u(t[o + 1]),
            rar: u(t[o + 2]),
        };
        let same = cases.last().is_some_and(|c| {
            (c.hist, c.ci, c.seed, c.order) == (hist, ci, seed, order) && c.pair == pair
        });
        if !same {
            cases.push(Case {
                hist,
                ci,
                seed,
                pair,
                order,
                a: k(1),
                b: k(4),
                gs: vec![],
            });
        }
        let c = cases.last_mut().unwrap();
        if c.gs.last().is_none_or(|x| x.file != file) {
            c.gs.push(Anchor {
                file,
                g: p(t[7]),
                cells: [[(0.0, 0.0, 0.0); 4]; 4],
            });
        }
        c.gs.last_mut().unwrap().cells[u(t[8])][u(t[9])] = (p(t[10]), p(t[11]), p(t[12]));
    }
    cases
}

// term_a, then the joint end table per B start class
fn read_bin(file: usize) -> Vec<Vec<f64>> {
    let b = std::fs::read(format!("results/anchors/{file}.bin")).unwrap();
    let v: Vec<f64> = b
        .chunks(8)
        .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
        .collect();
    v.chunks(10000).map(|c| c.to_vec()).collect()
}

fn gem_ti(base: usize, i: usize) -> Gem {
    gem_of(base, lv_of(i / 16), [i / 4 % 4, i % 4])
}

fn key_list(base: usize) -> Vec<Key> {
    let mut keys: Vec<Key> = vec![];
    for i in 0..625 {
        for sl in slot_pairs() {
            let k = key(&gem_of(base, lv_of(i), sl));
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    keys
}

fn gem_k(k: Key) -> Gem {
    Gem {
        req: k.0,
        pt: k.1,
        st: k.2,
    }
}

// Packer tolerance for pair (ln units): moves mean B gains by under 0.001 %CP.
pub const TOL: f64 = 1e-4;

// B's gain against eq + A per (A key, B key); None for an A that can't enter (B's gain alone)
fn matrix(
    cores: &[Core; 6],
    eq: &[Vec<Gem>; 2],
    a: Kind,
    b: Kind,
    akeys: &[Key],
    bkeys: &[Key],
) -> Vec<Option<Vec<f64>>> {
    let p = crate::pack::Pack::new(cores, eq, TOL);
    let bg: Vec<Gem> = bkeys.iter().map(|&k| gem_k(k)).collect();
    akeys
        .par_iter()
        .map(|&ka| {
            let ga = gem_k(ka);
            if eq[a.side]
                .iter()
                .filter(|e| dominates(e, &ga, 0, 1))
                .count()
                >= 12
            {
                return None;
            }
            Some(crate::pack::gains(&p.with(ga, a.side), &bg, b.side))
        })
        .collect()
}

// value of the policy best for w, start classes weighted
fn score(a: Kind, w: &[f64], tabs: &[Vec<f64>], an: &Anchor, price: f64) -> f64 {
    (0..16)
        .into_par_iter()
        .map(|c| {
            let (i, j) = (c / 4, c % 4);
            STARTS[i].1
                * STARTS[j].1
                * (solve(a, STARTS[i].0, w, Some(&tabs[1 + j]), price) + an.cells[i][j].0)
        })
        .sum()
}

pub fn prof(args: &[String]) {
    let all = args.first().is_some_and(|s| s == "all");
    let cases = load();
    let mut f = std::fs::File::create("results/fast.csv").unwrap();
    writeln!(
        f,
        "case,account,pair,order,G,variant,value,joint,myopic,packs"
    )
    .unwrap();
    for (cn, c) in cases.iter().enumerate() {
        if !all && c.hist != 40 {
            continue;
        }
        let t0 = Instant::now();
        let (name, cores) = configs()[c.ci];
        let eq = account(&cores, c.hist, c.seed);
        let (a, b) = (c.a, c.b);
        let term_b = terms(&cores, &eq, b.base, b.side);
        let akeys = key_list(a.base);
        // B samples per G, as `look` drew them
        let smps: Vec<Vec<Option<usize>>> =
            c.gs.iter()
                .map(|an| b_samples(&term_b, b, 1.0 / an.g, 20000, c.seed * 13 + c.order as u64))
                .collect();
        let mut bkeys: Vec<Key> = vec![];
        let mut bt0: Vec<f64> = vec![];
        let mut bof: HashMap<Key, usize> = HashMap::new();
        for &i in smps.iter().flatten().flatten() {
            let k = key(&gem_ti(b.base, i));
            bof.entry(k).or_insert_with(|| {
                bkeys.push(k);
                bt0.push(term_b[i]);
                bkeys.len() - 1
            });
        }
        let t1 = Instant::now();
        let mx = matrix(&cores, &eq, a, b, &akeys, &bkeys);
        let mt = t1.elapsed().as_secs_f64();
        let aof: HashMap<Key, usize> = akeys.iter().enumerate().map(|(i, &k)| (k, i)).collect();
        // A key per ti (usize::MAX off the valid slot pairs)
        let mut ti_key = vec![usize::MAX; 10000];
        for l in 0..625 {
            for sl in slot_pairs() {
                ti_key[ti(lv_of(l), sl)] = aof[&key(&gem_of(a.base, lv_of(l), sl))];
            }
        }
        let packable: Vec<bool> = mx.iter().map(|r| r.is_some()).collect();
        let acc = format!("{name} {} {}", c.hist, c.seed);
        for (gi, an) in c.gs.iter().enumerate() {
            let price = 1.0 / an.g;
            let tabs = read_bin(an.file);
            let term_a = &tabs[0];
            let mut ta_key = vec![0.0; akeys.len()];
            for i in (0..10000).filter(|&i| ti_key[i] != usize::MAX) {
                ta_key[ti_key[i]] = term_a[i];
            }
            let n = smps[gi].len() as f64;
            let mut w = vec![0.0; bkeys.len()];
            for &i in smps[gi].iter().flatten() {
                w[bof[&key(&gem_ti(b.base, i))]] += 1.0 / n;
            }
            let mut byw: Vec<usize> = (0..bkeys.len()).filter(|&k| w[k] > 0.0).collect();
            byw.sort_by(|x, y| w[*y].partial_cmp(&w[*x]).unwrap());
            // B's gain against eq + A, for an A key and B key: from the matrix, or alone
            let gb = |ka: usize, kb: usize| mx[ka].as_ref().map_or(bt0[kb], |r| r[kb]);
            // per variant: m(A) - m0 per A key, and packs used
            let mut vars: Vec<(String, Vec<f64>, usize)> = vec![];
            let packs = |ause: &dyn Fn(usize) -> bool, buse: &dyn Fn(usize) -> bool| {
                (0..akeys.len())
                    .filter(|&ka| packable[ka] && ause(ka))
                    .count()
                    * (0..bkeys.len())
                        .filter(|&kb| w[kb] > 0.0 && buse(kb))
                        .count()
            };
            let delta = |ause: &dyn Fn(usize) -> bool, ks: &[usize], ws: &dyn Fn(usize) -> f64| {
                (0..akeys.len())
                    .map(|ka| {
                        if !ause(ka) {
                            return 0.0;
                        }
                        ks.iter().map(|&kb| ws(kb) * (gb(ka, kb) - bt0[kb])).sum()
                    })
                    .collect::<Vec<f64>>()
            };
            let yes = |_: usize| true;
            let apos = |ka: usize| ta_key[ka] > 0.0;
            let bpos: Vec<usize> = byw.iter().copied().filter(|&k| bt0[k] > 0.0).collect();
            vars.push((
                "pair".into(),
                delta(&yes, &byw, &|k| w[k]),
                packs(&yes, &yes),
            ));
            vars.push((
                "skip A gaining 0".into(),
                delta(&apos, &byw, &|k| w[k]),
                packs(&apos, &yes),
            ));
            vars.push((
                "skip B gaining 0".into(),
                delta(&yes, &bpos, &|k| w[k]),
                packs(&yes, &|k| bt0[k] > 0.0),
            ));
            vars.push((
                "skip both".into(),
                delta(&apos, &bpos, &|k| w[k]),
                packs(&apos, &|k| bt0[k] > 0.0),
            ));
            for kk in [5usize, 10, 20, 40] {
                let top: Vec<usize> = byw.iter().copied().take(kk).collect();
                let wt: f64 = top.iter().map(|&k| w[k]).sum();
                let wall: f64 = byw.iter().map(|&k| w[k]).sum();
                let inn = |k: usize| top.contains(&k);
                vars.push((
                    format!("top {kk} B"),
                    delta(&yes, &top, &|k| w[k]),
                    packs(&yes, &inn),
                ));
                vars.push((
                    format!("top {kk} B rescaled"),
                    delta(&yes, &top, &|k| w[k] * wall / wt),
                    packs(&yes, &inn),
                ));
            }
            for kk in [20usize, 50, 200] {
                let mut cnt = vec![0.0; bkeys.len()];
                let mut m = 0.0;
                for &s in smps[gi].iter().take(kk) {
                    m += 1.0;
                    if let Some(i) = s {
                        cnt[bof[&key(&gem_ti(b.base, i))]] += 1.0;
                    }
                }
                let ks: Vec<usize> = (0..bkeys.len()).filter(|&k| cnt[k] > 0.0).collect();
                let used = ks.len();
                vars.push((
                    format!("{kk} B samples"),
                    delta(&yes, &ks, &|k| cnt[k] / m),
                    (0..akeys.len()).filter(|&ka| packable[ka]).count() * used,
                ));
            }
            let (mut joint, mut myopic) = (0.0, 0.0);
            for i in 0..4 {
                for j in 0..4 {
                    let x = STARTS[i].1 * STARTS[j].1;
                    joint += x * an.cells[i][j].1;
                    myopic += x * an.cells[i][j].2;
                }
            }
            for (vn, d, pk) in &vars {
                let wv: Vec<f64> = (0..10000)
                    .map(|i| term_a[i] + d.get(ti_key[i]).unwrap_or(&0.0))
                    .collect();
                let v = score(a, &wv, &tabs, an, price);
                writeln!(
                    f,
                    "{cn},{acc},{},{},{},{vn},{v},{joint},{myopic},{pk}",
                    c.pair.replace(',', ""),
                    c.order,
                    an.g
                )
                .unwrap();
            }
        }
        f.flush().unwrap();
        let np: usize = mx.iter().filter(|r| r.is_some()).count();
        println!(
            "{acc} | {} | order {} | {} A keys ({np} packable) x {} B keys | matrix {mt:.1}s ({:.2} ms per pack, 16 threads) | {:.1}s",
            c.pair,
            c.order,
            akeys.len(),
            bkeys.len(),
            mt * 1000.0 * 16.0 / (np * bkeys.len()).max(1) as f64,
            t0.elapsed().as_secs_f64()
        );
    }
}

// the packer against terms() and the pair matrix: values and single-thread time
pub fn pack_use() {
    for hist in [40usize, 200] {
        for (name, cores) in configs() {
            let eq = account(&cores, hist, 0);
            // the packer for the supplied grid is built once, outside the timings
            let t0 = Instant::now();
            let p = crate::pack::Pack::new(&cores, &eq, 0.0);
            let t_build = t0.elapsed().as_secs_f64();
            let (mut t_old, mut t_new, mut err) = (0.0, 0.0, 0.0f64);
            for base in 0..3 {
                for side in 0..2 {
                    let t0 = Instant::now();
                    let a = terms_old(&cores, &eq, base, side);
                    t_old += t0.elapsed().as_secs_f64();
                    let t0 = Instant::now();
                    let b = terms_of(&p, base, side);
                    t_new += t0.elapsed().as_secs_f64();
                    err = err.max(
                        a.iter()
                            .zip(&b)
                            .map(|(x, y)| (x - y).abs())
                            .fold(0.0, f64::max),
                    );
                }
            }
            // pair: every A key, then 50 sampled B keys against eq + A (same type, myopic B at 200k)
            let (_, a, b) = super::super::pairs(0)[0];
            let term_b = terms(&cores, &eq, b.base, b.side);
            let smp = b_samples(&term_b, b, 1.0 / 2e5, 50, 1);
            // distinct B finishes with their counts
            let mut bw: Vec<(Gem, f64)> = vec![];
            for &i in smp.iter().flatten() {
                let g = gem_ti(b.base, i);
                match bw.iter_mut().find(|x| key(&x.0) == key(&g)) {
                    Some(x) => x.1 += 1.0,
                    None => bw.push((g, 1.0)),
                }
            }
            let bk: Vec<Gem> = smp.iter().flatten().map(|&i| gem_ti(b.base, i)).collect();
            let ak: Vec<Gem> = key_list(a.base).into_iter().map(gem_k).collect();
            let t0 = Instant::now();
            let mut sum = 0.0;
            for ga in &ak {
                let pa = p.with(*ga, a.side);
                for (gb, w) in &bw {
                    sum += w * pa.gain(gb, b.side);
                }
            }
            let t_pair = t0.elapsed().as_secs_f64();
            // the same with Airplaner on a slice of A keys, for the value check and the time
            let t0 = Instant::now();
            let mut sum_old = 0.0;
            let mut sum_new = 0.0;
            for ga in ak.iter().step_by(30) {
                let mut e1 = eq.clone();
                e1[a.side].push(*ga);
                let c1 = airplaner(&cores, &e1, false, true).score;
                let pa = p.with(*ga, a.side);
                for gb in &bk {
                    let mut e2 = e1.clone();
                    e2[b.side].push(*gb);
                    sum_old += 100.0 * (airplaner(&cores, &e2, false, true).score / c1).ln();
                    sum_new += pa.gain(gb, b.side);
                }
            }
            let t_air = t0.elapsed().as_secs_f64() * 30.0;
            println!(
                "{name} {hist}: first build {:.2} ms; terms {:.0} ms -> {:.1} ms per table (max diff {err:.1e}); pair {} A x {} B ({} distinct): {:.2} s (Airplaner ~{:.1} s; slice sums {sum_old:.6} vs {sum_new:.6}; total {sum:.3})",
                t_build * 1e3,
                t_old / 6.0 * 1e3,
                t_new / 6.0 * 1e3,
                ak.len(),
                bk.len(),
                bw.len(),
                t_pair,
                t_air
            );
        }
    }
}

// pair (900 A keys x 50 B samples) time and error by packer tolerance
pub fn pair_time() {
    for hist in [40usize, 200] {
        for (name, cores) in configs() {
            let eq = account(&cores, hist, 0);
            let (_, a, b) = super::super::pairs(0)[0];
            let term_b = terms(&cores, &eq, b.base, b.side);
            let smp = b_samples(&term_b, b, 1.0 / 2e5, 50, 1);
            let bk: Vec<Gem> = smp.iter().flatten().map(|&i| gem_ti(b.base, i)).collect();
            let ak: Vec<Gem> = key_list(a.base).into_iter().map(gem_k).collect();
            let mut exact: Vec<f64> = vec![];
            for tol in [0.0, 1e-5, 3e-5, 1e-4] {
                let p = crate::pack::Pack::new(&cores, &eq, tol);
                let t0 = Instant::now();
                let mut v: Vec<f64> = vec![];
                for ga in &ak {
                    let pa = p.with(*ga, a.side);
                    v.push(bk.iter().map(|gb| pa.gain(gb, b.side)).sum::<f64>() / bk.len() as f64);
                }
                let t = t0.elapsed().as_secs_f64();
                if exact.is_empty() {
                    exact = v.clone();
                }
                let err = v
                    .iter()
                    .zip(&exact)
                    .map(|(x, y)| (x - y).abs())
                    .fold(0.0, f64::max);
                println!(
                    "{name} {hist}, tol {tol:.0e}: pair {:.2} s, max error of a mean B gain {:.1e} %CP",
                    t, err
                );
            }
        }
    }
}
