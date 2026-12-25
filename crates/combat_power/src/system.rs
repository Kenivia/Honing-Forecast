//! What the systems share: market prices, owned stock, a step's cost, and what is still to pay. Each system is
//! a file of its own that gives `Part`s and talks to the others only through these.
use crate::cp::Part;
use crate::tables::{PRICES, Price};
use rand::Rng;
use std::collections::HashMap;

/// by the names of prices.json. Silver isn't counted.
pub const MATERIALS: [&str; 7] = [
    "weapon stone",
    "armour stone",
    "fusion",
    "ember",
    "needle",
    "accessory core",
    "treasure core",
];
/// those of honing come first
pub const HONED: usize = 5;
pub const WEAPON_STONE: usize = 0;
pub const ARMOUR_STONE: usize = 1;
pub const FUSION: usize = 2;
pub const EMBER: usize = 3;
pub const NEEDLE: usize = 4;
pub const ACCESSORY_CORE: usize = 5;
pub const TREASURE_CORE: usize = 6;

/// pheons to buy an uncut astrogem (epic, rare, uncommon) and an accessory scroll: the client's ItemTradeCharge.
/// Nothing else here has a fee.
pub const GEM_PHEONS: [f64; 3] = [12.0, 6.0, 3.0];
const SCROLL_PHEONS: f64 = 35.0;

/// one number per material
pub type Amounts = [f64; MATERIALS.len()];

/// prices to buy at, by the keys of prices.json
#[derive(Clone)]
pub struct Market {
    pub materials: Amounts,
    /// gold for one, at 8.5 crystals
    pub pheon: f64,
    /// skill gems by level from 1
    pub gems: [f64; 12],
    /// by slot, then grade from 1; pheons included
    pub scrolls: HashMap<String, [f64; 6]>,
    pub books: HashMap<String, f64>,
    /// the listings alone, without pheons
    pub astrogems: HashMap<String, f64>,
}

impl Market {
    pub fn korea() -> Market {
        let by_name = |m: &HashMap<String, Price>| -> HashMap<String, f64> {
            m.iter().map(|(k, p)| (k.clone(), p.price)).collect()
        };
        let pheon = 0.085 * PRICES.crystals;
        Market {
            pheon,
            materials: MATERIALS.map(|m| PRICES.materials[m].price),
            gems: PRICES.gems.map(|p| p.price),
            scrolls: (PRICES.scrolls.iter())
                .map(|(slot, p)| (slot.clone(), p.map(|p| p.price + SCROLL_PHEONS * pheon)))
                .collect(),
            books: by_name(&PRICES.books),
            astrogems: by_name(&PRICES.astrogems),
        }
    }

    /// Every price times its own factor between 1 / `by` and `by`, evenly on a log scale. Levels and grades of
    /// one thing move together, so that a better one never gets cheaper. Same seed, same prices.
    pub fn shuffled(&self, rng: &mut impl Rng, by: f64) -> Market {
        let mut f = || by.powf(rng.random_range(-1.0..=1.0));
        let mut m = self.clone();
        m.materials.iter_mut().for_each(|p| *p *= f());
        m.pheon *= f();
        let gems = f();
        m.gems.iter_mut().for_each(|p| *p *= gems);
        let mut slots: Vec<_> = m.scrolls.iter_mut().collect();
        slots.sort_by_key(|s| s.0.clone());
        for (_, prices) in slots {
            let slot = f();
            prices.iter_mut().for_each(|p| *p *= slot);
        }
        for named in [&mut m.books, &mut m.astrogems] {
            let mut all: Vec<_> = named.iter_mut().collect();
            all.sort_by_key(|p| p.0.clone());
            all.into_iter().for_each(|(_, p)| *p *= f());
        }
        m
    }
}

/// Owned materials: used first, worth nothing left over.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stock(pub Amounts);

impl Stock {
    /// gold to buy what of `used` isn't owned
    pub fn cost(&self, used: &Amounts, price: &Amounts) -> f64 {
        (0..used.len())
            .map(|m| (used[m] - self.0[m]).max(0.0) * price[m])
            .sum()
    }

    /// what is left after using this
    pub fn less(&self, used: &Amounts) -> Stock {
        Stock(std::array::from_fn(|m| (self.0[m] - used[m]).max(0.0)))
    }
}

/// One way a step can go: its chance, the gold paid as such, and the materials used.
#[derive(Clone, Copy, Debug)]
pub struct Outcome {
    pub p: f64,
    pub gold: f64,
    pub used: Amounts,
}

/// An upgrade whose gain is sure and whose cost may not be.
#[derive(Clone, Debug)]
pub struct Step {
    /// what it adds: the new part less the old
    pub part: Part,
    pub outcomes: Vec<Outcome>,
}

impl Step {
    /// mean gold with this much owned
    pub fn cost(&self, stock: &Stock, price: &Amounts) -> f64 {
        (self.outcomes.iter())
            .map(|o| o.p * (o.gold + stock.cost(&o.used, price)))
            .sum()
    }
}

/// The least mean gold still to pay from a ln CP on.
#[derive(Clone, Debug)]
pub enum Rest {
    /// a price in gold per 1% CP, however far it goes; only differences mean anything
    Price(f64),
    /// By falling gold: from this ln CP on, this much is enough. The first is where nothing done yet is, the
    /// last the target, at 0.
    Stairs(Vec<(f64, f64)>),
}

impl Rest {
    /// from (ln CP, gold) pairs in any order; those no better than another are dropped
    pub fn stairs(mut points: Vec<(f64, f64)>) -> Rest {
        points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut least = f64::INFINITY;
        points.retain(|p| {
            let better = p.1 < least;
            least = least.min(p.1);
            better
        });
        Rest::Stairs(points)
    }

    /// infinite below the first stair: the target is out of reach
    pub fn at(&self, ln_cp: f64) -> f64 {
        match self {
            Rest::Price(gold) => -100.0 * gold * ln_cp,
            Rest::Stairs(s) => match s.partition_point(|p| p.0 <= ln_cp) {
                0 => f64::INFINITY,
                i => s[i - 1].1,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn stock_is_used_first() {
        let mut own = Stock::default();
        own.0[FUSION] = 10.0;
        let mut used = Amounts::default();
        used[FUSION] = 15.0;
        used[EMBER] = 1.0;
        let price = [2.0; MATERIALS.len()];
        assert_eq!(own.cost(&used, &price), 12.0);
        assert_eq!(own.less(&used).0, Amounts::default());
    }

    #[test]
    fn rest_is_a_staircase() {
        let rest = Rest::stairs(vec![(3.0, 0.0), (1.0, 50.0), (2.0, 60.0), (2.5, 20.0)]);
        let at = [0.5, 1.0, 2.2, 2.5, 9.0].map(|c| rest.at(c));
        assert_eq!(at, [f64::INFINITY, 50.0, 50.0, 20.0, 0.0]);
    }

    #[test]
    fn shuffle_repeats_and_stays_in_range() {
        let korea = Market::korea();
        let one = || korea.shuffled(&mut StdRng::seed_from_u64(1), 4.0);
        let (a, b) = (one(), one());
        assert_eq!(a.materials, b.materials);
        assert_eq!(a.books, b.books);
        assert_eq!(a.astrogems, b.astrogems);
        assert_eq!(a.scrolls, b.scrolls);
        for (name, p) in &a.books {
            let x = p / korea.books[name];
            assert!((0.2499..=4.0001).contains(&x));
        }
    }
}
