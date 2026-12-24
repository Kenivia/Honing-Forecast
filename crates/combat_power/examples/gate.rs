//! Everything together on the test accounts that are not held out (research/combat-power-gate/README.md).
//! `gate runs <plays> <most>`: plays buying astrogems up to a price, for all else to use: json lines on stdout.
//! `gate owned <plays>`: piles of 60 and 12 owned uncut gems cut at several prices of CP: json lines.
//! `gate after <plays> <most>`: what buying costs after a pile. `gate piles <runs file> <plays>`, with `OWNED=<file of
//! owned>`: owned gems in the whole plan, cut by the rule and against the real cost of what is left.
//! `gate swaps <rounds>`: whether the sets of honing are the best with owned stock.
//! `gate stocks <runs file> <rounds> <plays>`: over a wide range of owned stock, what is really paid with it counted
//! and with it ignored, and a bound under both. `EVERY=20` takes every 20th case,
//! `ONLY=2,3` some stocks of `sweep`, `GROWN=1e6` one way of infusing, `PILE=60 OWNED=<file>` with so many uncut gems owned.
//! Threads: `THREADS`, all by default. Each job has one thread of its own, the longest first.
use hf_cp::accounts::Account;
use hf_cp::astrogems::buy::{self, Grid, Kind, Place, Stretch, worn};
use hf_cp::astrogems::{Core, Gem, Wearer};
use hf_cp::gate::*;
use hf_cp::system::{ACCESSORY_CORE, Market, Stock};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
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
    now: Need,
    stages: Vec<Stage>,
}

fn stocks(file: &str, rounds: usize, plays: usize) {
    use Turn::*;
    let accounts = accounts();
    let market = Market::korea();
    // the same characters and stocks whichever accounts are picked
    let free: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let same = |a: &Account, b: &Account| a.character.cp == b.character.cp;
    let place: Vec<u64> = (accounts.iter())
        .map(|a| free.iter().position(|b| same(a, b)).unwrap() as u64)
        .collect();
    let gems = read(file);
    let piles = read_piles();
    let uncut = std::env::var("PILE").map_or(0, |x| x.parse().unwrap());
    let order = [Gems, Slots(true), Slots(false)];
    // infused as they are, and up to a price
    let grown = [0.0, 1e6, 3e6];
    let count = sweep(&accounts[0], 0).len();
    // one account's jobs far apart, as they share the plan without stock
    let mut jobs: Vec<(usize, usize, usize)> = (0..count)
        .flat_map(|s| {
            (0..accounts.len()).flat_map(move |a| (0..grown.len()).map(move |g| (s, a, g)))
        })
        .collect();
    if let Ok(x) = std::env::var("ONLY") {
        let some: Vec<usize> = x.split(',').map(|x| x.parse().unwrap()).collect();
        jobs.retain(|j| some.contains(&j.0));
    }
    if let Ok(x) = std::env::var("GROWN") {
        let price: f64 = x.parse().unwrap();
        jobs.retain(|j| grown[j.2] == price);
    }
    if let Ok(x) = std::env::var("EVERY") {
        let every: usize = x.parse().unwrap();
        jobs = jobs.into_iter().step_by(every).collect();
    }
    let blind: Vec<OnceLock<Planned>> = (0..accounts.len() * grown.len())
        .map(|_| OnceLock::new())
        .collect();
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (s, a, g) = jobs[i];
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
        let mine = (gems.iter()).filter(|g| (g.0 - account.character.cp).abs() < 1e-6);
        let runs = Runs(mine.map(|g| g.1.clone()).collect(), pile);
        let mut slots = slots(&c, &market, true);
        let mut planned = |stock: &Stock| {
            let sure = Sure::new(&c, &market, stock, rounds);
            let (now, stages) = plan(&order, &sure.need, &mut slots, &runs, &market, stock);
            Planned { sure, now, stages }
        };
        let without = blind[a * grown.len() + g].get_or_init(|| planned(&Stock::default()));
        let with = planned(&stock);
        let least = bound(&with.sure, &mut slots, &runs, &market, &stock);
        let planning = t.elapsed().as_secs_f64();
        let mean = |v: &[f64]| {
            let n = v.len() as f64;
            let m = v.iter().sum::<f64>() / n;
            let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
            (m, (var / (n - 1.0)).sqrt())
        };
        let mut paid = vec![];
        for need in [1.0, 4.0, 8.0] {
            let mut go = |p: &Planned, again: (usize, bool)| -> Vec<(f64, f64)> {
                (0..plays)
                    .map(|k| {
                        let mut rng = StdRng::seed_from_u64(7000 + k as u64);
                        play(
                            &c, &market, &stock, &p.stages, &p.sure, &mut slots, &runs, need,
                            again, &mut rng,
                        )
                    })
                    .collect()
            };
            let counted = go(&with, (6, true));
            // planned again after every upgrade only
            let upgrades = go(&with, (6, false));
            let ignored = go(without, (0, false));
            let first = |v: &[(f64, f64)]| v.iter().map(|x| x.0).collect::<Vec<f64>>();
            let saved = |v: &[(f64, f64)]| mean(&v.iter().map(|x| x.1).collect::<Vec<f64>>());
            paid.push(json!({"need": need, "bound": least.at(need), "planned": with.now.at(need),
                "paid": mean(&first(&counted)), "by upgrades": mean(&first(&upgrades)), "again saves": saved(&upgrades), "taps save": saved(&counted), "ignored": mean(&first(&ignored))}));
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

type Uncut = (usize, usize, usize, [usize; 2]);

/// (rarity, side, base, effects) rarest first, about as they come in (user): 1 epic to 2.5 rares to 6 uncommons
fn pile(seed: u64, count: usize) -> Vec<Uncut> {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut pile: Vec<Uncut> = (0..count)
        .map(|i| {
            let x = (i as f64 + 0.5) / count as f64 * 9.5;
            let rarity = (x >= 1.0) as usize + (x >= 3.5) as usize;
            let mut two = [rng.random_range(0..4), rng.random_range(0..3)];
            two[1] += (two[1] >= two[0]) as usize;
            (rarity, rng.random_range(0..2), rng.random_range(0..3), two)
        })
        .collect();
    pile.sort();
    pile
}

/// Cuts a pile, each gem by what a gain is worth (gems cut, % CP gained so far, % CP more): gold, the grid then, and
/// % CP gained after each gem.
fn cut(
    place: &Place,
    gems: &[Vec<Gem>; 2],
    pile: &[Uncut],
    worth: impl Fn(usize, f64, f64) -> f64 + Sync,
    // whether that is the same for every gem
    same: bool,
    seed: u64,
) -> (f64, Grid, Vec<f64>) {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut grid = place.grid(gems);
    let (start, mut gold, mut gained) = (grid.ln_cp, 0.0, vec![]);
    let mut made: HashMap<(usize, usize), _> = HashMap::new();
    for (i, &(rarity, side, base, two)) in pile.iter().enumerate() {
        let now = 100.0 * (grid.ln_cp - start);
        let worth = |x: f64| worth(i, now, x);
        if !same {
            made.clear();
        }
        let c = (made.entry((side, base)))
            .or_insert_with(|| buy::cutter(&grid.gains[side][base], base, &worth, true));
        c.start(rarity, two);
        let cut = c.play(rng.random());
        gold += cut.gold;
        if cut.worth > 0.0 {
            let mut gems = grid.gems.clone();
            gems[side].push(cut.gem.unwrap());
            grid = place.grid(&gems);
            made.clear();
        }
        gained.push(100.0 * (grid.ln_cp - start));
    }
    (gold, grid, gained)
}

fn place<'a>(p: &'a (Wearer, [Core; 6], [Vec<Gem>; 2])) -> Place<'a> {
    Place {
        wearer: &p.0,
        cores: p.1,
        prices: buy::prices(&Market::korea()),
        seen: |g| g,
        keep: 4,
        near: true,
    }
}

/// accounts with a core, those slow with gems first
fn with_cores() -> Vec<(Account, (Wearer, [Core; 6], [Vec<Gem>; 2]))> {
    let all = accounts().into_iter().map(|a| {
        let worn = worn(&a.character);
        (a, worn)
    });
    let mut all: Vec<_> = (all.filter(|a| a.1.1.iter().any(|c| *c != Core::NONE))).collect();
    all.sort_by_key(|a| ![1979.0, 3072.0].contains(&a.0.character.cp.round()));
    all
}

/// Piles of owned uncut gems cut at several prices of CP, rarest first: gold and % CP of each play.
fn owned(plays: usize) {
    let all = with_cores();
    const AT: [f64; 7] = [3e4, 7e4, 1.5e5, 3e5, 7e5, 1.5e6, 4e6];
    let jobs = all.len() * 2 * AT.len() * plays;
    let out = Mutex::new(());
    work(jobs, |i| {
        let (i, k) = (i / plays, i % plays);
        let (i, at) = (i / AT.len(), AT[i % AT.len()]);
        let ((account, worn), count) = (&all[i / 2], [60, 12][i % 2]);
        let seed = 1000 * account.character.cp as u64 + k as u64;
        let t = Instant::now();
        let gems = pile(seed, count);
        // the same pile at every price
        let (gold, _, gained) = cut(&place(worn), &worn.2, &gems, |_, _, x| at * x, true, seed);
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": account.character.cp, "pile": count, "at": at, "play": k, "gold": gold,
                "gain": gained.last(), "seconds": t.elapsed().as_secs_f64()})
        );
    });
}

/// After a pile of 60 cut at 300k a % CP: what buying really costs from there, against going on in the runs of
/// `read` from what the pile gave.
fn after(plays: usize, most: f64) {
    let all = with_cores();
    let out = Mutex::new(());
    work(all.len() * plays, |i| {
        let ((account, worn), k) = (&all[i / plays], i % plays);
        let seed = 1000 * account.character.cp as u64 + k as u64;
        let place = place(worn);
        let (_, grid, gained) = cut(
            &place,
            &worn.2,
            &pile(seed, 60),
            |_, _, x| 3e5 * x,
            true,
            seed,
        );
        let run: Vec<_> = (place.run(&grid, most, seed).iter())
            .map(|s| json!([s.price, s.from, s.gain]))
            .collect();
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": account.character.cp, "gain": gained.last(), "run": run})
        );
    });
}

/// Owned gems in the whole plan, characters infused to 1M: planned with the pile, and paid with it cut at one price
/// by the rule, or each gem against what is really still to pay.
fn piles(file: &str, plays: usize) {
    let all = with_cores();
    let (gems, piles) = (read(file), read_piles());
    let market = Market::korea();
    let mut jobs = vec![];
    for need in [1.0, 4.0, 8.0] {
        for count in [60, 12] {
            for western in [false, true] {
                jobs.extend((0..all.len()).map(|a| (a, need, count, western)));
            }
        }
    }
    // the slow ones are first in `all`
    jobs.sort_by_key(|j| (j.0 > 1, j.2 == 12));
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, need, count, western) = jobs[i];
        let (account, worn) = &all[a];
        let cp = account.character.cp;
        let place = place(worn);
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
        let sure = Sure::new(&c, &market, &stock, 8);
        let order = [Turn::Slots(true), Turn::Slots(false)];
        let none = Runs(vec![], vec![]);
        let mut slots = slots(&c, &market, true);
        let after = plan(&order, &sure.need, &mut slots, &none, &market, &stock).0;
        let mine = gems.iter().filter(|g| (g.0 - cp).abs() < 1e-6);
        let runs = Runs(
            mine.map(|g| g.1.clone()).collect(),
            piles[&(count, key(cp))].clone(),
        );
        let bought = runs.bought(&after);
        let with = runs.over(&after, &bought);
        let at = runs.1[runs.price(&bought, need)].0;
        let go: Vec<_> = (0..runs.0.len())
            .map(|r| runs.go(r, &after, need))
            .collect();
        // gold once a pile is cut
        let rest = |gained: f64| {
            let of = |r: usize| {
                let (gold, gained) = runs.play(r, &go[r].0, true, gained);
                gold + after.at(need - gained)
            };
            (0..runs.0.len()).map(of).sum::<f64>() / runs.0.len() as f64
        };
        let left = |gained: f64| {
            let x = gained / STEP;
            let of = |i: usize| {
                go.iter().map(|g| g.1.get(i).unwrap_or(&0.0)).sum::<f64>() / go.len() as f64
            };
            of(x as usize) * (1.0 - x.fract()) + of(x as usize + 1) * x.fract()
        };
        let seed = |k: usize| 1000 * cp as u64 + k as u64;
        // what the gems after each still give, by other piles
        let mut later = vec![0.0; count];
        for k in 0..6 {
            let some = seed(500 + k);
            let gained = cut(
                &place,
                &worn.2,
                &pile(some, count),
                |_, _, x| at * x,
                true,
                some,
            )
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
                    let (gold, _, gained) = cut(&place, &worn.2, &gems, worth, !real, seed(k));
                    let gained = gained[count - 1];
                    (gold + rest(gained), gold, gained)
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

/// How much cheaper honing and purchases get if the plan's levels are swapped about: whether its sets are the best.
fn swaps(rounds: usize) {
    let accounts = accounts();
    let market = Market::korea();
    let count = sweep(&accounts[0], 0).len();
    let out = Mutex::new(());
    work(accounts.len() * count, |i| {
        let (a, s) = (i / count, i % count);
        let c = &accounts[a].character;
        let (shape, size, stock) = sweep(&accounts[a], 100 + a as u64).swap_remove(s);
        if shape == "cores only" {
            return;
        }
        let sure = Sure::new(c, &market, &stock, rounds);
        for need in [0.5, 1.0, 2.0, 4.0, 8.0] {
            let (plan, swapped) = sure.swapped(c, &market, &stock, need);
            let _lock = out.lock().unwrap();
            println!(
                "{}",
                json!({"cp": c.cp, "shape": shape, "size": size, "need": need, "plan": plan,
                "swapped": swapped, "bound": sure.bound.at(need)})
            );
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let number = |i: usize| args[i].parse::<f64>().unwrap();
    match &*args[0] {
        "runs" => runs(number(1) as usize, number(2)),
        "swaps" => swaps(number(1) as usize),
        "owned" => owned(number(1) as usize),
        "after" => after(number(1) as usize, number(2)),
        "piles" => piles(&args[1], number(2) as usize),
        _ => stocks(&args[1], number(2) as usize, number(3) as usize),
    }
    eprintln!("{:.0?}", t.elapsed());
}
