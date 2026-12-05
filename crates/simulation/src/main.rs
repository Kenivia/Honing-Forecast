//! Simulated buying players against observed prices (`AI notes/Forecasting/Simulation.md`).
//! Usage: hf-simulation <config.json>; writes bought.csv, spent.csv, steps.csv, ilvl.csv (characters per 10-ilvl bin),
//! pools.csv (each step pool's mean use), ages.csv (the age rule's weeks), held.csv and hones.csv (a sample of characters'
//! holdings each week and gold around each commitment) and timing.json into the config's `out`.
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
    let n = inputs.steps.len();
    let mut means = "region,week,step,label,use\n".to_string();
    let mut ages = "region,state,ilvl,q,income,size,weeks\n".to_string();
    let mut held = format!(
        "region,week,character,ilvl,income,gold,{}\n",
        sim::HELD.join(",")
    );
    let mut hones = "region,week,character,ilvl,upgrades,gold_before,gold_after\n".to_string();
    let (mut bought, mut spent, mut steps, mut ilvl) = (
        "region,model,week,label,units\n".to_string(),
        "region,model,week,gold\n".to_string(),
        "region,model,week,step,at,parked,commits\n".to_string(),
        "region,model,week,ilvl,at,parked,active,committing\n".to_string(),
    );
    let mut timing = serde_json::Map::new();
    for region in &cfg.regions {
        let t = Instant::now();
        let pools = prep::pools(&inputs, region, cfg.pool, cfg.seed);
        let t_prep = t.elapsed().as_secs_f64();
        for (week, row) in inputs.weeks.iter().zip(&pools.step) {
            for (s, pool) in row.iter().enumerate() {
                for (&g, m) in pool.rows.iter().zip(&pool.mean) {
                    writeln!(means, "{region},{week},{s},{},{m}", all[g]).unwrap();
                }
            }
        }
        let mut world = sim::World::new(&inputs, &pools, region);
        world.fill_ages(&cfg);
        let mut keys: Vec<_> = world.ages.iter().collect();
        keys.sort_by(|a, b| a.0.cmp(b.0));
        for ((s, q, m, z), a) in keys {
            let (q, m, z) = (f64::from_bits(*q), f64::from_bits(*m), f64::from_bits(*z));
            writeln!(
                ages,
                "{region},{s},{},{q},{m},{z},{a}",
                inputs.start_states[*s].ilvl
            )
            .unwrap();
        }
        let t = Instant::now();
        let arrive = sim::arrivals(&world, &cfg);
        let c = sim::full(&world, &cfg, &arrive);
        let t_full = t.elapsed().as_secs_f64();
        for (w, i, b, m, gold, own) in &c.held {
            let own: Vec<String> = own.iter().map(|x| x.to_string()).collect();
            let week = &inputs.weeks[*w];
            writeln!(
                held,
                "{region},{week},{i},{},{m},{gold},{}",
                1640 + 10 * b,
                own.join(",")
            )
            .unwrap();
        }
        for (w, i, b, k, before, after) in &c.hones {
            let week = &inputs.weeks[*w];
            writeln!(
                hones,
                "{region},{week},{i},{},{k},{before},{after}",
                1640 + 10 * b
            )
            .unwrap();
        }
        let t = Instant::now();
        let [b, a, zero] = sim::paired(&world, &cfg, &arrive, &c);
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
                if *model == "a" || *model == "0" {
                    continue;
                }
                for s in 0..=n {
                    let commits = if s < n { acc.commits[w * n + s] } else { 0.0 };
                    let (at, parked) = (acc.at[w * (n + 1) + s], acc.parked[w * (n + 1) + s]);
                    writeln!(steps, "{region},{model},{week},{s},{at},{parked},{commits}").unwrap();
                }
                for k in 0..sim::BINS {
                    let x = w * sim::BINS + k;
                    let (at, parked) = (acc.bin_at[x], acc.bin_parked[x]);
                    let (active, committing) = (acc.bin_active[x], acc.bin_committing[x]);
                    writeln!(
                        ilvl,
                        "{region},{model},{week},{},{at},{parked},{active},{committing}",
                        1640 + 10 * k
                    )
                    .unwrap();
                }
            }
        }
    }
    let out = std::path::Path::new(&cfg.out);
    std::fs::create_dir_all(out).unwrap();
    for (name, text) in [
        ("bought.csv", bought),
        ("spent.csv", spent),
        ("steps.csv", steps),
        ("ilvl.csv", ilvl),
        ("pools.csv", means),
        ("ages.csv", ages),
        ("held.csv", held),
        ("hones.csv", hones),
    ] {
        std::fs::write(out.join(name), text).unwrap();
    }
    std::fs::write(
        out.join("timing.json"),
        serde_json::to_string(&timing).unwrap(),
    )
    .unwrap();
}
