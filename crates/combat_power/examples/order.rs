//! In which order (research/combat-power-gate/README.md, "In which order"). `PRICES`, `EVERY`, `FIRST`, `CP`, `NEED`,
//! `GROWN` (how far infused), `OWNED` (parts of "enough"), `CORES=1` (only infusion cores owned).
//! `order played <runs file> <plays>`: what orders really cost on the same luck, `TRY=r,tga,htga`: r as `gate::Rule` has it,
//! else fixed: g gems, t relic and seal, a accessories, h honing on owned stones. `LUCK=1` other luck.
//! `order made <cases> <plays>`: the same on made-up players.
//! `order behave <runs file>`: how each system behaves at its start, middle and end.
//! `order planned <runs file>`: what orders of gems and single slots cost by the plans, nothing owned.
//! `order measure <runs file>`: how much CP each system gives and how uncertain that is, by the price of 1% CP.
use hf_cp::accounts::Account;
use hf_cp::astrogems::Core;
use hf_cp::astrogems::buy;
use hf_cp::astrogems::run::{Buyer, Own};
use hf_cp::astrogems::ways::Book;
use hf_cp::character::Character;
use hf_cp::gate::*;
use hf_cp::luck::Luck;
use hf_cp::measure;
use hf_cp::order::Part;
use hf_cp::system::{HONED, Market, Stock};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde_json::{Value, json};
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
                        None => runs.over(&now),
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

/// How each system behaves at its start, middle and end, all else as the accounts have it: gold for the first % CP, how far
/// that % varies (standard deviation), and how many times as much comes at twice the price.
fn behave(file: &str) {
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let (market, gems) = (Market::korea(), Runs::read(file));
    let mut by: Vec<(String, Part, f64)> = vec![];
    let mut add = |name: String, part: Part, own: f64| by.push((name, part, own));
    for (i, a) in accounts.iter().enumerate().step_by(4) {
        let mut rng = StdRng::seed_from_u64(i as u64);
        for (at, level, infusing) in [("start", 4, 1e4), ("middle", 13, 1e6), ("end", 21, 6e6)] {
            let mut c = a.character.clone();
            PIECES.iter().for_each(|p| c.hone(p, level));
            let c = infused(&c, &market, infusing, &mut rng);
            for part in [0.0, 1.0] {
                let stock = owned(a, part);
                let own = ["bought", "owned"][part as usize];
                let mut all = slots(&c, &market, true);
                for (treasure, name) in [(true, "relic, seal"), (false, "accessories")] {
                    add(
                        format!("{name} {at} {own}"),
                        measure::infused(&mut all, treasure, &stock, &market),
                        part,
                    );
                }
                let sure = Sure::new(&c, &market, &stock, 4, 12.0);
                let gives = measure::sure(&sure);
                match part {
                    0.0 => add(
                        format!("honing, purchases {at} {own}"),
                        Part {
                            luck: vec![0.0; gives.len()],
                            gain: gives,
                        },
                        part,
                    ),
                    _ => add(
                        format!("honing on owned stones {at} {own}"),
                        measure::honed(&sure, &gives, &c, &market, &stock),
                        part,
                    ),
                }
            }
        }
    }
    // by how much of the best grid is there
    for a in accounts.iter() {
        if let Some(runs) = gems
            .get(&(a.character.cp.round() as i64))
            .filter(|r| !r.by.is_empty())
        {
            let at = match a.character.cp {
                x if x < 3000.0 => "start",
                x if x < 7000.0 => "middle",
                _ => "end",
            };
            add(format!("astrogems {at} bought"), measure::gems(runs), 0.0);
        }
    }
    let mut names: Vec<String> = by.iter().map(|x| x.0.clone()).collect();
    names.sort();
    names.dedup();
    println!(
        "{:44} {:>10} {:>8} {:>8}",
        "", "first 1%", "varies", "at twice"
    );
    for name in names {
        let all = by.iter().filter(|x| x.0 == name).filter_map(|(_, p, _)| {
            let k = p.gain.iter().position(|g| *g >= 1.0)?;
            // with luck at the most it has, for what is owned gives no more at any price
            Some([
                measure::price(k),
                p.luck[k].sqrt(),
                p.gain[(k + 4).min(p.gain.len() - 1)] / p.gain[k],
            ])
        });
        let all: Vec<[f64; 3]> = all.collect();
        let median = |i: usize| {
            let mut v: Vec<f64> = all.iter().map(|x| x[i]).collect();
            v.sort_by(f64::total_cmp);
            v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
        };
        println!(
            "{name:44} {:>9.0}k {:>7.2}% {:>8.2} n {}",
            median(0) / 1e3,
            median(1),
            median(2),
            all.len()
        );
    }
}

/// One player, a market, what is owned, runs of gems, and % CP needed.
struct Case {
    c: Character,
    market: Market,
    stock: Stock,
    runs: Runs,
    need: f64,
}

impl Case {
    /// By order tried (`TRY`), the plan's figure and the scores of the same plays; what the rule would begin with.
    fn compare(&self, tried: &[&str], case: u64, plays: u64) -> Value {
        let (c, market, stock, runs, need) =
            (&self.c, &self.market, &self.stock, &self.runs, self.need);
        let of = |c| match c {
            'h' => Turn::Honing,
            'g' => Turn::Gems,
            't' => Turn::Slots(true),
            _ => Turn::Slots(false),
        };
        let sure = Sure::new(c, market, stock, 6, need).tabled(c, market, stock, 6);
        let with = (&sure, runs, market, stock);
        let mut own = slots(c, market, true);
        let (mut first, mut seconds, mut rows) = (vec![], vec![], vec![]);
        for o in tried {
            let t = Instant::now();
            let rule = match *o {
                "r" => Rule::new(c, &mut own, with),
                o => Rule::fixed(&o.chars().map(of).collect::<Vec<_>>(), stock),
            };
            if *o == "r" {
                first = rule.order(&rule.turns(), need);
            }
            let planned = rule.gold(need, &mut own, with);
            let one = |k| {
                let luck = &mut Luck::new(case, k);
                play(c, &rule, &mut own, with, need, (6, Within::Groups), luck).score
            };
            rows.push((planned.round(), (0..plays).map(one).collect::<Vec<f64>>()));
            seconds.push(t.elapsed().as_secs_f64());
        }
        let name = |t: &Turn| match t {
            Turn::Honing => 'h',
            Turn::Gems => 'g',
            Turn::Slots(true) => 't',
            Turn::Slots(false) => 'a',
        };
        json!({"cp": c.cp.round(), "need": need, "tried": tried, "rows": rows, "first": first.iter().map(name).collect::<String>(), "seconds": seconds})
    }
}

/// What orders of whole categories really cost on the same luck.
fn played(file: &str, plays: u64) {
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let gems = Runs::read(file);
    let tried = std::env::var("TRY").unwrap_or("r,tga,htga".into());
    let tried: Vec<&str> = tried.split(',').collect();
    let other = (list("LUCK", &[0.0])[0] as u64) << 40;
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
        let market = Market::korea();
        let c = match g {
            0.0 => accounts[a].character.clone(),
            g => infused(
                &accounts[a].character,
                &market,
                g,
                &mut StdRng::seed_from_u64(a as u64),
            ),
        };
        let stock = owned(&accounts[a], size);
        let cp = accounts[a].character.cp.round();
        let runs = gems.get(&(cp as i64)).cloned().unwrap_or_default();
        let case = Case {
            c,
            market,
            stock,
            runs,
            need,
        };
        let mut row = case.compare(&tried, other | (number as u64) << 8 | need as u64, plays);
        (row["cp"], row["grown"], row["owned"]) = (json!(cp), json!(g), json!(size));
        let _lock = out.lock().unwrap();
        println!("{row}");
    });
}

/// The same on made-up players: every system as far as it happens to be, whatever the others, any stock of every input,
/// owned gems that are free to cut or not, prices up to 6 times as high or low. `made <cases> <plays>`, `LUCK` for others.
fn made(cases: usize, plays: u64) {
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let tried = std::env::var("TRY").unwrap_or("r,htga".into());
    let tried: Vec<&str> = tried.split(',').collect();
    let seed = (list("LUCK", &[0.0])[0] as u64 + 1) << 40;
    let book = Book::read(concat!(
        env!("HF_ROOT"),
        "/research/combat-power-gate/results/ways.bin"
    ));
    let (first, every) = (
        list("FIRST", &[0.0])[0] as usize,
        list("EVERY", &[1.0])[0] as usize,
    );
    let runs_each = list("RUNS", &[32.0])[0] as u64;
    let out = Mutex::new(());
    work(cases.div_ceil(every), |i| {
        let number = (first + i * every) as u64;
        let t = Instant::now();
        let rng = &mut StdRng::seed_from_u64(seed | number);
        let base = &accounts[rng.random_range(0..accounts.len())];
        let role = base.character.role();
        let alike: Vec<&Account> = accounts
            .iter()
            .filter(|a| a.character.role() == role)
            .collect();
        let market = Market::korea().shuffled(rng, 6.0);
        let mut c = base.character.clone();
        c.wear_grid(&alike[rng.random_range(0..alike.len())].character);
        let level = rng.random_range(4.0..10.0);
        let mut near = |_: &usize| (level + rng.random_range(-1.0..=1.0f64)).round() as usize;
        let worn = c.damage_gems.iter().chain(&c.cooldown_gems);
        c.wear_gems(worn.map(&mut near).collect());
        let far = rng.random_range(0.0..24.0f64);
        for p in PIECES {
            c.hone(
                p,
                (far + rng.random_range(-3.0..3.0)).round().clamp(0.0, 25.0) as usize,
            );
        }
        // from first-day characters on, so that many a slot is empty
        let infusing = 10f64.powf(rng.random_range(4.0..7.0));
        c = infused(&c, &market, infusing, rng);
        // a tenth to ten times the account's "enough", or none
        let unit = base
            .stocks
            .iter()
            .find(|s| s.name == "enough")
            .unwrap()
            .stock();
        let none = rng.random_bool(0.15);
        let stock = Stock(unit.0.map(|x| {
            let part = 10f64.powf(rng.random_range(-1.0..=1.0));
            if none || rng.random_bool(0.2) {
                0.0
            } else {
                x * part
            }
        }));
        let mut gems = Own::default();
        if rng.random_bool(0.75) {
            let free = [0.0, 0.5][rng.random_range(0..2)];
            for _ in 0..3f64.powf(rng.random_range(1.0..4.4)) as usize {
                // 1 epic to 2.5 rares to 6 uncommons
                let rarity = [0, 1, 1, 1, 2, 2, 2, 2, 2, 2][rng.random_range(0..10)];
                let kinds = if rng.random_bool(free) {
                    &mut gems.free
                } else {
                    &mut gems.gold
                };
                kinds[rng.random_range(0..2)][rng.random_range(0..3)][rarity] += 1;
            }
        }
        let need = (2f64.powf(rng.random_range(-1.0..3.5)) * 50.0).round() / 50.0;
        let (wearer, cores, worn) = buy::worn(&c);
        let mut runs = Runs::default();
        if cores.iter().any(|c| *c != Core::NONE) {
            let buyer = Buyer::new(&wearer, cores, &worn, buy::prices(&market), &book);
            let all = buyer.played(&worn, gems, 4e6, (runs_each, runs_each), seed | number);
            runs.by = (all.into_iter())
                .map(|[plan, play]| Played::new(plan, play))
                .collect();
        }
        let making = t.elapsed().as_secs_f64();
        let count = |k: &[[[usize; 3]; 3]; 2]| k.iter().flatten().flatten().sum::<usize>();
        let about = json!({"honing": far, "infusing": infusing, "stock": stock.0, "enough": unit.0, "gems": [count(&gems.gold), count(&gems.free)], "making": making});
        let case = Case {
            c,
            market,
            stock,
            runs,
            need,
        };
        let mut row = case.compare(&tried, seed | number << 8, plays);
        (row["n"], row["made"]) = (json!(number), about);
        let _lock = out.lock().unwrap();
        println!("{row}");
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &*args[0] {
        "played" => played(&args[1], args[2].parse().unwrap()),
        "behave" => behave(&args[1]),
        "made" => made(args[1].parse().unwrap(), args[2].parse().unwrap()),
        "planned" => planned(&args[1]),
        "measure" => measure(&args[1]),
        _ => panic!(),
    }
}
