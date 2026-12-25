//! Selection chests as owned stock, growth coins among them: each gives one of its options. A simple rule splits
//! them before anything is done (`splits`); when best to open one is not looked at.
use crate::system::{ACCESSORY_CORE, Amounts, HONED, Stock, TREASURE_CORE};

/// what one chest gives of a material when that is picked, 0 where it can't be; amounts may be fractions
pub type Chest = Amounts;

/// 20 growth coins 1 and 150 growth coins 2, at the coin shop's rates
pub const COIN_1: (f64, Chest) = (20.0, [6.0, 60.0, 1.0, 0.0, 0.0, 0.16, 20.0 / 375.0]);
pub const COIN_2: (f64, Chest) = (150.0, [0.0, 0.0, 0.0, 0.0, 0.0, 3.0, 1.0]);

/// by material, how many chests are opened for it
pub type Split = Amounts;

pub fn opened(own: &Stock, chest: &Chest, split: &Split) -> Stock {
    Stock(std::array::from_fn(|m| own.0[m] + chest[m] * split[m]))
}

/// What a use falls short of is filled with the option worth most gold a chest first; the rest goes to one core.
pub fn fill(
    count: f64,
    chest: &Chest,
    own: &Stock,
    used: &Amounts,
    market: &Amounts,
    rest: usize,
) -> Split {
    let mut split = Split::default();
    let mut left = count;
    let mut options: Vec<usize> = (0..HONED).filter(|m| chest[*m] > 0.0).collect();
    options.sort_by(|a, b| (chest[*b] * market[*b]).total_cmp(&(chest[*a] * market[*a])));
    for m in options {
        split[m] = ((used[m] - own.0[m]).max(0.0) / chest[m]).ceil().min(left);
        left -= split[m];
    }
    split[rest] += left;
    split
}

/// More of the same use, as much as the chests can fill: honing further, instead of leaving the rest to cores.
fn more(count: f64, chest: &Chest, own: &Stock, used: &Amounts) -> Amounts {
    let short = |by: f64| -> f64 {
        (0..HONED)
            .filter(|m| chest[*m] > 0.0)
            .map(|m| (by * used[m] - own.0[m]).max(0.0) / chest[m])
            .sum()
    };
    let (mut low, mut high) = (1.0, 1e4);
    for _ in 0..50 {
        let by = (low + high) / 2.0;
        *(if short(by) < count {
            &mut low
        } else {
            &mut high
        }) = by;
    }
    used.map(|x| x * low)
}

/// Splits worth planning by, given what the honing planned for a few needs uses: the best is that of the cheapest
/// plan. All for one option is among them, since a plan made without the chests avoids what it is short of.
pub fn splits(
    count: f64,
    chest: &Chest,
    own: &Stock,
    uses: &[Amounts],
    market: &Amounts,
) -> Vec<Split> {
    let one = |m: usize| std::array::from_fn(|k| if k == m { count } else { 0.0 });
    let mut all: Vec<Split> = (0..chest.len())
        .filter(|m| chest[*m] > 0.0)
        .map(one)
        .collect();
    let further = uses.iter().map(|used| more(count, chest, own, used));
    let uses: Vec<Amounts> = uses.iter().copied().chain(further).collect();
    for core in [ACCESSORY_CORE, TREASURE_CORE] {
        for used in &uses {
            let split = fill(count, chest, own, used, market, core);
            // nearly the same split is not planned twice
            let same = |x: &Split| (0..x.len()).all(|m| (x[m] - split[m]).abs() <= 0.02 * count);
            if !all.iter().any(same) {
                all.push(split);
            }
        }
    }
    all
}

/// Every split into so many equal parts.
pub fn every(count: f64, chest: &Chest, parts: usize) -> Vec<Split> {
    let mut all = vec![(Split::default(), parts)];
    let options: Vec<usize> = (0..chest.len()).filter(|m| chest[*m] > 0.0).collect();
    let (last, others) = options.split_last().unwrap();
    let one = count / parts as f64;
    for m in others {
        all = (all.iter())
            .flat_map(|(s, left)| {
                (0..=*left).map(move |n| {
                    let mut s = *s;
                    s[*m] = n as f64 * one;
                    (s, left - n)
                })
            })
            .collect();
    }
    (all.into_iter())
        .map(|(mut s, left)| {
            s[*last] = left as f64 * one;
            s
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::{ARMOUR_STONE, FUSION, Market, WEAPON_STONE};

    #[test]
    fn shortages_are_filled_by_worth() {
        let market = Market::korea().materials;
        let mut used = Amounts::default();
        (used[WEAPON_STONE], used[ARMOUR_STONE], used[FUSION]) = (120.0, 6000.0, 100.0);
        let mut own = Stock::default();
        own.0[ARMOUR_STONE] = 3000.0;
        let split = fill(200.0, &COIN_1.1, &own, &used, &market, ACCESSORY_CORE);
        // 50 for guardian stones, 20 for destruction, 100 for fusion, the rest cores
        assert_eq!(split, [20.0, 50.0, 100.0, 0.0, 0.0, 30.0, 0.0]);
        let scarce = fill(60.0, &COIN_1.1, &own, &used, &market, ACCESSORY_CORE);
        assert_eq!(scarce, [10.0, 50.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let further = more(300.0, &COIN_1.1, &own, &used);
        let split = fill(300.0, &COIN_1.1, &own, &further, &market, ACCESSORY_CORE);
        assert!(split[ACCESSORY_CORE] < 3.0 && split[FUSION] > 100.0);
        let all = every(200.0, &COIN_1.1, 4);
        assert_eq!(all.len(), 70);
        assert!(
            all.iter()
                .all(|s| (s.iter().sum::<f64>() - 200.0).abs() < 1e-9)
        );
    }
}
