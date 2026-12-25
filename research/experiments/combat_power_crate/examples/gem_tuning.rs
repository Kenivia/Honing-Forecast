//! Gem cutting rules on real DPS grids (research/experiments/combat power/README.md, gem_tuning/).
//! args: scenarios (gem_tuning/results/tune.json), output (.jsonl, appended: work already in it is
//! skipped), job, minutes (nothing new starts after), threads, plays (optional, for a quick test).
//! One thread a scenario, so memory stays at a few solved cuts a thread.
//! The job `floor` plays at multiples of each account's own default G (examples/floor.rs's output, beside
//! the scenarios as <set>_floor.json).
use hf_combat_power::astrogems::cut::Cutter;
use hf_combat_power::astrogems::{Core, Gem, core};
use hf_combat_power::cp::CpModel;
use hf_combat_power::fixed::{Fixed, Player};
use hf_combat_power::lookahead::{Kind, NextGem, SAMPLES, fixed_ways, fresh_ways, joint, ways};
use hf_combat_power::policy::{Ahead, Ordered};
use hf_combat_power::{Action, CutRule, Grid, Policy, Uncut, World, sampled};
use hf_core::payload::Payload;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    payload: Payload,
    model: CpModel,
    scenarios: Vec<Scenario>,
}

#[derive(Deserialize)]
struct Scenario {
    id: usize,
    band: usize,
    /// (grade, kind), order then chaos
    cores: [(u32, usize); 6],
    grid: [Vec<Gem>; 2],
    uncut: Vec<Raw>,
}

#[derive(Deserialize)]
struct Raw {
    base: usize,
    side: usize,
    sl: [usize; 2],
    r: f64,
}

/// chances of (epic, rare) among uncut gems
const MIXES: [(&str, [f64; 2]); 2] = [("rich", [0.5, 0.35]), ("poor", [0.1, 0.35])];

struct Case {
    n: usize,
    /// gold per 1% CP, or a multiple of the account's own
    g: f64,
    own: bool,
    mix: usize,
    free: bool,
    plays: usize,
    rules: &'static [&'static str],
}

fn case(n: usize, g: f64, plays: usize, rules: &'static [&'static str]) -> Case {
    Case {
        n,
        g,
        own: false,
        mix: 0,
        free: false,
        plays,
        rules,
    }
}

fn cases(job: &str) -> Vec<Case> {
    const MAIN: &[&str] = &["myopic", "one", "library"];
    const SHORT: &[&str] = &["myopic", "one"];
    let poor = |c: Case| Case { mix: 1, ..c };
    let free = |c: Case| Case { free: true, ..c };
    let own = |c: Case| Case { own: true, ..c };
    match job {
        // what lookahead gains, by grid, number of gems and G
        "gain" => vec![
            case(5, 2e5, 6, MAIN),
            case(5, 5e4, 6, MAIN),
            case(10, 2e5, 4, MAIN),
            case(10, 5e4, 4, MAIN),
            case(10, 1e6, 4, MAIN),
            poor(case(10, 2e5, 4, MAIN)),
            free(case(10, 2e5, 4, MAIN)),
        ],
        "many" => vec![
            case(20, 2e5, 2, SHORT),
            case(20, 5e4, 2, SHORT),
            case(30, 2e5, 2, SHORT),
        ],
        "floor" => vec![
            own(case(10, 1.0, 4, SHORT)),
            own(case(10, 2.0, 4, SHORT)),
            own(case(10, 1.5, 4, SHORT)),
            own(case(30, 1.0, 2, SHORT)),
            own(case(30, 2.0, 2, SHORT)),
            own(case(30, 1.5, 2, SHORT)),
        ],
        // the last check, on the held-out half: the framework's default against myopic
        "final" => vec![own(case(10, 1.0, 4, SHORT)), own(case(30, 1.0, 2, SHORT))],
        // the rule inside the whole policy, which should play as `one` does
        "ahead" => vec![own(case(10, 1.0, 4, &["one", "ahead"]))],
        // which gem first
        "order" => vec![
            case(5, 2e5, 6, &["one", "epic first", "epic last", "next"]),
            case(5, 5e4, 6, &["one", "epic first", "epic last", "next"]),
            case(10, 2e5, 4, &["one", "epic first", "epic last"]),
        ],
        // how cheap the table can be, and whether working the ways out again pays
        "cheap" => vec![
            case(10, 2e5, 4, &["one", "one 4", "one 40", "fresh"]),
            case(
                10,
                5e4,
                4,
                &["one", "one 4", "one 40", "fresh", "fresh library"],
            ),
        ],
        _ => panic!("no job {job}"),
    }
}

fn cores(s: &Scenario) -> [Core; 6] {
    s.cores.map(|(grade, kind)| core(grade, kind))
}

fn world(input: &Input, s: &Scenario, c: &Case) -> World {
    let p = MIXES[c.mix].1;
    let uncut = (s.uncut[..c.n].iter().enumerate())
        .map(|(i, u)| Uncut {
            name: i.to_string(),
            base: u.base,
            side: u.side,
            rarity: (u.r >= p[0]) as usize + (u.r >= p[0] + p[1]) as usize,
            sl: u.sl,
            free: c.free,
        })
        .collect();
    let mut w = World::new(
        input.payload.clone(),
        input.model.clone(),
        vec![],
        Some(Grid::new(cores(s), s.grid.clone(), uncut)),
        c.g,
    );
    w.max_cutters = 4;
    w
}

/// every rule on the same luck, valued by the same table
fn run(input: &Input, s: &Scenario, c: &Case) -> Value {
    let mut w = world(input, s, c);
    let start = w.start();
    let clock = Instant::now();
    w.ways();
    let setup = clock.elapsed().as_secs_f64();
    w.gem_control = Some(CutRule::One);
    let rarity: Vec<usize> = (w.grid.as_ref().unwrap().uncut.iter())
        .map(|u| u.rarity)
        .collect();
    let mut rows = vec![];
    for &rule in c.rules {
        let clock = Instant::now();
        let mut order: Vec<usize> = (0..c.n).collect();
        let mut cut = CutRule::Table(w.tables.len());
        match rule {
            "myopic" => cut = CutRule::Myopic,
            "library" => {
                let l = ways(&w, &start, Kind::Library, SAMPLES);
                w.tables.push(fixed_ways(l));
            }
            "fresh" => w.tables.push(fresh_ways(Kind::One, SAMPLES)),
            "fresh library" => w.tables.push(fresh_ways(Kind::Library, SAMPLES)),
            _ if rule.starts_with("one ") => {
                let k = rule[4..].parse().unwrap();
                w.tables.push(fixed_ways(ways(&w, &start, Kind::One, k)));
            }
            _ => cut = CutRule::One,
        }
        match rule {
            "epic first" => order.sort_by_key(|&g| rarity[g]),
            "epic last" => order.sort_by_key(|&g| 2 - rarity[g]),
            _ => {}
        }
        let policy: Box<dyn Policy> = match rule {
            "next" => Box::new(NextGem {
                rule: cut,
                ways: w.ways().to_vec(),
            }),
            "ahead" => {
                let fixed = Fixed::new(&w, w.model.start, false, &[]);
                Box::new(Ahead::new(Arc::new(fixed), Player::Juiced(true)))
            }
            _ => Box::new(Ordered {
                steps: order.iter().map(|&g| Action::Cut(g, cut)).collect(),
            }),
        };
        let out = sampled(&w, &*policy, &start, c.plays, s.id as u64);
        rows.push(json!({
            "rule": rule,
            "pct": out.plays.iter().map(|p| p.0).collect::<Vec<_>>(),
            "gold": out.plays.iter().map(|p| p.1).collect::<Vec<_>>(),
            "swap": out.swaps,
            "s": clock.elapsed().as_secs_f64(),
        }));
    }
    json!({"setup": setup, "rules": rows})
}

/// two gems of the same type, exactly: the best possible, then each rule's value
fn pairs(input: &Input, s: &Scenario, rarity: [f64; 2]) -> Value {
    const GS: [f64; 3] = [1e6, 2e5, 5e4];
    let u = &s.uncut[0];
    let raw = |r: f64, sl| Raw {
        base: u.base,
        side: u.side,
        sl,
        r,
    };
    let two = Scenario {
        id: s.id,
        band: s.band,
        cores: s.cores,
        grid: s.grid.clone(),
        uncut: vec![raw(rarity[0], u.sl), raw(rarity[1], s.uncut[1].sl)],
    };
    let mut rows = vec![];
    let w = world(input, &two, &case(2, GS[0], 0, &[]));
    let g = w.grid.as_ref().unwrap();
    let best = joint(
        &w,
        &w.start(),
        &g.uncut[0],
        &g.uncut[1],
        &GS.map(|g| 1.0 / g),
    );
    for (g, (table, after)) in GS.into_iter().zip(best) {
        let w = world(input, &two, &case(2, g, 0, &[]));
        let start = w.start();
        let a = &w.grid.as_ref().unwrap().uncut[0];
        let cut = |t: Vec<f64>, worth| {
            Cutter::new(t, worth, a.base, a.rarity, a.sl, 1.0 / g, w.reroll).value
        };
        let mut v = vec![cut(table.clone(), None) + after];
        let own = hf_combat_power::astrogems::cut::myopic_table(
            &w.grid.as_ref().unwrap().cores,
            &start.grid,
            a.base,
            a.side,
        );
        v.push(cut(own, Some(table.clone())) + after);
        for kind in [Kind::One, Kind::Library] {
            let t = fixed_ways(ways(&w, &start, kind, 100))(&w, &start, 0);
            v.push(cut(t, Some(table.clone())) + after);
        }
        rows.push(json!({"g": g, "joint": v[0], "myopic": v[1], "one": v[2], "library": v[3]}));
    }
    json!({ "rows": rows })
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let input: Input = serde_json::from_reader(std::fs::File::open(&a[1]).unwrap()).unwrap();
    let (job, minutes, threads) = (&a[3], a[4].parse::<f64>().unwrap(), a[5].parse().unwrap());
    let done: HashSet<String> = std::fs::File::open(&a[2])
        .map(|f| {
            std::io::BufReader::new(f)
                .lines()
                .filter_map(|l| serde_json::from_str::<Value>(&l.unwrap()).ok())
                .map(|v| v["key"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default();
    let floor: HashMap<usize, f64> = std::fs::File::open(a[1].replace(".json", "_floor.json"))
        .map(|f| {
            let all: HashMap<usize, Value> = serde_json::from_reader(f).unwrap();
            (all.iter())
                .filter_map(|(&id, v)| Some((id, v["stock"][0]["g"].as_f64()?)))
                .collect()
        })
        .unwrap_or_default();
    let out = (std::fs::OpenOptions::new().create(true).append(true))
        .open(&a[2])
        .unwrap();
    let out = Mutex::new(out);
    let exact = [("epic + epic", [0.0, 0.0]), ("rare + rare", [0.6, 0.6])];
    let mut list = if job == "pairs" { vec![] } else { cases(job) };
    if let Some(p) = a.get(6) {
        list.iter_mut().for_each(|c| c.plays = p.parse().unwrap());
    }
    let each = if job == "pairs" {
        exact.len()
    } else {
        list.len()
    };
    let (next, clock) = (AtomicUsize::new(0), Instant::now());
    let count = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let pool = rayon::ThreadPoolBuilder::new().num_threads(1).build();
                let pool = pool.unwrap();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let late = clock.elapsed().as_secs_f64() > minutes * 60.0;
                    if late || i >= each * input.scenarios.len() {
                        return;
                    }
                    let (s, k) = (&input.scenarios[i / each], i % each);
                    let key = format!("{job} {} {k}", s.id);
                    if done.contains(&key) {
                        continue;
                    }
                    let case = match list.get(k) {
                        Some(c) if c.own => match floor.get(&s.id) {
                            Some(g) => Some(Case { g: c.g * g, ..*c }),
                            None => continue,
                        },
                        Some(c) => Some(Case { ..*c }),
                        None => None,
                    };
                    let t = Instant::now();
                    let mut v = pool.install(|| match &case {
                        Some(c) => run(&input, s, c),
                        None => pairs(&input, s, exact[k].1),
                    });
                    v["key"] = key.into();
                    v["job"] = job.as_str().into();
                    v["id"] = s.id.into();
                    v["band"] = s.band.into();
                    v["took"] = t.elapsed().as_secs_f64().into();
                    match &case {
                        Some(c) => {
                            if c.own {
                                v["times"] = list[k].g.into();
                            }
                            v["n"] = c.n.into();
                            v["g"] = c.g.into();
                            v["mix"] = MIXES[c.mix].0.into();
                            v["free"] = c.free.into();
                        }
                        None => v["pair"] = exact[k].0.into(),
                    }
                    let mut f = out.lock().unwrap();
                    writeln!(f, "{v}").unwrap();
                    count.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    println!(
        "{job}: {} done in {:.0} min",
        count.load(Ordering::Relaxed),
        clock.elapsed().as_secs_f64() / 60.0
    );
}
