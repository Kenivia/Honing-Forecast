//! Honing, astrogems and purchases under one hard gold budget, on the same luck (research/experiments/
//! combat_power_hard_budget/README.md, "Steps" and "Gems"). One JSON line per play of a policy.
//! args: scenarios JSON from its gen.py, plays, threads, part, parts, then optionally a mode ("all",
//! "exact": fixed budgets, "optimum": only the optimum at those: nothing owned, two gems; every
//! part does all, "free": no budget, for what a price spends left alone, or
//! "at 1,2.5,free": these budgets, in millions) and the policies
//! (default "gems first,mixed,prices"), and "log" for every step or
//! "branch <n>": from one state of every play, every step of its menu played on n times by "gems
//! first" on the same luck (README, "Branching"); "branch <n> wider <count> <ids>": instead, steps
//! off the menu from that many start states, on the luck a plain run gave them (its ids, a JSON file)
//! Policies: "gems first", "mixed" (any order; "mixed 3": three gems a menu), "explore" (the same, a
//! quarter of the steps at random), "prices" (ten fixed prices, gems before and after honing; "price": only before;
//! "price then": also each price and then the next with the gold left, and "rising", all in turn), and to
//! branch from, "start" (the state every play starts in).
//! Work units are shuffled over the parts, then run longest first by how slow the scenario's grid is.
use hf_combat_power::astrogems::cut::{REROLL, myopic_table};
use hf_combat_power::astrogems::{Gem, cores};
use hf_combat_power::budget::Budget;
use hf_combat_power::budget::gems::{Cuts, Deck, PRICES, SPARE, clamp, g};
use hf_combat_power::budget::steps::{
    Account, Choice, Good, Log, Outcome, Play, Staged, State, Step,
};
use hf_combat_power::cp::{CpModel, PIECES, levels};
use hf_combat_power::fixed::Fixed;
use hf_combat_power::{FINISH, Grid, Uncut, World, par_map};
use hf_core::eval::common::mix_hash;
use hf_core::payload::Payload;
use rand::SeedableRng;
use rand::rngs::SmallRng;
use rand::seq::SliceRandom;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

#[derive(Deserialize)]
struct Scenario {
    name: String,
    band: usize,
    #[serde(deserialize_with = "levels")]
    top: [usize; PIECES],
    model: CpModel,
    payload: Payload,
    cores: [(u32, usize); 6],
    grid: [Vec<Gem>; 2],
    uncut: Vec<Uncut>,
    #[serde(default)]
    goods: Vec<Good>,
}

/// budgets, as shares of the mean gold of every upgrade and gem
const SHARES: [f64; 4] = [0.1, 0.3, 0.6, 1.0];
const EXACT: [f64; 5] = [18e3, 45e3, 90e3, 180e3, 360e3];
/// how often "explore" takes a step at random
const EXPLORE: f64 = 0.25;
/// gems on the menu when branching
const WIDE: usize = 1;
/// branching plays of a work unit
const CHUNK: usize = 2;

/// a scenario, whatever the budget
struct Base {
    f: Fixed,
    sells: f64,
    deck: Deck,
    /// on other luck, with 1 and 4 times the samples
    again: [Deck; 2],
    /// seconds a gem table takes
    slow: f64,
    budgets: Vec<f64>,
}

fn base(s: &Scenario, exact: bool) -> Base {
    let w = World::budgeted(s.payload.clone(), s.model.clone(), vec![], 0.0);
    let f = Fixed::new(&w, s.top, false, &[]);
    let cores = cores(s.cores, &s.model);
    let grid = Grid::new(cores, s.grid.clone(), s.uncut.clone());
    let clock = Instant::now();
    myopic_table(&cores, &s.grid, 1, 0);
    let slow = clock.elapsed().as_secs_f64();
    let deck = Deck::new(grid, if exact { 9900.0 } else { REROLL });
    let gems = deck.rest(&deck.begin(), None, &mut Cuts::default());
    let mut plans = vec![];
    let f1 = f.with_g(1e6);
    f1.values(&f1.begin(), &mut plans);
    let all = f.size() - 1;
    let gold = ((w.model.pct(&f.levels(all)) - plans[all]) * 1e6).max(0.0) + gems.most();
    Base {
        sells: w.purse.unwrap(),
        budgets: if exact {
            EXACT.to_vec()
        } else {
            SHARES.map(|s| s * gold).to_vec()
        },
        f,
        again: [1, 4].map(|n| deck.again(n)),
        deck,
        slow,
    }
}

fn step_json(s: &Step) -> Value {
    match s {
        Step::Hone(t) => json!({"hone": [t.piece, t.level], "cap": t.how.juice.len().min(t.cap),
            "juice": t.how.juice[..t.how.juice.len().min(t.cap)]}),
        Step::Cut(i, price) => json!({"cut": i, "g": (1.0 / price).round()}),
        Step::Buy(i) => json!({"buy": i}),
    }
}

fn log_json(a: &Account, l: &Log) -> Value {
    let s = &l.state;
    let Choice {
        step, menu, stop, ..
    } = &l.choice;
    let result = match &l.outcome {
        Outcome::Honed(taps) => json!(taps),
        Outcome::Cut(c) => json!({"gem": c.gem, "gold": c.gold, "pct": c.pct}),
        Outcome::Bought => Value::Null,
    };
    let mut out = state_json(a, s);
    out["stop"] = json!(stop);
    out["menu"] = (menu.iter())
        .map(|(m, q)| json!([step_json(m), q]))
        .collect();
    out["step"] = step_json(step);
    out["result"] = result;
    out
}

fn state_json(a: &Account, s: &State) -> Value {
    let b: &Budget = &a.b;
    json!({"levels": b.levels(&s.spot), "dropped": s.spot.dropped, "used": b.used(&s.spot),
        "cash": b.purse - b.spent(&s.spot), "gold": b.gold(&s.spot), "pct": a.pct(s), "uncut": s.bag.uncut,
        "grid": s.bag.grid, "bought": s.bought})
}

/// One play of a policy from a state, its first step forced if asked. `prices`: each in turn, once the
/// one before has nothing more to do.
fn play_on(
    a: &Account,
    (policy, prices): (&str, &[(usize, Fixed)]),
    from: &State,
    first: Option<Choice>,
    seed: u64,
    cuts: &mut Cuts,
) -> Play {
    let staged = |price| Staged::new(a, price, policy.contains("honing first"));
    let mut stages: Vec<Staged> = (prices.iter())
        .map(|(k, f)| staged(Some((*k, f))))
        .collect();
    if stages.is_empty() {
        stages.push(staged(None));
    }
    let wide = policy.split(' ').nth(1).and_then(|w| w.parse().ok());
    let explore = if policy == "explore" { EXPLORE } else { 0.0 };
    let mut next = |s: &State, cuts: &mut Cuts| {
        if policy.contains("first") {
            while let Some(stage) = stages.first_mut() {
                let step = stage.next(s, cuts);
                if step.is_some() {
                    return step;
                }
                stages.remove(0);
            }
            None
        } else {
            a.mixed(s, wide.unwrap_or(1), explore, seed, cuts)
        }
    };
    a.play(from, first, &mut next, seed, cuts)
}

/// a state to branch from
struct Branch {
    s: usize,
    j: usize,
    state: State,
    menu: Vec<(Step, f64)>,
}

/// first steps the menu doesn't offer: its gem at twice and half the price, the next gem at its
/// price, the best upgrade with another tap cap (none, or half the taps)
fn off_menu(a: &Account, b: &Branch) -> Vec<Step> {
    let mut out = vec![];
    let cut = b.menu.iter().find_map(|m| match m.0 {
        Step::Cut(i, price) => Some((i, price)),
        _ => None,
    });
    if let Some((i, price)) = cut {
        for x in [clamp(price * 2.0), clamp(price / 2.0)] {
            if (x / price - 1.0).abs() > 1e-6 {
                out.push(Step::Cut(i, x));
            }
        }
        if let Some(j) = a.deck.top(&b.state.bag, price).nth(1) {
            out.push(Step::Cut(j, price));
        }
    }
    let hones = b.menu.iter().filter(|m| matches!(m.0, Step::Hone(_)));
    if let Some((Step::Hone(t), _)) = hones.max_by(|x, y| x.1.total_cmp(&y.1)) {
        let (mut t, n) = (t.clone(), t.how.juice.len());
        t.cap = if t.cap < n { FINISH } else { (n / 2).max(1) };
        out.push(Step::Hone(t));
    }
    out
}

fn optimum(scenarios: &[Scenario], accounts: &[Base]) {
    par_map(&(0..accounts.len()).collect::<Vec<_>>(), |&s| {
        let a = &accounts[s];
        let grid = &a.deck.grid;
        let gems: Vec<_> = (grid.uncut.iter())
            .map(|u| {
                let t = myopic_table(&grid.cores, &grid.start, u.base, u.side);
                (t, u.rarity, u.sl)
            })
            .collect();
        let most = EXACT[EXACT.len() - 1];
        let b = Budget::new(&a.f, most);
        let start = Instant::now();
        let [lo, hi] = [true, false].map(|up| b.drop_optimum((most / 900.0) as usize, &gems, up));
        let secs = start.elapsed().as_secs_f64();
        for budget in EXACT {
            let x = (budget / 900.0) as usize;
            println!(
                "{}",
                json!({"name": scenarios[s].name, "budget": budget, "optimum": [lo[x], hi[x]],
                "rarities": grid.uncut.iter().map(|u| u.rarity).collect::<Vec<_>>(), "secs": secs})
            );
        }
    });
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scenarios: Vec<Scenario> =
        serde_json::from_reader(std::fs::File::open(&args[1]).unwrap()).unwrap();
    let num = |i: usize| -> usize { args[i].parse().unwrap() };
    let (plays, part, parts) = (num(2), num(4), num(5));
    let mode = args.get(6).map_or("", |a| a);
    let exact = matches!(mode, "exact" | "optimum");
    let policies = args.get(7).map_or("gems first,mixed,prices", |a| a);
    let logged = args.get(8).is_some_and(|a| a == "log");
    let branch: Option<usize> = (args.get(8).filter(|a| *a == "branch")).map(|_| num(9));
    let wider: Option<usize> = (args.get(10).filter(|a| *a == "wider")).map(|_| num(11));
    rayon::ThreadPoolBuilder::new()
        .num_threads(num(3))
        .build_global()
        .unwrap();
    let clock = Instant::now();
    let mut accounts = par_map(&scenarios, |s| base(s, exact));
    if mode == "free" {
        accounts.iter_mut().for_each(|a| a.budgets = vec![1e12]);
    }
    if let Some(list) = mode.strip_prefix("at ") {
        let at = |x: &str| x.parse().map_or(1e12, |m: f64| m * 1e6);
        let budgets: Vec<f64> = list.split(',').map(at).collect();
        (accounts.iter_mut()).for_each(|a| a.budgets = budgets.clone());
    }
    if mode == "optimum" {
        optimum(&scenarios, &accounts);
        eprintln!("optimum {:.0} s", clock.elapsed().as_secs_f64());
        return;
    }
    let pairs: Vec<(usize, usize)> = (0..scenarios.len())
        .flat_map(|s| (0..accounts[s].budgets.len()).map(move |j| (s, j)))
        .collect();
    let ready = par_map(&pairs, |&(s, j)| {
        let a = &accounts[s];
        let b = Budget::new(&a.f, a.budgets[j] + a.sells);
        Account::new(b, &scenarios[s].model, &a.deck, &scenarios[s].goods)
    });
    eprintln!("setup {:.0} s", clock.elapsed().as_secs_f64());
    for (x, &(s, j)) in pairs.iter().enumerate() {
        let a = &ready[x];
        let worth = a.worth(&a.begin(), &mut Cuts::default());
        println!(
            "{}",
            json!({"name": scenarios[s].name, "j": j, "expect": worth})
        );
    }
    // (scenario, play, what): a policy at a budget, or a price in both orders at every budget
    #[derive(Clone, Copy)]
    enum What<'a> {
        Policy(usize, &'a str),
        Price(usize),
    }
    let mut units: Vec<(usize, u64, What)> = vec![];
    let mut n = 0u64;
    for s in 0..scenarios.len() {
        for i in 0..plays as u64 {
            let (prices, ours): (Vec<&str>, Vec<&str>) =
                policies.split(',').partition(|p| p.starts_with("price"));
            let ours = (0..accounts[s].budgets.len())
                .flat_map(|j| ours.iter().map(move |p| What::Policy(j, p)));
            let then = policies.contains("then") as usize;
            let prices = (0..prices.len() * (PRICES + then)).map(What::Price);
            for w in ours.collect::<Vec<_>>().into_iter().chain(prices) {
                if mix_hash(77, n) as usize % parts == part {
                    units.push((s, i, w));
                }
                n += 1;
            }
        }
    }
    let cost = |u: &(usize, u64, What)| {
        let a = &accounts[u.0];
        (a.slow + 0.02) * (a.deck.grid.uncut.len() + 1) as f64
    };
    units.sort_by(|a, b| cost(b).total_cmp(&cost(a)));
    let at = |s: usize, j: usize| &ready[pairs.iter().position(|p| *p == (s, j)).unwrap()];
    if let Some(n) = branch {
        // a state of every play, picked by its own draw
        SPARE.store(false, Ordering::Relaxed);
        let found = par_map(&units, |&(s, i, what)| {
            let What::Policy(j, policy) = what else {
                panic!("no prices")
            };
            let (a, base) = (at(s, j), &accounts[s]);
            let seed = mix_hash(mix_hash(5, s as u64), i);
            let mut cuts = Cuts::default();
            let (state, step, steps) = if policy == "start" {
                (a.begin(), 0, 0)
            } else {
                let mut p = play_on(a, (policy, &[]), &a.begin(), None, seed, &mut cuts);
                if p.log.is_empty() {
                    return None;
                }
                let key = mix_hash(mix_hash(seed, j as u64), policy.len() as u64);
                let (step, steps) = (key as usize % p.log.len(), p.log.len());
                (p.log.swap_remove(step).state, step, steps)
            };
            cuts.forget();
            let Choice { menu, stop, .. } = a.menu(&state, WIDE, &mut cuts);
            let scores = |a: &Account| -> Vec<f64> {
                let mut cuts = Cuts::default();
                (menu.iter())
                    .map(|m| a.score(&state, &m.0, &mut cuts))
                    .collect()
            };
            let clock = Instant::now();
            let none = || vec![0.0; menu.len()];
            let [fresh, fine] = [0, 1].map(|k| match wider {
                Some(_) => none(),
                None => scores(&a.again(&base.again[k], [1, 4][k])),
            });
            let same = if wider.is_some() { none() } else { scores(a) };
            let mut out = state_json(a, &state);
            let sc = &scenarios[s];
            for (k, v) in [
                ("name", json!(sc.name)),
                ("band", json!(sc.band)),
                ("j", json!(j)),
                ("budget", json!(base.budgets[j])),
                ("policy", json!(policy)),
                ("play", json!(i)),
                ("step", json!([step, steps])),
                ("stop", json!(stop)),
                (
                    "menu",
                    menu.iter().map(|(m, q)| json!([step_json(m), q])).collect(),
                ),
                ("same", json!(same)),
                ("fresh", json!(fresh)),
                ("fine", json!(fine)),
                ("secs", json!(clock.elapsed().as_secs_f64())),
            ] {
                out[k] = v;
            }
            Some((Branch { s, j, state, menu }, out))
        });
        let mut found: Vec<(Branch, Value)> = found.into_iter().flatten().collect();
        // in random order, so that a run stopped early is still a fair sample
        found.shuffle(&mut SmallRng::seed_from_u64(7));
        for (id, (_, out)) in found.iter_mut().enumerate() {
            out["id"] = json!(id);
            println!("{out}");
        }
        eprintln!(
            "{} states {:.0} s",
            found.len(),
            clock.elapsed().as_secs_f64()
        );
        if let Some(count) = wider {
            // steps off the menu from start states, keyed by their id in the plain run ("<name> <j>":
            // id, file in args[12]) so that the luck is its; as it is only on the first plays
            let file = std::fs::File::open(&args[12]).unwrap();
            let ids: HashMap<String, usize> = serde_json::from_reader(file).unwrap();
            let mut picked: Vec<(usize, usize, Vec<Step>)> = (0..found.len())
                .filter(|&x| found[x].1["policy"] == "start")
                .filter_map(|x| {
                    let b = &found[x].0;
                    let id = *ids.get(&format!("{} {}", scenarios[b.s].name, b.j))?;
                    Some((id, x, off_menu(at(b.s, b.j), b)))
                })
                .filter(|x| !x.2.is_empty())
                .collect();
            picked.sort_by_key(|x| x.0);
            picked.truncate(count);
            for (id, x, extra) in &picked {
                let steps: Vec<Value> = extra.iter().map(step_json).collect();
                let b = &found[*x].0;
                let name = &scenarios[b.s].name;
                println!(
                    "{}",
                    json!({"id": id, "name": name, "j": b.j, "extra": steps})
                );
            }
            let units: Vec<(usize, usize)> = (0..picked.len())
                .flat_map(|x| (0..n).step_by(CHUNK).map(move |m| (x, m)))
                .collect();
            share(num(3), &units, clock, |&(x, m)| {
                let (id, x, extra) = &picked[x];
                let b = &found[*x].0;
                let (a, mut cuts, clock) = (at(b.s, b.j), Cuts::default(), Instant::now());
                let mut one = |first: Option<Choice>, m: usize| {
                    let seed = mix_hash(mix_hash(6, *id as u64), m as u64);
                    let p = play_on(a, ("gems first", &[]), &b.state, first, seed, &mut cuts);
                    [p.score, p.pct]
                };
                let ms = m..n.min(m + CHUNK);
                let all: Vec<Vec<[f64; 2]>> = (ms.clone())
                    .map(|m| {
                        (extra.iter())
                            .map(|e| one(Some(Choice::of(e.clone())), m))
                            .collect()
                    })
                    .collect();
                let base: Vec<[f64; 2]> = if m == 0 {
                    ms.map(|m| one(None, m)).collect()
                } else {
                    vec![]
                };
                println!(
                    "{}",
                    json!({"id": id, "m": m, "plays": all, "base": base,
                        "secs": clock.elapsed().as_secs_f64()})
                );
            });
            return;
        }
        let units: Vec<(usize, usize)> = (0..found.len())
            .flat_map(|id| (0..n).step_by(CHUNK).map(move |m| (id, m)))
            .collect();
        share(num(3), &units, clock, |&(id, m)| {
            let b = &found[id].0;
            let (a, mut cuts, clock) = (at(b.s, b.j), Cuts::default(), Instant::now());
            // [play][as it is, then every step of the menu]: luck taken out, and as it fell
            let all: Vec<Vec<[f64; 2]>> = (m..n.min(m + CHUNK))
                .map(|m| {
                    let seed = mix_hash(mix_hash(6, id as u64), m as u64);
                    let steps = b.menu.iter().map(|x| Some(Choice::of(x.0.clone())));
                    let mut one = |first| {
                        let gems: (&str, &[_]) = ("gems first", &[]);
                        let p = play_on(a, gems, &b.state, first, seed, &mut cuts);
                        [p.score, p.pct]
                    };
                    (std::iter::once(None).chain(steps)).map(&mut one).collect()
                })
                .collect();
            println!(
                "{}",
                json!({"id": id, "m": m, "plays": all, "secs": clock.elapsed().as_secs_f64()})
            );
        });
        return;
    }
    let unit = |(s, i, what): &(usize, u64, What)| {
        let (base, sc) = (&accounts[*s], &scenarios[*s]);
        let seed = mix_hash(mix_hash(5, *s as u64), *i);
        let mut cuts = Cuts::default();
        let mut run = |j: usize, policy: &str, ks: std::ops::Range<usize>| {
            let clock = Instant::now();
            let a = at(*s, j);
            let prices: Vec<(usize, Fixed)> = ks.map(|k| (k, base.f.with_g(g(k)))).collect();
            let p = play_on(a, (policy, &prices), &a.begin(), None, seed, &mut cuts);
            let order: String = (p.log.iter())
                .map(|l| match &l.outcome {
                    Outcome::Honed(_) => 'h',
                    Outcome::Bought => 'b',
                    Outcome::Cut(c) if c.gold > 0.0 => 'g',
                    _ => '-',
                })
                .collect();
            let cuts = p.log.iter().filter_map(|l| match &l.outcome {
                Outcome::Cut(c) => Some(c),
                _ => None,
            });
            let mut out = json!({"name": sc.name, "band": sc.band, "budget": base.budgets[j], "j": j,
                "play": i, "policy": policy, "gems": sc.uncut.len(), "pct": p.pct, "added": p.added, "score": p.score,
                "gem_pct": p.end.bag.pct, "gem_gold": cuts.map(|c| c.gold).sum::<f64>(), "order": order,
                "bought": p.end.bought, "left": a.b.gold(&p.end.spot), "spent": a.b.spent(&p.end.spot), "sells": base.sells,
                "secs": clock.elapsed().as_secs_f64()});
            if logged && !policy.contains("price") {
                let log: Vec<Value> = p.log.iter().map(|l| log_json(a, l)).collect();
                out["log"] = json!(log);
            }
            println!("{out}");
        };
        match what {
            What::Policy(j, policy) => run(*j, policy, 0..0),
            What::Price(k) => {
                for j in 0..base.budgets.len() {
                    if *k == PRICES {
                        run(j, "price rising gems first", 0..PRICES);
                        continue;
                    }
                    run(j, &format!("price{k} gems first"), *k..k + 1);
                    if policies.contains("then") && k + 1 < PRICES {
                        run(j, &format!("price{k} then gems first"), *k..k + 2);
                    }
                    if policies.contains("prices") {
                        run(j, &format!("price{k} honing first"), *k..k + 1);
                    }
                }
            }
        }
    };
    share(num(3), &units, clock, unit);
}

/// A thread a unit, in order; once none are left to start, the last ones share the cores.
fn share<T: Sync>(threads: usize, units: &[T], clock: Instant, unit: impl Fn(&T) + Sync) {
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    SPARE.store(false, Ordering::Relaxed);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(u) = units.get(next.fetch_add(1, Ordering::Relaxed)) {
                    unit(u);
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    if n % (units.len() / 20).max(1) == 0 {
                        let secs = clock.elapsed().as_secs_f64();
                        eprintln!("{n} of {} units, {secs:.0} s", units.len());
                    }
                }
                if !SPARE.swap(true, Ordering::Relaxed) {
                    eprintln!("last unit started {:.0} s", clock.elapsed().as_secs_f64());
                }
            });
        }
    });
    eprintln!("all {:.0} s", clock.elapsed().as_secs_f64());
}
