//! Does re-planning switch between honing and an accessory with honing luck? (research/combat power/README.md)
//! arg: input JSON {payload, model, accessories, goals, piece_order, gs, plays, seed}
//! Per G: the best whole plans from the start, the re-planned choice after each outcome of the
//! first step, and fixed plans against re-planning on the same luck.
use hf_combat_power::cp::CpModel;
use hf_combat_power::policy::{Ordered, Replan};
use hf_combat_power::{
    Accessory, Action, Outcome, Policy, World, exact, mean_se, sampled, threads,
};
use hf_core::payload::Payload;
use hf_core::ui::gold_dist::{add_outcome, live_rows};
use serde::Deserialize;
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    payload: Payload,
    model: CpModel,
    accessories: Vec<Accessory>,
    goals: Vec<[usize; 6]>,
    piece_order: Vec<usize>,
    gs: Vec<f64>,
    /// 0: the decisions only
    plays: usize,
    seed: u64,
    /// only these outcomes of the first step in the decision map
    #[serde(default)]
    map_taps: Option<Vec<usize>>,
}

const NAMES: [&str; 6] = ["H", "S", "C", "P", "G", "W"];

fn plan_name(world: &World, goal: &[usize; 6], acc: u32) -> String {
    let mut parts: Vec<String> = (0..6)
        .filter(|&p| goal[p] > world.model.start[p])
        .map(|p| format!("{}{}", NAMES[p], goal[p]))
        .collect();
    parts.extend(
        (0..world.accessories.len())
            .filter(|a| acc >> a & 1 == 1)
            .map(|a| world.accessories[a].name.clone()),
    );
    if parts.is_empty() {
        "nothing".into()
    } else {
        parts.join(" ")
    }
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    let input: Input = serde_json::from_reader(std::fs::File::open(path).unwrap()).unwrap();
    let labels = input.payload.material_labels.clone();
    for &g in &input.gs {
        let world = World::new(
            input.payload.clone(),
            input.model.clone(),
            input.accessories.clone(),
            None,
            g,
        );
        let replan = Replan::new(input.goals.clone(), input.piece_order.clone());
        println!("\n## G = {:.0}k gold per 1% CP", g / 1e3);
        let start = world.start();
        let clock = Instant::now();
        let cands = replan.candidates(&world, &start);
        println!(
            "{} whole plans from the start in {:.1}s",
            cands.len(),
            clock.elapsed().as_secs_f64()
        );
        for c in cands.iter().take(8) {
            println!(
                "  {:<22} value {:+.4}  gain {:.4}%  cost {:.0}",
                plan_name(&world, &c.goal, c.accessories),
                c.value,
                c.gain,
                c.cost
            );
        }

        // the mean use of each upgrade of the best plan, juice as solved
        for u in &cands[0].upgrades {
            let mut used = vec![0.0; world.rows()];
            for (i, &p) in u.normal_dist.iter().enumerate() {
                let mut one = vec![0.0; world.rows()];
                add_outcome(u, &live_rows(u), (i, 0, 0), &mut one);
                for r in 0..used.len() {
                    used[r] += p * one[r];
                }
            }
            let shown: Vec<String> = (0..used.len())
                .filter(|&r| used[r] > 0.0)
                .map(|r| format!("{} {:.0}", labels[r], used[r]))
                .collect();
            println!(
                "  mean use {}{}: {}",
                NAMES[u.piece_index],
                u.upgrade_index + 1,
                shown.join(", ")
            );
        }

        // the choice after each outcome of the first step, runs of the same choice merged
        let first = replan.next(&world, &start);
        if let Action::Hone(u) = &first {
            println!(
                "after {}{} (taps: chance, then the re-planned whole plan):",
                NAMES[u.piece_index],
                u.upgrade_index + 1
            );
            let clock = Instant::now();
            let mut runs: Vec<(usize, usize, f64, String, f64, f64)> = Vec::new();
            for (i, &p) in u.normal_dist.iter().enumerate() {
                if p <= 0.0 || input.map_taps.as_ref().is_some_and(|t| !t.contains(&i)) {
                    continue;
                }
                let child = world.apply(&start, &first, &Outcome::Taps(i));
                if input.map_taps.as_ref().is_some_and(|t| t.len() == 1) {
                    for c in replan.candidates(&world, &child).iter().take(10) {
                        println!(
                            "    {:<22} value {:+.4}  gain {:.4}%  cost {:.0}",
                            plan_name(&world, &c.goal, c.accessories),
                            c.value,
                            c.gain,
                            c.cost
                        );
                    }
                }
                let c = replan.choose(&world, &child);
                let name = plan_name(&world, &c.goal, child.accessories | c.accessories);
                let gold = child.used[world.gold_row];
                match runs.last_mut() {
                    Some(last) if last.3 == name => {
                        last.1 = i;
                        last.2 += p;
                        last.5 = gold;
                    }
                    _ => runs.push((i, i, p, name, gold, gold)),
                }
            }
            for (a, b, p, name, g0, g1) in runs {
                println!(
                    "  taps {a:>2}-{b:<2} {:>5.1}%  gold used {:.0}k-{:.0}k  -> {name}",
                    100.0 * p,
                    g0 / 1e3,
                    g1 / 1e3
                );
            }
            println!("  ({:.1}s)", clock.elapsed().as_secs_f64());
        }

        if input.plays == 0 {
            continue;
        }
        // fixed plans against re-planning, same luck
        let clock = Instant::now();
        let mut fixed: Vec<(String, Ordered, Vec<f64>)> = cands
            .iter()
            .map(|c| {
                let plan = c.fixed();
                let scores =
                    sampled(&world, &plan, &start, input.plays, input.seed, threads()).scores(g);
                (plan_name(&world, &c.goal, c.accessories), plan, scores)
            })
            .collect();
        fixed.sort_by(|a, b| mean_se(&b.2).0.total_cmp(&mean_se(&a.2).0));
        let re = sampled(&world, &replan, &start, input.plays, input.seed, threads());
        let re_scores = re.scores(g);
        println!(
            "scores over {} plays ({:.1}s):",
            input.plays,
            clock.elapsed().as_secs_f64()
        );
        let (m, se) = mean_se(&re_scores);
        println!("  re-plan                 {m:+.4} ± {se:.4}");
        for (name, _, s) in fixed.iter().take(4) {
            let (m, se) = mean_se(s);
            let diff: Vec<f64> = re_scores.iter().zip(s).map(|(a, b)| a - b).collect();
            let (d, dse) = mean_se(&diff);
            println!("  fixed {name:<17} {m:+.4} ± {se:.4}   re-plan gains {d:+.4} ± {dse:.4}");
        }

        // the best fixed plan scored exactly, against the sampled score and the evaluator's
        let (name, plan, s) = &fixed[0];
        let leaves: f64 = plan
            .steps
            .iter()
            .map(|a| match a {
                Action::Hone(u) => u.normal_dist.iter().filter(|&&p| p > 0.0).count() as f64,
                _ => 1.0,
            })
            .product();
        if leaves <= 2e6 {
            let (pct, gold) = exact(&world, plan, &start);
            let c = cands
                .iter()
                .find(|c| plan_name(&world, &c.goal, c.accessories) == *name)
                .unwrap();
            println!(
                "  check {name}: exact {:+.4} (gold {gold:.0}), sampled {:+.4}, evaluator {:+.4} (gold {:.0})",
                pct - gold / g,
                mean_se(s).0,
                c.gain - c.cost / g,
                c.cost
            );
        }
        let mut paths: Vec<&Vec<String>> = re.steps.iter().take(6).collect();
        paths.dedup();
        for p in paths {
            println!("  play: {}", p.join(" "));
        }
    }
}
