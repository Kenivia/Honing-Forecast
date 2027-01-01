//! What gold buys outright: skill gems and relic books. Both are sure gain for sure cost. A gem is sold (5% fee)
//! when a better one is bought, a jump of several levels being one purchase. The frontier is exact: gems change
//! only the base attack and the gem sum and books only multiply, so without the orb ln CP gained is the one's
//! plus the other's, and the orb keeps that order.
use crate::character::Character;
use crate::cp::Part;
use crate::parts;
use crate::skill_gems::{self, SOLD};
use crate::system::{Amounts, Lots, Market, Outcome, Step, spent};
use crate::tables::TABLES;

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
    levels.resize(levels.len().max(skill_gems::SLOTS), 0);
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

/// gold for so many books of an engraving at the market's price, if it is on it, and with these under that
pub fn books_cost(price: Option<&f64>, lots: &Lots, count: usize) -> f64 {
    let (units, n): (f64, f64) = (lots.iter().map(|lot| lot.0).sum(), count as f64);
    match price {
        Some(price) => spent(*price, lots, units, n),
        None if n <= units => spent(1e9, lots, units, n),
        None => f64::INFINITY,
    }
}

/// The cheapest sets for every ln CP gained, by rising gold; the first costs nothing.
pub fn frontier(c: &Character, market: &Market) -> Vec<Plan> {
    let (total, orb, old) = (c.total(), c.orb(), worn(c));
    // the orb is added on top of the product, so sets are compared by the product and only then turned into CP
    let ln = |p: Part| p.cp(0.0).ln();
    let product = total.cp(0.0);
    let bare = total - c.gems();

    let mut gems = vec![];
    skill_gems::sets((&market.gems, &market.whole), &old, &mut |new, gold| {
        let part = bare + new.iter().map(|l| gem(*l)).sum();
        gems.push((gold, ln(part) - ln(total), new));
    });

    let mut books = vec![(0.0, 0.0, vec![])];
    for (name, slot, step) in &c.engravings {
        let at = |s| parts::engraving(c.role(), name, s, *slot);
        let (price, none) = (market.books.get(name), vec![]);
        let lots = market.whole.books.get(name).unwrap_or(&none);
        let choices: Vec<_> = (*step..=4)
            .map(|to| {
                let gain = at(to).log - at(*step).log;
                (books_cost(price, lots, 5 * (to - step)), gain, to)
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

    /// 3 gems of high levels and all books, every combination through `Part`
    #[test]
    fn frontier_matches_brute_force() {
        let mut market = Market::korea();
        // so that fusing never pays: the brute force doesn't know it
        for l in 0..12 {
            market.gems[l] = 100.0
                * if l < 11 {
                    2.5f64.powi(l as i32)
                } else {
                    1.5 * 2.5f64.powi(10)
                };
        }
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
