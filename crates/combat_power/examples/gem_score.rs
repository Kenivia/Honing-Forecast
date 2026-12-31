//! Buying astrogems from every strength of grid, from bare to perfect (research/combat-power-gate/README.md, "Buying
//! astrogems"). `ONLY=Dps epic,account`: rungs with one of these in their name.
//! `time`: what a gem that is kept takes, by part. `cost <book> <runs>`: what made-up targets cost, by each rule and by the one a plan picks.
//! `learn <book> <to> <rounds> <plays>`: adds ways to cut where a book is short, and keeps the tables it solved for
//! `thin <book> <to> <tables>..`: the ways that matter, the most useful ones first.
use hf_cp::accounts::Account;
use hf_cp::astrogems::buy::{Prices, prices, worn};
use hf_cp::astrogems::packer::Pack;
use hf_cp::astrogems::run::{ASKED, Buyer, Own, RULES, Rule};
use hf_cp::astrogems::ways::*;
use hf_cp::astrogems::{Core, Gem, Wearer, account};
use hf_cp::gate::{Need, Played, Runs, STEP};
use hf_cp::system::Market;
use hf_cp::tables::Role;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde_json::json;
use std::time::Instant;

/// A starting grid: who wears it, its cores and its gems.
struct Start {
    name: String,
    wearer: Wearer,
    cores: [Core; 6],
    gems: [Vec<Gem>; 2],
}

/// the last has cores of all grades, and an empty place
const GRADES: [&str; 5] = ["epic", "legendary", "relic", "ancient", "mixed"];

/// the best gem of a base cost (8, 9, 10)
fn perfect(base: usize) -> Gem {
    // the two effects of the wearer that it can have
    let on = [[0, 1], [0, 2], [1, 2]][base];
    let mut st = [0; 3];
    on.iter().for_each(|k| st[*k] = 5);
    Gem {
        req: 3 + base as u32,
        pt: 5,
        st,
    }
}

/// Every strength of grid there can be, for both roles: cores of each grade, with no gems, the best of ever more random
/// ones, and perfect ones, all or all but one level.
fn ladder() -> Vec<Start> {
    let accounts = Account::read();
    let mut all = vec![];
    for role in [Role::Dps, Role::Support] {
        // a middling character of the role
        let mut mine: Vec<&Account> = accounts
            .iter()
            .filter(|a| !a.held && a.character.role() == role)
            .collect();
        mine.sort_by(|a, b| a.character.cp.total_cmp(&b.character.cp));
        let c = &mine[mine.len() / 2].character;
        let chaos = match role {
            Role::Dps => ["현란한 공격", "불타는 일격", "흡수의 일격"],
            Role::Support => ["신념의 강화", "낙인의 흔적", "강철의 흔적"],
        };
        let [x, y, z] = chaos;
        for (grade, name) in GRADES.iter().enumerate() {
            let wearer = || Wearer::new(role, c.total() - c.grid(), c.orb());
            let w = wearer();
            let names = ["질서 해", "질서 달", "질서 별", x, y, z];
            let cores: [Core; 6] = std::array::from_fn(|c| match (grade, c) {
                (4, 5) => Core::NONE,
                (4, _) => w.core(names[c], [3, 0, 2, 1, 3][c]),
                _ => w.core(names[c], grade),
            });
            let mut add = |gems: &str, g: [Vec<Gem>; 2]| {
                all.push(Start {
                    name: format!("{role:?} {name} {gems}"),
                    wearer: wearer(),
                    cores,
                    gems: g,
                })
            };
            add("none", [vec![], vec![]]);
            for pool in [12, 40, 200] {
                add(&format!("best of {pool}"), account(&w, &cores, pool, 1));
            }
            // as good as the willpower of the cores allows, less so many levels anywhere
            let full = |short: usize| {
                let mut rng = StdRng::seed_from_u64(short as u64);
                let mut g = [0, 1].map(|_| (0..12).map(|i| perfect(i % 2)).collect::<Vec<_>>());
                for _ in 0..short {
                    let gem = &mut g[rng.random_range(0..2)][rng.random_range(0..12)];
                    match rng.random_range(0..4) {
                        0 => gem.req += 1,
                        1 => gem.pt -= 1,
                        k => {
                            let mut on = gem.st.iter_mut().filter(|x| **x > 0);
                            if let Some(x) = on.nth(k - 2) {
                                *x -= 1;
                            }
                        }
                    }
                }
                g
            };
            add("perfect less 24", full(24));
            add("perfect less 6", full(6));
            add("nearly perfect", full(1));
            add("perfect", full(0));
        }
    }
    // and the real ones that are not held out
    for a in accounts.iter().filter(|a| !a.held) {
        let (wearer, cores, gems) = worn(&a.character);
        if cores.iter().any(|c| *c != Core::NONE) {
            let name = format!("account {:.0}", a.character.cp);
            all.push(Start {
                name,
                wearer,
                cores,
                gems,
            });
        }
    }
    all
}

/// those rungs that are asked for
fn rungs() -> Vec<Start> {
    let only = std::env::var("ONLY").unwrap_or_default();
    let words: Vec<&str> = only.split(',').collect();
    let mut all = ladder();
    all.retain(|s| words.iter().any(|w| s.name.contains(w)));
    all
}

fn time(book: &str) {
    let (book, prices) = (Book::read(book), prices(&Market::korea()));
    println!("{} ways", book.0.len());
    println!(
        "ms: {:>32} | prices | a kept gem | grid, gains, best way",
        ""
    );
    for s in rungs() {
        let ms = |t: Instant| 1e3 * t.elapsed().as_secs_f64();
        let t = Instant::now();
        let mut buyer = Buyer::new(&s.wearer, s.cores, &s.gems, prices, &book);
        let caps = ms(t);
        for rule in RULES {
            buyer.rule = rule;
            let mut seen = vec![];
            let t = Instant::now();
            let run = buyer.run_seen(&s.gems, 5e6, 7, &ASKED, &mut |n| seen.push(n.held.clone()));
            let (kept, whole) = (run.len(), ms(t));
            let mut part = [0.0; 3];
            for i in 1..seen.len() {
                let t = Instant::now();
                let pack = seen[i - 1].pack.near(&seen[i].gems);
                part[0] += ms(t);
                let t = Instant::now();
                let gains = gains(&pack);
                part[1] += ms(t);
                let t = Instant::now();
                std::hint::black_box(book.even(&gains, &prices));
                part[2] += ms(t);
            }
            let each = |x: f64| x / kept.max(1) as f64;
            println!(
                "{:>36} {rule:4?} | {caps:6.0} | {kept:3} kept, {:5.1} | {:5.1?}",
                s.name,
                each(whole),
                part.map(each)
            );
        }
    }
}

/// gold still to pay by % CP: rising, around this much for 1% halfway to `far`
fn after(price: f64, far: f64) -> Need {
    let of = |i: usize| i as f64 * STEP * price * (0.5 + i as f64 * STEP / far);
    Need((0..Need::len(far + 1.0)).map(of).collect(), vec![])
}

/// What made-up targets cost by a book from every rung (`ONLY`): four times by so many runs each, their mean and its error.
/// What CP costs elsewhere is made to rise, around a price that makes gems worth buying there.
fn cost(book: &str, runs: u64) {
    let (book, market) = (Book::read(book), Market::korea());
    let prices = prices(&market);
    let only = std::env::var("ONLY").unwrap_or_default();
    let words: Vec<&str> = only.split(',').collect();
    let all: Vec<Start> = ladder()
        .into_iter()
        .filter(|s| words.iter().any(|w| s.name.contains(w)))
        .collect();
    all.par_iter().with_max_len(1).for_each(|s| {
        let t = Instant::now();
        let mut buyer = Buyer::new(&s.wearer, s.cores, &s.gems, prices, &book);
        buyer.far = 10.0;
        let pack = Pack::new(&s.wearer, &s.cores, &s.gems);
        // the same whatever the book: by what a first gem comes to, to a third of a power of ten
        // by the plain rule, so that rules are compared on the same targets
        let rule = std::mem::replace(&mut buyer.rule, Rule::Now);
        let first = buyer.next(&s.gems, pack, 1e6, f64::INFINITY).map_or(f64::INFINITY, |n| n.buy.price);
        buyer.rule = rule;
        let base = 10f64.powf((3.0 * first.log10()).round() / 3.0);
        if !first.is_finite() {
            return;
        }
        for target in [1.0, 4.0, 8.0] {
            buyer.far = target;
            // by batch and rule: the best for a target is picked by one batch and judged by another
            let batches: Vec<Vec<Runs>> = (0..4u64)
                .into_par_iter()
                .map(|b| {
                    let all = buyer.played(&s.gems, Own::default(), 40.0 * base, (runs, 0), 100 + b);
                    let one = |[plan, play]: [Vec<_>; 2]| Runs { by: vec![Played::new(plan, play)], ..Default::default() };
                    all.into_iter().map(one).collect()
                })
                .collect();
            for times in [2.0, 6.0, 20.0] {
                let after = after(times * base, 8.0);
                let all: Vec<Vec<f64>> = batches.iter().map(|b| b.iter().map(|r| r.over(&after).at(target)).collect()).collect();
                let pick = |v: &Vec<f64>| (0..v.len()).min_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap();
                let v: Vec<f64> = (0..4).map(|b| all[(b + 1) % 4][pick(&all[b])]).collect();
                let mean = v.iter().sum::<f64>() / 4.0;
                let error = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 12.0).sqrt();
                let sets: Vec<f64> = (0..RULES.len()).map(|k| (all.iter().map(|b| b[k]).sum::<f64>() / 4.0).round()).collect();
                println!("{}", json!({"start": s.name, "first": first, "price": times * base, "target": target, "gold": mean, "error": error, "without": after.at(target), "seconds": t.elapsed().as_secs_f64(), "sets": sets}));
            }
        }
    });
}

/// How far the book is under the best cut, solved, on the way from every rung by all rules, and ways added where it is: from a
/// book into another file, the tables solved beside it. Half at prices of their own.
fn learn(from: &str, to: &str, rounds: u64, plays: u64) {
    let (mut book, market) = (Book::read(from), Market::korea());
    let all = rungs();
    let salt = 1_000_000 * book.0.len() as u64;
    let shop = |i: usize, own: u64| -> Prices {
        let mut rng = StdRng::seed_from_u64(salt + own * 1000 + i as u64);
        match own {
            0 => prices(&market),
            _ => prices(&market.shuffled(&mut rng, 3.0)),
        }
    };
    let mut tables = Vec::<f32>::new();
    for round in 0..rounds {
        let t = Instant::now();
        let of = |(i, play): (usize, u64)| {
            let s = &all[i];
            let mut rng = StdRng::seed_from_u64(salt + 1000 * round + play ^ (i as u64) << 32);
            let shop = shop(i, play % 2 * (1 + round % 3));
            let mut buyer = Buyer::new(&s.wearer, s.cores, &s.gems, shop, &book);
            buyer.rule = RULES[rng.random_range(0..3)];
            let first = buyer.next(
                &s.gems,
                Pack::new(&s.wearer, &s.cores, &s.gems),
                1e6,
                f64::INFINITY,
            );
            let most = first.map_or(0.0, |n| 4.0 * n.buy.price).max(3e6);
            let mut seen = vec![];
            buyer.run_seen(&s.gems, most, rng.random(), &[], &mut |n| {
                seen.push((n.worth.clone(), n.buy.price))
            });
            if seen.is_empty() {
                return None;
            }
            // one grid of the way, and one kind of gem that is about as good as the best there
            let g = &seen[rng.random_range(0..seen.len())].0;
            let mut kinds = vec![];
            for (h, base, rarity) in (0..18).map(|i| (i / 9, i / 3 % 3, i % 3)) {
                let gold = |w: &Way| shop[h][base][rarity] + w.gold[BOUGHT];
                let costs = book
                    .of(base, rarity)
                    .map(|w| gold(w.1) / w.1.mean(BOUGHT, &g[h][base]));
                kinds.push((costs.fold(f64::INFINITY, f64::min), h, base, rarity));
            }
            let least = kinds.iter().map(|k| k.0).fold(f64::INFINITY, f64::min);
            kinds.retain(|k| k.0 < 1.3 * least);
            let (even, h, base, rarity) = kinds[rng.random_range(0..kinds.len())];
            // where buying just pays, or up to 4 times that
            let at = even * 4f64.powf(rng.random::<f64>().powi(3));
            let worth: Vec<f64> = g[h][base].iter().map(|x| at * *x as f64).collect();
            let x: Vec<f32> = worth.iter().map(|x| *x as f32).collect();
            let known = book.worth(base, rarity, BOUGHT, &x).0;
            let way = Way::best(base, rarity, &worth);
            let (best, price) = (
                way.mean(BOUGHT, &x) - way.gold[BOUGHT],
                shop[h][base][rarity],
            );
            let short = (best - known) / (price + way.gold[BOUGHT]);
            let table = [
                i as f32,
                base as f32,
                rarity as f32,
                price as f32,
                best as f32,
            ];
            Some((
                i,
                even,
                short,
                way,
                table.into_iter().chain(x).collect::<Vec<f32>>(),
            ))
        };
        let jobs: Vec<(usize, u64)> = (0..all.len())
            .flat_map(|i| (0..plays).map(move |p| (i, p)))
            .collect();
        let found: Vec<_> = jobs
            .into_par_iter()
            .with_max_len(1)
            .filter_map(of)
            .collect();
        for (i, s) in all.iter().enumerate() {
            let mine: Vec<_> = found.iter().filter(|f| f.0 == i).collect();
            let mean = |of: &dyn Fn(usize) -> f64| {
                (0..mine.len()).map(of).sum::<f64>() / mine.len() as f64
            };
            let (price, short) = (mean(&|k| mine[k].1) / 1e6, 100.0 * mean(&|k| mine[k].2));
            println!(
                "{:>36}: {price:5.1}M for 1%, short by {short:5.2}% of a gem",
                s.name
            );
        }
        let short = found.iter().map(|f| f.2).sum::<f64>() / found.len() as f64;
        for (_, _, short, way, table) in found {
            tables.extend(table);
            if short > 0.003 {
                book.0.push(way);
            }
        }
        println!(
            "round {round}: short by {:.2}% on average, now {} ways, {:.0?}",
            100.0 * short,
            book.0.len(),
            t.elapsed()
        );
        book.save(to);
        let bytes: Vec<u8> = tables.iter().flat_map(|x| x.to_le_bytes()).collect();
        std::fs::write(format!("{to}.tables"), bytes).unwrap();
    }
}

/// numbers a table has in front of its gold by type: rung, base, rarity, price, the most it can bring
const HEAD: usize = 5;

/// Puts the ways of a book in the order that serves best the fewer are used, by half of the tables that `learn` solved, and
/// leaves out those that add next to nothing. How far it is short by number of ways, on the other half. `ALL=1`: by all;
/// `MOST=2000`: so many at most.
fn thin(from: &str, tables: &[String], to: &str) {
    let book = Book::read(from);
    let n = types(0).gems.len();
    let step = if std::env::var("ALL").is_ok() { 1 } else { 2 };
    let most = std::env::var("MOST").map_or(usize::MAX, |x| x.parse().unwrap());
    let bytes: Vec<u8> = tables
        .iter()
        .flat_map(|f| std::fs::read(f).unwrap())
        .collect();
    let all: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    let all: Vec<&[f32]> = all.chunks_exact(HEAD + n).collect();
    // by kind: its ways, and how far each is short on every table of it, in parts of what a gem costs
    let kinds: Vec<(Vec<usize>, Vec<Vec<f32>>)> = (0..9)
        .into_par_iter()
        .map(|k| {
            let ways: Vec<usize> = book.of(k / 3, k % 3).map(|w| w.0).collect();
            let mine = all
                .iter()
                .filter(|t| (t[1], t[2]) == ((k / 3) as f32, (k % 3) as f32));
            let short = |t: &&[f32]| -> Vec<f32> {
                let of = |i: &usize| {
                    let w = &book.0[*i];
                    let net = w.mean(BOUGHT, &t[HEAD..]) - w.gold[BOUGHT];
                    ((t[4] as f64 - net) / (t[3] as f64 + w.gold[BOUGHT])).clamp(0.0, 1.0) as f32
                };
                ways.iter().map(of).collect()
            };
            let short: Vec<Vec<f32>> = mine.map(|t| short(t)).collect();
            (ways, short)
        })
        .collect();
    // the least so far, by kind and table
    let mut now: Vec<Vec<f32>> = kinds.iter().map(|k| vec![1.0; k.1.len()]).collect();
    // by kind, what every way would take off now; only that of the kind chosen last has changed
    let gain = |k: usize, now: &Vec<f32>| -> (f64, usize) {
        let of = |w: usize| {
            let some = kinds[k].1.iter().zip(now).step_by(step);
            some.map(|(t, n)| (n - t[w]).max(0.0) as f64).sum::<f64>()
        };
        let all = (0..kinds[k].0.len()).into_par_iter().map(|w| (of(w), w));
        all.reduce(|| (0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
    };
    let mut best: Vec<(f64, usize)> = (0..9).map(|k| gain(k, &now[k])).collect();
    let mut order = vec![];
    let told = |count: usize, now: &Vec<Vec<f32>>| {
        let half = |h: usize| -> Vec<f32> {
            now.iter()
                .flat_map(|n| n.iter().skip(h).step_by(2).copied())
                .collect()
        };
        let mut v = half(1);
        v.sort_by(f32::total_cmp);
        let mean = |v: &[f32]| 100.0 * v.iter().sum::<f32>() / v.len() as f32;
        println!(
            "{count:5} ways: short by {:.2}% of a gem on others ({:.2}% on those chosen by), worst tenth over {:.2}%, {:.1}% at most",
            mean(&v),
            mean(&half(0)),
            100.0 * v[v.len() * 9 / 10],
            100.0 * v[v.len() - 1]
        );
    };
    println!("{} ways, {} tables", book.0.len(), all.len());
    loop {
        let k = (0..9)
            .max_by(|a, b| best[*a].0.total_cmp(&best[*b].0))
            .unwrap();
        let (off, w) = best[k];
        // under a thousandth of a gem on one table
        if off < 1e-3 || order.len() == most {
            break;
        }
        order.push(kinds[k].0[w]);
        (now[k].iter_mut().zip(&kinds[k].1)).for_each(|(n, t)| *n = n.min(t[w]));
        best[k] = gain(k, &now[k]);
        if [25, 50, 100, 200, 400, 800, 1600].contains(&order.len()) {
            told(order.len(), &now);
        }
    }
    told(order.len(), &now);
    Book(order.iter().map(|i| book.0[*i].clone()).collect()).save(to);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args[i].parse().unwrap();
    match &*args[0] {
        "time" => time(&args[1]),
        "cost" => cost(&args[1], number(2)),
        "learn" => learn(&args[1], &args[2], number(3), number(4)),
        "thin" => thin(&args[1], &args[3..], &args[2]),
        x => panic!("no mode {x}"),
    }
}
