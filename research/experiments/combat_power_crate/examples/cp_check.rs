//! The CP model against real changes (research/experiments/combat power/cp_model/check.py): for each case its %CP, exact and with
//! every system's alone added up.
//! args: cases JSON
use hf_combat_power::astrogems::{Gem, cores, grid_log, laid, pct_per_log};
use hf_combat_power::cp::{CpModel, PIECES, Side};
use hf_combat_power::floor::{GEM_ATTACK, SkillGem, skill_gems};
use rayon::prelude::*;
use serde::Deserialize;

type Cores = [(u32, usize); 6];

#[derive(Deserialize)]
struct Case {
    model: CpModel,
    levels: Option<[usize; PIECES]>,
    /// piece, and the main stat or weapon power and HP advanced honing adds to it
    advanced: Option<(usize, f64, f64)>,
    grid: Option<[(Cores, [Vec<Gem>; 2]); 2]>,
    /// the gems, their new levels, and the base attack % of everything but gems
    gem: Option<(Vec<SkillGem>, Vec<usize>, f64)>,
}

fn pct(c: &Case) -> [f64; 2] {
    let m = &c.model;
    if let Some((piece, stat, hp)) = c.advanced {
        return [m.advanced(piece, stat, hp); 2];
    }
    let levels = c.levels.unwrap_or(m.start);
    let (mut side, mut added) = (Side::default(), m.pct(&levels));
    if let Some([(a, before), (b, after)]) = &c.grid {
        let (a, b) = (cores(*a, m), cores(*b, m));
        side = laid(&b, after).since(&laid(&a, before));
        added += pct_per_log(&a) * (grid_log(&b, after) - grid_log(&a, before));
    }
    if let Some((gems, to, attack)) = &c.gem {
        let share = m.support.as_ref().map(|s| s.share);
        for (g, &to) in gems.iter().zip(to).filter(|(g, to)| g.level != **to) {
            let mut price = [[None; 11]; 2];
            price[g.damage as usize][to] = Some(1.0);
            let offers = skill_gems(gems, &price, *attack, share);
            let name = format!("{}: buy {to}", g.level);
            let pct = offers.iter().find(|o| o.step == name).unwrap().pct;
            let one = m.bought(pct, GEM_ATTACK[to] - GEM_ATTACK[g.level]);
            side.log += one.log;
            side.attack += one.attack;
            added += pct;
        }
    }
    [m.total(&levels, &side), added]
}

fn main() {
    let file = std::env::args().nth(1).unwrap();
    let cases: Vec<Case> = serde_json::from_reader(std::fs::File::open(file).unwrap()).unwrap();
    let out: Vec<[f64; 2]> = cases.par_iter().map(pct).collect();
    println!("{}", serde_json::to_string(&out).unwrap());
}
