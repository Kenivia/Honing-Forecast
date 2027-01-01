//! Plans with owned scrolls, relic books, engraving manuals and skill gems (research/combat-power-gate/README.md, "Owned things
//! bought whole"). `items <runs file> <plays>`: over a range of them on the test accounts, what the plan says and what is paid,
//! and with them ignored; every play is done again in the game and has to cost the same. An empty file buys no astrogems.
//! `GROWN=1e6`: infused up to that price first; `CP`, `ONLY=books,seal` for some.
use hf_cp::accounts::Account;
use hf_cp::character::Character;
use hf_cp::game::{Game, Guess, Owned};
use hf_cp::gate::*;
use hf_cp::items::Items;
use hf_cp::luck::Luck;
use hf_cp::policies::Again;
use hf_cp::system::{Market, Stock};
use hf_cp::{policies, purchases};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Instant;

const NEEDS: [f64; 3] = [1.0, 4.0, 8.0];
const FIVE: [&str; 5] = ["necklace", "earring", "earring", "ring", "ring"];

fn env<T: std::str::FromStr>(name: &str, or: T) -> T {
    std::env::var(name).map_or(or, |x| x.parse().ok().unwrap())
}

fn cases(c: &Character) -> Vec<(String, Items)> {
    let none = Items::default;
    let scrolls = |kinds: &[&str], grade: usize, sold: bool| -> Vec<_> {
        kinds.iter().map(|k| (k.to_string(), grade, sold)).collect()
    };
    let books = |own: [usize; 2]| c.engravings.iter().map(|e| (e.0.clone(), own)).collect();
    let gems = |level: usize, n: usize| std::array::from_fn(|i| n * (i + 1 == level) as usize);
    let worn = std::array::from_fn(|i| purchases::worn(c).iter().filter(|l| **l == i + 1).count());
    let mut all = vec![];
    for n in [100, 300, 1000] {
        all.push((
            format!("manuals {n}"),
            Items {
                manuals: n,
                ..none()
            },
        ));
    }
    for (grade, sold) in [
        (1, false),
        (3, false),
        (4, false),
        (5, false),
        (3, true),
        (4, true),
        (5, true),
    ] {
        let name = format!(
            "scrolls, {} of grade {grade}",
            if sold { "to sell" } else { "bound" }
        );
        all.push((
            name,
            Items {
                scrolls: scrolls(&FIVE, grade, sold),
                ..none()
            },
        ));
    }
    for grade in [1, 5, 11, 15, 18] {
        all.push((
            format!("seal {grade}"),
            Items {
                scrolls: scrolls(&["seal"], grade, false),
                ..none()
            },
        ));
    }
    for own in [[3, 0], [8, 0], [20, 0], [0, 20]] {
        all.push((
            format!("books, bound and to sell {own:?}"),
            Items {
                books: books(own),
                ..none()
            },
        ));
    }
    for (level, n) in [(7, 11), (8, 3), (9, 3), (10, 2)] {
        all.push((
            format!("gems, {n} of {level}"),
            Items {
                gems: gems(level, n),
                ..none()
            },
        ));
        all.push((
            format!("gems, bound {n} of {level}"),
            Items {
                bound_gems: gems(level, n),
                ..none()
            },
        ));
    }
    all.push((
        "gems, worn ones bound".into(),
        Items {
            worn_bound: worn,
            ..none()
        },
    ));
    let shop = Items {
        buy_bound: true,
        ..none()
    };
    all.push(("gems, bound from the shop".into(), shop));
    // what some of everything comes to
    all.push((
        "everything".into(),
        Items {
            scrolls: [
                scrolls(&["ring", "earring"], 4, false),
                scrolls(&["ring", "necklace"], 5, true),
                scrolls(&["seal"], 15, false),
            ]
            .concat(),
            books: books([3, 2]),
            manuals: 200,
            gems: gems(8, 3),
            bound_gems: gems(9, 1),
            ..none()
        },
    ));
    all
}

const NONE: Stock = Stock([0.0; 7]);

/// By target, % CP over `from`: what the plan says, what is paid and its error, and plays that cost something else in the game.
fn planned(from: f64, (c, market): &(Character, Market), runs: &Runs, plays: u64) -> Vec<Value> {
    let sure = Sure::new(c, market, &NONE, 0, NEEDS[2] + 0.1);
    let mut slots = slots(c, market, true);
    let with = (&sure, runs, market, &NONE);
    let rule = Rule::new(c, &mut slots, with);
    let of = |need: &f64| {
        let case = *need as u64;
        let need = need - 100.0 * (c.cp / from).ln();
        if need <= 1e-9 {
            return json!([0.0, 0.0, 0.0, 0]);
        }
        let plan = rule.gold(need, &mut slots, with);
        let mut game = Game::new(c, Owned::default(), market, runs, need, Guess::sure(&sure));
        let mut other = 0;
        let one = |k| {
            let mut luck = Luck::new(case, k);
            let paid = play(
                c,
                &rule,
                &mut slots,
                with,
                need,
                (0, Within::Never),
                &mut luck,
            );
            let again = policies::play(&mut game, &mut Again(luck.done.iter()), Luck::new(case, k));
            let off = (again.gold - paid.gold).abs() / paid.gold.max(1.0);
            other += (off > 1e-6 || !again.reached) as usize;
            paid
        };
        let all: Vec<Paid> = (0..plays).map(one).collect();
        let (mean, error) = judged(&all);
        json!([plan, mean, error, other])
    };
    NEEDS.iter().map(of).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (market, runs, plays) = (
        Market::korea(),
        Runs::read(&args[0]),
        args[1].parse().unwrap(),
    );
    let list = |name| {
        std::env::var(name).map_or(vec![], |x| {
            x.split(',').map(String::from).collect::<Vec<_>>()
        })
    };
    let (some, only, grown) = (list("CP"), list("ONLY"), env("GROWN", 0.0));
    let accounts: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    let out = Mutex::new(());
    accounts.par_iter().enumerate().for_each(|(i, a)| {
        let cp = a.character.cp.round();
        if !some.is_empty() && !some.contains(&cp.to_string()) {
            return;
        }
        let c = infused(&a.character, &market, grown, &mut StdRng::seed_from_u64(i as u64));
        let none = Runs::default();
        let runs = runs.get(&(cp as i64)).unwrap_or(&none);
        let plain = (c.clone(), market.clone());
        let ignored = planned(c.cp, &plain, runs, plays);
        cases(&c).into_par_iter().for_each(|(name, items)| {
            if !only.is_empty() && !only.iter().any(|o| name.contains(o.as_str())) {
                return;
            }
            let t = Instant::now();
            let (d, with, _) = items.used(&c, &market);
            let used = (d, with);
            let counted = planned(c.cp, &used, runs, plays);
            let free = 100.0 * (used.0.cp / c.cp).ln();
            let _lock = out.lock().unwrap();
            println!("{}", json!({"cp": a.character.cp, "grown": grown, "own": name, "free": free, "ignored": ignored, "counted": counted,
                "seconds": t.elapsed().as_secs_f64()}));
        });
    });
}
