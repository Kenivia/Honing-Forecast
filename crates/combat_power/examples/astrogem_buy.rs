//! Buying astrogems on the test accounts that are not held out, by playing it.
//! `cargo run --release -p hf-cp --example astrogem_buy -- <mode> <plays> <accounts by CP, none for all>`
//! `prices`: buying at the break-even price of each grid: gems, gold and % CP by G; with every listing times F
//! (`F=0.25`), pheons times something (`PHEON=0`), epics alone (`ONLY=epic`) or every gem at least this dear (`LEAST=1000`).
//! `stock`: what cutting an owned gem is worth. `time`: how long `Place::next` takes. `rules`: rules against each other for G (`G=1e6`), or for ten small
//! stairs of G a % CP up to +8% and then one of 3M (`G=3e5 STAIR=8,3e6`).
use hf_cp::accounts::Account;
use hf_cp::astrogems::buy::*;
use hf_cp::astrogems::cut::RARITY_NAMES;
use hf_cp::astrogems::{Core, Gem, Wearer};
use hf_cp::system::{GEM_PHEONS, Market, Rest};
use hf_cp::tables::Role;
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use std::time::Instant;

const G: [f64; 5] = [1e5, 3e5, 1e6, 3e6, 1e7];
const BASES: [[&str; 3]; 2] = [["안정", "견고", "불변"], ["침식", "왜곡", "붕괴"]];

struct Who {
    cp: f64,
    wearer: Wearer,
    cores: [Core; 6],
    gems: [Vec<Gem>; 2],
}

fn env(name: &str) -> Option<f64> {
    std::env::var(name).ok().map(|x| x.parse().unwrap())
}

fn market() -> Prices {
    let m = Market::korea();
    let mut p = listings(&m);
    let epics = std::env::var("ONLY").is_ok_and(|x| x == "epic");
    for one in p.iter_mut().flatten() {
        for (r, x) in one.iter_mut().enumerate() {
            let fee = m.pheon * GEM_PHEONS[r] * env("PHEON").unwrap_or(1.0);
            *x = (*x * env("F").unwrap_or(1.0) + fee).max(env("LEAST").unwrap_or(0.0));
            if epics && r > 0 {
                *x = f64::INFINITY;
            }
        }
    }
    p
}

fn place(who: &Who, prices: Prices) -> Place<'_> {
    Place {
        wearer: &who.wearer,
        cores: who.cores,
        prices,
        seen: |g| g,
        keep: 4,
        near: true,
    }
}

/// mean and its standard error
fn mean_of(v: impl Iterator<Item = f64>) -> (f64, f64) {
    let v: Vec<f64> = v.collect();
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
    (m, (var / (n - 1.0)).sqrt())
}

/// played by the break-even price, by account
type Runs = Vec<Vec<Vec<Stretch>>>;

fn table(name: &str, all: &[(&Who, &Vec<Vec<Stretch>>)]) {
    println!("\n{name}: {} accounts", all.len());
    println!(
        "G: % CP, gold, gold per 1% CP, gems bought (epics), net gold of it at G | gold paid over what the prices say, z"
    );
    for g in G {
        let runs: Vec<&Vec<Stretch>> = all.iter().flat_map(|a| a.1).collect();
        let sum = |f: &dyn Fn(&Stretch) -> f64| -> (f64, f64) {
            mean_of(
                runs.iter()
                    .map(|r| r.iter().take_while(|x| x.price < g).map(f).sum::<f64>()),
            )
        };
        let (gain, gold) = (sum(&|x| x.gain).0, sum(&|x| x.gold).0);
        let gems = sum(&|x| x.gems as f64).0;
        let epics = sum(&|x| {
            if x.kind.rarity == 0 {
                x.gems as f64
            } else {
                0.0
            }
        })
        .0;
        // Gold until a gem helps is spread about like an exponential: its deviation is its mean
        let by = sum(&|x| x.price * x.gain).0;
        let spread = sum(&|x| (x.price * x.gain).powi(2) / 2.0).0;
        let z = (gold - by) / (spread / runs.len() as f64).sqrt();
        println!(
            "{:>4.1}M: {gain:>5.2}% {gold:>9.0} {:>8.0} {gems:>7.0} ({epics:.0}) {:>9.0} | {:.3} {z:.2}",
            g / 1e6,
            gold / gain,
            g * gain - gold,
            gold / by
        );
    }
    // share of the gold by kind up to each G
    for g in G {
        let mut by: Vec<(f64, String)> = vec![];
        for side in 0..2 {
            for base in 0..3 {
                for rarity in 0..3 {
                    let kind = Kind { side, base, rarity };
                    let of = |x: &&Stretch| x.kind == kind;
                    let runs = all.iter().flat_map(|a| a.1);
                    let gold = runs
                        .flat_map(|r| r.iter().take_while(|x| x.price < g))
                        .filter(of)
                        .map(|x| x.gold)
                        .sum();
                    by.push((
                        gold,
                        format!("{} {}", BASES[side][base], RARITY_NAMES[rarity]),
                    ));
                }
            }
        }
        by.sort_by(|a, b| b.0.total_cmp(&a.0));
        let gold: f64 = by.iter().map(|x| x.0).sum();
        let top: Vec<String> = by
            .iter()
            .take(6)
            .map(|x| format!("{} {:.0}%", x.1, 100.0 * x.0 / gold))
            .collect();
        println!("  gold up to {:.1}M: {}", g / 1e6, top.join(", "));
    }
}

fn prices_mode(who: &[Who], plays: u64) {
    let market = market();
    let most = env("MOST").unwrap_or(1.01e7);
    let jobs: Vec<(usize, u64)> = (0..who.len())
        .flat_map(|w| (0..plays).map(move |s| (w, s)))
        .collect();
    let done: Vec<Vec<Stretch>> = (jobs.par_iter().with_max_len(1))
        .map(|&(w, seed)| {
            let p = place(&who[w], market);
            p.run(&p.grid(&who[w].gems), most, 100 * w as u64 + seed)
        })
        .collect();
    let runs: Runs = done.chunks(plays as usize).map(|c| c.to_vec()).collect();
    println!("role CP, what the grid gives in % CP, its price, then by G: % CP, gold, gems");
    for (w, r) in who.iter().zip(&runs) {
        let p = place(w, market);
        let worn = 100.0 * (p.ln_cp(&w.gems) - p.ln_cp(&[vec![], vec![]]));
        let price = r[0].first().map_or(f64::NAN, |x| x.price);
        print!("{:?} {:.0} {worn:.1} {price:.0}", w.wearer.role, w.cp);
        for g in G {
            let sum = |f: &dyn Fn(&Stretch) -> f64| {
                mean_of(
                    r.iter()
                        .map(|r| r.iter().take_while(|x| x.price < g).map(f).sum()),
                )
                .0
            };
            print!(
                " | {:.2} {:.0} {:.0}",
                sum(&|x| x.gain),
                sum(&|x| x.gold),
                sum(&|x| x.gems as f64)
            );
        }
        // the price by what the grid gives
        let at = |c: f64| {
            r.iter()
                .map(|r| {
                    r.iter()
                        .find(|x| worn + x.from + x.gain > c)
                        .map_or(f64::NAN, |x| x.price)
                })
                .sum::<f64>()
                / r.len() as f64
        };
        let by: Vec<String> = (0..60)
            .step_by(2)
            .filter(|c| *c as f64 >= worn)
            .map(|c| format!("{c}:{:.0}k", at(c as f64) / 1e3))
            .filter(|x| !x.contains("NaN"))
            .collect();
        println!(" | price at a grid of: {}", by.join(" "));
    }
    let of = |f: &dyn Fn(&Who) -> bool| -> Vec<(&Who, &Vec<Vec<Stretch>>)> {
        who.iter().zip(&runs).filter(|x| f(x.0)).collect()
    };
    for role in [Role::Dps, Role::Support] {
        let own = of(&|w| w.wearer.role == role);
        if own.is_empty() {
            continue;
        }
        table(&format!("{role:?}, all"), &own);
        for (low, high) in [(0.0, 3000.0), (3000.0, 6000.0), (6000.0, 1e9)] {
            let some = of(&|w| w.wearer.role == role && (low..high).contains(&w.cp));
            if !some.is_empty() && who.len() > 8 {
                table(&format!("{role:?}, CP {low} to {high}"), &some);
            }
        }
    }
}

/// what cutting one gem of each kind is worth, a mean over the effects it can have
fn stock(who: &[Who], plays: u64) {
    let market = market();
    let values = |grid: &Grid, g: f64| -> Vec<f64> {
        let of = |i: usize| {
            let mut c = cutter(&grid.gains[i / 3][i % 3], i % 3, &|x| g * x, true);
            [0, 1, 2].map(|r| mean(&mut c, r).0)
        };
        (0..6).into_par_iter().flat_map_iter(of).collect()
    };
    let jobs: Vec<(usize, u64)> = (0..who.len())
        .flat_map(|w| (0..plays).map(move |s| (w, s)))
        .collect();
    // by G: nothing bought, at the start while buying goes on, and once it has ended
    let all: Vec<Vec<[Vec<f64>; 3]>> = (jobs.par_iter().with_max_len(1))
        .map(|&(w, seed)| {
            let p = place(&who[w], market);
            let start = p.grid(&who[w].gems);
            let first = p.break_even(&start, 1e5).price;
            let mut ends: Vec<Vec<f64>> = vec![];
            p.run_seen(&start, G[3] * 1.001, seed, &mut |grid, price| {
                while ends.len() < G.len() && price >= G[ends.len()] {
                    ends.push(values(&p.grid(&grid.gems), G[ends.len()]));
                }
            });
            (ends.into_iter().zip(G))
                .map(|(end, g)| [values(&start, g), values(&start, first.min(g)), end])
                .collect()
        })
        .collect();
    for (i, g) in G.iter().enumerate().take(4) {
        for (k, name) in [
            "present grid, nothing bought",
            "present grid, buying goes on",
            "once buying has ended",
        ]
        .iter()
        .enumerate()
        {
            print!("G {:.1}M, {name}:", g / 1e6);
            for h in 0..6 {
                print!(" {}", BASES[h / 3][h % 3]);
                for r in 0..3 {
                    let m = mean_of(
                        all.iter()
                            .filter(|a| a.len() > i)
                            .map(|a| a[i][k][3 * h + r]),
                    )
                    .0;
                    print!("{}{m:.0}", if r == 0 { " " } else { "/" });
                }
            }
            println!();
        }
    }
}

/// how long one question takes, asked by itself, and what it answers
fn time(who: &[Who]) {
    let all = Account::read();
    for w in who {
        let p = place(w, market());
        let t = Instant::now();
        let grid = p.grid(&w.gems);
        let (first, t) = (t.elapsed(), Instant::now());
        let price = p.break_even(&grid, 1e5).price;
        let (even, t) = (t.elapsed(), Instant::now());
        let owned = &all.iter().find(|a| a.character.cp == w.cp).unwrap().uncut;
        let next = p.next(
            &grid,
            owned,
            &Rest::Price(1e6),
            &Curve::rising(price),
            0.0,
            price,
        );
        println!(
            "{:?} {:.0}: grid {first:.0?}, break-even {even:.0?}, next with {} owned gems {:.0?}: {:?}, saves {:.0}, owned {:.0?}",
            w.wearer.role,
            w.cp,
            owned.len(),
            t.elapsed(),
            next.act,
            next.saves,
            next.owned
        );
    }
}

fn rules(who: &[Who], plays: u64) {
    let g = env("G").unwrap_or(1e6);
    // a stair is worth paying far more than G for
    let stair = std::env::var("STAIR").is_ok();
    let most = env("MOST").unwrap_or(if stair { 1e7 } else { 1.3 * g });
    let names =
        std::env::var("RULES").unwrap_or("break-even,next,present grid,a tenth,epics".into());
    let market = market();
    for w in who {
        let start = place(w, market).grid(&w.gems);
        let rest = match std::env::var("STAIR") {
            Err(_) => Rest::Price(g),
            Ok(x) => {
                let (to, high) = x.split_once(',').unwrap();
                let (to, high): (f64, f64) = (to.parse().unwrap(), high.parse().unwrap());
                let at = |i: usize| start.ln_cp + to / 1000.0 * i as f64;
                let left = |i: usize| high + g * to * (1.0 - i as f64 / 10.0);
                let mut s: Vec<(f64, f64)> = (0..10).map(|i| (at(i) - 1e-9, left(i))).collect();
                s.push((at(10), 0.0));
                Rest::stairs(s)
            }
        };
        let runs: Vec<_> = (0..14)
            .into_par_iter()
            .map(|i| place(w, market).run(&start, most, 100 + i))
            .collect();
        let curve = Curve::new(&runs, most);
        let to_go = ToGo::new(&curve, 0.0, start.ln_cp, &rest);
        println!(
            "{:?} {:.0}, G {g:.0}: saves by the curve {:.0}",
            w.wearer.role,
            w.cp,
            rest.at(start.ln_cp) - to_go.now
        );
        for name in names.split(',') {
            let t = Instant::now();
            let rarer = market.map(|s| s.map(|b| [b[0], f64::INFINITY, f64::INFINITY]));
            let p = place(w, if name == "epics" { rarer } else { market });
            let play = |seed: u64| {
                let mut rng = StdRng::seed_from_u64(1000 + seed);
                let (mut net, mut luck, mut count, mut guess) = (0.0, 0.0, 0, 1e5);
                let mut grid = p.grid(&w.gems);
                loop {
                    let gained = 100.0 * (grid.ln_cp - start.ln_cp);
                    let ahead = ToGo::new(&curve, gained, grid.ln_cp, &rest);
                    let now = rest.at(grid.ln_cp);
                    let rate = |at: f64, b: &Buy| at * b.gold / (b.net + b.gold).max(1e-300);
                    let (kind, worth): (Kind, Box<dyn Fn(f64) -> f64 + Sync>) = match name {
                        "present grid" => {
                            let (rest, c) = (rest.clone(), grid.ln_cp);
                            let worth = move |x: f64| now - rest.at(c + x / 100.0);
                            let all = p.buys(&grid, &worth);
                            let best = all.iter().max_by(|a, b| a.net.total_cmp(&b.net));
                            let Some(b) = best.filter(|b| b.net > 0.0) else {
                                break;
                            };
                            (b.kind, Box::new(worth))
                        }
                        "a tenth" => {
                            let all = p.buys(&grid, &|x| g / 10.0 * x);
                            let best = all
                                .iter()
                                .min_by(|a, b| rate(g / 10.0, a).total_cmp(&rate(g / 10.0, b)));
                            let Some(b) = best.filter(|b| rate(g / 10.0, b) < g) else {
                                break;
                            };
                            (b.kind, Box::new(move |x| x * g / 10.0))
                        }
                        "next" => {
                            let next = p.next(&grid, &[], &rest, &curve, gained, guess);
                            guess = next.price;
                            let Act::Buy(kind) = next.act else { break };
                            (kind, Box::new(move |x| next.ahead.worth(x)))
                        }
                        // the same, how much dearer gems get not known but guessed
                        "next, rising" => {
                            let price = p.break_even(&grid, guess).price;
                            let next = p.next(&grid, &[], &rest, &Curve::rising(price), 0.0, price);
                            guess = next.price;
                            let Act::Buy(kind) = next.act else { break };
                            (kind, Box::new(move |x| next.ahead.worth(x)))
                        }
                        _ => {
                            let even = p.break_even(&grid, guess);
                            guess = even.price;
                            let on = match rest {
                                Rest::Price(_) => even.price < g,
                                _ => ahead.now < now && even.kind.is_some(),
                            };
                            if !on {
                                break;
                            }
                            (even.kind.unwrap(), Box::new(move |x| x * even.at))
                        }
                    };
                    // what the curve makes of a gain, less its mean, is luck
                    let value = |x: f64| ahead.worth(x);
                    let mean = p.after(&grid, kind, &*worth, &value) - p.cost(&grid, kind, &*worth);
                    let (gems, n, gold) = p.until_better(&grid, kind, &*worth, &mut rng);
                    let next = p.grid(&gems);
                    net += now - rest.at(next.ln_cp) - gold;
                    luck += value(100.0 * (next.ln_cp - grid.ln_cp)) - gold - n as f64 * mean;
                    count += n;
                    grid = next;
                }
                (net, net - luck, count as f64)
            };
            let all: Vec<_> = (0..plays).into_par_iter().map(play).collect();
            let net = mean_of(all.iter().map(|x| x.0));
            let less = mean_of(all.iter().map(|x| x.1));
            let luck = mean_of(all.iter().map(|x| x.0 - x.1));
            println!(
                "  {name}: saves {:.0} +- {:.0}, with luck taken out {:.0} +- {:.0}, z of the luck {:.2}, {:.0} gems, {:?}",
                net.0,
                net.1,
                less.0,
                less.1,
                luck.0 / luck.1,
                mean_of(all.iter().map(|x| x.2)).0,
                t.elapsed()
            );
        }
    }
}

fn main() {
    let cores = std::thread::available_parallelism().unwrap().get() - 2;
    rayon::ThreadPoolBuilder::new()
        .num_threads(cores)
        .build_global()
        .unwrap();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let want: Vec<f64> = args[2..].iter().map(|x| x.parse().unwrap()).collect();
    let mut who: Vec<Who> = (Account::read().iter())
        .filter(|a| !a.held && (want.is_empty() || want.contains(&a.character.cp.round())))
        .map(|a| {
            let (wearer, cores, gems) = worn(&a.character);
            Who {
                cp: a.character.cp,
                wearer,
                cores,
                gems,
            }
        })
        .collect();
    let every = who.len();
    who.retain(|w| w.cores.iter().any(|c| *c != Core::NONE));
    println!(
        "{} accounts, {} more without a core",
        who.len(),
        every - who.len()
    );
    let (plays, t) = (args[1].parse().unwrap(), Instant::now());
    match &*args[0] {
        "prices" => prices_mode(&who, plays),
        "stock" => stock(&who, plays),
        "time" => time(&who),
        _ => rules(&who, plays),
    }
    println!("{:?}", t.elapsed());
}
