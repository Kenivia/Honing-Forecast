//! Cutting gems towards a CP target at the least mean gold, every policy valued exactly
//! (research/experiments/combat_power_target/README.md, "Gem test"). Gems first, then the cheapest set of honing and
//! purchases for what is missing. args: scenarios JSON, threads, part, parts, "chain", "pair" or "stock"
//! (then the output of `target_sets curve`)
//! "chain": the 12 rarest gems, as if they didn't compete for the grid, for every target up to 4 %CP.
//! "stock": the 4 rarest the same way, with owned stock in the cost of what is missing.
//! "pair": the two rarest of one side, packed for real.
use hf_combat_power::astrogems::cut::{Cutter, REROLL, gem_at, myopic_table};
use hf_combat_power::astrogems::{Gem, cores};
use hf_combat_power::budget::gems::{PRICES, g};
use hf_combat_power::budget::steps::Good;
use hf_combat_power::cp::{CpModel, PIECES, levels};
use hf_combat_power::fixed::Fixed;
use hf_combat_power::{Uncut, World};
use hf_core::payload::Payload;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

#[derive(Deserialize)]
struct Scenario {
    name: String,
    #[serde(deserialize_with = "levels")]
    top: [usize; PIECES],
    model: CpModel,
    payload: Payload,
    cores: [(u32, usize); 6],
    grid: [Vec<Gem>; 2],
    uncut: Vec<Uncut>,
    #[serde(default)]
    goods: Vec<Good>,
}

/// %CP of a unit in "chain", and the largest target
const UNIT: f64 = 0.005;
const MOST: usize = 800;
const GEMS: usize = 12;
/// gold of 1 in an end table that is in gold
const GOLD: f64 = 1e5;

/// (gold, %CP), dearer only if better
fn pareto(mut p: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    p.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut top = -1.0;
    p.retain(|x| {
        x.1 > top + 1e-9 && {
            top = x.1;
            true
        }
    });
    p
}

/// every set of honing goals and purchases worth having
fn sets(s: &Scenario) -> Vec<(f64, f64)> {
    let w = World::budgeted(s.payload.clone(), s.model.clone(), vec![], 0.0);
    let f = Fixed::new(&w, s.top, false, &[]).with_g(1e6);
    let mut v = vec![];
    f.values(&f.begin(), &mut v);
    let hone = |i: usize| {
        let pct = s.model.pct(&f.levels(i));
        ((pct - v[i]) * 1e6, pct)
    };
    let mut out = pareto((0..f.size()).map(hone).collect());
    for root in (0..s.goods.len()).filter(|&i| s.goods[i].after.is_none()) {
        let (mut chain, mut next) = (vec![(0.0, 0.0)], Some(root));
        while let Some(i) = next {
            let last = chain[chain.len() - 1];
            chain.push((last.0 + s.goods[i].gold, last.1 + s.goods[i].pct));
            next = s.goods.iter().position(|x| x.after == Some(i));
        }
        let all = out
            .iter()
            .flat_map(|a| chain.iter().map(move |b| (a.0 + b.0, a.1 + b.1)));
        out = pareto(all.collect());
    }
    out
}

/// gold of the cheapest set that gives this much
fn rest(sets: &[(f64, f64)], pct: f64) -> f64 {
    sets[sets.partition_point(|x| x.1 < pct - 1e-9)].0
}

/// the price nearest to what the last %CP costs on average (the sets mixed freely)
fn slope(sets: &[(f64, f64)], pct: f64) -> usize {
    let (mut i, mut gold) = (0, g(0));
    while sets[i].1 < pct - 1e-9 {
        let rate = |j: usize| (sets[j].0 - sets[i].0) / (sets[j].1 - sets[i].1);
        let j = (i + 1..sets.len())
            .min_by(|&a, &b| rate(a).total_cmp(&rate(b)))
            .unwrap();
        (gold, i) = (rate(j), j);
    }
    let off = |k: usize| (g(k).ln() - gold.max(1.0).ln()).abs();
    (0..PRICES)
        .min_by(|&a, &b| off(a).total_cmp(&off(b)))
        .unwrap()
}

/// Mean gold with a gem to cut, by the policy best for `plan` (gold still to pay by finished gem, then raw),
/// when it is really `real`. The reroll and taps are paid on top.
fn cut(u: &Uncut, plan: (&[f64], f64), real: (&[f64], f64)) -> f64 {
    let term = |(x, raw): (&[f64], f64), least: f64| -> Vec<f64> {
        x.iter().map(|x| ((raw - x) / GOLD).max(least)).collect()
    };
    let t = term(plan, 0.0);
    if t.iter().all(|&x| x == 0.0) {
        return real.1;
    }
    let same = std::ptr::eq(plan.0, real.0);
    let worth = (!same).then(|| term(real, f64::NEG_INFINITY));
    real.1 - GOLD * Cutter::new(t, worth, u.base, u.rarity, u.sl, 1.0 / GOLD, REROLL).value
}

/// chance of every gain (in units) and mean gold of a gem cut at a price
fn spread(u: &Uncut, table: &[f64], units: &[usize], k: usize) -> (Vec<(usize, f64)>, f64) {
    let price = 1.0 / g(k);
    let solve = |w| Cutter::new(table.to_vec(), w, u.base, u.rarity, u.sl, price, REROLL);
    let own = solve(None);
    if own.value <= 0.0 {
        return (vec![(0, 1.0)], 0.0);
    }
    let gold = own.gold;
    drop(own);
    let mut all: Vec<usize> = units.iter().copied().filter(|&x| x > 0).collect();
    all.sort();
    all.dedup();
    let mut out: Vec<(usize, f64)> = (all.par_iter())
        .map(|&x| {
            let w = units.iter().map(|&y| (y == x) as u8 as f64).collect();
            (x, (solve(Some(w)).value + gold * price).max(0.0))
        })
        .collect();
    out.push((0, 1.0 - out.iter().map(|x| x.1).sum::<f64>()));
    (out, gold)
}

fn chain(s: &Scenario) {
    let sets = sets(s);
    let most = MOST.min((sets[sets.len() - 1].1 / UNIT) as usize);
    let sure: Vec<f64> = (0..=most).map(|d| rest(&sets, d as f64 * UNIT)).collect();
    let at: Vec<usize> = (0..=most).map(|d| slope(&sets, d as f64 * UNIT)).collect();
    let cores = cores(s.cores, &s.model);
    let mut gems: Vec<&Uncut> = s.uncut.iter().collect();
    gems.sort_by_key(|u| u.rarity);
    gems.truncate(GEMS);
    // [policy][target]: gold with the gems so far still to cut, the last added first
    let names = ["best", "sets only", "sets and gems", "slope", "each price"];
    let mut v = vec![sure.clone(); names.len()];
    let mut one = vec![sure.clone(); PRICES];
    for (n, u) in gems.iter().enumerate() {
        let table = myopic_table(&cores, &s.grid, u.base, u.side);
        let units: Vec<usize> = table.iter().map(|x| (x / UNIT).round() as usize).collect();
        let table: Vec<f64> = units.iter().map(|&x| x as f64 * UNIT).collect();
        let ways: Vec<_> = (0..PRICES).map(|k| spread(u, &table, &units, k)).collect();
        let after = |v: &[f64], d: usize| -> Vec<f64> {
            units.iter().map(|&x| v[d.saturating_sub(x)]).collect()
        };
        let priced = |v: &[f64], d: usize, k: usize| {
            if d == 0 {
                return 0.0;
            }
            let (all, gold) = &ways[k];
            gold + all
                .iter()
                .map(|&(x, p)| p * v[d.saturating_sub(x)])
                .sum::<f64>()
        };
        let rows: Vec<[f64; 5]> = (0..=most)
            .into_par_iter()
            .map(|d| {
                let best = after(&v[0], d);
                let by = |plan: &[f64], i: usize| {
                    cut(u, (&after(plan, d), plan[d]), (&after(&v[i], d), v[i][d]))
                };
                [
                    cut(u, (&best, v[0][d]), (&best, v[0][d])),
                    by(&sure, 1),
                    by(&v[4], 2),
                    priced(&v[3], d, at[d]),
                    (0..PRICES)
                        .map(|k| priced(&v[4], d, k))
                        .fold(v[4][d], f64::min),
                ]
            })
            .collect();
        for i in 0..names.len() {
            v[i] = rows.iter().map(|r| r[i]).collect();
        }
        for (k, o) in one.iter_mut().enumerate() {
            *o = (0..=most).map(|d| priced(o, d, k)).collect();
        }
        if [1, 2, 4, 8, 12].contains(&(n + 1)) || n + 1 == gems.len() {
            let mut out = json!({"name": s.name, "gems": n + 1, "rarity": u.rarity, "sure": sure, "one price": one});
            for (name, v) in names.iter().zip(&v) {
                out[*name] = json!(v);
            }
            println!("{out}");
        }
    }
}

/// least gold for every target, a UNIT apart, with a stock and with nothing owned
#[derive(Deserialize)]
struct Curve {
    name: String,
    stock: String,
    curve: Vec<f64>,
    bare: Vec<f64>,
}

fn stock(s: &Scenario, curves: &[Curve]) {
    let cores = cores(s.cores, &s.model);
    let mut gems: Vec<&Uncut> = s.uncut.iter().collect();
    gems.sort_by_key(|u| u.rarity);
    gems.truncate(4);
    let names = ["best", "rule", "no stock", "slope"];
    // by stock: gold by policy as in `names`, then what a rule takes the later gems to leave, with the stock
    // and without; and at each fixed price
    let mut all: Vec<[Vec<f64>; 6]> = (curves.iter())
        .map(|c| std::array::from_fn(|i| if i == 5 { &c.bare } else { &c.curve }.clone()))
        .collect();
    let mut one: Vec<Vec<Vec<f64>>> = curves
        .iter()
        .map(|c| vec![c.curve.clone(); PRICES])
        .collect();
    let at: Vec<Vec<usize>> = (curves.iter())
        .map(|c| {
            let sets = pareto(
                (c.curve.iter().enumerate())
                    .map(|(d, &g)| (g, d as f64 * UNIT))
                    .collect(),
            );
            (0..c.curve.len())
                .map(|d| slope(&sets, d as f64 * UNIT))
                .collect()
        })
        .collect();
    for (n, u) in gems.iter().enumerate() {
        let table = myopic_table(&cores, &s.grid, u.base, u.side);
        let units: Vec<usize> = table.iter().map(|x| (x / UNIT).round() as usize).collect();
        let table: Vec<f64> = units.iter().map(|&x| x as f64 * UNIT).collect();
        let ways: Vec<_> = (0..PRICES).map(|k| spread(u, &table, &units, k)).collect();
        let after = |v: &[f64], d: usize| -> Vec<f64> {
            units.iter().map(|&x| v[d.saturating_sub(x)]).collect()
        };
        let priced = |v: &[f64], d: usize, k: usize| {
            if d == 0 {
                return 0.0;
            }
            let (all, gold) = &ways[k];
            let left = all.iter().map(|&(x, p)| p * v[d.saturating_sub(x)]);
            gold + left.sum::<f64>()
        };
        for (i, c) in curves.iter().enumerate() {
            let v = &all[i];
            let rows: Vec<[f64; 6]> = (0..c.curve.len())
                .into_par_iter()
                .map(|d| {
                    let by = |plan: &[f64], j: usize| {
                        cut(u, (&after(plan, d), plan[d]), (&after(&v[j], d), v[j][d]))
                    };
                    let any = |v: &[f64]| (0..PRICES).map(|k| priced(v, d, k)).fold(v[d], f64::min);
                    let best = after(&v[0], d);
                    [
                        cut(u, (&best, v[0][d]), (&best, v[0][d])),
                        by(&v[4], 1),
                        by(&v[5], 2),
                        priced(&v[3], d, at[i][d]),
                        any(&v[4]),
                        any(&v[5]),
                    ]
                })
                .collect();
            all[i] = std::array::from_fn(|j| rows.iter().map(|r| r[j]).collect());
            for (k, o) in one[i].iter_mut().enumerate() {
                *o = (0..o.len()).map(|d| priced(o, d, k)).collect();
            }
            if [1, 2, 4].contains(&(n + 1)) || n + 1 == gems.len() {
                let mut out = json!({"name": s.name, "stock": c.stock, "gems": n + 1, "sure": c.curve, "nothing owned": c.bare, "one price": one[i]});
                for (name, v) in names.iter().zip(&all[i]) {
                    out[*name] = json!(v);
                }
                println!("{out}");
            }
        }
    }
}

fn pair(s: &Scenario) {
    let sets = sets(s);
    let cores = cores(s.cores, &s.model);
    let mut gems: Vec<&Uncut> = s.uncut.iter().collect();
    gems.sort_by_key(|u| u.rarity);
    let Some((a, b)) = (0..2)
        .filter_map(|side| {
            let mut it = gems.iter().filter(|u| u.side == side);
            Some((*it.next()?, *it.next()?))
        })
        .min_by_key(|x| x.0.rarity + x.1.rarity)
    else {
        return;
    };
    let first = myopic_table(&cores, &s.grid, a.base, a.side);
    let alone = myopic_table(&cores, &s.grid, b.base, b.side);
    // the different ways A can end, and what B adds after each
    let (mut of, mut ends) = (vec![usize::MAX; first.len()], vec![]);
    let mut seen: HashMap<Gem, usize> = HashMap::new();
    for i in 0..first.len() {
        if let Some(gem) = gem_at(a.base, i) {
            of[i] = *seen.entry(gem).or_insert_with(|| {
                ends.push((first[i], gem));
                ends.len() - 1
            });
        }
    }
    let then: Vec<Vec<f64>> = (ends.par_iter())
        .map(|&(_, gem)| {
            let mut grid = s.grid.clone();
            grid[a.side].push(gem);
            myopic_table(&cores, &grid, b.base, b.side)
        })
        .collect();
    let mut same: HashMap<Vec<u64>, usize> = HashMap::new();
    let mut kinds = vec![];
    let kind: Vec<usize> = (ends.iter().zip(&then))
        .map(|(e, t)| {
            let key = std::iter::once(&e.0)
                .chain(t)
                .map(|x| x.to_bits())
                .collect();
            *same.entry(key).or_insert_with(|| {
                kinds.push((e.0, t));
                kinds.len() - 1
            })
        })
        .collect();
    for x in [0.5, 1.0, 2.0, 4.0] {
        if x > sets[sets.len() - 1].1 {
            continue;
        }
        let left = |had: f64, t: &[f64]| -> Vec<f64> {
            t.iter().map(|y| rest(&sets, x - had - y)).collect()
        };
        // B after some gain, its cuts by the real gold and by the slope's price
        let last = |had: f64, t: &[f64]| {
            let (real, raw) = (left(had, t), rest(&sets, x - had));
            if raw == 0.0 {
                return [0.0; 2];
            }
            let price = 1.0 / g(slope(&sets, x - had));
            let worth = real.iter().map(|y| (raw - y) * price).collect();
            let c = Cutter::new(
                t.to_vec(),
                Some(worth),
                b.base,
                b.rarity,
                b.sl,
                price,
                REROLL,
            );
            [cut(b, (&real, raw), (&real, raw)), raw - c.value / price]
        };
        let by: Vec<[f64; 2]> = kinds.par_iter().map(|(had, t)| last(*had, t)).collect();
        let raw = last(0.0, &alone);
        let full = |f: &dyn Fn(usize) -> f64, raw: f64| -> Vec<f64> {
            of.iter()
                .map(|&i| if i == usize::MAX { raw } else { f(i) })
                .collect()
        };
        let real = full(&|i| by[kind[i]][0], raw[0]);
        let priced = full(&|i| by[kind[i]][1], raw[1]);
        // B as if A had not touched the grid
        let mut had: Vec<f64> = ends.iter().map(|e| e.0).collect();
        had.sort_by(f64::total_cmp);
        had.dedup();
        let free: HashMap<u64, f64> = (had.par_iter())
            .map(|&h| (h.to_bits(), last(h, &alone)[0]))
            .collect();
        let apart = full(&|i| free[&ends[i].0.to_bits()], raw[0]);
        let sets_only = full(&|i| rest(&sets, x - ends[i].0), rest(&sets, x));
        let k = 1.0 / g(slope(&sets, x));
        let worth = priced.iter().map(|y| (raw[1] - y) * k).collect();
        let c = Cutter::new(
            first.clone(),
            Some(worth),
            a.base,
            a.rarity,
            a.sl,
            k,
            REROLL,
        );
        println!(
            "{}",
            json!({"name": s.name, "target": x, "rarity": [a.rarity, b.rarity], "same": a.base == b.base,
                "kinds": kinds.len(), "sure": rest(&sets, x), "best": cut(a, (&real, raw[0]), (&real, raw[0])),
                "apart": cut(a, (&apart, raw[0]), (&real, raw[0])),
                "sets only": cut(a, (&sets_only, rest(&sets, x)), (&real, raw[0])),
                "slope": raw[1] - c.value / k})
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let num = |i: usize| -> usize { args[i].parse().unwrap() };
    let all: Vec<Scenario> =
        serde_json::from_reader(std::fs::File::open(&args[1]).unwrap()).unwrap();
    (rayon::ThreadPoolBuilder::new().num_threads(num(2)))
        .build_global()
        .unwrap();
    let clock = std::time::Instant::now();
    let curves: Vec<Curve> = args.get(6).map_or(vec![], |p| {
        let text = std::fs::read_to_string(p).unwrap();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    });
    let part: Vec<&Scenario> = all.iter().skip(num(3)).step_by(num(4)).collect();
    part.par_iter().with_max_len(1).for_each(|s| {
        match args[5].as_str() {
            "chain" => chain(s),
            "pair" => pair(s),
            _ => {
                let mine = curves
                    .chunk_by(|a, b| a.name == b.name)
                    .find(|c| c[0].name == s.name);
                stock(s, mine.unwrap())
            }
        }
        eprintln!("{} {:.0} s", s.name, clock.elapsed().as_secs_f64());
    });
}
