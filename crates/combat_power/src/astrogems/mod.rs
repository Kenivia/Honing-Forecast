//! Astrogems on the ark grid: gems and cores, the exact incremental packer (packer.rs) and the
//! one-gem cutting DP (cut.rs). The live copy; research/combat power/gem_pack keeps the frozen experiments.
pub mod cut;
pub mod packer;

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const KS: [u32; 3] = [400, 700, 1000]; // attack, additional damage, boss damage (DPS)

/// willpower cost, points, the three DPS stats (attack, additional damage, boss damage)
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
}

fn node(l: u32, s: usize) -> f64 {
    ((l * KS[s]) / 120) as f64 + 10000.0
}

// ---------- gem generation: cut every turn, no rerolls (cut_dp.py "simple" player) ----------

const STAT_CHANGES: [(i32, f64); 5] = [(1, 11.65), (2, 4.40), (3, 1.75), (4, 0.45), (-1, 3.00)];
// effect options per base cost: 0 att, 1 add, 2 boss, 3 support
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

// grade: 0 epic, 1 legendary, 2 relic, 3 ancient; kind: 0 order sun/moon, 1 order star, 2 chaos tier0, 3 chaos tier1
pub fn core(grade: u32, kind: usize) -> Core {
    let t = [
        [150., 400., 750., 767., 783., 800.],
        [100., 250., 450., 467., 483., 500.],
        [50., 100., 250., 267., 283., 300.],
        [0., 50., 150., 167., 183., 200.],
    ][kind];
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
            v += 100.0;
        }
        c[p] = v;
    }
    Core {
        energy: [9, 12, 15, 17][grade as usize],
        coeff: c,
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

// gem set bitmask, up to 256 gems per side

#[derive(Clone, Copy, Default)]
struct Side {
    st: [u32; 3],
    cs: f64,
}

fn grid(a: &Side, b: &Side) -> f64 {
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
