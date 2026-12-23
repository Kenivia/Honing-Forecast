//! Honing against a simulation that shares nothing but the tables, and its speed:
//! `cargo run --release -p hf-cp --example honing_check`
use hf_cp::honing::Upgrade;
use hf_cp::parts::Honed;
use hf_cp::system::{FUSION, Market};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::hint::black_box;
use std::time::Instant;

const PLAYS: usize = 1_000_000;

/// taps, gold, stones, fusion and juice of one play, Artisan's in f64 bp
fn play(rng: &mut StdRng, slot: Honed, level: usize, juice: &impl Fn(f64) -> f64) -> [f64; 5] {
    let t = slot.table();
    let (mut artisan, mut taps, mut juiced) = (0.0, 0.0, 0.0);
    loop {
        taps += 1.0;
        if artisan >= 21_500.0 {
            break;
        }
        let j = juice(artisan);
        let rate = t.rate_bp[level] * (1.0 + j / t.juice[level] as f64);
        juiced += j;
        if rng.random::<f64>() < rate / 10_000.0 {
            break;
        }
        artisan += rate;
    }
    [
        taps,
        taps * t.gold[level],
        taps * t.stone[level],
        taps * t.fusion[level],
        juiced,
    ]
}

fn main() {
    let price = Market::korea().materials;
    let mut rng = StdRng::seed_from_u64(1);
    let mut worst: f64 = 0.0;
    println!("slot level juice: taps, gold, stones, fusion, juice as computed / simulated (z)");
    for (slot, level) in [
        (Honed::Weapon, 4),
        (Honed::Weapon, 15),
        (Honed::Weapon, 24),
        (Honed::Vambrace, 8),
        (Honed::Vambrace, 22),
        (Honed::Armour, 11),
        (Honed::Armour, 21),
    ] {
        let up = Upgrade::new(slot, level);
        let best = up.best(&price);
        for name in ["none", "full", "best"] {
            let policy = |a: usize| match name {
                "none" => 0,
                "full" => up.juice,
                _ => best.juice(a),
            };
            let plan = up.plan(0, policy);
            let step = up.step(&plan);
            let stone = up.stone_material;
            let mut mean = [0.0; 5];
            for o in &step.outcomes {
                let x = [
                    o.used[FUSION] / up.fusion,
                    o.gold,
                    o.used[stone],
                    o.used[FUSION],
                    o.used[up.juice_material],
                ];
                (0..5).for_each(|i| mean[i] += o.p * x[i]);
            }
            // the simulation's Artisan's is the sum of rates, as the DP's policy takes it
            let table: Vec<usize> = (0..=21_500)
                .map(|a| match name {
                    "best" => best.juice(a),
                    _ => policy(a),
                })
                .collect();
            let juice = |a: f64| table[a.round() as usize] as f64;
            let (mut sum, mut sq) = ([0.0; 5], [0.0; 5]);
            for _ in 0..PLAYS {
                let x = play(&mut rng, slot, level, &juice);
                for i in 0..5 {
                    sum[i] += x[i];
                    sq[i] += x[i] * x[i];
                }
            }
            print!("{slot:?} {level} {name}:");
            for i in 0..5 {
                let m = sum[i] / PLAYS as f64;
                let se = ((sq[i] / PLAYS as f64 - m * m).max(0.0) / PLAYS as f64).sqrt();
                let z = if se > 0.0 { (m - mean[i]) / se } else { 0.0 };
                worst = worst.max(z.abs());
                print!("  {:.3}/{:.3} ({z:+.1})", mean[i], m);
            }
            let used: std::collections::BTreeSet<usize> = plan.iter().copied().collect();
            println!("  | juice used a tap {used:?}");
        }
    }
    println!("worst |z| {worst:.2}");

    let slots = [
        Honed::Weapon,
        Honed::Vambrace,
        Honed::Armour,
        Honed::Armour,
        Honed::Armour,
        Honed::Armour,
        Honed::Armour,
        Honed::Armour,
    ];
    for (name, list) in [("8 slots", &slots[..]), ("3 tables", &slots[..3])] {
        let mut times: Vec<f64> = (0..21)
            .map(|_| {
                let start = Instant::now();
                for &slot in list {
                    for level in 0..25 {
                        let up = Upgrade::new(slot, level);
                        black_box(up.best(black_box(&price)).gold(0));
                    }
                }
                start.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "{name}, 0 to +25: median {:.2} ms, least {:.2} ms",
            times[10], times[0]
        );
    }

    let start = Instant::now();
    let mut count = Vec::new();
    for slot in &slots[..3] {
        for level in 0..25 {
            count.push(Upgrade::new(*slot, level).ways(0, &price).len());
        }
    }
    println!(
        "ways of 3 tables: {:.1} ms, {} to {} an upgrade",
        start.elapsed().as_secs_f64() * 1e3,
        count.iter().min().unwrap(),
        count.iter().max().unwrap()
    );
}
