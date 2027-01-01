//! What gold buys outright: skill gems and relic books. Both are sure gain for sure cost. A gem is sold (5% fee)
//! when a better one is bought, a jump of several levels being one purchase. The frontier is exact: gems change
//! only the base attack and the gem sum and books only multiply, so without the orb ln CP gained is the one's
//! plus the other's, and the orb keeps that order.
use crate::character::Character;
use crate::cp::Part;
use crate::parts;
use crate::system::{Amounts, Lots, Market, Outcome, Step, spent};
use crate::tables::TABLES;

pub const GEM_SLOTS: usize = 11;
/// what a sold gem brings of its price
pub const SOLD: f64 = 0.95;

/// one thing bought: a gem over another (from 0 for an empty slot), or books up to a relic step
#[derive(Clone, Debug)]
pub struct Purchase {
    pub what: What,
    pub from: usize,
    pub to: usize,
    pub step: Step,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Gem(usize),
    Books(String),
}

/// a set on the frontier: the gems worn after it (levels ascending) and each engraving's step
#[derive(Clone, Debug)]
pub struct Plan {
    pub gold: f64,
    /// ln CP gained
    pub gain: f64,
    pub part: Part,
    pub gems: Vec<usize>,
    pub books: Vec<usize>,
}

pub fn worn(c: &Character) -> Vec<usize> {
    let mut levels: Vec<usize> = (c.damage_gems.iter().chain(&c.cooldown_gems))
        .copied()
        .collect();
    levels.resize(levels.len().max(GEM_SLOTS), 0);
    levels.sort();
    levels
}

pub fn gem(level: usize) -> Part {
    match level {
        0 => Part::default(),
        _ => parts::gem(level),
    }
}

fn gem_price(market: &Market, level: usize) -> f64 {
    match level {
        0 => 0.0,
        _ => market.gems[level - 1],
    }
}

fn buy(what: What, from: usize, to: usize, gold: f64, part: Part) -> Purchase {
    let outcome = Outcome {
        p: 1.0,
        gold,
        used: Amounts::default(),
    };
    Purchase {
        what,
        from,
        to,
        step: Step {
            part,
            outcomes: vec![outcome],
        },
    }
}

/// Every single purchase open to a character. Those of one gem slot or one engraving exclude each other.
pub fn options(c: &Character, market: &Market) -> Vec<Purchase> {
    let mut all = vec![];
    for (slot, &from) in worn(c).iter().enumerate() {
        for to in from + 1..=12 {
            let gold = gem_price(market, to) - SOLD * gem_price(market, from);
            all.push(buy(What::Gem(slot), from, to, gold, gem(to) - gem(from)));
        }
    }
    for (name, slot, step) in &c.engravings {
        let Some(price) = market.books.get(name) else {
            continue;
        };
        let at = |s| parts::engraving(c.role(), name, s, *slot);
        for to in step + 1..=4 {
            let gold = 5.0 * (to - step) as f64 * price;
            let what = What::Books(name.clone());
            all.push(buy(what, *step, to, gold, at(to) - at(*step)));
        }
    }
    all
}

/// Raises engraving slots for so many manuals, to the most CP. Manuals are good for nothing else and can't be bought, so
/// this comes before any plan. Silver isn't counted.
pub fn raise_slots(c: &mut Character, manuals: usize) {
    let costs = TABLES.engraving_slots.cost_to_level_1_to_7.manuals;
    let mut sets = vec![(0.0, 0.0, vec![])];
    for (name, slot, step) in &c.engravings {
        let at = |s| parts::engraving(c.role(), name, *step, s).log;
        let next = sets
            .iter()
            .flat_map(|(used, gain, to): &(f64, f64, Vec<_>)| {
                (*slot..=7).map(move |s| {
                    let more = costs[*slot..s].iter().sum::<usize>() as f64;
                    (
                        used + more,
                        gain + at(s) - at(*slot),
                        [&to[..], &[s]].concat(),
                    )
                })
            });
        sets = pareto(next.filter(|x| x.0 <= manuals as f64).collect());
    }
    let to = sets.pop().unwrap().2;
    c.engrave(|e| (e.iter_mut().zip(to)).for_each(|(e, s)| e.1 = s));
}

/// (gold, gain, which) by rising gold, only those that gain more than every cheaper one
fn pareto<T>(mut points: Vec<(f64, f64, T)>) -> Vec<(f64, f64, T)> {
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
    let mut most = f64::NEG_INFINITY;
    points.retain(|p| {
        let better = p.1 > most + 1e-12;
        most = most.max(p.1);
        better
    });
    points
}

/// most gems of a level that go into fusing
const FUSED: usize = 33;

/// Least gold for a number of gems of a level to fuse, with those below it as they are to be worn: 0 to `FUSED`.
type Supply = [f64; FUSED + 1];

fn of_level(gems: &[usize], level: usize) -> usize {
    gems.iter().filter(|x| **x == level).count()
}

/// with so many of the next level worn in the end, each of them owned, bought or fused
fn next_level(market: &Market, old: &[usize], level: usize, worn: usize, below: &Supply) -> Supply {
    let (own, price) = (&market.items, gem_price(market, level));
    let ([bound, loose], had) = (own.gems[level - 1], of_level(old, level));
    let (bound, had) = if own.bound {
        (bound + had, 0)
    } else {
        (bound, had)
    };
    let worn = worn.saturating_sub(bound);
    let listed = &own.listed[level - 1];
    let units = listed.iter().map(|lot| lot.0).sum();
    // against the cheapest listing
    let low = listed.iter().fold(price, |low, lot| low.min(lot.1));
    // what is worn now and not in the end is sold, and what is used and not worn now could have been
    let get: Vec<f64> = (0..=worn + FUSED)
        .map(|n| {
            let used = n.min(had + loose);
            let sold = (had as f64 - used as f64) * SOLD * low;
            spent(price, listed, units, (n - used) as f64) - sold
        })
        .collect();
    // of how many of the level below one is made
    let of = if level == 12 { 2 } else { 3 };
    let most = if own.fuse && level > 1 { FUSED / of } else { 0 };
    std::array::from_fn(|more| {
        // those owned go first: fusing in their place would be trade, not an upgrade
        let made = 0..=most.min((worn + more).saturating_sub(had + loose));
        let gold = made.map(|n| get[worn + more - n] + below[of * n]);
        gold.fold(f64::INFINITY, f64::min)
    })
}

const NOTHING: Supply = [0.0; FUSED + 1];

/// every set of gems reachable, gem by gem none lower than those worn, and what it costs
fn gem_sets(
    (market, old): (&Market, &[usize]),
    below: &Supply,
    new: &mut Vec<usize>,
    level: usize,
    each: &mut impl FnMut(&[usize], f64),
) {
    let most = old.iter().filter(|l| **l <= level).count() - new.len();
    for worn in if level == 12 { most } else { 0 }..=most {
        let supply = next_level(market, old, level, worn, below);
        new.extend(std::iter::repeat_n(level, worn));
        match level {
            12 => each(new, supply[0]),
            _ => gem_sets((market, old), &supply, new, level + 1, each),
        }
        new.truncate(new.len() - worn);
    }
}

/// What turning the worn gems into these costs at least. A worn one that an owned one of its level could stand in for is as
/// good as sold already.
pub fn gems_cost(market: &Market, old: &[usize], new: &[usize]) -> f64 {
    let all = |new: &[usize]| {
        let next = |below: Supply, l| next_level(market, old, l, of_level(new, l), &below);
        (1..=12).fold(NOTHING, next)[0]
    };
    all(new) - all(old)
}

/// gold for so many books of an engraving
fn books_cost(market: &Market, name: &str, count: usize) -> f64 {
    let price = market.books.get(name).copied().unwrap_or(f64::INFINITY);
    let own: &Lots = market.items.books.get(name).unwrap_or(const { &vec![] });
    let units: f64 = own.iter().map(|lot| lot.0).sum();
    match count as f64 {
        n if n <= units || price.is_finite() => spent(price.min(1e12), own, units, n),
        _ => f64::INFINITY,
    }
}

/// The cheapest sets for every ln CP gained, by rising gold; the first buys nothing.
pub fn frontier(c: &Character, market: &Market) -> Vec<Plan> {
    let (total, orb, old) = (c.total(), c.orb(), worn(c));
    // the orb is added on top of the product, so sets are compared by the product and only then turned into CP
    let ln = |p: Part| p.cp(0.0).ln();
    let product = total.cp(0.0);
    let bare = total - c.gems();

    let mut gems = vec![];
    // empty slots stay so or are filled at level 1 or over
    let empty = of_level(&old, 0);
    for none in 0..=empty {
        let new = &mut vec![0; none];
        gem_sets((market, &old), &NOTHING, new, 1, &mut |new, gold| {
            let part = bare + new.iter().map(|l| gem(*l)).sum();
            gems.push((gold, ln(part) - ln(total), new.to_vec()));
        });
    }
    let kept = gems.iter().find(|g| g.2 == old).unwrap().0;
    gems.iter_mut().for_each(|g| g.0 -= kept);

    let mut books = vec![(0.0, 0.0, vec![])];
    for (name, slot, step) in &c.engravings {
        let at = |s| parts::engraving(c.role(), name, s, *slot);
        let choices: Vec<_> = (*step..=4)
            .map(|to| {
                let gain = at(to).log - at(*step).log;
                (books_cost(market, name, 5 * (to - step)), gain, to)
            })
            .filter(|x| x.0.is_finite())
            .collect();
        let joined = books
            .iter()
            .flat_map(|(gold, gain, steps): &(_, _, Vec<_>)| {
                choices.iter().map(move |(more, up, to)| {
                    let mut steps = steps.clone();
                    steps.push(*to);
                    (gold + more, gain + up, steps)
                })
            });
        books = pareto(joined.collect());
    }

    let gems = pareto(gems);
    let pairs = (gems.iter().enumerate()).flat_map(|(i, g)| {
        let books = books.iter().enumerate();
        books.map(move |(j, b)| (g.0 + b.0, g.1 + b.1, (i, j)))
    });
    (pareto(pairs.collect()).into_iter())
        .map(|(gold, gain, (i, j))| Plan {
            gold,
            gain: ((product * gain.exp() + orb) / (product + orb)).ln(),
            part: gems[i].2.iter().map(|l| gem(*l)).sum::<Part>() - c.gems()
                + Part {
                    log: books[j].1,
                    ..Part::default()
                },
            gems: gems[i].2.clone(),
            books: books[j].2.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::Role;

    fn characters() -> Vec<Character> {
        Character::read(include_str!(concat!(
            env!("HF_ROOT"),
            "/research/combat-power-gate/data/characters.json"
        )))
    }

    #[test]
    fn a_jump_and_a_book_by_hand() {
        let market = Market::korea();
        for role in [Role::Dps, Role::Support] {
            let c = characters()
                .into_iter()
                .find(|c| {
                    c.role() == role
                        && worn(c).iter().any(|l| (1..=10).contains(l))
                        && c.engravings
                            .iter()
                            .any(|e| e.2 < 4 && market.books.contains_key(&e.0))
                })
                .unwrap();
            let all = options(&c, &market);
            let jump = (all.iter())
                .find(|p| matches!(p.what, What::Gem(_)) && p.from > 0 && p.to == p.from + 2)
                .unwrap();
            let gold = market.gems[jump.to - 1] - 0.95 * market.gems[jump.from - 1];
            assert_eq!(jump.step.outcomes[0].gold, gold);
            let book = (all.iter())
                .find(|p| matches!(p.what, What::Books(_)) && p.to == p.from + 1)
                .unwrap();
            let What::Books(name) = &book.what else {
                unreachable!()
            };
            assert_eq!(book.step.outcomes[0].gold, 5.0 * market.books[name]);

            // the gain against CP computed with the gem swapped by hand
            let mut d = c.clone();
            let swap = |g: &mut Vec<usize>| match g.iter().position(|l| *l == jump.from) {
                Some(i) => {
                    g[i] = jump.to;
                    true
                }
                None => false,
            };
            if !swap(&mut d.damage_gems) {
                assert!(swap(&mut d.cooldown_gems));
            }
            // `total` of the changed character would take the gain back as unexplained attack
            let by_hand = (c.total() - c.gems() + d.gems()).cp(c.orb());
            let through = (c.total() + jump.step.part).cp(c.orb());
            assert!((by_hand / through - 1.0).abs() < 1e-9);
            println!(
                "{role:?} gem {}->{}: {gold} gold, +{:.4}% CP; book {name}: +{:.4}%",
                jump.from,
                jump.to,
                (through / c.total().cp(c.orb()) - 1.0) * 100.0,
                ((c.total() + book.step.part).cp(c.orb()) / c.total().cp(c.orb()) - 1.0) * 100.0
            );
        }
    }

    /// Two worn gems of levels to 4 with others owned and listed, against every way of buying and fusing
    #[test]
    fn gems_cost_the_least() {
        use rand::{Rng, SeedableRng, rngs::StdRng};
        let rng = &mut StdRng::seed_from_u64(1);
        const MOST: usize = 9;
        let place = |n: &[usize; 4]| n.iter().fold(0, |x, k| x * (MOST + 1) + k);
        for case in 0..60 {
            let mut m = Market::korea();
            // steeper, and fusing to sell would pay
            let mut price = 100.0;
            for l in 0..4 {
                m.gems[l] = price;
                price *= rng.random_range(2.2..2.95);
                m.items.gems[l] = [rng.random_range(0..2), rng.random_range(0..4)];
                let listed = (rng.random_range(0..3) as f64, m.gems[l] * 0.97);
                m.items.listed[l] = vec![listed];
            }
            m.items.fuse = case % 4 > 0;
            m.items.bound = case % 3 == 0;
            let mut old = [rng.random_range(1..=4), rng.random_range(1..=4)];
            old.sort();
            let had = |l: usize| of_level(&old, l + 1);
            let own = m.items.clone();
            let bound = |l: usize| own.gems[l][0] + own.bound as usize * had(l);
            let worn = |l: usize| (1 - own.bound as usize) * had(l);
            let sold: [usize; 4] = std::array::from_fn(|l| own.gems[l][1] + worn(l));
            // cheapest gold spent to hold so many of each level, by rounds until nothing changes
            let mut least = vec![f64::INFINITY; (MOST + 1).pow(4) * 27];
            let (mut now, start) = (vec![(sold, [0; 3])], [0; 3]);
            let at =
                |n: &[usize; 4], b: &[usize; 3]| place(n) * 27 + b.iter().fold(0, |x, k| x * 3 + k);
            least[at(&sold, &start)] = 0.0;
            while let Some((n, b)) = now.pop() {
                let gold = least[at(&n, &b)];
                for l in 0..4 {
                    // listings bought of levels 2 to 4; those of level 1 are left out of both
                    let mut go = |n: [usize; 4], b: [usize; 3], gold: f64| {
                        let k = at(&n, &b);
                        if gold < least[k] - 1e-9 {
                            least[k] = gold;
                            now.push((n, b));
                        }
                    };
                    if n[l] < MOST {
                        let mut to = n;
                        to[l] += 1;
                        go(to, b, gold + m.gems[l]);
                        if l > 0 && b[l - 1] < own.listed[l][0].0 as usize {
                            let mut b = b;
                            b[l - 1] += 1;
                            go(to, b, gold + 0.97 * m.gems[l]);
                        }
                        if own.fuse && l > 0 && n[l - 1] >= 3 {
                            to[l - 1] -= 3;
                            go(to, b, gold);
                        }
                    }
                }
            }
            m.items.listed[0] = vec![];
            // the first one is what is worn
            let mut stay = None;
            for (a, b) in (old[0]..=4).flat_map(|a| (a.max(old[1])..=4).map(move |b| (a, b))) {
                let new = [a, b];
                let mut best = f64::INFINITY;
                for (k, gold) in least.iter().enumerate().filter(|x| x.1.is_finite()) {
                    let n: [usize; 4] =
                        std::array::from_fn(|l| k / 27 / (MOST + 1).pow(3 - l as u32) % (MOST + 1));
                    let need = |l: usize| of_level(&new, l + 1).saturating_sub(bound(l));
                    if (0..4).any(|l| n[l] < need(l)) {
                        continue;
                    }
                    // what was owned is sold if it is left, but for the loose ones, which are as good as sold
                    let left = |l: usize| (n[l] - need(l)).min(sold[l]) as f64;
                    let low = |l: usize| m.gems[l] * if l > 0 { 0.97 } else { 1.0 };
                    let back = (0..4).map(|l| (left(l) - own.gems[l][1] as f64) * SOLD * low(l));
                    best = best.min(gold - back.sum::<f64>());
                }
                let kept = *stay.get_or_insert(best);
                let best = best - kept;
                let found = gems_cost(&m, &old, &new);
                assert!(
                    (found - best).abs() < 1e-6,
                    "{case} {old:?} {new:?}: {found} {best}"
                );
            }
        }
    }

    #[test]
    fn slots_raised_to_the_most() {
        let costs = TABLES.engraving_slots.cost_to_level_1_to_7.manuals;
        for c in characters().iter().step_by(40) {
            for manuals in [0, 100, 300, 1000, 9000] {
                let mut best = c.total().cp(c.orb());
                for k in 0..8usize.pow(5) {
                    let to: Vec<usize> = (0..5).map(|i| k / 8usize.pow(i) % 8).collect();
                    let worn = || c.engravings.iter().zip(&to);
                    let used = |(e, s): (&(String, usize, usize), &usize)| -> usize {
                        costs[e.1..*s].iter().sum()
                    };
                    if worn().any(|(e, s)| *s < e.1) || worn().map(used).sum::<usize>() > manuals {
                        continue;
                    }
                    let at = |(e, s): (&(String, usize, usize), &usize)| {
                        parts::engraving(c.role(), &e.0, e.2, *s)
                            - parts::engraving(c.role(), &e.0, e.2, e.1)
                    };
                    best = best.max((c.total() + worn().map(at).sum()).cp(c.orb()));
                }
                let mut raised = c.clone();
                raise_slots(&mut raised, manuals);
                let off = raised.cp / best - 1.0;
                assert!(off.abs() < 1e-9, "{} {manuals}: {off}", c.cp);
            }
        }
    }

    #[test]
    fn gems_fused_by_hand() {
        let mut m = Market::korea();
        let p = m.gems;
        let (ten, eleven) = (p[9], p[10]);
        let old = [10, 10, 11];
        let sold = |x: f64| SOLD * x;
        assert_eq!(gems_cost(&m, &old, &[10, 11, 11]), eleven - sold(ten));
        m.items.fuse = true;
        // two bought for one worn, then a third of level 11 for the other
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-3, "{a} {b}");
        near(
            gems_cost(&m, &old, &[10, 11, 11]),
            (eleven - sold(ten)).min(2.0 * ten),
        );
        near(gems_cost(&m, &old, &[10, 10, 12]), eleven.min(3.0 * ten));
        m.items.gems[9] = [0, 2];
        near(gems_cost(&m, &old, &[10, 11, 11]), sold(2.0 * ten));
        m.items.bound = true;
        near(
            gems_cost(&m, &old, &[10, 11, 11]),
            eleven.min(ten + sold(2.0 * ten)),
        );
        m.items.listed[9] = vec![(1.0, 0.8 * ten)];
        m.items.gems[9] = [0, 1];
        near(
            gems_cost(&m, &old, &[10, 11, 11]),
            (0.95 * 0.8 + 0.8 + 1.0) * ten,
        );
        m.items.listed[9].clear();
        m.items.gems[9] = [1, 0];
        near(
            gems_cost(&m, &old, &[10, 10, 12]),
            2.0 * eleven.min(3.0 * ten),
        );
    }

    /// 3 gems of high levels and all books, every combination through `Part`
    #[test]
    fn frontier_matches_brute_force() {
        let market = Market::korea();
        for role in [Role::Dps, Role::Support] {
            let mut c = characters()
                .into_iter()
                .find(|c| c.role() == role && c.engravings.iter().filter(|e| e.2 < 3).count() >= 2)
                .unwrap();
            c.damage_gems = vec![10; 8];
            c.damage_gems.extend([8, 9, 9]);
            c.cooldown_gems = vec![];
            c.engravings
                .iter_mut()
                .skip(3)
                .for_each(|e| e.2 = e.2.max(2));
            let (total, orb) = (c.total(), c.orb());
            let old = worn(&c);
            // every slot's own target, every engraving's own step
            let mut all: Vec<(f64, Part)> = vec![(0.0, total)];
            for (i, &from) in old.iter().enumerate() {
                let mut next = vec![];
                for (gold, part) in &all {
                    for to in from..=12 {
                        let cost = if to == from {
                            0.0
                        } else {
                            gem_price(&market, to) - 0.95 * gem_price(&market, from)
                        };
                        next.push((gold + cost, *part + gem(to) - gem(from)));
                    }
                }
                all = next;
                // keep the brute force small: the 8 gems at 10 stay
                if i == 2 {
                    break;
                }
            }
            for (name, slot, step) in &c.engravings {
                let at = |s| parts::engraving(c.role(), name, s, *slot);
                let price = market.books[name];
                all = (all.iter())
                    .flat_map(|(gold, part)| {
                        (*step..=4).map(move |to| {
                            let cost = 5.0 * (to - step) as f64 * price;
                            (gold + cost, *part + at(to) - at(*step))
                        })
                    })
                    .collect();
            }
            let base = total.cp(orb).ln();
            let brute = pareto(
                all.iter()
                    .map(|(g, p)| (*g, p.cp(orb).ln() - base, ()))
                    .collect(),
            );
            // the frontier also raises the gems left alone above, so it is never dearer; where it keeps them
            // it is the same
            let front = frontier(&c, &market);
            let kept: Vec<usize> = old[3..].to_vec();
            let mut same = 0;
            for b in &brute {
                let f = front.iter().find(|f| f.gain >= b.1 - 1e-9).unwrap();
                assert!(f.gold <= b.0 + 1e-6);
                same += ((f.gold - b.0).abs() < 1e-6) as usize;
            }
            for f in front.iter().filter(|f| f.gems.ends_with(&kept)) {
                let b = brute.iter().find(|b| b.1 >= f.gain - 1e-9).unwrap();
                assert!((b.0 - f.gold).abs() < 1e-6, "{} {}", b.0, f.gold);
            }
            println!(
                "{role:?}: brute {} points ({same} same gold), frontier {}",
                brute.len(),
                front.len()
            );
        }
    }
}
