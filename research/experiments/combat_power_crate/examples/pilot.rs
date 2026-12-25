//! The policy tuning experiment (research/experiments/combat power/README.md): checks the tabulated plan
//! values and the juice pass, then compares policies on the same luck.
//! args: scenarios JSON from policy_tuning/gen.py, plays per scenario, scenarios also run with
//! juice re-solved by the optimizer, random weights tried, juice sets to have tables for (1 solved
//! for everything in reach, 2 each goal's too, 3 with part of the stock gone too; default 2)
use hf_combat_power::cp::{CpModel, six};
use hf_combat_power::fixed::{Cache, Eval, Fixed, Play, Player, Step, play};
use hf_combat_power::policy::{Candidate, Replan};
use hf_combat_power::{World, exact, mean_se, par_map};
use hf_core::payload::Payload;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use serde::Deserialize;
use std::time::Instant;

#[derive(Deserialize)]
struct Scenario {
    name: String,
    char: String,
    g: f64,
    top: [usize; 6],
    model: CpModel,
    payload: Payload,
}

fn quantiles(mut xs: Vec<f64>) -> String {
    if xs.is_empty() {
        return "none".into();
    }
    xs.sort_by(f64::total_cmp);
    let at = |q: f64| xs[((xs.len() - 1) as f64 * q).round() as usize];
    [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0]
        .map(|q| format!("{:+.4}", at(q)))
        .join(" ")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scenarios: Vec<Scenario> =
        serde_json::from_reader(std::fs::File::open(&args[1]).unwrap()).unwrap();
    let n: usize = args[2].parse().unwrap();
    let clock = Instant::now();
    let built: Vec<(World, Fixed)> = par_map(&scenarios, |s| {
        let w = World::new(s.payload.clone(), s.model.clone(), vec![], None, s.g);
        let f = Fixed::new(&w, six(s.top), false, &[]);
        (w, f)
    });
    let build = |goals: bool, gone: &[f64]| -> Vec<Fixed> {
        let clock = Instant::now();
        let items: Vec<usize> = (0..built.len()).collect();
        let out = par_map(&items, |&i| {
            Fixed::new(&built[i].0, six(scenarios[i].top), goals, gone)
        });
        println!("more juice sets, {:.0}s", clock.elapsed().as_secs_f64());
        out
    };
    let sets: usize = args.get(5).map_or(2, |x| x.parse().unwrap());
    let by_goal = if sets > 1 { build(true, &[]) } else { vec![] };
    let by_stock = if sets > 2 {
        build(true, &[0.5, 1.0])
    } else {
        vec![]
    };
    println!(
        "{} scenarios built, {:.0}s",
        built.len(),
        clock.elapsed().as_secs_f64()
    );

    // the tables against every outcome enumerated, on the largest goals of up to two upgrades
    let off = par_map(&(0..built.len().min(20)).collect::<Vec<usize>>(), |&i| {
        let (w, f) = &built[i];
        let mut plans = vec![];
        f.values(&f.begin(), &mut plans);
        (0..plans.len())
            .filter(|&b| f.levels(b).iter().sum::<usize>() <= f.start.iter().sum::<usize>() + 2)
            .map(|b| {
                let goal = f.levels(b);
                let c = Candidate {
                    goal,
                    accessories: 0,
                    value: 0.0,
                    gain: 0.0,
                    cost: 0.0,
                    upgrades: (f.upgrades.iter())
                        .filter(|u| u.upgrade_index < goal[u.piece_index])
                        .cloned()
                        .collect(),
                };
                let (pct, gold) = exact(w, &c.fixed(), &w.start());
                (pct - gold / w.g - plans[b]).abs()
            })
            .fold(0.0, f64::max)
    });
    println!(
        "tables against exact, up to 20 scenarios: largest error {:.1e} %CP",
        off.iter().fold(0.0f64, |a, &b| a.max(b))
    );

    let first = |f: &Fixed, player: Player| player.next(f, &f.begin(), &mut vec![]);
    let off = par_map(&built, |(w, f)| {
        let step = first(f, Player::Juiced(true));
        (
            f.check_pass(&f.begin()),
            step.map_or(0.0, |s| f.check(w, &s)),
        )
    });
    println!(
        "juice pass held to the fixed juice against capped: {:.1e} %CP; its steps against the optimizer's evaluator: {:.1e} relative",
        off.iter().fold(0.0f64, |a, b| a.max(b.0)),
        off.iter().fold(0.0f64, |a, b| a.max(b.1))
    );

    let run = |fs: &[&Fixed], player: &Player, n: usize| -> (Vec<Vec<Play>>, f64) {
        let clock = Instant::now();
        let caches: Vec<Cache> = fs.iter().map(|_| Cache::default()).collect();
        let items: Vec<(usize, u64)> = (0..built.len())
            .flat_map(|s| (0..n as u64).map(move |i| (s, i)))
            .collect();
        let mut plays = par_map(&items, |&(s, i)| {
            play(fs[s], player, &caches[s], s as u64, i)
        })
        .into_iter();
        let out = (0..built.len())
            .map(|_| plays.by_ref().take(n).collect())
            .collect();
        (out, clock.elapsed().as_secs_f64())
    };
    let base: Vec<f64> = (built.iter())
        .map(|(_, f)| f.best(&f.begin(), &mut vec![]).value)
        .collect();
    println!("best fixed plan's value: {}", quantiles(base.clone()));
    for (name, fs) in [("by goal", &by_goal), ("by goal and stock", &by_stock)] {
        if fs.is_empty() {
            continue;
        }
        let d: Vec<f64> = (fs.iter().zip(&base))
            .map(|(f, b)| f.best(&f.begin(), &mut vec![]).value - b)
            .collect();
        let (m, se) = mean_se(&d);
        println!("  with juice {name}: {m:+.5} ± {se:.5}; {}", quantiles(d));
    }

    // the optimum with bail-outs, few scenarios at a time: up to 400 MB each
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .unwrap();
    let optimum = |free: bool| -> Vec<Option<f64>> {
        let clock = Instant::now();
        let best = pool.install(|| par_map(&built, |(_, f)| f.optimum(free, 100_000_000)));
        println!(
            "optimum, juice {}, solved for {} scenarios, {:.0}s",
            if free { "free" } else { "fixed" },
            best.iter().flatten().count(),
            clock.elapsed().as_secs_f64()
        );
        best
    };
    let best = optimum(false);
    let best_free = optimum(true);

    let fixed: Vec<&Fixed> = built.iter().map(|b| &b.1).collect();
    let goal: Vec<&Fixed> = by_goal.iter().collect();
    let stock: Vec<&Fixed> = by_stock.iter().collect();
    let e = Eval::default;
    let few = n.min(200);
    let players = [
        ("A first step", &fixed, Player::First, n),
        ("B ahead", &fixed, Player::Ahead(e()), n),
        ("A taps", &fixed, Player::FirstTaps, n),
        ("B taps", &fixed, Player::Capped(e()), n),
        ("D taps", &fixed, Player::CappedDeeper, n.min(100)),
        ("goal ahead", &goal, Player::Ahead(e()), n),
        ("goal taps", &goal, Player::Capped(e()), n),
        ("stock taps", &stock, Player::Capped(e()), n),
        ("juice ahead", &fixed, Player::Juiced(false), few),
        ("juice taps", &fixed, Player::Juiced(true), few),
        ("goal juice ahead", &goal, Player::Juiced(false), few),
        ("goal juice taps", &goal, Player::Juiced(true), few),
        ("stock juice taps", &stock, Player::Juiced(true), few),
    ];
    let mut done: Vec<(&str, Vec<Vec<Play>>)> = vec![];
    let mut all = vec![];
    for (name, fs, player, n) in players {
        if fs.is_empty() {
            continue;
        }
        let (plays, secs) = run(fs, &player, n);
        let gain = |x: &dyn Fn(&Play) -> f64| -> Vec<f64> {
            plays
                .iter()
                .zip(&base)
                .map(|(p, b)| p.iter().map(x).sum::<f64>() / n as f64 - b)
                .collect()
        };
        let gains = gain(&|p| p.score);
        let (m, se) = mean_se(&gains);
        let (bias, bias_se) = mean_se(
            &(plays
                .iter()
                .flatten()
                .map(|p| p.realized - p.score)
                .collect::<Vec<_>>()),
        );
        let sd = |x: &dyn Fn(&Play) -> f64| {
            let v = plays
                .iter()
                .map(|p| mean_se(&p.iter().map(x).collect::<Vec<_>>()).1.powi(2) * n as f64);
            (v.sum::<f64>() / plays.len() as f64).sqrt()
        };
        println!(
            "\n{name}: gain over best fixed {m:+.5} ± {se:.5} across scenarios, {secs:.1}s for {n} plays each"
        );
        println!(
            "  per play sd: realized {:.3}, luck removed {:.4}; realized − luck removed {bias:+.4} ± {bias_se:.4}",
            sd(&|p| p.realized),
            sd(&|p| p.score)
        );
        let compare = |label: &str| {
            let Some((_, other)) = done.iter().find(|d| d.0 == label) else {
                return;
            };
            let d: Vec<Vec<f64>> = (plays.iter().zip(other))
                .map(|(x, y)| x.iter().zip(y).map(|(x, y)| x.score - y.score).collect())
                .collect();
            let per: Vec<(f64, f64)> = d.iter().map(|d| mean_se(d)).collect();
            let means: Vec<f64> = per.iter().map(|p| p.0).collect();
            let (m, se) = mean_se(&means);
            let luck = (per.iter().map(|p| p.1.powi(2)).sum::<f64>()).sqrt() / per.len() as f64;
            let within =
                (per.iter().map(|p| p.1.powi(2) * n as f64).sum::<f64>() / per.len() as f64).sqrt();
            println!(
                "  − {label}: {m:+.5} ± {luck:.5} (luck only), ± {se:.5} (across scenarios); per play sd {within:.4}"
            );
            println!(
                "    scenarios better / worse by 3 SE: {} / {}; spread {}",
                per.iter().filter(|p| p.0 > 3.0 * p.1 + 1e-6).count(),
                per.iter().filter(|p| p.0 < -3.0 * p.1 - 1e-6).count(),
                quantiles(means)
            );
        };
        for other in ["B ahead", "B taps", "juice taps", "goal juice taps"] {
            compare(other);
        }
        println!(
            "  bail-outs per play {:.3}; scenarios with any {}",
            plays.iter().flatten().map(|p| p.bails as f64).sum::<f64>() / (n * plays.len()) as f64,
            plays
                .iter()
                .filter(|p| p.iter().any(|p| p.bails > 0))
                .count()
        );
        for (label, best) in [("fixed", &best), ("free", &best_free)] {
            let gaps: Vec<f64> = (0..built.len())
                .filter_map(|i| Some(best[i]? - base[i] - gains[i]))
                .collect();
            if gaps.is_empty() {
                continue;
            }
            let (m, se) = mean_se(&gaps);
            println!(
                "  optimum, juice {label} - this, {} scenarios: {m:+.5} ± {se:.5}; spread {}",
                gaps.len(),
                quantiles(gaps)
            );
        }
        done.push((name, plays));
        all.push((name, gains));
    }

    println!(
        "\nname char G upgrades optimum optimum_free fixed {}",
        all.iter()
            .map(|x| x.0.replace(' ', "_"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for (i, s) in scenarios.iter().enumerate() {
        println!(
            "{} {} {:.0}k {} {} {} {:.4} {}",
            s.name,
            s.char,
            s.g / 1e3,
            built[i].1.upgrades.len(),
            best[i].map_or("-".into(), |v| format!("{v:.4}")),
            best_free[i].map_or("-".into(), |v| format!("{v:.4}")),
            base[i],
            all.iter()
                .map(|x| format!("{:+.4}", x.1[i]))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }

    // first steps where free juice gains most
    let of = |name: &str| &all.iter().find(|x| x.0 == name).unwrap().1;
    let (with, without) = (of("juice taps"), of("B taps"));
    let mut order: Vec<usize> = (0..built.len()).collect();
    order.sort_by(|&a, &b| (with[b] - without[b]).total_cmp(&(with[a] - without[a])));
    let show = |step: Option<Step>, f: &Fixed| match step {
        None => "stop".to_string(),
        Some(s) => format!(
            "piece {} +{} cap {}/{} juice {}",
            s.piece,
            f.start[s.piece] + 1,
            s.cap.min(s.how.p.len()),
            s.how.p.len(),
            (s.how.juice.iter().take(s.cap))
                .map(|m| m.to_string())
                .collect::<String>()
        ),
    };
    println!("\nfirst steps, B taps / juice taps (juice by tap: 1 breath, 2 book, 3 both)");
    for &i in order.iter().take(12) {
        println!(
            "{} {:+.4}: {} / {}",
            scenarios[i].name,
            with[i] - without[i],
            show(first(fixed[i], Player::Capped(e())), fixed[i]),
            show(first(fixed[i], Player::Juiced(true)), fixed[i])
        );
    }

    // by size
    for k in 1..=9 {
        let of: Vec<usize> = (0..built.len())
            .filter(|&i| built[i].1.upgrades.len() == k)
            .collect();
        if !of.is_empty() {
            let m = |x: &dyn Fn(usize) -> f64| {
                let (m, se) = mean_se(&of.iter().map(|&i| x(i)).collect::<Vec<_>>());
                format!("{m:+.4} ± {se:.4}")
            };
            println!(
                "{k} upgrades, {} scenarios: fixed {}, gains {}",
                of.len(),
                m(&|i| base[i]),
                all.iter()
                    .map(|x| format!("{} {}", x.0, m(&|i| x.1[i])))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }

    // the best of many random weights, on the luck it was picked on and on new luck
    let mut rng = SmallRng::seed_from_u64(5);
    let few = 10;
    let tries: usize = args.get(4).map_or(0, |x| x.parse().unwrap());
    let score = |w: &[f64], from: u64| -> f64 {
        let items: Vec<(usize, u64)> = (0..built.len())
            .flat_map(|s| (0..few).map(move |i| (s, from + i)))
            .collect();
        let e = Player::Capped(Eval::new(w));
        let b = Player::Capped(Eval::default());
        let d = par_map(&items, |&(s, i)| {
            play(fixed[s], &e, &Cache::default(), s as u64, i).score
                - play(fixed[s], &b, &Cache::default(), s as u64, i).score
        });
        mean_se(&d).0
    };
    let clock = Instant::now();
    let mut tried: Vec<(f64, Vec<f64>)> = (0..tries)
        .map(|_| {
            let size = 10f64.powf(rng.random_range(-2.5..0.0));
            let mut w: Vec<f64> = (0..8).map(|_| size * rng.random_range(-1.0..1.0)).collect();
            w[2] = rng.random_range(-3.0..2.0);
            w[3] = 0.0;
            (score(&w, 1 << 20), w)
        })
        .collect();
    tried.sort_by(|a, b| b.0.total_cmp(&a.0));
    if tries > 0 {
        println!(
            "\nrandom weights − B, {} tried, {:.0}s: {}",
            tried.len(),
            clock.elapsed().as_secs_f64(),
            quantiles(tried.iter().map(|t| t.0).collect())
        );
        for (s, w) in tried.iter().take(5) {
            println!(
                "  {s:+.6} picked, {:+.6} on new luck; {}",
                score(w, 1 << 30),
                w.iter()
                    .map(|x| format!("{x:+.3}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
        }
    }

    // what fixing the juice costs: today's re-planner, which solves it again at every state
    if let Some(k) = args.get(3) {
        let clock = Instant::now();
        let mut d = vec![];
        for (i, (w, f)) in built
            .iter()
            .enumerate()
            .filter(|(i, _)| all[0].1[*i] > 1e-3)
            .take(k.parse().unwrap())
        {
            let goals = (0..f.size()).map(|b| f.levels(b)).collect();
            let replan = Replan::new(goals, vec![5, 4, 0, 1, 2, 3]);
            let s = hf_combat_power::sampled(w, &replan, &w.start(), 200, 1);
            let (m, se) = mean_se(&s.replaced(w.g, true));
            println!(
                "{} re-solved juice − A: {:+.4} ± {se:.4}",
                scenarios[i].name,
                m - base[i] - all[0].1[i]
            );
            d.push(m - base[i] - all[0].1[i]);
        }
        let (m, se) = mean_se(&d);
        println!(
            "mean {m:+.4} ± {se:.4}, {:.0}s",
            clock.elapsed().as_secs_f64()
        );
    }
}
