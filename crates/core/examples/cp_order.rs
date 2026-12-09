//! Prescribed-order proof of concept (research/combat power/README.md).
//! arg: an input JSON {payload: a Payload with no upgrades, model: CpModel, cap, search_samples,
//!      eval_samples, cases: [{budget, target, seed}]}
//! Prints, per case and objective, the order found and its CP on samples the search did not see.
//! A seed is a fixed set's levels: its order hones that set first, then the rest greedily.
use hf_core::combat_power::CpModel;
use hf_core::combat_power::order::{Draws, Objective, greedy, improve, play_all};
use hf_core::honing_utils::state_bundle::StateBundle;
use hf_core::optimizer::simulated_annealing::solve;
use hf_core::parser::OneUpgradeInput;
use hf_core::payload::Payload;
use hf_core::probe::Probe;
use rand::SeedableRng;
use rand::rngs::SmallRng;
use serde::Deserialize;
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    payload: Payload,
    model: CpModel,
    cap: usize,
    search_samples: usize,
    eval_samples: usize,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    budget: f64,
    target: f64,
    seed: Option<[usize; 6]>,
}

const NAMES: [&str; 6] = ["H", "S", "C", "P", "G", "W"];

fn summary(cps: &mut [f64], target: f64) -> String {
    cps.sort_by(f64::total_cmp);
    let n = cps.len() as f64;
    let q = |p: f64| cps[((n - 1.0) * p).round() as usize];
    let mean = cps.iter().sum::<f64>() / n;
    let chance = cps.iter().filter(|&&c| c >= target - 1e-6).count() as f64 / n;
    let short = cps.iter().map(|&c| (target - c).max(0.0)).sum::<f64>() / n;
    format!(
        "mean {mean:.1} | P(>= target) {:.1}% | shortfall {short:.2} | p5 {:.0} p50 {:.0} p95 {:.0}",
        100.0 * chance,
        q(0.05),
        q(0.5),
        q(0.95)
    )
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let input: Input = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
    let model = &input.model;
    let mut payload = input.payload.clone();
    payload.upgrade_info = (0..6)
        .flat_map(|piece| {
            (model.start[piece] + 1..=input.cap).map(move |level| OneUpgradeInput {
                piece_index: piece,
                upgrade_index: level - 1,
                is_normal_honing: true,
                starting_artisan: Some(0.0),
                starting_num_taps: Some(0),
                state: None,
                unlocked: false,
                adv_progress: None,
                double_balls: false,
            })
        })
        .collect();
    let start = Instant::now();
    let mut rng = SmallRng::seed_from_u64(0);
    let mut sb = solve(
        &mut rng,
        StateBundle::from_payload(payload),
        None,
        &mut Probe::default(),
    )
    .best;
    sb.update_prob_dist();
    sb.update_cost_dist();
    let n = input.search_samples + input.eval_samples;
    let draws = Draws::new(&sb, n, &mut rng);
    println!(
        "{} upgrades solved and drawn in {:.1}s",
        sb.upgrade_arr.len(),
        start.elapsed().as_secs_f64()
    );

    let name = |u: usize| {
        let upgrade = &sb.upgrade_arr[u];
        format!(
            "{}{}",
            NAMES[upgrade.piece_index],
            upgrade.upgrade_index + 1
        )
    };
    let first = greedy(&sb, model);
    let search = 0..input.search_samples;
    let held = input.search_samples..n;
    for case in &input.cases {
        println!(
            "\n## budget {:.2}M, target {:.0}",
            case.budget / 1e6,
            case.target
        );
        let mut seeded = first.clone();
        if let Some(seed) = case.seed {
            let level = |u: usize| sb.upgrade_arr[u].upgrade_index + 1;
            let piece = |u: usize| sb.upgrade_arr[u].piece_index;
            seeded.sort_by_key(|&u| level(u) > seed[piece(u)]);
        }
        let chance = Objective::Chance(case.target);
        let objectives = [
            ("greedy", &first, None),
            ("mean", &first, Some(Objective::Mean)),
            ("chance", &first, Some(chance)),
            ("shortfall", &first, Some(Objective::Shortfall(case.target))),
            ("seed", &seeded, None),
            ("seed+chance", &seeded, Some(chance)),
        ];
        for (label, from, objective) in objectives {
            let start = Instant::now();
            let order = match objective {
                None => from.clone(),
                Some(o) => improve(&sb, model, &draws, from, case.budget, o, search.clone()),
            };
            let out = play_all(&sb, model, &draws, &order, case.budget, held.clone());
            let reach = out.iter().map(|x| x.1).max().unwrap();
            let mut cps: Vec<f64> = out.iter().map(|x| x.0).collect();
            let shown: Vec<String> = order[..(reach + 1).min(order.len())]
                .iter()
                .map(|&u| name(u))
                .collect();
            println!(
                "{label:>11}: {} ({:.0}s)\n           order: {}",
                summary(&mut cps, case.target),
                start.elapsed().as_secs_f64(),
                shown.join(" ")
            );
        }
    }
}
