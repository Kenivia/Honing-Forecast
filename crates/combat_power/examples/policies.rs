//! Whether the score is right for any policy, and how simple ones do against the planner (research/combat-power-gate/
//! README.md, "The game apart from the policies").
//! `every <runs file>`: small cases with something of everything owned, every way a play can go: the mean score must be
//! the mean gold, with good and with senseless guesses, and must not be with slightly wrong chances.
//! `again <runs file> <plays>`: the planner's plays done again act by act on the same luck: the same gold and there.
//! `compare <runs file> <plays>`: whole plays of all of them; with an empty file no astrogems are bought.
//! `gems <price> <plays>`: gems bought one by one in the game against the planner's runs, by every rule.
//! `EVERY=4` for a part of the cases, `ONLY=greedy,random` for some policies, `CP` for one account.
use hf_cp::accounts::Account;
use hf_cp::astrogems::run::{Buyer, RULES};
use hf_cp::astrogems::ways::Book;
use hf_cp::astrogems::{Core, buy};
use hf_cp::game::{Act, Game, Guess, Owned, Paid, scores};
use hf_cp::gate::{Need, Rule, Runs, Sure, Within, infused, slots};
use hf_cp::luck::{Luck, Spoil, every};
use hf_cp::policies::{Again, Gems, Policy, SIMPLE, play, simple};
use hf_cp::system::{Market, Stock};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn work(count: usize, job: impl Fn(usize) + Sync) {
    let next = AtomicUsize::new(0);
    let threads: usize = std::env::var("THREADS").map_or(14, |t| t.parse().unwrap());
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

fn number(name: &str, or: f64) -> f64 {
    std::env::var(name).map_or(or, |x| x.parse().unwrap())
}

fn accounts() -> Vec<Account> {
    Account::read().into_iter().filter(|a| !a.held).collect()
}

/// a part of the account's "enough"
fn part_of(a: &Account, part: f64) -> Stock {
    let enough = a.stocks.iter().find(|s| s.name == "enough").unwrap();
    Stock(enough.stock().0.map(|x| x * part))
}

fn runs_of(gems: &HashMap<i64, Runs>, a: &Account) -> Runs {
    let key = a.character.cp.round() as i64;
    gems.get(&key).cloned().unwrap_or_default()
}

/// the planner: how its plan is bent, and how it plans again
const OURS: [(&str, f64, (usize, Within)); 4] = [
    ("ours", 1.0, (6, Within::Groups)),
    ("ours, first plan", 1.0, (0, Within::Never)),
    ("ours, rest at 0.3", 0.3, (0, Within::Never)),
    ("ours, rest at 3", 3.0, (0, Within::Never)),
];

/// as if all sure upgrades cost so many times as much as they do
fn bent(sure: &Sure, by: f64) -> Sure {
    let more = |v: &Vec<f64>| v.iter().map(|x| by * x).collect();
    let mut bent = sure.clone();
    bent.need = Need(more(&sure.need.0), more(&sure.need.1));
    bent
}

fn small(file: &str) {
    let most = number("MOST", 4.0);
    let (all, market, gems) = (accounts(), Market::korea(), Runs::read(file));
    let mut jobs = vec![];
    for a in (0..all.len()).step_by(number("EVERY", 5.0) as usize) {
        jobs.extend((0..SIMPLE.len()).map(|p| (a, p)));
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, p) = jobs[i];
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = infused(&all[a].character, &market, 1e6, &mut rng);
        let stock = part_of(&all[a], 0.1);
        let sure = Sure::new(&c, &market, &stock, 0, 8.0);
        let runs = runs_of(&gems, &all[a]);
        // where nothing can be altered fewer things can come
        for with in [false, true] {
            let mut owned = Owned::of(&all[a], stock);
            if with {
                owned.sources.coins(false, 500);
                owned.sources.coins(true, 300);
                (owned.resets, owned.manuals) = (2, 500);
                owned.controllers = [2, 2];
                owned.scrolls = vec![("seal", 12), ("bracelet", 5), ("ring", 4)];
                (owned.artisan, owned.xp) = ([5000; 8], [9900; 8]);
            }
            let guess = Guess::sure(&sure);
            let mut game = Game::new(&c, owned, &market, &runs, 1.0, guess);
            for seed in 0..4 {
                let start = Instant::now();
                for limit in 1.. {
                    let (mut ways, mut done, mut off, mut gold) = (0, true, vec![], 0.0);
                    let mut chance = 0.0;
                    for spoil in [Spoil::No, Spoil::Guess, Spoil::Chance] {
                        let mut mean = [0.0; 3];
                        ways = 0;
                        let one = |luck: &mut Luck| {
                            let mine = std::mem::replace(luck, Luck::new(0, 0));
                            let paid = play(&mut game, &mut *simple(SIMPLE[p], seed), mine);
                            game.swap(luck);
                            paid
                        };
                        done &= every(limit, spoil, one, |q, paid: Paid, _| {
                            mean[0] += q;
                            mean[1] += q * paid.gold;
                            mean[2] += q * paid.score(&[1.0; hf_cp::game::LUCKS]);
                            ways += 1;
                            start.elapsed().as_secs_f64() < most
                        });
                        if !done {
                            break;
                        }
                        off.push(mean[2] - mean[1]);
                        (chance, gold) = (f64::max(chance, (mean[0] - 1.0).abs()), mean[1]);
                    }
                    if !done {
                        break;
                    }
                    let _lock = out.lock().unwrap();
                    println!(
                        "{}",
                        json!({"cp": c.cp, "policy": SIMPLE[p], "with": with, "seed": seed, "limit": limit,
                            "ways": ways, "gold": gold, "chance off": chance, "off": off[0],
                            "off, bad guesses": off[1], "off, wrong chances": off[2]})
                    );
                    if ways > 20_000 || limit > 40 || start.elapsed().as_secs_f64() > most / 4.0 {
                        break;
                    }
                }
            }
        }
    });
}

/// an account by a stock and targets, everything planned
fn whole(file: &str, count: u64, again: bool) {
    let (all, market, gems) = (accounts(), Market::korea(), Runs::read(file));
    let every = number("EVERY", 1.0) as usize;
    let only = std::env::var("ONLY").unwrap_or_default();
    let wanted = |name: &str| only.split(',').any(|o| name.contains(o));
    let mut jobs = vec![];
    for (s, part) in [0.0, 0.3, 1.0, 3.0].into_iter().enumerate() {
        jobs.extend((s % every..all.len()).step_by(every).map(|a| (a, part)));
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, part) = jobs[i];
        let cp = all[a].character.cp.round();
        if number("CP", cp) != cp {
            return;
        }
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = infused(&all[a].character, &market, 1e6, &mut rng);
        let (stock, runs) = (part_of(&all[a], part), runs_of(&gems, &all[a]));
        let sure = Sure::new(&c, &market, &stock, 6, 8.0);
        let tabled = sure.clone().tabled(&c, &market, &stock, 6);
        let mut slots = slots(&c, &market, true);
        let owned = || Owned {
            stock,
            ..Owned::default()
        };
        let mut rows = vec![];
        for need in [1.0, 4.0, 8.0] {
            let case = (i as u64) << 8 | need as u64;
            let price = sure.need.at(need) / need;
            // the usual guess and a crude one
            let guesses = [Guess::sure(&sure), Guess::Price(price)];
            let mut games = guesses.map(|g| Game::new(&c, owned(), &market, &runs, need, g));
            let mut row = |name: &str, plays: [Vec<Paid>; 2], own: Vec<f64>, seconds: f64| {
                let reached = plays[0].iter().filter(|p| p.reached).count();
                let gold: Vec<f64> = plays[0].iter().map(|p| p.gold).collect();
                let acts = plays[0].iter().map(|p| p.acts).sum::<usize>() / plays[0].len();
                rows.push(json!({"need": need, "policy": name, "reached": reached, "gold": gold,
                    "score": scores(&plays[0]), "crude": scores(&plays[1]), "own": own, "acts": acts,
                    "seconds": seconds}));
            };
            for (name, by, ways) in OURS {
                if again && by != 1.0 || !wanted(name) {
                    continue;
                }
                let t = Instant::now();
                let sure = match ways.1 {
                    Within::Groups => &tabled,
                    _ => &sure,
                };
                let sure = bent(sure, by);
                let with = (&sure, &runs, &market, &stock);
                let rule = Rule::new(&c, &mut slots, with);
                let (mut plays, mut own) = ([vec![], vec![]], vec![]);
                for k in 0..count {
                    let mut luck = Luck::new(case, k);
                    let first =
                        hf_cp::gate::play(&c, &rule, &mut slots, with, need, ways, &mut luck);
                    own.push(first.score);
                    for (g, plays) in games.iter_mut().zip(&mut plays) {
                        let paid = play(g, &mut Again(luck.done.iter()), Luck::new(case, k));
                        let off = (paid.gold - first.gold).abs() / first.gold.max(1.0);
                        // it may be there before a last save
                        if off > 1e-6 || !paid.reached {
                            println!(
                                "{}",
                                json!({"differs": name, "cp": c.cp, "owned": part, "need": need, "play": k,
                                    "gold": first.gold, "again": paid.gold, "short": g.need(),
                                    "acts": [paid.acts, luck.done.len()]})
                            );
                        }
                        plays.push(paid);
                    }
                }
                row(name, plays, own, t.elapsed().as_secs_f64());
            }
            for name in SIMPLE {
                if again || !wanted(name) {
                    continue;
                }
                let t = Instant::now();
                let plays = games.each_mut().map(|g| {
                    let one = |k| play(g, &mut *simple(name, case << 32 | k), Luck::new(case, k));
                    (0..count).map(one).collect()
                });
                row(name, plays, vec![], t.elapsed().as_secs_f64());
            }
        }
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": all[a].character.cp, "owned": part, "rows": rows})
        );
    });
}

/// Gems bought one by one in the game as the planner's runs buy them, until 1% CP costs `price`: gold less what the CP is
/// worth at that price, by the game, by its score, and by the runs, each with its error.
fn gems(price: f64, plays: u64) {
    let market = Market::korea();
    let book = Book::read(concat!(
        env!("HF_ROOT"),
        "/research/combat-power-gate/results/ways.bin"
    ));
    for a in accounts() {
        let c = &a.character;
        let (wearer, cores, worn) = buy::worn(c);
        if cores.iter().all(|x| *x == Core::NONE)
            || std::env::var("CP").is_ok_and(|x| x.parse() != Ok(c.cp.round()))
        {
            continue;
        }
        let mut buyer = Buyer::new(&wearer, cores, &worn, buy::prices(&market), &book);
        for rule in RULES {
            buyer.rule = rule;
            let mean = |v: &[f64]| {
                let n = v.len() as f64;
                let m = v.iter().sum::<f64>() / n;
                (
                    m,
                    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n / (n - 1.0)).sqrt(),
                )
            };
            let runs: Vec<f64> = (0..plays)
                .into_par_iter()
                .map(|k| {
                    buyer
                        .run(&worn, price, k, &[])
                        .iter()
                        .map(|s| s.gold - price * s.gain)
                        .sum()
                })
                .collect();
            let none = Runs::default();
            let play_one = |k: u64| {
                let game = Game::new(
                    c,
                    Owned::default(),
                    &market,
                    &none,
                    1e3,
                    Guess::Price(price),
                );
                let mut game = game.buying(&buyer);
                let start = game.need();
                let paid = play(&mut game, &mut Gems::new(price, Nothing), Luck::new(1, k));
                let worth = price * (start - game.need());
                (
                    Paid {
                        gold: paid.gold - worth,
                        ..paid
                    },
                    paid.gold,
                )
            };
            let all: Vec<(Paid, f64)> = (0..plays).into_par_iter().map(play_one).collect();
            let paid: Vec<Paid> = all.iter().map(|x| x.0).collect();
            let raw: Vec<f64> = paid.iter().map(|p| p.gold).collect();
            let gold: Vec<f64> = all.iter().map(|x| x.1).collect();
            println!(
                "{}",
                json!({"cp": c.cp.round(), "rule": format!("{rule:?}"), "paid": mean(&gold), "net by the runs": mean(&runs), "net in the game": mean(&raw), "score": mean(&scores(&paid))})
            );
        }
    }
}

/// gives up
struct Nothing;

impl Policy for Nothing {
    fn act(&mut self, _: &Game) -> Option<Act> {
        None
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &*args[0] {
        "every" => small(&args[1]),
        "gems" => gems(args[1].parse().unwrap(), args[2].parse().unwrap()),
        mode => whole(&args[1], args[2].parse().unwrap(), mode == "again"),
    }
}
