//! Honing and astrogems under one hard gold budget, on the same luck (research/combat_power_hard_budget/
//! README.md, "Gems"). One JSON line per play of a policy.
//! args: scenarios JSON from its gen.py, plays, threads, part, parts, then optionally "exact": fixed
//! budgets, or "optimum": only the optimum at those (nothing owned, two gems; every part does all)
//! Work units are shuffled over the parts, then run longest first by how slow the scenario's grid is.
use hf_combat_power::astrogems::cut::{REROLL, myopic_table};
use hf_combat_power::astrogems::{Gem, core};
use hf_combat_power::budget::gems::{By, Cuts, Cutting, Deck, PRICES, SPARE, g};
use hf_combat_power::budget::{Budget, Curve, Luck, Made, Plan, Play, Spot};
use hf_combat_power::cp::{CpModel, six};
use hf_combat_power::fixed::Fixed;
use hf_combat_power::{Grid, Uncut, World, par_map};
use hf_core::eval::common::mix_hash;
use hf_core::payload::Payload;
use serde::Deserialize;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

#[derive(Deserialize)]
struct Scenario {
    name: String,
    band: usize,
    top: [usize; 6],
    model: CpModel,
    payload: Payload,
    cores: [(u32, usize); 6],
    grid: [Vec<Gem>; 2],
    uncut: Vec<Uncut>,
}

/// budgets, as shares of the mean gold of every upgrade and gem
const SHARES: [f64; 4] = [0.1, 0.3, 0.6, 1.0];
const EXACT: [f64; 5] = [18e3, 45e3, 90e3, 180e3, 360e3];
const TRIES: usize = 300;
const KEEP: usize = 6;
const INNER: usize = 64;

struct Account {
    f: Fixed,
    sells: f64,
    deck: Deck,
    /// what the gems add by gold
    curve: Curve,
    /// seconds a gem table takes
    slow: f64,
    budgets: Vec<f64>,
}

/// honing with a purse, and its plans: the gems' curve after it, or not
struct Hone<'a> {
    b: Budget<'a>,
    /// %CP by gold left, from the start
    by_gold: Vec<(f64, f64)>,
    library: Vec<Plan>,
    luck: Luck,
    made: Made,
}

impl<'a> Hone<'a> {
    fn new(a: &'a Account, budget: f64, rest: Curve) -> Hone<'a> {
        let mut b = Budget::new(&a.f, budget + a.sells);
        b.rest = rest;
        let (library, luck) = (b.library(TRIES, 1), b.luck(INNER, 2));
        Hone {
            by_gold: b.by_gold(&library, &b.begin(), &luck, 48),
            library,
            luck,
            made: Made::default(),
            b,
        }
    }

    /// by switching plans, or at price `k`
    fn play(&self, from: &Spot, k: Option<&Fixed>, made: &Made, seed: u64) -> Play {
        let policy = |s: &Spot| match k {
            None => self.b.next(&self.library, s, KEEP, &self.luck),
            Some(g) => self.b.priced(g, s),
        };
        (self.b).play(from, &policy, made, (&self.library[0], &self.luck), seed, 0)
    }
}

fn account(s: &Scenario, exact: bool) -> Account {
    let w = World::budgeted(s.payload.clone(), s.model.clone(), vec![], 0.0);
    let f = Fixed::new(&w, six(s.top), false, &[]);
    let cores = s.cores.map(|(grade, kind)| core(grade, kind));
    let grid = Grid::new(cores, s.grid.clone(), s.uncut.clone());
    let clock = Instant::now();
    myopic_table(&cores, &s.grid, 1, 0);
    let slow = clock.elapsed().as_secs_f64();
    let deck = Deck::new(grid, if exact { 9900.0 } else { REROLL });
    let curve = deck.curve(&deck.begin());
    let mut plans = vec![];
    let f1 = f.with_g(1e6);
    f1.values(&f1.begin(), &mut plans);
    let all = f.size() - 1;
    let gold = ((w.model.pct(&f.levels(all)) - plans[all]) * 1e6).max(0.0) + curve.most();
    Account {
        sells: w.purse.unwrap(),
        budgets: if exact {
            EXACT.to_vec()
        } else {
            SHARES.map(|s| s * gold).to_vec()
        },
        f,
        deck,
        curve,
        slow,
    }
}

fn optimum(scenarios: &[Scenario], accounts: &[Account]) {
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
    let exact = !mode.is_empty();
    rayon::ThreadPoolBuilder::new()
        .num_threads(num(3))
        .build_global()
        .unwrap();
    let clock = Instant::now();
    let accounts = par_map(&scenarios, |s| account(s, exact));
    if mode == "optimum" {
        optimum(&scenarios, &accounts);
        eprintln!("optimum {:.0} s", clock.elapsed().as_secs_f64());
        return;
    }
    let pairs: Vec<(usize, usize)> = (0..scenarios.len())
        .flat_map(|s| (0..accounts[s].budgets.len()).map(move |j| (s, j)))
        .collect();
    let hones = par_map(&pairs, |&(s, j)| {
        let a = &accounts[s];
        let budget = a.budgets[j];
        [a.curve.clone(), Curve::default()].map(|c| Hone::new(a, budget, c))
    });
    eprintln!("setup {:.0} s", clock.elapsed().as_secs_f64());
    for (x, &(s, j)) in pairs.iter().enumerate() {
        let (a, [first, last]) = (&accounts[s], &hones[x]);
        let out = Curve::through(&last.by_gold);
        let gold = last.b.gold(&last.b.begin());
        println!(
            "{}",
            json!({"name": scenarios[s].name, "j": j, "expect": {
                "gems first": last.by_gold[0].1 + a.deck.expect(&a.deck.begin(), &out, gold),
                "honing first": first.b.value(&first.library[0], &first.b.begin(), &first.luck)}})
        );
    }
    // (scenario, play, what): a policy at a budget, or a price in both orders at every budget
    enum What {
        Policy(usize, &'static str),
        Price(usize),
    }
    let mut units: Vec<(usize, u64, What)> = vec![];
    let mut n = 0u64;
    for s in 0..scenarios.len() {
        for i in 0..plays as u64 {
            let policies = (0..accounts[s].budgets.len()).flat_map(|j| {
                ["slope", "plans", "look", "honing first"].map(|p| What::Policy(j, p))
            });
            for w in policies.chain((0..PRICES).map(What::Price)) {
                if mix_hash(77, n) as usize % parts == part {
                    units.push((s, i, w));
                }
                n += 1;
            }
        }
    }
    let cost = |u: &(usize, u64, What)| {
        let a = &accounts[u.0];
        (a.slow + 0.02) * a.deck.grid.uncut.len() as f64
    };
    units.sort_by(|a, b| cost(b).total_cmp(&cost(a)));
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let at = |s: usize, j: usize| &hones[pairs.iter().position(|p| *p == (s, j)).unwrap()];
    let unit = |(s, i, what): &(usize, u64, What)| {
        let a = &accounts[*s];
        let seed = mix_hash(mix_hash(5, *s as u64), *i);
        let mut cuts = Cuts::default();
        let none = Curve::default();
        let mut run = |j: usize, policy: &str, k: Option<usize>| {
            let clock = Instant::now();
            let late = policy.contains("honing first");
            let h = &at(*s, j)[!late as usize];
            let fixed = k.map(|k| a.f.with_g(g(k)));
            let mut bag = a.deck.begin();
            let mut spot = h.b.begin();
            let mut done: Vec<Cutting> = vec![];
            let mut cut = |spot: &mut Spot, by: &By, worth: &Curve| {
                let c = (a.deck).play(&mut bag, h.b.gold(spot), (by, worth), seed, &mut cuts);
                h.b.pay(spot, c.gold);
                done.push(c);
            };
            if !late {
                let (raw, hull) = (Curve::through(&h.by_gold), Curve::hull(h.by_gold.clone()));
                let by = match (k, policy) {
                    (Some(k), _) => By::Price(k),
                    (_, "slope") => By::Curve(&hull),
                    (_, "plans") => By::Plans(&raw),
                    _ => By::Look(&hull, &raw),
                };
                cut(&mut spot, &by, &a.curve.join(&hull));
            }
            // plays that start the same share their decisions
            let fresh = Made::default();
            let made = if late && k.is_none() { &h.made } else { &fresh };
            let mut p = h.play(&spot, fixed.as_ref(), made, seed);
            match k {
                None => cut(&mut p.end, &By::Curve(&none), &a.curve),
                Some(k) if late => cut(&mut p.end, &By::Price(k), &a.curve),
                _ => {}
            }
            assert!(h.b.gold(&p.end) >= -1e-3);
            let sum = |f: &dyn Fn(&Cutting) -> f64| done.iter().map(f).sum::<f64>();
            println!(
                "{}",
                json!({"name": scenarios[*s].name, "band": scenarios[*s].band, "budget": a.budgets[j],
                "j": j, "play": i, "policy": policy, "gems": a.deck.grid.uncut.len(),
                "pct": p.pct + sum(&|c| c.pct), "score": p.pct + p.score - p.realized + sum(&|c| c.pct + c.swap),
                "gem_pct": sum(&|c| c.pct), "gem_gold": sum(&|c| c.gold), "tapped": sum(&|c| c.tapped as f64),
                "curves": sum(&|c| c.curves as f64), "left": h.b.gold(&p.end), "secs": clock.elapsed().as_secs_f64()})
            );
        };
        match what {
            What::Policy(j, policy) => run(*j, policy, None),
            What::Price(k) => {
                for j in 0..a.budgets.len() {
                    run(j, &format!("price{k} gems first"), Some(*k));
                    run(j, &format!("price{k} honing first"), Some(*k));
                }
            }
        }
    };
    // a thread a unit; once none are left to start, the last ones share the cores
    SPARE.store(false, Ordering::Relaxed);
    std::thread::scope(|scope| {
        for _ in 0..num(3) {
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
