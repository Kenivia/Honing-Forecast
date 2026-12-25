//! Buying astrogems on the test accounts that are not held out (research/combat-power-gate/README.md, "Buying
//! astrogems"). `cargo run --release -p hf-cp --example astrogem_buy -- <mode> ..`, accounts by CP, none for all.
//! `learn <seconds>`: makes the book of cutting ways, or adds to it. First of all: the rest needs it.
//! `rules <plays> <part,times>.. <accounts>`: rules of buying (`Ahead`) against each other, `HALF=0` or `1` on half the accounts.
//! `prices <plays> <accounts>`: gems, gold and % CP by G; with every listing times F (`F=0.25`), pheons times something
//! (`PHEON=0`), epics alone (`ONLY=epic`) or every gem at least this dear (`LEAST=1000`).
//! `cap <G> <plays> <accounts>`: the most that gems can save, and what the rule does. `stock <G> <accounts>`: what cutting an owned gem is worth.
//! `time`: the quick gains against the exact ones.
use hf_cp::accounts::Account;
use hf_cp::astrogems::buy::{Prices, listings, prices, worn};
use hf_cp::astrogems::cap::Cap;
use hf_cp::astrogems::cut::RARITY_NAMES;
use hf_cp::astrogems::packer::Pack;
use hf_cp::astrogems::run::*;
use hf_cp::astrogems::ways::*;
use hf_cp::astrogems::{Core, Gem, Wearer};
use hf_cp::system::{GEM_PHEONS, Market};
use hf_cp::tables::Role;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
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

/// accounts with a core
fn who(want: &[f64]) -> Vec<Who> {
    (Account::read().iter())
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
        .filter(|w| w.cores.iter().any(|c| *c != Core::NONE))
        .collect()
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

/// mean and its standard error
fn mean_of(v: &[f64]) -> (f64, f64) {
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    (
        m,
        (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n / (n - 1.0)).sqrt(),
    )
}

const BOOK: &str = concat!(
    env!("HF_ROOT"),
    "/research/combat-power-gate/results/ways.bin"
);

/// a table to have a way for: base, rarity, gold by type, what the uncut gem costs
type Case = (usize, usize, Vec<f64>, f64);

/// Buys on some real accounts by the book as it is; the tables met on the way, near the best kinds.
fn met(book: &Book, seed: u64) -> Vec<Case> {
    let who = who(&[]);
    let of = |i: usize| -> Vec<Case> {
        let mut rng = StdRng::seed_from_u64(1000 * seed + i as u64);
        let w = &who[rng.random_range(0..who.len())];
        // half at prices of their own, so that the book serves others too
        let market = Market::korea();
        let price = prices(&if i % 2 == 0 {
            market
        } else {
            market.shuffled(&mut rng, 3.0)
        });
        let buyer = Buyer::new(&w.wearer, w.cores, &w.gems, price, book, AHEAD);
        let mut out = vec![];
        for part in [AHEAD.part, 0.0] {
            let buyer = Buyer {
                ahead: Ahead { part, ..AHEAD },
                caps: buyer.caps.clone(),
                ..buyer
            };
            let mut look = |worth: &Gains, times: f64| {
                // cut where buying just pays, or by a higher price of CP
                let at = times * 4f64.powf(rng.random::<f64>().powi(3));
                for side in 0..2 {
                    for base in 0..3 {
                        let worth: Vec<f32> =
                            worth[side][base].iter().map(|x| at as f32 * x).collect();
                        for rarity in 0..3 {
                            let cost = price[side][base][rarity];
                            if book.worth(base, rarity, BOUGHT, &worth).0 > 0.8 * cost {
                                out.push((
                                    base,
                                    rarity,
                                    worth.iter().map(|x| *x as f64).collect(),
                                    cost,
                                ));
                            }
                        }
                    }
                }
            };
            buyer.run_seen(&w.gems, 1e7, seed, &[], &mut look);
        }
        out
    };
    (0..16)
        .into_par_iter()
        .with_max_len(1)
        .flat_map_iter(of)
        .collect()
}

/// Solves tables met and keeps the way wherever the book gives clearly less, for so many seconds.
fn learn(seconds: u64) {
    let t = Instant::now();
    let mut book = match std::fs::exists(BOOK).unwrap() {
        true => Book::read(BOOK),
        // to begin with: levels, points and willpower worth something, by how picky one is
        false => Book(
            (0..36usize)
                .into_par_iter()
                .with_max_len(1)
                .map(|i| {
                    let (base, rarity, k) = (i % 3, i / 3 % 3, i / 9);
                    let worth = |g: &Gem| {
                        5e4 * (g.pt as f64 * 1.5 - g.req as f64
                            + g.st[2] as f64 * 0.7
                            + g.st[0] as f64 * 0.4
                            - 2.0 * k as f64)
                    };
                    let worth: Vec<f64> = types(base).gems.iter().map(worth).collect();
                    Way::best(base, rarity, &worth)
                })
                .collect(),
        ),
    };
    let mut seed = book.0.len() as u64;
    let (mut todo, mut rng): (Vec<Case>, _) = (vec![], StdRng::seed_from_u64(seed));
    while t.elapsed().as_secs() < seconds {
        if todo.len() < 48 {
            todo = met(&book, seed);
            todo.shuffle(&mut rng);
            todo.truncate(480);
            seed += 1;
        }
        let some = todo.split_off(todo.len() - 48);
        // what the best way saves over the book's, in parts of what a gem costs
        let of = |(base, rarity, worth, cost): Case| {
            let x: Vec<f32> = worth.iter().map(|x| *x as f32).collect();
            let known = book.worth(base, rarity, BOUGHT, &x).0;
            let way = Way::best(base, rarity, &worth);
            let short =
                (way.mean(BOUGHT, &x) - way.gold[BOUGHT] - known) / (cost + way.gold[BOUGHT]);
            (short, way)
        };
        let found: Vec<(f64, Way)> = some.into_par_iter().with_max_len(1).map(of).collect();
        let short: Vec<f64> = found.iter().map(|f| f.0).collect();
        let new = found.into_iter().filter(|f| f.0 > 0.003).map(|f| f.1);
        book.0.extend(new);
        println!(
            "{:.0?}: {} ways, the book was short by {:.2}% on average, {:.1}% at most",
            t.elapsed(),
            book.0.len(),
            100.0 * short.iter().sum::<f64>() / short.len() as f64,
            100.0 * short.iter().copied().fold(0.0, f64::max)
        );
        book.save(BOOK);
    }
}

/// The most that gems can save at a price of CP, by the book and for sure, and what buying by the rule saves.
fn cap(g: f64, plays: usize, want: &[f64]) {
    let (book, price) = (Book::read(BOOK), prices(&Market::korea()));
    println!(
        "CP: at most in k, by the book, the rule with its luck taken off and in % of the most | a slot, a point of willpower, a core point in k, by side"
    );
    let one = |w: &Who| {
        let buyer = Buyer::new(&w.wearer, w.cores, &w.gems, price, &book, AHEAD);
        let cap = Cap::new(&w.wearer, &w.cores, &w.gems, &price, &book, g);
        let play = |seed: usize| -> f64 {
            let run = buyer.run(&w.gems, g, seed as u64, &[g]);
            let of = |s: &Stretch| {
                let mean: f64 = s.ways.iter().zip(&s.asked).map(|(w, a)| w.0 * a[0]).sum();
                g * s.gain - s.gold - s.asked[s.came][0] + mean
            };
            run.iter().map(of).sum()
        };
        let all: Vec<f64> = (0..plays).into_par_iter().map(play).collect();
        let (sure, by_book, (saved, off)) = (
            cap.certain(&w.gems, &price, &book),
            cap.most(&w.gems),
            mean_of(&all),
        );
        let r = cap
            .rates(&w.gems)
            .map(|r| [r.slot, r.will, r.point].map(|x| (x / 1e3).round()));
        println!(
            "{:.0}: {:.0} {:.0} {:.0} +- {:.0}, {:.0}% | {r:?}",
            w.cp,
            sure / 1e3,
            by_book / 1e3,
            saved / 1e3,
            off / 1e3,
            100.0 * saved / sure
        );
        (sure, saved, off)
    };
    let all: Vec<_> = who(want).par_iter().map(one).collect();
    let sum = |f: &dyn Fn(&(f64, f64, f64)) -> f64| all.iter().map(f).sum::<f64>();
    let over = all.iter().filter(|x| x.1 > x.0 + 2.0 * x.2).count();
    println!(
        "in all: the rule saves {:.1}% of the most; over it by more than 2 errors {over} of {}",
        100.0 * sum(&|x| x.1) / sum(&|x| x.0),
        all.len()
    );
}

/// Rules that serve every price of CP at once, by what they save at some; half the accounts (`HALF`) or those named.
fn rules(plays: u64, rules: &[Ahead], want: &[f64]) {
    const AT: [f64; 7] = [6e4, 1e5, 2e5, 4e5, 8e5, 2e6, 5e6];
    let (book, price, mut who) = (Book::read(BOOK), prices(&Market::korea()), who(want));
    if let Ok(half) = std::env::var("HALF") {
        let half: usize = half.parse().unwrap();
        who = who
            .into_iter()
            .enumerate()
            .filter(|w| w.0 % 2 == half)
            .map(|w| w.1)
            .collect();
    }
    let t = Instant::now();
    let buyers: Vec<Buyer> = (who.par_iter())
        .map(|w| Buyer::new(&w.wearer, w.cores, &w.gems, price, &book, rules[0]))
        .collect();
    println!(
        "{} accounts, {} ways, caps after {:.1?}",
        who.len(),
        book.0.len(),
        t.elapsed()
    );
    let jobs: Vec<(usize, usize, u64)> = (0..who.len())
        .flat_map(|w| (0..rules.len()).flat_map(move |k| (0..plays).map(move |s| (w, k, s))))
        .collect();
    // by price: saved, with luck taken off by the gain at the price of the next gem, and by what gems are worth in the end
    let one = |&(w, k, s): &(usize, usize, u64)| -> [[f64; 3]; AT.len()] {
        let b = Buyer {
            ahead: rules[k],
            caps: buyers[w].caps.clone(),
            ..buyers[w]
        };
        let run = b.run(&who[w].gems, AT[AT.len() - 1], 1000 * w as u64 + s, &AT);
        std::array::from_fn(|i| {
            let mut out = [0.0; 3];
            for x in run.iter().take_while(|x| x.price < AT[i]) {
                let saved = AT[i] * x.gain - x.gold;
                let luck = |f: &dyn Fn(usize) -> f64| {
                    f(x.came) - (0..x.ways.len()).map(|w| x.ways[w].0 * f(w)).sum::<f64>()
                };
                out[0] += saved;
                out[1] += saved - luck(&|w| x.price * x.ways[w].1);
                out[2] += saved - luck(&|w| x.asked[w][i]);
            }
            out
        })
    };
    let all: Vec<_> = jobs.par_iter().with_max_len(1).map(one).collect();
    for (i, g) in AT.iter().enumerate() {
        println!(
            "at {:.0}k a %: saved a account, luck taken off (error), the same in % of the first rule's; error of a play by raw / gain / end price",
            g / 1e3
        );
        let mut base = vec![];
        for (k, rule) in rules.iter().enumerate() {
            let by: Vec<Vec<[f64; 3]>> = (0..who.len())
                .map(|w| {
                    let from = (w * rules.len() + k) * plays as usize;
                    all[from..from + plays as usize]
                        .iter()
                        .map(|x| x[i])
                        .collect()
                })
                .collect();
            let of = |j: usize| -> Vec<(f64, f64)> {
                by.iter()
                    .map(|r| mean_of(&r.iter().map(|x| x[j]).collect::<Vec<_>>()))
                    .collect()
            };
            let n = who.len() as f64;
            let sum = |v: &[(f64, f64)]| {
                (
                    v.iter().map(|x| x.0).sum::<f64>() / n,
                    v.iter().map(|x| x.1 * x.1).sum::<f64>().sqrt() / n,
                )
            };
            let score = of(2);
            if k == 0 {
                base = score.clone();
            }
            // every account counting the same, where there is something to save
            let rel: Vec<f64> = (score.iter().zip(&base))
                .filter(|x| x.1.0 > 0.02 * g)
                .map(|(a, b)| 100.0 * (a.0 / b.0 - 1.0))
                .collect();
            let (raw, gain, end) = (sum(&of(0)), sum(&of(1)), sum(&score));
            let play = (plays as f64).sqrt() * n.sqrt();
            println!(
                "  {:.2} x{:.2}: {:.0} +- {:.0} ({:+.2} +- {:.2}%), by account {:+.2} +- {:.2}%; {:.0} / {:.0} / {:.0}",
                rule.part,
                rule.times,
                end.0,
                end.1,
                100.0 * (end.0 / sum(&base).0 - 1.0),
                100.0 * end.1 * 2f64.sqrt() / end.0,
                mean_of(&rel).0,
                mean_of(&rel).1,
                raw.1 * play,
                gain.1 * play,
                end.1 * play
            );
        }
    }
    println!("{:.1?}", t.elapsed());
}

fn table(name: &str, all: &[(&Who, &[Vec<Stretch>])]) {
    println!("\n{name}: {} accounts", all.len());
    println!("G: % CP, gold, gold per 1% CP, gems bought (epics), net gold of it at G");
    for g in G {
        let runs: Vec<&Vec<Stretch>> = all.iter().flat_map(|a| a.1).collect();
        let sum = |f: &dyn Fn(&Stretch) -> f64| -> (f64, f64) {
            mean_of(
                &runs
                    .iter()
                    .map(|r| r.iter().take_while(|x| x.price < g).map(f).sum::<f64>())
                    .collect::<Vec<_>>(),
            )
        };
        let (gain, gold) = (sum(&|x| x.gain).0, sum(&|x| x.gold).0);
        let gems = sum(&|x| x.gems).0;
        let epics = sum(&|x| {
            if x.rarity == 0 { x.gems } else { 0.0 }
        })
        .0;
        println!(
            "{:>4.1}M: {gain:>5.2}% {gold:>9.0} {:>8.0} {gems:>7.0} ({epics:.0}) {:>9.0}",
            g / 1e6,
            gold / gain,
            g * gain - gold
        );
    }
    // share of the gold by kind up to each G
    for g in G {
        let mut by: Vec<(f64, String)> = vec![];
        for side in 0..2 {
            for base in 0..3 {
                for rarity in 0..3 {
                    let of = |x: &&Stretch| (x.side, x.base, x.rarity) == (side, base, rarity);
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

fn by_price(plays: usize, want: &[f64]) {
    let (book, market, who) = (Book::read(BOOK), market(), who(want));
    let buyers: Vec<Buyer> = (who.par_iter())
        .map(|w| Buyer::new(&w.wearer, w.cores, &w.gems, market, &book, AHEAD))
        .collect();
    let runs: Vec<Vec<Stretch>> = (0..who.len() * plays)
        .into_par_iter()
        .with_max_len(1)
        .map(|i| buyers[i / plays].run(&who[i / plays].gems, G[4] * 1.01, i as u64, &[]))
        .collect();
    let all: Vec<(&Who, &[Vec<Stretch>])> = who.iter().zip(runs.chunks(plays)).collect();
    println!("role CP, what the grid gives in % CP, then by G: % CP, gold, gems");
    for (w, runs) in &all {
        let ln = |gems: &[Vec<Gem>; 2]| 100.0 * Pack::new(&w.wearer, &w.cores, gems).ln_cp();
        print!(
            "{:?} {:.0} {:.1}",
            w.wearer.role,
            w.cp,
            ln(&w.gems) - ln(&[vec![], vec![]])
        );
        for g in G {
            let sum = |f: &dyn Fn(&Stretch) -> f64| {
                let all = runs
                    .iter()
                    .map(|r| r.iter().take_while(|x| x.price < g).map(f).sum::<f64>());
                all.sum::<f64>() / plays as f64
            };
            print!(
                " | {:.2} {:.0} {:.0}",
                sum(&|x| x.gain),
                sum(&|x| x.gold),
                sum(&|x| x.gems)
            );
        }
        println!();
    }
    for role in [Role::Dps, Role::Support] {
        for (low, high) in [(0.0, 1e9), (0.0, 3000.0), (3000.0, 6000.0), (6000.0, 1e9)] {
            let some: Vec<_> = all
                .iter()
                .copied()
                .filter(|w| w.0.wearer.role == role && (low..high).contains(&w.0.cp))
                .collect();
            if !some.is_empty() {
                table(&format!("{role:?}, CP {low} to {high}"), &some);
            }
        }
    }
}

/// What cutting one owned gem of each kind is worth, a mean over the effects it can have: on the grid as it is with none
/// for sale, and at most while buying goes on.
fn stock(g: f64, want: &[f64]) {
    let (book, price) = (Book::read(BOOK), prices(&Market::korea()));
    for w in who(want) {
        let gains = gains(&Pack::new(&w.wearer, &w.cores, &w.gems));
        let cap = Cap::new(&w.wearer, &w.cores, &w.gems, &price, &book, g);
        let rates = cap.rates(&w.gems);
        print!("{:.0}:", w.cp);
        for h in 0..2 {
            for b in 0..3 {
                let now: Vec<f32> = gains[h][b].iter().map(|x| g as f32 * x).collect();
                let last: Vec<f32> = types(b)
                    .gems
                    .iter()
                    .map(|x| cap.worth(h, &rates[h], x) as f32)
                    .collect();
                let of = |r: usize| {
                    [&now, &last]
                        .map(|x| format!("{:.0}", book.worth(b, r, BOUGHT, x).0 / 1e3))
                        .join(" to ")
                };
                print!(" {} {} / {} / {}k,", BASES[h][b], of(0), of(1), of(2));
            }
        }
        println!();
    }
}

/// `quick_gains` against `gains`
fn time() {
    for a in Account::read().iter().filter(|a| !a.held).step_by(3) {
        let a_cp = a.character.cp;
        let (wearer, cores, gems) = worn(&a.character);
        if cores.iter().all(|c| *c == Core::NONE) {
            continue;
        }
        let t = Instant::now();
        let pack = Pack::new(&wearer, &cores, &gems);
        let (packed, t) = (t.elapsed(), Instant::now());
        let one = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap();
        let gains: Vec<Vec<f64>> = one.install(|| {
            (0..6)
                .map(|i| pack.gains(&types(i % 3).gems, i / 3))
                .collect()
        });
        let gained = t.elapsed();
        let fresh = Pack::new(&wearer, &cores, &gems);
        let t = Instant::now();
        let quick: Vec<Vec<f64>> = (0..6)
            .map(|i| fresh.quick_gains(&types(i % 3).gems, i / 3))
            .collect();
        let quickly = t.elapsed();
        let (a, b) = (gains.concat(), quick.concat());
        let of = |f: &dyn Fn(f64, f64) -> f64| -> Vec<f64> {
            a.iter().zip(&b).map(|x| f(*x.0, *x.1)).collect()
        };
        let sum: f64 = a.iter().sum();
        println!(
            "{:.0}: pack {packed:.1?}, gains of all types on one thread {gained:.1?}, quickly {quickly:.1?}: too low by {:.1e}% in all, {:.1e}% CP at most (too high {:.1e}), useful {} or {}, most {:.2}",
            a_cp,
            100.0 * of(&|a, b| a - b).iter().sum::<f64>() / sum,
            of(&|a, b| a - b).into_iter().fold(0.0, f64::max),
            of(&|a, b| b - a).into_iter().fold(0.0, f64::max),
            a.iter().filter(|x| **x > 1e-9).count(),
            b.iter().filter(|x| **x > 1e-9).count(),
            a.iter().copied().fold(0.0, f64::max),
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (rules_, rest): (Vec<&String>, Vec<&String>) =
        args[1..].iter().partition(|x| x.contains(','));
    let n: Vec<f64> = rest.iter().map(|x| x.parse().unwrap()).collect();
    let rule = |x: &&String| {
        let (part, times) = x.split_once(',').unwrap();
        Ahead {
            part: part.parse().unwrap(),
            times: times.parse().unwrap(),
        }
    };
    match &*args[0] {
        "learn" => learn(n[0] as u64),
        "rules" => rules(
            n[0] as u64,
            &rules_.iter().map(rule).collect::<Vec<_>>(),
            &n[1..],
        ),
        "prices" => by_price(n[0] as usize, &n[1..]),
        "cap" => cap(n[0], n[1] as usize, &n[2..]),
        "stock" => stock(n[0], &n[1..]),
        "time" => time(),
        _ => panic!("no such mode"),
    }
}
