//! What no policy can beat, on whole characters (`bound.rs`; research/combat-power-gate/README.md, "How far from the best").
//! `bounds whole <runs file> <plays> <plays in hindsight>`: the plan, what is paid with its luck taken off, and
//! both bounds (0 leaves the one in hindsight out): json lines on stdout. An empty file buys no gems. `EVERY=20` takes every 20th case from `FIRST` on,
//! `GROWN=3e6` how far accounts are infused (1e6), `CP` some accounts. `RULES=1`: in hindsight, what no order of play can beat
//! as long as gems are bought by the present rules.
//! `bounds sums <ends>`: how far % CP added up over systems is from the truth, over random ends of a plan.
use hf_cp::accounts::Account;
use hf_cp::bound::{Bounds, sum_for};
use hf_cp::character::Character;
use hf_cp::cp::Part;
use hf_cp::gate::*;
use hf_cp::infusion::{PHASES, SETS};
use hf_cp::luck::Luck;
use hf_cp::parts;
use hf_cp::purchases;
use hf_cp::system::{Market, Stock};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde_json::json;
use std::time::Instant;

const OWNED: [(&str, f64); 6] = [
    ("nothing", 0.0),
    ("enough", 0.3),
    ("enough", 1.0),
    ("enough", 3.0),
    ("western", 1.0),
    ("western rich", 1.0),
];

fn env(name: &str, or: f64) -> f64 {
    std::env::var(name).map_or(or, |x| x.parse().unwrap())
}

/// with its place, which its luck goes by
fn accounts() -> Vec<(usize, Account)> {
    let some = std::env::var("CP").ok().map(|x| {
        let cp = x.split(',').map(|x| x.parse().unwrap());
        cp.collect::<Vec<f64>>()
    });
    (Account::read().into_iter().filter(|a| !a.held).enumerate())
        .filter(|a| (some.as_ref()).is_none_or(|s| s.contains(&a.1.character.cp.round())))
        .collect()
}

fn grown(a: &(usize, Account), market: &Market) -> Character {
    let mut rng = StdRng::seed_from_u64(a.0 as u64);
    match env("GROWN", 1e6) {
        0.0 => a.1.character.clone(),
        g => infused(&a.1.character, market, g, &mut rng),
    }
}

fn mean(v: &[f64]) -> [f64; 2] {
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0);
    [m, (var / n).sqrt()]
}

fn whole(file: &str, plays: u64, hindsight: usize) {
    let market = Market::korea();
    let accounts = accounts();
    let gems = Runs::read(file);
    let jobs: Vec<(usize, usize)> = (0..accounts.len())
        .flat_map(|a| (0..OWNED.len()).map(move |s| (a, s)))
        .skip(env("FIRST", 0.0) as usize)
        .step_by(env("EVERY", 1.0) as usize)
        .collect();
    jobs.par_iter().with_max_len(1).for_each(|&(a, s)| {
        let t = Instant::now();
        let (place, account) = &accounts[a];
        let c = grown(&accounts[a], &market);
        let (name, size) = OWNED[s];
        let owned = account.stocks.iter().find(|x| x.name == name);
        let stock = owned.map_or(Stock::default(), |x| Stock(x.stock().0.map(|x| x * size)));
        let runs = gems.get(&(account.character.cp.round() as i64)).cloned();
        let runs = runs.unwrap_or_default();
        let mut own = slots(&c, &market, true);
        let sure = Sure::new(&c, &market, &stock, 6, 8.0).tabled(&c, &market, &stock, 6);
        let all = plans(&sure, &mut own, &runs, &market, &stock);
        let under = || {
            let fresh = slots(&c, &market, true);
            Bounds::new(&c, &sure, fresh, &runs, &market, &stock)
        };
        let (mut under, mut known) = (under(), under());
        if env("RULES", 0.0) > 0.0 {
            known = known.by_rules();
        }
        let needs = [1.0, 4.0, 8.0].map(|need| {
            let case = ((place * 10 + s) * 10) as u64 + need as u64;
            let again = (6, Within::Groups);
            let (planned, stages) =
                chosen(&c, &market, &stock, &all, &sure, &mut own, &runs, need, again);
            let mut one = |k| {
                let luck = &mut Luck::new(case, k);
                play(&c, &market, &stock, stages, &sure, &mut own, &runs, need, again, luck).score
            };
            let paid: Vec<f64> = (0..plays).map(&mut one).collect();
            let began = Instant::now();
            let mut row = json!({"need": need, "planned": planned, "paid": mean(&paid), "by price": under.by_price(need).0,
                "sure": [sure.need.at(need), sure.bound.at(need)]});
            if hindsight > 0 {
                let (gold, error, at) = known.foresight(need, hindsight, 1_000_000 + case);
                row["hindsight"] = json!([gold, error]);
                row["at"] = json!({"cp": at.cp, "gem curve": at.gems, "cores": at.cores});
            }
            row["took"] = json!(began.elapsed().as_secs_f64());
            row
        });
        println!(
            "{}",
            json!({"cp": account.character.cp, "role": format!("{:?}", c.role()), "grown": env("GROWN", 1e6),
                "owned": format!("{name} {size}"), "gems": !runs.by.is_empty(), "needs": needs, "seconds": t.elapsed().as_secs_f64()})
        );
    });
}

/// By how much CP is gained: the most that the sum is under the truth, under what `sum_for` allows for, and over the
/// truth, in % CP, over random ends.
fn sums(ends: usize) {
    let market = Market::korea();
    let each: Vec<Vec<[f64; 3]>> = accounts()
        .par_iter()
        .map(|a| {
            let c = grown(a, &market);
            let (total, orb) = (c.total(), c.orb());
            let gain = |p: Part| 100.0 * ((total + p).cp(orb) / total.cp(orb)).ln();
            let bought = purchases::frontier(&c, &market);
            let mut rng = StdRng::seed_from_u64(a.0 as u64);
            let mut worst = vec![[0.0f64, f64::NEG_INFINITY, 0.0]; 4];
            for _ in 0..ends {
                // how much of everything
                let far: f64 = rng.random();
                let mut all: Vec<Part> = vec![];
                for name in SLOTS {
                    let treasure = Character::treasure(name);
                    let (phase, lines) = c.infused(name);
                    let old = parts::infusion(treasure, phase, &lines);
                    let to = (phase + rng.random_range(0..=(4.0 * far) as usize)).min(PHASES);
                    let mut best = old;
                    for _ in 0..(60.0 * far) as usize {
                        let i = rng.random_range(0..SETS.lines.len());
                        if rng.random::<f64>() < SETS.prob[i] * 200.0 {
                            let new = parts::infusion(treasure, to, &SETS.lines[i]);
                            if gain(new - old) > gain(best - old) {
                                best = new;
                            }
                        }
                    }
                    all.push(best - old);
                }
                let mut honed = Part::default();
                for piece in PIECES {
                    let (kind, level) = (Character::honed(piece), c.slots[piece].1);
                    let to = (level + rng.random_range(0..=(3.0 * far) as usize)).min(25);
                    honed += parts::honing(kind, to) - parts::honing(kind, level);
                }
                all.push(honed);
                all.push(
                    bought[rng.random_range(0..=(far * (bought.len() - 1) as f64) as usize)].part,
                );
                let truth = gain(all.iter().copied().sum());
                let sum: f64 = all.iter().map(|p| gain(*p)).sum();
                let k = [2.0, 5.0, 10.0].iter().filter(|x| truth > **x).count();
                worst[k][0] = worst[k][0].max(truth - sum);
                worst[k][1] = worst[k][1].max(sum_for(&c, truth) - sum);
                worst[k][2] = worst[k][2].max(sum - truth);
            }
            worst
        })
        .collect();
    for (k, name) in ["up to 2%", "2 to 5%", "5 to 10%", "over 10%"]
        .iter()
        .enumerate()
    {
        let of = |i: usize| {
            let mut x: Vec<f64> = each.iter().map(|w| w[k][i]).collect();
            x.sort_by(f64::total_cmp);
            (x[x.len() / 2], x[x.len() - 1])
        };
        println!(
            "{name:>9} gained, median account / worst: the sum too low by at most {:.4?}, once allowed for {:.4?}, too high by {:.3?}",
            of(0),
            of(1),
            of(2)
        );
    }
}

fn main() {
    let arg: Vec<String> = std::env::args().skip(1).collect();
    match arg[0].as_str() {
        "whole" => whole(&arg[1], arg[2].parse().unwrap(), arg[3].parse().unwrap()),
        _ => sums(arg[1].parse().unwrap()),
    }
}
