//! Buying gems without end, played with the book of cutting ways (ways.rs): about a second a run.
use super::buy::Prices;
use super::cap::{Cap, Rates};
use super::packer::Pack;
use super::ways::*;
use super::*;
use crate::accounts::Uncut;
use rand::distr::Distribution;
use rand::distr::weighted::WeightedIndex;

/// What an account buys gems for, and by.
pub struct Buyer<'a> {
    pub wearer: &'a Wearer,
    pub cores: [Core; 6],
    pub prices: Prices,
    pub book: &'a Book,
    /// by rising price of CP
    pub caps: Vec<Cap>,
    pub ahead: Ahead,
}

/// How a gem counts while buying: `part` of it by its price in the end, if 1% CP were worth `times` what it costs now
/// (`Cap`), the rest by what it adds now. A part of 0 is cutting at the break-even price.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ahead {
    pub part: f64,
    pub times: f64,
}

/// Found by plays (research/combat-power-gate/README.md, "Buying astrogems").
pub const AHEAD: Ahead = Ahead {
    part: 0.85,
    times: 1.5,
};
const EVEN: Ahead = Ahead {
    part: 0.0,
    times: 1.0,
};

/// Neither is best for all: looking ahead saves more where buying goes on for long, but not where it ends soon. A plan
/// takes the better one for its target.
pub const RULES: [Ahead; 2] = [AHEAD, EVEN];

/// Buying until a gem is kept.
#[derive(Clone, Debug, Default)]
pub struct Stretch {
    /// gold per 1% CP that the best buy comes to
    pub price: f64,
    /// % CP gained before it, and by it
    pub from: f64,
    pub gain: f64,
    /// mean number of gems, and mean gold with the price
    pub gems: f64,
    pub gold: f64,
    pub base: usize,
    pub rarity: usize,
    pub side: usize,
    /// what could have come, chance and % CP gained, and which of it did
    pub ways: Vec<(f64, f64)>,
    pub came: usize,
    /// by way, what it is worth in gold at the prices of CP asked for (`Buyer::run`)
    pub asked: Vec<Vec<f64>>,
    /// `luck` at `ASKED`, for one read from a file
    pub lucky: Vec<f64>,
}

/// ways kept of a stretch on file, and % CP between two gains that are never taken as one
const WAYS: usize = 16;
const JUMP: f64 = 0.1;

/// prices of CP that runs on file are asked for
pub const ASKED: [f64; 7] = [1e5, 2.15e5, 4.64e5, 1e6, 2.15e6, 4.64e6, 1e7];

impl Stretch {
    /// By price of CP asked for, how much more gold the gem that came is worth than one that could have on average.
    pub fn luck(&self) -> Vec<f64> {
        let mean = |k: usize| -> f64 {
            let all = self.ways.iter().zip(&self.asked);
            all.map(|(w, a)| w.0 * a[k]).sum()
        };
        let came = self.asked.get(self.came).into_iter().flatten();
        came.enumerate().map(|(k, x)| x - mean(k)).collect()
    }

    /// `lucky` at any price of CP: gold for each 1% between those asked for
    pub fn lucky_at(&self, price: f64) -> f64 {
        let k = ASKED
            .partition_point(|x| *x < price)
            .clamp(1, ASKED.len() - 1);
        let (a, b) = (ASKED[k - 1], ASKED[k]);
        let part = ((price.max(1.0) / a).ln() / (b / a).ln()).clamp(0.0, 1.0);
        price * (self.lucky[k - 1] / a * (1.0 - part) + self.lucky[k] / b * part)
    }

    /// Ways of about the same gain as one, so that few are left. Taking luck off by these is as right as by all. Gains
    /// come in jumps, and a group over one would have a gain that never comes.
    pub fn merged(&self) -> Stretch {
        let mut by: Vec<usize> = (0..self.ways.len()).collect();
        by.sort_by(|a, b| self.ways[*a].1.total_cmp(&self.ways[*b].1));
        let (mut ways, mut came, mut sum) = (Vec::<(f64, f64)>::new(), 0, 0.0);
        let mut last = (usize::MAX, 0.0);
        for i in by {
            let (p, gain) = self.ways[i];
            let k = ((sum + p / 2.0) * WAYS as f64) as usize;
            sum += p;
            if k != last.0 || gain - last.1 > JUMP {
                ways.push((0.0, 0.0));
            }
            last = (k, gain);
            let way = ways.last_mut().unwrap();
            *way = (way.0 + p, way.1 + p * gain);
            if i == self.came {
                came = ways.len() - 1;
            }
        }
        ways.iter_mut().for_each(|w| w.1 /= w.0);
        Stretch {
            ways,
            came,
            asked: vec![],
            lucky: vec![],
            ..*self
        }
    }
}

/// What a rule buys next: the gems it still keeps, the gains of others, the buy at the break-even price and the one it
/// makes, and what gems count for.
pub struct Next {
    pub gems: [Vec<Gem>; 2],
    pub gains: Gains,
    pub even: Buy,
    pub best: Buy,
    pub worth: Gains,
}

/// Spares kept a side. None loses a tenth and more of what gems save near the end, 2 to 6 are alike; more are slow to pack.
const SPARE: usize = 3;

/// from the least price of CP to one never worth paying, each this much over the last
const PRICES: (f64, f64, f64) = (3e4, 3e7, 1.5);

impl<'a> Buyer<'a> {
    pub fn new(
        wearer: &'a Wearer,
        cores: [Core; 6],
        own: &[Vec<Gem>; 2],
        prices: Prices,
        book: &'a Book,
        ahead: Ahead,
    ) -> Buyer<'a> {
        let (low, high, step) = PRICES;
        let at = std::iter::successors(Some(low), |g| Some(g * step)).take_while(|g| *g < high);
        let caps = at
            .map(|g| Cap::new(wearer, &cores, own, &prices, book, g))
            .collect();
        Buyer {
            wearer,
            cores,
            prices,
            book,
            caps,
            ahead,
        }
    }

    pub fn cap(&self, g: f64) -> &Cap {
        let off = |c: &&Cap| (c.g / g).ln().abs();
        self.caps
            .iter()
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .unwrap()
    }

    /// By side, base and type: gold a gem is worth, `part` of it by its price in the end. One that adds nothing now has to
    /// fetch more than `least`, or it would be dropped.
    fn worth(
        &self,
        gains: &Gains,
        cap: &Cap,
        rates: &[Rates; 2],
        least: [f64; 2],
        g: f64,
        part: f64,
    ) -> Gains {
        let scale = g / cap.g;
        [0, 1].map(|h| {
            let any = self.cores[3 * h..3 * h + 3]
                .iter()
                .any(|c| *c != Core::NONE);
            [0, 1, 2].map(|b| {
                let all = types(b).gems.iter().zip(&gains[h][b]);
                all.map(|(gem, now)| {
                    let last = cap.worth(h, &rates[h], gem);
                    match any && (*now > 0.0 || last > least[h]) {
                        true => ((1.0 - part) * g * *now as f64 + part * scale * last) as f32,
                        false => 0.0,
                    }
                })
                .collect()
            })
        })
    }

    /// Buys until 1% CP costs `most`. `ask`: prices of CP for `Stretch::asked`.
    pub fn run(&self, start: &[Vec<Gem>; 2], most: f64, seed: u64, ask: &[f64]) -> Vec<Stretch> {
        self.run_seen(start, most, seed, ask, &mut |_, _| ())
    }

    /// What the rule buys next with these gems, if any gem gains something. `price`: what 1% CP came to before.
    pub fn next(&self, mut gems: [Vec<Gem>; 2], mut pack: Pack<'a>, price: f64) -> Option<Next> {
        // gains must be those with the spares really kept
        let cap = self.cap(price * self.ahead.times);
        let count = gems[0].len() + gems[1].len();
        gems = kept_of(&pack, &gems, cap, &cap.rates(&gems));
        if gems[0].len() + gems[1].len() < count {
            pack = Pack::new(self.wearer, &self.cores, &gems);
        }
        let gains = gains(&pack);
        let even = self.book.even(&gains, &self.prices)?;
        let price = even.price;
        let cap = self.cap(price * self.ahead.times);
        let rates = cap.rates(&gems);
        // the least that a spare fetches, if there are as many as are kept
        let least = [0, 1].map(|h| {
            let spares = &gems[h][pack.used()[h].len()..];
            let price = |g: &Gem| cap.price(h, &rates[h], g);
            let least = spares.iter().map(price).fold(f64::MAX, f64::min);
            if spares.len() < SPARE {
                0.0
            } else {
                least.max(0.0)
            }
        });
        let (best, worth) = match self.ahead.part {
            0.0 => (even, gains.clone()),
            part => {
                let worth = self.worth(&gains, cap, &rates, least, cap.g, part);
                // none may be worth anything in the end
                match self.book.even(&worth, &self.prices) {
                    Some(best) => (best, worth),
                    _ => (even, gains.clone()),
                }
            }
        };
        Some(Next {
            gems,
            gains,
            even,
            best,
            worth,
        })
    }

    /// `look` gets what gems count for at every step, and how many times that a gem takes in gold that is bought for it.
    pub fn run_seen(
        &self,
        start: &[Vec<Gem>; 2],
        most: f64,
        seed: u64,
        ask: &[f64],
        look: &mut dyn FnMut(&Gains, f64),
    ) -> Vec<Stretch> {
        let mut rng = StdRng::seed_from_u64(seed);
        let (mut gems, mut out, mut first) = (start.clone(), Vec::<Stretch>::new(), None);
        let mut price = self.caps[0].g;
        loop {
            let pack = Pack::new(self.wearer, &self.cores, &gems);
            let from = 100.0 * (pack.ln_cp() - *first.get_or_insert(pack.ln_cp()));
            if let Some(last) = out.last_mut() {
                last.gain = from - last.from;
            }
            let Some(next) = self.next(gems, pack, price) else {
                return out;
            };
            if next.even.price >= most {
                return out;
            }
            let Next {
                gems: kept_gems,
                gains,
                even,
                best,
                worth,
            } = next;
            (gems, price) = (kept_gems, even.price);
            look(&worth, best.price);
            let w = &self.book.0[best.way];
            let (h, all) = (best.side, &types(w.base).gems);
            let kept: Vec<usize> = (0..all.len())
                .filter(|&i| w.law[BOUGHT][i] > 0.0 && worth[h][w.base][i] > 0.0)
                .collect();
            let p: Vec<f64> = kept.iter().map(|&i| w.law[BOUGHT][i] as f64).collect();
            let used: f64 = p.iter().sum();
            let came = WeightedIndex::new(&p).unwrap().sample(&mut rng);
            let asked: Vec<Gains> = (ask.iter())
                .map(|g| {
                    let cap = self.cap(*g);
                    // what is still to be saved, in % CP: prices in the end count the less, the nearer that is
                    let left = cap.most(&gems) / cap.g - from;
                    let part = 1.0 - (-left.max(0.0) / 0.3).exp();
                    self.worth(&gains, cap, &cap.rates(&gems), [0.0; 2], *g, part)
                })
                .collect();
            let way = |(&i, p): (&usize, &f64)| (p / used, gains[h][w.base][i] as f64);
            let by = |&i: &usize| asked.iter().map(|a| a[h][w.base][i] as f64).collect();
            out.push(Stretch {
                price: even.price,
                from,
                gain: 0.0,
                gems: 1.0 / used,
                gold: (self.prices[h][w.base][w.rarity] + w.gold[BOUGHT]) / used,
                base: w.base,
                rarity: w.rarity,
                side: h,
                ways: kept.iter().zip(&p).map(way).collect(),
                came,
                lucky: vec![],
                asked: if ask.is_empty() {
                    vec![]
                } else {
                    kept.iter().map(by).collect()
                },
            });
            gems[h].push(all[kept[came]]);
        }
    }

    /// Cuts owned uncut gems in this order, each by what a gain is worth in gold (gems cut, % CP gained so far, % CP more),
    /// and drops those that add nothing. Mean gold, the gems then, and % CP gained after each.
    pub fn cut(
        &self,
        start: &[Vec<Gem>; 2],
        pile: &[Uncut],
        worth: &dyn Fn(usize, f64, f64) -> f64,
        seed: u64,
    ) -> (f64, [Vec<Gem>; 2], Vec<f64>) {
        let mut rng = StdRng::seed_from_u64(seed);
        let cap = &self.caps[self.caps.len() / 2];
        let (mut gems, mut gold, mut gained) = (start.clone(), 0.0, vec![]);
        let mut pack = Pack::new(self.wearer, &self.cores, &gems);
        let first = pack.ln_cp();
        for (i, u) in pile.iter().enumerate() {
            let now = 100.0 * (pack.ln_cp() - first);
            let all = &types(u.base).gems;
            let gains = pack.quick_gains(all, u.side);
            let by: Vec<f32> = gains
                .iter()
                .map(|x| {
                    if *x > 1e-9 {
                        worth(i, now, *x) as f32
                    } else {
                        0.0
                    }
                })
                .collect();
            let from = start_of(u.effects);
            if let (_, Some(way)) = self.book.worth(u.base, u.rarity, from, &by) {
                let w = &self.book.0[way];
                gold += w.gold[from];
                let mut x = rng.random::<f64>();
                let got = w.law[from].iter().position(|p| {
                    x -= *p as f64;
                    x < 0.0
                });
                if let Some(got) = got.filter(|got| by[*got] > 0.0) {
                    gems[u.side].push(all[got]);
                    pack = Pack::new(self.wearer, &self.cores, &gems);
                    gems = kept_of(&pack, &gems, cap, &cap.rates(&gems));
                    pack = Pack::new(self.wearer, &self.cores, &gems);
                }
            }
            gained.push(100.0 * (pack.ln_cp() - first));
        }
        (gold, gems, gained)
    }
}

/// what is worn, and the spares that would fetch the most
fn kept_of(pack: &Pack, gems: &[Vec<Gem>; 2], cap: &Cap, rates: &[Rates; 2]) -> [Vec<Gem>; 2] {
    let on = pack.used();
    [0, 1].map(|h| {
        let mut spare = gems[h].clone();
        for g in &on[h] {
            spare.remove(spare.iter().position(|x| x == g).unwrap());
        }
        let price = |g: &Gem| cap.price(h, &rates[h], g);
        spare.sort_by(|a, b| price(b).total_cmp(&price(a)));
        spare.truncate(SPARE);
        [on[h].clone(), spare].concat()
    })
}

#[cfg(test)]
mod tests {
    use super::super::buy::{STARTS, UNIT, mean, prices};
    use super::super::cut::{Cutter, gem_at};
    use super::*;
    use crate::astrogems::tests::wearer;
    use crate::system::Market;
    use rayon::prelude::*;

    // The small game: one core, and a finished gem turns into one of a chain, by the sum of its levels, each better in
    // all than the last. Then the best 4 are always worn and what falls out is never missed, so the worn gems are the
    // whole state. Least sum, then willpower, points and boss level of each; below the first it is of no use.
    const CHAIN: [(u32, [u32; 3]); 3] = [(7, [4, 3, 1]), (9, [4, 4, 3]), (12, [4, 5, 5])];
    const BASE: usize = 1;
    const RARITY: usize = 2;

    /// 0 is none
    type State = [usize; 4];

    fn class(g: &Gem) -> usize {
        let sum = 9 - g.req.min(9) + g.pt + g.st[2];
        CHAIN.iter().filter(|x| sum >= x.0).count()
    }

    fn gems(s: State) -> [Vec<Gem>; 2] {
        let gem = |c: usize| {
            let [req, pt, boss] = CHAIN[c - 1].1;
            Gem {
                req,
                pt,
                st: [0, 0, boss],
            }
        };
        [s.into_iter().filter(|c| *c > 0).map(gem).collect(), vec![]]
    }

    fn with(mut s: State, c: usize) -> State {
        if c > s[0] {
            s[0] = c;
            s.sort();
        }
        s
    }

    /// a way for these worths by class, its gems turned into those of the chain
    fn way(by: [f64; 4]) -> Way {
        let types = types(BASE);
        let worth: Vec<f64> = types.gems.iter().map(|g| by[class(g)]).collect();
        let mut w = Way::best(BASE, RARITY, &worth);
        let at: Vec<usize> = (1..4)
            .map(|c| {
                types
                    .gems
                    .iter()
                    .position(|g| *g == gems([0, 0, 0, c])[0][0])
                    .unwrap()
            })
            .collect();
        for law in &mut w.law {
            let mut to = vec![0.0; law.len()];
            for (g, p) in types.gems.iter().zip(law.iter()).filter(|x| class(x.0) > 0) {
                to[at[class(g) - 1]] += p;
            }
            *law = to;
        }
        w
    }

    /// With every state solved: nothing saves more than the cap says, and buying by the rule saves nearly as much as can be.
    #[test]
    fn against_the_exact_best() {
        let w = wearer(Role::Dps);
        let mut cores = [Core::NONE; 6];
        cores[2] = w.core("질서 별", 3);
        let price = prices(&Market::korea())[0][BASE][RARITY];
        let mut states: Vec<State> = (0..256)
            .map(|i| [i / 64, i / 16 % 4, i / 4 % 4, i % 4])
            .filter(|s| s.is_sorted())
            .collect();
        states.sort_by_key(|s| std::cmp::Reverse(s.iter().sum::<usize>()));
        for g in [3e5, 1e6, 3e6] {
            let ln: HashMap<State, f64> = states
                .iter()
                .map(|s| (*s, 100.0 * g * Pack::new(&w, &cores, &gems(*s)).ln_cp()))
                .collect();
            // gold that CP is worth less what is paid, at best, from those already solved
            let (mut best, mut book): (HashMap<State, f64>, _) = (HashMap::new(), Book::default());
            for &s in &states {
                let to = [1, 2, 3]
                    .map(|c| with(s, c))
                    .map(|t| if t == s { f64::MIN } else { best[&t] });
                let over =
                    |now: f64| [0.0, to[0] - now, to[1] - now, to[2] - now].map(|x| x.max(0.0));
                // convex and falling in what the state is worth, 0 where that is right: secants from the left
                let net = |now: f64| {
                    let by = over(now);
                    let term = (0..10000)
                        .map(|i| gem_at(BASE, i).map_or(0.0, |g| by[class(&g)] / UNIT))
                        .collect();
                    mean(
                        &mut Cutter::new(term, BASE, 2, STARTS[0].0, 1.0 / UNIT, None),
                        RARITY,
                    )
                    .0 - price
                };
                let (mut a, mut at_a) = (ln[&s], net(ln[&s]));
                if at_a > 0.0 {
                    let mut b = a + 1e-3 * at_a;
                    while (b - a).abs() > 0.5 {
                        let at_b = net(b);
                        (a, at_a, b) = (b, at_b, b - at_b * (b - a) / (at_b - at_a));
                    }
                    book.0.push(way(over(b)));
                }
                best.insert(s, a.max(ln[&s]));
            }
            let none = [vec![], vec![]];
            let mut sold = [[[f64::INFINITY; 3]; 3]; 2];
            sold[0][BASE][RARITY] = price;
            // the book is good enough for the cap once the best answer to its prices is in it
            let cap = loop {
                let cap = Cap::new(&w, &cores, &none, &sold, &book, g);
                let r = cap.rates(&none);
                let by = [0, 1, 2, 3].map(|c| {
                    if c == 0 {
                        0.0
                    } else {
                        cap.worth(0, &r[0], &gems([0, 0, 0, c])[0][0])
                    }
                });
                let new = way(by);
                let worth: Vec<f32> = types(BASE)
                    .gems
                    .iter()
                    .map(|g| cap.worth(0, &r[0], g) as f32)
                    .collect();
                let known = book.worth(BASE, RARITY, BOUGHT, &worth).0;
                if new.mean(BOUGHT, &worth) - new.gold[BOUGHT] < known + 1.0 {
                    break cap;
                }
                book.0.push(new);
            };
            let first = ln[&[0; 4]];
            for s in &states {
                let most = first + cap.most(&gems(*s));
                assert!(most > best[s] - 50.0, "{g} {s:?}: {most} under {}", best[s]);
            }
            let saved = best[&[0; 4]] - first;
            let buyer = Buyer::new(&w, cores, &none, sold, &book, AHEAD);
            let by = |ahead: Ahead| -> (f64, f64) {
                let buyer = Buyer {
                    ahead,
                    caps: buyer.caps.clone(),
                    ..buyer
                };
                let play = |seed: u64| {
                    let run = buyer.run(&none, g, seed, &[g]);
                    run.iter()
                        .map(|s| {
                            let mean: f64 =
                                s.ways.iter().zip(&s.asked).map(|(w, a)| w.0 * a[0]).sum();
                            g * s.gain - s.gold - s.asked[s.came][0] + mean
                        })
                        .sum::<f64>()
                };
                let all: Vec<f64> = (0..400).into_par_iter().map(play).collect();
                let m = all.iter().sum::<f64>() / 400.0;
                (
                    m,
                    (all.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 400.0 / 399.0).sqrt(),
                )
            };
            let [rule, now] = RULES.map(by);
            println!(
                "{g:.0}: the best saves {saved:.0}, at most {:.0}; the rule {:.0} +- {:.0}, by what a gem adds now {:.0} +- {:.0}",
                cap.most(&none),
                rule.0,
                rule.1,
                now.0,
                now.1
            );
            assert!(rule.0 < saved + 4.0 * rule.1 + 50.0 && rule.0 > 0.95 * saved - 4.0 * rule.1);
        }
    }
}
