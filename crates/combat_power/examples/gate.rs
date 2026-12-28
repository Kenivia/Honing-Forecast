//! Everything together on the test accounts that are not held out (research/combat-power-gate/README.md).
//! `gate runs <plays> <most>`: plays buying astrogems up to a price, for all else to use: json lines on stdout; half are
//! planned by, half played; `FROM=256` adds to those there are. `gate caps` adds the most that gems can save: append it to the same file.
//! `gate least` adds the least that gains by gems cost, a curve for each of `TARGETS`: append it too.
//! `gate coins <runs file> <parts> <plays>`: growth coins split by the rule and in every way of so many parts.
//! `gate stocks <runs file> <rounds> <plays>`: over a wide range of owned stock, what is really paid with it counted
//! and with it ignored, and a bound under both. `EVERY=20` takes every 20th case from `FIRST` on,
//! `ONLY=2,3` some stocks of `sweep`, `GROWN=1e6` one way of infusing.
//! Threads: `THREADS`, all by default. Each job has one thread of its own, the longest first.
use hf_cp::accounts::Account;
use hf_cp::astrogems::buy::{self, worn};
use hf_cp::astrogems::least;
use hf_cp::astrogems::run::{ASKED, Buyer, Stretch};
use hf_cp::astrogems::ways::Book;
use hf_cp::astrogems::{Core, Gem, Wearer};
use hf_cp::bound::Bounds;
use hf_cp::gate::*;
use hf_cp::luck::Luck;
use hf_cp::system::{ACCESSORY_CORE, Amounts, HONED, Market, Stock};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde_json::json;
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

type Worn = (Wearer, [Core; 6], [Vec<Gem>; 2]);

/// accounts with a core, and who buys gems for each
fn with_buyers<T>(then: impl FnOnce(&[(Account, Worn)], &[Buyer]) -> T) -> T {
    let book = Book::read(concat!(
        env!("HF_ROOT"),
        "/research/combat-power-gate/results/ways.bin"
    ));
    let prices = buy::prices(&Market::korea());
    let all = accounts().into_iter().map(|a| {
        let worn = worn(&a.character);
        (a, worn)
    });
    let all: Vec<_> = all
        .filter(|a| a.1.1.iter().any(|c| *c != Core::NONE))
        .collect();
    let buyers: Vec<Buyer> = (all.par_iter())
        .map(|(_, (wearer, cores, gems))| Buyer::new(wearer, *cores, gems, prices, &book))
        .collect();
    then(&all, &buyers)
}

fn runs(plays: usize, most: f64) {
    let from: usize = std::env::var("FROM").map_or(0, |x| x.parse().unwrap());
    with_buyers(|all, buyers| {
        let out = Mutex::new(());
        work(all.len() * plays, |i| {
            let (a, seed) = (i % all.len(), from + i / all.len());
            let t = Instant::now();
            let luck = 1_000_000 * key(all[a].0.character.cp) as u64 + seed as u64;
            let mut run = buyers[a].run(&all[a].1.2, most, luck, &ASKED);
            // no target is that far
            run.retain(|s| s.from < GEMS_FAR);
            let short = |x: f64, by: f64| (x * by).round() / by;
            let of = |s: &Stretch| {
                let of = |w: &(f64, f64)| [short(w.0, 1e6), short(w.1, 1e5)];
                let few = s.merged();
                let ways: Vec<_> = few.ways.iter().map(of).collect();
                let luck: Vec<f64> = s.luck().iter().map(|x| short(*x, 1.0)).collect();
                let gold = [
                    short(s.price, 1.0),
                    s.from,
                    s.gain,
                    short(s.gems, 1e3),
                    short(s.gold, 1.0),
                ];
                json!([gold, few.came, ways, luck])
            };
            let run: Vec<_> = run.iter().map(of).collect();
            let _lock = out.lock().unwrap();
            println!(
                "{}",
                json!({"cp": all[a].0.character.cp, "seed": seed, "seconds": t.elapsed().as_secs_f64(), "run": run})
            );
        });
    });
}

/// The most that gems can save, for sure, by price of CP.
fn caps() {
    with_buyers(|all, buyers| {
        let out = Mutex::new(());
        let count = buyers[0].caps.len();
        work(all.len() * count, |i| {
            let (a, k) = (i / count, i % count);
            let cap = &buyers[a].caps[k];
            let most = cap.certain(&all[a].1.2, &buyers[a].prices, buyers[a].book);
            let _lock = out.lock().unwrap();
            println!(
                "{}",
                json!({"cp": all[a].0.character.cp, "most": [[cap.g, most]]})
            );
        });
    });
}

/// The least that gains by gems cost, for sure: a curve for each of some gains, a line each.
fn least_curves() {
    let book = Book::read(concat!(
        env!("HF_ROOT"),
        "/research/combat-power-gate/results/ways.bin"
    ));
    let prices = buy::prices(&Market::korea());
    let gains: Vec<f64> = (0..=(LEAST_FAR / LEAST) as usize)
        .map(|i| i as f64 * LEAST)
        .collect();
    let all = accounts();
    let out = Mutex::new(());
    work(all.len() * TARGETS.len(), |i| {
        let (c, target) = (
            &all[i / TARGETS.len()].character,
            TARGETS[i % TARGETS.len()],
        );
        let (wearer, cores, gems) = worn(c);
        if cores.iter().all(|c| *c == Core::NONE) {
            return;
        }
        let t = Instant::now();
        let curve = &least::curves((&wearer, &cores, &gems), prices, &book, &[target], &gains)[0];
        let curve: Vec<f64> = curve.iter().map(|x| x.floor()).collect();
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": c.cp, "at": target, "seconds": t.elapsed().as_secs_f64(), "least": [curve]})
        );
    });
}

/// % CP that prices are made for, longest first, and how far their curves go
const TARGETS: [f64; 10] = [8.0, 6.0, 4.5, 3.5, 2.5, 1.75, 1.25, 0.8, 0.5, 0.25];
const LEAST_FAR: f64 = 8.5;

fn key(cp: f64) -> i64 {
    cp.round() as i64
}

/// Stocks to sweep: the account's own "enough" (two more levels on three pieces, 300 cores of each kind) by a
/// size and a shape, and its two real ones.
fn sweep(a: &Account, seed: u64) -> Vec<(String, f64, Stock)> {
    let named = |n: &str| a.stocks.iter().find(|s| s.name == n).unwrap().stock();
    let unit = named("enough");
    let mut rng = StdRng::seed_from_u64(seed);
    let mut all = vec![("nothing".to_string(), 0.0, Stock::default())];
    for size in [0.3, 1.0, 3.0, 10.0, 30.0] {
        let mut add = |shape: &str, by: &mut dyn FnMut(usize) -> f64| {
            let amounts = std::array::from_fn(|m| unit.0[m] * size * by(m));
            all.push((shape.to_string(), size, Stock(amounts)));
        };
        add("balanced", &mut |_| 1.0);
        add("honing only", &mut |m| (m < ACCESSORY_CORE) as u8 as f64);
        add("cores only", &mut |m| (m >= ACCESSORY_CORE) as u8 as f64);
        add("lopsided", &mut |_| {
            10f64.powf(rng.random_range(-1.0..=1.0))
        });
    }
    all.push(("western".into(), 1.0, named("western")));
    all.push(("western rich".into(), 1.0, named("western rich")));
    all
}

/// everything planned for one stock
struct Planned {
    sure: Sure,
    rule: Rule,
}

fn stocks(file: &str, rounds: usize, plays: usize) {
    let accounts = accounts();
    let market = Market::korea();
    // the same characters and stocks whichever accounts are picked
    let free: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let same = |a: &Account, b: &Account| a.character.cp == b.character.cp;
    let place: Vec<u64> = (accounts.iter())
        .map(|a| free.iter().position(|b| same(a, b)).unwrap() as u64)
        .collect();
    let gems = Runs::read(file);
    // infused as they are, and up to a price
    let grown = [0.0, 1e6, 3e6];
    let count = sweep(&accounts[0], 0).len();
    // numbered before some are picked, as the number is the luck
    let mut jobs: Vec<(usize, (usize, usize, usize))> = (0..count)
        .flat_map(|s| {
            (0..accounts.len()).flat_map(move |a| (0..grown.len()).map(move |g| (s, a, g)))
        })
        .enumerate()
        .collect();
    if let Ok(x) = std::env::var("ONLY") {
        let some: Vec<usize> = x.split(',').map(|x| x.parse().unwrap()).collect();
        jobs.retain(|j| some.contains(&j.1.0));
    }
    if let Ok(x) = std::env::var("GROWN") {
        let price: f64 = x.parse().unwrap();
        jobs.retain(|j| grown[j.1.2] == price);
    }
    if let Ok(x) = std::env::var("EVERY") {
        let first = std::env::var("FIRST").map_or(0, |x| x.parse().unwrap());
        jobs = (jobs.into_iter().skip(first))
            .step_by(x.parse().unwrap())
            .collect();
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (number, (s, a, g)) = jobs[i];
        let account = &accounts[a];
        let t = Instant::now();
        let c = match grown[g] {
            0.0 => account.character.clone(),
            price => {
                let mut rng = StdRng::seed_from_u64(place[a]);
                infused(&account.character, &market, price, &mut rng)
            }
        };
        let (shape, size, stock) = sweep(account, 100 + place[a]).swap_remove(s);
        let mine = gems.get(&key(account.character.cp)).cloned();
        let runs = mine.unwrap_or_default();
        let mut slots = slots(&c, &market, true);
        let mut planned = |stock: &Stock, tables: bool| {
            let mut sure = Sure::new(&c, &market, stock, rounds, 8.0);
            if tables {
                sure = sure.tabled(&c, &market, stock, rounds);
            }
            let rule = Rule::new(&c, &mut slots, (&sure, &runs, &market, stock));
            Planned { sure, rule }
        };
        let without = planned(&Stock::default(), true);
        // honing by groups has a plan of its own
        let (with, by_sets) = (planned(&stock, true), planned(&stock, false));
        let fresh = hf_cp::gate::slots(&c, &market, true);
        let mut least = Bounds::new(&c, &with.sure, fresh, &runs, &market, &stock);
        let planning = t.elapsed().as_secs_f64();
        let mean = |v: &[f64]| {
            let n = v.len() as f64;
            let m = v.iter().sum::<f64>() / n;
            let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
            (m, (var / (n - 1.0)).sqrt())
        };
        let mut paid = vec![];
        for need in [1.0, 4.0, 8.0] {
            // policies share their luck, cases don't
            let case = (number as u64) << 8 | need as u64;
            let mut go = |p: &Planned, again: (usize, Within)| -> Vec<Paid> {
                let with = (&p.sure, &runs, &market, &stock);
                let one = |k| {
                    let luck = &mut Luck::new(case, k);
                    play(&c, &p.rule, &mut slots, with, need, again, luck)
                };
                (0..plays as u64).map(one).collect()
            };
            // by groups, planned again after the game's streaks of taps, only after every upgrade, and after every tap
            let counted = go(&with, (6, Within::Groups));
            let [streaks, upgrades, taps] =
                [Within::Streak, Within::Never, Within::Tap].map(|w| go(&by_sets, (6, w)));
            let ignored = go(&without, (0, Within::Never));
            let first = |v: &[Paid]| v.iter().map(|x| x.score).collect::<Vec<f64>>();
            let saved = |v: &[Paid]| mean(&v.iter().map(|x| x.saved).collect::<Vec<f64>>());
            let by = (&with.sure, &runs, &market, &stock);
            let planned = with.rule.gold(need, &mut slots, by);
            paid.push(json!({"need": need, "bound": least.by_price(need).0, "planned": planned,
                "paid": mean(&first(&counted)), "by streaks": mean(&first(&streaks)), "by upgrades": mean(&first(&upgrades)), "by taps": mean(&first(&taps)),
                "saved": saved(&counted), "saved by upgrades": saved(&upgrades), "saved by taps": saved(&taps),
                "ignored": mean(&first(&ignored))}));
        }
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": account.character.cp, "grown": grown[g], "role": format!("{:?}", c.role()),
                "shape": shape, "size": size, "played": paid,
                "planning": planning, "seconds": t.elapsed().as_secs_f64()})
        );
    });
}

/// Growth coins (`COIN=2` for the second kind) on top of some stocks of `sweep`, split by the rule (`chests.rs`),
/// against every split into so many parts, by what the plans cost; with `plays`, the first kept split is played
/// too. Size 0 is what the account's own state gives.
fn coins(file: &str, parts: usize, plays: usize) {
    use hf_cp::chests::*;
    let accounts = accounts();
    let market = Market::korea();
    let (each, chest) = match std::env::var("COIN").as_deref() {
        Ok("2") => COIN_2,
        _ => COIN_1,
    };
    let gems = Runs::read(file);
    // nothing, balanced 0.3, 1 and 3, the two real ones
    let sizes = [0.0, 3e3, 3e4, 1e5];
    // the states' own coins are of the first kind
    let own = each == COIN_1.0;
    let mut jobs: Vec<(usize, usize, f64)> = vec![];
    for s in [21, 22, 0, 1, 5, 9] {
        for coins in sizes.iter().filter(|x| (own && s > 20) || **x > 0.0) {
            jobs.extend((0..accounts.len()).map(|a| (s, a, *coins)));
        }
    }
    if let Ok(x) = std::env::var("EVERY") {
        let first = std::env::var("FIRST").map_or(0, |x| x.parse().unwrap());
        jobs = (jobs.into_iter().skip(first))
            .step_by(x.parse().unwrap())
            .collect();
    }
    if let Ok(x) = std::env::var("CP") {
        let cp: Vec<i64> = x.split(',').map(|c| c.parse().unwrap()).collect();
        jobs.retain(|j| cp.contains(&(accounts[j.1].character.cp.round() as i64)));
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (s, a, mut coins) = jobs[i];
        let account = &accounts[a];
        let t = Instant::now();
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = infused(&account.character, &market, 1e6, &mut rng);
        let (shape, size, own) = sweep(account, 100 + a as u64).swap_remove(s);
        if coins == 0.0 {
            coins = account
                .stocks
                .iter()
                .find(|x| x.name == shape)
                .unwrap()
                .coins;
        }
        let count = (coins / each).floor();
        let runs = gems
            .get(&key(account.character.cp))
            .cloned()
            .unwrap_or_default();
        let mut slots = slots(&c, &market, true);
        let start = PIECES.map(|p| c.slots[p].1 as u8);
        let needs = [1.0, 4.0, 8.0];
        let by = |sure: &Sure| -> Vec<Amounts> {
            needs.iter().flat_map(|n| sure.prices(*n, 2)).collect()
        };
        // honing is planned once for splits that differ in cores only
        let mut sures: Vec<(Stock, Sure)> = vec![];
        let mut planned = |split: &Split, sures: &mut Vec<(Stock, Sure)>| -> ([f64; 3], usize) {
            let stock = opened(&own, &chest, split);
            let mut honed = stock;
            honed.0[HONED..].fill(0.0);
            let k = sures
                .iter()
                .position(|x| x.0.0 == honed.0)
                .unwrap_or_else(|| {
                    // more stock is never dearer once the prices of the plans without coins are looked at too
                    let also = sures.first().map_or(vec![], |x| by(&x.1));
                    sures.push((honed, Sure::more(&c, &market, &honed, 6, 8.0, &also)));
                    sures.len() - 1
                });
            // one order for all, so that they differ by the split alone
            let rule = Rule::fixed(&[Turn::Slots(true), Turn::Gems, Turn::Slots(false)], &stock);
            let with = (&sures[k].1, &runs, &market, &stock);
            let now = needs.map(|need| rule.gold(need, &mut slots, with));
            (now, k)
        };
        let (none, first) = planned(&Split::default(), &mut sures);
        let mut tried: Vec<(Split, [f64; 3], usize)> = vec![];
        let mut from = vec![first; 3];
        // what honing uses if it brings a part of the need; once more by the plans with the coins
        for _ in 0..2 {
            let mut uses = vec![];
            for (need, k) in needs.iter().zip(&from) {
                uses.extend(
                    [0.25, 0.5, 0.75, 1.0].map(|part| sures[*k].1.uses(start, need * part)),
                );
            }
            for split in splits(count, &chest, &own, &uses, &market.materials) {
                let same = |x: &Split| (0..7).all(|m| (x[m] - split[m]).abs() <= 0.02 * count);
                if !tried.iter().any(|t| same(&t.0)) {
                    let (gold, k) = planned(&split, &mut sures);
                    tried.push((split, gold, k));
                }
            }
            from = (0..3)
                .map(|n| {
                    tried
                        .iter()
                        .min_by(|a, b| a.1[n].total_cmp(&b.1[n]))
                        .unwrap()
                        .2
                })
                .collect();
        }
        let rule = t.elapsed().as_secs_f64();
        let mut best = (none, [Split::default(); 3]);
        for split in every(count, &chest, parts) {
            let gold = planned(&split, &mut sures).0;
            for n in 0..3 {
                if gold[n] < best.0[n] {
                    (best.0[n], best.1[n]) = (gold[n], split);
                }
            }
        }
        let mut of = vec![];
        for n in 0..3 {
            let (split, gold, _) = *tried
                .iter()
                .min_by(|a, b| a.1[n].total_cmp(&b.1[n]))
                .unwrap();
            // all for the option worth most on the market
            let naive =
                |m: usize| Split::from(std::array::from_fn(|k| if k == m { count } else { 0.0 }));
            let most = (0..chest.len())
                .max_by(|a, b| {
                    let worth = |m: usize| chest[m] * market.materials[m];
                    worth(*a).total_cmp(&worth(*b))
                })
                .unwrap();
            let one = planned(&naive(most), &mut sures).0[n];
            let mut paid = vec![];
            if plays > 0 {
                for split in [Split::default(), split] {
                    let stock = opened(&own, &chest, &split);
                    let k = planned(&split, &mut sures).1;
                    let sure = Sure::more(&c, &market, &stock, 6, 8.0, &by(&sures[k].1));
                    let sure = sure.tabled(&c, &market, &stock, 6);
                    let mut slots = self::slots(&c, &market, true);
                    let with = (&sure, &runs, &market, &stock);
                    let rule = Rule::new(&c, &mut slots, with);
                    let one = |k| {
                        let luck = &mut Luck::new((i as u64) << 8 | needs[n] as u64, k);
                        let again = (6, Within::Groups);
                        play(&c, &rule, &mut slots, with, needs[n], again, luck).score
                    };
                    let gold: Vec<f64> = (0..plays as u64).map(one).collect();
                    let mean = gold.iter().sum::<f64>() / plays as f64;
                    let var = gold.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / plays as f64;
                    paid.push((mean, (var / (plays as f64 - 1.0)).sqrt()));
                }
            }
            of.push(json!({"need": needs[n], "none": none[n], "rule": gold[n], "one": one, "best": best.0[n],
                "split": split, "best split": best.1[n], "paid": paid}));
        }
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": account.character.cp, "role": format!("{:?}", c.role()), "shape": shape, "size": size,
                "coins": coins, "planned": of, "tried": tried.len(), "rule seconds": rule,
                "seconds": t.elapsed().as_secs_f64()})
        );
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let number = |i: usize| args[i].parse::<f64>().unwrap();
    match &*args[0] {
        "runs" => runs(number(1) as usize, number(2)),
        "caps" => caps(),
        "least" => least_curves(),
        "coins" => coins(&args[1], number(2) as usize, number(3) as usize),
        _ => stocks(&args[1], number(2) as usize, number(3) as usize),
    }
    eprintln!("{:.0?}", t.elapsed());
}
