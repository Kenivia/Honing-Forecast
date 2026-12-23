//! Choosing upgrades towards a CP target with owned stock (research/experiments/combat_power_target/README.md, "Owned
//! stock"). args: "check", "run", "juice", "curve", "joint" or "replan",
//! scenarios JSON, stocks JSON, threads, part, parts; for "replan" also plays, targets, orders, ways, and a seed
use hf_combat_power::astrogems::{Gem, cores};
use hf_combat_power::budget::steps::Good;
use hf_combat_power::cp::{CpModel, PIECES, levels};
use hf_combat_power::fixed::Fixed;
use hf_combat_power::target::joint::{First, GemWay, Joint, UNIT};
use hf_combat_power::target::{Again, Found, Gear, Order, Own, Play};
use hf_combat_power::{Uncut, World};
use hf_core::payload::Payload;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

#[derive(Deserialize, Clone)]
struct Scenario {
    name: String,
    #[serde(deserialize_with = "levels")]
    top: [usize; PIECES],
    model: CpModel,
    payload: Payload,
    #[serde(default)]
    goods: Vec<Good>,
    cores: [(u32, usize); 6],
    grid: [Vec<Gem>; 2],
    uncut: Vec<Uncut>,
}

type Real = HashMap<String, Vec<HashMap<String, [f64; 2]>>>;

const TARGETS: [f64; 6] = [0.5, 1.0, 2.0, 4.0, 8.0, 16.0];

/// made-up stocks, all bound, around what a set uses
fn made(
    need: &[f64],
    label: &dyn Fn(usize) -> String,
    rng: &mut SmallRng,
) -> Vec<(String, Vec<Own>)> {
    let n = need.len();
    let of = |f: &mut dyn FnMut(usize) -> f64| -> Vec<Own> {
        (0..n)
            .map(|r| Own {
                free: need[r] * f(r),
                sold: 0.0,
            })
            .collect()
    };
    let is = |r: usize, names: &[&str]| {
        names
            .iter()
            .any(|x| label(r).starts_with(x) || label(r).ends_with(x))
    };
    let main: Vec<usize> = (0..n).filter(|&r| is(r, &["Serca", "Shards"])).collect();
    let gone = main[rng.random_range(0..main.len())];
    let mut out = vec![
        ("half".into(), of(&mut |_| 0.5)),
        ("just enough".into(), of(&mut |_| 1.0)),
        ("double".into(), of(&mut |_| 2.0)),
        (
            "no weapon mats".into(),
            of(&mut |r| {
                if is(r, &["Serca Red", "Lava", "Weapon"]) {
                    0.0
                } else {
                    3.0
                }
            }),
        ),
        (
            "no armour mats".into(),
            of(&mut |r| {
                if is(r, &["Serca Blue", "Glacier", "Armor"]) {
                    0.0
                } else {
                    3.0
                }
            }),
        ),
        (
            "one missing".into(),
            of(&mut |r| if r == gone { 0.0 } else { 2.0 }),
        ),
    ];
    for _ in 0..4 {
        out.push((
            "lopsided".into(),
            of(&mut |_| rng.random_range(-2.3f64..2.3).exp()),
        ));
    }
    out
}

fn gear(s: &Scenario, top: [usize; PIECES], goods: bool) -> Gear {
    let w = World::new(s.payload.clone(), s.model.clone(), vec![], None, 1.0);
    let goods: Vec<_> = (s.goods.iter().filter(|_| goods))
        .map(|g| (g.gold, g.pct, g.attack, g.after))
        .collect();
    Gear::new(&w, top, &goods)
}

fn run(s: &Scenario, real: &Real) {
    let clock = std::time::Instant::now();
    let mut top = [25; PIECES];
    if s.model.vambrace.is_none() {
        top[6] = s.model.start[6];
    }
    let gear = gear(s, top, true);
    let label = |r: usize| s.payload.material_labels[gear.rows[r]].clone();
    let market = gear.priced(&gear.price);
    let cases: Vec<(f64, String, Vec<Own>)> = (TARGETS.iter().enumerate())
        .filter_map(|(i, &t)| Some((i, t, gear.cheapest(&market, t)?.1)))
        .flat_map(|(i, t, set)| {
            // of the cheapest set or of one level on every piece, whichever is more
            let next = std::array::from_fn(|p| (s.model.start[p] + 1).min(top[p]));
            let (a, b) = (
                gear.uses(&gear.plan(&market, &set)),
                gear.uses(&gear.plan(&market, &next)),
            );
            let need: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a.max(*b)).collect();
            let seed = s
                .name
                .bytes()
                .fold(i as u64, |h, b| h * 31 % 1_000_003 + b as u64);
            let mut all = made(&need, &label, &mut SmallRng::seed_from_u64(seed));
            all.push(("nothing".into(), vec![Own::default(); need.len()]));
            for (name, own) in ["real", "real, rich"].iter().zip(&real[&s.name]) {
                let of = |r: usize| {
                    own.get(&label(r)).map_or(Own::default(), |x| Own {
                        free: x[0],
                        sold: x[1],
                    })
                };
                all.push((name.to_string(), (0..need.len()).map(of).collect()));
            }
            all.into_iter().map(move |(n, o)| (t, n, o))
        })
        .collect();
    cases.par_iter().for_each(|(target, name, own)| {
        let o = gear.solve(own, *target, 60).unwrap();
        let ups = |f: &Found| (0..PIECES).map(|p| f.levels[p] - s.model.start[p]).collect::<Vec<_>>();
        let worth: f64 = own.iter().zip(&gear.price).map(|(o, p)| (o.free + o.sold) * p).sum();
        println!(
            "{}",
            json!({"name": s.name, "target": target, "stock": name, "worth": worth, "bare": gear.cheapest(&market, *target).unwrap().0,
                "market": o.market.gold, "juiced": o.juiced, "once": o.once.gold, "again": o.again.gold, "tuned": o.tuned, "swapped": o.swapped, "best": o.best.gold, "bound": o.bound, "prices": (0..own.len()).map(|r| (label(r), gear.price[r], o.best.at.price[r], own[r].free, own[r].sold, gear.uses(&o.market.plan)[r], gear.uses(&o.best.plan)[r])).collect::<Vec<_>>(),
                "sets": [ups(&o.market), ups(&o.again), ups(&o.best)]})
        );
    });
    eprintln!(
        "{} {:.0} s, {} cases",
        s.name,
        clock.elapsed().as_secs_f64(),
        cases.len()
    );
}

/// Four stocks around what +4 %CP takes. "juice": the best plans juiced by the site's optimizer instead.
/// "curve": least gold for every target up to 4 %CP (`gem_target` "stock" reads it), and how near a direct
/// search comes between the knots. "replan": what planning again after every upgrade saves.
fn four(s: &Scenario, real: &Real, args: &[String]) {
    let juice = args[1] == "juice";
    let mut top = [25; PIECES];
    if s.model.vambrace.is_none() {
        top[6] = s.model.start[6];
    }
    let gear = gear(s, top, true);
    let label = |r: usize| s.payload.material_labels[gear.rows[r]].clone();
    let market = gear.priced(&gear.price);
    let grid: Vec<f64> = (0..=800).map(|d| d as f64 * 0.005).collect();
    let bare: Vec<Option<f64>> = (grid.par_iter())
        .map(|&t| gear.cheapest(&market, t).map(|x| x.0))
        .collect();
    let bare: Vec<f64> = bare.into_iter().map_while(|x| x).collect();
    let most = grid[bare.len() - 1];
    let next = std::array::from_fn(|p| (s.model.start[p] + 1).min(top[p]));
    let set = gear.cheapest(&market, most).unwrap().1;
    let (a, b) = (
        gear.uses(&gear.plan(&market, &set)),
        gear.uses(&gear.plan(&market, &next)),
    );
    let need: Vec<f64> = a.iter().zip(&b).map(|(a, b)| a.max(*b)).collect();
    let seed = s.name.bytes().fold(7, |h, b| h * 31 % 1_000_003 + b as u64);
    let mut stocks = made(&need, &label, &mut SmallRng::seed_from_u64(seed));
    stocks.truncate(7);
    stocks.retain(|x| ["just enough", "double", "lopsided"].contains(&x.0.as_str()));
    let own = &real[&s.name][0];
    let of = |r: usize| {
        own.get(&label(r)).map_or(Own::default(), |x| Own {
            free: x[0],
            sold: x[1],
        })
    };
    stocks.push(("real".into(), (0..need.len()).map(of).collect()));
    let mut gems = vec![];
    if args[1] == "joint" {
        stocks.push(("nothing".into(), vec![Own::default(); need.len()]));
        let cores = cores(s.cores, &s.model);
        let mut uncut: Vec<&Uncut> = s.uncut.iter().collect();
        uncut.sort_by_key(|u| u.rarity);
        let base: f64 = args[9].parse().unwrap();
        gems = (uncut.iter().take(4))
            .map(|u| GemWay::new(u, &cores, &s.grid, base))
            .collect();
    }
    stocks.par_iter().for_each(|(name, own)| {
        if juice {
            for t in [1.0, 4.0, 8.0] {
                let Some(o) = gear.solve(own, t, 60) else { continue };
                let theirs = gear.real(&gear.optimized(own, &o.best.levels), own, t).gold;
                println!("{}", json!({"name": s.name, "stock": name, "target": t, "ours": o.best.gold, "optimizer": theirs, "bound": o.bound}));
            }
            return;
        }
        if args[1] == "replan" {
            return replan(s, &gear, name, own, args);
        }
        if args[1] == "joint" {
            return joint(s, &gear, name, own, &gems, args);
        }
        let at = &grid[..bare.len()];
        let mut knots: Vec<f64> = (1..=40).map(|i| most * i as f64 / 40.0).collect();
        knots.extend([0.005, 0.025, 0.05]);
        let curve = gear.curve(own, at, &knots);
        let off: Vec<(f64, f64)> = [0.015, 0.075, 0.33, 0.77, 1.46, 2.18, 3.44].iter().filter(|&&t| t <= most)
            .map(|&t| (gear.solve(own, t, 60).unwrap().best.gold, curve[(t / 0.005).round() as usize])).collect();
        println!("{}", json!({"name": s.name, "stock": name, "curve": curve, "bare": bare, "off": off}));
    });
}

/// gems and upgrades in one order. args after the parts: plays, targets, gold of a gem's first tap, seed of
/// shuffled material and purchase prices (0: the market's), what comes first
fn joint(s: &Scenario, gear: &Gear, name: &str, own: &[Own], gems: &[GemWay], a: &[String]) {
    let plays: u64 = a[7].parse().unwrap();
    let targets: Vec<f64> = a[8].split(',').map(|x| x.parse().unwrap()).collect();
    let case = s
        .name
        .bytes()
        .chain(name.bytes())
        .chain(a[9].bytes())
        .chain(a[10].bytes());
    let case = case.fold(7u64, |h, b| {
        h.wrapping_mul(1_000_003).wrapping_add(b as u64)
    });
    targets.par_iter().for_each(|&t| {
        let Some(o) = gear.solve(own, t, 60) else { return };
        for first in [First::Gems, First::Hone, First::Any, First::Fair] {
            if !a[11].contains(&format!("{first:?}")) {
                continue;
            }
            let clock = std::time::Instant::now();
            let luck = |i| SmallRng::seed_from_u64((case ^ t.to_bits()).wrapping_add(i)).random();
            let lucks: Vec<u64> = (0..plays).map(luck).collect();
            let all = gear.joint(&o, own, (t / UNIT).round() as usize, gems, first, &lucks);
            let list = |f: fn(&Joint) -> f64| all.iter().map(f).collect::<Vec<_>>();
            println!("{}", json!({"name": s.name, "stock": name, "target": t, "base": a[9], "prices": a[10], "way": format!("{first:?}"),
                "plan": o.best.gold, "first": all[0].start, "saved": list(|p| p.play.saved), "paid": list(|p| p.play.paid),
                "upgrades": list(|p| p.play.upgrades as f64), "before": list(|p| p.before as f64), "late": list(|p| p.late as f64), "seconds": clock.elapsed().as_secs_f64()}));
        }
    });
}

/// every material's price and every purchase's, times 1/4 to 4
fn shuffled(s: &Scenario, seed: u64) -> Scenario {
    let mut s = s.clone();
    let mut rng = SmallRng::seed_from_u64(seed);
    let mut by = || rng.random_range(-4f64.ln()..4f64.ln()).exp();
    for label in &s.payload.material_labels {
        let x = by();
        if let Some(m) = s.payload.materials.get_mut(label) {
            m.market_price *= x;
            m.taxed_price *= x;
        }
    }
    s.goods.iter_mut().for_each(|g| g.gold *= by());
    s
}

fn replan(s: &Scenario, gear: &Gear, name: &str, own: &[Own], a: &[String]) {
    let plays: usize = a[7].parse().unwrap();
    let targets: Vec<f64> = a[8].split(',').map(|x| x.parse().unwrap()).collect();
    let orders = [Order::Piece, Order::Wild, Order::Calm, Order::Shared];
    let hows = [
        Again::Full,
        Again::Quick,
        Again::Juice,
        Again::Look,
        Again::Cap,
    ];
    // luck of its own for every case, the same for every order and way
    let case = s.name.bytes().chain(name.bytes());
    let seed = a.get(11).map_or(7u64, |x| x.parse().unwrap());
    let case = case.fold(seed, |h, b| {
        h.wrapping_mul(1_000_003).wrapping_add(b as u64)
    });
    targets.par_iter().for_each(|&t| {
        let Some(o) = gear.solve(own, t, 60) else { return };
        for order in orders.iter().filter(|x| a[9].contains(&format!("{x:?}"))) {
            for how in hows.iter().filter(|x| a[10].contains(&format!("{x:?}"))) {
                let clock = std::time::Instant::now();
                let all: Vec<Play> = (0..plays).into_par_iter().with_max_len(1)
                    .map(|i| gear.play(&o, own, t, (*order, *how), &mut SmallRng::seed_from_u64((case ^ t.to_bits()).wrapping_add(i as u64))))
                    .collect();
                let list = |f: fn(&Play) -> f64| all.iter().map(f).collect::<Vec<_>>();
                println!("{}", json!({"name": s.name, "stock": name, "target": t, "order": format!("{order:?}"), "how": format!("{how:?}"),
                    "market": o.market.gold, "first": o.best.gold, "bound": o.bound, "saved": list(|p| p.saved), "paid": list(|p| p.paid),
                    "upgrades": list(|p| p.upgrades as f64), "changed": list(|p| p.changed as f64), "bailed": list(|p| p.bailed as f64), "caps": all.iter().map(|p| &p.caps).collect::<Vec<_>>(), "seconds": clock.elapsed().as_secs_f64()}));
            }
        }
    });
}

/// On the scenarios' few upgrades and own stock: costs against `Fixed`'s, the search against trying every
/// set, and with two upgrades the bound against the exact optimum.
fn check(s: &Scenario) {
    let own = |g: &Gear| -> Vec<Own> {
        (g.rows.iter())
            .map(|&r| {
                let m = s
                    .payload
                    .materials
                    .get(&s.payload.material_labels[r])
                    .unwrap();
                Own {
                    free: m.bound + m.roster,
                    sold: m.tradable,
                }
            })
            .collect()
    };
    let world = World::new(s.payload.clone(), s.model.clone(), vec![], None, 1e6);
    let compare = |top: [usize; PIECES], exact: bool| {
        let (g, f) = (gear(s, top, false), Fixed::new(&world, top, false, &[]));
        let (own, at) = (own(&g), g.priced(&g.price));
        let (mut v, mut worst) = (vec![], [0.0f64; 4]);
        f.values(&f.begin(), &mut v);
        let sets: Vec<([usize; PIECES], f64)> = (0..f.size())
            .map(|i| (f.levels(i), s.model.pct(&f.levels(i))))
            .collect();
        for t in 1..sets.len() {
            let pct = sets[t].1;
            // the optimizer's juice is for this stock, so the best found must be about as cheap or cheaper
            let theirs = (0..sets.len())
                .filter(|&i| sets[i].1 >= pct - 1e-9)
                .map(|i| (sets[i].1 - v[i]) * 1e6)
                .fold(f64::INFINITY, f64::min);
            let o = g.solve(&own, pct, 60).unwrap();
            let all = sets.iter().filter(|x| x.1 >= pct - 1e-9);
            let bare = all
                .clone()
                .map(|x| {
                    g.real(&g.plan(&at, &x.0), &vec![Own::default(); own.len()], pct)
                        .gold
                })
                .fold(f64::INFINITY, f64::min);
            let every = all
                .map(|x| g.real(&g.plan(&o.best.at, &x.0), &own, pct).gold)
                .fold(f64::INFINITY, f64::min);
            assert!(
                (g.cheapest(&at, pct).unwrap().0 - bare).abs() < 1e-3 * (1.0 + bare / 1e3),
                "{} {bare}",
                s.name
            );
            assert!(
                o.bound <= o.best.gold + 1.0,
                "{} {} {}",
                s.name,
                o.bound,
                o.best.gold
            );
            let scale = 1e3 + o.best.gold;
            worst[0] = worst[0].max((o.best.gold - every) / scale);
            worst[1] = worst[1].max((o.best.gold - theirs) / scale);
            worst[2] = worst[2].max((theirs - o.best.gold) / scale);
            if exact {
                let end = |x: f64, gold: f64| if x >= pct - 1e-9 { -gold } else { -1e9 };
                if let Some(x) = f.optimum_by(true, 40_000_000, end) {
                    assert!(
                        o.bound <= -x + 1.0 + 1e-3 * scale,
                        "{} bound {} exact {}",
                        s.name,
                        o.bound,
                        -x
                    );
                    // planned again after the first upgrade: between the exact optimum and the best plan
                    let saved = |how| -> f64 {
                        let play = |i| {
                            g.play(
                                &o,
                                &own,
                                pct,
                                (Order::Wild, how),
                                &mut SmallRng::seed_from_u64(i),
                            )
                            .saved
                        };
                        (0..300).into_par_iter().map(play).sum::<f64>() / 300.0
                    };
                    let again =
                        [Again::Quick, Again::Look, Again::Cap].map(|x| o.best.gold - saved(x));
                    println!(
                        "{}",
                        json!({"name": s.name, "pct": pct, "exact": -x, "bound": o.bound, "best": o.best.gold, "again": again})
                    );
                }
            }
        }
        worst
    };
    let w = compare(s.top, false);
    println!(
        "{} {} sets: over every set {:.4}, over the optimizer {:.4}, under it {:.4}",
        s.name,
        s.top.len(),
        w[0],
        w[1],
        w[2]
    );
    let ps: Vec<usize> = (0..PIECES)
        .filter(|&p| s.top[p] > s.model.start[p])
        .collect();
    let mut two = s.model.start;
    two[ps[0]] += 1;
    two[ps[1]] += 1;
    compare(two, true);
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let read = |p: &str| std::io::BufReader::new(std::fs::File::open(p).unwrap());
    let all: Vec<Scenario> = serde_json::from_reader(read(&a[2])).unwrap();
    let real: Real = serde_json::from_reader(read(&a[3])).unwrap();
    let num = |i: usize| a[i].parse::<usize>().unwrap();
    rayon::ThreadPoolBuilder::new()
        .num_threads(num(4))
        .build_global()
        .unwrap();
    let part: Vec<&Scenario> = all.iter().skip(num(5)).step_by(num(6)).collect();
    part.par_iter()
        .with_max_len(1)
        .for_each(|s| match a[1].as_str() {
            "run" => run(s, &real),
            "check" => check(s),
            "joint" if a[10] != "0" => four(&shuffled(s, num(10) as u64), &real, &a),
            _ => four(s, &real, &a),
        });
}
