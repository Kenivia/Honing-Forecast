//! Owned things that are bought whole: scrolls, relic books, engraving manuals and skill gems. Rules, not plans: they were
//! measured to lose nothing (research/combat-power-gate/README.md, "Owned things bought whole").
use crate::character::Character;
use crate::game::Act;
use crate::gate::SLOTS;
use crate::parts;
use crate::purchases::{self, raise_slots};
use crate::skill_gems::{self, SOLD};
use crate::system::{Lots, Market, SCROLL_PHEONS, Whole};
use serde::Deserialize;
use std::collections::HashMap;

/// What a player has of them beside what is worn and read.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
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
    /// uncut epic astrogems of a kind one chooses, and how many of `ARK_BOX` may be bought
    pub epics: usize,
    pub boxes: usize,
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

/// The gold shop's ark grid box: its price, epic astrogems of a kind one chooses, and from which item level. The legendary core
/// in it counts for nothing.
pub const ARK_BOX: (f64, usize, f64) = (4e4, 3, 1700.0);

/// puts some at a price among the others, the dearest first
fn put(lots: &mut Lots, count: usize, price: f64) {
    let i = lots.partition_point(|lot| lot.1 > price);
    lots.insert(i, (count as f64, price));
}

impl Items {
    pub fn is_empty(&self) -> bool {
        *self == Items::default()
    }

    /// so many times something else with it, but for what may be bought
    pub fn add(&mut self, more: &Items, times: usize) {
        (0..times).for_each(|_| self.scrolls.extend(more.scrolls.iter().cloned()));
        for (name, n) in &more.books {
            let all = self.books.entry(name.clone()).or_default();
            (0..2).for_each(|i| all[i] += times * n[i]);
        }
        self.manuals += times * more.manuals;
        for l in 0..12 {
            self.gems[l] += times * more.gems[l];
            self.bound_gems[l] += times * more.bound_gems[l];
        }
        self.epics += times * more.epics;
    }

    /// Put with what is left of owned things in the middle of a play, but for manuals and scrolls.
    pub fn give(&self, times: usize, whole: &mut Whole, market: &Market) {
        for l in 0..12 {
            whole.gems[l] += times * self.gems[l];
            if self.bound_gems[l] > 0 {
                put(&mut whole.bound[l], times * self.bound_gems[l], 0.0);
            }
        }
        for (name, [bound, sold]) in &self.books {
            let lots = whole.books.entry(name.clone()).or_default();
            let price = SOLD * market.books.get(name).copied().unwrap_or(0.0);
            put(lots, times * sold, price);
            put(lots, times * bound, 0.0);
        }
        if self.epics > 0 {
            put(&mut whole.epics, times * self.epics, 0.0);
        }
    }

    /// The character and the market to plan with. Manuals, bound scrolls that add CP and bound books that fill a step are used
    /// at once, and the best skill gems put on. The rest is on the market at what using it costs: nothing, or what it would
    /// sell for; skill gems by rules of their own (`skill_gems.rs`). Also what is done at once.
    pub fn used(&self, c: &Character, market: &Market) -> (Character, Market, Vec<Act>) {
        let (mut c, mut market, mut done) = (c.clone(), market.clone(), vec![]);
        let slots: Vec<usize> = c.engravings.iter().map(|e| e.1).collect();
        raise_slots(&mut c, self.manuals);
        for (k, (e, from)) in c.engravings.iter().zip(slots).enumerate() {
            done.extend((from..e.1).map(|_| Act::Manual(k)));
        }
        let mut scrolls: Vec<_> = self.scrolls.iter().collect();
        scrolls.sort_by_key(|s| s.1);
        let (sold, bound): (Vec<_>, Vec<_>) =
            (scrolls.into_iter()).partition(|s| s.2 && market.scrolls.contains_key(&s.0));
        for (kind, grade, _) in bound {
            let all = takes(kind).map(|slot| (with_scroll(&c, slot, *grade), slot));
            let (best, slot) = all.max_by(|a, b| a.0.cp.total_cmp(&b.0.cp)).unwrap();
            if best.cp > c.cp {
                c = best;
                let slot = SLOTS.iter().position(|s| *s == slot).unwrap();
                done.push(Act::Scroll(slot, *grade));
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
        if self.boxes > 0 && c.ilvl >= ARK_BOX.2 {
            let each = ARK_BOX.0 / ARK_BOX.1 as f64;
            put(&mut whole.epics, self.boxes * ARK_BOX.1, each);
        }
        put(&mut whole.epics, self.epics, 0.0);
        let worn = purchases::worn(&c);
        let gems = skill_gems::wear_best(&mut whole, &worn);
        if gems != worn {
            done.push(Act::Gems(std::array::from_fn(|i| gems[i] as u8)));
        }
        c.wear_gems(gems);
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
            for (k, (name, _, step)) in worn.iter_mut().enumerate() {
                let [bound, sold] = self.books.get(name).copied().unwrap_or_default();
                let read = (bound / 5).min(4 - *step);
                *step += read;
                done.extend((0..read).map(|_| Act::Book(k)));
                let price = SOLD * market.books.get(name).copied().unwrap_or(0.0);
                let lots = vec![(sold as f64, price), ((bound - 5 * read) as f64, 0.0)];
                let all = whole.books.entry(name.clone()).or_default();
                all.extend(lots);
                all.sort_by(|a, b| b.1.total_cmp(&a.1));
            }
        });
        market.whole = whole;
        (c, market, done)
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
            let (d, whole, _) = items.used(&c, &market);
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
        let (d, with, _) = items.used(&c, &market);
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
