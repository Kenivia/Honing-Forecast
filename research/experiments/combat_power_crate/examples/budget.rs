//! Honing policies under a hard gold budget, on the same luck (research/experiments/combat_power_hard_budget/
//! README.md, "Honing policy"). One JSON line per scenario and budget.
//! args: scenarios JSON from its gen.py, plays, tries per tuned plan, plans kept, plays to value a
//! plan on, then optionally "check" to also test a plan's value against the scorer's enumeration, or
//! "carry" to play only with gold left over and artisan worth something, by setting
use hf_combat_power::budget::{Budget, Made, Spot, Task};
use hf_combat_power::cp::{CpModel, PIECES, levels};
use hf_combat_power::fixed::Fixed;
use hf_combat_power::{World, mean_se, par_map};
use hf_core::payload::Payload;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::time::Instant;

#[derive(Deserialize)]
struct Scenario {
    name: String,
    #[serde(deserialize_with = "levels")]
    top: [usize; PIECES],
    model: CpModel,
    payload: Payload,
}

/// budgets, as shares of the mean gold of every upgrade from the stock owned
const SHARES: [f64; 4] = [0.1, 0.3, 0.6, 1.0];
const PRICES: usize = 10;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scenarios: Vec<Scenario> =
        serde_json::from_reader(std::fs::File::open(&args[1]).unwrap()).unwrap();
    let num = |i: usize| -> usize { args[i].parse().unwrap() };
    let (plays, tries, keep, inner) = (num(2), num(3), num(4), num(5));
    let mode = args.get(6).map_or("", |a| a.as_str());
    let items: Vec<(usize, usize)> = (0..scenarios.len())
        .flat_map(|i| (0..SHARES.len()).map(move |j| (i, j)))
        .collect();
    let built: Vec<(World, Fixed)> = par_map(&scenarios, |s| {
        let w = World::budgeted(s.payload.clone(), s.model.clone(), vec![], 0.0);
        let f = Fixed::new(&w, s.top, false, &[]);
        (w, f)
    });
    let budget_of = |i: usize, j: usize| {
        let (w, f) = &built[i];
        let sells = w.purse.unwrap();
        let (all, g) = (f.size() - 1, 1e6);
        let f1 = f.with_g(g);
        let mut plans = vec![];
        f1.values(&f1.begin(), &mut plans);
        let gold = (w.model.pct(&f.levels(all)) - plans[all]) * g;
        (SHARES[j] * gold.max(0.0), sells)
    };
    if mode == "carry" {
        par_map(&items, |&(i, j)| {
            let f = &built[i].1;
            let (budget, sells) = budget_of(i, j);
            let b = Budget::new(f, budget + sells);
            let luck = b.luck(inner, 2);
            let best = |b: &Budget| b.value(&b.library(tries, 1)[0], &b.begin(), &luck);
            let next = best(&Budget::new(f, 2.0 * b.purse));
            let plan = b.library(tries, 1)[0].clone();
            let now = b.value(&plan, &b.begin(), &luck);
            let rate = (next - now).max(0.0) / b.purse.max(1.0);
            for (gold, artisan) in [
                (0., 0.),
                (0.5, 0.),
                (1., 0.),
                (0., 0.5),
                (0., 1.),
                (0.5, 0.5),
                (1., 1.),
            ] {
                let c = Budget::new(f, b.purse).settle(rate, gold, artisan);
                let library = c.library(tries, 1);
                let made = Made::default();
                // steps remade by `b`, which gives artisan no worth, so the score is %CP alone
                let policy = |s: &Spot| {
                    let t = c.next(&library, s, keep, &luck)?;
                    Some(b.task(t.piece, t.level, &t.how.juice, t.cap))
                };
                let ps: Vec<_> = (0..plays as u64)
                    .map(|k| b.play(&b.begin(), &policy, &made, (&plan, &luck), i as u64, k))
                    .collect();
                let (m, se) = mean_se(&ps.iter().map(|p| p.score).collect::<Vec<_>>());
                let spent = ps.iter().map(|p| p.spent).sum::<f64>() / plays as f64;
                println!(
                    "{}",
                    json!({"name": scenarios[i].name, "share": SHARES[j], "gold": gold,
                    "artisan": artisan, "mean": m, "se": se, "left": b.purse - spent, "purse": b.purse,
                    "budget": budget, "now": now, "next": next})
                );
            }
        });
        return;
    }
    // the optimum takes up to 400 MB: few at a time
    let small = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let best = small.install(|| {
        par_map(&items, |&(i, j)| {
            let (budget, sells) = budget_of(i, j);
            Budget::new(&built[i].1, budget + sells).optimum(100_000_000)
        })
    });
    par_map(&(0..items.len()).collect::<Vec<_>>(), |&x| {
        let (i, j) = items[x];
        let f = &built[i].1;
        let (budget, sells) = budget_of(i, j);
        let b = Budget::new(f, budget + sells);
        let clock = Instant::now();
        let library = b.library(tries, 1);
        let tuning = clock.elapsed().as_secs_f64();
        let luck = b.luck(inner, 2);
        let plan = library[0].clone();
        let mut out = Map::new();
        out.insert("name".into(), json!(scenarios[i].name));
        out.insert("share".into(), json!(SHARES[j]));
        out.insert("budget".into(), json!(budget));
        out.insert("upgrades".into(), json!(f.upgrades.len()));
        out.insert("optimum".into(), json!(best[x]));
        out.insert("tuning_secs".into(), json!(tuning));
        let fresh = b.luck(4096, 3);
        out.insert("plan".into(), json!(b.value(&plan, &b.begin(), &fresh)));
        if mode == "check" && f.upgrades.len() <= 2 {
            let mut w = World::budgeted(
                scenarios[i].payload.clone(),
                scenarios[i].model.clone(),
                vec![],
                0.0,
            );
            w.purse = Some(budget + sells);
            out.insert("plan_exact".into(), json!(b.check(&w, &plan)));
        }
        if f.upgrades.len() <= 5 && b.bare() {
            out.insert(
                "drop_optimum".into(),
                json!(b.drop_optimum(500, &[], true)[500]),
            );
        }
        let mut run = |name: String, policy: &dyn Fn(&Spot) -> Option<Task>, n: usize| -> f64 {
            let clock = Instant::now();
            let made = Made::default();
            let ps: Vec<_> = (0..n as u64)
                .map(|k| b.play(&b.begin(), policy, &made, (&plan, &luck), i as u64, k))
                .collect();
            let (m, se) = mean_se(&ps.iter().map(|p| p.score).collect::<Vec<_>>());
            let (r, r_se) = mean_se(&ps.iter().map(|p| p.realized).collect::<Vec<_>>());
            assert!(ps.iter().all(|p| p.spent <= b.purse + 1e-3));
            let steps = ps.iter().map(|p| p.steps as f64).sum::<f64>() / n as f64;
            let secs = clock.elapsed().as_secs_f64();
            let row: Value = json!({"mean": m, "se": se, "realized": r, "realized_se": r_se,
                "spent": ps.iter().map(|p| p.spent).sum::<f64>() / n as f64,
                "steps": steps, "secs": secs});
            out.insert(name, row);
            m
        };
        run(
            "switch".into(),
            &|s| b.next(&library, s, keep, &luck),
            plays,
        );
        for k in 0..PRICES {
            let g = f.with_g(5e4 * 100f64.powf(k as f64 / (PRICES - 1) as f64));
            run(format!("price{k}"), &|s| b.priced(&g, s), plays);
        }
        println!("{}", Value::Object(out));
    });
}
