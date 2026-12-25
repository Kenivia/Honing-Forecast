//! Astrogems on the ark grid: gems and cores, the exact incremental packer (packer.rs) and the
//! one-gem cutting DP (cut.rs). The live copy; research/experiments/combat power/gem_pack keeps the frozen experiments.
pub mod cut;
pub mod packer;

use crate::cp::{self, CpModel, WeaponCore};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// CP of each effect at 120 levels, in 1/100 %: attack, additional damage, boss damage for a DPS, the three
/// support effects for a support
const KS: [[u32; 3]; 2] = [[400, 700, 1000], [600, 1050, 1500]];

/// willpower cost, points, the three effects its wearer's CP counts (`KS`)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Gem {
    pub req: u32,
    pub pt: u32,
    pub st: [u32; 3],
}

#[derive(Clone, Copy)]
pub struct Core {
    energy: u32,
    coeff: [f64; 21],
    /// its wearer: 0 DPS, 1 support
    role: usize,
    /// %CP per 1 of ln of the grid's factor
    pct: f64,
    /// the core "Weapon": the percentages of the model's weapon power (`CpModel::worn_percent`)
    worn: Option<f64>,
}

/// A character's cores, by (grade, kind): see `core`.
pub fn cores(kinds: [(u32, usize); 6], model: &CpModel) -> [Core; 6] {
    kinds.map(|(grade, kind)| {
        let mut c = core(grade, kind);
        c.role = model.support.is_some() as usize;
        c.pct = 100.0 * model.share();
        if kind == WEAPON {
            for p in 10..=20 {
                let (flat, pct) = weapon(grade, p);
                if let Some(x) = model.weapon_core(flat, pct) {
                    c.coeff[p] = 1e4 * (x - 1.0);
                }
            }
            let options = (10..=20).map(|p| weapon(grade, p));
            c.worn = model.worn_percent(options.chain([(0.0, 0.0)]));
        }
        c
    })
}

/// kind of the Chaos Star core "Weapon"
const WEAPON: usize = 9;

/// the weapon power and percentage it adds at these points
fn weapon(grade: u32, points: usize) -> (f64, f64) {
    if points < 10 {
        return (0.0, 0.0);
    }
    let (flat, pct) = if grade == 3 {
        (5200.0, 0.03)
    } else {
        (3900.0, 0.0225)
    };
    match points {
        ..14 => (1300.0, 0.0),
        17.. if grade > 1 => (flat, pct + 0.0023 * (points - 17) as f64),
        _ => (1300.0, 0.0075),
    }
}

/// %CP per 1 of ln of these cores' factor: for a support it only moves the attack part
pub fn pct_per_log(cores: &[Core; 6]) -> f64 {
    cores[0].pct
}

fn node(role: usize, l: u32, s: usize) -> f64 {
    ((l * KS[role][s]) / 120) as f64 + 10000.0
}

// ---------- gem generation: cut every turn, no rerolls (cut_dp.py "simple" player) ----------

const STAT_CHANGES: [(i32, f64); 5] = [(1, 11.65), (2, 4.40), (3, 1.75), (4, 0.45), (-1, 3.00)];
// effect options per base cost: the wearer's three effects, 3 the other role's
const OPTS: [[usize; 4]; 3] = [[0, 1, 3, 3], [0, 2, 3, 3], [1, 2, 3, 3]];

enum It {
    Stat(usize, i32),
    Eff(usize),
    Cost(i32),
    Nothing,
}

fn cut(rng: &mut StdRng, turns: u32) -> Gem {
    let base = rng.random_range(0..3usize);
    let mut lv = [1i32; 4]; // willpower efficiency, points, effect 1, effect 2
    let mut slots = [0usize; 2]; // indices into OPTS[base]
    slots[0] = rng.random_range(0..4);
    slots[1] = loop {
        let s = rng.random_range(0..4);
        if s != slots[0] {
            break s;
        }
    };
    let mut cm = 0;
    for t in (1..=turns).rev() {
        let mut its: Vec<(f64, It)> = vec![];
        for pos in 0..4 {
            for &(ch, w) in &STAT_CHANGES {
                if (1..=5).contains(&(lv[pos] + ch)) {
                    its.push((w, It::Stat(pos, ch)));
                }
            }
        }
        its.push((3.25, It::Eff(0)));
        its.push((3.25, It::Eff(1)));
        its.push((1.75, It::Nothing));
        if t > 1 {
            if cm < 100 {
                its.push((1.75, It::Cost(100)));
            }
            if cm > -100 {
                its.push((1.75, It::Cost(-100)));
            }
            its.push((2.5, It::Nothing));
            its.push((0.75, It::Nothing));
        }
        // 4 distinct by weight without replacement, one of them applied uniformly
        let mut left: Vec<usize> = (0..its.len()).collect();
        let mut drawn = vec![];
        for _ in 0..4 {
            let tot: f64 = left.iter().map(|&i| its[i].0).sum();
            let mut x = rng.random::<f64>() * tot;
            let mut k = left.len() - 1;
            for (j, &i) in left.iter().enumerate() {
                x -= its[i].0;
                if x < 0.0 {
                    k = j;
                    break;
                }
            }
            drawn.push(left.remove(k));
        }
        match its[drawn[rng.random_range(0..4)]].1 {
            It::Stat(p, c) => lv[p] += c,
            It::Eff(e) => {
                let other = slots[1 - e];
                slots[e] = loop {
                    let s = rng.random_range(0..4);
                    if s != other && s != slots[e] {
                        break s;
                    }
                };
            }
            It::Cost(d) => cm = (cm + d).clamp(-100, 100),
            It::Nothing => {}
        }
    }
    let mut st = [0u32; 3];
    for e in 0..2 {
        let o = OPTS[base][slots[e]];
        if o < 3 {
            st[o] += lv[2 + e] as u32;
        }
    }
    Gem {
        req: 8 + base as u32 - lv[0] as u32,
        pt: lv[1] as u32,
        st,
    }
}

pub fn random_gem(rng: &mut StdRng) -> Gem {
    let x: f64 = rng.random();
    cut(
        rng,
        if x < 0.5 {
            9
        } else if x < 0.85 {
            7
        } else {
            5
        },
    )
}

// ---------- cores ----------

// grade: 0 epic, 1 legendary, 2 relic, 3 ancient; kind: 0 order sun/moon, 1 order star, 2 chaos tier0, 3 chaos tier1;
// a support's: 4 order sun/moon, 5 order star, 6-8 chaos; either's: 9 the chaos star core "Weapon", for a typical
// character (`cores` works it out for the model's)
pub fn core(grade: u32, kind: usize) -> Core {
    let t = [
        [150., 400., 750., 767., 783., 800.],
        [100., 250., 450., 467., 483., 500.],
        [50., 100., 250., 267., 283., 300.],
        [0., 50., 150., 167., 183., 200.],
        [120., 120., 780., 798., 810., 822.],
        [0., 60., 210., 220., 230., 240.],
        [60., 120., 360., 378., 396., 420.],
        [60., 60., 180., 180., 180., 180.],
        [0., 48., 132., 148., 164., 180.],
        [29., 64., 192., 203., 213., 224.],
    ][kind];
    let ancient = [100., 100., 100., 100., 120., 90., 180., 120., 120., 64.][kind];
    let mut c = [0.0; 21];
    for p in 10..=20 {
        let i = match p {
            10..=13 => 0,
            14..=16 => 1,
            17 => 2,
            18 => 3,
            19 => 4,
            _ => 5,
        };
        let cap = [0, 1, 5, 5][grade as usize];
        let mut v = t[i.min(cap)];
        if grade == 3 && i >= 2 {
            v += ancient;
        }
        c[p] = v;
    }
    Core {
        energy: [9, 12, 15, 17][grade as usize],
        coeff: c,
        role: (4..9).contains(&kind) as usize,
        pct: 100.0,
        worn: None,
    }
}

pub fn configs() -> Vec<(&'static str, [Core; 6])> {
    let mk = |g: [u32; 6]| {
        [
            core(g[0], 0),
            core(g[1], 0),
            core(g[2], 1),
            core(g[3], 3),
            core(g[4], 2),
            core(g[5], 2),
        ]
    };
    vec![
        ("all ancient", mk([3; 6])),
        ("all relic", mk([2; 6])),
        ("mixed", mk([3, 2, 1, 2, 1, 0])),
    ]
}

// ---------- scoring ----------

/// What a grid's best layout gives: the ln of its factors, and what the core "Weapon" adds apart.
#[derive(Clone, Copy, Debug)]
pub struct Laid {
    log: f64,
    weapon: Option<((f64, f64), f64)>,
}

impl Laid {
    /// what changed since another grid, the one worn in the model if its core "Weapon" is another
    pub fn since(&self, start: &Laid) -> cp::Side {
        let gives = |l: &Laid| l.weapon.map_or((0.0, 0.0), |w| w.0);
        let weapon = start.weapon.or(self.weapon).map(|(_, percent)| WeaponCore {
            start: gives(start),
            now: gives(self),
            percent,
        });
        cp::Side {
            log: self.log - start.log,
            attack: 0.0,
            weapon,
        }
    }
}

/// `grid_log`, with what the exact score needs (`CpModel::total`)
pub fn laid(cores: &[Core; 6], gems: &[Vec<Gem>; 2]) -> Laid {
    packer::Pack::new(cores, &[prune(&gems[0]), prune(&gems[1])], 0.0).laid()
}

// gem set bitmask, up to 256 gems per side

#[derive(Clone, Copy, Default)]
struct Side {
    st: [u32; 3],
    cs: f64,
}

fn grid(role: usize, a: &Side, b: &Side) -> f64 {
    let node = |l, s| node(role, l, s);
    let l = |s: usize| a.st[s] + b.st[s];
    (((a.cs * b.cs * node(l(0), 0)) / 10000.0 * node(l(1), 1)) / 10000.0 * node(l(2), 2)) / 10000.0
}

// ---------- Airplaner ----------

pub fn dominates(a: &Gem, b: &Gem, ia: usize, ib: usize) -> bool {
    let ge = a.req <= b.req && a.pt >= b.pt && (0..3).all(|s| a.st[s] >= b.st[s]);
    let eq = a.req == b.req && a.pt == b.pt && a.st == b.st;
    ge && (!eq || ia < ib)
}

fn dom_counts(gems: &[Gem]) -> Vec<usize> {
    (0..gems.len())
        .map(|b| {
            (0..gems.len())
                .filter(|&a| a != b && dominates(&gems[a], &gems[b], a, b))
                .count()
        })
        .collect()
}

// a gem with 12+ dominators never appears in an optimal side (12 slots): exact
pub fn prune(gems: &[Gem]) -> Vec<Gem> {
    let d = dom_counts(gems);
    gems.iter()
        .zip(d)
        .filter(|(_, d)| *d < 12)
        .map(|(g, _)| *g)
        .collect()
}

// best `keep` by fewest dominators, then by stat total

/// a synthetic account: the exact best grid out of `hist` random gems a side. Not the two-gem
/// anchors' accounts (another `rand` version drew those): they are in gem_pack/results/anchors/accounts.json
pub fn account(cores: &[Core; 6], hist: usize, seed: u64) -> [Vec<Gem>; 2] {
    let mut rng = StdRng::seed_from_u64(seed * 7919 + hist as u64);
    let pool: [Vec<Gem>; 2] =
        [0, 1].map(|_| prune(&(0..hist).map(|_| random_gem(&mut rng)).collect::<Vec<_>>()));
    let p = packer::Pack::new(cores, &pool, 0.0);
    [0, 1].map(|h| {
        let m = p.best[h].m[0] | p.best[h].m[1] | p.best[h].m[2];
        (0..pool[h].len())
            .filter(|&i| m >> i & 1 == 1)
            .map(|i| pool[h][i])
            .collect()
    })
}

/// ln of the grid's CP factor, every gem on hand (pruned exactly first)
pub fn grid_log(cores: &[Core; 6], gems: &[Vec<Gem>; 2]) -> f64 {
    packer::Pack::new(cores, &[prune(&gems[0]), prune(&gems[1])], 0.0).log
}
