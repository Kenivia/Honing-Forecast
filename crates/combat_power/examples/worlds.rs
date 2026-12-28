//! Made-up worlds with the game's pattern (cheap, quick and sure at first, dear, slow and random later), small enough to
//! solve exactly, to test ways to choose what to do next (research/combat-power-gate/README.md, "In which order").
//! `worlds <count> [seed]`: json lines. Three systems: one where the best roll is kept, one whose gains compete for places,
//! one of levels with pity; sure upgrades for the rest of the need.
use hf_cp::order::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde_json::json;
use std::io::Write;

/// a try: gold, and where it leads by chance, always to a later state
type Move = (f64, Vec<(f64, usize)>);

struct State {
    gain: usize,
    /// input left
    owned: usize,
    play: Option<Move>,
}

struct System {
    states: Vec<State>,
    /// by price and state: gain in the end, its square, gain at the end of the owned part, and the square of what is
    /// expected in the end there
    by: Vec<[Vec<f64>; 4]>,
    /// by price and state, whether a try is worth it
    on: Vec<Vec<bool>>,
}

/// what one system's input and progress are
#[derive(Clone, Copy)]
struct Given {
    owned: usize,
    /// 0 fresh to 1 nearly done
    progress: f64,
    /// gold a try where the input is owned, and with it bought
    fee: f64,
    price: f64,
}

const PRICES: usize = 49;
fn price(k: usize) -> f64 {
    2f64.powf(k as f64 * 0.25 - 6.0)
}

/// a try over states that stay as they are until something comes of it
fn until(cost: f64, to: Vec<(f64, usize)>, here: usize) -> Option<Move> {
    let on: f64 = to.iter().filter(|x| x.1 != here).map(|x| x.0).sum();
    (on > 1e-9).then(|| {
        let to = to.into_iter().filter(|x| x.1 != here);
        (cost / on, to.map(|x| (x.0 / on, x.1)).collect())
    })
}

/// Rolls of which the best is kept, or gains that find fewer and fewer places: `law` gives the chances from each step up.
fn rolls(
    g: Given,
    gains: &[usize],
    law: impl Fn(usize) -> Vec<(f64, usize)>,
    first: usize,
) -> System {
    let m = gains.len();
    let mut states = vec![];
    for left in (0..=g.owned).rev() {
        for q in 0..m {
            let here = states.len();
            let row = here - q + if left > 0 { m } else { 0 };
            let to = law(q)
                .into_iter()
                .map(|(p, q)| (p, row + q))
                .collect::<Vec<_>>();
            let play = match (left, q + 1 == m) {
                (_, true) => None,
                (0, _) => until(g.price, to, here),
                _ => Some((g.fee, to)),
            };
            states.push(State {
                gain: gains[q].saturating_sub(gains[first]),
                owned: left,
                play,
            });
        }
    }
    System::new(states, first)
}

impl System {
    fn new(mut states: Vec<State>, first: usize) -> System {
        // the start is state 0
        states[..].iter_mut().for_each(|s| {
            if let Some(p) = &mut s.play {
                p.1.iter_mut().for_each(|x| x.1 -= first);
            }
        });
        let mut s = System {
            states: states.split_off(first),
            by: vec![],
            on: vec![],
        };
        (s.by, s.on) = (0..PRICES).map(|k| s.alone(price(k))).unzip();
        s
    }

    /// the best roll of many is kept
    fn keep(rng: &mut StdRng, g: Given) -> System {
        let m = rng.random_range(5..=7);
        let mut gains = vec![0];
        for _ in 1..m {
            gains.push(gains.last().unwrap() + rng.random_range(1..=4));
        }
        let fall = rng.random_range(0.3..0.7f64);
        let p: Vec<f64> = (0..m).map(|q| fall.powi(q as i32)).collect();
        let sum: f64 = p.iter().sum();
        let law = |q: usize| {
            let same: f64 = p[..=q].iter().sum();
            let better = (q + 1..m).map(|x| (p[x] / sum, x));
            std::iter::once((same / sum, q)).chain(better).collect()
        };
        rolls(
            g,
            &gains,
            law,
            (g.progress * (m - 2) as f64).round() as usize,
        )
    }

    /// each gain leaves less room for the next
    fn places(rng: &mut StdRng, g: Given) -> System {
        let m: usize = rng.random_range(6..=9);
        let each = rng.random_range(1..=3);
        let gains: Vec<usize> = (0..m).map(|q| q * each).collect();
        let (hit, fall, two) = (
            rng.random_range(0.3..0.9f64),
            rng.random_range(0.55..0.9f64),
            rng.random_range(0.0..0.5),
        );
        let law = |q: usize| {
            let p = hit * fall.powi(q as i32);
            let jump = if q + 2 < m { two * p } else { 0.0 };
            vec![
                (1.0 - p, q),
                (p - jump, (q + 1).min(m - 1)),
                (jump, (q + 2).min(m - 1)),
            ]
        };
        rolls(
            g,
            &gains,
            law,
            (g.progress * (m - 2) as f64).round() as usize,
        )
    }

    /// levels that never fail for ever: the last try is sure
    fn levels(rng: &mut StdRng, g: Given) -> System {
        let l: usize = rng.random_range(3..=4);
        let skip = (g.progress * 4.0).round() as i32;
        let fall = rng.random_range(0.6..0.85f64);
        let each = rng.random_range(1..=4);
        let tries: Vec<(f64, usize)> = (0..l as i32)
            .map(|k| fall.powi(k + skip))
            .map(|p| (p, (1.6 / p).ceil().min(7.0) as usize))
            .collect();
        let row: usize = tries.iter().map(|t| t.1).sum::<usize>() + 1;
        let mut states = vec![];
        for left in (0..=g.owned).rev() {
            let base = states.len() + if left > 0 { row } else { 0 };
            let mut at = 0;
            for (k, (p, most)) in tries.iter().enumerate() {
                // later levels take more of the input
                let dear = 1.25f64.powi(k as i32);
                for t in 0..*most {
                    let p = if t + 1 == *most { 1.0 } else { *p };
                    let to = [(p, base + at + most), (1.0 - p, base + at + t + 1)];
                    let to = to.into_iter().filter(|x| x.0 > 0.0).collect();
                    let gold = dear * if left > 0 { g.fee } else { g.price };
                    states.push(State {
                        gain: k * each,
                        owned: left,
                        play: Some((gold, to)),
                    });
                }
                at += most;
            }
            states.push(State {
                gain: l * each,
                owned: left,
                play: None,
            });
        }
        System::new(states, 0)
    }

    /// the system by itself if CP costs so much
    fn alone(&self, price: f64) -> ([Vec<f64>; 4], Vec<bool>) {
        let n = self.states.len();
        let (mut worth, mut tries) = (vec![0.0; n], vec![false; n]);
        let mut by = [vec![0.0; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]];
        for i in (0..n).rev() {
            let s = &self.states[i];
            let gain = s.gain as f64;
            worth[i] = price * gain;
            for (b, x) in by.iter_mut().zip([gain, gain * gain, gain, gain * gain]) {
                b[i] = x;
            }
            let Some((gold, to)) = &s.play else { continue };
            let mean = |v: &[f64]| to.iter().map(|(p, j)| p * v[*j]).sum::<f64>();
            let on = mean(&worth) - gold;
            if on > worth[i] {
                (worth[i], tries[i]) = (on, true);
                by.iter_mut().for_each(|b| b[i] = mean(b));
                if s.owned == 0 {
                    // the owned part has ended here
                    (by[2][i], by[3][i]) = (gain, by[0][i].powi(2));
                }
            }
        }
        (by, tries)
    }
}

/// `System::by` for one state from a few plays instead: each goes through the owned part once and from there on twice, so that
/// what both have in common is the luck of the owned part. The same luck at every price.
fn sampled(sys: &System, from: usize, plays: u64) -> Vec<[f64; 4]> {
    let go = |mut k: usize, price: usize, to_bought: bool, rng: &mut StdRng| loop {
        let s = &sys.states[k];
        let Some((_, to)) = &s.play else { return k };
        // no try is worth it here, or the input is out
        if !sys.on[price][k] || (to_bought && s.owned == 0) {
            return k;
        }
        let mut x: f64 = rng.random();
        let next = to.iter().find(|t| {
            x -= t.0;
            x < 0.0
        });
        k = next.unwrap_or(&to[0]).1;
    };
    (0..PRICES)
        .map(|c| {
            let (mut sum, n) = ([0.0; 4], plays as f64);
            for p in 0..plays {
                let seed = |i: u64| StdRng::seed_from_u64((from as u64) << 32 | p << 2 | i);
                let half = go(from, c, true, &mut seed(0));
                let [a, b] =
                    [1, 2].map(|i| sys.states[go(half, c, false, &mut seed(i))].gain as f64);
                let mid = sys.states[half].gain as f64;
                let x = [(a + b) / 2.0, (a * a + b * b) / 2.0, mid, a * b];
                sum.iter_mut().zip(x).for_each(|(s, x)| *s += x / n);
            }
            sum
        })
        .collect()
}

struct World {
    systems: Vec<System>,
    need: usize,
    /// least gold for the rest by sure upgrades, by what is missing; and what they give by price
    sure: Vec<f64>,
    gives: Vec<f64>,
    /// joint states: how far apart a system's states are
    apart: Vec<usize>,
    size: usize,
}

/// by system, which of its parts are left: 2 both, 1 the bought one, 0 none
type Left = [usize; 3];

fn number(l: Left) -> usize {
    l[0] * 9 + l[1] * 3 + l[2]
}

impl World {
    fn new(systems: Vec<System>, need: usize, sure: Vec<f64>) -> World {
        let n: Vec<usize> = systems.iter().map(|s| s.states.len()).collect();
        let gives = (0..PRICES).map(|k| {
            let net = |x: &usize| sure[*x] - price(k) * *x as f64;
            (0..=need).min_by(|a, b| net(a).total_cmp(&net(b))).unwrap() as f64
        });
        World {
            gives: gives.collect(),
            systems,
            need,
            sure,
            apart: vec![n[1] * n[2], n[2], 1],
            size: n.iter().product(),
        }
    }

    fn at(&self, s: usize, i: usize) -> usize {
        s / self.apart[i] % self.systems[i].states.len()
    }

    fn missing(&self, s: usize) -> usize {
        let gain: usize = (0..3)
            .map(|i| self.systems[i].states[self.at(s, i)].gain)
            .sum();
        self.need.saturating_sub(gain)
    }

    fn end(&self) -> Vec<f64> {
        (0..self.size).map(|s| self.sure[self.missing(s)]).collect()
    }

    /// value with this part played before what `then` says, by the best play; `all`: on bought input too
    fn before(&self, i: usize, then: &[f64], all: bool) -> Vec<f64> {
        let (mut v, apart) = (then.to_vec(), self.apart[i]);
        let states = &self.systems[i].states;
        for k in (0..states.len()).rev() {
            let Some((gold, to)) = &states[k].play else {
                continue;
            };
            if states[k].owned == 0 && !all {
                continue;
            }
            for block in (0..self.size).step_by(apart * states.len()) {
                for s in block..block + apart {
                    let on: f64 = to.iter().map(|(p, j)| p * v[s + j * apart]).sum();
                    v[s + k * apart] = v[s + k * apart].min(gold + on);
                }
            }
        }
        v
    }

    /// changing over at will
    fn free(&self) -> f64 {
        let mut v = self.end();
        for s in (0..self.size).rev() {
            for i in 0..3 {
                let k = self.at(s, i);
                if let Some((gold, to)) = &self.systems[i].states[k].play {
                    let on: f64 = to
                        .iter()
                        .map(|(p, j)| p * v[s + (j - k) * self.apart[i]])
                        .sum();
                    v[s] = v[s].min(gold + on);
                }
            }
        }
        v[0]
    }

    /// The value by parts left, the best one next each time. `split`: which systems may be left when what is owned runs out.
    fn best(&self, split: [bool; 3]) -> Vec<Vec<f64>> {
        let mut v = vec![vec![]; 27];
        for l in 0..27 {
            let left = [l / 9, l / 3 % 3, l % 3];
            v[l] = if l == 0 {
                self.end()
            } else {
                vec![f64::INFINITY; self.size]
            };
            for i in (0..3).filter(|i| left[*i] > 0) {
                let mut then = left;
                then[i] -= if split[i] { 1 } else { left[i] };
                let on = self.before(i, &v[number(then)], left[i] == 1 || !split[i]);
                v[l].iter_mut().zip(on).for_each(|(a, b)| *a = a.min(b));
            }
        }
        v
    }

    /// what is measured of the parts left from here
    fn measured(
        &self,
        s: usize,
        left: Left,
        split: [bool; 3],
        by: &dyn Fn(usize, usize) -> Vec<[f64; 4]>,
    ) -> (Vec<(usize, bool)>, Measured) {
        let (mut parts, mut which) = (vec![], vec![]);
        for i in (0..3).filter(|i| left[*i] > 0) {
            let (sys, k) = (&self.systems[i], self.at(s, i));
            let now = sys.states[k].gain as f64;
            let all = by(i, k);
            let of = |f: &dyn Fn(&[f64; 4]) -> f64| all.iter().map(f).collect::<Vec<f64>>();
            let var = |sq: f64, mean: f64| (sq - mean * mean).max(0.0);
            if left[i] == 2 && split[i] {
                which.push((i, true));
                parts.push(Part {
                    gain: of(&|b| b[2] - now),
                    luck: of(&|b| var(b[3], b[0])),
                });
                which.push((i, false));
                parts.push(Part {
                    gain: of(&|b| b[0] - b[2]),
                    luck: of(&|b| (b[1] - b[3]).max(0.0)),
                });
            } else {
                which.push((i, false));
                parts.push(Part {
                    gain: of(&|b| b[0] - now),
                    luck: of(&|b| var(b[1], b[0])),
                });
            }
        }
        (
            which,
            Measured {
                prices: (0..PRICES).map(price).collect(),
                parts,
                sure: self.gives.clone(),
            },
        )
    }

    /// What it costs more to choose the next part so than the best way: exactly, by every way that plays can go. The parts
    /// themselves are played as if the best choices followed.
    fn dearer(
        &self,
        v: &[Vec<f64>],
        split: [bool; 3],
        start: Left,
        choose: &dyn Fn(usize, Left) -> usize,
    ) -> f64 {
        let mut mass = vec![vec![]; 27];
        mass[number(start)] = vec![0.0; self.size];
        mass[number(start)][0] = 1.0;
        let mut more = 0.0;
        for l in (1..27).rev() {
            let here = std::mem::take(&mut mass[l]);
            if here.is_empty() {
                continue;
            }
            let left = [l / 9, l / 3 % 3, l % 3];
            let some: Vec<usize> = (0..3).filter(|i| left[*i] > 0).collect();
            let on: Vec<(usize, Vec<f64>)> = some
                .iter()
                .map(|&i| {
                    let mut then = left;
                    then[i] -= if split[i] { 1 } else { left[i] };
                    (
                        number(then),
                        self.before(i, &v[number(then)], left[i] == 1 || !split[i]),
                    )
                })
                .collect();
            let mut begin: Vec<Vec<f64>> = some.iter().map(|_| vec![0.0; self.size]).collect();
            for (s, p) in here.iter().enumerate().filter(|x| *x.1 > 1e-12) {
                let worst = on.iter().map(|x| x.1[s]).fold(0.0, f64::max);
                let k = match worst > v[l][s] + 1e-9 {
                    true => some.iter().position(|i| *i == choose(s, left)).unwrap(),
                    false => 0,
                };
                more += p * (on[k].1[s] - v[l][s]);
                begin[k][s] = *p;
            }
            for ((i, (to, now)), mut p) in some.iter().zip(&on).zip(begin) {
                let then = &v[*to];
                if mass[*to].is_empty() {
                    mass[*to] = vec![0.0; self.size];
                }
                let (apart, states) = (self.apart[*i], &self.systems[*i].states);
                for k in 0..states.len() {
                    for block in (0..self.size).step_by(apart * states.len()) {
                        for s in block + k * apart..block + (k + 1) * apart {
                            if p[s] == 0.0 {
                                continue;
                            }
                            match &states[k].play {
                                Some((_, next)) if now[s] < then[s] - 1e-12 => {
                                    let mine = p[s];
                                    next.iter()
                                        .for_each(|(q, j)| p[s + (j - k) * apart] += mine * q);
                                }
                                _ => mass[*to][s] += p[s],
                            }
                        }
                    }
                }
            }
        }
        more
    }
}

/// orders for all: k best roll kept, p places, l levels; capitals are the part on owned input
const FIXED: [(&str, &str); 7] = [
    ("LKPkpl", "all owned first"),
    ("KPLkpl", "all owned first, levels last of it"),
    ("KkPpLl", "keep, places, levels"),
    ("PpKkLl", "places, keep, levels"),
    ("LKkPpl", "owned levels, keep, places, levels"),
    ("KPkpLl", "owned rolls, rolls, levels"),
    ("LlKkPp", "levels first"),
];

fn fixed(order: &str, left: Left) -> usize {
    let part = |c: char| {
        (
            "kpl".find(c.to_ascii_lowercase()).unwrap(),
            1 + c.is_uppercase() as usize,
        )
    };
    let open = |c: &char| left[part(*c).0] == part(*c).1;
    order
        .chars()
        .find(open)
        .map_or_else(|| (0..3).find(|i| left[*i] > 0).unwrap(), |c| part(c).0)
}

fn main() {
    let args: Vec<usize> = std::env::args()
        .skip(1)
        .map(|x| x.parse().unwrap())
        .collect();
    let seed = args.get(1).copied().unwrap_or(0) as u64;
    (0..args[0]).into_par_iter().with_max_len(1).for_each(|n| {
        let rng = &mut StdRng::seed_from_u64(seed << 32 | n as u64);
        let (close, mix) = (n / 3 % 2 == 1, n % 3);
        let second_is = ["places", "keep", "levels"][mix];
        let given: [Given; 3] = std::array::from_fn(|_| {
            let price = 2f64.powf(if close { rng.random_range(-0.5..1.5) } else { rng.random_range(-2.0..3.0) });
            // from a cut that costs silver to one where the input is little of it
            let fee = price * [0.0, rng.random_range(0.0..0.7)][rng.random_bool(0.75) as usize];
            let owned = [0, rng.random_range(1..=8)][rng.random_bool(0.75) as usize];
            Given { owned, progress: rng.random_range(0.0..1.0), fee, price }
        });
        let second = match mix {
            0 => System::places(rng, given[1]),
            1 => System::keep(rng, given[1]),
            _ => System::levels(rng, given[1]),
        };
        let systems = vec![System::keep(rng, given[0]), second, System::levels(rng, given[2])];
        let most: usize = systems.iter().map(|s| s.states.iter().map(|x| x.gain).max().unwrap()).sum();
        let need = ((most as f64 * rng.random_range(0.1..1.2)) as usize).max(2);
        // sure upgrades, ever dearer, in lumps
        let grows = rng.random_range(1.0..8.0f64);
        let lump = rng.random_range(1..=4);
        let mut sure = vec![0.0];
        while sure.len() <= need {
            let one = grows.powf(sure.len() as f64 / need as f64) * lump as f64;
            let last = *sure.last().unwrap();
            sure.extend(vec![last + one; lump]);
        }
        sure.truncate(need + 1);
        let w = World::new(systems, need, sure);
        let v = w.best([true; 3]);
        // nothing owned, no such part
        let start: Left = std::array::from_fn(|i| 1 + (given[i].owned > 0) as usize);
        let (gold, free) = (v[number(start)][0], w.free());
        let whole = |split| w.best(split)[number(start)][0];
        let (mut by, mut by_some) = (serde_json::Map::new(), serde_json::Map::new());
        let add_to = |to: &mut serde_json::Map<String, serde_json::Value>, name: &str, x: f64| to.insert(name.into(), json!(x));
        let mut add = |name: &str, choose: &dyn Fn(usize, Left) -> usize| {
            by.insert(name.into(), json!(w.dearer(&v, [true; 3], start, choose)));
        };
        for (order, _) in FIXED {
            add(order, &|_, left| fixed(order, left));
        }
        let exact = |i: usize, k: usize| w.systems[i].by.iter().map(|b| [0, 1, 2, 3].map(|x| b[x][k])).collect::<Vec<_>>();
        let few = |plays: u64| {
            let known = std::cell::RefCell::new(std::collections::HashMap::new());
            let w = &w;
            move |i: usize, k: usize| {
                known.borrow_mut().entry((i, k)).or_insert_with(|| sampled(&w.systems[i], k, plays)).clone()
            }
        };
        let choose = |s: usize, left: Left, split: [bool; 3], by: &dyn Fn(usize, usize) -> Vec<[f64; 4]>| {
            let (which, m) = w.measured(s, left, split, by);
            let order = m.order(w.missing(s) as f64);
            // what is owned before what is bought
            let open = |k: &&usize| which[**k].1 || left[which[**k].0] == 1 || !split[which[**k].0];
            which[*order.iter().find(open).unwrap()].0
        };
        add("most luck", &|s, left| {
            let (which, m) = w.measured(s, left, [true; 3], &exact);
            let by = m.numbers(w.missing(s) as f64);
            let open = |k: &usize| which[*k].1 || left[which[*k].0] == 1;
            which[(0..by.len()).filter(open).max_by(|a, b| by[*a].0.total_cmp(&by[*b].0)).unwrap()].0
        });
        add("rule", &|s, left| choose(s, left, [true; 3], &exact));
        for (name, plays) in [("rule, 10 plays", 10), ("rule, 30 plays", 30), ("rule, 100 plays", 100)] {
            let by = few(plays);
            add(name, &|s, left| choose(s, left, [true; 3], &by));
        }
        // only levels in two parts
        let split = [false, mix == 2, true];
        let some = w.best(split);
        let (some_split, thirty) = (some[number(start)][0], few(30));
        add_to(&mut by_some, "rule", w.dearer(&some, split, start, &|s, left| choose(s, left, split, &exact)));
        add_to(&mut by_some, "30 plays", w.dearer(&some, split, start, &|s, left| choose(s, left, split, &thirty)));
        // the ratios of the start kept to the end
        let (which, m) = w.measured(0, start, [true; 3], &exact);
        let once = m.order(w.need as f64);
        add("rule, measured once", &|_, left| {
            let open = |k: &&usize| left[which[**k].0] == 1 + which[**k].1 as usize;
            which[*once.iter().find(open).unwrap()].0
        });
        let row = json!({"n": n, "close": close, "second": second_is, "most": most, "need": need, "size": w.size, "free": free, "best": gold, "whole": whole([false; 3]),
            "levels split": some_split, "by levels split": by_some, "sure alone": w.sure[need],
            "owned": given.map(|g| g.owned), "progress": given.map(|g| g.progress), "price": given.map(|g| g.price),
            "fee": given.map(|g| g.fee / g.price), "by": by});
        writeln!(std::io::stdout().lock(), "{row}").unwrap();
    });
}
