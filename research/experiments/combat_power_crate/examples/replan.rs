//! Does the sampled search find what exact re-planning gains? (research/experiments/combat power/README.md)
//! arg: input JSON from `poc.py replan-input` {payload, model, accessories, goals, piece_order, gs,
//! plays, seed, inners, optional uncut gems with cores, hist, account}
//! Per G: the reference (gems cut first in order, then `Replan`, plans valued exactly by the
//! optimizer; exact because gems and honing don't interact with all gold tradable), `Search` at
//! each inner play count with and without honing replaced by its mean, and fixed plans, on the
//! same luck, with how often each play takes the same steps (any order) as the reference. Last,
//! `Ahead`, which may also bail out.
//! Scores are expectation-replaced (cuts and honing) for every policy: unbiased, less noise.
use hf_combat_power::astrogems::{account, configs};
use hf_combat_power::cp::{CpModel, six};
use hf_combat_power::fixed::{Fixed, Player};
use hf_combat_power::policy::{Ahead, Ordered, Replan, Search};
use hf_combat_power::{
    Accessory, Action, CutRule, Grid, Policy, State, Uncut, World, mean_se, sampled,
};
use hf_core::payload::Payload;
use serde::Deserialize;
use std::sync::Arc;
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    payload: Payload,
    model: CpModel,
    accessories: Vec<Accessory>,
    goals: Vec<[usize; 6]>,
    piece_order: Vec<usize>,
    gs: Vec<f64>,
    plays: usize,
    seed: u64,
    inners: Vec<usize>,
    #[serde(default)]
    uncut: Vec<Uncut>,
    #[serde(default)]
    cores: usize,
    #[serde(default)]
    hist: usize,
    #[serde(default)]
    account: u64,
    max_cutters: usize,
}

/// every gem cut first, in order, then re-planned honing and accessories
struct CutsThen<'a> {
    cuts: Vec<Action>,
    replan: &'a Replan,
}

impl Policy for CutsThen<'_> {
    fn prepare(&self, world: &World, states: &[State]) {
        let cut = |s: &&State| self.cuts.iter().all(|a| a.done(s));
        let states: Vec<State> = states.iter().filter(cut).cloned().collect();
        self.replan.prepare(world, &states);
    }

    fn next(&self, world: &World, state: &State) -> Action {
        match self.cuts.iter().find(|a| !a.done(state)) {
            Some(a) => a.clone(),
            None => self.replan.next(world, state),
        }
    }
}

fn diff(a: &[f64], b: &[f64]) -> (f64, f64) {
    mean_se(&a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<_>>())
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let input: Input = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
    let all = Instant::now();
    let cuts: Vec<Action> = (0..input.uncut.len())
        .map(|k| Action::Cut(k, CutRule::Myopic))
        .collect();
    for &g in &input.gs {
        let grid = (!input.uncut.is_empty()).then(|| {
            let (_, cores) = configs().swap_remove(input.cores);
            let start = account(&cores, input.hist, input.account);
            Grid::new(cores, start, input.uncut.clone())
        });
        let mut world = World::new(
            input.payload.clone(),
            input.model.clone(),
            input.accessories.clone(),
            grid,
            g,
        );
        world.max_cutters = input.max_cutters;
        let start = world.start();
        let n = input.plays;
        // per play: replaced score, realized score, and the steps taken in any order
        let score = |p: &dyn Policy| {
            let s = sampled(&world, p, &start, n, input.seed);
            let sets: Vec<Vec<String>> = s
                .steps
                .iter()
                .map(|steps| {
                    let mut v: Vec<String> = steps
                        .iter()
                        .map(|x| x.split('(').next().unwrap().into())
                        .collect();
                    v.sort();
                    v
                })
                .collect();
            (s.replaced(g, true), s.scores(g), sets)
        };
        println!(
            "\n## G = {:.0}k gold per 1% CP, {n} plays, {} uncut gems",
            g / 1e3,
            cuts.len()
        );

        // fixed plans: the gems, then every whole plan from the start as Replan lists them
        let clock = Instant::now();
        let replan = Replan::new(
            input.goals.iter().map(|&g| six(g)).collect(),
            input.piece_order.clone(),
        );
        let cands = replan.candidates(&world, &start);
        let mut fixed: Vec<(String, f64, Vec<f64>)> = cands
            .iter()
            .map(|c| {
                let plan = Ordered {
                    steps: cuts.iter().cloned().chain(c.fixed().steps).collect(),
                };
                let name = plan
                    .steps
                    .iter()
                    .map(|a| world.name(a))
                    .collect::<Vec<_>>()
                    .join(" ");
                (name, c.value, score(&plan).0)
            })
            .collect();
        fixed.sort_by(|a, b| mean_se(&b.2).0.total_cmp(&mean_se(&a.2).0));
        println!(
            "fixed plans (exact honing value, replaced score; {:.0}s):",
            clock.elapsed().as_secs_f64()
        );
        for (name, value, s) in fixed.iter().take(4) {
            let (m, se) = mean_se(s);
            let name = if name.is_empty() { "nothing" } else { name };
            println!("  {name:<20} {value:+.4}  {m:+.4} ± {se:.4}");
        }
        let best = &fixed[0].2;

        let reference = CutsThen {
            cuts: cuts.clone(),
            replan: &replan,
        };
        let clock = Instant::now();
        let (_, _, ref_sets) = score(&reference);
        println!(
            "policy                       score              gain over best fixed  same steps as reference  time"
        );
        let report = |name: &str, p: &dyn Policy, clock: Instant| {
            let (s, realized, sets) = score(p);
            let (m, se) = mean_se(&s);
            let (d, dse) = diff(&s, best);
            let (rm, _) = mean_se(&realized);
            let agree = sets.iter().zip(&ref_sets).filter(|(a, b)| a == b).count();
            println!(
                "  {name:<26} {m:+.4} ± {se:.4}  {d:+.4} ± {dse:.4}      {:>5.1}%               {:.0}s  (realized {rm:+.4})",
                100.0 * agree as f64 / n as f64,
                clock.elapsed().as_secs_f64()
            );
        };
        report("reference (exact re-plan)", &reference, clock);
        for &inner in &input.inners {
            for hone_mean in [false, true] {
                let clock = Instant::now();
                let mut search = Search::new(
                    input.goals.iter().map(|&g| six(g)).collect(),
                    inner,
                    input.seed + 7,
                );
                search.hone_mean = hone_mean;
                let name = format!(
                    "Search {inner}{}",
                    if hone_mean { ", honing mean" } else { "" }
                );
                report(&name, &search, clock);
            }
        }
        let clock = Instant::now();
        let top = six(std::array::from_fn(|p| {
            input.goals.iter().map(|g| g[p]).max().unwrap()
        }));
        let fixed = Arc::new(Fixed::new(&world, top, false, &[]));
        report("Ahead", &Ahead::new(fixed, Player::Juiced(true)), clock);
        let mut paths: Vec<Vec<String>> = ref_sets.iter().take(400).cloned().collect();
        paths.sort();
        paths.dedup();
        println!("reference step sets (first 400 plays): {}", paths.len());
        for p in paths.iter().take(12) {
            println!("  {}", p.join(" "));
        }
    }
    println!("\ntotal {:.0}s", all.elapsed().as_secs_f64());
}
