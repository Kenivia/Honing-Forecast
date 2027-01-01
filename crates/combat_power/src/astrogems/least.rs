//! The least that a better grid costs, however gems are bought and cut (research/theory/problem.tex, section 8.4; Lean:
//! `Places.lean`). Give every finished gem a price such that no uncut one is worth more than it costs. Then who ends with
//! some new gems has paid their prices at least, on average, so a gain costs no less than the cheapest real grid that
//! has it. `Cap` lets every place be filled as saves most at one price of CP; this asks for real gems in real cores, by
//! gain. Which prices make a gain dearest is a game (`Least::raise`), and any that are fair bound all gains.
//!
//! % CP is counted by a plane over it (`packer::Plane`), a gem's effects up to the edge of its kind, all rounded up.
use super::buy::{Prices, STARTS, UNIT, mean};
use super::cut::Cutter;
use super::packer::{Pack, Plane};
use super::ways::{BOUGHT, Book, table, types};
use super::*;
use rayon::prelude::*;

/// % CP a step
const FINE: f64 = 0.0075;
/// kinds of gem told apart by effects, for the same willpower and points
const EFFECTS: usize = 32;
/// most willpower and points of a core, and gems in it
const WILL: usize = 17;
const POINTS: usize = 20;
const PLACES: usize = 4;
const NEVER: f32 = 1e12;
/// gold that the program over prices counts in
const TELL: f64 = 1e4;

/// gems taken as one: willpower, points, effects in steps of CP
#[derive(Clone, Copy, PartialEq, Debug)]
struct Kind {
    req: usize,
    pt: usize,
    effects: usize,
}

/// Gold for being at least so good: at most this willpower, points and effects from these on (as a part of the most
/// there is); or by effects and points less willpower at some rates, over so much.
#[derive(Clone, Copy, Debug)]
enum Premium {
    From(usize, usize, f64),
    Over([f64; 3]),
}

/// points of the cores and effect levels where the plane touches
pub type Touch = ([usize; 6], [u32; 3]);

/// prices of a side: of every kind, and of every owned gem, which may then be used more than once
#[derive(Clone, Debug)]
pub struct Tags {
    pub kinds: Vec<f64>,
    pub owned: Vec<f64>,
}

/// how often each is used
type Used = Tags;

pub struct Least<'a> {
    kinds: Vec<Kind>,
    /// by base and type, its kind
    of: [Vec<usize>; 3],
    /// mean effect levels of the gems of a kind
    levels: Vec<[f64; 3]>,
    own: [Vec<Gem>; 2],
    /// what of each core's points and all levels the plane touches at
    pub touch: Touch,
    owned: [Vec<Kind>; 2],
    /// willpower and steps of CP by points
    cores: [(usize, [usize; POINTS + 1]); 6],
    /// ln CP without the orb, and what the plane leaves out
    ln: f64,
    k: f64,
    /// steps that rounding adds to what is worn
    off: f64,
    orb: f64,
    prices: Prices,
    /// by way of the book, chance of each kind
    laws: Vec<Vec<f32>>,
    book: &'a Book,
}

/// The cheapest fill of cores of a side: by gems, willpower, points and effects, exactly so much.
struct Fill {
    long: usize,
    gold: Vec<f32>,
}

impl Fill {
    fn at(&self, n: usize, will: usize, pt: usize) -> usize {
        ((n * (WILL + 1) + will) * (POINTS + 1) + pt) * self.long
    }

    fn new(items: &[(Kind, f32)]) -> Fill {
        let most = items.iter().map(|i| i.0.effects).max().unwrap_or(0);
        let long = PLACES * most + 1;
        let mut f = Fill {
            long,
            gold: vec![NEVER; (PLACES + 1) * (WILL + 1) * (POINTS + 1) * long],
        };
        f.gold[0] = 0.0;
        for n in 0..PLACES {
            let next = f.at(n + 1, 0, 0);
            let (from, to) = f.gold.split_at_mut(next);
            for will in 0..=WILL {
                for pt in 0..=POINTS {
                    let at = (will * (POINTS + 1) + pt) * long;
                    let row = &from[next - (WILL + 1) * (POINTS + 1) * long + at..][..n * most + 1];
                    if row.iter().all(|x| *x >= NEVER) {
                        continue;
                    }
                    for (k, gold) in items {
                        if will + k.req > WILL || pt + k.pt > POINTS {
                            continue;
                        }
                        let into = ((will + k.req) * (POINTS + 1) + pt + k.pt) * long + k.effects;
                        for (t, x) in to[into..][..row.len()].iter_mut().zip(row) {
                            let x = x + gold;
                            *t = if x < *t { x } else { *t };
                        }
                    }
                }
            }
        }
        f
    }

    /// least gold by steps of CP in a core, and where it is
    fn core(&self, (will, gives): &(usize, [usize; POINTS + 1])) -> (Vec<f32>, Vec<u32>) {
        let long = gives.iter().max().unwrap() + self.long;
        let mut out = (vec![NEVER; long], vec![0; long]);
        for n in 0..=PLACES {
            for w in 0..=*will {
                for (pt, give) in gives.iter().enumerate() {
                    let at = self.at(n, w, pt);
                    for (e, gold) in self.gold[at..][..self.long].iter().enumerate() {
                        if *gold < out.0[give + e] {
                            (out.0[give + e], out.1[give + e]) = (*gold, (at + e) as u32);
                        }
                    }
                }
            }
        }
        out
    }

    /// which items a place in `gold` is made of
    fn items(&self, items: &[(Kind, f32)], mut place: usize) -> Vec<usize> {
        let mut out = vec![];
        loop {
            let (rest, e) = (place / self.long, place % self.long);
            let (rest, pt) = (rest / (POINTS + 1), rest % (POINTS + 1));
            let (n, will) = (rest / (WILL + 1), rest % (WILL + 1));
            if n == 0 {
                return out;
            }
            let gold = self.gold[place];
            let from = |k: &Kind| self.at(n - 1, will - k.req, pt - k.pt) + e - k.effects;
            let fits = |k: &Kind| k.req <= will && k.pt <= pt && k.effects <= e;
            let off = |i: &usize| {
                let (k, price) = &items[*i];
                if fits(k) {
                    (self.gold[from(k)] + price - gold).abs()
                } else {
                    NEVER
                }
            };
            let i = (0..items.len())
                .min_by(|a, b| off(a).total_cmp(&off(b)))
                .unwrap();
            out.push(i);
            place = from(&items[i].0);
        }
    }
}

/// least sum of one from each, by the sum of their places
fn joined(a: &[f32], b: &[f32]) -> Vec<f32> {
    let mut out = vec![NEVER; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate().filter(|x| *x.1 < NEVER) {
        for (o, y) in out[i..].iter_mut().zip(b) {
            let s = x + y;
            *o = if s < *o { s } else { *o };
        }
    }
    out
}

impl<'a> Least<'a> {
    pub fn new(
        wearer: &Wearer,
        cores: &[Core; 6],
        own: &[Vec<Gem>; 2],
        prices: Prices,
        book: &'a Book,
        touch: Option<Touch>,
    ) -> Least<'a> {
        let pack = Pack::new(wearer, cores, own);
        let touch = touch.unwrap_or((pack.points(), pack.levels()));
        let core = (0..6).fold([0.0; 6], |a, c| add(a, cores[c].stats[touch.0[c]]));
        let plane = Plane::new(wearer, cores, touch.1, core);
        let steps = |x: f64| (100.0 * x / FINE).round().max(0.0) as usize;
        let effects = |g: &Gem| (0..3).map(|k| plane.w[k] * g.st[k] as f64).sum::<f64>();
        // near ones are one, with the mean of the gems that cutting gives
        let all = (0..3).flat_map(|b| &types(b).gems);
        let most = all.map(effects).fold(0.0, f64::max);
        let mut keys: Vec<(usize, usize, usize)> = vec![];
        let of = [0, 1, 2].map(|b| {
            let mut place = |g: &Gem| {
                let near = (effects(g) / most * EFFECTS as f64 - 1e-9).ceil() as usize;
                let key = (g.req as usize, g.pt as usize, near);
                keys.iter().position(|x| *x == key).unwrap_or_else(|| {
                    keys.push(key);
                    keys.len() - 1
                })
            };
            types(b).gems.iter().map(&mut place).collect::<Vec<usize>>()
        });
        let mut sum = vec![([0.0; 3], 1e-300); keys.len()];
        for w in &book.0 {
            let gems = types(w.base).gems.iter().zip(&w.law[BOUGHT]);
            for ((g, p), k) in gems.zip(&of[w.base]) {
                (0..3).for_each(|i| sum[*k].0[i] += *p as f64 * g.st[i] as f64);
                sum[*k].1 += *p as f64;
            }
        }
        let levels: Vec<[f64; 3]> = sum.iter().map(|x| x.0.map(|y| y / x.1)).collect();
        let kinds: Vec<Kind> = (keys.iter().zip(&levels))
            .map(|((req, pt, near), l)| {
                // one that never comes has the most it could
                let mean = match l.iter().sum::<f64>() > 0.0 || *near == 0 {
                    true => (0..3).map(|k| plane.w[k] * l[k]).sum(),
                    false => most * *near as f64 / EFFECTS as f64,
                };
                Kind {
                    req: *req,
                    pt: *pt,
                    effects: steps(mean),
                }
            })
            .collect();
        let exact = |g: &Gem| Kind {
            req: g.req as usize,
            pt: g.pt as usize,
            effects: steps(effects(g)),
        };
        let laws = book.0.iter().map(|w| {
            let mut law = vec![0.0; kinds.len()];
            (w.law[BOUGHT].iter().zip(&of[w.base])).for_each(|(p, k)| law[*k] += p);
            law
        });
        let gives =
            |c: usize| -> [usize; POINTS + 1] { std::array::from_fn(|p| steps(plane.cv[c][p])) };
        // by how much what is worn is off by rounding: so are most grids like it
        let (points, used) = (pack.points(), pack.used());
        let exactly = (0..6).map(|c| plane.cv[c][points[c]]).sum::<f64>()
            + used.iter().flatten().map(effects).sum::<f64>();
        let rounded = (0..6).map(|c| gives(c)[points[c]]).sum::<usize>()
            + used
                .iter()
                .flatten()
                .map(|g| exact(g).effects)
                .sum::<usize>();
        Least {
            levels,
            off: rounded as f64 - 100.0 * exactly / FINE,
            own: own.clone(),
            touch,
            laws: laws.collect(),
            owned: [0, 1].map(|h| own[h].iter().map(exact).collect()),
            cores: std::array::from_fn(|c| (cores[c].energy as usize, gives(c))),
            ln: (pack.ln_cp().exp() - wearer.orb).ln(),
            k: plane.k,
            orb: wearer.orb,
            kinds,
            of,
            prices,
            book,
        }
    }

    /// steps of the plane that a gain in % CP takes at least
    fn need(&self, gain: f64) -> usize {
        let to = (self.ln.exp() + self.orb) * (gain / 100.0).exp() - self.orb;
        (100.0 * (to.ln() - self.k) / FINE + self.off)
            .round()
            .max(0.0) as usize
    }

    /// How far prices are from fair: the most that a way of the book gives for its gold, and which.
    fn unfair(&self, side: usize, price: &[f32]) -> (f64, usize) {
        let of = |(i, law): (usize, &Vec<f32>)| {
            let w = &self.book.0[i];
            let gold = self.prices[side][w.base][w.rarity] + w.gold[BOUGHT];
            (sum(law, price) / gold, i)
        };
        let all = self.laws.iter().enumerate().map(of);
        all.fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a })
    }

    /// Least gold by gain at these prices, at each of `gains`; and for the last of them what is used.
    fn cheapest(&self, tags: &[Tags; 2], gains: &[f64]) -> (Vec<f64>, [Used; 2], [usize; 6]) {
        let items: [Vec<(Kind, f32)>; 2] = [0, 1].map(|h| {
            let new = self.kinds.iter().zip(&tags[h].kinds);
            let own = self.owned[h].iter().zip(&tags[h].owned);
            new.chain(own).map(|(k, p)| (*k, *p as f32)).collect()
        });
        let fills = [0, 1].map(|h| Fill::new(&items[h]));
        let cores: Vec<_> = (0..6).map(|c| fills[c / 3].core(&self.cores[c])).collect();
        let mut sums = vec![cores[0].0.clone()];
        for c in &cores[1..] {
            sums.push(joined(sums.last().unwrap(), &c.0));
        }
        let paid: f64 = tags.iter().flat_map(|t| &t.owned).sum();
        // at least so much
        let all = sums.last().unwrap();
        let least = |gain: f64| {
            let from = self.need(gain);
            let on = all.iter().enumerate().skip(from);
            let (at, gold) = on.fold((0, NEVER), |a, (i, x)| if *x < a.1 { (i, *x) } else { a });
            (at, gold as f64 - paid)
        };
        let gold = gains.iter().map(|g| least(*g).1).collect();
        let mut used = [0, 1].map(|h| Tags {
            kinds: vec![0.0; self.kinds.len()],
            owned: vec![0.0; self.owned[h].len()],
        });
        let mut points = [0; 6];
        let mut at = least(*gains.last().unwrap()).0;
        for c in (0..6).rev() {
            let mine = &cores[c].0;
            let of = |i: &usize| match c {
                0 => {
                    if *i == at {
                        0.0
                    } else {
                        NEVER
                    }
                }
                _ => match at.checked_sub(*i).and_then(|k| sums[c - 1].get(k)) {
                    Some(x) => x + mine[*i],
                    None => NEVER,
                },
            };
            let i = match c {
                0 => at,
                _ => (0..mine.len())
                    .min_by(|a, b| of(a).total_cmp(&of(b)))
                    .unwrap(),
            };
            at -= i;
            let h = c / 3;
            for k in fills[h].items(&items[h], cores[c].1[i] as usize) {
                points[c] += items[h][k].0.pt;
                match k.checked_sub(self.kinds.len()) {
                    None => used[h].kinds[k] += 1.0,
                    Some(o) => used[h].owned[o] += 1.0,
                }
            }
        }
        (gold, used, points)
    }

    /// what a premium is by kind, 0 to 1
    fn shape(&self, p: &Premium) -> Vec<f64> {
        let most = self.kinds.iter().map(|k| k.effects).max().unwrap() as f64;
        let of = |k: &Kind| {
            let e = k.effects as f64 / most;
            match *p {
                Premium::From(req, pt, least) => {
                    (k.req <= req && k.pt >= pt && e >= least) as u8 as f64
                }
                Premium::Over([by_point, by_will, over]) => {
                    (e + by_point * k.pt as f64 - by_will * k.req as f64 - over).max(0.0)
                }
            }
        };
        let all: Vec<f64> = self.kinds.iter().map(of).collect();
        let high = all.iter().copied().fold(0.0, f64::max);
        all.into_iter()
            .map(|x| if high > 0.0 { x / high } else { 0.0 })
            .collect()
    }

    /// Fair prices that make this gain in % CP dear, by the book, what it costs at them, and points and effect levels
    /// of the grids that have it. A price is a sum of premiums. The cheapest grid and the best ways to cut at some prices
    /// tell how far others can be better at most; the next are the best by all told so far, not too far from the best
    /// found (a proximal bundle method). Premiums like those in use are added as it goes.
    pub fn raise(&self, gain: f64, log: bool) -> (f64, [Tags; 2], Touch) {
        let mut premiums: Vec<Premium> = vec![];
        for req in 3..=9 {
            for pt in 1..=5 {
                premiums.extend((0..5).map(|k| Premium::From(req, pt, k as f64 / 6.0)));
            }
        }
        for by_point in [0.0, 0.1, 0.2, 0.4, 0.8] {
            for by_will in [0.0, 0.05, 0.15, 0.4] {
                let (low, high) = (
                    by_point - 9.0 * by_will,
                    1.0 + 5.0 * by_point - 3.0 * by_will,
                );
                let over = |k: usize| low + (high - low) * k as f64 / 8.0;
                premiums.extend((0..8).map(|k| Premium::Over([by_point, by_will, over(k)])));
            }
        }
        let mut basis: Vec<Vec<f64>> = vec![];
        let mut kept = vec![];
        for p in &premiums {
            let shape = self.shape(p);
            // those that tell the same kinds apart are one
            if shape.iter().any(|x| *x > 0.0) && !basis.contains(&shape) {
                (basis.push(shape), kept.push(*p));
            }
        }
        let mut premiums = kept;
        // by side: gold of every premium, and prices of owned gems
        let alone = |h: usize, b: &Vec<f64>| {
            let price: Vec<f32> = b.iter().map(|x| *x as f32).collect();
            (1.0 / self.unfair(h, &price).0).min(1e7)
        };
        let mut size: [Vec<f64>; 2] = [0, 1].map(|h| basis.iter().map(|b| alone(h, b)).collect());
        // to begin with, every premium at a like part of what would be fair by itself
        let mut now: [[Vec<f64>; 2]; 2] = [0, 1].map(|h| {
            let part = 1.0 / basis.len() as f64;
            [
                size[h].iter().map(|x| part * x).collect(),
                vec![0.0; self.owned[h].len()],
            ]
        });
        let tags = |now: &[[Vec<f64>; 2]; 2], basis: &[Vec<f64>]| {
            [0, 1].map(|h| {
                let mut kinds = vec![0.0; self.kinds.len()];
                for (b, x) in basis.iter().zip(&now[h][0]).filter(|x| *x.1 != 0.0) {
                    kinds.iter_mut().zip(b).for_each(|(o, b)| *o += x * b);
                }
                Tags {
                    kinds,
                    owned: now[h][1].clone(),
                }
            })
        };
        let mut ways: Vec<(usize, usize)> = vec![];
        let mut grids: Vec<[Used; 2]> = vec![];
        let mut best = (f64::NEG_INFINITY, now.clone());
        let mut hold = 1.0;
        let mut seen = (0.0, [0.0; 6], [0.0; 3]);
        // first only the prices of owned gems move, then all, then with premiums added
        for (stage, rounds) in [20, 60, 30, 30, 30].into_iter().enumerate() {
            if stage >= 2 {
                let all: f64 = best.1.iter().flat_map(|x| &x[0]).sum();
                let used = |k: &usize| (0..2).any(|h| best.1[h][0][*k] > 3e-3 * all);
                let near = 0.5f64.powi(stage as i32 - 1);
                let mut more: Vec<Premium> = vec![];
                for p in (0..premiums.len()).filter(used).map(|k| premiums[k]) {
                    if let Premium::Over([a, b, c]) = p {
                        for off in [-1.0, 1.0] {
                            more.push(Premium::Over([a, b, c + off * near * 0.12]));
                            more.push(Premium::Over([(a + off * near * 0.1).max(0.0), b, c]));
                            more.push(Premium::Over([a, (b + off * near * 0.08).max(0.0), c]));
                        }
                    }
                }
                // those of no use make room
                let keep: Vec<usize> = (0..premiums.len()).filter(used).collect();
                premiums = keep.iter().map(|k| premiums[*k]).collect();
                basis = keep.iter().map(|k| basis[*k].clone()).collect();
                for h in [0, 1] {
                    size[h] = keep.iter().map(|k| size[h][*k]).collect();
                    best.1[h][0] = keep.iter().map(|k| best.1[h][0][*k]).collect();
                }
                for p in more {
                    let shape = self.shape(&p);
                    if shape.iter().any(|x| *x > 0.0) && !basis.contains(&shape) {
                        for h in [0, 1] {
                            size[h].push(alone(h, &shape));
                            best.1[h][0].push(0.0);
                        }
                        (basis.push(shape), premiums.push(p));
                    }
                }
                // what little was dropped may have lowered it
                best.0 = f64::NEG_INFINITY;
                now = best.1.clone();
                hold = 0.1;
            }
            let n = basis.len();
            let from = [1, 1 + n + self.owned[0].len()];
            let count = from[1] + n + self.owned[1].len();
            let short = |of: &dyn Fn(usize) -> f64| -> Vec<f64> {
                let all = (0..self.kinds.len()).map(|k| (k, of(k)));
                let some: Vec<(usize, f64)> = all.filter(|x| x.1 != 0.0).collect();
                (basis.iter())
                    .map(|b| some.iter().map(|(k, x)| b[*k] * x).sum())
                    .collect()
            };
            // rows of A x <= b, the first unknown being the gold
            let grid = |used: &[Used; 2]| -> Vec<(usize, f64)> {
                let mut row = vec![(0, 1.0)];
                for h in [0, 1] {
                    let kinds = short(&|k| -used[h].kinds[k]).into_iter();
                    let all = kinds.chain(used[h].owned.iter().map(|u| 1.0 - u));
                    row.extend(all.enumerate().map(|(k, x)| (from[h] + k, x)));
                }
                row
            };
            let way = |(h, i): &(usize, usize)| -> Vec<(usize, f64)> {
                let w = &self.book.0[*i];
                let gold = self.prices[*h][w.base][w.rarity] + w.gold[BOUGHT];
                let law = short(&|k| self.laws[*i][k] as f64 * TELL / gold);
                law.into_iter()
                    .enumerate()
                    .map(|(k, p)| (from[*h] + k, p))
                    .collect()
            };
            let mut of_grids: Vec<_> = grids.iter().map(&grid).collect();
            let mut of_ways: Vec<_> = ways.iter().map(&way).collect();
            for round in 0..rounds {
                let told = tags(&now, &basis);
                let mut unfair = 0.0f64;
                for h in [0, 1] {
                    let price: Vec<f32> = told[h].kinds.iter().map(|x| *x as f32).collect();
                    for (by, i) in self.each(h, &price) {
                        unfair = unfair.max(by);
                        if by > 0.98 && !ways.contains(&(h, i)) {
                            ways.push((h, i));
                            of_ways.push(way(&(h, i)));
                        }
                    }
                }
                let (gold, used, points) = self.cheapest(&told, &[gain]);
                let gold = gold[0] / unfair;
                // the grids that come up in the end, for a plane that touches there
                if stage > 1 {
                    seen.0 += 1.0;
                    (0..6).for_each(|c| seen.1[c] += points[c] as f64);
                    for h in [0, 1] {
                        let new = used[h].kinds.iter().zip(self.levels.iter().copied());
                        let own = self.own[h].iter().map(|g| g.st.map(|x| x as f64));
                        for (u, l) in new.chain(used[h].owned.iter().zip(own)) {
                            (0..3).for_each(|i| seen.2[i] += u * l[i]);
                        }
                    }
                }
                let better = gold > best.0 + 1.0;
                if better {
                    let fair = now
                        .clone()
                        .map(|x| x.map(|y| y.iter().map(|z| z / unfair).collect()));
                    best = (gold, fair);
                }
                hold *= if better { 0.8 } else { 1.02 };
                of_grids.push(grid(&used));
                grids.push(used);
                let mut rows: Vec<(Vec<(usize, f64)>, f64)> = vec![];
                rows.extend(of_grids.iter().map(|g| (g.clone(), 0.0)));
                rows.extend(of_ways.iter().map(|w| (w.clone(), 1.0)));
                rows.extend((1..count).map(|k| (vec![(k, -1.0)], 0.0)));
                // away from the best by parts of the size of a price
                let (mut pull, mut want) = (vec![0.0], vec![1.0]);
                for h in [0, 1] {
                    let near = best.1[h][0].iter().chain(&best.1[h][1]);
                    let sizes = size[h].iter().map(|s| (s / 10.0, true));
                    let sizes = sizes.chain(self.owned[h].iter().map(|_| (1e5, false)));
                    for (x, (s, new)) in near.zip(sizes) {
                        let hold = match (stage, new) {
                            (0, true) => 1e6,
                            (0, false) => 1e-3,
                            _ => hold,
                        };
                        pull.push(hold * (TELL / s).powi(2));
                        want.push(pull.last().unwrap() * x / TELL);
                    }
                }
                let x = solve(&want, &pull, &rows);
                if log && round + 1 == rounds {
                    eprintln!(
                        "stage {stage}: at least {:.0}, hoped for {:.0}; {n} premiums, {} grids, {} ways, hold {hold:.3}",
                        best.0,
                        x[0] * TELL,
                        grids.len(),
                        ways.len()
                    );
                }
                for h in [0, 1] {
                    let mut mine = x[from[h]..].iter().map(|x| (x * TELL).max(0.0));
                    now[h] = [
                        mine.by_ref().take(n).collect(),
                        mine.take(self.owned[h].len()).collect(),
                    ];
                }
                if x[0] * TELL < 1.002 * best.0 && round > 5 {
                    break;
                }
            }
        }
        let touch = (
            seen.1.map(|x| (x / seen.0).round() as usize),
            seen.2.map(|x| (x / seen.0).round() as u32),
        );
        (best.0, tags(&best.1, &basis), touch)
    }

    /// by kind of uncut gem, how much its best way gives for its gold, and which that is
    fn each(&self, side: usize, price: &[f32]) -> Vec<(f64, usize)> {
        let mut best = vec![(0.0, 0); 9];
        for (i, law) in self.laws.iter().enumerate() {
            let w = &self.book.0[i];
            let gold = self.prices[side][w.base][w.rarity] + w.gold[BOUGHT];
            let by = sum(law, price) / gold;
            let at = &mut best[3 * w.base + w.rarity];
            if by > at.0 {
                *at = (by, i);
            }
        }
        best
    }

    /// The part of these prices that is fair for sure, not by the book: with the cuts solved.
    pub fn certain(&self, tags: &[Tags; 2]) -> f64 {
        let of = |(h, base): (usize, usize)| {
            let mut part = 1.0;
            loop {
                let worth: Vec<f64> = (self.of[base].iter())
                    .map(|k| part * tags[h].kinds[*k] / UNIT)
                    .collect();
                let mut c = Cutter::new(table(base, &worth), base, 2, STARTS[0].0, 1.0 / UNIT);
                // over its price it falls ever slower: steps never go too far
                let less = (0..3)
                    .filter(|r| self.prices[h][base][*r].is_finite())
                    .map(|r| {
                        let (net, gold) = mean(&mut c, r);
                        let over = net - self.prices[h][base][r];
                        if over > 1.0 { over / (net + gold) } else { 0.0 }
                    });
                let less = less.fold(0.0, f64::max);
                if less == 0.0 {
                    return part;
                }
                part *= 1.0 - 1.001 * less;
            }
        };
        let all: Vec<(usize, usize)> = (0..6).map(|i| (i / 3, i % 3)).collect();
        all.into_iter().map(of).fold(1.0, f64::min)
    }

    /// % CP to gold at this part of these prices
    pub fn gold(&self, tags: &[Tags; 2], part: f64, gains: &[f64]) -> Vec<f64> {
        let gold = self.cheapest(tags, gains).0;
        gold.into_iter().map(|x| (part * x).max(0.0)).collect()
    }
}

/// The least that gains of these many % CP by gems cost, at prices that make each of `targets` dear: a curve for each.
pub fn curves(
    (wearer, cores, own): (&Wearer, &[Core; 6], &[Vec<Gem>; 2]),
    prices: Prices,
    book: &Book,
    targets: &[f64],
    gains: &[f64],
) -> Vec<Vec<f64>> {
    let of = |target: &f64| {
        let first = Least::new(wearer, cores, own, prices, book, None);
        let (gold, tags, touch) = first.raise(*target, false);
        // the plane once more, where the grids are that have it
        let again = Least::new(wearer, cores, own, prices, book, Some(touch));
        let (more, others, _) = again.raise(*target, false);
        let (least, tags) = if more > gold {
            (again, others)
        } else {
            (first, tags)
        };
        least.gold(&tags, least.certain(&tags), gains)
    };
    targets.par_iter().with_max_len(1).map(of).collect()
}

fn sum(a: &[f32], b: &[f32]) -> f64 {
    let mut sum = [0f32; 16];
    let (a, b) = (a.chunks_exact(16), b.chunks_exact(16));
    let rest: f32 = (a.remainder().iter().zip(b.remainder()))
        .map(|(a, b)| a * b)
        .sum();
    a.zip(b)
        .for_each(|(a, b)| (0..16).for_each(|k| sum[k] += a[k] * b[k]));
    (sum.iter().sum::<f32>() + rest) as f64
}

/// The unknowns that are worth most: `want` each, less half of `pull` times its square, under rows of (unknown, times) at
/// most so much.
pub(crate) fn solve(want: &[f64], pull: &[f64], rows: &[(Vec<(usize, f64)>, f64)]) -> Vec<f64> {
    use clarabel::algebra::CscMatrix;
    use clarabel::solver::*;
    let count = want.len();
    let mut columns: Vec<Vec<(usize, f64)>> = vec![vec![]; count];
    for (i, (row, _)) in rows.iter().enumerate() {
        (row.iter().filter(|x| x.1 != 0.0)).for_each(|(k, x)| columns[*k].push((i, *x)));
    }
    let mut from = vec![0];
    columns
        .iter()
        .for_each(|c| from.push(from.last().unwrap() + c.len()));
    let (place, value) = columns.into_iter().flatten().unzip();
    let a = CscMatrix::new(rows.len(), count, from, place, value);
    let b: Vec<f64> = rows.iter().map(|r| r.1).collect();
    let q: Vec<f64> = want.iter().map(|x| -x).collect();
    let settings = DefaultSettingsBuilder::default()
        .verbose(false)
        .build()
        .unwrap();
    let pull = CscMatrix::new(
        count,
        count,
        (0..=count).collect(),
        (0..count).collect(),
        pull.to_vec(),
    );
    let cones = [NonnegativeConeT(rows.len())];
    let mut solver = DefaultSolver::new(&pull, &q, &a, &b, &cones, settings).unwrap();
    solver.solve();
    solver.solution.x
}
