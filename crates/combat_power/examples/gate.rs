//! Everything together on the test accounts that are not held out (research/combat-power-gate/README.md).
//! `gate runs <plays> <most>`: plays buying astrogems up to a price, for all else to use: json lines on stdout; half are
//! planned by, half played; `FROM=256` adds to those there are. All rules of buying (`run::RULES`), or `RULE=1`. `gate caps` adds the most that gems can save: append it to the same file.
//! `gate least` adds the least that gains by gems cost, a curve for each of `TARGETS`: append it too.
//! `gate owned <plays>`: piles of 60 and 12 owned uncut gems cut at several prices of CP: json lines.
//! `gate after <plays> <most>`: what buying costs after a pile. `gate piles <runs file> <plays>`, with `OWNED=<file of
//! owned>`: owned gems in the whole plan, cut by the rule and against the real cost of what is left.
//! `gate coins <runs file> <parts> <plays>`: growth coins split by the rule and in every way of so many parts.
//! `gate stocks <runs file> <rounds> <plays>`: over a wide range of owned stock, what is really paid with it counted
//! and with it ignored, and a bound under both. `EVERY=20` takes every 20th case from `FIRST` on,
//! `ONLY=2,3` some stocks of `sweep`, `GROWN=1e6` one way of infusing, `PILE=60 OWNED=<file>` with so many uncut gems owned.
//! Threads: `THREADS`, all by default. Each job has one thread of its own, the longest first.
use hf_cp::accounts::{Account, Uncut};
use hf_cp::astrogems::buy::{self, worn};
use hf_cp::astrogems::least;
use hf_cp::astrogems::run::{AHEAD, ASKED, Buyer, RULES, Stretch};
use hf_cp::astrogems::ways::Book;
use hf_cp::astrogems::{Core, Gem, Wearer};
use hf_cp::bound::Bounds;
use hf_cp::gate::*;
use hf_cp::luck::Luck;
use hf_cp::system::{ACCESSORY_CORE, Amounts, HONED, Market, Stock};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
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
        .map(|(_, (wearer, cores, gems))| Buyer::new(wearer, *cores, gems, prices, &book, AHEAD))
        .collect();
    then(&all, &buyers)
}

/// places in `RULES` asked for
fn rules() -> Vec<usize> {
    match std::env::var("RULE") {
        Ok(x) => vec![x.parse().unwrap()],
        _ => (0..RULES.len()).collect(),
    }
}

fn runs(plays: usize, most: f64) {
    let from: usize = std::env::var("FROM").map_or(0, |x| x.parse().unwrap());
    with_buyers(|all, buyers| {
        let out = Mutex::new(());
        let rules = rules();
        let count = all.len() * rules.len();
        work(count * plays, |i| {
            let (a, rule) = (i % count / rules.len(), rules[i % rules.len()]);
            let seed = from + i / count;
            let buyer = Buyer {
                ahead: RULES[rule],
                caps: buyers[a].caps.clone(),
                ..buyers[a]
            };
            let t = Instant::now();
            let luck = 1_000_000 * key(all[a].0.character.cp) as u64 + seed as u64;
            let mut run = buyer.run(&all[a].1.2, most, luck, &ASKED);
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
                json!({"cp": all[a].0.character.cp, "rule": rule, "seed": seed, "seconds": t.elapsed().as_secs_f64(), "run": run})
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

/// what `owned` wrote (file `OWNED`), by size of the pile and CP
fn read_piles() -> HashMap<(usize, i64), Pile> {
    let mut piles: HashMap<(usize, i64), Pile> = HashMap::new();
    let text = std::env::var("OWNED").map(|f| std::fs::read_to_string(f).unwrap());
    for l in text.unwrap_or_default().lines() {
        let v: Value = serde_json::from_str(l).unwrap();
        let x = |k: &str| v[k].as_f64().unwrap();
        let pile = (piles.entry((x("pile") as usize, key(x("cp"))))).or_default();
        let i = pile
            .iter()
            .position(|p| p.0 == x("at"))
            .unwrap_or(pile.len());
        if i == pile.len() {
            pile.push((x("at"), vec![]));
        }
        pile[i].1.push((x("gold"), x("gain")));
    }
    piles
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
    plans: Vec<(Need, Vec<Stage>)>,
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
    let piles = read_piles();
    let uncut = std::env::var("PILE").map_or(0, |x| x.parse().unwrap());
    // infused as they are, and up to a price
    let grown = [0.0, 1e6, 3e6];
    let count = sweep(&accounts[0], 0).len();
    // one account's jobs far apart, as they share the plan without stock; numbered before some are picked, as the
    // number is the luck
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
    let blind: Vec<OnceLock<Planned>> = (0..accounts.len() * grown.len())
        .map(|_| OnceLock::new())
        .collect();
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
        // with `PILE=60`, that many owned uncut gems
        let pile = piles
            .get(&(uncut, key(account.character.cp)))
            .cloned()
            .unwrap_or_default();
        let mine = gems.get(&key(account.character.cp)).cloned();
        let runs = mine.unwrap_or_default().with(pile);
        let mut slots = slots(&c, &market, true);
        let mut planned = |stock: &Stock, tables: bool| {
            let mut sure = Sure::new(&c, &market, stock, rounds, 8.0);
            if tables {
                sure = sure.tabled(&c, &market, stock, rounds);
            }
            let plans = plans(&sure, &mut slots, &runs, &market, stock);
            Planned { sure, plans }
        };
        let without = blind[a * grown.len() + g].get_or_init(|| planned(&Stock::default(), true));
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
                let (all, own) = (&p.plans, &mut slots);
                let stages = chosen(&c, &market, &stock, all, &p.sure, own, &runs, need, again).1;
                (0..plays)
                    .map(|k| {
                        play(
                            &c,
                            &market,
                            &stock,
                            stages,
                            &p.sure,
                            &mut slots,
                            &runs,
                            need,
                            again,
                            &mut Luck::new(case, k as u64),
                        )
                    })
                    .collect()
            };
            // by groups, planned again after the game's streaks of taps, only after every upgrade, and after every tap
            let counted = go(&with, (6, Within::Groups));
            let [streaks, upgrades, taps] =
                [Within::Streak, Within::Never, Within::Tap].map(|w| go(&by_sets, (6, w)));
            let ignored = go(without, (0, Within::Never));
            let first = |v: &[Paid]| v.iter().map(|x| x.score).collect::<Vec<f64>>();
            let saved = |v: &[Paid]| mean(&v.iter().map(|x| x.saved).collect::<Vec<f64>>());
            let planned = with.plans.iter().map(|p| p.0.at(need));
            let planned = planned.fold(f64::INFINITY, f64::min);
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
            let now = plan(
                &ORDERS[0][1..],
                &sures[k].1,
                &mut slots,
                &runs,
                &market,
                &stock,
            )
            .0;
            (needs.map(|n| now.at(n)), k)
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
                    let all = plans(&sure, &mut slots, &runs, &market, &stock);
                    let again = (6, Within::Groups);
                    let (own, need) = (&mut slots, needs[n]);
                    let stages =
                        chosen(&c, &market, &stock, &all, &sure, own, &runs, need, again).1;
                    let gold: Vec<f64> = (0..plays)
                        .map(|k| {
                            play(
                                &c,
                                &market,
                                &stock,
                                stages,
                                &sure,
                                &mut slots,
                                &runs,
                                need,
                                again,
                                &mut Luck::new((i as u64) << 8 | need as u64, k as u64),
                            )
                            .score
                        })
                        .collect();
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

/// rarest first, about as they come in (user): 1 epic to 2.5 rares to 6 uncommons
fn pile(seed: u64, count: usize) -> Vec<Uncut> {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut pile: Vec<Uncut> = (0..count)
        .map(|i| {
            let x = (i as f64 + 0.5) / count as f64 * 9.5;
            let rarity = (x >= 1.0) as usize + (x >= 3.5) as usize;
            let mut effects = [rng.random_range(0..4), rng.random_range(0..3)];
            effects[1] += (effects[1] >= effects[0]) as usize;
            Uncut {
                side: rng.random_range(0..2),
                base: rng.random_range(0..3),
                rarity,
                effects,
            }
        })
        .collect();
    pile.sort_by_key(|u| (u.rarity, u.side, u.base, u.effects));
    pile
}

/// Piles of owned uncut gems cut at several prices of CP, rarest first: gold and % CP of each play.
fn owned(plays: usize) {
    const AT: [f64; 7] = [3e4, 7e4, 1.5e5, 3e5, 7e5, 1.5e6, 4e6];
    with_buyers(|all, buyers| {
        let out = Mutex::new(());
        work(all.len() * 2 * AT.len() * plays, |i| {
            let (i, k) = (i / plays, i % plays);
            let (i, at) = (i / AT.len(), AT[i % AT.len()]);
            let ((account, worn), count) = (&all[i / 2], [60, 12][i % 2]);
            let seed = 1000 * account.character.cp as u64 + k as u64;
            // the same pile at every price
            let (gold, _, gained) =
                buyers[i / 2].cut(&worn.2, &pile(seed, count), &|_, _, x| at * x, seed);
            let _lock = out.lock().unwrap();
            println!(
                "{}",
                json!({"cp": account.character.cp, "pile": count, "at": at, "play": k, "gold": gold, "gain": gained.last()})
            );
        });
    });
}

/// After a pile of 60 cut at 300k a % CP: what buying really costs from there, against going on in the runs of
/// `runs` from what the pile gave.
fn after(plays: usize, most: f64) {
    with_buyers(|all, buyers| {
        let out = Mutex::new(());
        work(all.len() * plays, |i| {
            let ((account, worn), k) = (&all[i / plays], i % plays);
            let seed = 1000 * account.character.cp as u64 + k as u64;
            let (_, gems, gained) =
                buyers[i / plays].cut(&worn.2, &pile(seed, 60), &|_, _, x| 3e5 * x, seed);
            let run = buyers[i / plays].run(&gems, most, seed, &[]);
            let run: Vec<_> = run
                .iter()
                .map(|s| json!([s.price, s.from, s.gain, s.gold]))
                .collect();
            let _lock = out.lock().unwrap();
            println!(
                "{}",
                json!({"cp": account.character.cp, "gain": gained.last(), "run": run})
            );
        });
    });
}

/// Owned gems in the whole plan, characters infused to 1M: planned with the pile, and paid with it cut at one price
/// by the rule, or each gem against what is really still to pay.
fn piles(file: &str, plays: usize) {
    with_buyers(|all, buyers| piles_of(file, plays, all, buyers));
}

fn piles_of(file: &str, plays: usize, all: &[(Account, Worn)], buyers: &[Buyer]) {
    let (gems, piles) = (Runs::read(file), read_piles());
    let market = Market::korea();
    let mut jobs = vec![];
    for need in [1.0, 4.0, 8.0] {
        for count in [60, 12] {
            for western in [false, true] {
                jobs.extend((0..all.len()).map(|a| (a, need, count, western)));
            }
        }
    }
    jobs.sort_by_key(|j| j.2 == 12);
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, need, count, western) = jobs[i];
        let (account, worn) = &all[a];
        let cp = account.character.cp;
        let c = infused(
            &account.character,
            &market,
            1e6,
            &mut StdRng::seed_from_u64(a as u64),
        );
        let stock = match western {
            true => (account.stocks.iter())
                .find(|s| s.name == "western")
                .unwrap()
                .stock(),
            false => Stock::default(),
        };
        let sure = Sure::new(&c, &market, &stock, 8, 8.0);
        let order = [Turn::Slots(true), Turn::Slots(false)];
        let none = Runs::default();
        let mut slots = slots(&c, &market, true);
        let after = plan(&order, &sure, &mut slots, &none, &market, &stock).0;
        let runs = gems[&key(cp)]
            .clone()
            .with(piles[&(count, key(cp))].clone());
        let bought = runs.bought(&after);
        let with = runs.over(&after, &bought);
        let at = runs.pile[runs.price(&bought, need)].0;
        let on = runs.on(&after, need);
        let left = |gained: f64| {
            let of = |i: usize| on.get(i).copied().unwrap_or(0.0);
            let x = gained / STEP;
            of(x as usize) * (1.0 - x.fract()) + of(x as usize + 1) * x.fract()
        };
        let seed = |k: usize| 1000 * cp as u64 + k as u64;
        // what the gems after each still give, by other piles
        let mut later = vec![0.0; count];
        for k in 0..6 {
            let some = seed(500 + k);
            let gained = buyers[a]
                .cut(&worn.2, &pile(some, count), &|_, _, x| at * x, some)
                .2;
            for (l, g) in later.iter_mut().zip(&gained) {
                *l += (gained[count - 1] - g) / 6.0;
            }
        }
        let paid = |real: bool| -> Vec<(f64, f64, f64)> {
            (0..plays)
                .map(|k| {
                    let worth = |i: usize, now: f64, x: f64| match real {
                        false => at * x,
                        true => left(now + later[i]) - left(now + later[i] + x),
                    };
                    let gems = pile(seed(k), count);
                    let (gold, _, gained) = buyers[a].cut(&worn.2, &gems, &worth, seed(k));
                    let gained = gained[count - 1];
                    (gold + runs.rest(&after, need, gained), gold, gained)
                })
                .collect()
        };
        let (rule, real) = (paid(false), paid(true));
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": cp, "role": format!("{:?}", c.role()), "need": need, "pile": count, "western": western,
                "at": at, "without": bought.at(need), "planned": with.at(need), "rule": rule, "real": real})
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
        "owned" => owned(number(1) as usize),
        "coins" => coins(&args[1], number(2) as usize, number(3) as usize),
        "after" => after(number(1) as usize, number(2)),
        "piles" => piles(&args[1], number(2) as usize),
        _ => stocks(&args[1], number(2) as usize, number(3) as usize),
    }
    eprintln!("{:.0?}", t.elapsed());
}
