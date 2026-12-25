//! Checks `Ahead` (juice by tap and tap caps) inside the framework on small honing scenarios: every
//! outcome enumerated, against the optimum with juice free, and against sampled plays.
//! args: scenarios JSON from policy_tuning/gen.py (pairs), plays
use hf_combat_power::cp::{CpModel, PIECES, levels};
use hf_combat_power::fixed::{Fixed, Player};
use hf_combat_power::policy::Ahead;
use hf_combat_power::{World, exact, mean_se, par_map, sampled};
use hf_core::payload::Payload;
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
struct Scenario {
    name: String,
    g: f64,
    #[serde(deserialize_with = "levels")]
    top: [usize; PIECES],
    model: CpModel,
    payload: Payload,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scenarios: Vec<Scenario> =
        serde_json::from_reader(std::fs::File::open(&args[1]).unwrap()).unwrap();
    let n: usize = args[2].parse().unwrap();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let rows = pool.install(|| {
        par_map(&scenarios, |s| {
            let mut w = World::new(s.payload.clone(), s.model.clone(), vec![], None, s.g);
            let f = Arc::new(Fixed::new(&w, s.top, false, &[]));
            let base = f.worth(&w, &w.start());
            let best = f.optimum(true, 100_000_000);
            let policy = Ahead::new(f.clone(), Player::Juiced(true));
            let (pct, gold) = exact(&w, &policy, &w.start());
            let plain = sampled(&w, &policy, &w.start(), n, 1);
            w.control = Some(f);
            let controlled = sampled(&w, &policy, &w.start(), n, 1);
            let bails = plain
                .steps
                .iter()
                .flatten()
                .filter(|s| s.ends_with("(bail)"));
            (
                base,
                best,
                pct - gold / s.g,
                mean_se(&plain.scores(s.g)),
                mean_se(&plain.replaced(s.g, true)),
                mean_se(&controlled.replaced(s.g, true)),
                bails.count() as f64 / n as f64,
            )
        })
    });
    println!(
        "name fixed optimum exact | realized, replaced, replaced with control | bails per play"
    );
    for (s, (base, best, x, a, b, c, bails)) in scenarios.iter().zip(&rows) {
        println!(
            "{} {base:.4} {} {x:.4} | {:.4} ± {:.4}, {:.4} ± {:.4}, {:.4} ± {:.4} | {bails:.2}",
            s.name,
            best.map_or("-".into(), |b| format!("{b:.4}")),
            a.0,
            a.1,
            b.0,
            b.1,
            c.0,
            c.1
        );
    }
    let gaps: Vec<f64> = rows.iter().filter_map(|r| Some(r.1? - r.2)).collect();
    let (m, se) = mean_se(&gaps);
    let ends = gaps
        .iter()
        .fold((0.0f64, 0.0f64), |a, &b| (a.0.min(b), a.1.max(b)));
    println!(
        "\noptimum - exact, {} scenarios: {m:+.6} ± {se:.6}, from {:+.6} to {:+.6}",
        gaps.len(),
        ends.0,
        ends.1
    );
    println!(
        "exact - best fixed plan: {:+.5}",
        mean_se(&rows.iter().map(|r| r.2 - r.0).collect::<Vec<_>>()).0
    );
    for (name, f) in [
        ("realized", 0),
        ("replaced", 1),
        ("replaced with control", 2),
    ] {
        let at = |r: &(
            f64,
            Option<f64>,
            f64,
            (f64, f64),
            (f64, f64),
            (f64, f64),
            f64,
        )| { [r.3, r.4, r.5][f] };
        let z: Vec<f64> = (rows.iter())
            .filter(|r| at(r).1 > 1e-9)
            .map(|r| (at(r).0 - r.2) / at(r).1)
            .collect();
        let se = rows.iter().map(|r| at(r).1).sum::<f64>() / rows.len() as f64;
        println!(
            "sampled {name}: mean SE {se:.5}; (sampled - exact) / SE over {}: mean {:+.2}, sd {:.2}",
            z.len(),
            mean_se(&z).0,
            mean_se(&z).1 * (z.len() as f64).sqrt()
        );
    }
}
