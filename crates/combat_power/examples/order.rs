//! In which order (research/combat-power-gate/README.md, "In which order"): g gems, t relic and seal, a accessories, * as
//! the plan says; h honing first while owned stones last if a few plays say so, H in any case. `PRICES`, `EVERY`, `FIRST`,
//! `CP`, `NEED`, `GROWN` (how far infused), `OWNED` (parts of "enough"), `CORES=1` (only infusion cores owned).
//! `order played <runs file> <plays>`: what orders really cost on the same luck, `TRY=tga,*,h*,Htga`; `LUCK=1` other luck;
//! `=gta` by a plan that doesn't know that honing is played by tables.
//! `order planned <runs file>`: what orders of gems and single slots cost by the plans, nothing owned.
//! `order measure <runs file>`: how much CP each system gives and how uncertain that is, by the price of 1% CP.
//! `order prices <runs file>`: what the first % CP cost by honing with the stock, and by infusion and gems, and how far
//! plays differ in what they leave to honing.
use hf_cp::accounts::Account;
use hf_cp::gate::*;
use hf_cp::luck::Luck;
use hf_cp::system::{HONED, Market, Stock};
use rand::SeedableRng;
use rand::rngs::StdRng;
use serde_json::json;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn work(count: usize, job: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    let threads: usize = std::env::var("THREADS").map_or(16, |t| t.parse().unwrap());
    std::thread::scope(|s| {
        for _ in 0..threads.min(count) {
            s.spawn(|| {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build();
                pool.unwrap().install(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= count {
                            return;
                        }
                        job(i);
                    }
                })
            });
        }
    });
}

fn list(name: &str, or: &[f64]) -> Vec<f64> {
    std::env::var(name).map_or(or.to_vec(), |x| {
        x.split(',').map(|x| x.parse().unwrap()).collect()
    })
}

/// a part of the account's "enough", or only of its infusion cores
fn owned(a: &Account, part: f64) -> Stock {
    let s = a.stocks.iter().find(|s| s.name == "enough").unwrap();
    let mut stock = s.stock().0.map(|x| x * part);
    if std::env::var("CORES").is_ok() {
        stock[..HONED].fill(0.0);
    }
    Stock(stock)
}

/// What the first % CP cost by sure upgrades with the stock, by infusion and gems, and by both.
fn prices(file: &str) {
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let (market, gems) = (Market::korea(), Runs::read(file));
    let mut jobs = vec![];
    for g in list("GROWN", &[0.0, 1e6, 3e6]) {
        for part in list("OWNED", &[0.3, 1.0, 3.0]) {
            jobs.extend((0..accounts.len()).map(|a| (a, g, part)));
        }
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, g, part) = jobs[i];
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = match g {
            0.0 => accounts[a].character.clone(),
            g => infused(&accounts[a].character, &market, g, &mut rng),
        };
        let stock = owned(&accounts[a], part);
        let runs = gems.get(&(accounts[a].character.cp.round() as i64));
        let runs = runs.cloned().unwrap_or_default();
        let sure = Sure::new(&c, &market, &stock, 6, 8.0);
        let mut own = slots(&c, &market, true);
        let both = plan(&ORDERS[0][1..], &sure, &mut own, &runs, &market, &stock).0;
        // nothing honed
        let mut none = sure.clone();
        none.need = sure.bought();
        let luck = plan(&ORDERS[0][1..], &none, &mut own, &runs, &market, &stock).0;
        let left = [1.0, 4.0, 8.0].map(|need| {
            let far = Sure::new(&c, &market, &stock, 6, need);
            let stages = plan(&ORDERS[0][1..], &far, &mut own, &runs, &market, &stock).1;
            let mut one = |k| {
                let luck = &mut Luck::new((i as u64) << 8 | need as u64, k);
                let kept = (0, Within::Never);
                play(
                    &c, &market, &stock, &stages, &far, &mut own, &runs, need, kept, luck,
                )
                .left
            };
            let mut all: Vec<f64> = (0..60).map(&mut one).collect();
            all.sort_by(f64::total_cmp);
            [3, 30, 56].map(|k| all[k])
        });
        let at =
            |n: &Need| -> Vec<f64> { (1..=32).map(|k| n.at(k as f64 * 0.25).round()).collect() };
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": accounts[a].character.cp.round(), "grown": g, "owned": part, "sure": at(&sure.need), "luck": at(&luck), "both": at(&both), "bought": at(&none.need), "left": left})
        );
    });
}

/// prices of 1% CP that systems are measured at
fn price(k: usize) -> f64 {
    5e4 * 1.25f64.powi(k as i32)
}
const PRICES: usize = 27;

/// What each system gives if 1% CP is worth so much: mean, variance and gold by price, by account; what sure upgrades cost.
fn measure(file: &str) {
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let (market, gems) = (Market::korea(), Runs::read(file));
    let mut jobs = vec![];
    for g in list("GROWN", &[0.0, 1e6, 3e6]) {
        jobs.extend((0..accounts.len()).map(|a| (a, g)));
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, g) = jobs[i];
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = match g {
            0.0 => accounts[a].character.clone(),
            g => infused(&accounts[a].character, &market, g, &mut rng),
        };
        let runs = gems.get(&(accounts[a].character.cp.round() as i64));
        let runs = runs.cloned().unwrap_or_default();
        let mut all: Vec<(String, Vec<[f64; 3]>)> = vec![];
        let far = 25.0;
        let of = |k: usize| {
            let after = Need(
                (0..Need::len(far))
                    .map(|i| price(k) * i as f64 * STEP)
                    .collect(),
                vec![],
            );
            let by = runs.by.iter().map(|r| {
                let on = r.left(0, &after, far).on;
                let then = |gained: f64| {
                    let x = (gained / STEP).min(on.len() as f64 - 1.001);
                    let line = on[x as usize] * (1.0 - x.fract()) + on[x as usize + 1] * x.fract();
                    line.min(after.at(far - gained))
                };
                let ends: Vec<(f64, f64)> = (r.plan.iter().chain(&r.play))
                    .map(|run| {
                        let (mut gold, mut gained) = (0.0, 0.0);
                        for s in run {
                            let mean: f64 = s.ways.iter().map(|w| w.0 * then(gained + w.1)).sum();
                            if s.gold + mean >= after.at(far - gained) {
                                break;
                            }
                            gold += s.gold;
                            gained += s.gain;
                        }
                        (gold, gained)
                    })
                    .collect();
                let n = ends.len() as f64;
                let gold = ends.iter().map(|e| e.0).sum::<f64>() / n;
                let gain = ends.iter().map(|e| e.1).sum::<f64>() / n;
                let var = ends.iter().map(|e| (e.1 - gain).powi(2)).sum::<f64>() / n;
                [gain, var, gold]
            });
            let saved = |x: &[f64; 3]| price(k) * x[0] - x[2];
            by.max_by(|a, b| saved(a).total_cmp(&saved(b))).unwrap()
        };
        if !runs.by.is_empty() {
            all.push(("gems".into(), (0..PRICES).map(of).collect()));
        }
        for mut s in slots(&c, &market, true) {
            let by = (0..PRICES).map(|k| {
                let worth = s.chain.worth.clone();
                for (stop, worth) in s.chain.stop.iter_mut().zip(&worth) {
                    stop.iter_mut()
                        .zip(worth)
                        .for_each(|(s, w)| *s = price(k) * w);
                }
                let x = s
                    .chain
                    .solve(hf_cp::infusion::Keep::Now)
                    .stats(s.phase, 0, s.set);
                [x.worth, x.square - x.worth.powi(2), x.gold]
            });
            let by: Vec<[f64; 3]> = by.collect();
            all.push((s.name.into(), by));
        }
        let sure = Sure::new(&c, &market, &Stock::default(), 0, 12.0);
        let alone: Vec<f64> = (0..=240)
            .map(|i| sure.need.at(i as f64 * 0.05).round())
            .collect();
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": accounts[a].character.cp.round(), "grown": g, "prices": (0..PRICES).map(price).collect::<Vec<_>>(), "systems": all, "sure": alone})
        );
    });
}

/// What orders of single slots and gems come to by the plans, nothing owned. An order: g gems, r relic, s seal, n necklace,
/// e f earrings, i j rings, b bracelet; `TRY=grsneijfb,..`.
fn planned(file: &str) {
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let (market, gems) = (Market::korea(), Runs::read(file));
    let tried = std::env::var("TRY").unwrap();
    let tried: Vec<&str> = tried.split(',').collect();
    let mut jobs = vec![];
    for g in list("GROWN", &[0.0, 1e6, 3e6]) {
        jobs.extend((0..accounts.len()).map(|a| (a, g)));
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, g) = jobs[i];
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = match g {
            0.0 => accounts[a].character.clone(),
            g => infused(&accounts[a].character, &market, g, &mut rng),
        };
        let runs = gems.get(&(accounts[a].character.cp.round() as i64));
        let runs = runs.cloned().unwrap_or_default();
        let sure = Sure::new(&c, &market, &Stock::default(), 0, 8.0);
        let mut own = slots(&c, &market, true);
        // orders share their ends
        let mut seen: std::collections::HashMap<String, Need> = Default::default();
        let gold: Vec<Vec<f64>> = (tried.iter())
            .map(|o| {
                let mut now = sure.need.clone();
                let mut done = String::new();
                for x in o.chars().rev() {
                    done.insert(0, x);
                    if let Some(n) = seen.get(&done) {
                        now = n.clone();
                        continue;
                    }
                    now = match "rsnefijb".find(x) {
                        Some(k) => own[k].over(&now),
                        None => runs.bought(&now),
                    };
                    seen.insert(done.clone(), now.clone());
                }
                [1.0, 2.0, 4.0, 8.0].map(|x| now.at(x).round()).to_vec()
            })
            .collect();
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": accounts[a].character.cp.round(), "grown": g, "gems": !runs.by.is_empty(), "tried": tried, "gold": gold})
        );
    });
}

/// What orders of whole categories really cost on the same luck.
fn played(file: &str, plays: u64) {
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let (market, gems) = (Market::korea(), Runs::read(file));
    let tried = std::env::var("TRY").unwrap_or("gta,tga,htga".into());
    let tried: Vec<&str> = tried.split(',').collect();
    let other = (list("LUCK", &[0.0])[0] as u64) << 40;
    let of = |c| match c {
        'h' | 'H' => Turn::Honing,
        'g' => Turn::Gems,
        't' => Turn::Slots(true),
        _ => Turn::Slots(false),
    };
    let some = list("CP", &[]);
    let mut jobs = vec![];
    for need in list("NEED", &[8.0, 4.0, 1.0]) {
        for g in list("GROWN", &[0.0, 1e6, 3e6]) {
            for size in list("OWNED", &[0.0]) {
                jobs.extend((0..accounts.len()).map(|a| (a, g, size, need)));
            }
        }
    }
    let jobs: Vec<_> = (jobs.into_iter().enumerate())
        .filter(|j| some.is_empty() || some.contains(&accounts[j.1.0].character.cp.round()))
        .skip(list("FIRST", &[0.0])[0] as usize)
        .step_by(list("EVERY", &[1.0])[0] as usize)
        .collect();
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (number, (a, g, size, need)) = jobs[i];
        let t = Instant::now();
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = match g {
            0.0 => accounts[a].character.clone(),
            g => infused(&accounts[a].character, &market, g, &mut rng),
        };
        let stock = owned(&accounts[a], size);
        let runs = gems.get(&(accounts[a].character.cp.round() as i64));
        let runs = runs.cloned().unwrap_or_default();
        let sure = Sure::new(&c, &market, &stock, 6, need);
        let tabled = sure.clone().tabled(&c, &market, &stock, 6);
        let mut own = slots(&c, &market, true);
        let rows: Vec<(f64, Vec<f64>)> = (tried.iter())
            .map(|o| {
                let (sure, o) = match o.strip_prefix('=') {
                    Some(o) => (&sure, o),
                    None => (&tabled, *o),
                };
                let order: Vec<Turn> = o.chars().filter(|x| *x != '*').map(of).collect();
                let all = match o.ends_with('*') {
                    true => plans(sure, &mut own, &runs, &market, &stock),
                    false => vec![plan(&order, sure, &mut own, &runs, &market, &stock)],
                };
                let again = (6, Within::Groups);
                let (planned, stages) = match &o[..1] {
                    "H" => (all[0].0.at(need), &all[0].1[..]),
                    first => {
                        let by = if first == "h" {
                            again
                        } else {
                            (6, Within::Never)
                        };
                        chosen(&c, &market, &stock, &all, sure, &mut own, &runs, need, by)
                    }
                };
                let mut one = |k| {
                    let luck = &mut Luck::new(other | (number as u64) << 8 | need as u64, k);
                    let p = play(
                        &c, &market, &stock, stages, sure, &mut own, &runs, need, again, luck,
                    );
                    p.score
                };
                (planned.round(), (0..plays).map(&mut one).collect())
            })
            .collect();
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": accounts[a].character.cp.round(), "grown": g, "owned": size, "need": need, "tried": tried, "rows": rows,
                "seconds": t.elapsed().as_secs_f64()})
        );
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &*args[0] {
        "played" => played(&args[1], args[2].parse().unwrap()),
        "planned" => planned(&args[1]),
        "measure" => measure(&args[1]),
        "prices" => prices(&args[1]),
        _ => panic!(),
    }
}
