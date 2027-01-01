//! Owned things that are bought whole: scrolls, relic books, engraving manuals and skill gems. Rules, not plans: they were
//! measured to lose nothing (research/combat-power-gate/README.md, "Owned things bought whole").
use crate::character::Character;
use crate::gate::SLOTS;
use crate::parts;
use crate::purchases::{self, raise_slots};
use crate::skill_gems::{self, SOLD};
use crate::system::{Market, SCROLL_PHEONS, Whole};
use serde::Deserialize;
use std::collections::HashMap;

/// What a player has of them beside what is worn and read.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Items {
    /// "seal", "necklace", "earring", "ring" or "bracelet", the grade, and whether it can be sold; seals and bracelets never can
    pub scrolls: Vec<(String, usize, bool)>,
    /// by engraving: bound ones, those read towards the next step too, and ones that can be sold
    pub books: HashMap<String, [usize; 2]>,
    pub manuals: usize,
    /// skill gems not worn, by level from 1: tradable, and bound
    pub gems: [usize; 12],
    pub bound_gems: [usize; 12],
    /// how many of those worn are bound
    pub worn_bound: [usize; 12],
    /// whether `GOLD_SHOP` may be used
    pub buy_bound: bool,
}

/// Bound skill gems for gold, as many as one likes: level, price, and from which item level (Korean client, 2026-12-23).
pub const GOLD_SHOP: [(usize, f64, f64); 2] = [(7, 2e4, 1680.0), (8, 1e5, 1750.0)];

/// the slots that take a kind of scroll
fn takes(kind: &str) -> impl Iterator<Item = &'static str> {
    (SLOTS.into_iter()).filter(move |s| s.trim_end_matches(['1', '2']) == kind)
}

fn with_scroll(c: &Character, slot: &str, grade: usize) -> Character {
    let (phase, lines) = parts::scroll(slot, grade).unwrap();
    let mut c = c.clone();
    c.infuse(slot, phase, &lines);
    c
}

impl Items {
    /// The character and the market to plan with. Manuals, bound scrolls that add CP and bound books that fill a step are used
    /// at once, and the best skill gems put on. The rest is on the market at what using it costs: nothing, or what it would
    /// sell for; skill gems by rules of their own (`skill_gems.rs`).
    pub fn used(&self, c: &Character, market: &Market) -> (Character, Market) {
        let (mut c, mut market) = (c.clone(), market.clone());
        raise_slots(&mut c, self.manuals);
        let mut scrolls: Vec<_> = self.scrolls.iter().collect();
        scrolls.sort_by_key(|s| s.1);
        let (sold, bound): (Vec<_>, Vec<_>) =
            (scrolls.into_iter()).partition(|s| s.2 && market.scrolls.contains_key(&s.0));
        for (kind, grade, _) in bound {
            let all = takes(kind).map(|slot| with_scroll(&c, slot, *grade));
            let best = all.max_by(|a, b| a.cp.total_cmp(&b.cp)).unwrap();
            if best.cp > c.cp {
                c = best;
            }
        }
        let mut whole = Whole {
            gems: self.gems,
            worn_bound: self.worn_bound,
            ..market.whole
        };
        whole.bound = self.bound_gems.map(|n| vec![(n as f64, 0.0)]);
        for (level, price, ilvl) in GOLD_SHOP {
            if self.buy_bound && c.ilvl >= ilvl {
                whole.bound[level - 1].insert(0, (skill_gems::SLOTS as f64, price));
            }
        }
        c.wear_gems(skill_gems::wear_best(&mut whole, &purchases::worn(&c)));
        for (kind, grade, _) in sold {
            // a slot each, those first that it adds most to
            let free = |slot: &&str| !whole.scrolls.iter().any(|x| (x.0, x.1) == (*slot, *grade));
            let cp = |slot: &&str| with_scroll(&c, slot, *grade).cp;
            let slot = takes(kind).filter(free);
            let Some(slot) = slot.max_by(|a, b| cp(a).total_cmp(&cp(b))) else {
                continue;
            };
            let listed = market.scrolls[kind][grade - 1] - SCROLL_PHEONS * market.pheon;
            whole.scrolls.push((slot, *grade, SOLD * listed.max(1.0)));
        }
        c.engrave(|worn| {
            for (name, _, step) in worn {
                let [bound, sold] = self.books.get(name).copied().unwrap_or_default();
                let read = (bound / 5).min(4 - *step);
                *step += read;
                let price = SOLD * market.books.get(name).copied().unwrap_or(0.0);
                let lots = vec![(sold as f64, price), ((bound - 5 * read) as f64, 0.0)];
                let all = whole.books.entry(name.clone()).or_default();
                all.extend(lots);
                all.sort_by(|a, b| b.1.total_cmp(&a.1));
            }
        });
        market.whole = whole;
        (c, market)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accounts::Account;

    fn bound(scrolls: &[(&str, usize)]) -> Items {
        Items {
            scrolls: scrolls
                .iter()
                .map(|s| (s.0.to_string(), s.1, false))
                .collect(),
            ..Items::default()
        }
    }

    #[test]
    fn used_by_the_rules() {
        let market = Market::korea();
        let all = Account::read().into_iter().map(|a| a.character);
        for c in all.filter(|c| [1994.0, 5003.0, 13195.0].contains(&c.cp.round())) {
            let cp = |items: &Items| items.used(&c, &market).0.cp;
            assert!((cp(&Items::default()) / c.cp - 1.0).abs() < 1e-5);
            // a worse scroll than what is there is left alone, a third ring has no place
            let one = cp(&bound(&[("ring", 1)]));
            let two = cp(&bound(&[("ring", 1), ("ring", 1)]));
            assert!(one > c.cp && two > one);
            let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 1e-9, "{a} {b}");
            let more = [("ring", 6), ("ring", 1), ("ring", 4), ("ring", 1)];
            near(two, cp(&bound(&more)));
            // the same as the better of both rings
            let both = ["ring1", "ring2"].map(|s| with_scroll(&c, s, 1).cp);
            near(one, both[0].max(both[1]));
            // five bound books are a step, and what is left makes the next one cheaper
            let (name, _, step) = c.engravings[0].clone();
            let items = Items {
                books: HashMap::from([(name.clone(), [8, 1])]),
                ..Items::default()
            };
            let (d, whole) = items.used(&c, &market);
            let read = 1.min(4 - step);
            assert_eq!(d.engravings[0].2, step + read);
            let lots = &whole.whole.books[&name];
            assert_eq!(lots[0], (1.0, SOLD * market.books[&name]));
            assert_eq!(lots[1], ((8 - 5 * read) as f64, 0.0));
        }
    }

    /// scrolls for sale go to a slot each, for what they would bring
    #[test]
    fn scrolls_for_sale() {
        let market = Market::korea();
        let c = Account::read().swap_remove(3).character;
        let items = Items {
            scrolls: vec![("ring".into(), 4, true); 3],
            ..Items::default()
        };
        let (d, with) = items.used(&c, &market);
        assert_eq!(d.cp, c.total().cp(c.orb()));
        let mut slots: Vec<_> = with.whole.scrolls.iter().map(|s| (s.0, s.1)).collect();
        slots.sort();
        assert_eq!(slots, [("ring1", 4), ("ring2", 4)]);
        let listed = market.scrolls["ring"][3] - SCROLL_PHEONS * market.pheon;
        assert!(with.whole.scrolls.iter().all(|s| s.2 == SOLD * listed));
    }

    /// bound skill gems are bought only if that is allowed, and from the item level that the shop asks for
    #[test]
    fn bound_gems_for_sale() {
        let market = Market::korea();
        let all = Account::read().into_iter().map(|a| a.character);
        let mut c = all.into_iter().find(|c| c.cp.round() == 1602.0).unwrap();
        // all of level 6
        let least = |c: &Character, buy_bound: bool, level: usize| {
            let items = Items {
                buy_bound,
                ..Items::default()
            };
            let market = items.used(c, &market).1;
            let pool = (&market.gems, &market.whole);
            skill_gems::cost(pool, &[6; 11], &[level; 11])
        };
        // nine of those replaced are fused into three, and the three into a level 8
        assert_eq!(least(&c, true, 7), 8.0 * 2e4);
        assert!(least(&c, false, 7) > 7e5);
        let dear = least(&c, true, 8);
        c.ilvl = 1750.0;
        assert_eq!(least(&c, true, 8), 10.0 * 1e5);
        assert!(dear > 2e6 && dear == least(&c, false, 8));
    }
}
