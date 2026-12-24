//! The slower checks of polishing: a simulation written apart from the solver (draws from tables.json, scores
//! whole CP), the special lines being worthless, and a look at the steps and purchases of one character.
use hf_cp::character::Character;
use hf_cp::polishing::{Kind, Line, Opened, Pool, State, lines_part, solve, steps, stone_kind};
use hf_cp::purchases::{frontier, options};
use hf_cp::system::{Market, Rest};
use hf_cp::tables::Role;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde_json::Value;
use std::time::Instant;

const DATA: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../research/combat-power-gate/data"
);

fn draw(tables: &Value, line: &Opened, rng: &mut StdRng) -> Line {
    let places = match line.place {
        3 | 5 => "lines_3_5",
        _ => "lines_1_2_4",
    };
    let table = &tables["polishing"][places];
    let weapon = tables["polishing"]["weapon_types"].as_array().unwrap();
    let side = match weapon.iter().any(|s| s.as_str() == Some(&line.slot)) {
        true => "weapon_types",
        false => "other",
    };
    let mut x = rng.random::<f64>() * 100.0;
    let mut name = "";
    for (kind, chance) in table["chance_pct"].as_object().unwrap() {
        name = kind;
        x -= chance.as_f64().unwrap();
        if x < 0.0 {
            break;
        }
    }
    let flash = line.line.flash || rng.random::<f64>() < 0.05;
    let kind = match name {
        "weapon_power_pct" => Kind::WeaponPct,
        "flat_attack" => Kind::FlatAttack,
        "main_stat" => Kind::MainStat,
        "special" => Kind::Special,
        _ => Kind::Nothing,
    };
    let value = if kind == Kind::Nothing {
        0.0
    } else {
        let v = &table[side][name];
        let [low, high, best] = [0, 1, 2].map(|i| v[i].as_f64().unwrap());
        if flash {
            best
        } else {
            let exact = low + rng.random_range(0..6) as f64 * (high - low) / 5.0;
            let unit = if kind == Kind::WeaponPct { 100.0 } else { 1.0 };
            (exact * unit + 1e-6).floor() / unit
        }
    };
    Line { kind, value, flash }
}

/// mean and standard error of the gold gained
fn simulate(tables: &Value, state: &State, g: f64, runs: usize) -> (f64, f64) {
    let kind = stone_kind(&state.lines[0].slot);
    let pool = Pool::new(state, kind, g, true);
    let all: Vec<f64> = (0..runs)
        .into_par_iter()
        .map(|run| {
            let mut rng = StdRng::seed_from_u64(1_000_000 + run as u64);
            let mut now = state.clone();
            let mut left = state.stones[kind];
            let mut paid = 0.0;
            while let Some(i) = pool.next(&now.lines, kind, left) {
                now.lines[i].line = draw(tables, &now.lines[i], &mut rng);
                paid += pool.gold;
                left -= 1;
            }
            100.0 * g * (now.ln_cp() - state.ln_cp()) - paid
        })
        .collect();
    let n = runs as f64;
    let mean = all.iter().sum::<f64>() / n;
    let var = all.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
    (mean, (var / n).sqrt())
}

/// a character of the file and the lines its page shows
fn characters() -> Vec<(Character, Vec<Opened>)> {
    let json = std::fs::read_to_string(format!("{DATA}/characters.json")).unwrap();
    let all: Vec<Value> = serde_json::from_str(&json).unwrap();
    (all.iter())
        .filter_map(|v| {
            let c = Character::read(&format!("[{v}]")).pop()?;
            let mut lines = vec![];
            for (slot, shown) in v["polish"].as_object().unwrap() {
                for (i, l) in shown.as_array().unwrap().iter().enumerate() {
                    let (name, value) = (l[0].as_str().unwrap(), l[1].as_f64().unwrap());
                    lines.push(Opened::shown(c.role(), slot, i + 1, name, value));
                }
            }
            Some((c, lines))
        })
        .collect()
}

fn against_simulation(tables: &Value, all: &[(Character, Vec<Opened>)]) {
    println!("policy value against a simulation apart (gold; G in gold per 1% CP)");
    for role in [Role::Dps, Role::Support] {
        let (c, _) = all.iter().find(|(c, _)| c.role() == role).unwrap();
        let special = |slot: &str| match (role, slot) {
            (Role::Dps, "weapon" | "helmet") => "extreme",
            (Role::Dps, _) => "mastery",
            (Role::Support, "weapon" | "helmet") => "blessing",
            (Role::Support, _) => "stigma",
        };
        // a weapon-type kind and another, one line and many
        for slots in [["weapon", "vambrace"], ["helmet", "chest"]] {
            for many in [false, true] {
                let mut lines = vec![];
                for slot in slots {
                    // the low values of the piece
                    let by = if slot == "weapon" || slot == "vambrace" {
                        3.0
                    } else {
                        1.0
                    };
                    lines.push(Opened::shown(role, slot, 1, "flat_attack", 200.0 * by));
                    if !many {
                        break;
                    }
                    lines.push(Opened::shown(role, slot, 2, "mana", 3.0));
                    lines.push(Opened::shown(role, slot, 3, special(slot), 5.0 * by));
                    lines.push(Opened::shown(role, slot, 4, "main_stat", 1300.0 * by));
                    lines.push(Opened::shown(role, slot, 5, "hp", 300.0));
                }
                let kind = stone_kind(slots[0]);
                for n in [1, 5, 20, 60] {
                    let mut stones = [0; 4];
                    stones[kind] = n;
                    let total = c.total() + lines_part(&lines);
                    let state = State::new(total, c.orb(), lines.clone(), stones);
                    let g = 1e6;
                    let value = solve(&state, &Rest::Price(g), 40_000).value;
                    let (mean, se) = simulate(tables, &state, g, 40_000);
                    let pool = Pool::new(&state, kind, g, true);
                    let bound = pool.bound(&state.lines, kind, n);
                    println!(
                        "  {role:?} {} {} lines {n:>2} stones: solver {value:>8.0}, simulation \
                         {mean:>8.0} +- {se:>5.0} ({:+.1} se), bound {bound:>8.0}",
                        slots[0],
                        lines.len(),
                        if se > 0.0 { (mean - value) / se } else { 0.0 }
                    );
                }
            }
        }
    }
}

fn special_worthless(all: &[(Character, Vec<Opened>)]) {
    let ancient = |c: &Character| c.slots.values().filter(|s| s.0 >= 1800).count();
    let mut chosen: Vec<_> = (all.iter())
        .filter(|(c, l)| c.esther == 0 && !l.is_empty())
        .collect();
    chosen.sort_by_key(|(c, _)| std::cmp::Reverse(ancient(c)));
    chosen.truncate(20);
    let special = chosen.iter().flat_map(|c| &c.1);
    let special = special.filter(|l| l.line.kind == Kind::Special).count();
    let lines: usize = chosen.iter().map(|c| c.1.len()).sum();
    println!(
        "special lines worth nothing: {} characters, {} of them support, {lines} open lines, {special} special now",
        chosen.len(),
        chosen
            .iter()
            .filter(|c| c.0.role() == Role::Support)
            .count()
    );
    // what the choosing takes them to be worth, and what they are
    let cases = [(true, false), (false, true)];
    for ((believed, real), g) in cases
        .into_iter()
        .flat_map(|c| [3e5, 1e6, 3e6].map(|g| (c, g)))
    {
        for n in [10, 30, 100] {
            // (choices, changed, value, lost, se^2 of lost)
            let cases: Vec<[f64; 5]> = chosen
                .par_iter()
                .flat_map(|(c, lines)| {
                    let state = State::new(c.total(), c.orb(), lines.clone(), [n; 4]);
                    (0..4usize)
                        .into_par_iter()
                        .filter(|kind| lines.iter().any(|l| stone_kind(&l.slot) == *kind))
                        .map(|kind| {
                            let truth = Pool::new(&state, kind, g, real);
                            let belief = Pool::new(&state, kind, g, believed);
                            let pick = |p: &Pool| {
                                p.next(&state.lines, kind, n).map(|i| {
                                    let l = &state.lines[i];
                                    (matches!(l.place, 3 | 5), l.line)
                                })
                            };
                            let right = truth.play(&truth, &state.lines, kind, n, 2000, 7);
                            let wrong = belief.play(&truth, &state.lines, kind, n, 2000, 7);
                            let changed = pick(&truth) != pick(&belief);
                            [
                                1.0,
                                changed as u8 as f64,
                                right.0,
                                right.0 - wrong.0,
                                right.1 * right.1 + wrong.1 * wrong.1,
                            ]
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
            let sum: [f64; 5] = std::array::from_fn(|i| cases.iter().map(|c| c[i]).sum());
            println!(
                "  chosen as {believed}, worth {real}; G {g:>7}, {n:>3} stones: first choice changes in {}/{} (character, stone kind); value \
                 {:.0} a case, lost {:.0} +- at most {:.0} ({:.2}%)",
                sum[1],
                sum[0],
                sum[2] / sum[0],
                sum[3] / sum[0],
                sum[4].sqrt() / sum[0],
                100.0 * sum[3] / sum[2]
            );
        }
    }
}

fn one_character(all: &[(Character, Vec<Opened>)]) {
    let (c, _) = (all.iter())
        .find(|(c, _)| c.role() == Role::Dps && c.slots["helmet"].0 == 1800)
        .unwrap_or(&all[0]);
    println!("steps with owned copies, one character (first open step of each piece):");
    let mut seen = vec![];
    for s in steps(c) {
        if seen.contains(&s.slot) {
            continue;
        }
        seen.push(s.slot);
        println!(
            "  {:<9} {} -> +{}: {:>5} gold, {:.4}% CP sure, {:.4}% from the new line",
            s.slot,
            c.slots[s.slot].0,
            s.place,
            s.gold,
            100.0 * s.gain,
            100.0 * s.line_gain
        );
    }
    let market = Market::korea();
    let mut empty = c.clone();
    empty.damage_gems = vec![];
    empty.cooldown_gems = vec![];
    for (name, c) in [("as worn", c), ("no gems", &empty)] {
        let t = Instant::now();
        let front = frontier(c, &market);
        let last = front.last().unwrap();
        println!(
            "purchases {name}: {} single options, frontier {} sets up to {:.0} gold for {:.2}% CP, {:?}",
            options(c, &market).len(),
            front.len(),
            last.gold,
            100.0 * last.gain.exp_m1(),
            t.elapsed()
        );
    }
}

fn main() {
    let tables = std::fs::read_to_string(format!("{DATA}/tables.json")).unwrap();
    let tables: Value = serde_json::from_str(&tables).unwrap();
    let all = characters();
    let t = Instant::now();
    against_simulation(&tables, &all);
    println!("{:?}", t.elapsed());
    special_worthless(&all);
    println!("{:?}", t.elapsed());
    one_character(&all);
}
