//! Simulated buying players against observed prices (`AI notes/Forecasting/Simulation.md`).
//! Usage: hf-simulation <config.json>; writes bought.csv, spent.csv, steps.csv, pools.csv (each pool's mean use) and
//! timing.json into the config's `out`.
mod prep;
mod sim;

use std::fmt::Write;
use std::time::Instant;

const MODELS: [&str; 4] = ["c", "b", "a", "0"];

fn main() {
    let cfg: sim::Config =
        serde_json::from_str(&std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap())
            .unwrap();
    let inputs: prep::Inputs =
        serde_json::from_str(&std::fs::read_to_string(&cfg.inputs).unwrap()).unwrap();
    let all = prep::labels();
    let mut means = "region,week,step,label,use\n".to_string();
    let (mut bought, mut spent, mut steps) = (
        "region,model,week,label,units\n".to_string(),
        "region,model,week,gold\n".to_string(),
        "region,model,week,step,at,parked,commits\n".to_string(),
    );
    let mut timing = serde_json::Map::new();
    for region in &cfg.regions {
        let t = Instant::now();
        let pools = prep::pools(&inputs, region, cfg.pool, cfg.seed);
        let t_prep = t.elapsed().as_secs_f64();
        for (week, row) in inputs.weeks.iter().zip(&pools) {
            for (s, pool) in row.iter().enumerate() {
                for (&g, m) in pool.rows.iter().zip(&pool.mean) {
                    if *m > 0.0 {
                        writeln!(means, "{region},{week},{s},{},{m}", all[g]).unwrap();
                    }
                }
            }
        }
        let world = sim::World::new(&inputs, &pools, region);
        let t = Instant::now();
        let arrive = sim::arrivals(&world, &cfg);
        let c = sim::full(&world, &cfg, &arrive);
        let t_full = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let [b, a, zero] = sim::paired(&world, &cfg, &arrive, &c.commits);
        let t_paired = t.elapsed().as_secs_f64();
        timing.insert(
            region.clone(),
            serde_json::json!({"prep_s": t_prep, "full_s": t_full, "paired_s": t_paired}),
        );
        eprintln!("{region}: prep {t_prep:.1} s, full {t_full:.1} s, paired {t_paired:.1} s");
        for (model, acc) in MODELS.iter().zip([c, b, a, zero]) {
            let acc = acc.per_character(cfg.agents);
            for (w, week) in inputs.weeks.iter().enumerate() {
                writeln!(spent, "{region},{model},{week},{}", acc.spent[w]).unwrap();
                for (g, label) in all.iter().enumerate() {
                    let x = acc.bought[w * all.len() + g];
                    if x > 0.0 {
                        writeln!(bought, "{region},{model},{week},{label},{x}").unwrap();
                    }
                }
                for s in 0..=inputs.steps.len() {
                    let commits = if s < inputs.steps.len() {
                        acc.commits[w * inputs.steps.len() + s]
                    } else {
                        0.0
                    };
                    let at = acc.at[w * (inputs.steps.len() + 1) + s];
                    let parked = acc.parked[w * (inputs.steps.len() + 1) + s];
                    writeln!(steps, "{region},{model},{week},{s},{at},{parked},{commits}").unwrap();
                }
            }
        }
    }
    let out = std::path::Path::new(&cfg.out);
    std::fs::create_dir_all(out).unwrap();
    std::fs::write(out.join("bought.csv"), bought).unwrap();
    std::fs::write(out.join("spent.csv"), spent).unwrap();
    std::fs::write(out.join("steps.csv"), steps).unwrap();
    std::fs::write(out.join("pools.csv"), means).unwrap();
    std::fs::write(
        out.join("timing.json"),
        serde_json::to_string(&timing).unwrap(),
    )
    .unwrap();
}
