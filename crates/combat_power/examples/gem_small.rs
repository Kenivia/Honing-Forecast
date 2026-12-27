//! Buying astrogems with every state solved, against the rules of `run.rs` and the cap (research/combat-power-gate/
//! README.md, "Buying astrogems"). `gem_small <cores 1-3> <G>..`: json lines. `FEW=1` only the rules of `RULES`. Real cores, odds and prices, cuts
//! by the book; made small by one side, gems of base cost 9 and 10, and eight kinds of finished gem: willpower, points
//! and boss level good or not. A state is every gem owned, worn or one of three spares, as the rules keep them.
use hf_cp::accounts::Account;
use hf_cp::astrogems::buy::{Prices, STARTS, UNIT, mean, prices, worn};
use hf_cp::astrogems::cap::Cap;
use hf_cp::astrogems::cut::Cutter;
use hf_cp::astrogems::least::Least;
use hf_cp::astrogems::packer::Pack;
use hf_cp::astrogems::run::{Ahead, Buyer, RULES};
use hf_cp::astrogems::ways::*;
use hf_cp::astrogems::{Core, Gem};
use hf_cp::system::Market;
use hf_cp::tables::Role;
use rayon::prelude::*;
use serde_json::json;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

const BASES: [usize; 2] = [1, 2];
const KINDS: usize = 8;
const SPARE: usize = 3;
/// willpower, points, boss level: not good and good
const LEVELS: [[u32; 2]; 3] = [[6, 4], [3, 5], [1, 4]];

/// how many of each kind
type State = [u8; KINDS];

/// kind from 1, 0 if of no use
fn kind(g: &Gem) -> usize {
    if g.req > LEVELS[0][0] || g.pt < LEVELS[1][0] {
        return 0;
    }
    let good = [
        g.req <= LEVELS[0][1],
        g.pt >= LEVELS[1][1],
        g.st[2] >= LEVELS[2][1],
    ];
    1 + good
        .iter()
        .enumerate()
        .map(|(i, x)| (*x as usize) << i)
        .sum::<usize>()
}

fn gem(kind: usize) -> Gem {
    let at = |i: usize| LEVELS[i][(kind - 1) >> i & 1];
    Gem {
        req: at(0),
        pt: at(1),
        st: [0, 0, at(2)],
    }
}

fn gems(s: &State) -> [Vec<Gem>; 2] {
    let all = s.iter().enumerate();
    [
        all.flat_map(|(k, n)| vec![gem(k + 1); *n as usize])
            .collect(),
        vec![],
    ]
}

/// what these worths by kind are to a cut
fn worth(base: usize, by: &[f64; KINDS + 1]) -> Vec<f64> {
    types(base).gems.iter().map(|g| by[kind(g)]).collect()
}

/// a way with its gems turned into those of the kinds
fn small(mut w: Way) -> Way {
    let all = &types(w.base).gems;
    for law in &mut w.law {
        let mut to = vec![0.0; law.len()];
        for (g, p) in all
            .iter()
            .zip(law.iter())
            .filter(|x| *x.1 > 0.0 && kind(x.0) > 0)
        {
            to[all.iter().position(|x| *x == gem(kind(g))).unwrap()] += p;
        }
        *law = to;
    }
    w
}

fn states(most: usize) -> Vec<State> {
    let mut all = vec![[0; KINDS]];
    for k in 0..KINDS {
        let more = |s: State| {
            let left = most - s.iter().sum::<u8>() as usize;
            (0..=left as u8).map(move |n| {
                let mut s = s;
                s[k] = n;
                s
            })
        };
        all = all.into_iter().flat_map(more).collect();
    }
    all
}

/// What a rule comes to from here, exactly, CP being worth `g` a %: stopping when that is best, and when 1% CP by the
/// next gem costs more than `g`.
fn follow(buyer: &Buyer, from: &State, g: f64) -> (f64, f64, usize) {
    let count = |gems: &[Gem]| {
        let mut s = [0; KINDS];
        gems.iter().for_each(|x| s[kind(x) - 1] += 1);
        s
    };
    // by state: what stopping is worth, gold for a gem that is kept, whether that is dear, and what it leads to
    type Row = (f64, f64, bool, Vec<(f64, usize)>);
    let (mut place, mut todo) = (HashMap::from([(*from, 0)]), vec![(*from, 3e4)]);
    let mut rows: Vec<Row> = vec![];
    // as many as are known at once
    while rows.len() < todo.len() {
        let one = |&(s, price): &(State, f64)| {
            let own = gems(&s);
            let pack = Pack::new(buyer.wearer, &buyer.cores, &own);
            let stop = 100.0 * g * pack.ln_cp();
            let Some(next) = buyer.next(own, pack, price) else {
                return (stop, 0.0, f64::INFINITY, vec![]);
            };
            let w = &buyer.book.0[next.best.way];
            let kept = count(&next.gems[0]);
            let all = types(w.base).gems.iter().zip(&w.law[BOUGHT]);
            let to = all.zip(&next.worth[0][w.base]);
            let to = to
                .filter(|x| *x.0.1 > 0.0 && *x.1 > 0.0)
                .map(|((x, p), _)| {
                    let mut s = kept;
                    s[kind(x) - 1] += 1;
                    (*p as f64, s)
                });
            let to: Vec<(f64, State)> = to.collect();
            let used: f64 = to.iter().map(|t| t.0).sum();
            let gold = (buyer.prices[0][w.base][w.rarity] + w.gold[BOUGHT]) / used;
            let to = to.into_iter().map(|t| (t.0 / used, t.1)).collect();
            (stop, gold, next.even.price, to)
        };
        let new: Vec<(f64, f64, f64, Vec<(f64, State)>)> =
            todo[rows.len()..].par_iter().map(one).collect();
        for (stop, gold, price, to) in new {
            let to = to.into_iter().map(|(p, s)| {
                let k = *place.entry(s).or_insert_with(|| {
                    todo.push((s, price));
                    todo.len() - 1
                });
                (p, k)
            });
            rows.push((stop, gold, price >= g, to.collect()));
        }
    }
    let solve = |ideal: bool| {
        let mut v: Vec<f64> = rows.iter().map(|r| r.0).collect();
        loop {
            let mut up = 0.0f64;
            for i in (0..v.len()).rev() {
                let (stop, gold, dear, to) = &rows[i];
                if to.is_empty() || !ideal && *dear {
                    continue;
                }
                let on = to.iter().map(|(p, k)| p * v[*k]).sum::<f64>() - gold;
                let new = if ideal { on.max(*stop) } else { on };
                up = up.max((new - v[i]).abs());
                v[i] = new;
            }
            if up < 1.0 {
                return v[0];
            }
        }
    };
    (solve(true), solve(false), rows.len())
}

fn main() {
    let args: Vec<f64> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let count = args[0] as usize;
    let all = Account::read();
    let who = all
        .iter()
        .find(|a| !a.held && a.character.role() == Role::Dps && a.character.cp > 5000.0);
    let (w, _, _) = worn(&who.unwrap().character);
    let mut cores = [Core::NONE; 6];
    for (k, name) in ["질서 별", "질서 달", "질서 해"]
        .iter()
        .enumerate()
        .take(count)
    {
        cores[2 - k] = w.core(name, 3);
    }
    let market = prices(&Market::korea());
    let mut sold: Prices = [[[f64::INFINITY; 3]; 3]; 2];
    (BASES.iter()).for_each(|b| sold[0][*b] = market[0][*b]);
    let book = Book::read(concat!(
        env!("HF_ROOT"),
        "/research/combat-power-gate/results/ways.bin"
    ));
    let book = Book(
        (book.0.into_par_iter())
            .filter(|w| BASES.contains(&w.base))
            .map(small)
            .collect(),
    );
    // chance of each kind, and gold
    let ways: Vec<([f64; KINDS], f64)> = (book.0.iter())
        .map(|w| {
            let mut law = [0.0; KINDS];
            let all = types(w.base).gems.iter().zip(&w.law[BOUGHT]);
            all.filter(|x| *x.1 > 0.0)
                .for_each(|(g, p)| law[kind(g) - 1] += *p as f64);
            (law, w.gold[BOUGHT] + sold[0][w.base][w.rarity])
        })
        .collect();

    let most = 4 * count + SPARE;
    let mut states = states(most);
    let ln: HashMap<State, f64> = (states.par_iter())
        .map(|s| (*s, 100.0 * Pack::new(&w, &cores, &gems(s)).ln_cp()))
        .collect();
    // from the best on, so that what a gem leads to is mostly solved before
    states.sort_by(|a, b| ln[b].total_cmp(&ln[a]));
    let place: HashMap<State, usize> = states.iter().enumerate().map(|(i, s)| (*s, i)).collect();
    // by kind, the states one more can lead to
    let next: Vec<[Vec<u32>; KINDS]> = (states.par_iter())
        .map(|s| {
            std::array::from_fn(|k| {
                let mut with = *s;
                with[k] += 1;
                if with.iter().sum::<u8>() as usize <= most {
                    return vec![place[&with] as u32];
                }
                let drop = (0..KINDS).filter(|d| *d != k && with[*d] > 0).map(|d| {
                    let mut s = with;
                    s[d] -= 1;
                    place[&s] as u32
                });
                drop.collect()
            })
        })
        .collect();
    // from nothing, from full cores of the worst kind, and of the best points at the worst willpower
    let full = |k: usize| std::array::from_fn(|i| if i == k { 4 * count as u8 } else { 0 });
    let starts: [(&str, State); 3] = [
        ("none", [0; KINDS]),
        ("poor", full(0)),
        ("middling", full(2)),
    ];
    // by start and target, the least that every 0.01% CP costs
    let gains: Vec<f64> = (0..1500).map(|k| k as f64 / 100.0).collect();
    let least: Vec<Vec<Vec<f64>>> = (starts.par_iter())
        .map(|(_, from)| {
            let of = |target: &f64| {
                let least = Least::new(&w, &cores, &gems(from), sold, &book, None);
                let (_, tags, _) = least.raise(*target, false);
                least.gold(&tags, 1.0, &gains)
            };
            [0.1, 0.2, 0.4, 0.7, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0]
                .par_iter()
                .map(of)
                .collect()
        })
        .collect();
    eprintln!("least costs known");
    for &g in &args[1..] {
        let t = Instant::now();
        // gold that CP is worth less what is paid, at best: from stopping everywhere upwards
        let value: Vec<AtomicU64> = states
            .iter()
            .map(|s| AtomicU64::new((g * ln[s]).to_bits()))
            .collect();
        let at = |i: usize| f64::from_bits(value[i].load(Relaxed));
        let over = |i: usize, now: f64| -> [f64; KINDS + 1] {
            let to = |k: usize| {
                next[i][k]
                    .iter()
                    .map(|j| at(*j as usize))
                    .fold(f64::MIN, f64::max)
            };
            std::array::from_fn(|k| {
                if k == 0 {
                    0.0
                } else {
                    (to(k - 1) - now).max(0.0)
                }
            })
        };
        // what one more gem brings, bought and cut the best way
        let net = |by: &[f64; KINDS + 1]| {
            let of = |w: &([f64; KINDS], f64)| -> f64 {
                w.0.iter().zip(&by[1..]).map(|(p, x)| p * x).sum::<f64>() - w.1
            };
            ways.iter().map(of).fold(f64::MIN, f64::max)
        };
        let mut passes = 0;
        let mut seen: Vec<[f64; KINDS + 1]> = vec![[-1.0; KINDS + 1]; states.len()];
        loop {
            passes += 1;
            let up = (seen.par_iter_mut().enumerate().with_max_len(8)).map(|(i, seen)| {
                let from = at(i);
                let by = over(i, from);
                // nothing it leads to has moved
                if by.iter().zip(seen.iter()).all(|(a, b)| (a - b).abs() < 2.0) {
                    return 0.0;
                }
                let (mut a, mut at_a) = (from, net(&by));
                if at_a > 0.0 {
                    let mut b = a + 1e-3 * at_a;
                    while (b - a).abs() > 1.0 {
                        let at_b = net(&over(i, b));
                        (a, at_a, b) = (b, at_b, b - at_b * (b - a) / (at_b - at_a));
                    }
                    a = a.max(from);
                    value[i].store(a.to_bits(), Relaxed);
                }
                *seen = over(i, a);
                a - from
            });
            let up = up.reduce(|| 0.0, f64::max);
            eprintln!("pass {passes}: {up:.0}, {:.1?}", t.elapsed());
            if up < 20.0 {
                break;
            }
        }
        let solving = t.elapsed().as_secs_f64();
        for ((name, from), least) in starts.into_iter().zip(&least) {
            // what CP is worth less what it costs at least, wherever one stops
            let saved = |c: &Vec<f64>| {
                let all = c.iter().zip(&gains).filter(|x| *x.0 < 1e11);
                all.map(|(gold, x)| g * x - gold).fold(0.0, f64::max)
            };
            let least = least.iter().map(saved).fold(f64::INFINITY, f64::min);
            let own = gems(&from);
            let start = place[&from];
            let best = at(start) - g * ln[&from];
            let cap = Cap::new(&w, &cores, &own, &sold, &book, g).most(&own);
            // how much more a gem brings if cut exactly than by the book, at first
            let by = over(start, at(start));
            let exact = (BASES.iter())
                .flat_map(|b| (0..3).map(move |r| (*b, r)))
                .map(|(b, r)| {
                    let term = table(b, &worth(b, &by)).iter().map(|x| x / UNIT).collect();
                    let mut c = Cutter::new(term, b, 2, STARTS[0].0, 1.0 / UNIT);
                    mean(&mut c, r).0 - sold[0][b][r]
                });
            let short = exact.fold(f64::MIN, f64::max) - net(&by);
            let buyer = Buyer::new(&w, cores, &own, sold, &book, RULES[0]);
            let rule = |ahead: Ahead| {
                let buyer = Buyer {
                    ahead,
                    caps: buyer.caps.clone(),
                    ..buyer
                };
                let t = Instant::now();
                let (ideal, price, count) = follow(&buyer, &from, g);
                eprintln!(
                    "{} x{}: {count} states, {:.1?}",
                    ahead.part,
                    ahead.times,
                    t.elapsed()
                );
                json!({"part": ahead.part, "times": ahead.times, "ideal stop": ideal - g * ln[&from],
                    "stop at price": price - g * ln[&from]})
            };
            let more = [0.5, 0.85, 1.0]
                .map(|part| [0.7, 1.0, 1.5, 3.0].map(|times| Ahead { part, times }));
            let few = std::env::var("FEW").is_ok();
            let more = more.into_iter().flatten().filter(|_| !few);
            let rules: Vec<Ahead> = RULES.into_iter().chain(more).collect();
            let rules: Vec<_> = rules.into_iter().map(rule).collect();
            println!(
                "{}",
                json!({"cores": count, "states": states.len(), "g": g, "from": name, "best": best, "cap": cap, "least": least,
                "book short": short, "rules": rules, "passes": passes, "solving": solving, "seconds": t.elapsed().as_secs_f64()})
            );
        }
    }
}
