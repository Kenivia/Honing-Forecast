//! How much owned scrolls, relic books, engraving manuals and skill gems are worth to a plan, and how closely it has to
//! know of them (research/combat-power-gate/README.md, "Owned things bought whole").
//! `items <runs file>`: the gold that plans say is to pay with each stock of a range, a json line a case: with it ignored; with what is
//! bound used at once and the rest sold; and with it in the plan. An empty file buys no astrogems. `GROWN=1e6`: infused up to
//! that price first; `CP`, `ONLY=books,seal` for some; `PLAYS=32`: played too. `LATE=1`: one slot and a free scroll, used at once or held
//! back, exactly. `SURE=1`: skill gems among the sure upgrades, by plans that know how they are sold and that don't.
use hf_cp::accounts::Account;
use hf_cp::character::Character;
use hf_cp::gate::*;
use hf_cp::luck::Luck;
use hf_cp::parts;
use hf_cp::purchases::{self, SOLD};
use hf_cp::system::{Items, Market, Stock};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use serde_json::json;
use std::sync::Mutex;
use std::time::Instant;

const NEEDS: [f64; 3] = [1.0, 4.0, 8.0];
/// pheons of a scroll, as in `system.rs`
const SCROLL_PHEONS: f64 = 35.0;

fn env<T: std::str::FromStr>(name: &str, or: T) -> T {
    std::env::var(name).map_or(or, |x| x.parse().ok().unwrap())
}

fn kind(slot: &str) -> &str {
    slot.trim_end_matches(['1', '2'])
}

/// what is owned of one kind of thing: how many or which, and whether it can be sold
#[derive(Clone, Debug)]
enum Own {
    /// a scroll of this grade for each of these slots, or for whichever of two
    Scrolls(&'static [&'static str], usize, bool),
    Either([&'static str; 2], usize, bool),
    /// so many of each worn engraving
    Books(usize, bool),
    Manuals(usize),
    /// so many skill gems of a level; `None`: none, but fusing is known of
    Gems(Option<(usize, usize, bool)>),
}

const FIVE: [&str; 5] = ["necklace", "earring1", "earring2", "ring1", "ring2"];

fn cases() -> Vec<(&'static str, Own)> {
    let mut all = vec![];
    for sold in [false, true] {
        all.extend((1..=6).map(|g| ("scrolls", Own::Scrolls(&FIVE, g, sold))));
        for g in [1, 3, 4, 5] {
            all.push(("either", Own::Either(["ring1", "ring2"], g, sold)));
        }
        all.extend([3, 5, 8, 20].map(|n| ("books", Own::Books(n, sold))));
        for (level, n) in [(7, 11), (8, 11), (9, 3), (10, 2), (10, 11), (12, 1)] {
            all.push(("gems", Own::Gems(Some((level, n, sold)))));
        }
    }
    all.extend([1, 5, 9, 11, 13, 15, 18, 21].map(|g| ("seal", Own::Scrolls(&["seal"], g, false))));
    all.extend([100, 300, 1000, 3000, 8850].map(|n| ("manuals", Own::Manuals(n))));
    all.push(("gems", Own::Gems(None)));
    all
}

/// the character once all that is bound and adds CP is used
fn used(c: &Character, own: &Own) -> Character {
    let mut c = c.clone();
    match own {
        Own::Scrolls(slots, grade, false) => {
            for slot in *slots {
                scroll(&mut c, slot, *grade);
            }
        }
        Own::Either(slots, grade, false) => {
            let with = slots.map(|s| {
                let mut c = c.clone();
                scroll(&mut c, s, *grade);
                c
            });
            c = with
                .into_iter()
                .max_by(|a, b| a.cp.total_cmp(&b.cp))
                .unwrap();
        }
        Own::Books(n, false) => c.engrave(|e| {
            let free = |e: &mut (String, usize, usize)| e.2 = (e.2 + n / 5).min(4);
            e.iter_mut().for_each(free)
        }),
        Own::Manuals(n) => purchases::raise_slots(&mut c, *n),
        Own::Gems(Some((level, n, false))) => {
            for _ in 0..*n {
                let low = purchases::worn(&c)[0];
                let mut once = low < *level;
                c.wear_gems(|l| {
                    if once && *l == low {
                        (*l, once) = (*level, false);
                    }
                });
            }
        }
        _ => (),
    }
    c
}

fn scroll(c: &mut Character, slot: &str, grade: usize) {
    let (phase, lines) = parts::scroll(slot, grade).unwrap();
    let mut with = c.clone();
    with.infuse(slot, phase, &lines);
    if with.cp > c.cp {
        *c = with;
    }
}

/// The characters and markets to plan with: every way to share out what is owned. What is bound is used before all else, or not.
fn markets(c: &Character, market: &Market, own: &Own) -> Vec<(Character, Market)> {
    match own {
        Own::Manuals(_) | Own::Scrolls(_, _, false) => return vec![(used(c, own), market.clone())],
        Own::Either(slots, grade, false) => {
            let on = |s: &str| {
                let mut c = c.clone();
                scroll(&mut c, s, *grade);
                (c, market.clone())
            };
            return slots.iter().map(|s| on(s)).collect();
        }
        _ => (),
    }
    let all = priced(c, market, own);
    all.into_iter().map(|m| (c.clone(), m)).collect()
}

/// the market with these on it
fn priced(c: &Character, market: &Market, own: &Own) -> Vec<Market> {
    let price = |sold: bool, price: f64| if sold { SOLD * price } else { 0.0 };
    let of = |items: Items| Market {
        items,
        ..market.clone()
    };
    let scrolls = |slots: &[&'static str], grade: usize, sold: bool| {
        let one = |s: &&'static str| {
            let listed = market.scrolls.get(kind(s)).map_or(0.0, |p| p[grade - 1]);
            let gold = price(sold, listed - SCROLL_PHEONS * market.pheon);
            (*s, grade, gold.max(0.0))
        };
        of(Items {
            scrolls: slots.iter().map(one).collect(),
            ..Items::default()
        })
    };
    match own {
        Own::Scrolls(slots, grade, sold) => vec![scrolls(slots, *grade, *sold)],
        Own::Either([a, b], grade, sold) => {
            vec![scrolls(&[a], *grade, *sold), scrolls(&[b], *grade, *sold)]
        }
        Own::Books(n, sold) => {
            let names = c.engravings.iter().map(|e| e.0.clone());
            let of_one = |name: String| {
                let gold = price(*sold, market.books.get(&name).copied().unwrap_or(0.0));
                (name, vec![(*n as f64, gold)])
            };
            vec![of(Items {
                books: names.map(of_one).collect(),
                ..Items::default()
            })]
        }
        Own::Manuals(_) => unreachable!(),
        Own::Gems(own) => {
            let mut items = Items {
                fuse: true,
                ..Items::default()
            };
            if let Some((level, n, sold)) = own {
                items.gems[level - 1][*sold as usize] = *n;
            }
            vec![of(items)]
        }
    }
}

/// a character planned for with a market
struct Plan<'a> {
    c: Character,
    market: Market,
    runs: &'a Runs,
    sure: Sure,
    slots: Vec<Slot>,
    rule: Rule,
}

const NONE: Stock = Stock([0.0; 7]);

impl<'a> Plan<'a> {
    fn new(c: &Character, market: &Market, runs: &'a Runs) -> Plan<'a> {
        let sure = Sure::new(c, market, &NONE, 0, NEEDS[2] + 0.1);
        let mut slots = slots(c, market, true);
        let rule = Rule::new(c, &mut slots, (&sure, runs, market, &NONE));
        Plan {
            c: c.clone(),
            market: market.clone(),
            runs,
            sure,
            slots,
            rule,
        }
    }

    /// what is to pay by the plan, and with plays what is paid, for % CP over that of `from`
    fn gold(&mut self, from: &Character, need: f64, plays: u64) -> [f64; 3] {
        let need = need - 100.0 * (self.c.cp / from.cp).ln();
        if need <= 1e-9 {
            return [0.0; 3];
        }
        let with = (&self.sure, self.runs, &self.market, &NONE);
        let plan = self.rule.gold(need, &mut self.slots, with);
        let one = |k| {
            let luck = &mut Luck::new(need.round() as u64, k);
            let kept = (0, Within::Never);
            play(&self.c, &self.rule, &mut self.slots, with, need, kept, luck)
        };
        let paid: Vec<Paid> = (0..plays).map(one).collect();
        let (mean, error) = if plays > 1 {
            judged(&paid)
        } else {
            (f64::NAN, 0.0)
        };
        [plan, mean, error]
    }
}

/// One slot alone and one free scroll of a grade, exactly: what it is worth used at once if it adds CP, used at once if that is
/// cheaper in the end, and held back until it is best used; against the sure upgrades, in gold.
fn late(c: &Character, market: &Market) -> Vec<serde_json::Value> {
    let sure = Sure::new(c, market, &NONE, 0, NEEDS[2] + 0.1);
    let mut out = vec![];
    for name in SLOTS.iter().filter(|s| **s != "relic" && **s != "bracelet") {
        let grades = if *name == "seal" { 1..=21 } else { 1..=6 };
        for grade in grades {
            let mut market = market.clone();
            // dear enough never to be used, so that its lines are a set of their own
            market.items.scrolls = vec![(name, grade, 1e12)];
            let mut slot = Slot::new(c, name, &market, true, 1e-3);
            let (_, phase, set) = *slot.chain.scrolls.last().unwrap();
            let gain = slot.chain.worth[phase][set];
            for need in NEEDS {
                slot.set_rest(&sure.need, need);
                let solved = slot.chain.solve(hf_cp::infusion::Keep::Now);
                let (now, to) = ((slot.phase, 0, slot.set), (phase + 1, 0, set));
                let (without, with) = (
                    solved.value(now.0, now.1, now.2),
                    solved.value(to.0, to.1, to.2),
                );
                let held = solved.or_once(with, now);
                out.push(json!({"cp": c.cp, "slot": name, "grade": grade, "phase": slot.phase, "gain": gain, "need": need, "nothing": -without,
                    "by CP": -if gain > 0.0 { with } else { without }, "at once": -with.max(without), "held": -held}));
            }
        }
    }
    out
}

/// Skill gems alone among the sure upgrades, at their price times `by`: gold by a plan that knows how they are sold, and what is
/// paid by one that doesn't: of fusing, of listings that get dearer by a part with each one bought, of worn ones being bound.
fn skill_gems(c: &Character, korea: &Market, by: f64) -> Vec<serde_json::Value> {
    let old = purchases::worn(c);
    let mut flat = korea.clone();
    flat.gems.iter_mut().for_each(|p| *p *= by);
    let fused = Market {
        items: Items {
            fuse: true,
            ..Items::default()
        },
        ..flat.clone()
    };
    let dearer = |step: f64| {
        let mut m = fused.clone();
        for l in 0..12 {
            let lot = |k: usize| (1.0, flat.gems[l] * (1.0 + step * k as f64));
            m.items.listed[l] = (0..11).rev().map(lot).collect();
            m.gems[l] = lot(11).1;
        }
        m
    };
    let bound = Market {
        items: Items {
            fuse: true,
            bound: true,
            ..Items::default()
        },
        ..flat.clone()
    };
    let sure = |m: &Market| Sure::new(c, m, &NONE, 0, NEEDS[2] + 0.1);
    let (plain, knows) = (sure(&flat), sure(&fused));
    let cases = [
        ("fusing", &flat, &plain, fused.clone()),
        ("dearer by 2% each", &fused, &knows, dearer(0.02)),
        ("dearer by 10% each", &fused, &knows, dearer(0.1)),
        ("worn ones bound", &fused, &knows, bound),
    ];
    let mut out = vec![];
    for (what, thinks, plan, market) in cases {
        let best = sure(&market);
        for need in NEEDS {
            let of = |s: &Sure| {
                let (honed, bought, _) = s.plan(need).unwrap();
                (honed.gold, bought.gold, bought.gems.clone())
            };
            let (honed, bought, gems) = of(plan);
            let said = purchases::gems_cost(thinks, &old, &gems);
            // without fusing it pays what it says
            let real = if what == "fusing" {
                said
            } else {
                purchases::gems_cost(&market, &old, &gems)
            };
            let (least, most, to) = of(&best);
            out.push(json!({"cp": c.cp, "by": by, "what": what, "need": need, "paid": honed + bought - said + real, "best": least + most,
                "gems": purchases::gems_cost(&market, &old, &to), "up": to.iter().sum::<usize>() - old.iter().sum::<usize>()}));
        }
    }
    out
}

fn main() {
    let file = std::env::args().nth(1).unwrap();
    let (market, runs) = (Market::korea(), Runs::read(&file));
    let (grown, plays) = (env("GROWN", 0.0), env("PLAYS", 0));
    let list = |name| {
        std::env::var(name)
            .ok()
            .map(|x| x.split(',').map(String::from).collect())
    };
    let (some, only): (Option<Vec<String>>, Option<Vec<String>>) = (list("CP"), list("ONLY"));
    let mut accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    accounts.retain(|a| {
        some.as_ref()
            .is_none_or(|s| s.contains(&a.character.cp.round().to_string()))
    });
    let all: Vec<_> = (cases().into_iter())
        .filter(|x| only.as_ref().is_none_or(|o| o.iter().any(|o| o == x.0)))
        .collect();
    let out = Mutex::new(());
    accounts.par_iter().enumerate().for_each(|(i, a)| {
        let mut c = a.character.clone();
        if grown > 0.0 {
            c = infused(&c, &market, grown, &mut StdRng::seed_from_u64(i as u64));
        }
        if env("LATE", 0) == 1 {
            let lines = late(&c, &market);
            let _lock = out.lock().unwrap();
            lines.iter().for_each(|l| println!("{l}"));
            return;
        }
        if env("SURE", 0) == 1 {
            let lines: Vec<_> = [1.0, 0.5, 0.25].map(|by| skill_gems(&c, &market, by)).concat();
            let _lock = out.lock().unwrap();
            lines.iter().for_each(|l| println!("{l}"));
            return;
        }
        let none = Runs::default();
        let runs = runs.get(&(a.character.cp.round() as i64)).unwrap_or(&none);
        let mut plain = Plan::new(&c, &market, runs);
        let base = NEEDS.map(|n| plain.gold(&c, n, plays));
        all.par_iter().for_each(|(name, own)| {
            let t = Instant::now();
            let now = used(&c, own);
            let same = now.cp == c.cp;
            let fused = |m: &Market| Market { items: Items { fuse: matches!(own, Own::Gems(_)), ..Items::default() }, ..m.clone() };
            let mut first = Plan::new(&now, &fused(&market), runs);
            let first = if same && !matches!(own, Own::Gems(_)) { base } else { NEEDS.map(|n| first.gold(&c, n, plays)) };
            // gems taken off for bound ones are sold
            let sold = match own {
                Own::Gems(Some(_)) => purchases::gems_cost(&priced(&c, &market, own)[0], &purchases::worn(&c), &purchases::worn(&now)),
                _ => 0.0,
            };
            let first = first.map(|[plan, paid, error]| [plan + sold, paid + sold, error]);
            let mut inside = [[f64::INFINITY; 3]; 3];
            for (from, m) in markets(&c, &market, own) {
                let mut p = Plan::new(&from, &m, runs);
                let gold = NEEDS.map(|n| p.gold(&c, n, plays));
                (inside.iter_mut().zip(gold)).for_each(|(a, b)| if b[0] < a[0] { *a = b });
            }
            let _lock = out.lock().unwrap();
            println!("{}", json!({"cp": a.character.cp, "grown": grown, "role": format!("{:?}", c.role()), "kind": name, "own": format!("{own:?}"),
                "free": 100.0 * (now.cp / c.cp).ln(), "ignored": base, "first": first, "inside": inside, "seconds": t.elapsed().as_secs_f64()}));
        });
    });
}
