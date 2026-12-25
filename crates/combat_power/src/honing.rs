//! Honing: how an upgrade goes and what it costs. A tap with `j` of the `juice` units has `juice + j` units of
//! rate, so Artisan's is a whole number of units and the best juice is an exact DP over it. A failed tap leaves
//! no choice, so a policy from any Artisan's is one juice amount per tap until the sure one.
use crate::cp::Part;
use crate::parts::{self, Honed};
use crate::system::{ARMOUR_STONE, Amounts, EMBER, FUSION, NEEDLE, Outcome, Step, WEAPON_STONE};

/// Artisan's is full at this sum of the failed taps' rates in bp (rate / 2.15 is its %; the client's LevelUpGuaranteeThreshold)
pub const FULL: usize = 21_500;

/// juice prices the candidates are solved at, times the market's
const JUICE_SCALES: [f64; 5] = [0.25, 0.5, 1.0, 2.0, 4.0];

#[derive(Clone, Debug)]
pub struct Upgrade {
    pub part: Part,
    pub rate_bp: usize,
    /// most units of juice on a tap, all of which doubles the rate
    pub juice: usize,
    pub gold: f64,
    pub stone: f64,
    pub fusion: f64,
    pub stone_material: usize,
    pub juice_material: usize,
}

/// the least mean gold of an upgrade at some prices, from every Artisan's
pub struct Best<'a> {
    upgrade: &'a Upgrade,
    /// by Artisan's in units; full from `upgrade.full()` on
    value: Vec<f64>,
    cost: Vec<f64>,
    fail: Vec<f64>,
}

/// one way to go at an upgrade: the juice at each tap before the sure one, and what comes of it
#[derive(Clone, Debug)]
pub struct Way {
    pub juice: Vec<usize>,
    pub step: Step,
}

impl Upgrade {
    /// from `level` (0..25) to the next
    pub fn new(slot: Honed, level: usize) -> Upgrade {
        let t = slot.table();
        let (stone_material, juice_material) = match slot {
            Honed::Weapon | Honed::Vambrace => (WEAPON_STONE, EMBER),
            Honed::Armour => (ARMOUR_STONE, NEEDLE),
        };
        Upgrade {
            part: parts::honing(slot, level + 1) - parts::honing(slot, level),
            rate_bp: t.rate_bp[level] as usize,
            juice: t.juice[level],
            gold: t.gold[level],
            stone: t.stone[level],
            fusion: t.fusion[level],
            stone_material,
            juice_material,
        }
    }

    /// bp of rate a unit of juice adds
    pub fn unit(&self) -> usize {
        self.rate_bp / self.juice
    }

    /// units at which Artisan's is full
    fn full(&self) -> usize {
        FULL.div_ceil(self.unit())
    }

    fn units(&self, artisan: usize) -> usize {
        self.full() - FULL.saturating_sub(artisan).div_ceil(self.unit())
    }

    /// gold of a tap without juice
    fn tap_gold(&self, price: &Amounts) -> f64 {
        self.gold + self.stone * price[self.stone_material] + self.fusion * price[FUSION]
    }

    pub fn best(&self, price: &Amounts) -> Best<'_> {
        let (j_max, full, unit) = (self.juice, self.full(), self.unit());
        // padded to whole lanes, so that the minimum is taken 8 at a time
        let width = (j_max + 1).next_multiple_of(8);
        let base = self.tap_gold(price);
        let mut cost = vec![f64::INFINITY; width];
        let mut fail = vec![1.0; width];
        for j in 0..=j_max {
            cost[j] = base + j as f64 * price[self.juice_material];
            fail[j] = 1.0 - (unit * (j_max + j)) as f64 / 10_000.0;
        }
        let mut value = vec![base; full + j_max + width];
        for a in (0..full).rev() {
            let next = &value[a + j_max..a + j_max + width];
            let mut least = [f64::INFINITY; 8];
            for ((c, q), v) in (cost.chunks_exact(8))
                .zip(fail.chunks_exact(8))
                .zip(next.chunks_exact(8))
            {
                for i in 0..8 {
                    let x = c[i] + q[i] * v[i];
                    least[i] = if x < least[i] { x } else { least[i] };
                }
            }
            value[a] = least.into_iter().fold(f64::INFINITY, f64::min);
        }
        Best {
            upgrade: self,
            value,
            cost,
            fail,
        }
    }

    /// the juice at each tap before the sure one, going by `policy(artisan)` from this Artisan's (bp)
    pub fn plan(&self, artisan: usize, policy: impl Fn(usize) -> usize) -> Vec<usize> {
        let mut a = self.units(artisan);
        let mut plan = Vec::new();
        while a < self.full() {
            let j = policy(a * self.unit()).min(self.juice);
            plan.push(j);
            a += self.juice + j;
        }
        plan
    }

    /// The step a plan gives: one outcome per number of taps, the last the sure tap, which takes no juice.
    pub fn step(&self, plan: &[usize]) -> Step {
        let (mut left, mut juiced) = (1.0, 0);
        let mut outcomes = Vec::with_capacity(plan.len() + 1);
        let outcome = |p, taps: usize, juiced: usize| {
            let mut used = Amounts::default();
            used[self.stone_material] = taps as f64 * self.stone;
            used[FUSION] = taps as f64 * self.fusion;
            used[self.juice_material] = juiced as f64;
            Outcome {
                p,
                gold: taps as f64 * self.gold,
                used,
            }
        };
        for (i, &j) in plan.iter().enumerate() {
            let p = (self.unit() * (self.juice + j)) as f64 / 10_000.0;
            juiced += j;
            outcomes.push(outcome(left * p, i + 1, juiced));
            left *= 1.0 - p;
        }
        outcomes.push(outcome(left, plan.len() + 1, juiced));
        Step {
            part: self.part,
            outcomes,
        }
    }

    /// Ways worth choosing between when some materials are owned: no juice, all of it, and the best plans with
    /// juice from cheap to dear.
    pub fn ways(&self, artisan: usize, price: &Amounts) -> Vec<Way> {
        let mut plans = vec![
            self.plan(artisan, |_| 0),
            self.plan(artisan, |_| self.juice),
        ];
        for scale in JUICE_SCALES {
            let mut scaled = *price;
            scaled[self.juice_material] *= scale;
            let best = self.best(&scaled);
            plans.push(self.plan(artisan, |a| best.juice(a)));
        }
        let mut ways: Vec<Way> = Vec::new();
        for juice in plans {
            if !ways.iter().any(|w| w.juice == juice) {
                let step = self.step(&juice);
                ways.push(Way { juice, step });
            }
        }
        ways
    }
}

impl Best<'_> {
    /// least mean gold from this Artisan's (bp) on
    pub fn gold(&self, artisan: usize) -> f64 {
        self.value[self.upgrade.units(artisan)]
    }

    /// juice units for the tap at this Artisan's (bp), the fewest of equals
    pub fn juice(&self, artisan: usize) -> usize {
        let (u, a) = (self.upgrade, self.upgrade.units(artisan));
        if a >= u.full() {
            return 0;
        }
        let at = |j: usize| self.cost[j] + self.fail[j] * self.value[a + u.juice + j];
        (0..=u.juice)
            .min_by(|&x, &y| at(x).total_cmp(&at(y)))
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{Market, Stock};

    /// every plan of a short upgrade, against the DP
    #[test]
    fn best_juice_against_every_plan() {
        let short = Upgrade {
            rate_bp: 4000,
            juice: 4,
            ..Upgrade::new(Honed::Weapon, 0)
        };
        let mut price = Market::korea().materials;
        for juice_price in [0.0, 100.0, 1000.0, 3000.0, 6000.0, 1e6] {
            price[EMBER] = juice_price;
            for artisan in [0, 7000, 20_000, FULL] {
                // 6 taps without juice fill Artisan's, so no plan is longer
                let least = (0..5usize.pow(6))
                    .map(|code| {
                        let taps: Vec<usize> = (0..6).map(|i| code / 5usize.pow(i) % 5).collect();
                        let at = std::cell::Cell::new(0);
                        let plan = short.plan(artisan, |_| {
                            at.set(at.get() + 1);
                            taps[at.get() - 1]
                        });
                        short.step(&plan).cost(&Stock::default(), &price)
                    })
                    .fold(f64::INFINITY, f64::min);
                let best = short.best(&price);
                let plan = short.plan(artisan, |a| best.juice(a));
                let played = short.step(&plan).cost(&Stock::default(), &price);
                assert!((best.gold(artisan) - least).abs() < 1e-6 * least);
                assert!((played - least).abs() < 1e-6 * least);
            }
        }
    }

    #[test]
    fn every_table_is_whole_and_sums_to_one() {
        let price = Market::korea().materials;
        for slot in [Honed::Weapon, Honed::Vambrace, Honed::Armour] {
            for level in 0..25 {
                let up = Upgrade::new(slot, level);
                assert_eq!(up.rate_bp % up.juice, 0);
                let best = up.best(&price);
                let ways = up.ways(0, &price);
                let mut least = f64::INFINITY;
                for way in &ways {
                    let p: f64 = way.step.outcomes.iter().map(|o| o.p).sum();
                    assert!((p - 1.0).abs() < 1e-12);
                    least = least.min(way.step.cost(&Stock::default(), &price));
                }
                assert!((least - best.gold(0)).abs() < 1e-6 * least);
            }
        }
    }

    /// worked out apart from this code (Python, from the client's materials) at the first Korean prices
    #[test]
    fn known_costs() {
        let price = [72.0, 11.0, 220.5, 398.0, 600.5, 0.0, 0.0];
        for (slot, level, gold) in [
            (Honed::Weapon, 24, 5_188_349.0),
            (Honed::Vambrace, 8, 184_594.0),
            (Honed::Vambrace, 22, 1_421_003.0),
            (Honed::Armour, 21, 899_426.0),
        ] {
            let found = Upgrade::new(slot, level).best(&price).gold(0);
            assert!((found - gold).abs() < 1.0, "{slot:?} {level}: {found}");
        }
    }
}
