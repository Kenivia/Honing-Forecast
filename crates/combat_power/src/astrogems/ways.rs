//! A book of ways to cut an uncut gem, each with the exact chance of every finished gem and its mean gold. They don't
//! depend on account, prices or market, so they are worked out once; the best one for what gems are worth somewhere is
//! then found by a sum over finished gems, a thousand times faster than by solving the cut (`Cutter`).
use super::buy::{STARTS, UNIT};
use super::cut::{Cutter, gem_at};
use super::*;
use std::sync::OnceLock;

/// The gems an uncut one of each base cost can become.
pub struct Types {
    pub gems: Vec<Gem>,
    /// by index of an end table
    pub of: Vec<Option<u16>>,
}

pub fn types(base: usize) -> &'static Types {
    static T: OnceLock<[Types; 3]> = OnceLock::new();
    &T.get_or_init(|| {
        [0, 1, 2].map(|base| {
            let mut gems: Vec<Gem> = vec![];
            let mut at = HashMap::new();
            let mut index = |g: Gem| {
                *at.entry(g).or_insert_with(|| {
                    gems.push(g);
                    gems.len() as u16 - 1
                })
            };
            let of = (0..10000)
                .map(|i| gem_at(base, i).map(&mut index))
                .collect();
            Types { gems, of }
        })
    })[base]
}

/// an end table from gold by type
pub fn table(base: usize, worth: &[f64]) -> Vec<f64> {
    let of = &types(base).of;
    of.iter()
        .map(|i| i.map_or(0.0, |i| worth[i as usize]))
        .collect()
}

/// Which of `STARTS` these start effects are, up to what makes no difference.
pub fn start_of(sl: [usize; 2]) -> usize {
    let mut sl = sl.map(|x| x.min(2));
    sl.sort();
    match sl {
        [0, 1] => 0,
        [0, 2] => 1,
        [1, 2] => 2,
        _ => 3,
    }
}

/// One way to cut: chance of each finished gem by type (the rest of the time it is left raw) and mean gold.
#[derive(Clone)]
pub struct Way {
    pub base: usize,
    pub rarity: usize,
    /// by start effects (`STARTS`), then as they come when bought
    pub law: [Vec<f32>; 5],
    pub gold: [f64; 5],
}

/// as they come when bought, in `Way::law`
pub const BOUGHT: usize = 4;

impl Way {
    /// the best way when finished gems are worth this much gold, by type
    pub fn best(base: usize, rarity: usize, worth: &[f64]) -> Way {
        let term = table(base, worth)
            .iter()
            .map(|x| x.max(0.0) / UNIT)
            .collect();
        let mut c = Cutter::new(term, base, 2, STARTS[0].0, 1.0 / UNIT);
        let n = types(base).gems.len();
        let mut law: [Vec<f32>; 5] = std::array::from_fn(|_| vec![0.0; n]);
        let mut gold = [0.0; 5];
        for (k, (sl, p)) in STARTS.into_iter().enumerate() {
            c.start(rarity, sl);
            let (by, paid) = c.law();
            for (i, q) in by.iter().enumerate().filter(|x| *x.1 > 0.0) {
                let i = types(base).of[i].unwrap() as usize;
                law[k][i] += *q as f32;
                law[BOUGHT][i] += (p * q) as f32;
            }
            gold[k] = paid;
            gold[BOUGHT] += p * paid;
        }
        Way {
            base,
            rarity,
            law,
            gold,
        }
    }

    /// mean of something by type of the gem it gives
    pub fn mean(&self, start: usize, x: &[f32]) -> f64 {
        // in lanes, for the compiler to add up side by side
        let (a, b) = (&self.law[start], x);
        let mut sum = [0f32; 16];
        for (a, b) in a.chunks_exact(16).zip(b.chunks_exact(16)) {
            (0..16).for_each(|i| sum[i] += a[i] * b[i]);
        }
        let k = a.len() / 16 * 16;
        let rest: f32 = a[k..].iter().zip(&b[k..]).map(|(a, b)| a * b).sum();
        (sum.iter().sum::<f32>() + rest) as f64
    }
}

/// The ways known. Built by `astrogem_buy learn`.
#[derive(Clone, Default)]
pub struct Book(pub Vec<Way>);

/// The best buy at a grid when all CP is worth the same: gold per 1% CP, the side, and the way by its place in the book.
#[derive(Clone, Copy, Debug)]
pub struct Buy {
    pub price: f64,
    pub side: usize,
    pub way: usize,
}

/// % CP gained by side, base cost and type
pub type Gains = [[Vec<f32>; 3]; 2];

pub fn gains(pack: &packer::Pack) -> Gains {
    [0, 1].map(|side| {
        [0, 1, 2].map(|base| {
            let g = pack.quick_gains(&types(base).gems, side);
            // a gain by rounding is none
            g.iter()
                .map(|x| if *x < 1e-9 { 0.0 } else { *x as f32 })
                .collect()
        })
    })
}

/// The first ways of a book serve nearly as well as all (`gem_score thin` puts them there).
const FEW: usize = 200;

impl Book {
    /// what is enough for prices, which take thousands of looks at the book
    pub fn few(&self) -> Book {
        Book(self.0.iter().take(FEW).cloned().collect())
    }

    pub fn of(&self, base: usize, rarity: usize) -> impl Iterator<Item = (usize, &Way)> {
        let all = self.0.iter().enumerate();
        all.filter(move |(_, w)| w.base == base && w.rarity == rarity)
    }

    /// Mean gold a gem comes to by the best way known, given these start effects and gold by type.
    pub fn worth(
        &self,
        base: usize,
        rarity: usize,
        start: usize,
        gold: &[f32],
    ) -> (f64, Option<usize>) {
        (self.of(base, rarity))
            .map(|(i, w)| (w.mean(start, gold) - w.gold[start], Some(i)))
            .fold((0.0, None), |a, b| if b.0 > a.0 { b } else { a })
    }

    /// Cut so, a gem costs the least gold per 1% CP: what buying just pays at.
    pub fn even(&self, gains: &Gains, prices: &super::buy::Prices) -> Option<Buy> {
        let of = |(i, w): (usize, &Way)| {
            [0, 1].map(|side| {
                let price = prices[side][w.base][w.rarity] + w.gold[BOUGHT];
                let gain = match price.is_finite() {
                    true => w.mean(BOUGHT, &gains[side][w.base]),
                    false => 0.0,
                };
                Buy {
                    price: price / gain,
                    side,
                    way: i,
                }
            })
        };
        let all = self.0.iter().enumerate().flat_map(of);
        all.min_by(|a, b| a.price.total_cmp(&b.price))
            .filter(|b| b.price.is_finite())
    }

    pub fn save(&self, path: &str) {
        let mut out = vec![];
        for w in &self.0 {
            out.extend([w.base as u8, w.rarity as u8]);
            for k in 0..STARTS.len() {
                let law: Vec<_> = w.law[k].iter().enumerate().filter(|x| *x.1 > 0.0).collect();
                out.extend(w.gold[k].to_le_bytes());
                out.extend((law.len() as u16).to_le_bytes());
                for (i, p) in law {
                    out.extend((i as u16).to_le_bytes());
                    out.extend(p.to_le_bytes());
                }
            }
        }
        std::fs::write(path, out).unwrap();
    }

    pub fn read(path: &str) -> Book {
        let bytes = std::fs::read(path).unwrap();
        let mut at = &bytes[..];
        fn take<const N: usize>(at: &mut &[u8]) -> [u8; N] {
            let (a, b) = at.split_at(N);
            *at = b;
            a.try_into().unwrap()
        }
        let mut book = Book::default();
        while !at.is_empty() {
            let [base, rarity] = take(&mut at).map(|x: u8| x as usize);
            let n = types(base).gems.len();
            let mut w = Way {
                base,
                rarity,
                law: std::array::from_fn(|_| vec![0.0; n]),
                gold: [0.0; 5],
            };
            for (k, (_, chance)) in STARTS.into_iter().enumerate() {
                w.gold[k] = f64::from_le_bytes(take(&mut at));
                w.gold[BOUGHT] += chance * w.gold[k];
                for _ in 0..u16::from_le_bytes(take(&mut at)) {
                    let i = u16::from_le_bytes(take(&mut at)) as usize;
                    let p = f32::from_le_bytes(take(&mut at));
                    w.law[k][i] = p;
                    w.law[BOUGHT][i] += chance as f32 * p;
                }
            }
            book.0.push(w);
        }
        book
    }
}
