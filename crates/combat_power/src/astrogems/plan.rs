//! What a grid can become: the best one with any number of bought gems in it, each at what it takes to buy and cut until one
//! as good comes. Anyone can follow such a plan, so a gem that makes a better one possible is worth the difference, even if
//! it adds nothing yet. By a plane that bounds CP (`Cap`), so the sides are apart.
use super::cap::Cap;
use super::packer::{Lists, enum_sets};
use super::ways::{BOUGHT, Book, types};
use super::*;

/// By base cost, the place of every gem in a table by willpower (from the most), points and its two effects (from none).
fn places() -> &'static [Vec<usize>; 3] {
    static P: std::sync::OnceLock<[Vec<usize>; 3]> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        [0, 1, 2].map(|b| {
            let least = types(b).gems.iter().map(|g| g.req).min().unwrap();
            let place = |g: &Gem| {
                let on = PAIRS[b].map(|k| g.st[k] as usize);
                (((4 - (g.req - least) as usize) * 5 + g.pt as usize - 1) * 6 + on[0]) * 6 + on[1]
            };
            types(b).gems.iter().map(place).collect()
        })
    })
}

/// the wearer's effects that a gem of a base cost can have
const PAIRS: [[usize; 2]; 3] = [[0, 1], [0, 2], [1, 2]];
const SIZE: usize = 5 * 5 * 6 * 6;

/// By way of a book, for gems at least as good as each: the chance of one, and the levels of its two effects times that.
pub struct Found {
    ways: Vec<(usize, usize, f64, [Vec<f32>; 3])>,
}

impl Found {
    pub fn new(book: &Book) -> Found {
        let of = |w: &ways::Way| {
            let mut sums = [0; 3].map(|_| vec![0f32; SIZE]);
            for ((g, p), at) in (types(w.base).gems.iter())
                .zip(&w.law[BOUGHT])
                .zip(&places()[w.base])
            {
                let on = PAIRS[w.base].map(|k| g.st[k] as f32);
                [1.0, on[0], on[1]]
                    .iter()
                    .zip(&mut sums)
                    .for_each(|(x, s)| s[*at] += p * x);
            }
            // from those exactly so to all as good
            for s in &mut sums {
                for (step, len) in [(1, 6), (6, 6), (36, 5), (180, 5)] {
                    for i in (0..SIZE).rev() {
                        if i / step % len + 1 < len {
                            s[i] += s[i + step];
                        }
                    }
                }
            }
            (w.base, w.rarity, w.gold[BOUGHT], sums)
        };
        Found {
            ways: book.0.iter().map(of).collect(),
        }
    }

    /// The most that a bought gem adds by its effects over what it takes to get, by willpower and points it has at worst.
    fn best(&self, prices: &[[f64; 3]; 3], effect: &[f64; 3]) -> Vec<(u32, u32, f64)> {
        let mut out = vec![];
        for b in 0..3 {
            let least = types(b).gems.iter().map(|g| g.req).min().unwrap();
            let mut most = [f32::MIN; SIZE];
            for (base, rarity, gold, [p, x, y]) in &self.ways {
                let cost = (gold + prices[b][*rarity]) as f32;
                if *base != b || !cost.is_finite() {
                    continue;
                }
                let [a, c] = PAIRS[b].map(|k| effect[k] as f32);
                for i in 0..SIZE {
                    let net = (a * x[i] + c * y[i] - cost) / p[i].max(1e-9);
                    most[i] = most[i].max(net);
                }
            }
            for (i, some) in most.chunks(36).enumerate() {
                let best = some.iter().copied().fold(f32::MIN, f32::max) as f64;
                out.push((least + 4 - i as u32 / 5, 1 + i as u32 % 5, best));
            }
        }
        // only those that no other is as good as in all
        let all: Vec<(u32, u32, f64)> = out.clone();
        let mut at = 0..all.len();
        out.retain(|a| {
            let i = at.next().unwrap();
            let better = |(j, b): (usize, &(u32, u32, f64))| {
                let as_good = b.0 <= a.0 && b.1 >= a.1 && b.2 >= a.2;
                j != i && as_good && (*b != *a || j < i)
            };
            !all.iter().enumerate().any(better)
        });
        out
    }
}

/// a core that may get so many more gems with so much willpower
const FREE: usize = 5;
const WILL: usize = 18;
const POINTS: usize = 21;

/// By base cost and type, gold that one more gem on a side is worth at a price of CP, by the best plan with it and without.
pub fn worth(
    cap: &Cap,
    found: &Found,
    prices: &[[f64; 3]; 3],
    side: usize,
    gems: &[Gem],
    price: f64,
) -> [Vec<f32>; 3] {
    let (cores, effect) = cap.plane(side, price);
    let bought = found.best(prices, &effect);
    // so many bought gems with so much willpower and just so many points: the most they add but for the points
    let at = |n: usize, e: usize, p: usize| (n * WILL + e) * POINTS + p;
    let mut some = vec![f64::MIN; FREE * WILL * POINTS];
    (0..WILL).for_each(|e| some[at(0, e, 0)] = 0.0);
    for n in 1..FREE {
        for &(req, pt, net) in &bought {
            for e in req as usize..WILL {
                for p in pt as usize..POINTS {
                    let x = some[at(n - 1, e - req as usize, p - pt as usize)] + net;
                    let to = &mut some[at(n, e, p)];
                    *to = to.max(x);
                }
            }
        }
    }
    let adds = |g: &Gem| (0..3).map(|k| effect[k] * g.st[k] as f64).sum::<f64>();
    // by core: with places and willpower left and points there, what it comes to at best
    let full: Vec<Vec<f64>> = (cores.iter())
        .map(|(_, by)| {
            let mut full = vec![f64::MIN; FREE * WILL * POINTS];
            for n in 0..FREE {
                for e in 0..WILL {
                    // with just so many bought ones, by the points they have
                    let more = &some[at(n, e, 0)..at(n, e, POINTS - 1) + 1];
                    for p in 0..POINTS {
                        let all = more.iter().enumerate();
                        let most = all.map(|(q, x)| x + by[(p + q).min(20)]);
                        let fewer = if n > 0 {
                            full[at(n - 1, e, p)]
                        } else {
                            f64::MIN
                        };
                        full[at(n, e, p)] = most.fold(fewer, f64::max);
                    }
                }
            }
            full
        })
        .collect();
    let lists: Vec<Lists> = (cores.iter().zip(&full))
        .map(|((energy, _), full)| {
            let mut sets = enum_sets(*energy, gems);
            for s in sets.iter_mut() {
                let left = at(4 - s.n as usize, (energy - s.e) as usize, s.pt as usize);
                let own = |i: usize| s.m >> i & 1 == 1;
                let own = (0..gems.len()).filter(|i| own(*i)).map(|i| adds(&gems[i]));
                s.v = own.sum::<f64>() + full[left];
            }
            sets.sort_unstable_by(|a, b| b.v.total_cmp(&a.v));
            Lists::new(sets, gems.len())
        })
        .collect();
    let mut out = [0, 1, 2].map(|b| vec![0f32; types(b).gems.len()]);
    if cores.is_empty() {
        return out;
    }
    // the best of the other cores without some gems, if over something
    let others = |c: usize, used: u128, over: f64| -> f64 {
        let o: Vec<&Lists> = (0..cores.len())
            .filter(|x| *x != c)
            .map(|x| &lists[x])
            .collect();
        match o[..] {
            [] => 0.0,
            [a] => a.sets[a.without(used)].v,
            _ => packer::best_pair(o[0], o[1], used, over).0,
        }
    };
    // by willpower and points of one more gem, what the side comes to but for its effects
    let first = &lists[0].sets;
    let tried = first.iter().take(20);
    let mut without = tried
        .map(|s| s.v + others(0, s.m, f64::MIN))
        .fold(f64::MIN, f64::max);
    // too little for any effects to make up for
    let most = 5.0 * (effect.iter().sum::<f64>() - effect.iter().copied().fold(f64::MAX, f64::min));
    let mut with = vec![without - most; 11 * 6];
    for (c, list) in lists.iter().enumerate() {
        let energy = cores[c].0;
        let rest: Vec<&Lists> = (0..cores.len())
            .filter(|x| *x != c)
            .map(|x| &lists[x])
            .collect();
        for s in &list.sets {
            // the others at most, each as if it had all that is left to itself
            let most: f64 = rest.iter().map(|l| l.sets[l.without(s.m)].v).sum();
            let own = s.v - full[c][at(4 - s.n as usize, (energy - s.e) as usize, s.pt as usize)];
            // what it could come to with one more, and whether that is any better than what is known
            let mut better = [(0, 0.0); 66];
            let mut count = 0;
            if s.n < 4 {
                for (k, known) in with.iter().enumerate() {
                    let (req, pt) = (k as u32 / 6, k % 6);
                    if req < 3 || pt == 0 || s.e + req > energy {
                        continue;
                    }
                    let left = (energy - s.e - req) as usize;
                    let v = own + full[c][at(3 - s.n as usize, left, (s.pt as usize + pt).min(20))];
                    if v + most > *known {
                        better[count] = (k, v);
                        count += 1;
                    }
                }
            }
            if count == 0 && s.v + most <= without {
                continue;
            }
            // what the others have to come to for any of that
            let least = better[..count].iter().map(|(k, v)| with[*k] - v);
            let least = least.fold(without - s.v, f64::min);
            let rest = others(c, s.m, least);
            if rest <= least {
                continue;
            }
            without = without.max(s.v + rest);
            for (k, v) in &better[..count] {
                with[*k] = with[*k].max(v + rest);
            }
        }
    }

    for (b, out) in out.iter_mut().enumerate() {
        for (g, x) in types(b).gems.iter().zip(out) {
            let v = with[(g.req * 6 + g.pt) as usize] + adds(g) - without;
            *x = if v > 1e-3 { v as f32 } else { 0.0 };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::ways::Way;
    use super::*;
    use crate::astrogems::tests::{cores, wearer};
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    /// two small cores: every choice of own gems for each, filled up with bought ones in every way
    #[test]
    fn worth_is_by_the_best_of_all_plans() {
        let w = wearer(Role::Dps);
        let mut rng = StdRng::seed_from_u64(3);
        for turn in 0..3 {
            let mut book = Book::default();
            for base in 0..2 {
                let n = types(base).gems.len();
                let mut law: Vec<f32> = (0..n).map(|_| rng.random::<f32>().powi(12)).collect();
                let sum: f32 = law.iter().sum();
                law.iter_mut().for_each(|p| *p /= sum);
                book.0.push(Way {
                    base,
                    rarity: 0,
                    law: std::array::from_fn(|_| law.clone()),
                    gold: [5000.0; 5],
                });
            }
            let mut on = cores(&w, 0);
            on[2..].fill(Core::NONE);
            let mut prices = [[[f64::INFINITY; 3]; 3]; 2];
            (prices[0][0][0], prices[0][1][0]) = (2e4, 3e4);
            let none = [vec![], vec![]];
            let cap = Cap::new(&w, &on, &none, &prices, &book, 1e6);
            let gem = |rng: &mut StdRng| {
                let all = &types(rng.random_range(0..2)).gems;
                all[rng.random_range(0..all.len())]
            };
            let gems: Vec<Gem> = (0..4).map(|_| gem(&mut rng)).collect();
            let price = [3e5, 1e6, 4e6][turn];
            let found = Found::new(&book);
            let worth = worth(&cap, &found, &prices[0], 0, &gems, price);
            let (plane, effect) = cap.plane(0, price);
            // no use of those that never pay
            let mut bought = found.best(&prices[0], &effect);
            bought.retain(|b| b.2 > -1e6);
            let best = |gems: &[Gem]| -> f64 {
                let by = |core: &(u32, [f64; 21]), mask: usize| -> f64 {
                    let own = gems.iter().enumerate().filter(|(i, _)| mask >> i & 1 == 1);
                    let (mut n, mut left, mut pt, mut v) = (0, core.0 as i32, 0, 0.0);
                    for (_, g) in own {
                        (n, left, pt) = (n + 1, left - g.req as i32, pt + g.pt as usize);
                        v += (0..3).map(|k| effect[k] * g.st[k] as f64).sum::<f64>();
                    }
                    if n > 4 || left < 0 {
                        return f64::MIN;
                    }
                    fn fill(
                        core: &[f64; 21],
                        some: &[(u32, u32, f64)],
                        (n, left, pt, v): (usize, i32, usize, f64),
                    ) -> f64 {
                        let mut most = v + core[pt.min(20)];
                        for (i, (req, more, net)) in some.iter().enumerate().filter(|_| n < 4) {
                            if *req as i32 <= left {
                                let to = (n + 1, left - *req as i32, pt + *more as usize, v + net);
                                most = most.max(fill(core, &some[i..], to));
                            }
                        }
                        most
                    }
                    fill(&core.1, &bought, (n, left, pt, v))
                };
                let all = 1 << gems.len();
                let each = |c: usize| (0..all).map(|m| by(&plane[c], m)).collect::<Vec<f64>>();
                let (a, b) = (each(0), each(1));
                let pairs = (0..all).flat_map(|i| (0..all).map(move |j| (i, j)));
                let pairs = pairs.filter(|(i, j)| i & j == 0);
                pairs.map(|(i, j)| a[i] + b[j]).fold(f64::MIN, f64::max)
            };
            let without = best(&gems);
            for _ in 0..12 {
                let (base, k) = (rng.random_range(0..2), rng.random_range(0..900));
                let mut more = gems.clone();
                more.push(types(base).gems[k]);
                let right = best(&more) - without;
                let is = worth[base][k] as f64;
                assert!((is - right).abs() < 2.0 + 1e-5 * price, "{is} for {right}");
            }
        }
    }
}
