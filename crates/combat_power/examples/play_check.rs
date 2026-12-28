//! Whether plays with their luck taken off are right, and how much less noise they have (research/combat-power-gate/
//! README.md, "Judging a policy").
//! `every <runs file>`: small cases, every way a play can go: the mean score must be the mean gold, with good and
//! with senseless guesses, and must not be with slightly wrong chances.
//! `noise <runs file> <plays>`: whole plays on the test accounts; `NEED=4`, `WAY=groups` for one target and one way of
//! planning again. The plays are set beforehand: stopping by time favours cases of short plays, so of cheap ones.
//! `error <runs file>`: how much the luck of the gem runs leaves in a plan: the same accounts planned by either half of them.
use hf_cp::accounts::Account;
use hf_cp::gate::*;
use hf_cp::luck::{Luck, Spoil, every};
use hf_cp::system::{Market, Stock};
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

const WAYS: [(&str, (usize, Within)); 5] = [
    ("kept", (0, Within::Never)),
    ("upgrades", (6, Within::Never)),
    ("streaks", (6, Within::Streak)),
    ("taps", (6, Within::Tap)),
    ("groups", (6, Within::Groups)),
];

/// a part of the account's "enough"
fn owned(a: &Account, part: f64) -> Stock {
    let s = a
        .stocks
        .iter()
        .find(|s| s.name == "enough")
        .unwrap()
        .stock();
    Stock(s.0.map(|x| x * part))
}

fn small(file: &str) {
    let most: f64 = std::env::var("MOST").map_or(12.0, |x| x.parse().unwrap());
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let (market, gems) = (Market::korea(), Runs::read(file));
    // what is played, % CP, part of "enough" owned
    let turns: [(&str, &[Turn]); 5] = [
        ("honing", &[]),
        ("accessories", &[Turn::Slots(false)]),
        ("relic, seal", &[Turn::Slots(true)]),
        ("gems", &[Turn::Gems, Turn::Slots(false)]),
        ("honing first", &[Turn::Honing, Turn::Slots(false)]),
    ];
    let mut jobs = vec![];
    for a in (0..accounts.len()).step_by(4) {
        for t in 0..turns.len() {
            if std::env::var("TURNS").is_ok_and(|x| !x.contains(&t.to_string())) {
                continue;
            }
            // with cores for many infusions, else none is worth it here
            let parts = [[0.0, 0.1, 0.5], [0.5, 2.0, 5.0]][(t == 1 || t == 2) as usize];
            for part in parts {
                jobs.extend((0..WAYS.len()).map(|w| (a, t, part, w)));
            }
        }
    }
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, t, part, w) = jobs[i];
        // the replanning is the honing's, and only groups can go first
        if t > 0 && w > 0 && w != 4 || t == 4 && w == 0 {
            return;
        }
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = infused(&accounts[a].character, &market, 3e6, &mut rng);
        let stock = owned(&accounts[a], part);
        let mut sure = Sure::new(&c, &market, &stock, 2, 8.0);
        if w == 4 {
            sure = sure.tabled(&c, &market, &stock, 2);
        }
        let mut slots = slots(&c, &market, true);
        let runs = match t {
            3 => gems
                .get(&(accounts[a].character.cp.round() as i64))
                .cloned()
                .unwrap_or_default(),
            _ => Runs::default(),
        };
        let stages = plan(turns[t].1, &sure, &mut slots, &runs, &market, &stock).1;
        for need in [0.3, 1.0] {
            let start = Instant::now();
            // ever longer plays, as far as there is time
            for limit in 1.. {
                let (mut ways, mut all) = (0, true);
                let mut off = vec![];
                let (mut raw, mut total, mut worst) = (0.0, 0.0, 0.0f64);
                for spoil in [Spoil::No, Spoil::Guess, Spoil::Chance] {
                    let (mut p, mut gold, mut score) = (0.0, 0.0, 0.0);
                    ways = 0;
                    let game = |luck: &mut Luck| {
                        let again = WAYS[w].1;
                        play(
                            &c, &market, &stock, &stages, &sure, &mut slots, &runs, need, again,
                            luck,
                        )
                    };
                    all &= every(limit, spoil, game, |q, paid, _| {
                        p += q;
                        gold += q * paid.gold;
                        score += q * paid.score;
                        ways += 1;
                        start.elapsed().as_secs_f64() < most
                    });
                    if !all {
                        break;
                    }
                    worst = worst.max((p - 1.0).abs());
                    off.push(score - gold);
                    (raw, total) = (gold, total + p);
                }
                if !all {
                    break;
                }
                let _lock = out.lock().unwrap();
                println!(
                    "{}",
                    json!({"cp": accounts[a].character.cp, "turns": turns[t].0, "owned": part, "way": WAYS[w].0,
                        "need": need, "limit": limit, "ways": ways, "gold": raw, "chance off": worst,
                        "off": off[0], "off, bad guesses": off[1], "off, wrong chances": off[2]})
                );
                if start.elapsed().as_secs_f64() > most / 8.0 || ways > 3000 || limit > 12 {
                    break;
                }
            }
        }
    });
}

fn noise(file: &str, count: u64) {
    let only = |k: &str, v: &str| std::env::var(k).map_or(true, |x| x == v);
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let (market, gems) = (Market::korea(), Runs::read(file));
    let every: usize = std::env::var("EVERY").map_or(1, |x| x.parse().unwrap());
    let mut jobs = vec![];
    for (s, part) in [0.0, 0.3, 1.0, 3.0].into_iter().enumerate() {
        jobs.extend(
            (0..accounts.len())
                .skip(s % every)
                .step_by(every)
                .map(|a| (a, part)),
        );
    }
    // one account by CP, and other luck
    if let Ok(x) = std::env::var("CP") {
        let cp: f64 = x.parse().unwrap();
        jobs = (0..accounts.len())
            .filter(|a| accounts[*a].character.cp.round() == cp)
            .flat_map(|a| [0.0, 0.3, 1.0, 3.0].map(|part| (a, part)))
            .collect();
    }
    let other: u64 = std::env::var("LUCK").map_or(0, |x| x.parse().unwrap());
    let out = Mutex::new(());
    work(jobs.len(), |i| {
        let (a, part) = jobs[i];
        let mut rng = StdRng::seed_from_u64(a as u64);
        let c = infused(&accounts[a].character, &market, 1e6, &mut rng);
        let stock = owned(&accounts[a], part);
        let runs = gems
            .get(&(accounts[a].character.cp.round() as i64))
            .cloned()
            .unwrap_or_default();
        let mut slots = slots(&c, &market, true);
        // honing by groups has a plan of its own
        let sure = Sure::new(&c, &market, &stock, 6, 8.0);
        let sures = [sure.clone(), sure.tabled(&c, &market, &stock, 6)];
        let all = [0, 1].map(|k| plans(&sures[k], &mut slots, &runs, &market, &stock));
        let mut rows = vec![];
        let names: Vec<_> = (slots.iter()).map(|s| (s.name, s.treasure)).collect();
        // what `along` goes by
        let turns = |s: &Stage| -> Vec<&str> {
            match s.turn {
                Turn::Honing => vec![],
                Turn::Gems => vec!["gems"],
                Turn::Slots(t) => (names.iter().filter(|n| n.1 == t).map(|n| n.0)).collect(),
            }
        };
        for need in [1.0, 4.0, 8.0] {
            if !only("NEED", &need.to_string()) {
                continue;
            }
            let case = other << 32 | (i as u64) << 8 | need as u64;
            for (name, again) in WAYS {
                if !only("WAY", name) {
                    continue;
                }
                let t = Instant::now();
                let by = (again.1 == Within::Groups) as usize;
                let (sure, own) = (&sures[by], &mut slots);
                let (planned, stages) =
                    chosen(&c, &market, &stock, &all[by], sure, own, &runs, need, again);
                let mut plays = vec![];
                let mut along: Vec<Vec<f64>> = vec![];
                let mut back = vec![];
                for k in 0..count {
                    let luck = &mut Luck::new(case, k);
                    let p = play(
                        &c, &market, &stock, stages, sure, &mut slots, &runs, need, again, luck,
                    );
                    plays.push([p.gold, p.score, p.saved]);
                    along.push(p.along);
                    back.push(p.back);
                }
                let turns: Vec<&str> = stages.iter().flat_map(turns).collect();
                rows.push(json!({"need": need, "way": name, "planned": planned, "turns": turns,
                    "seconds": t.elapsed().as_secs_f64(), "plays": plays, "along": along, "back": back}));
            }
        }
        let _lock = out.lock().unwrap();
        println!(
            "{}",
            json!({"cp": accounts[a].character.cp, "owned": part, "rows": rows})
        );
    });
}

fn error(file: &str) {
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let (market, gems) = (Market::korea(), Runs::read(file));
    let jobs: Vec<(usize, f64)> = (0..accounts.len())
        .filter(|a| gems.contains_key(&(accounts[*a].character.cp.round() as i64)))
        .flat_map(|a| [0.0, 1.0].map(|part| (a, part)))
        .collect();
    let out = Mutex::new(vec![]);
    work(jobs.len(), |i| {
        let (a, part) = jobs[i];
        let c = infused(
            &accounts[a].character,
            &market,
            1e6,
            &mut StdRng::seed_from_u64(a as u64),
        );
        let stock = owned(&accounts[a], part);
        let one = &gems[&(accounts[a].character.cp.round() as i64)];
        let halves = |r: &Played| Played::new(r.play.clone(), r.plan.clone());
        let other = Runs {
            by: one.by.iter().map(halves).collect(),
            ..Default::default()
        };
        let sure = Sure::new(&c, &market, &stock, 6, 8.0);
        let mut slots = slots(&c, &market, true);
        let [x, y] =
            [one, &other].map(|r| plan(&ORDERS[0], &sure, &mut slots, r, &market, &stock).0);
        let of = |need: f64| 100.0 * (x.at(need) / y.at(need) - 1.0) / 2f64.sqrt();
        out.lock().unwrap().push([1.0, 4.0, 8.0].map(of));
    });
    let all = out.into_inner().unwrap();
    if std::env::var("LIST").is_ok() {
        println!("{all:.2?}");
    }
    for (k, need) in [1, 4, 8].into_iter().enumerate() {
        let mut v: Vec<f64> = all.iter().map(|x| x[k].abs()).collect();
        v.sort_by(f64::total_cmp);
        let rms = (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt();
        println!(
            "+{need}%: error of a plan {rms:.2}% (mean square), off by {:.2}% at the median, {:.2}% at nine in ten, {:.2}% at most; {} plans",
            v[v.len() / 2],
            v[v.len() * 9 / 10],
            v[v.len() - 1],
            v.len()
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match &*args[0] {
        "every" => small(&args[1]),
        "error" => error(&args[1]),
        _ => noise(&args[1], args[2].parse().unwrap()),
    }
}
