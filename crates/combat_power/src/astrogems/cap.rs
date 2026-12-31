//! The most that buying and cutting gems can save at a price of CP, however it is done: prices of finished gems at which
//! no uncut one is worth buying (research/theory/problem.tex, section 8; Lean: `Places.lean`). A side of the grid has
//! three: for a slot, a point of willpower and a core point. A gem is worth its effects and points less the willpower
//! and the slot it takes, or nothing.
use super::buy::{Prices, STARTS, UNIT, mean};
use super::cut::Cutter;
use super::packer::Plane;
use super::ways::{BOUGHT, Book, Way, table, types};
use super::*;
use rayon::prelude::*;

/// gold for a slot, a point of willpower and a core point
#[derive(Clone, Copy, Debug)]
pub struct Rates {
    pub slot: f64,
    pub will: f64,
    pub point: f64,
}

/// a side's prices to choose from: fair ones, as low as they can be for what willpower and points cost
#[derive(Clone)]
struct SideCap {
    /// willpower and gold by points of each core
    cores: Vec<(u32, [f64; 21])>,
    /// gold for a level of each effect
    effect: [f64; 3],
    fair: Vec<Rates>,
}

#[derive(Clone)]
pub struct Cap {
    /// gold per 1% CP
    pub g: f64,
    /// gold that the plane's constant comes to, less that for the ln CP it is counted from
    base: f64,
    sides: [SideCap; 2],
}

/// willpower and point prices tried each way, twice: all, then near the best
const TRIED: usize = 12;

impl SideCap {
    fn worth(&self, r: &Rates, g: &Gem) -> f64 {
        let effects: f64 = (0..3).map(|k| self.effect[k] * g.st[k] as f64).sum();
        effects + r.point * g.pt as f64 - r.will * g.req as f64 - r.slot
    }

    // What the places give over the gems in them, at most: of 0 to 4 gems in a core, taking 3 to 9 willpower and giving
    // 1 to 5 points each. Their effects are in both and cancel out.
    fn places(&self, r: &Rates) -> f64 {
        let core = |(energy, gives): &(u32, [f64; 21])| {
            let filled = |n: u32| {
                let points = (n..=5 * n).map(|p| gives[p as usize] - r.point * p as f64);
                let most = points.fold(f64::MIN, f64::max);
                most + r.will * (*energy).min(9 * n) as f64 + r.slot * n as f64
            };
            (0..=4.min(energy / 3)).map(filled).fold(f64::MIN, f64::max)
        };
        self.cores.iter().map(core).sum()
    }

    fn with(&self, r: &Rates, own: &[Gem]) -> f64 {
        self.places(r) + own.iter().map(|g| self.worth(r, g).max(0.0)).sum::<f64>()
    }

    /// gems that its cores can hold
    fn slots(&self) -> usize {
        self.cores.iter().map(|c| 4.min(c.0 as usize / 3)).sum()
    }

    /// The least bound with these on hand, and its prices. With more useful gems than slots a slot is worth what the best
    /// of the rest would give: dearer than it has to be to be fair, and still fair.
    fn best(&self, own: &[Gem]) -> (f64, Rates) {
        let slots = self.slots();
        let mut worth = vec![0.0; own.len()];
        let of = |r: &Rates| {
            worth
                .iter_mut()
                .zip(own)
                .for_each(|(w, g)| *w = self.worth(r, g));
            worth.sort_unstable_by(|a, b| b.total_cmp(a));
            let over = worth.get(slots).map_or(0.0, |w| w.max(0.0));
            let r = Rates {
                slot: r.slot + over,
                ..*r
            };
            let mine: f64 = worth.iter().map(|w| (w - over).max(0.0)).sum();
            (self.places(&r) + mine, r)
        };
        self.fair
            .iter()
            .map(of)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    }

    /// The least price of a slot at which nothing for sale is worth more than it costs, looked for from this one on.
    fn slot(&self, r: Rates, sold: &[(usize, usize, f64)], book: &Book) -> f64 {
        // over its price, a gem's worth falls ever slower as slots get dearer: Newton's steps never go too far
        let bare: [Vec<f64>; 3] = [0, 1, 2].map(|b| {
            let gems = &types(b).gems;
            gems.iter()
                .map(|g| self.worth(&Rates { slot: 0.0, ..r }, g))
                .collect()
        });
        let (mut slot, mut left) = (r.slot, sold.to_vec());
        for turn in 0.. {
            let mut far = f64::MIN;
            let mut steps = vec![];
            for &(base, rarity, price) in &left {
                let (over, used) = by_book(book, base, rarity, &bare[base], slot);
                let step = if used > 0.0 {
                    (over - price) / used
                } else {
                    f64::MIN
                };
                steps.push(step);
                far = far.max(step);
            }
            // after the first step every slot price tried is too low, so what is not worth its price there never will be
            if turn > 0 {
                let mut step = steps.iter();
                left.retain(|_| *step.next().unwrap() > -1.0);
            }
            slot = (slot + far).max(0.0);
            if far.abs() < 1.0 || (slot == 0.0 && far < 0.0) {
                break;
            }
        }
        slot
    }
}

/// net worth of the best way in the book when a gem is worth `bare` less `slot`, and how often it gives one
fn by_book(book: &Book, base: usize, rarity: usize, bare: &[f64], slot: f64) -> (f64, f64) {
    let worth: Vec<f32> = bare.iter().map(|x| (x - slot).max(0.0) as f32).collect();
    let (net, way) = book.worth(base, rarity, BOUGHT, &worth);
    let Some(way) = way else { return (0.0, 0.0) };
    let on: Vec<f32> = worth.iter().map(|x| (*x > 0.0) as u8 as f32).collect();
    (net, book.0[way].mean(BOUGHT, &on))
}

impl Cap {
    /// For gems like `own` at `g` gold per 1% CP. The plane is moved to where the best cores and gems at the prices are.
    pub fn new(
        wearer: &Wearer,
        cores: &[Core; 6],
        own: &[Vec<Gem>; 2],
        prices: &Prices,
        book: &Book,
        g: f64,
    ) -> Cap {
        let pack = packer::Pack::new(wearer, cores, own);
        let ln = pack.ln_cp();
        let top = Gem {
            req: 3,
            pt: 5,
            st: [5; 3],
        };
        let top = packer::Pack::new(wearer, cores, &[vec![top; 12], vec![top; 12]])
            .ln_cp()
            .exp();
        let (mut levels, mut points) = (
            pack.levels().map(|l| l as f64),
            pack.points().map(|p| p as f64),
        );
        let mut best: Option<(f64, Cap)> = None;
        for turn in 0..4 {
            let at = |c: usize| {
                let (p, part) = (points[c] as usize, points[c].fract());
                let s = &cores[c].stats;
                std::array::from_fn(|i| s[p][i] * (1.0 - part) + s[(p + 1).min(20)][i] * part)
            };
            let core = (0..6).fold([0.0; 6], |a, c| add(a, at(c)));
            let plane = Plane::new(wearer, cores, levels.map(|l| l.round() as u32), core);
            let cap = Cap::on(wearer, cores, own, prices, book, g, (ln, top), &plane);
            // gems that would be worn at these prices: what one bought adds on average, in every slot
            let (mut l, mut p) = ([0.0; 3], points);
            for (h, side) in cap.sides.iter().enumerate() {
                let r = side.best(&own[h]).1;
                let mine = own[h].iter().filter(|x| side.worth(&r, x) > 0.0);
                let mut worn: Vec<(f64, [f64; 3])> =
                    mine.map(|x| (1.0, x.st.map(|s| s as f64))).collect();
                let left = side.slots() as f64 - worn.len() as f64;
                if left > 0.0 {
                    worn.push((left, side.found(&r, h, prices, book)));
                }
                worn.iter()
                    .for_each(|(n, st)| (0..3).for_each(|k| l[k] += n * st[k]));
                for c in (0..3).filter(|c| cores[3 * h + c].energy > 0) {
                    let v = |p: usize| g * 100.0 * plane.cv[3 * h + c][p] - r.point * p as f64;
                    let most = 5 * 4.min(cores[3 * h + c].energy as usize / 3);
                    p[3 * h + c] =
                        (0..=most).max_by(|a, b| v(*a).total_cmp(&v(*b))).unwrap() as f64;
                }
            }
            let value = cap.most(own);
            let moved = (0..3).map(|k| (l[k] - levels[k]).abs()).fold(0.0, f64::max);
            if best.as_ref().is_none_or(|b| value < b.0) {
                best = Some((value, cap));
            }
            if moved < 1.0 && p == points {
                break;
            }
            let share = if turn == 0 { 1.0 } else { 0.5 };
            (0..3).for_each(|k| levels[k] += share * (l[k] - levels[k]));
            (0..6).for_each(|c| points[c] += share * (p[c] - points[c]));
        }
        best.unwrap().1
    }

    #[allow(clippy::too_many_arguments)]
    fn on(
        wearer: &Wearer,
        cores: &[Core; 6],
        own: &[Vec<Gem>; 2],
        prices: &Prices,
        book: &Book,
        g: f64,
        (ln, top): (f64, f64),
        plane: &Plane,
    ) -> Cap {
        // The orb is added after the logarithm, so 1% more of the rest is less than 1% in all, the less so the more gems
        // give: at most what it is with the best gems there are.
        let raw = ln.exp() - wearer.orb;
        let unit = 100.0 * g * (top - wearer.orb) / top;
        let side = |h: usize| {
            let mine: Vec<usize> = (3 * h..3 * h + 3)
                .filter(|c| cores[*c].energy > 0)
                .collect();
            let mut side = SideCap {
                cores: (mine.iter())
                    .map(|c| (cores[*c].energy, plane.cv[*c].map(|x| unit * x)))
                    .collect(),
                effect: plane.w.map(|w| unit * w),
                fair: vec![],
            };
            let sold = sold(prices, h);
            // far over what willpower and points come to: more than a core gives for a point and two effect levels together
            let rise = side
                .cores
                .iter()
                .map(|c| c.1[20] - c.1[10])
                .fold(0.0, f64::max)
                / 5.0;
            let rise = rise + 2.0 * side.effect.into_iter().fold(0.0, f64::max);
            let mut from = [(0.0, rise), (0.0, rise)];
            for turn in 0..2 {
                // closer together near 0, at first
                let part =
                    |i: usize| (i as f64 / (TRIED - 1) as f64).powi(if turn == 0 { 2 } else { 1 });
                let at = |k: usize, i: usize| from[k].0 + (from[k].1 - from[k].0) * part(i);
                let row = |i: usize| {
                    let mut slot = 0.0;
                    let one = |j: usize| {
                        let r = Rates {
                            slot,
                            will: at(0, i),
                            point: at(1, j),
                        };
                        slot = side.slot(r, &sold, book);
                        Rates { slot, ..r }
                    };
                    (0..TRIED).map(one).collect::<Vec<_>>()
                };
                let more: Vec<Rates> = (0..TRIED).into_par_iter().flat_map_iter(row).collect();
                side.fair.extend(more);
                let best = side.best(&own[h]).1;
                from = [(0, best.will), (1, best.point)].map(|(k, x)| {
                    // to the neighbours of the best and a little further
                    let i = (0..TRIED)
                        .min_by(|a, b| (at(k, *a) - x).abs().total_cmp(&(at(k, *b) - x).abs()))
                        .unwrap();
                    let wide = 1.3
                        * (at(k, (i + 1).min(TRIED - 1)) - at(k, i))
                            .max(at(k, i) - at(k, i.saturating_sub(1)));
                    ((x - wide).max(0.0), x + wide)
                });
            }
            side
        };
        let empty: f64 = (0..6)
            .filter(|c| cores[*c].energy == 0)
            .map(|c| plane.cv[c][0])
            .sum();
        Cap {
            g,
            base: unit * (plane.k + empty - raw.ln()),
            sides: [side(0), side(1)],
        }
    }

    /// The most gold that CP from gems can be worth less what they cost, with these on hand, counted from the CP it was
    /// made at. What the grid of these gives already is in it.
    pub fn most(&self, own: &[Vec<Gem>; 2]) -> f64 {
        self.base + (0..2).map(|h| self.sides[h].best(&own[h]).0).sum::<f64>()
    }

    pub fn rates(&self, own: &[Vec<Gem>; 2]) -> [Rates; 2] {
        [0, 1].map(|h| self.sides[h].best(&own[h]).1)
    }

    /// The plane at a price of CP: willpower and gold by points of the cores of a side, and gold for a level of each effect.
    pub fn plane(&self, side: usize, price: f64) -> (Vec<(u32, [f64; 21])>, [f64; 3]) {
        let (s, by) = (&self.sides[side], price / self.g);
        let cores = s.cores.iter().map(|c| (c.0, c.1.map(|x| x * by)));
        (cores.collect(), s.effect.map(|x| x * by))
    }

    /// gold that a gem on a side is worth in the end, at most
    pub fn worth(&self, side: usize, r: &Rates, g: &Gem) -> f64 {
        self.sides[side].worth(r, g).max(0.0)
    }

    /// the same, under 0 too: to tell which of two useless ones is better
    pub fn price(&self, side: usize, r: &Rates, g: &Gem) -> f64 {
        self.sides[side].worth(r, g)
    }

    /// `most` for sure, not by the book: the best prices, made fair by solving the cuts.
    pub fn certain(&self, own: &[Vec<Gem>; 2], prices: &Prices, book: &Book) -> f64 {
        let side = |h: usize| {
            let side = &self.sides[h];
            let from = side.best(&own[h]).1;
            let base = |b: usize| {
                let gems = &types(b).gems;
                let bare: Vec<f64> = gems
                    .iter()
                    .map(|g| side.worth(&Rates { slot: 0.0, ..from }, g))
                    .collect();
                let mut slot = from.slot;
                loop {
                    let worth: Vec<f64> = bare.iter().map(|x| (x - slot).max(0.0) / UNIT).collect();
                    let mut c = Cutter::new(table(b, &worth), b, 2, STARTS[0].0, 1.0 / UNIT);
                    // how much dearer slots have to get, by how often the book's ways keep a gem
                    let short = (sold(prices, h).into_iter().filter(|s| s.0 == b))
                        .map(|(_, rarity, price)| {
                            let over = mean(&mut c, rarity).0 - price;
                            (
                                over / by_book(book, b, rarity, &bare, slot).1.max(1e-3),
                                over,
                            )
                        })
                        .filter(|x| x.1 > 1.0)
                        .map(|x| x.0)
                        .fold(0.0, f64::max);
                    if short == 0.0 {
                        return slot;
                    }
                    slot += 1.02 * short;
                }
            };
            let slot = (0..3)
                .into_par_iter()
                .with_max_len(1)
                .map(base)
                .reduce(|| 0.0, f64::max);
            side.with(&Rates { slot, ..from }, &own[h])
        };
        self.base + side(0) + side(1)
    }
}

impl SideCap {
    /// mean effect levels of the gems the best buy at these prices gives
    fn found(&self, r: &Rates, h: usize, prices: &Prices, book: &Book) -> [f64; 3] {
        let ways = book
            .0
            .iter()
            .filter(|w| prices[h][w.base][w.rarity].is_finite());
        let net = |w: &Way| {
            let gems = types(w.base).gems.iter().zip(&w.law[BOUGHT]);
            let (mut worth, mut used, mut st) = (0.0, 0.0, [0.0; 3]);
            for (g, p) in gems.map(|(g, p)| (g, *p as f64)) {
                let x = self.worth(r, g);
                if x > 0.0 {
                    (worth, used) = (worth + p * x, used + p);
                    (0..3).for_each(|k| st[k] += p * g.st[k] as f64);
                }
            }
            (
                worth - w.gold[BOUGHT] - prices[h][w.base][w.rarity],
                st.map(|s| s / f64::max(used, 1e-300)),
            )
        };
        ways.map(net).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap().1
    }
}

/// what a side has for sale: base cost, rarity, price
fn sold(prices: &Prices, side: usize) -> Vec<(usize, usize, f64)> {
    let all = (0..9).map(|i| (i / 3, i % 3, prices[side][i / 3][i % 3]));
    all.filter(|s| s.2.is_finite()).collect()
}
