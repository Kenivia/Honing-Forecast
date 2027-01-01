//! Skill gems: what it costs to wear better ones with those there are. The rules (user, 2027-01-01):
//! 1. The best that is owned is worn, and a worn gem never gets worse.
//! 2. Gold stays in gems: a better set costs what is bought less what is sold (5% fee), never less than nothing. Three
//!    tradable gems of a level are fused into the next, two of 11 into a 12. None is fused or bought to be sold: at some
//!    prices that pays, and would then pay for anything.
//! 3. A bound gem can only be worn, by the character that has it. A gem that it replaces is spare.
//! 4. Bound gems are bought only if the player wants that (`Items::buy_bound`), and always paid in full.
use crate::system::{Lots, Whole, cut, spent};

pub const SLOTS: usize = 11;
pub const LEVELS: usize = 12;
/// what a sold gem brings of its price
pub const SOLD: f64 = 0.95;
/// Most gems of a level that go into fusing: on paper a gem is cheapest made of hundreds of low ones, but nobody sells that
/// many.
const FUSED: usize = 33;
/// a price nobody pays
const NEVER: f64 = 1e9;

/// What gems cost by level, and what there is under that.
pub type Pool<'a> = (&'a [f64; LEVELS], &'a Whole);

/// Levels settled from the highest down to one.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// gems of the next level down that are still to be fused
    short: usize,
    /// gold for tradable gems bought less those sold, and gold for bound ones
    net: f64,
    bound: f64,
    /// the way before this level, how many of this level are fused and how many bound ones got
    from: usize,
    fused: usize,
    got: usize,
}

const START: [Way; 1] = [Way {
    short: 0,
    net: 0.0,
    bound: 0.0,
    from: 0,
    fused: 0,
    got: 0,
}];

fn of_level(gems: &[usize], level: usize) -> usize {
    gems.iter().filter(|x| **x == level).count()
}

/// of how many of the level below one is made
fn made_of(level: usize) -> usize {
    if level == LEVELS { 2 } else { 3 }
}

fn units(lots: &Lots) -> f64 {
    lots.iter().map(|lot| lot.0).sum()
}

/// tradable ones of a level there are, worn or not
fn tradable(whole: &Whole, old: &[usize], level: usize) -> usize {
    whole.gems[level - 1] + of_level(old, level) - whole.worn_bound[level - 1]
}

/// every way to have so many of a level worn in the end, after each way for the levels above; none that is worse than another
fn down((prices, whole): Pool, old: &[usize], level: usize, worn: usize, ways: &[Way]) -> Vec<Way> {
    let i = level - 1;
    let (price, own) = (prices[i], tradable(whole, old, level));
    let (bound, listed) = (&whole.bound[i], &whole.listed[i]);
    let (offers, listings) = (units(bound), units(listed));
    // against the cheapest listing
    let sale = SOLD * listed.iter().fold(price, |low, lot| low.min(lot.1));
    let worn = worn - worn.min(whole.worn_bound[i]);
    let of = made_of(level);
    let mut next = vec![];
    for (from, way) in ways.iter().enumerate() {
        for got in 0..=worn.min(offers as usize) {
            let need = worn - got + way.short;
            let bound = way.bound + spent(NEVER, bound, offers, got as f64);
            let used = need.min(own);
            let most = if level > 1 {
                (need - used).min(FUSED / of)
            } else {
                0
            };
            next.extend((0..=most).map(|fused| {
                let bought = (need - used - fused) as f64;
                Way {
                    short: of * fused,
                    net: way.net + spent(price, listed, listings, bought)
                        - (own - used) as f64 * sale,
                    bound,
                    from,
                    fused,
                    got,
                }
            }));
        }
    }
    // Lower gems can still be bought, or sold for as much as `rest`. A way that costs more as it is and no less with all of them
    // sold is never the better one.
    let sell = |l: usize| {
        let low = whole.listed[l - 1]
            .iter()
            .fold(prices[l - 1], |low, lot| low.min(lot.1));
        tradable(whole, old, l) as f64 * SOLD * low
    };
    let rest: f64 = (1..level).map(sell).sum();
    let all = |w: &Way| w.net + w.bound;
    next.sort_by(|a, b| (a.short.cmp(&b.short)).then(all(a).total_cmp(&all(b))));
    let mut last = (usize::MAX, 0.0);
    next.retain(|w| {
        let sold = (w.net - rest).max(0.0) + w.bound;
        let better = w.short != last.0 || sold < last.1 - 1e-9;
        if better {
            last = (w.short, sold);
        }
        better
    });
    next
}

/// The cheapest way and its gold; of those alike, what leaves the most to be sold.
fn cheapest(ways: &[Way]) -> (usize, f64) {
    let gold = |w: &Way| w.net.max(0.0) + w.bound;
    let all = ways.iter().enumerate();
    let (i, w) = all
        .min_by(|a, b| (gold(a.1).total_cmp(&gold(b.1))).then(a.1.net.total_cmp(&b.1.net)))
        .unwrap();
    (i, gold(w))
}

/// every set that can be worn, gem by gem none lower than those worn now, and what it costs at least
pub fn sets(pool: Pool, old: &[usize], each: &mut impl FnMut(Vec<usize>, f64)) {
    fn at(
        pool: Pool,
        old: &[usize],
        level: usize,
        new: &mut Vec<usize>,
        ways: &[Way],
        each: &mut impl FnMut(Vec<usize>, f64),
    ) {
        if level == 0 {
            let all = std::iter::repeat_n(0, old.len() - new.len());
            return each(
                all.chain(new.iter().rev().copied()).collect(),
                cheapest(ways).1,
            );
        }
        let least = old
            .iter()
            .filter(|l| **l >= level)
            .count()
            .saturating_sub(new.len());
        for worn in least..=old.len() - new.len() {
            let ways = down(pool, old, level, worn, ways);
            new.extend(std::iter::repeat_n(level, worn));
            at(pool, old, level - 1, new, &ways, each);
            new.truncate(new.len() - worn);
        }
    }
    at(pool, old, LEVELS, &mut vec![], &START, each)
}

/// what wearing these instead costs at least
pub fn cost(pool: Pool, old: &[usize], new: &[usize]) -> f64 {
    let next = |ways: Vec<Way>, l| down(pool, old, l, of_level(new, l), &ways);
    cheapest(&(1..=LEVELS).rev().fold(START.to_vec(), next)).1
}

/// The same, done: what is left of the pool.
pub fn change(prices: &[f64; LEVELS], whole: &mut Whole, old: &[usize], new: &[usize]) -> f64 {
    let mut all = vec![START.to_vec()];
    for l in (1..=LEVELS).rev() {
        let next = down(
            (prices, whole),
            old,
            l,
            of_level(new, l),
            all.last().unwrap(),
        );
        all.push(next);
    }
    let (mut at, gold) = cheapest(all.last().unwrap());
    let mut bought = 0.0;
    for l in 1..=LEVELS {
        let way = all[LEVELS + 1 - l][at];
        let before = all[LEVELS - l][way.from];
        let (i, own) = (l - 1, tradable(whole, old, l));
        let kept = whole.worn_bound[i].min(of_level(new, l));
        let need = of_level(new, l) - kept - way.got + before.short - way.fused;
        let used = need.min(own);
        let listed = &mut whole.listed[i];
        let left = units(listed) - (need - used) as f64;
        bought += spent(prices[i], listed, units(listed), (need - used) as f64);
        cut(listed, left.max(0.0));
        let left = units(&whole.bound[i]) - way.got as f64;
        cut(&mut whole.bound[i], left);
        whole.gems[i] = own - used;
        whole.worn_bound[i] = kept + way.got;
        at = way.from;
    }
    // no more are sold than that takes, the lowest first
    for (i, spare) in whole.gems.iter_mut().enumerate() {
        let sale = SOLD * (whole.listed[i].iter()).fold(prices[i], |low, lot| low.min(lot.1));
        let sold = ((bought / sale - 1e-9).ceil().max(0.0) as usize).min(*spare);
        *spare -= sold;
        bought -= sold as f64 * sale;
    }
    gold
}

/// The best of what is owned put on, levels ascending: nothing is lost by that.
pub fn wear_best(whole: &mut Whole, old: &[usize]) -> Vec<usize> {
    let mut new = vec![];
    let mut bound = [0; LEVELS];
    for l in (1..=LEVELS).rev() {
        let i = l - 1;
        let own = tradable(whole, old, l);
        let free: f64 = whole.bound[i]
            .iter()
            .filter(|lot| lot.1 == 0.0)
            .map(|lot| lot.0)
            .sum();
        let mine = whole.worn_bound[i] + free as usize;
        // bound ones first, they are good for nothing else
        bound[i] = mine.min(old.len() - new.len());
        new.extend(std::iter::repeat_n(l, bound[i]));
        let worn = own.min(old.len() - new.len());
        new.extend(std::iter::repeat_n(l, worn));
        whole.gems[i] = own - worn;
        whole.bound[i].retain(|lot| lot.1 > 0.0);
    }
    whole.worn_bound = bound;
    new.resize(old.len(), 0);
    new.reverse();
    new
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Market;
    use rand::{Rng, SeedableRng, rngs::StdRng};
    use rayon::prelude::*;

    /// Two gems of levels to 4, some bound, with others owned, listed and offered: against every number fused and got
    #[test]
    fn the_least_there_is() {
        (0..96).into_par_iter().for_each(|case| {
            let rng = &mut StdRng::seed_from_u64(case);
            let mut prices = Market::korea().gems;
            let mut whole = Whole::default();
            let mut old = [rng.random_range(1..=4), rng.random_range(1..=4)];
            old.sort();
            let mut price = 100.0;
            for l in 0..4 {
                prices[l] = price;
                // of the lowest it never pays to buy more than `FUSED`
                price *= rng.random_range(2.0..[2.9, 4.5][(l > 0) as usize]);
                whole.gems[l] = rng.random_range(0..4);
                whole.listed[l] = vec![(rng.random_range(0..3) as f64, 0.9 * prices[l])];
                whole.worn_bound[l] = rng.random_range(0..=of_level(&old, l + 1));
                let offer = (
                    rng.random_range(0..3) as f64,
                    prices[l] * rng.random_range(0.1..1.2),
                );
                whole.bound[l] = vec![offer, (rng.random_range(0..2) as f64, 0.0)];
            }
            let own: Vec<usize> = (1..=4).map(|l| tradable(&whole, &old, l)).collect();
            let of = |lots: &Lots, n: usize, price: f64| -> f64 {
                // the cheapest units one by one
                let mut all: Vec<f64> = (lots.iter())
                    .flat_map(|lot| vec![lot.1; lot.0 as usize])
                    .collect();
                all.sort_by(f64::total_cmp);
                all.resize(all.len().max(n), price);
                all[..n].iter().sum()
            };
            for (a, b) in (old[0]..=4).flat_map(|a| (a.max(old[1])..=4).map(move |b| (a, b))) {
                let new = [a, b];
                let mut best = f64::INFINITY;
                for k in 0..12usize.pow(3) * 3usize.pow(4) {
                    let fused = [0, k % 12, k / 12 % 12, k / 144 % 12, 0];
                    let got: Vec<usize> = (0..4).map(|l| k / 1728 / 3usize.pow(l) % 3).collect();
                    let (mut bought, mut left, mut bound) = ([0.0; 4], [0.0; 4], 0.0);
                    let fine = (0..4).all(|l| {
                        let worn = of_level(&new, l + 1);
                        let mine = whole.worn_bound[l].min(worn) + got[l];
                        bound += of(&whole.bound[l], got[l], f64::INFINITY);
                        let need =
                            worn as i64 - mine as i64 + 3 * fused[l + 1] as i64 - fused[l] as i64;
                        let used = need.min(own[l] as i64).max(0);
                        bought[l] = of(&whole.listed[l], (need - used).max(0) as usize, prices[l]);
                        left[l] = (own[l] as i64 - used) as f64 * SOLD * 0.9 * prices[l];
                        // none is made to be sold
                        let sold = need < own[l] as i64;
                        mine <= worn && need >= 0 && !(sold && fused[l] > 0)
                    });
                    if !fine || bound >= f64::INFINITY {
                        continue;
                    }
                    let net = bought.iter().sum::<f64>() - left.iter().sum::<f64>();
                    best = best.min(net.max(0.0) + bound);
                }
                let found = cost((&prices, &whole), &old, &new);
                assert!(
                    (found - best).abs() < 1e-6,
                    "{case} {old:?} {new:?}: {found} {best}"
                );
                assert!(found >= 0.0 && (new != old || found == 0.0));
                // done one after the other it is never cheaper
                let mut half = [old[0], new[1]];
                half.sort();
                let mut left = whole.clone();
                let one = change(&prices, &mut left, &old, &half);
                let two = change(&prices, &mut left, &half, &new);
                assert!(
                    one + two > found - 1e-6,
                    "{case} {old:?} {new:?}: {one} {two} {found}"
                );
                assert!((0..4).all(|l| left.worn_bound[l] <= of_level(&new, l + 1)));
            }
        });
    }

    #[test]
    fn by_hand() {
        // a level costs a little less than fusing it of three bought ones
        let prices: [f64; LEVELS] = std::array::from_fn(|i| 100.0 * 2.9f64.powi(i as i32));
        let (none, nine, ten) = (Whole::default(), prices[8], prices[9]);
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6 * ten, "{a} {b}");
        let cost = |whole: &Whole, old: [usize; 2], new: [usize; 2]| {
            super::cost((&prices, whole), &old, &new)
        };
        // one of level 11 is 2.9 less 0.95 for the old one, two to fuse with it are 2
        near(cost(&none, [10, 10], [10, 11]), 1.95 * ten);
        near(cost(&none, [11, 11], [11, 12]), prices[10]);
        // a bound one got for 50k: what it replaces is there to be sold for a level 10
        let mut whole = Whole::default();
        whole.bound[8] = vec![(2.0, 5e4)];
        near(cost(&whole, [8, 9], [9, 9]), 5e4);
        near(
            cost(&whole, [9, 9], [9, 10]),
            5e4 + (2.9 - 2.0 * SOLD) * nine,
        );
        // or with another to be fused
        whole.gems[8] = 1;
        near(cost(&whole, [9, 9], [9, 10]), 5e4);
        // one that is owned is free, and none is sold for a bound one
        near(cost(&whole, [8, 8], [8, 9]), 0.0);
        whole.gems[8] = 0;
        whole.gems[6] = 1;
        near(cost(&whole, [7, 7], [9, 9]), 1e5);
        // bound ones worn are neither sold nor fused
        let worn = Whole {
            worn_bound: std::array::from_fn(|i| 2 * (i == 9) as usize),
            ..Whole::default()
        };
        near(cost(&worn, [10, 10], [10, 11]), 2.9 * ten);
    }

    #[test]
    fn the_best_is_worn() {
        let mut whole = Whole::default();
        (whole.gems[8], whole.gems[9], whole.worn_bound[7]) = (2, 1, 1);
        whole.bound[8] = vec![(3.0, 7e4), (1.0, 0.0)];
        assert_eq!(wear_best(&mut whole, &[7, 8, 8]), [9, 9, 10]);
        // one of the two 9s worn is bound, so one is left; the offers stay
        assert_eq!(
            (whole.gems[6], whole.gems[7], whole.gems[8], whole.gems[9]),
            (1, 1, 1, 0)
        );
        assert_eq!((whole.worn_bound[7], whole.worn_bound[8]), (0, 1));
        assert_eq!(whole.bound[8], [(3.0, 7e4)]);
    }
}
