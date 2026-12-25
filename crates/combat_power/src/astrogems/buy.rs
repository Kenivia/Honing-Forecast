//! What uncut gems cost and can start as, and a character's grid as the packer takes it.
use super::cut::Cutter;
use super::*;
use crate::character::Character;
use crate::system::{GEM_PHEONS, Market};

/// everyone's gold is in this unit in the end tables
pub const UNIT: f64 = 1e5;
/// start effects up to symmetry, and the chance of each: a bought gem's are any two of its four alike
pub const STARTS: [([usize; 2], f64); 4] = [
    ([0, 1], 1.0 / 6.0),
    ([0, 2], 1.0 / 3.0),
    ([1, 2], 1.0 / 3.0),
    ([2, 3], 1.0 / 6.0),
];

/// gold by side (Order, Chaos), base cost (8, 9, 10) and rarity (epic, rare, uncommon)
pub type Prices = [[[f64; 3]; 3]; 2];

/// what buying one uncut gem takes: the lowest listing and the pheons
pub fn prices(m: &Market) -> Prices {
    let mut p = listings(m);
    let each = p.iter_mut().flatten();
    each.for_each(|p| (0..3).for_each(|r| p[r] += m.pheon * GEM_PHEONS[r]));
    p
}

pub fn listings(m: &Market) -> Prices {
    let names = [["안정", "견고", "불변"], ["침식", "왜곡", "붕괴"]];
    std::array::from_fn(|h| {
        names[h].map(|n| {
            ["epic", "rare", "uncommon"]
                .map(|r| m.astrogems[&format!("{}의 젬 : {n} {r}", ["질서", "혼돈"][h])])
        })
    })
}

/// a character's wearer, cores and worn gems, as the packer takes them
pub fn worn(c: &Character) -> (Wearer, [Core; 6], [Vec<Gem>; 2]) {
    let role = c.role();
    let wearer = Wearer::new(role, c.total() - c.grid(), c.orb());
    let effects = match role {
        Role::Dps => ["attack", "additional", "boss"],
        Role::Support => ["ally_damage", "brand", "ally_attack"],
    };
    let mut cores = [Core::NONE; 6];
    let mut gems = [vec![], vec![]];
    for (side, place, name, grade, on) in &c.astrogems {
        let h = (side != "질서") as usize;
        let at = 3 * h + ["해", "달", "별"].iter().position(|p| p == place).unwrap();
        let key = match h {
            0 => format!("{side} {place}"),
            _ => name.clone(),
        };
        let known = WEIGHTS.cores.dps.contains_key(&key)
            || WEIGHTS.cores.support.contains_key(&key)
            || WEIGHTS.core_stats.contains_key(&key);
        // a core that gives nothing: any of the other role's stands in
        let key = match (known, role) {
            (true, _) => &*key,
            (false, Role::Dps) => "신념의 강화",
            (false, Role::Support) => "현란한 공격",
        };
        let grade = (["영웅", "전설", "유물", "고대"].iter()).position(|g| g == grade);
        cores[at] = wearer.core(key, grade.unwrap());
        gems[h].extend(on.iter().map(|(req, pt, a, x, b, y)| Gem {
            req: *req,
            pt: *pt,
            st: effects.map(|e| {
                if a == e {
                    *x
                } else if b == e {
                    *y
                } else {
                    0
                }
            }),
        }));
    }
    (wearer, cores, gems)
}

/// mean gold it saves and takes over the start effects a bought gem can have
pub fn mean(c: &mut Cutter, rarity: usize) -> (f64, f64) {
    STARTS.iter().fold((0.0, 0.0), |a, &(sl, p)| {
        c.start(rarity, sl);
        (a.0 + p * c.value * UNIT, a.1 + p * c.gold)
    })
}
