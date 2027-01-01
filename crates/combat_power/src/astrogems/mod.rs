//! Astrogems on the ark grid: gems, cores and their wearer, the exact packer (packer.rs), the one-gem cutting DP
//! (cut.rs), a book of ways to cut (ways.rs), the most that gems can save at a price of CP (cap.rs) and the
//! least that a gain by gems costs (least.rs), what a grid can become (plan.rs), and buying uncut ones
//! without end (run.rs, with buy.rs). Effect levels are of the three effects the wearer's CP counts: attack, additional damage and boss damage
//! for a DPS; ally damage, brand and ally attack for a support.
pub mod buy;
pub mod cap;
pub mod cut;
pub mod least;
pub mod packer;
pub mod plan;
pub mod run;
pub mod ways;

use crate::cp::Part;
use crate::parts;
use crate::tables::{Role, WEIGHTS};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// willpower cost, points, levels of the wearer's three effects
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Gem {
    pub req: u32,
    pub pt: u32,
    pub st: [u32; 3],
}

// what of a `Part` a grid gives: log, attack, additional, flat attack, weapon power, weapon %
type Stats = [f64; 6];

fn part_of(
    [
        log,
        grid_attack,
        grid_additional,
        grid_flat,
        weapon_power,
        weapon_pct,
    ]: Stats,
) -> Part {
    Part {
        log,
        grid_attack,
        grid_additional,
        grid_flat,
        weapon_power,
        weapon_pct,
        ..Part::default()
    }
}

fn stats_of(p: Part) -> Stats {
    let s = [
        p.log,
        p.grid_attack,
        p.grid_additional,
        p.grid_flat,
        p.weapon_power,
        p.weapon_pct,
    ];
    assert_eq!(part_of(s), p, "a grid gives something `Stats` leaves out");
    s
}

fn add(a: Stats, b: Stats) -> Stats {
    std::array::from_fn(|i| a[i] + b[i])
}

/// A core of some grade: its willpower and what it gives at each point total.
#[derive(Clone, Copy, PartialEq)]
pub struct Core {
    energy: u32,
    stats: [Stats; 21],
}

impl Core {
    /// an empty place: no gem fits and nothing comes of it
    pub const NONE: Core = Core {
        energy: 0,
        stats: [[0.0; 6]; 21],
    };
}

/// Who wears the grid: everything they have but the grid, and their Paradise orb.
pub struct Wearer {
    pub role: Role,
    pub rest: Part,
    pub orb: f64,
    // by effect, then level (24 gems of level 5 reach 120 at most)
    nodes: [[Stats; 121]; 3],
}

impl Wearer {
    pub fn new(role: Role, rest: Part, orb: f64) -> Wearer {
        let names = match role {
            Role::Dps => ["attack", "additional", "boss"],
            Role::Support => ["ally_damage", "brand", "ally_attack"],
        };
        let nodes = names.map(|name| {
            std::array::from_fn(|l| {
                stats_of(parts::nodes(role, &HashMap::from([(name.to_string(), l)])))
            })
        });
        Wearer {
            role,
            rest,
            orb,
            nodes,
        }
    }

    /// Order cores by place ("질서 해"), Chaos cores by name; grade 0 epic to 3 ancient (`parts::core`)
    pub fn core(&self, name: &str, grade: usize) -> Core {
        // one of the other role's gives nothing
        let cores = &WEIGHTS.cores;
        let known = cores.dps.contains_key(name) || cores.support.contains_key(name);
        assert!(
            known || WEIGHTS.core_stats.contains_key(name),
            "no core {name}"
        );
        Core {
            energy: [9, 12, 15, 17][grade],
            stats: std::array::from_fn(|p| stats_of(parts::core(self.role, name, grade, p))),
        }
    }

    // what nodes at these levels and `cores` together give
    fn total(&self, cores: Stats, levels: [u32; 3]) -> Stats {
        let at = |s: usize| self.nodes[s][levels[s] as usize];
        add(add(cores, at(0)), add(at(1), at(2)))
    }

    // ln CP without the orb, which does not change which grid is best
    fn score(&self, grid: Stats) -> f64 {
        (self.rest + part_of(grid)).cp(0.0).ln()
    }

    // gradient of `score`, which is concave in `Stats`
    fn gradient(&self, grid: Stats) -> Stats {
        let t = self.rest + part_of(grid);
        let base = t.base_attack() + t.grid_flat;
        let main = t.main_stat * (1.0 + t.main_pct / 100.0);
        let pct = 1.0 + t.weapon_pct / 100.0;
        let root = (main * t.weapon_power * pct / 6.0).sqrt();
        let by_root = (1.0 + t.amplification / 14_000.0) * (1.0 + t.attack_pct / 100.0) * root;
        [
            1.0,
            1.0 / (1e4 + t.grid_attack),
            1.0 / (1e4 + t.grid_additional),
            1.0 / base,
            by_root / (2.0 * t.weapon_power * base),
            by_root / (200.0 * pct * base),
        ]
    }

    fn with_orb(&self, score: f64) -> f64 {
        if self.orb == 0.0 {
            score
        } else {
            (score.exp() + self.orb).ln()
        }
    }

    /// ln CP with the best gems there can be in these cores. No gem beats the perfect one of its base cost, so only how
    /// many of each a core takes is open.
    pub fn most(&self, cores: &[Core; 6]) -> f64 {
        let mut all = vec![([0; 3], [0.0; 6])];
        for core in cores {
            let fits = |n: &[u32; 3]| {
                n.iter().sum::<u32>() <= 4 && 3 * n[0] + 4 * n[1] + 5 * n[2] <= core.energy
            };
            let sets = (0..125).map(|i| [i / 25, i / 5 % 5, i % 5]).filter(fits);
            let sets: Vec<[u32; 3]> = sets.collect();
            all = (all.iter())
                .flat_map(|(levels, sum)| {
                    sets.iter().map(move |[a, b, c]| {
                        let more = [a + b, a + c, b + c];
                        let levels = std::array::from_fn(|s| levels[s] + 5 * more[s]);
                        (levels, add(*sum, core.stats[5 * (a + b + c) as usize]))
                    })
                })
                .collect();
            all.sort_by(|a, b| a.partial_cmp(b).unwrap());
            all.dedup();
        }
        let scores = all.iter().map(|x| self.score(self.total(x.1, x.0)));
        self.with_orb(scores.fold(f64::NEG_INFINITY, f64::max))
    }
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

fn cut_through(rng: &mut StdRng, turns: u32) -> Gem {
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
    cut::gem_of(base, lv, slots)
}

/// an uncut gem of random base cost and rarity, cut to the end
pub fn random_gem(rng: &mut StdRng) -> Gem {
    let x: f64 = rng.random();
    let turns = if x < 0.5 {
        9
    } else if x < 0.85 {
        7
    } else {
        5
    };
    cut_through(rng, turns)
}

// ---------- gem sets ----------

fn dominates(a: &Gem, b: &Gem, ia: usize, ib: usize) -> bool {
    let ge = a.req <= b.req && a.pt >= b.pt && (0..3).all(|s| a.st[s] >= b.st[s]);
    let eq = a.req == b.req && a.pt == b.pt && a.st == b.st;
    ge && (!eq || ia < ib)
}

/// a gem with 12+ dominators never appears in an optimal side (12 slots): exact
pub fn prune(gems: &[Gem]) -> Vec<Gem> {
    (gems.iter().enumerate())
        .filter(|&(b, g)| {
            let over = gems.iter().enumerate();
            over.filter(|&(a, x)| a != b && dominates(x, g, a, b))
                .count()
                < 12
        })
        .map(|(_, g)| *g)
        .collect()
}

/// a made-up account: the gems of the best grid out of `hist` random ones a side (Order, then Chaos)
pub fn account(wearer: &Wearer, cores: &[Core; 6], hist: usize, seed: u64) -> [Vec<Gem>; 2] {
    let mut rng = StdRng::seed_from_u64(seed * 7919 + hist as u64);
    let pool: [Vec<Gem>; 2] =
        [0, 1].map(|_| (0..hist).map(|_| random_gem(&mut rng)).collect::<Vec<_>>());
    let p = packer::Pack::new(wearer, cores, &pool);
    p.used()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::packer::Pack;
    use super::*;
    use crate::character::Character;

    const CHARACTERS: &str = include_str!(concat!(
        env!("HF_ROOT"),
        "/research/combat-power-gate/data/characters.json"
    ));

    // the first real character of the role, grid taken off
    pub fn wearer(role: Role) -> Wearer {
        let all = Character::read(CHARACTERS);
        let c = all.iter().find(|c| c.role() == role).unwrap();
        Wearer::new(role, c.total() - c.grid(), c.orb())
    }

    // Order sun, moon, star and three Chaos cores, all of one grade
    pub fn cores(w: &Wearer, grade: usize) -> [Core; 6] {
        let chaos = match w.role {
            Role::Dps => ["현란한 공격", "불타는 일격", "흡수의 일격"],
            Role::Support => ["신념의 강화", "낙인의 흔적", "강철의 흔적"],
        };
        let [a, b, c] = chaos;
        ["질서 해", "질서 달", "질서 별", a, b, c].map(|n| w.core(n, grade))
    }

    fn worn_cores(c: &Character) -> Vec<(String, usize, usize)> {
        let grades = ["영웅", "전설", "유물", "고대"];
        (c.cores.iter())
            .map(|(side, place, name, points, grade)| {
                let key = match &**side {
                    "질서" => format!("{side} {place}"),
                    _ => name.clone(),
                };
                let grade = grades.iter().position(|g| g == grade).unwrap();
                (key, grade, *points)
            })
            .collect()
    }

    /// the packer's score of a real grid is that of `Character::grid`
    #[test]
    fn real_grids_score_as_parts() {
        let mut seen = [0, 0];
        for c in Character::read(CHARACTERS) {
            let w = Wearer::new(c.role(), c.total() - c.grid(), c.orb());
            let names = match w.role {
                Role::Dps => ["attack", "additional", "boss"],
                Role::Support => ["ally_damage", "brand", "ally_attack"],
            };
            let levels = names.map(|n| c.grid.get(n).copied().unwrap_or(0) as u32);
            let cores = worn_cores(&c).iter().fold([0.0; 6], |a, (name, grade, p)| {
                add(a, w.core(name, *grade).stats[(*p).min(20)])
            });
            let total = w.total(cores, levels);
            let (a, b) = (part_of(total) - c.grid(), c.grid());
            let off = stats_of(a);
            assert!(off.iter().all(|x| x.abs() < 1e-9), "{off:?}");
            let by_parts = (w.rest + b).cp(w.orb).ln();
            assert!((w.with_orb(w.score(total)) - by_parts).abs() < 1e-12);
            seen[(w.role == Role::Support) as usize] += 1;
        }
        println!("DPS {} support {}", seen[0], seen[1]);
        assert!(seen[0] > 0 && seen[1] > 0);
    }

    /// The best grid there is: that of the packer from more perfect gems than fit, and over any it makes of others.
    #[test]
    fn most_is_the_best_grid() {
        for (role, grade) in [(Role::Dps, 3), (Role::Support, 2), (Role::Dps, 0)] {
            let w = wearer(role);
            let all = cores(&w, grade);
            assert!(Pack::new(&w, &all, &account(&w, &all, 60, 1)).ln_cp() <= w.most(&all));
            // one core a side
            let few = [0, 1, 2, 3, 4, 5].map(|c| if c % 3 == 0 { all[c] } else { Core::NONE });
            let st = [[5, 5, 0], [5, 0, 5], [0, 5, 5]];
            let perfect = |i: usize| Gem {
                req: 3 + i as u32 / 4,
                pt: 5,
                st: st[i / 4],
            };
            let gems = [0, 1].map(|_| (0..12).map(perfect).collect());
            let off = Pack::new(&w, &few, &gems).ln_cp() - w.most(&few);
            assert!(off.abs() < 1e-12, "{role:?} {grade}: {off}");
        }
    }

    /// a packed grid's `Part` is its nodes' and cores' summed, and its CP the score
    #[test]
    fn packed_part_is_the_sum() {
        for role in [Role::Dps, Role::Support] {
            let w = wearer(role);
            let names = match role {
                Role::Dps => ["attack", "additional", "boss"],
                Role::Support => ["ally_damage", "brand", "ally_attack"],
            };
            let keys = match role {
                Role::Dps => ["안정적인 공격", "공격", "무기"],
                Role::Support => ["신념의 강화", "낙인의 흔적", "무기"],
            };
            for seed in 0..3 {
                let all = ["질서 해", "질서 달", "질서 별", keys[0], keys[1], keys[2]];
                let cores = all.map(|n| w.core(n, 3));
                let p = Pack::new(&w, &cores, &account(&w, &cores, 30, seed));
                let levels = names.iter().zip(p.levels());
                let levels = levels.map(|(n, l)| (n.to_string(), l as usize)).collect();
                let points = p.points();
                let sum = parts::nodes(role, &levels)
                    + (0..6)
                        .map(|c| parts::core(role, all[c], 3, points[c]))
                        .sum();
                let off = stats_of(p.part() - sum);
                assert!(off.iter().all(|x| x.abs() < 1e-9), "{off:?}");
                assert!(((w.rest + p.part()).cp(w.orb).ln() - p.ln_cp()).abs() < 1e-12);
            }
        }
    }
}
