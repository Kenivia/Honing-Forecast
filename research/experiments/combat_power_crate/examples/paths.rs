//! What the policy does on a few whole characters, by G and by the least profit worth cutting a gem for
//! (research/experiments/combat power/README.md, "Paths of a 1770 character").
//! args: input (paths/gen.py), what ("honing" or "gems"), output (honing: .json; gems: .jsonl, appended, cases
//! already in it are skipped), plays, threads
//! Gold is linear, so honing, skill gems and astrogems are played apart.
use hf_combat_power::astrogems::{Gem, cores, grid_log, pct_per_log};
use hf_combat_power::cp::{CpModel, PIECES, VAMBRACE};
use hf_combat_power::fixed::{Fixed, Player};
use hf_combat_power::floor::{SkillGem, skill_gems};
use hf_combat_power::policy::{Ahead, payload_at, solved};
use hf_combat_power::{Action, CutRule, Grid, Outcome, Policy, State, Uncut, World, par_map};
use hf_core::eval::common::mix_hash;
use hf_core::payload::Payload;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    characters: Vec<Character>,
    gs: Vec<f64>,
    mins: Vec<f64>,
    gem_price: [[Option<f64>; 11]; 2],
}

#[derive(Deserialize)]
struct Character {
    name: String,
    cp: f64,
    payload: Payload,
    model: CpModel,
    cores: [(u32, usize); 6],
    grid: [Vec<Gem>; 2],
    uncut: Vec<Uncut>,
    gems: Vec<SkillGem>,
}

const TOP: usize = 25;
/// more goals than this are planned in two stages: vambrace and weapon, then the rest
const GOALS: usize = 200;
/// an upgrade not worth it alone at this many times G is never planned
const MARGIN: f64 = 1.15;
/// runs kept, by how well they went
const SHOWN: [f64; 5] = [0.1, 0.3, 0.5, 0.7, 0.9];

fn honing_world(c: &Character, g: f64) -> World {
    World::new(c.payload.clone(), c.model.clone(), vec![], None, g)
}

/// (gold, %CP) of every piece honed alone to each level, from the whole stock
fn alone(c: &Character) -> Vec<Vec<(f64, f64)>> {
    let w = honing_world(c, 1e6);
    let s = w.start();
    let base = solved(payload_at(&w, &s, &s.levels, 0.0)).metric;
    let all: Vec<(usize, usize)> = (0..PIECES)
        .flat_map(|p| (s.levels[p] + 1..=TOP).map(move |l| (p, l)))
        .collect();
    let out = par_map(&all, |&(p, l)| {
        let mut goal = s.levels;
        goal[p] = l;
        let gold = base - solved(payload_at(&w, &s, &goal, 0.0)).metric;
        (p, gold, c.model.pct(&goal))
    });
    (0..PIECES)
        .map(|p| {
            out.iter()
                .filter(|x| x.0 == p)
                .map(|x| (x.1, x.2))
                .collect()
        })
        .collect()
}

/// the level each piece could be taken to
fn tops(c: &Character, alone: &[Vec<(f64, f64)>], g: f64) -> [usize; PIECES] {
    std::array::from_fn(|p| {
        let best = (alone[p].iter().enumerate())
            .map(|(i, (gold, pct))| (pct - gold / (MARGIN * g), i + 1))
            .fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
        c.model.start[p] + best.1
    })
}

struct Step {
    piece: usize,
    level: usize,
    taps: usize,
    done: bool,
    juiced: usize,
    gold: f64,
}

/// (steps, end levels, gold, %CP) of every play
fn hone(
    c: &Character,
    g: f64,
    top: [usize; PIECES],
    plays: usize,
) -> Vec<(Vec<Step>, [usize; PIECES], f64, f64)> {
    let start = c.model.start;
    let goals: usize = (0..PIECES).map(|p| top[p] - start[p] + 1).product();
    let first = |p: usize| p == VAMBRACE || p == 5;
    let stages: Vec<[usize; PIECES]> = if goals <= GOALS {
        vec![top]
    } else {
        vec![
            std::array::from_fn(|p| if first(p) { top[p] } else { start[p] }),
            std::array::from_fn(|p| if first(p) { start[p] } else { top[p] }),
        ]
    };
    let real = honing_world(c, g);
    let mut runs: Vec<(Vec<Step>, State)> = (0..plays).map(|_| (vec![], real.start())).collect();
    for top in stages.into_iter().filter(|t| *t != start) {
        let w = honing_world(c, g);
        let policy = Ahead::new(
            Arc::new(Fixed::new(&w, top, false, &[])),
            Player::Juiced(true),
        );
        let ids: Vec<usize> = (0..plays).collect();
        let next = par_map(&ids, |&i| {
            let mut s = runs[i].1.clone();
            // this stage's pieces are still at their start levels
            let before = s.levels;
            (s.levels, s.dropped) = (start, 0);
            let mut steps = vec![];
            loop {
                let a = policy.next(&w, &s);
                let Action::Hone(u, cap) = &a else { break };
                let id = (u.piece_index * 64 + u.upgrade_index) as u64;
                let o = w.sample(&s, &a, mix_hash(mix_hash(7, i as u64), id));
                let n = w.apply(&s, &a, &o);
                let (taps, done) = match o {
                    Outcome::Taps(t) => (t, true),
                    _ => (*cap, false),
                };
                steps.push(Step {
                    piece: u.piece_index,
                    level: u.upgrade_index + 1,
                    taps,
                    done,
                    juiced: (0..taps)
                        .filter(|&t| u.state.get(t).is_some_and(|x| !x.is_empty()))
                        .count(),
                    gold: w.gold(&n) - w.gold(&s),
                });
                s = n;
            }
            for p in 0..PIECES {
                if s.levels[p] == start[p] {
                    s.levels[p] = before[p];
                }
            }
            (steps, s)
        });
        for (r, (steps, s)) in runs.iter_mut().zip(next) {
            r.0.extend(steps);
            r.1 = s;
        }
    }
    runs.into_iter()
        .map(|(steps, s)| (steps, s.levels, real.gold(&s), c.model.pct(&s.levels)))
        .collect()
}

/// indices of the runs at `SHOWN`, by how well they went
fn shown(net: &[f64]) -> Vec<usize> {
    let mut by: Vec<usize> = (0..net.len()).collect();
    by.sort_by(|&a, &b| net[a].total_cmp(&net[b]));
    (SHOWN.iter())
        .map(|q| by[((by.len() - 1) as f64 * q).round() as usize])
        .collect()
}

fn mean(x: impl Iterator<Item = f64> + Clone) -> f64 {
    x.clone().sum::<f64>() / x.count() as f64
}

fn honing(c: &Character, alone: &[Vec<(f64, f64)>], g: f64, plays: usize) -> Value {
    let top = tops(c, alone, g);
    let clock = Instant::now();
    let runs = hone(c, g, top, plays);
    let net: Vec<f64> = runs.iter().map(|r| r.3 - r.2 / g).collect();
    eprintln!(
        "{} G {:.0}k: tops {top:?}, {:.0} s",
        c.name,
        g / 1e3,
        clock.elapsed().as_secs_f64()
    );
    json!({
        "character": c.name, "g": g,
        "pct": mean(runs.iter().map(|r| r.3)), "gold": mean(runs.iter().map(|r| r.2)),
        // chance of every piece to end at each level from its start
        "levels": (0..PIECES).map(|p| (c.model.start[p]..=top[p])
            .map(|l| mean(runs.iter().map(|r| (r.1[p] == l) as u32 as f64))).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "runs": shown(&net).into_iter().map(|i| json!({
            "gold": runs[i].2, "pct": runs[i].3,
            "steps": runs[i].0.iter().map(|s| json!({"piece": s.piece, "level": s.level, "taps": s.taps, "done": s.done, "juiced": s.juiced, "gold": s.gold})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

#[derive(Clone, Default)]
struct Cutting {
    /// expected to earn, gold, when its turn comes
    profit: f64,
    skipped: bool,
    taps: usize,
    rerolls: usize,
    bought: bool,
    gold: f64,
    gem: Option<Gem>,
    /// %CP of the grid with it over without
    gain: f64,
}

/// every play's gems in order, the plays in step so the same grid is solved once
fn cuts(c: &Character, g: f64, min: f64, plays: usize) -> Value {
    let clock = Instant::now();
    let cores = cores(c.cores, &c.model);
    let grid = Grid::new(cores, c.grid.clone(), c.uncut.clone());
    let mut w = World::new(c.payload.clone(), c.model.clone(), vec![], Some(grid), g);
    w.max_cutters = 2;
    w.min_profit = min;
    let n = c.uncut.len();
    let mut states = vec![w.start(); plays];
    let mut swap = vec![0.0; plays];
    let mut out = vec![vec![Cutting::default(); n]; plays];
    for k in 0..n {
        // plays at the same grid one after the other
        let mut order: Vec<usize> = (0..plays).collect();
        order.sort_by_key(|&i| states[i].key());
        for i in order {
            let a = Action::Cut(k, CutRule::One);
            let s = &states[i];
            let slot = w.cutter(s, k, CutRule::One);
            let solved = slot.get().unwrap();
            let Outcome::Cut(cut, more) =
                w.sample(s, &a, mix_hash(mix_hash(7, i as u64), k as u64))
            else {
                unreachable!()
            };
            swap[i] += more;
            let next = w.apply(s, &a, &Outcome::Cut(cut, more));
            out[i][k] = Cutting {
                profit: solved.value * g,
                skipped: solved.skip,
                taps: cut.taps,
                rerolls: cut.rerolls,
                bought: cut.bought,
                gold: cut.gold,
                gem: cut.gem,
                gain: match cut.gem {
                    Some(_) => {
                        pct_per_log(&cores)
                            * (grid_log(&cores, &next.grid) - grid_log(&cores, &s.grid))
                    }
                    None => 0.0,
                },
            };
            states[i] = next;
        }
    }
    let ends: Vec<(f64, f64)> = states.iter().map(|s| (w.pct(s), w.gold(s))).collect();
    let net: Vec<f64> = ends.iter().map(|e| e.0 - e.1 / g).collect();
    let at = |k: usize, f: &dyn Fn(&Cutting) -> f64| mean(out.iter().map(|p| f(&p[k])));
    eprintln!(
        "{} G {:.0}k min {min}: {:.0} s",
        c.name,
        g / 1e3,
        clock.elapsed().as_secs_f64()
    );
    json!({
        "character": c.name, "g": g, "min": min,
        "pct": mean(ends.iter().map(|e| e.0)), "gold": mean(ends.iter().map(|e| e.1)),
        "net": mean(net.iter().zip(&swap).map(|(a, b)| a + b)),
        "gems": (0..n).map(|k| json!({
            "skipped": at(k, &|x| x.skipped as u32 as f64),
            "tapped": at(k, &|x| (x.taps > 0) as u32 as f64),
            "taps": at(k, &|x| x.taps as f64),
            "bought": at(k, &|x| x.bought as u32 as f64),
            "gold": at(k, &|x| x.gold),
            "better": at(k, &|x| (x.gain > 1e-9) as u32 as f64),
            "gain": at(k, &|x| x.gain),
            "profit": at(k, &|x| x.profit),
        })).collect::<Vec<_>>(),
        "runs": shown(&net).into_iter().map(|i| json!({
            "gold": ends[i].1, "pct": ends[i].0,
            "steps": out[i].iter().map(|x| json!({
                "profit": x.profit, "skipped": x.skipped, "taps": x.taps, "rerolls": x.rerolls, "bought": x.bought, "gold": x.gold, "gain": x.gain,
                "gem": x.gem.map(|g| json!([g.req, g.pt, g.st])),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let input: Input = serde_json::from_reader(std::fs::File::open(&a[1]).unwrap()).unwrap();
    let plays: usize = a[4].parse().unwrap();
    rayon::ThreadPoolBuilder::new()
        .num_threads(a[5].parse().unwrap())
        .build_global()
        .unwrap();
    if a[2] == "honing" {
        let (mut hones, mut singles) = (vec![], vec![]);
        for c in &input.characters {
            let one = alone(c);
            for &g in &input.gs {
                hones.push(honing(c, &one, g, plays));
            }
            let attack = c.model.vambrace.as_ref().unwrap().attack_other;
            let share = c.model.support.as_ref().map(|s| s.share);
            singles.push(json!({
                "character": c.name, "cp": c.cp, "start": c.model.start, "alone": one,
                "skill": skill_gems(&c.gems, &input.gem_price, attack, share),
            }));
        }
        let out = json!({"characters": singles, "honing": hones});
        serde_json::to_writer(std::fs::File::create(&a[3]).unwrap(), &out).unwrap();
        return;
    }
    let old = std::fs::read_to_string(&a[3]).unwrap_or_default();
    let done: Vec<Value> = old
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let file = (std::fs::OpenOptions::new().create(true).append(true))
        .open(&a[3])
        .unwrap();
    let file = Mutex::new(file);
    let all: Vec<(&Character, f64, f64)> = (input.characters.iter())
        .flat_map(|c| {
            let gs = &input.gs;
            (input.mins.iter()).flat_map(move |&m| gs.iter().map(move |&g| (c, g, m)))
        })
        .filter(|(c, g, m)| {
            !(done.iter()).any(|d| d["character"] == c.name && d["g"] == *g && d["min"] == *m)
        })
        .collect();
    par_map(&all, |&(c, g, m)| {
        let v = cuts(c, g, m, plays);
        writeln!(file.lock().unwrap(), "{v}").unwrap();
    });
}
