//! The CP model against real changes (research/combat power/cp_model/check.py): one %CP a line for each case, as the
//! crate's honing model, ark grid or skill gems have it.
//! args: cases JSON
use hf_combat_power::astrogems::{Gem, cores, grid_log, pct_per_log};
use hf_combat_power::cp::{CpModel, PIECES};
use hf_combat_power::floor::{SkillGem, skill_gems};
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
    /// the gem, its new level, and the base attack % of everything but gems
    gem: Option<(Vec<SkillGem>, usize, usize, f64)>,
}

fn pct(c: &Case) -> f64 {
    let mut out = c.levels.map_or(0.0, |l| c.model.pct(&l));
    if let Some((piece, stat, hp)) = c.advanced {
        out += c.model.advanced(piece, stat, hp);
    }
    if let Some(g) = &c.grid {
        let [before, after] = [0, 1].map(|i| cores(g[i].0, &c.model));
        out += pct_per_log(&before) * (grid_log(&after, &g[1].1) - grid_log(&before, &g[0].1));
    }
    if let Some((gems, i, to, attack)) = &c.gem {
        let mut price = [[None; 11]; 2];
        price[gems[*i].damage as usize][*to] = Some(1.0);
        let share = c.model.support.as_ref().map(|s| s.share);
        let offers = skill_gems(gems, &price, *attack, share);
        let name = format!("{}: buy {to}", gems[*i].level);
        out += offers.iter().find(|o| o.step == name).unwrap().pct;
    }
    out
}

fn main() {
    let file = std::env::args().nth(1).unwrap();
    let cases: Vec<Case> = serde_json::from_reader(std::fs::File::open(file).unwrap()).unwrap();
    let out: Vec<f64> = cases.par_iter().map(pct).collect();
    println!("{}", serde_json::to_string(&out).unwrap());
}
