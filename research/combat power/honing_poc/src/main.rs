//! Gold distribution of honing sets for the combat power proof of concept (`../README.md`).
//! stdin: {"payload": a Payload with no upgrades, "sets": [{"id": s, "upgrades": [[piece, from, to]]}],
//!         "samples": n, "quantiles": q}
//! stdout: a JSON line a set: {"id", "upgrades", "mean", "q": gold at q + 1 evenly spaced quantiles, "secs"}
//! Each set is solved by the site's optimizer for its payload's plan, then sampled under plan 0.
use hf_core::honing_utils::state_bundle::StateBundle;
use hf_core::optimizer::simulated_annealing::solve;
use hf_core::parser::OneUpgradeInput;
use hf_core::payload::Payload;
use hf_core::probe::Probe;
use hf_core::ui::gold_dist::gold_samples;
use rand::SeedableRng;
use rand::rngs::SmallRng;
use rayon::prelude::*;
use serde::Deserialize;
use std::io::Write;
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    payload: Payload,
    sets: Vec<Set>,
    samples: usize,
    quantiles: usize,
}

#[derive(Deserialize)]
struct Set {
    id: String,
    upgrades: Vec<(usize, usize, usize)>,
}

fn upgrade(piece: usize, level: usize) -> OneUpgradeInput {
    OneUpgradeInput {
        piece_index: piece,
        upgrade_index: level - 1,
        is_normal_honing: true,
        starting_artisan: Some(0.0),
        starting_num_taps: Some(0),
        state: None,
        unlocked: false,
        adv_progress: None,
        double_balls: false,
    }
}

fn run(input: &Input, set: &Set) -> serde_json::Value {
    let start = Instant::now();
    let mut payload = input.payload.clone();
    payload.upgrade_info = set
        .upgrades
        .iter()
        .flat_map(|&(piece, from, to)| (from + 1..=to).map(move |level| upgrade(piece, level)))
        .collect();
    let mut probe = Probe::default();
    let mut rng = SmallRng::seed_from_u64(0);
    let mut sb = solve(
        &mut rng,
        StateBundle::from_payload(payload),
        None,
        &mut probe,
    )
    .best;
    sb.update_prob_dist();
    sb.update_cost_dist();
    sb.compute_special_probs(false);
    sb.set_latest_special_probs();
    let samples = gold_samples(&sb, 0, input.samples, &mut rng);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    let last = (samples.len() - 1) as f64;
    let q: Vec<f64> = (0..=input.quantiles)
        .map(|i| samples[(i as f64 / input.quantiles as f64 * last).round() as usize])
        .collect();
    serde_json::json!({"id": set.id, "upgrades": set.upgrades, "mean": mean, "q": q,
        "secs": start.elapsed().as_secs_f64()})
}

fn main() {
    let input: Input = serde_json::from_reader(std::io::stdin()).unwrap();
    let out = std::sync::Mutex::new(std::io::stdout());
    input.sets.par_iter().for_each(|set| {
        let line = run(&input, set).to_string();
        let mut out = out.lock().unwrap();
        writeln!(out, "{line}").unwrap();
        out.flush().unwrap();
    });
}
