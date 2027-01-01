//! What `Sources::choose` makes of boxes, shops and bundles made up so that the choice is hard, against every way to take them,
//! each planned (research/combat-power-gate/README.md, "Chests and other sources"). `sources <% CP>..`: json lines; `CP`, `ONLY=books`
//! for some. Options are sized so that each alone saves the same: only how they go together decides.
use hf_cp::accounts::Account;
use hf_cp::character::Character;
use hf_cp::game::{Game, Guess, Owned};
use hf_cp::gate::{Rule, Runs, Sure, Within, infused, play, slots};
use hf_cp::items::Items;
use hf_cp::luck::Luck;
use hf_cp::policies::{self, Again};
use hf_cp::purchases;
use hf_cp::sources::{Closed, Player, Sources, Way};
use hf_cp::system::*;
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use serde_json::json;
use std::collections::HashMap;
use std::time::Instant;

/// one relic book of an engraving, bound
fn book(c: &Character, k: usize) -> Way {
    let books = HashMap::from([(c.engravings[k].0.clone(), [1, 0])]);
    Way::item(Items {
        books,
        ..Items::default()
    })
}

/// one skill gem
fn gem(level: usize, bound: bool) -> Way {
    let one = std::array::from_fn(|i| (i + 1 == level) as usize);
    Way::item(match bound {
        true => Items {
            bound_gems: one,
            ..Items::default()
        },
        false => Items {
            gems: one,
            ..Items::default()
        },
    })
}

fn scroll(kind: &str, grade: usize) -> Way {
    Way::item(Items {
        scrolls: vec![(kind.into(), grade, false)],
        ..Items::default()
    })
}

fn and(mut a: Way, b: &Way) -> Way {
    (0..MATERIALS.len()).for_each(|m| a.gives[m] += b.gives[m]);
    a.items.add(&b.items, 1);
    a
}

/// by material, what so much of it alone saves
fn curves(p: &Player, target: f64) -> Vec<Vec<(f64, f64)>> {
    let mut s = Sources::default();
    let n = 14;
    for m in 0..MATERIALS.len() {
        let amount = |i: i32| 4e6 / p.market.materials[m] * 0.6f64.powi(n - i);
        s.add(1, (1..=n).map(|i| Way::of(m, amount(i))).collect());
    }
    let one = |k: usize| {
        (0..=s.ways.len())
            .map(move |i| (i == k) as usize)
            .take(s.ways.len())
    };
    let all: Vec<Vec<usize>> = (0..=s.ways.len()).map(|k| one(k).collect()).collect();
    let gold = p.golds(&s, &all, target);
    let of = |m: usize| {
        let at = (0..n as usize).map(|i| m * n as usize + i);
        let amount = |k: usize| s.ways[k].gives[m];
        let saves = at.map(|k| (amount(k), gold[s.ways.len()] - gold[k]));
        [(0.0, 0.0)].into_iter().chain(saves).collect()
    };
    (0..MATERIALS.len()).map(of).collect()
}

/// A material in such an amount that `n` times it saves about as much as asked, or as much as it ever does.
fn sized(curves: &[Vec<(f64, f64)>], m: usize, n: usize, saves: f64) -> Way {
    let at = &curves[m];
    let most = at.iter().map(|x| x.1).fold(0.0, f64::max);
    let saves = saves.min(0.98 * most);
    let i = at.iter().position(|x| x.1 >= saves).unwrap().max(1);
    let (a, b) = (at[i - 1], at[i]);
    let part = ((saves - a.1) / (b.1 - a.1).max(1e-9)).clamp(0.0, 1.0);
    Way::of(m, ((a.0 + part * (b.0 - a.0)) / n as f64).ceil())
}

const TOKENS: usize = 24;

/// Boxes and shops by name, those that are wanted, for a character that may own something already.
fn cases(
    p: &Player,
    target: f64,
    want: impl Fn(&str) -> bool,
) -> Vec<(&'static str, Sources, Items)> {
    let (c, one) = (p.c, |x: Vec<Way>, n: usize| {
        let mut s = Sources::default();
        s.add(n, x);
        s
    });
    let (none, mut all) = (Items::default(), vec![]);
    let plain = p.golds(&Sources::default(), &[vec![]], target)[0];
    let saves = |p: &Player, way: &Way, n: usize| {
        let golds = p.golds(&one(vec![way.clone()], n), &[vec![0], vec![n]], target);
        (golds[0] - golds[1]) / n as f64
    };
    let next = (purchases::worn(c)[0] + 1).min(11);
    let g = gem(next, true);
    // what all of a stack saves that is spent on one thing: a gem can be had for it
    let part = saves(p, &g, 1).max(0.2 * plain);
    let curves = curves(p, target);
    let like = |m: usize, n: usize| sized(&curves, m, n, part);
    // a shop where what is spent on one thing alone saves about the same whatever it is; `at`: as it is with so many of it
    let shop = |p: &Player, things: &[(Way, usize)], materials: &[usize]| {
        let mut s = Sources {
            ways: vec![],
            limits: vec![TOKENS],
        };
        for (way, at) in things {
            let price = TOKENS as f64 * saves(p, way, *at).max(0.0) / part;
            let price = (price.round() as usize).clamp(2, TOKENS / at);
            s.ways.push(Way {
                draws: vec![(0, price)],
                ..way.clone()
            });
        }
        for m in materials {
            s.ways.push(Way {
                draws: vec![(0, 4)],
                ..like(*m, TOKENS / 4)
            });
        }
        s
    };
    let four = [WEAPON_STONE, ARMOUR_STONE, FUSION, ACCESSORY_CORE];
    if want("materials") {
        all.push((
            "materials",
            one(four.map(|m| like(m, 6)).to_vec(), 6),
            none.clone(),
        ));
    }
    // two stacks that only help together
    if want("two stacks") {
        let mut s = one([WEAPON_STONE, ARMOUR_STONE].map(|m| like(m, 5)).to_vec(), 5);
        s.add(5, [FUSION, EMBER, NEEDLE].map(|m| like(m, 5)).to_vec());
        all.push(("two stacks", s, none.clone()));
    }
    if want("gems") {
        all.push(("gems", shop(p, &[(g.clone(), 1)], &four[1..]), none.clone()));
    }
    // the same with little of each to be had
    if want("limits") {
        let mut s = shop(p, &[(g.clone(), 1)], &four[..3]);
        for (k, limit) in [2, 3, 2, 3].into_iter().enumerate() {
            s.limits.push(limit);
            s.ways[k].draws.push((k + 1, 1));
        }
        all.push(("limits", s, none.clone()));
    }
    if want("scrolls") {
        let scrolls = ["ring", "earring", "necklace"].map(|k| (scroll(k, 4), 1));
        all.push((
            "scrolls",
            shop(p, &scrolls, &[ACCESSORY_CORE]),
            none.clone(),
        ));
    }
    // the dearest engraving with steps left, and the next one
    let mut by: Vec<usize> = (0..5).filter(|k| c.engravings[*k].2 < 3).collect();
    by.sort_by(|a, b| {
        let gold = |k: &usize| p.market.books[&c.engravings[*k].0];
        gold(b).total_cmp(&gold(a))
    });
    if by.len() < 2 {
        return all;
    }
    let (a, b) = (book(c, by[0]), book(c, by[1]));
    if want("books") {
        let things = [(a.clone(), 5), (b.clone(), 5), (g.clone(), 1)];
        all.push(("books", shop(p, &things, &[FUSION]), none.clone()));
    }
    // 2 more make a step of one, 3 of the other; a third gem makes the next level
    if want("steps") {
        let mut own = none.clone();
        own.books.insert(c.engravings[by[0]].0.clone(), [3, 0]);
        own.books.insert(c.engravings[by[1]].0.clone(), [2, 0]);
        own.gems[next - 1] = 2;
        let with = Player {
            items: own.clone(),
            ..*p
        };
        let things = [(a.clone(), 2), (b.clone(), 3), (gem(next, false), 1)];
        all.push(("steps", shop(&with, &things, &[ACCESSORY_CORE]), own));
    }
    // each with something of little use, and one for gold
    if want("bundles") {
        let pairs = vec![
            and(like(WEAPON_STONE, 8), &like(NEEDLE, 8)),
            and(like(FUSION, 8), &b),
            and(like(ACCESSORY_CORE, 8), &g),
        ];
        let mut s = one(pairs, 4);
        let bundle = and(and(a.clone(), &like(ARMOUR_STONE, 3)), &a);
        s.add(
            3,
            vec![Way {
                gold: 0.1 * plain,
                ..bundle
            }],
        );
        all.push(("bundles", s, none.clone()));
    }
    // for gold, each a little under what it is worth alone
    if want("for gold") {
        let mut s = one([FUSION, ARMOUR_STONE].map(|m| like(m, 3)).to_vec(), 3);
        let paid = [
            g.clone(),
            and(a.clone(), &like(FUSION, 6)),
            like(WEAPON_STONE, 3),
        ];
        for (way, of) in paid.into_iter().zip([0.9, 0.8, 0.6]) {
            let gold = of * saves(p, &way, 3).max(0.0);
            s.add(3, vec![Way { gold, ..way }]);
        }
        all.push(("for gold", s, none));
    }
    all
}

/// every way to take them that leaves nothing free that could still be taken
fn every(s: &Sources) -> Vec<Vec<usize>> {
    let mut all = vec![vec![]];
    for k in 0..s.ways.len() {
        all = (all.into_iter())
            .flat_map(|x: Vec<usize>| {
                let mut with = x.clone();
                with.resize(s.ways.len(), 0);
                let most = s.most(k, &s.left(&with).unwrap());
                (0..=most).map(move |n| [&x[..], &[n]].concat())
            })
            .collect();
    }
    all.retain(|x| {
        let left = s.left(x).unwrap();
        (0..s.ways.len()).all(|k| s.ways[k].gold > 0.0 || s.most(k, &left) == 0)
    });
    all
}

/// The plan with these times played: mean gold with all opened before, with each opened when it is needed and the others split
/// anew, the error of the difference, and with the split that would have been the best for what the first used. All done again in
/// the game.
fn late(p: &Player, s: &Sources, times: &[usize], target: f64, plays: u64) -> [f64; 4] {
    let ways = every(s);
    let (closed, items, paid) = Closed::new(s, times, &p.stock, &p.items);
    let (stock, _, all) = s.open(times, &p.stock, &p.items);
    let (c, market, _) = items.used(p.c, p.market);
    let need = target - 100.0 * (c.cp / p.c.cp).ln();
    if need <= 0.0 {
        return [0.0; 4];
    }
    let sure = Sure::new(&c, &market, &stock, 6, need + 0.1).tabled(&c, &market, &stock, 6);
    let of = |k: u64| {
        let mut slots = slots(&c, &market, true);
        let with = (&sure, p.runs, &market, &stock);
        let mut rule = Rule::new(&c, &mut slots, with);
        let mut one = |rule: &Rule, owned: Owned| {
            let mut luck = Luck::new(7, k);
            let again = (6, Within::Groups);
            let gold = play(&c, rule, &mut slots, with, need, again, &mut luck).gold;
            let mut game = Game::new(&c, owned, &market, p.runs, need, Guess::Price(1e6));
            let other = policies::play(&mut game, &mut Again(luck.done.iter()), Luck::new(7, k));
            assert!(
                (other.gold - gold).abs() < 1e-6 * gold.max(1.0) && other.reached,
                "{} {gold}",
                other.gold
            );
            (gold, game.state.used)
        };
        let (first, used) = one(
            &rule,
            Owned {
                stock,
                ..Owned::default()
            },
        );
        let bought = |x: &[usize]| {
            let (stock, _, gold) = s.open(x, &p.stock, &p.items);
            gold + stock.cost(&used, &market)
        };
        let best = ways.iter().map(|x| bought(x)).fold(bought(times), f64::min);
        let was = bought(times);
        rule.closed = Some(closed.clone());
        let (stock, sources) = (closed.open, closed.sources.clone());
        let then = one(
            &rule,
            Owned {
                stock,
                sources,
                ..Owned::default()
            },
        )
        .0;
        [first + all, then + paid, first + all - was + best]
    };
    let all: Vec<[f64; 3]> = (0..plays).into_par_iter().map(of).collect();
    let n = plays as f64;
    let mean = |f: &dyn Fn(&[f64; 3]) -> f64| all.iter().map(f).sum::<f64>() / n;
    let saves = mean(&|x| x[0] - x[1]);
    let error = (mean(&|x| (x[0] - x[1] - saves).powi(2)) / n).sqrt();
    [mean(&|x| x[0]), mean(&|x| x[1]), error, mean(&|x| x[2])]
}

/// What choosing once infusion is over would save over choosing at the start, in gold: by what each of `plays` leaves to hone and
/// buy, the best of all ways to take the boxes then against these times.
fn after(p: &Player, s: &Sources, times: &[usize], target: f64, plays: u64) -> f64 {
    let market = p.market;
    let sure = |x: &Vec<usize>| {
        let (stock, _, gold) = s.open(x, &p.stock, &p.items);
        (Sure::new(p.c, market, &stock, 6, target + 1.0), stock, gold)
    };
    let (now, stock, _) = sure(&times.to_vec());
    let left = |k: u64| {
        let mut slots = slots(p.c, market, true);
        let with = (&now, p.runs, market, &stock);
        let rule = Rule::new(p.c, &mut slots, with);
        let luck = &mut Luck::new(7, k);
        play(
            p.c,
            &rule,
            &mut slots,
            with,
            target,
            (0, Within::Never),
            luck,
        )
        .left
    };
    let left: Vec<f64> = (0..plays).into_par_iter().map(left).collect();
    let mut all = every(s);
    all.insert(0, times.to_vec());
    let cost = |x: &Vec<usize>| -> Vec<f64> {
        let (sure, _, gold) = sure(x);
        left.iter().map(|n| gold + sure.need.at(*n)).collect()
    };
    let costs: Vec<Vec<f64>> = all.par_iter().with_max_len(1).map(cost).collect();
    let saves = |k: usize| costs[0][k] - costs.iter().map(|c| c[k]).fold(f64::MAX, f64::min);
    // but for what is no news: another split may be better for the mean already
    let sum = |c: &Vec<f64>| c.iter().sum::<f64>() / plays as f64;
    let known = sum(&costs[0]) - costs.iter().map(sum).fold(f64::MAX, f64::min);
    (0..plays as usize).map(saves).sum::<f64>() / plays as f64 - known
}

fn main() {
    let waits: Option<u64> = std::env::var("LATE").ok().map(|x| x.parse().unwrap());
    let targets: Vec<f64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let list = |name| {
        std::env::var(name).map_or(vec![], |x| {
            x.split(',').map(String::from).collect::<Vec<_>>()
        })
    };
    let (some, only) = (list("CP"), list("ONLY"));
    let want = |name: &str| only.is_empty() || only.iter().any(|o| name.contains(o.as_str()));
    let (market, runs) = (Market::korea(), Runs::default());
    let mut jobs: Vec<(Character, f64, f64)> = vec![];
    for a in Account::read().iter().filter(|a| !a.held) {
        let cp = a.character.cp.round();
        if some.is_empty() || some.contains(&cp.to_string()) {
            let c = infused(&a.character, &market, 1e6, &mut StdRng::seed_from_u64(1));
            jobs.extend(targets.iter().map(|t| (c.clone(), cp, *t)));
        }
    }
    jobs.par_iter().with_max_len(1).for_each(|(c, cp, target)| {
        let player = |items: Items| Player { c, market: &market, runs: &runs, stock: Stock::default(), items };
        let all = cases(&player(Items::default()), *target, want);
        all.into_par_iter().with_max_len(1).for_each(|(name, s, own)| {
            let p = player(own);
            let t = Instant::now();
            let (times, gold) = s.choose(&p, *target);
            let seconds = t.elapsed().as_secs_f64();
            if let Some(plays) = waits {
                println!("{}", json!({"cp": cp, "need": target, "case": name, "late": late(&p, &s, &times, *target, plays), "after": after(&p, &s, &times, *target, plays)}));
                return;
            }
            let mut all = every(&s);
            if all.len() > 400 {
                eprintln!("{cp} {name}: {} ways are too many", all.len());
                return;
            }
            all.push(vec![0; s.ways.len()]);
            let golds = p.golds(&s, &all, *target);
            let i = (0..all.len()).min_by(|a, b| golds[*a].total_cmp(&golds[*b])).unwrap();
            // the best that takes one thing alone
            let alone = (0..all.len()).filter(|i| all[*i].iter().filter(|n| **n > 0).count() <= 1);
            let alone = alone.map(|i| golds[i]).fold(f64::MAX, f64::min);
            println!("{}", json!({"cp": cp, "need": target, "case": name, "none": golds[all.len() - 1], "rule": gold, "best": golds[i], "alone": alone,
                "times": times, "best times": all[i], "ways": all.len(), "seconds": seconds}));
        });
    });
}
