//! Buying gems without end, played with the book of cutting ways (ways.rs): about a second a run.
use super::buy::Prices;
use super::cap::{Cap, Rates};
use super::packer::Pack;
use super::plan::Found;
use super::ways::*;
use super::*;
use crate::gate::GEMS_FAR;
use crate::system::{Lots, spent};
use rand::distr::Distribution;
use rand::distr::weighted::WeightedIndex;
use rayon::prelude::*;
use std::sync::Arc;

/// What an account buys gems for, and by.
#[derive(Clone)]
pub struct Buyer<'a> {
    pub wearer: &'a Wearer,
    pub cores: [Core; 6],
    pub prices: Prices,
    /// epics of any kind under that price
    pub epics: Lots,
    pub book: &'a Book,
    /// by rising price of CP
    pub caps: Arc<Vec<Cap>>,
    /// % CP gained where a run ends at the latest
    pub far: f64,
    /// the ways that prices are made by
    pub few: Arc<Book>,
    pub found: Arc<Found>,
    pub rule: Rule,
}

/// Owned gems, unopened, by kind as `Prices`: those cut for gold, and those cut for silver, which isn't counted.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Own {
    pub gold: [[[usize; 3]; 3]; 2],
    pub free: [[[usize; 3]; 3]; 2],
}

impl Own {
    pub fn count(&self) -> usize {
        self.gold.iter().chain(&self.free).flatten().flatten().sum()
    }
}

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
    /// One owned gem cut, whatever comes of it. These come first, before any is bought.
    pub owned: bool,
}

/// ways kept of a stretch on file, and % CP between two gains that are never taken as one
const WAYS: usize = 16;
const JUMP: f64 = 0.1;

/// prices of CP that runs on file are asked for
pub const ASKED: [f64; 10] = [
    1e5, 2.15e5, 4.64e5, 1e6, 2.15e6, 4.64e6, 1e7, 2.15e7, 4.64e7, 1e8,
];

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
            .clamp(1, self.lucky.len() - 1);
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

/// Gems that are kept, the best grid of them, and what one more of each kind would add.
#[derive(Clone)]
pub struct Held<'a> {
    pub gems: [Vec<Gem>; 2],
    pub pack: Pack<'a>,
    pub gains: Gains,
}

/// What is bought next, the buy that gives most for its gold, with these gems. `worth`: what gems count for, in % CP.
pub struct Next<'a> {
    pub held: Held<'a>,
    pub worth: Gains,
    pub buy: Buy,
}

/// How a gem counts when one is chosen. No rule is the best everywhere: by grid and target one costs up to twice another. So
/// there are runs by each, and a plan takes the cheapest for its target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rule {
    /// by what it adds now
    Now,
    /// by its price in the end, whatever it adds now
    End,
    /// by what it adds to the best grid with any number of bought ones (`plan.rs`)
    Plan,
}
pub const RULES: [Rule; 3] = [Rule::Now, Rule::End, Rule::Plan];

/// gems that a grid holds
const PLACES: usize = 24;

/// Spares kept a side. None loses a tenth and more of what gems save near the end, 2 to 6 are alike; more are slow to pack.
const SPARE: usize = 3;

impl<'a> Buyer<'a> {
    pub fn new(
        wearer: &'a Wearer,
        cores: [Core; 6],
        own: &[Vec<Gem>; 2],
        prices: Prices,
        book: &'a Book,
    ) -> Buyer<'a> {
        let few = book.few();
        let cap = |g: &f64| Cap::new(wearer, &cores, own, &prices, &few, *g);
        let caps = ASKED.par_iter().with_max_len(1).map(cap).collect();
        Buyer {
            wearer,
            cores,
            prices,
            epics: vec![],
            book,
            caps: Arc::new(caps),
            far: GEMS_FAR,
            found: Arc::new(Found::new(&few)),
            few: Arc::new(few),
            rule: Rule::Now,
        }
    }

    pub fn cap(&self, g: f64) -> &Cap {
        let off = |c: &&Cap| (c.g / g).ln().abs();
        self.caps
            .iter()
            .min_by(|a, b| off(a).total_cmp(&off(b)))
            .unwrap()
    }

    /// By side, base and type: gold a gem is worth, `part` of it by its price in the end, the rest by what it adds now.
    fn worth(&self, gains: &Gains, cap: &Cap, rates: &[Rates; 2], g: f64, part: f64) -> Gains {
        let scale = g / cap.g;
        [0, 1].map(|h| {
            let any = self.cores[3 * h..3 * h + 3]
                .iter()
                .any(|c| *c != Core::NONE);
            [0, 1, 2].map(|b| {
                let all = types(b).gems.iter().zip(&gains[h][b]);
                all.map(|(gem, now)| {
                    let last = cap.worth(h, &rates[h], gem);
                    match any && (*now > 0.0 || last > 0.0) {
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
        self.run_seen(start, most, seed, ask, &mut |_| ())
    }

    /// These gems without the spares that aren't worth keeping. `price`: what 1% CP comes to.
    pub fn held(&self, gems: &[Vec<Gem>; 2], mut pack: Pack<'a>, price: f64) -> Held<'a> {
        let gems = self.keep(gems, &mut pack, price);
        // gains must be those with the spares really kept
        let gains = gains(&pack);
        Held { gems, pack, gains }
    }

    /// What is bought next with these gems, if any gem gains something: the kind that gives most for its gold, cut for what
    /// finished gems add now. `price`: what 1% CP came to before.
    /// `room`: % CP more than which is of no use.
    pub fn next(
        &self,
        gems: &[Vec<Gem>; 2],
        pack: Pack<'a>,
        price: f64,
        room: f64,
    ) -> Option<Next<'a>> {
        let held = self.held(gems, pack, price);
        let (worth, buy) = self.choose(&held, price, room)?;
        Some(Next { held, worth, buy })
    }

    /// What gems count for with these held, in % CP, and the buy that gives most of it for its gold.
    pub fn choose(&self, held: &Held, price: f64, room: f64) -> Option<(Gains, Buy)> {
        let mut worth = held.gains.clone();
        (worth.iter_mut().flatten().flatten()).for_each(|x| *x = x.min(room as f32));
        let mut buy = self.book.even(&worth, &self.prices)?;
        // the price at which the best buy just pays; what a gem counts for depends on it
        if self.rule == Rule::Now {
            return Some((worth, buy));
        }
        // where it was before is a good start
        if price > self.caps[0].g {
            buy.price = buy.price.min(price);
        }
        for _ in 0..8 {
            let at = buy.price;
            let cap = self.cap(at);
            let rates = cap.rates(&held.gems);
            worth = match self.rule {
                Rule::Now => unreachable!(),
                Rule::End => [0, 1].map(|h| {
                    [0, 1, 2].map(|b| {
                        let worth = |g| (cap.worth(h, &rates[h], g) / cap.g) as f32;
                        types(b).gems.iter().map(worth).collect()
                    })
                }),
                Rule::Plan => [0, 1].map(|h| {
                    let prices = &self.prices[h];
                    let gold = plan::worth(cap, &self.found, prices, h, &held.gems[h], at);
                    gold.map(|v| v.into_iter().map(|x| x / at as f32).collect())
                }),
            };
            self.keepable(held, cap, &rates, &mut worth);
            buy = self.book.even(&worth, &self.prices)?;
            if (buy.price / at).ln().abs() < 0.05 {
                break;
            }
        }
        Some((worth, buy))
    }

    /// what a gem has to fetch in the end to be kept as a spare
    pub fn least_spare(&self, held: &Held, h: usize, cap: &Cap, rates: &Rates) -> f64 {
        let spares = &held.gems[h][held.pack.used()[h].len()..];
        if spares.len() < SPARE {
            return 0.0;
        }
        let price = spares.iter().map(|g| cap.price(h, rates, g));
        price.fold(f64::MAX, f64::min).max(0.0)
    }

    /// A gem that adds nothing now counts for nothing if it would be dropped as a spare.
    fn keepable(&self, held: &Held, cap: &Cap, rates: &[Rates; 2], worth: &mut Gains) {
        for h in 0..2 {
            let price = |g: &Gem| cap.price(h, &rates[h], g);
            let least = self.least_spare(held, h, cap, &rates[h]);
            for b in 0..3 {
                let all = worth[h][b].iter_mut().zip(&held.gains[h][b]);
                for ((w, now), g) in all.zip(&types(b).gems) {
                    if *now <= 0.0 && price(g) <= least {
                        *w = 0.0;
                    }
                }
            }
        }
    }

    /// what is worn, and the spares that would fetch the most; the rest is dropped
    fn keep(&self, gems: &[Vec<Gem>; 2], pack: &mut Pack, price: f64) -> [Vec<Gem>; 2] {
        let on = pack.used();
        [0, 1].map(|h| {
            let mut spare = gems[h].clone();
            for g in &on[h] {
                spare.remove(spare.iter().position(|x| x == g).unwrap());
            }
            if spare.len() > SPARE {
                let cap = self.cap(price);
                let rates = cap.rates(gems);
                let price = |g: &Gem| cap.price(h, &rates[h], g);
                spare.sort_by(|a, b| price(b).total_cmp(&price(a)));
                pack.drop_spares(h, &spare[SPARE..]);
                spare.truncate(SPARE);
            }
            [on[h].clone(), spare].concat()
        })
    }

    /// `look` gets every step as it is chosen.
    pub fn run_seen(
        &self,
        start: &[Vec<Gem>; 2],
        most: f64,
        seed: u64,
        ask: &[f64],
        look: &mut dyn FnMut(&Next<'a>),
    ) -> Vec<Stretch> {
        let mut rng = StdRng::seed_from_u64(seed);
        let (mut gems, mut out, mut first) = (start.clone(), Vec::<Stretch>::new(), None);
        let mut price = self.caps[0].g;
        let mut pack = Pack::new(self.wearer, &self.cores, &gems);
        // the same with epics at what the next one costs, as long as there are any under the market's price
        let (mut now, mut left) = (
            self.clone(),
            self.epics.iter().map(|lot| lot.0).sum::<f64>(),
        );
        loop {
            for (h, b) in [0, 1].into_iter().flat_map(|h| [0, 1, 2].map(|b| (h, b))) {
                let price = self.prices[h][b][0];
                now.prices[h][b][0] = spent(price, &self.epics, left, 1.0);
            }
            let from = 100.0 * (pack.ln_cp() - *first.get_or_insert(pack.ln_cp()));
            if let Some(last) = out.last_mut() {
                last.gain = from - last.from;
            }
            // as many gems as a grid has places and no gain: it only gathers spares
            let idle = out.iter().rev().take_while(|s| s.gain < 1e-6).count();
            if from >= self.far || idle >= PLACES {
                return out;
            }
            let Some(next) = now.next(&gems, pack, price, self.far - from) else {
                return out;
            };
            if next.buy.price >= most {
                return out;
            }
            let Held {
                gems: kept, gains, ..
            } = &next.held;
            (gems, price) = (kept.clone(), next.buy.price);
            look(&next);
            let w = &self.book.0[next.buy.way];
            let (h, all) = (next.buy.side, &types(w.base).gems);
            let kept: Vec<usize> = (0..all.len())
                .filter(|&i| w.law[BOUGHT][i] > 0.0 && next.worth[h][w.base][i] > 0.0)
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
                    self.worth(gains, cap, &cap.rates(&gems), *g, part)
                })
                .collect();
            let uncut = match w.rarity {
                0 => spent(self.prices[h][w.base][0], &self.epics, left, 1.0 / used),
                _ => self.prices[h][w.base][w.rarity] / used,
            };
            if w.rarity == 0 {
                left = (left - 1.0 / used).max(0.0);
            }
            let way = |(&i, p): (&usize, &f64)| (p / used, gains[h][w.base][i] as f64);
            let by = |&i: &usize| asked.iter().map(|a| a[h][w.base][i] as f64).collect();
            out.push(Stretch {
                price,
                from,
                gain: 0.0,
                gems: 1.0 / used,
                gold: uncut + w.gold[BOUGHT] / used,
                base: w.base,
                rarity: w.rarity,
                side: h,
                ways: kept.iter().zip(&p).map(way).collect(),
                came,
                lucky: vec![],
                owned: false,
                asked: if ask.is_empty() {
                    vec![]
                } else {
                    kept.iter().map(by).collect()
                },
            });
            gems[h].push(all[kept[came]]);
            pack = next.held.pack.near(&gems);
        }
    }

    /// Cuts all owned gems, each time the one that brings most if 1% CP is worth so much, and drops those that add nothing.
    /// As many stretches as there are gems, however few are worth a cut, and the gems then.
    pub fn cut(
        &self,
        start: &[Vec<Gem>; 2],
        mut own: Own,
        price: f64,
        rng: &mut StdRng,
    ) -> (Vec<Stretch>, [Vec<Gem>; 2]) {
        let (mut gems, mut out) = (start.clone(), vec![]);
        let mut pack = Pack::new(self.wearer, &self.cores, &gems);
        let (first, count) = (pack.ln_cp(), own.count());
        while out.len() < count {
            let gains = gains(&pack);
            let from = 100.0 * (pack.ln_cp() - first);
            // gold it brings, side, way, and whether it is free
            let mut best = (0.0, None);
            for (free, kinds) in [(true, &own.free), (false, &own.gold)] {
                for h in 0..2 {
                    for (i, w) in self.book.0.iter().enumerate() {
                        if kinds[h][w.base][w.rarity] > 0 {
                            let gold = if free { 0.0 } else { w.gold[BOUGHT] };
                            let net = price * w.mean(BOUGHT, &gains[h][w.base]) - gold;
                            if net > best.0 {
                                best = (net, Some((h, i, free, gold)));
                            }
                        }
                    }
                }
            }
            let nothing = Stretch {
                from,
                gems: 1.0,
                ways: vec![(1.0, 0.0)],
                owned: true,
                ..Default::default()
            };
            let Some((h, i, free, gold)) = best.1 else {
                out.resize(count, nothing);
                break;
            };
            let w = &self.book.0[i];
            let kinds = if free { &mut own.free } else { &mut own.gold };
            kinds[h][w.base][w.rarity] -= 1;
            let (all, by) = (&types(w.base).gems, &gains[h][w.base]);
            let kept: Vec<usize> = (0..all.len())
                .filter(|&i| w.law[BOUGHT][i] > 0.0 && by[i] > 0.0)
                .collect();
            let mut ways: Vec<(f64, f64)> = kept
                .iter()
                .map(|&i| (w.law[BOUGHT][i] as f64, by[i] as f64))
                .collect();
            ways.push((1.0 - ways.iter().map(|w| w.0).sum::<f64>(), 0.0));
            let mut x: f64 = rng.random();
            let came = ways.iter().position(|w| {
                x -= w.0;
                x < 0.0
            });
            let came = came.unwrap_or(ways.len() - 1);
            let mut stretch = Stretch {
                price,
                gold,
                ways,
                came,
                base: w.base,
                rarity: w.rarity,
                side: h,
                ..nothing
            };
            if came < kept.len() {
                gems[h].push(all[kept[came]]);
                pack = pack.near(&gems);
                gems = self.keep(&gems, &mut pack, price);
                stretch.gain = 100.0 * (pack.ln_cp() - first) - from;
            }
            out.push(stretch);
        }
        (out, gems)
    }

    /// A run that cuts what is owned first, at a price of CP, and then buys.
    pub fn run_owned(
        &self,
        start: &[Vec<Gem>; 2],
        own: Own,
        price: f64,
        most: f64,
        seed: u64,
    ) -> Vec<Stretch> {
        let (mut out, gems) = self.cut(start, own, price, &mut StdRng::seed_from_u64(!seed));
        let gained = out.last().map_or(0.0, |s| s.from + s.gain);
        // of the same length whatever the owned ones gave
        let rest = Buyer {
            far: self.far - gained,
            ..self.clone()
        };
        let mut on = rest.run(&gems, most, seed, &ASKED);
        on.iter_mut().for_each(|s| s.from += gained);
        out.extend(on);
        out
    }

    /// Runs to plan by and to play, so many of each: a set for each rule, and for each price that owned gems can be cut at if
    /// any of them costs gold to cut.
    pub fn played(
        &self,
        start: &[Vec<Gem>; 2],
        own: Own,
        most: f64,
        (plan, play): (u64, u64),
        seed: u64,
    ) -> Vec<[Vec<Vec<Stretch>>; 2]> {
        let prices: &[f64] = match own.gold == [[[0; 3]; 3]; 2] {
            true => &[1e6],
            false => &[1e5, 3e5, 1e6, 3e6],
        };
        let sets = RULES
            .iter()
            .flat_map(|r| prices.iter().map(move |p| (*r, *p)));
        let set = |(k, (rule, price)): (usize, (Rule, f64))| {
            let buyer = Buyer {
                rule,
                ..self.clone()
            };
            let run = |i: u64| {
                let luck = seed << 20 | (k as u64) << 16 | i;
                let mut run = buyer.run_owned(start, own, price, most, luck);
                for s in run.iter_mut() {
                    let lucky = s.luck();
                    *s = s.merged();
                    s.lucky = lucky;
                }
                run
            };
            [0..plan, plan..plan + play].map(|some| some.into_par_iter().map(run).collect())
        };
        sets.enumerate().map(set).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::buy::{STARTS, UNIT, mean, prices};
    use super::super::cut::{Cutter, gem_at};
    use super::*;
    use crate::astrogems::tests::wearer;
    use crate::system::Market;

    // The small game: one core, and a finished gem turns into one of a chain, by the sum of its levels, each better in
    // all than the last. Then the best 4 are always worn and what falls out is never missed, so the worn gems are the
    // whole state. Least sum, then willpower, points and boss level of each; below the first it is of no use.
    const CHAIN: [(u32, [u32; 3]); 3] = [(7, [4, 3, 1]), (9, [4, 4, 3]), (12, [4, 5, 5])];
    const BASE: usize = 1;
    const RARITY: usize = 2;

    /// share of the best saving that buying as it is done here has to get
    const LEFT: f64 = 0.9;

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
                        &mut Cutter::new(term, BASE, 2, STARTS[0].0, 1.0 / UNIT),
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
            let buyer = Buyer::new(&w, cores, &none, sold, &book);
            let play = |seed: u64| {
                let run = buyer.run(&none, g, seed, &[g]);
                let of = |s: &Stretch| {
                    let mean: f64 = s.ways.iter().zip(&s.asked).map(|(w, a)| w.0 * a[0]).sum();
                    g * s.gain - s.gold - s.asked[s.came][0] + mean
                };
                run.iter().map(of).sum::<f64>()
            };
            let all: Vec<f64> = (0..400).into_par_iter().map(play).collect();
            let mean = all.iter().sum::<f64>() / 400.0;
            let error =
                (all.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 400.0 / 399.0).sqrt();
            println!(
                "{g:.0}: the best saves {saved:.0}, at most {:.0}; buying as here {mean:.0} +- {error:.0}",
                cap.most(&none),
            );
            assert!(mean < saved + 4.0 * error + 50.0 && mean > LEFT * saved - 4.0 * error);
        }
    }
}
