//! Exercises the scorer with astrogems (research/experiments/combat power/README.md): honing, accessories and
//! uncut gems on a synthetic account, every whole plan in every order searched.
//! arg: input JSON from `poc.py gems-input`.
//! 1. Each gem cut alone, sampled against its DP's exact value.
//! 2. Every whole plan from the start, valued by inner plays.
//! 3. The search policy (re-planned at every report) against fixed plans, on the same luck.
use hf_combat_power::astrogems::cut::RARITY_NAMES;
use hf_combat_power::astrogems::{account, configs};
use hf_combat_power::cp::{CpModel, six};
use hf_combat_power::policy::{Ordered, Search};
use hf_combat_power::{Accessory, Action, CutRule, Grid, Uncut, World, mean_se, sampled};
use hf_core::payload::Payload;
use serde::Deserialize;
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    payload: Payload,
    model: CpModel,
    accessories: Vec<Accessory>,
    goals: Vec<[usize; 6]>,
    uncut: Vec<Uncut>,
    g: f64,
    plays: usize,
    inner: usize,
    seed: u64,
    cores: usize,
    hist: usize,
    account: u64,
}

fn names(world: &World, steps: &[Action]) -> String {
    if steps.is_empty() {
        return "nothing".into();
    }
    steps
        .iter()
        .map(|a| world.name(a))
        .collect::<Vec<_>>()
        .join(" ")
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let input: Input = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
    let (cname, cores) = configs().swap_remove(input.cores);
    let start_grid = account(&cores, input.hist, input.account);
    println!(
        "{cname} cores, account {} (best 24 of {} a side): {} + {} gems equipped; G = {:.0}k",
        input.account,
        input.hist,
        start_grid[0].len(),
        start_grid[1].len(),
        input.g / 1e3
    );
    for u in &input.uncut {
        println!(
            "  uncut {}: {}, base cost {}, side {}, start effects {:?}",
            u.name, RARITY_NAMES[u.rarity], u.base, u.side, u.sl
        );
    }
    let world = World::new(
        input.payload.clone(),
        input.model.clone(),
        input.accessories.clone(),
        Some(Grid::new(cores, start_grid, input.uncut.clone())),
        input.g,
    );
    let start = world.start();

    println!(
        "\n1. each gem alone, sampled ({} plays) against its DP's value:",
        input.plays
    );
    for k in 0..input.uncut.len() {
        let clock = Instant::now();
        let value = world
            .cutter(&start, k, CutRule::Myopic)
            .get()
            .unwrap()
            .value;
        let solve = clock.elapsed().as_secs_f64();
        let plan = Ordered {
            steps: vec![Action::Cut(k, CutRule::Myopic)],
        };
        let s = sampled(&world, &plan, &start, input.plays, input.seed);
        let (m, se) = mean_se(&s.scores(input.g));
        let (r, rse) = mean_se(&s.replaced(input.g, true));
        println!(
            "  {}: DP {value:+.4}, sampled {m:+.4} ± {se:.4}, replaced {r:+.4} ± {rse:.4} (solve {solve:.2}s)",
            input.uncut[k].name
        );
    }

    let search = Search::new(
        input.goals.iter().map(|&g| six(g)).collect(),
        input.inner,
        input.seed + 7,
    );
    let clock = Instant::now();
    let plans = search.plans(&world, &start);
    println!(
        "\n2. {} whole plans from the start ({} inner plays each, {:.1}s), value = E[%CP] - E[gold]/G:",
        plans.len(),
        input.inner,
        clock.elapsed().as_secs_f64()
    );
    for p in plans.iter().take(10) {
        println!(
            "  {:<28} {:+.4} ± {:.4}",
            names(&world, &p.steps),
            p.value,
            p.se
        );
    }
    println!("  ...");
    for p in plans.iter().rev().take(3).rev() {
        println!(
            "  {:<28} {:+.4} ± {:.4}",
            names(&world, &p.steps),
            p.value,
            p.se
        );
    }

    let clock = Instant::now();
    let re = sampled(&world, &search, &start, input.plays, input.seed);
    let re_scores = re.replaced(input.g, true);
    let (m, se) = mean_se(&re_scores);
    let (rm, rse) = mean_se(&re.scores(input.g));
    println!(
        "\n3. over {} plays ({:.1}s), expectation-replaced (realized for the search: {rm:+.4} ± {rse:.4}):\n  search, re-planned  {m:+.4} ± {se:.4}",
        input.plays,
        clock.elapsed().as_secs_f64()
    );
    let mut shown = 0;
    for p in &plans {
        let plan = Ordered {
            steps: p.steps.clone(),
        };
        let s = sampled(&world, &plan, &start, input.plays, input.seed).replaced(input.g, true);
        let (m, se) = mean_se(&s);
        let diff: Vec<f64> = re_scores.iter().zip(&s).map(|(a, b)| a - b).collect();
        let (d, dse) = mean_se(&diff);
        println!(
            "  fixed {:<20} {m:+.4} ± {se:.4}   search gains {d:+.4} ± {dse:.4}",
            names(&world, &p.steps)
        );
        shown += 1;
        if shown == 4 {
            break;
        }
    }
    let mut paths: Vec<&Vec<String>> = re.steps.iter().take(8).collect();
    paths.dedup();
    for p in paths {
        println!("  play: {}", p.join(" "));
    }
}
