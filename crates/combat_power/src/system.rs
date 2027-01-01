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

/// Units of a material and the price of each, under the market's price, the dearest first: listed ones, and owned ones
/// at what they sell for. A stock is used from the cheapest on, so what is left of it says which are.
pub type Lots = Vec<(f64, f64)>;

/// As a stock of so much is used: after how many units the price rises, and by how much.
pub fn rises(price: f64, lots: &[(f64, f64)], left: f64) -> impl Iterator<Item = (f64, f64)> {
    let lots = lots.iter().copied().chain([(f64::INFINITY, 0.0)]);
    let next = |at: &mut (f64, f64), (units, price): (f64, f64)| {
        let rise = (at.0, at.1 - price);
        *at = (at.0 - units, price);
        (rise.0 > 0.0).then_some(rise)
    };
    lots.scan((left, price), next)
}

/// gold for so many units from a stock
pub fn spent(price: f64, lots: &[(f64, f64)], left: f64, used: f64) -> f64 {
    let saved = |(units, by): (f64, f64)| by * used.min(units);
    price * used - rises(price, lots, left).map(saved).sum::<f64>()
}

/// what so much of a stock saves who pays this price
pub fn worth(price: f64, lots: &[(f64, f64)], mut left: f64) -> f64 {
    let mut sum = 0.0;
    for (units, lot) in lots {
        let units = units.min(left);
        sum += units * (price - lot).max(0.0);
        left -= units;
    }
    sum + left * price
}

/// the lots of a stock that has only so much left
pub fn cut(lots: &mut Lots, mut left: f64) {
    for lot in lots {
        lot.0 = lot.0.min(left);
        left -= lot.0;
    }
}

/// Whether after so many units a stock no longer has as many at the price that they were at: the game's streak of taps ends
/// there.
pub fn runs_out(lots: &[(f64, f64)], left: f64, tap: f64, used: f64) -> bool {
    tap > 0.0 && rises(0.0, lots, left).any(|(units, _)| units >= tap && units - used < tap)
}

/// Owned things that are bought whole, and what using one costs: nothing if it is bound, what it would sell for if it can be
/// sold. Listings under the market's price go the same way.
#[derive(Clone, Default)]
pub struct Items {
    /// books by engraving, those read towards the next step too
    pub books: HashMap<String, Lots>,
    /// A slot, a scroll's grade and its price; for two slots that could take it, one of them. Only those that can be sold: a free
    /// one goes into the character before all else (the solver would use it again and again).
    pub scrolls: Vec<(&'static str, usize, f64)>,
    /// skill gems not worn, by level: bound, which can't be fused or sold, and tradable
    pub gems: [[usize; 2]; 12],
    /// worn skill gems are bound
    pub bound: bool,
    /// listings of skill gems
    pub listed: [Lots; 12],
    /// skill gems may be fused
    pub fuse: bool,
}

/// prices to buy at, by the keys of prices.json
#[derive(Clone)]
pub struct Market {
    pub items: Items,
    /// of what is over any stock
    pub materials: Amounts,
    /// by material of honing, what of a stock isn't free
    pub lots: [Lots; HONED],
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
            items: Items::default(),
            pheon,
            lots: Default::default(),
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
        for (i, price) in m.materials.iter_mut().enumerate() {
            let by = f();
            *price *= by;
            (m.lots.get_mut(i).into_iter().flatten()).for_each(|lot| lot.1 *= by);
        }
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

    pub fn lots(&self, m: usize) -> &[(f64, f64)] {
        self.lots.get(m).map_or(&[], |lots| lots)
    }

    pub fn rises(&self, m: usize, left: f64) -> impl Iterator<Item = (f64, f64)> {
        rises(self.materials[m], self.lots(m), left)
    }

    /// With these lots on top of what is free, in any order: the market, and the stock to go with it.
    pub fn with(&self, free: &Stock, mut lots: [Lots; HONED]) -> (Market, Stock) {
        let mut stock = *free;
        for (m, lots) in lots.iter_mut().enumerate() {
            lots.sort_by(|a, b| b.1.total_cmp(&a.1));
            assert!(lots.iter().all(|lot| lot.1 <= self.materials[m]));
            stock.0[m] += lots.iter().map(|lot| lot.0).sum::<f64>();
        }
        let market = self.clone();
        (Market { lots, ..market }, stock)
    }
}

/// Materials under the market's price, used first: free ones, worth nothing left over, and the market's `Lots`.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stock(pub Amounts);

impl Stock {
    /// gold for what is used
    pub fn cost(&self, used: &Amounts, market: &Market) -> f64 {
        (0..used.len())
            .map(|m| spent(market.materials[m], market.lots(m), self.0[m], used[m]))
            .sum()
    }

    /// what having it saves who pays this price for a material
    pub fn worth(&self, m: usize, price: f64, market: &Market) -> f64 {
        worth(price, market.lots(m), self.0[m])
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
    /// mean gold with nothing owned
    pub fn cost(&self, price: &Amounts) -> f64 {
        let bought = |o: &Outcome| o.used.iter().zip(price).map(|(u, p)| u * p).sum::<f64>();
        (self.outcomes.iter())
            .map(|o| o.p * (o.gold + bought(o)))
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
        let market = Market {
            materials: [2.0; MATERIALS.len()],
            ..Market::korea()
        };
        assert_eq!(own.cost(&used, &market), 12.0);
        assert_eq!(own.less(&used).0, Amounts::default());
    }

    #[test]
    fn lots_are_used_from_the_cheapest() {
        let mut free = Stock::default();
        free.0[FUSION] = 10.0;
        let mut lots: [Lots; HONED] = Default::default();
        lots[FUSION] = vec![(5.0, 1.0), (20.0, 1.5)];
        let korea = Market {
            materials: [2.0; MATERIALS.len()],
            ..Market::korea()
        };
        let (market, own) = korea.with(&free, lots);
        let mut used = Amounts::default();
        for (n, gold) in [(8.0, 0.0), (12.0, 2.0), (20.0, 12.5), (40.0, 45.0)] {
            used[FUSION] = n;
            assert_eq!(own.cost(&used, &market), gold);
            // in two goes it is the same
            used[FUSION] = n / 2.0;
            let twice = own.cost(&used, &market) + own.less(&used).cost(&used, &market);
            assert!((twice - gold).abs() < 1e-9);
        }
        assert_eq!(own.worth(FUSION, 1.2, &market), 13.0);
        // 12 used, then 3 free ones more: those go before the 3 left at 1
        let mut lots = market.lots[FUSION].clone();
        cut(&mut lots, 23.0);
        assert_eq!(spent(2.0, &lots, 26.0, 7.0), 3.0 + 1.5);
        let out = |left, used| runs_out(market.lots(FUSION), left, 4.0, used);
        assert!(out(35.0, 8.0) && !out(35.0, 4.0));
        assert!(out(25.0, 4.0) && !out(3.0, 4.0));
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
