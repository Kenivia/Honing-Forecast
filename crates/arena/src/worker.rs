//! What a variant's binary does: one job in on stdin, one line per result on stdout.
//!
//! The driver may be a newer build than the worker, so fields added here later need a
//! serde default.

use crate::adv_table;
use crate::monte_carlo::{McRow, McSpec, check};
use crate::scenario::Scenario;
use cpu_time::ThreadTime;
use hf_core::honing_utils::state_bundle::{StateBundle, StateEssence};
use hf_core::optimizer::lab::solve;
use hf_core::optimizer::{Previous, scramble};
use hf_core::probe::{COUNTER_NAMES, Probe};
use hf_core::tuning::Tuning;
use rand::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::time::Instant;

#[derive(Clone, Serialize, Deserialize)]
pub enum Kind {
    /// run the optimizer on every step
    Optimize,
    /// check the evaluator on every step's given state and on this many scrambled ones
    Verify { scrambles: usize },
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Job {
    pub scenario: Scenario,
    pub kind: Kind,
    pub seed: u64,
    /// hand each step what the step before it produced
    pub chained: bool,
    pub overrides: Map<String, Value>,
    pub detail: bool,
    pub mc: Option<McSpec>,
}

/// what runs.sqlite stores of a state
pub type Essence = StateEssence;

#[derive(Serialize, Deserialize)]
pub struct StepResult {
    pub step: usize,
    /// which state this is about: "best", "given" or "scramble N"
    pub source: String,
    pub tuning: Value,
    /// for Optimize the whole solve, for Verify one evaluation
    pub cpu_s: f64,
    pub wall_s: f64,
    /// of an Optimize's wall_s, what went on evaluating; the rest is the optimizer deciding
    #[serde(default)]
    pub eval_s: Option<f64>,
    pub metric: f64,
    pub essence: Essence,
    pub blob_bytes: usize,
    pub counters: BTreeMap<String, i64>,
    pub rows: Vec<(i64, String, f64)>,
    pub texts: Vec<(i64, String, String)>,
    pub mc: Vec<McRow>,
}

pub fn tuning_with(overrides: &Map<String, Value>) -> Tuning {
    let mut value = serde_json::to_value(Tuning::default()).unwrap();
    for (key, new) in overrides {
        let old = value.as_object_mut().unwrap().get_mut(key);
        *old.unwrap_or_else(|| panic!("no tuning field {key}")) = new.clone();
    }
    let tuning = serde_json::from_value(value).unwrap();
    hf_core::optimizer::lab::check_switches(&tuning);
    tuning
}

fn result(
    step: usize,
    source: String,
    tuning: &Tuning,
    state_bundle: &StateBundle,
    probe: Probe,
) -> StepResult {
    StepResult {
        step,
        source,
        tuning: serde_json::to_value(tuning).unwrap(),
        cpu_s: 0.0,
        wall_s: 0.0,
        eval_s: None,
        metric: state_bundle.metric,
        essence: state_bundle.to_essence(),
        blob_bytes: 0,
        counters: COUNTER_NAMES
            .iter()
            .zip(probe.data.counts)
            .map(|(name, count)| (name.to_string(), count))
            .collect(),
        rows: probe
            .data
            .rows
            .into_iter()
            .map(|(iter, key, v)| (iter, key.to_string(), v))
            .collect(),
        texts: probe
            .data
            .texts
            .into_iter()
            .map(|(iter, key, v)| (iter, key.to_string(), v))
            .collect(),
        mc: Vec::new(),
    }
}

fn emit(out: &StepResult) {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{}", serde_json::to_string(out).unwrap()).unwrap();
    stdout.flush().unwrap();
}

fn new_probe(detail: bool) -> Probe {
    if detail {
        Probe::detailed()
    } else {
        Probe::default()
    }
}

/// CPU seconds of one evaluation, repeated for long enough to measure
fn time_evaluation(state_bundle: &mut StateBundle) -> f64 {
    let wall = Instant::now();
    let cpu = ThreadTime::now();
    let mut reps: usize = 0;
    while wall.elapsed().as_secs_f64() < 0.3 {
        state_bundle.evaluate(&mut Probe::default());
        reps += 1;
    }
    cpu.elapsed().as_secs_f64() / reps as f64
}

/// CPU seconds of fixed work on this thread, about one under load. Free of hf-core, so that a
/// faster build does not read as a faster machine. Changing it breaks every old reading.
pub fn reference_s() -> f64 {
    let mut cells = vec![1.5_f64; 1 << 17];
    let (mut index, mut sum) = (0, 0.0_f64);
    let cpu = ThreadTime::now();
    for _ in 0..60_000_000 {
        index = (index * 5 + 1) & (cells.len() - 1);
        sum += cells[index].ln();
        cells[index] = (sum.abs() + 1.5).sqrt();
    }
    let seconds = cpu.elapsed().as_secs_f64();
    std::hint::black_box(sum);
    seconds
}

pub fn run_job(job: &Job) {
    let tuning = tuning_with(&job.overrides);
    let mut previous: Option<Previous> = None;
    // a star's every step goes on from its first, as a choice's options from the run without
    let star = job
        .scenario
        .meta
        .get("star")
        .and_then(|star| star.as_bool())
        == Some(true);

    for (step, payload) in job.scenario.steps.iter().enumerate() {
        // a step gets the same seed whether or not it is run as part of a chain
        let mut rng =
            StdRng::seed_from_u64(job.seed.wrapping_mul(1_000_003).wrapping_add(step as u64));
        let mut filled = payload.clone();
        adv_table::fill(&mut filled);
        let mut state_bundle = StateBundle::from_payload(filled);
        state_bundle.tuning = tuning.clone();
        let adv_known = state_bundle.adv_cache.len();

        match job.kind {
            Kind::Optimize => {
                let mut probe = new_probe(job.detail);
                let wall = Instant::now();
                let cpu = ThreadTime::now();
                let solved = solve(
                    &mut rng,
                    state_bundle,
                    previous.as_ref().filter(|_| job.chained),
                    &mut probe,
                );
                let cpu_s = cpu.elapsed().as_secs_f64();
                let wall_s = wall.elapsed().as_secs_f64();

                let mut best = solved.best;
                let eval_s = probe.data.eval_s;
                let phases = probe.data.phases.clone();
                let mut out = result(step, "best".to_string(), &tuning, &best, probe);
                out.cpu_s = cpu_s;
                out.wall_s = wall_s;
                out.eval_s = Some(eval_s);
                // distributions the table did not have, which should be none
                out.counters.insert(
                    "AdvMiss".to_string(),
                    (best.adv_cache.len() - adv_known) as i64,
                );
                for (key, seconds) in &phases {
                    out.counters
                        .insert(format!("us_{key}"), (seconds * 1e6) as i64);
                }
                out.blob_bytes = solved.blob.len();
                if let Some(spec) = &job.mc {
                    out.mc = check(&mut best, spec, &mut rng);
                }
                emit(&out);
                if !star || step == 0 {
                    previous = Some(Previous::of(&best, &solved.blob));
                }
            }
            Kind::Verify { scrambles } => {
                for index in 0..=scrambles {
                    let (source, mut this) = if index == 0 {
                        ("given".to_string(), state_bundle.clone())
                    } else {
                        (
                            format!("scramble {index}"),
                            scramble(&mut rng, state_bundle.clone(), 20),
                        )
                    };
                    let mut probe = new_probe(job.detail);
                    this.metric = this.evaluate(&mut probe);
                    let mut out = result(step, source, &tuning, &this, probe);
                    out.cpu_s = time_evaluation(&mut this);
                    out.mc = check(&mut this, job.mc.as_ref().unwrap(), &mut rng);
                    emit(&out);
                }
            }
        }
    }
}

pub fn main() {
    let mut input = String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    run_job(&serde_json::from_str(&input).unwrap());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::{dummy, part2};
    use hf_core::optimizer::lab::{ALGOS, check};

    fn short_solve(seed: u64, algo: &str, step: usize) -> (f64, String) {
        let mut state_bundle = StateBundle::from_payload(dummy().steps[step].clone());
        state_bundle.tuning.max_iters = 300;
        state_bundle.tuning.algo = algo.to_string();
        state_bundle.tuning.lab_effort = 0.05;
        let mut rng = StdRng::seed_from_u64(seed);
        let best = solve(&mut rng, state_bundle, None, &mut Probe::default()).best;
        assert_eq!(check::invalid(&best), None, "{algo}");
        (
            best.metric,
            serde_json::to_string(&best.to_essence()).unwrap(),
        )
    }

    /// comparing variants depends on a seed giving the same run every time
    #[test]
    fn a_seed_repeats_exactly() {
        assert_eq!(short_solve(7, "", 0), short_solve(7, "", 0));
        assert_ne!(short_solve(7, "", 0).1, short_solve(8, "", 0).1);
    }

    /// every lab algorithm repeats a seed and returns a valid state, on every dummy step
    #[test]
    fn lab_algos_repeat_and_are_valid() {
        for algo in ALGOS {
            for step in 0..dummy().steps.len() {
                assert_eq!(
                    short_solve(7, algo, step),
                    short_solve(7, algo, step),
                    "{algo}"
                );
            }
        }
    }

    fn with(text: &str) -> Tuning {
        tuning_with(&serde_json::from_str(text).unwrap())
    }

    /// switches are taken where something reads them
    #[test]
    fn known_switches_pass() {
        with(r#"{"algo":"cem","lab_on":"fromsolve+ownstart","lab_off":"refit"}"#);
        with(r#"{"sur_stall":32,"sur_kinds":"rand+chest+empty","lab_on":"randreach"}"#);
        with(r#"{"mem_polish":true,"lab_off":"oreplan"}"#);
        with(r#"{"algo":"cem","lab_on":"fromsolve","sur_stall":32,"lab_off":"descent+fresh"}"#);
    }

    #[test]
    #[should_panic(expected = "cem reads no lab_off switch refitt")]
    fn a_misspelt_switch_fails() {
        with(r#"{"algo":"cem","lab_off":"refitt"}"#);
    }

    #[test]
    #[should_panic(expected = "solve reads no lab_on switch randreach")]
    fn a_switch_nothing_reads_fails() {
        with(r#"{"lab_on":"randreach"}"#);
    }

    #[test]
    #[should_panic(expected = "no sur_kinds kind lprice")]
    fn an_unknown_kick_kind_fails() {
        with(r#"{"sur_stall":32,"sur_kinds":"lprice+rand"}"#);
    }

    #[test]
    #[should_panic(expected = "no kick_types kind rebuilt")]
    fn an_unknown_kick_type_fails() {
        with(r#"{"kick_stall":32,"kick_types":"window+rebuilt"}"#);
    }

    /// a plan put in a blob comes back onto the same upgrades as it was
    #[test]
    fn a_blob_keeps_its_plans() {
        let state_bundle = StateBundle::from_payload(dummy().steps[0].clone());
        let mut rng = StdRng::seed_from_u64(1);
        let plans = [
            scramble(&mut rng, state_bundle.clone(), 40),
            scramble(&mut rng, state_bundle.clone(), 40),
        ];
        let blob =
            hf_core::optimizer::Blob::read(&hf_core::optimizer::Blob::of(&[&plans[0], &plans[1]]));
        for (plan, kept) in plans.iter().zip(&blob.plans) {
            let mut carried = state_bundle.clone();
            kept.carry(&mut carried);
            assert_eq!(
                serde_json::to_string(&carried.to_essence()).unwrap(),
                serde_json::to_string(&plan.to_essence()).unwrap()
            );
        }
    }

    /// Part 2 upgrades alone against a DP over the artisan with all the juice or none, worked out apart (Python),
    /// at the first Korean prices
    #[test]
    fn part2_costs_are_known() {
        let price = [72.0, 11.0, 0.0, 0.0, 220.5, 1.0, 0.0, 600.5, 398.0];
        for (piece, level, gold) in [
            (5, 24, 5_188_349.2),
            (6, 8, 184_593.5),
            (6, 22, 1_421_650.5),
            (0, 21, 900_324.2),
            (7, 21, 900_324.2),
            (7, 0, 15_936.5),
        ] {
            let state_bundle = StateBundle::from_payload(part2(&[(piece, level)], price));
            let mut rng = StdRng::seed_from_u64(1);
            let mut best = solve(&mut rng, state_bundle, None, &mut Probe::default()).best;
            best.tuning = Tuning::reference();
            let found = -best.evaluate(&mut Probe::default());
            assert!(
                (found / gold - 1.0).abs() < 1e-4,
                "{piece} {level}: {found}"
            );
        }
    }

    /// a whole belt and vambrace from 0 with high levels of the rest, as a preview starts with
    #[test]
    #[ignore = "timing"]
    fn part2_large_solve() {
        let mut upgrades: Vec<(usize, usize)> = Vec::new();
        for (piece, from, to) in [(7, 0, 25), (6, 0, 25), (5, 15, 25)] {
            upgrades.extend((from..to).map(|level| (piece, level)));
        }
        upgrades.extend((0..5).flat_map(|piece| (15..23).map(move |level| (piece, level))));
        let price = [72.0, 11.0, 0.0, 0.0, 220.5, 1.0, 0.0, 600.5, 398.0];
        for count in [30, upgrades.len()] {
            let mut payload = part2(&upgrades[..count], price);
            payload.min_resolution = 10;
            for material in payload.materials.values_mut() {
                material.bound = 100_000.0;
            }
            let start = std::time::Instant::now();
            let state_bundle = StateBundle::from_payload(payload);
            let mut rng = StdRng::seed_from_u64(1);
            let best = solve(&mut rng, state_bundle, None, &mut Probe::default()).best;
            println!("{count} upgrades: {:?}, {}", start.elapsed(), -best.metric);
        }
    }

    #[test]
    fn evaluator_matches_monte_carlo() {
        let spec = McSpec {
            samples: 100_000,
            z: 4.0,
            rel_tol: 1e-3,
        };
        for payload in dummy().steps {
            let state_bundle = StateBundle::from_payload(payload);
            let mut rng = StdRng::seed_from_u64(1);
            let mut scrambled = scramble(&mut rng, state_bundle, 20);
            for row in check(&mut scrambled, &spec, &mut rng) {
                assert!(
                    row.pass,
                    "{} {} {} {}",
                    row.material, row.analytic, row.mean, row.se
                );
            }
        }
    }
}
