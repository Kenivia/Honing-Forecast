//! Everything together on the test accounts that are not held out (research/combat-power-gate/README.md).
//! `gate runs <plays> <most>`: plays buying astrogems up to a price, for all else to use: json lines on stdout.
//! `gate orders <runs file> <rounds> <plays>`: gold to pay by % CP needed, with systems left out in other orders, and really played.
//! Threads: `THREADS`, all by default. Each job has one thread of its own, the longest first.
use hf_cp::accounts::Account;
use hf_cp::astrogems::Core;
use hf_cp::astrogems::buy::{self, Kind, Place, Stretch, worn};
use hf_cp::gate::*;
use hf_cp::system::Market;
use rand::SeedableRng;
use rand::rngs::StdRng;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// Runs jobs on threads of their own, in order; each has its own pool of one, so that nothing waits on another.
fn work(count: usize, job: impl Fn(usize) + Sync) {
    let all = std::thread::available_parallelism().unwrap().get();
    let threads = std::env::var("THREADS").map_or(all, |x| x.parse().unwrap());
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(1);
                pool.build().unwrap().install(|| {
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

fn accounts() -> Vec<Account> {
    let some: Option<Vec<f64>> = std::env::var("CP")
        .ok()
        .map(|x| x.split(',').map(|x| x.parse().unwrap()).collect());
    (Account::read().into_iter())
        .filter(|a| !a.held)
        .filter(|a| (some.as_ref()).is_none_or(|s| s.contains(&a.character.cp.round())))
        .collect()
}

fn runs(plays: usize, most: f64) {
    let accounts = accounts();
    let prices = buy::prices(&Market::korea());
    let places: Vec<_> = (accounts.iter())
        .map(|a| worn(&a.character))
        .collect::<Vec<_>>();
    let mut jobs: Vec<(usize, usize)> = (0..plays)
        .flat_map(|s| (0..accounts.len()).map(move |a| (a, s)))
        .filter(|(a, _)| places[*a].1.iter().any(|c| *c != Core::NONE))
        .collect();
    // these two take 8 times as long as any other; else weak grids buy most
    let slow = |a: usize| ![1979.0, 3072.0].contains(&accounts[a].character.cp.round());
    let cp = |a: usize| accounts[a].character.cp;
    jobs.sort_by(|a, b| (slow(a.0).cmp(&slow(b.0))).then(cp(a.0).total_cmp(&cp(b.0))));
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, seed) = jobs[i];
        let (wearer, cores, gems) = &places[a];
        let place = Place {
            wearer,
            cores: *cores,
            prices,
            seen: |g| g,
            keep: 4,
            near: true,
        };
        let t = Instant::now();
        let start = place.grid(gems);
        let run = place.run(&start, most, 1000 * a as u64 + seed as u64);
        let run: Vec<_> = (run.iter())
            .map(|s| json!([s.price, s.from, s.gain, s.gems, s.gold]))
            .collect();
        let _lock = out.lock().unwrap();
        let cp = accounts[a].character.cp;
        println!(
            "{}",
            json!({"cp": cp, "seed": seed, "most": most, "seconds": t.elapsed().as_secs_f64(), "run": run})
        );
    });
}

/// by CP
fn read(file: &str) -> Vec<(f64, Vec<Stretch>)> {
    let kind = Kind {
        side: 0,
        base: 0,
        rarity: 0,
    };
    let text = std::fs::read_to_string(file).unwrap();
    (text.lines())
        .map(|l| {
            let v: Value = serde_json::from_str(l).unwrap();
            let run = v["run"].as_array().unwrap().iter().map(|s| {
                let x = |i: usize| s[i].as_f64().unwrap();
                Stretch {
                    kind,
                    price: x(0),
                    from: x(1),
                    gain: x(2),
                    gems: x(3) as usize,
                    gold: x(4),
                }
            });
            (v["cp"].as_f64().unwrap(), run.collect())
        })
        .collect()
}

const AT: [f64; 7] = [0.5, 1.0, 2.0, 3.0, 4.0, 6.0, 8.0];
/// stocks looked at
const STOCKS: [&str; 5] = ["nothing", "western", "western rich", "double", "lopsided"];

fn orders(file: &str, rounds: usize, plays: usize) {
    use Turn::*;
    let accounts = accounts();
    let market = Market::korea();
    let gems = read(file);
    // as they are, and infused up to a price
    let grown = [0.0, 1e6, 3e6];
    let mut jobs: Vec<(usize, usize, usize)> = (0..grown.len())
        .flat_map(|g| {
            (0..accounts.len()).flat_map(move |a| (0..STOCKS.len()).map(move |s| (g, a, s)))
        })
        .collect();
    if let Ok(x) = std::env::var("JOBS") {
        jobs.truncate(x.parse().unwrap());
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (g, a, s) = jobs[i];
        let account = &accounts[a];
        let t = Instant::now();
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = match grown[g] {
            0.0 => account.character.clone(),
            price => infused(&account.character, &market, price, &mut rng),
        };
        let own = account.stocks.iter().find(|x| x.name == STOCKS[s]).unwrap();
        let stock = own.stock();
        let sure = Sure::new(&c, &market, &stock, rounds);
        let mine = (gems.iter()).filter(|g| (g.0 - account.character.cp).abs() < 1e-6);
        let runs = Runs(mine.map(|g| g.1.clone()).collect());
        let mut with = slots(&c, &market, &stock, true);
        let mut without = slots(&c, &market, &stock, false);
        let slot = |x: &[usize]| x.iter().map(|i| Slot(*i)).collect::<Vec<Turn>>();
        let (treasures, others) = (slot(&[0, 1]), slot(&[2, 3, 4, 5, 6, 7]));
        let every = [treasures.clone(), others.clone()].concat();
        let turned: Vec<Turn> = every.iter().rev().copied().collect();
        let mut all: Vec<(&str, Need)> = vec![
            ("sure", sure.need.clone()),
            ("blind", sure.blind.clone()),
            ("sure bound", sure.bound.clone()),
            ("bound", bound(&sure, &mut with, &runs)),
        ];
        let first = [vec![Gems], every.clone()].concat();
        let best = curves(&first, &sure.need, &mut with, &runs);
        all.push(("gems first", best[0].clone()));
        all.push(("no gems", best[1].clone()));
        let mut on = |name, order: &[Turn], with: &mut Vec<_>| {
            let n = curves(order, &sure.need, with, &runs).swap_remove(0);
            all.push((name, n));
        };
        on(
            "gems last",
            &[every.clone(), vec![Gems]].concat(),
            &mut with,
        );
        on(
            "gems between",
            &[treasures.clone(), vec![Gems], others.clone()].concat(),
            &mut with,
        );
        on("slots turned", &[vec![Gems], turned].concat(), &mut with);
        on(
            "no accessories",
            &[vec![Gems], treasures].concat(),
            &mut with,
        );
        on("no treasures", &[vec![Gems], others].concat(), &mut with);
        on("no infusion", &[Gems], &mut with);
        on("no scrolls", &first, &mut without);
        let values: serde_json::Map<String, Value> = (all.iter())
            .map(|(k, n)| (k.to_string(), json!(AT.map(|x| n.at(x).round()))))
            .collect();
        let planned = t.elapsed().as_secs_f64();
        // gold really paid: mean and its standard error
        let paid: Vec<_> = [1.0, 4.0]
            .iter()
            .map(|&need| {
                let one = |_| {
                    play(
                        &c, &market, &stock, &first, &best, &sure, &mut with, &runs, need, &mut rng,
                    )
                };
                let v: Vec<f64> = (0..plays).map(one).collect();
                let n = v.len() as f64;
                let m = v.iter().sum::<f64>() / n;
                let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
                json!([need, best[0].at(need), m, (var / (n - 1.0)).sqrt()])
            })
            .collect();
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": account.character.cp, "grown": grown[g], "grown cp": c.cp, "role": format!("{:?}", c.role()),
                "stock": STOCKS[s], "at": AT, "gold": values, "played": paid, "gems": !runs.0.is_empty(),
                "planned": planned, "seconds": t.elapsed().as_secs_f64()})
        );
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    match &*args[0] {
        "runs" => runs(args[1].parse().unwrap(), args[2].parse().unwrap()),
        _ => orders(&args[1], args[2].parse().unwrap(), args[3].parse().unwrap()),
    }
    eprintln!("{:.0?}", t.elapsed());
}
