// Two gems at one gold price: A is cut to the end (or left raw), then B. A's joint policy scores a
// finished A by its own gain plus B's exact value against the grid holding it, so B is solved
// once per distinct grid table that some finished A gives it. Compared with myopic A (then exact
// B), with both orders, and with A planning against B's start effects averaged (rarity known).
use super::*;
use std::io::Write;

pub mod look;

type Key = (u32, u32, [u32; 3]);

fn key(g: &Gem) -> Key {
    (g.req, g.pt, g.st)
}

// start effects up to symmetry (both levels are 1): representative slots and chance
const STARTS: [([usize; 2], f64); 4] = [
    ([0, 1], 2.0 / 12.0),
    ([0, 2], 4.0 / 12.0),
    ([1, 2], 4.0 / 12.0),
    ([2, 3], 2.0 / 12.0),
];

#[derive(Clone, Copy)]
struct Kind {
    base: usize,
    side: usize,
    rar: usize,
}

// B's grid table for each finished A: idx[ti of A] into tabs, tabs[0] being the grid without A.
// An A with 12 equipped dominators never enters a packing, so leaves B's table as is.
fn b_tables(
    cores: &[Core; 6],
    eq: &[Vec<Gem>; 2],
    a: Kind,
    b: Kind,
) -> (Vec<usize>, Vec<Vec<f64>>) {
    let t0 = terms(cores, eq, b.base, b.side);
    let mut keys: Vec<Key> = vec![];
    for i in 0..625 {
        for sl in slot_pairs() {
            let k = key(&gem_of(a.base, lv_of(i), sl));
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    let tabs: Vec<Option<Vec<f64>>> = keys
        .par_iter()
        .map(|&(req, pt, st)| {
            let g = Gem { req, pt, st };
            if eq[a.side].iter().filter(|e| dominates(e, &g, 0, 1)).count() >= 12 {
                return None;
            }
            let mut e2 = eq.clone();
            e2[a.side].push(g);
            let t = terms(cores, &e2, b.base, b.side);
            let same = t.iter().zip(&t0).all(|(x, y)| (x - y).abs() < 1e-9);
            if same { None } else { Some(t) }
        })
        .collect();
    let q = |t: &[f64]| {
        t.iter()
            .map(|x| (x * 1e9).round() as i64)
            .collect::<Vec<i64>>()
    };
    let mut ids: HashMap<Vec<i64>, usize> = HashMap::new();
    ids.insert(q(&t0), 0);
    let mut list = vec![t0];
    let mut of_key: HashMap<Key, usize> = HashMap::new();
    for (k, t) in keys.iter().zip(tabs) {
        let id = match t {
            None => 0,
            Some(t) => *ids.entry(q(&t)).or_insert_with(|| {
                list.push(t);
                list.len() - 1
            }),
        };
        of_key.insert(*k, id);
    }
    let mut idx = vec![0; 10000];
    for i in 0..625 {
        for sl in slot_pairs() {
            idx[ti(lv_of(i), sl)] = of_key[&key(&gem_of(a.base, lv_of(i), sl))];
        }
    }
    (idx, list)
}

// B's value from each start class, per table
fn b_values(b: Kind, tabs: &[Vec<f64>], price: f64) -> Vec<[f64; 4]> {
    let (turns, r0, _) = RARITIES[b.rar];
    tabs.par_iter()
        .map(|t| {
            let ub = upper(t, turns);
            let mut e = Exact::new(turns, t, &ub, price);
            STARTS.map(|(sl, _)| e.root(sl, r0).0)
        })
        .collect()
}

// A's table when B (start class j, or averaged with None) follows
fn shifted(term_a: &[f64], idx: &[usize], vb: &[[f64; 4]], j: Option<usize>) -> Vec<f64> {
    let f = |v: &[f64; 4]| match j {
        Some(j) => v[j],
        None => (0..4).map(|k| STARTS[k].1 * v[k]).sum(),
    };
    (0..10000)
        .map(|i| term_a[i] + f(&vb[idx[i]]) - f(&vb[0]))
        .collect()
}

// root value of the policy best for `pol`, scored by `ev` (None: by `pol` itself)
fn solve(a: Kind, sl: [usize; 2], pol: &[f64], ev: Option<&[f64]>, price: f64) -> f64 {
    let (turns, r0, _) = RARITIES[a.rar];
    let ub = upper(pol, turns);
    let mut e = Exact::new(turns, pol, &ub, price);
    e.eval = ev;
    let x = e.root(sl, r0);
    if ev.is_some() { x.1 } else { x.0 }
}

// [first start i][second start j] -> (joint, myopic first, first planning on averaged second)
fn order(
    cores: &[Core; 6],
    eq: &[Vec<Gem>; 2],
    a: Kind,
    b: Kind,
    gs: &[f64],
) -> (Vec<[[[f64; 3]; 4]; 4]>, usize) {
    let (idx, tabs) = b_tables(cores, eq, a, b);
    let term_a = terms(cores, eq, a.base, a.side);
    let out = gs
        .iter()
        .map(|&g| {
            let price = 1.0 / g;
            let vb = b_values(b, &tabs, price);
            let tu = shifted(&term_a, &idx, &vb, None);
            let cells: Vec<(usize, usize, [f64; 3])> = (0..16)
                .into_par_iter()
                .map(|c| {
                    let (i, j) = (c / 4, c % 4);
                    let sl = STARTS[i].0;
                    let tj = shifted(&term_a, &idx, &vb, Some(j));
                    let base = vb[0][j];
                    (
                        i,
                        j,
                        [
                            solve(a, sl, &tj, None, price) + base,
                            solve(a, sl, &term_a, Some(&tj), price) + base,
                            solve(a, sl, &tu, Some(&tj), price) + base,
                        ],
                    )
                })
                .collect();
            let mut m = [[[0.0; 3]; 4]; 4];
            for (i, j, x) in cells {
                m[i][j] = x;
            }
            m
        })
        .collect();
    (out, tabs.len())
}

const GS: [f64; 4] = [f64::INFINITY, 1e6, 2e5, 5e4];

fn pairs(seed: u64) -> Vec<(&'static str, Kind, Kind)> {
    let mut rng = StdRng::seed_from_u64(seed * 31 + 7);
    let s = rng.gen_range(0..2);
    let x = rng.gen_range(0..3);
    let y = (x + rng.gen_range(1..3)) % 3;
    let k = |base, side, rar| Kind { base, side, rar };
    vec![
        ("same type", k(x, s, 0), k(x, s, 0)),
        ("same side", k(x, s, 0), k(y, s, 0)),
        ("other side", k(x, s, 0), k(y, 1 - s, 0)),
        ("same type, rare + epic", k(x, s, 1), k(x, s, 0)),
    ]
}

// rows: account, pair, G, order, first start, second start, joint, myopic, averaged-second
pub fn run(args: &[String]) {
    let seeds: u64 = args.first().map(|s| s.parse().unwrap()).unwrap_or(2);
    let path = "results/two.csv";
    let mut f = std::fs::File::create(path).unwrap();
    writeln!(f, "account,pair,G,order,i,j,joint,myopic,averaged").unwrap();
    for hist in [40usize, 200] {
        for (name, cores) in configs() {
            for seed in 0..seeds {
                let eq = account(&cores, hist, seed);
                let acc = format!("{name} {hist} {seed}");
                for (pn, a, b) in pairs(seed) {
                    for (o, (x, y)) in [(a, b), (b, a)].into_iter().enumerate() {
                        let t0 = Instant::now();
                        let (res, ntab) = order(&cores, &eq, x, y, &GS);
                        for (gi, m) in res.iter().enumerate() {
                            for i in 0..4 {
                                for j in 0..4 {
                                    let v = m[i][j];
                                    writeln!(
                                        f,
                                        "{acc},{pn},{},{o},{i},{j},{},{},{}",
                                        GS[gi], v[0], v[1], v[2]
                                    )
                                    .unwrap();
                                }
                            }
                        }
                        f.flush().unwrap();
                        println!(
                            "{acc} | {pn} | order {o} | {ntab} B tables | {:.1}s",
                            t0.elapsed().as_secs_f64()
                        );
                    }
                }
            }
        }
    }
}

// the joint value and myopic policy value against playing both gems with the advice
pub fn check() {
    let (_, cores) = configs().remove(0);
    let eq = account(&cores, 40, 0);
    let (_, a, b) = pairs(0)[0];
    let g = 2e5;
    let price = 1.0 / g;
    let (idx, tabs) = b_tables(&cores, &eq, a, b);
    let term_a = terms(&cores, &eq, a.base, a.side);
    // eval mode scoring a policy by its own table gives back its value
    for (turns, r0, _) in RARITIES {
        let ub = upper(&term_a, turns);
        let mut e = Exact::new(turns, &term_a, &ub, price);
        let x = e.root([0, 2], r0).0;
        let mut e = Exact::new(turns, &term_a, &ub, price);
        e.eval = Some(&term_a);
        let y = e.root([0, 2], r0);
        assert!((x - y.0).abs() < 1e-12 && (x - y.1).abs() < 1e-12);
    }
    println!("eval mode matches the DP; {} B tables", tabs.len());
    let vb = b_values(b, &tabs, price);
    let (sa, j) = (STARTS[1].0, 2);
    let sb = STARTS[j].0;
    let tj = shifted(&term_a, &idx, &vb, Some(j));
    let (ta, ra, _) = RARITIES[a.rar];
    let (tb, rb, _) = RARITIES[b.rar];
    let joint = solve(a, sa, &tj, None, price) + vb[0][j];
    let myopic = solve(a, sa, &term_a, Some(&tj), price) + vb[0][j];
    let games = 40000;
    for (label, pol, dp) in [("joint", &tj, joint), ("myopic", &term_a, myopic)] {
        let mut rng = StdRng::seed_from_u64(9);
        let ub = upper(pol, ta);
        let mut e = Exact::new(ta, pol, &ub, price);
        e.root(sa, ra);
        // A games grouped by B's table, then B played per group
        let mut groups: HashMap<usize, usize> = HashMap::new();
        let mut sum = 0.0;
        for _ in 0..games {
            let (fin, spent) = play(&mut e, sa, ra, &mut rng);
            sum += fin.map_or(0.0, |i| term_a[i]) - spent * price;
            *groups.entry(fin.map_or(0, |i| idx[i])).or_default() += 1;
        }
        for (&k, &n) in &groups {
            let ub = upper(&tabs[k], tb);
            let mut e = Exact::new(tb, &tabs[k], &ub, price);
            e.root(sb, rb);
            for _ in 0..n {
                let (fin, spent) = play(&mut e, sb, rb, &mut rng);
                sum += fin.map_or(0.0, |i| tabs[k][i]) - spent * price;
            }
        }
        println!(
            "{label}: played {:.5}, DP {dp:.5} ({} B tables reached)",
            sum / games as f64,
            groups.len()
        );
    }
}
