//! Buying uncut gems without end: which kind, how to cut it, and when to stop.
use super::cut::{Cutter, seen_table};
use super::packer::Pack;
use super::*;
use crate::accounts::Uncut;
use crate::character::Character;
use crate::system::{GEM_PHEONS, Market, Rest};
use rayon::prelude::*;

/// everyone's gold is in this unit in the end tables
const UNIT: f64 = 1e5;
/// start effects up to symmetry, and the chance of each: a bought gem's are any two of its four alike
const STARTS: [([usize; 2], f64); 4] = [
    ([0, 1], 1.0 / 6.0),
    ([0, 2], 1.0 / 3.0),
    ([1, 2], 1.0 / 3.0),
    ([2, 3], 1.0 / 6.0),
];

/// side 0 Order, 1 Chaos; base cost 0-2 (8, 9, 10); rarity 0 epic, 1 rare, 2 uncommon
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    pub side: usize,
    pub base: usize,
    pub rarity: usize,
}

/// gold by side, base, rarity
pub type Prices = [[[f64; 3]; 3]; 2];

/// what buying one uncut gem takes: the lowest listing and the pheons
pub fn prices(m: &Market) -> Prices {
    let mut p = listings(m);
    let each = p.iter_mut().flatten();
    each.for_each(|p| (0..3).for_each(|r| p[r] += m.pheon * GEM_PHEONS[r]));
    p
}

pub fn listings(m: &Market) -> Prices {
    let names = [["안정", "견고", "불변"], ["침식", "왜곡", "붕괴"]];
    std::array::from_fn(|h| {
        names[h].map(|n| {
            ["epic", "rare", "uncommon"]
                .map(|r| m.astrogems[&format!("{}의 젬 : {n} {r}", ["질서", "혼돈"][h])])
        })
    })
}

/// a character's wearer, cores and worn gems, as the packer takes them
pub fn worn(c: &Character) -> (Wearer, [Core; 6], [Vec<Gem>; 2]) {
    let role = c.role();
    let wearer = Wearer::new(role, c.total() - c.grid(), c.orb());
    let effects = match role {
        Role::Dps => ["attack", "additional", "boss"],
        Role::Support => ["ally_damage", "brand", "ally_attack"],
    };
    let mut cores = [Core::NONE; 6];
    let mut gems = [vec![], vec![]];
    for (side, place, name, grade, on) in &c.astrogems {
        let h = (side != "질서") as usize;
        let at = 3 * h + ["해", "달", "별"].iter().position(|p| p == place).unwrap();
        let key = match h {
            0 => format!("{side} {place}"),
            _ => name.clone(),
        };
        let known = WEIGHTS.cores.dps.contains_key(&key)
            || WEIGHTS.cores.support.contains_key(&key)
            || WEIGHTS.core_stats.contains_key(&key);
        // a core that gives nothing: any of the other role's stands in
        let key = match (known, role) {
            (true, _) => &*key,
            (false, Role::Dps) => "신념의 강화",
            (false, Role::Support) => "현란한 공격",
        };
        let grade = (["영웅", "전설", "유물", "고대"].iter()).position(|g| g == grade);
        cores[at] = wearer.core(key, grade.unwrap());
        gems[h].extend(on.iter().map(|(req, pt, a, x, b, y)| Gem {
            req: *req,
            pt: *pt,
            st: effects.map(|e| {
                if a == e {
                    *x
                } else if b == e {
                    *y
                } else {
                    0
                }
            }),
        }));
    }
    (wearer, cores, gems)
}

/// A grid as it is: the gems worn, its ln CP, and by side and base cost what each finished gem adds, in % CP
pub struct Grid {
    pub gems: [Vec<Gem>; 2],
    pub ln_cp: f64,
    pub gains: [[Vec<f64>; 3]; 2],
}

/// Where gems go. `seen` turns a finished gem into another one, for tests on a smaller game.
pub struct Place<'a> {
    pub wearer: &'a Wearer,
    pub cores: [Core; 6],
    pub prices: Prices,
    pub seen: fn(Gem) -> Gem,
    /// gems not worn that are kept for later, a side at most
    pub keep: usize,
    /// cutters from a sample of the draws (`Cutter::near`)
    pub near: bool,
}

/// a buy: its kind, mean gold saved by it once, mean gold it takes with its price
#[derive(Clone, Copy, Debug)]
pub struct Buy {
    pub kind: Kind,
    pub net: f64,
    pub gold: f64,
}

impl Place<'_> {
    pub fn grid(&self, gems: &[Vec<Gem>; 2]) -> Grid {
        self.grid_of(gems, &[0, 1, 2, 3, 4, 5])
    }

    /// only with the gains of these (3 × side + base)
    fn grid_of(&self, gems: &[Vec<Gem>; 2], only: &[usize]) -> Grid {
        let mut pack = Pack::new(self.wearer, &self.cores, gems);
        let used = pack.used();
        let own = [0, 1].map(|h| self.kept(&used[h], &gems[h]));
        if [0, 1].iter().any(|&h| own[h].len() < pack.gems[h].len()) {
            pack = Pack::new(self.wearer, &self.cores, &own);
        }
        let of = |i: usize| match only.contains(&i) {
            false => vec![0.0; 10000],
            true => seen_table(&pack, i % 3, i / 3, self.seen),
        };
        let mut all = (0..6)
            .into_par_iter()
            .map(of)
            .collect::<Vec<_>>()
            .into_iter();
        let gains = [0; 2].map(|_| [0; 3].map(|_| all.next().unwrap()));
        Grid {
            gems: own,
            ln_cp: pack.ln_cp(),
            gains,
        }
    }

    /// ln CP with the best grid of these gems
    pub fn ln_cp(&self, gems: &[Vec<Gem>; 2]) -> f64 {
        Pack::new(self.wearer, &self.cores, gems).ln_cp()
    }

    // the worn gems, then those of the others that the fewest better their equal
    fn kept(&self, used: &[Gem], gems: &[Gem]) -> Vec<Gem> {
        let mut spare = gems.to_vec();
        for g in used {
            spare.remove(spare.iter().position(|x| x == g).unwrap());
        }
        let over = |g: &Gem| {
            gems.iter()
                .filter(|x| *x != g && dominates(x, g, 0, 1))
                .count()
        };
        spare.sort_by_key(over);
        spare.truncate(self.keep);
        [used, &spare].concat()
    }

    /// every kind bought once and cut by `worth`, the gold a % CP gain is worth
    pub fn buys(&self, grid: &Grid, worth: Worth) -> Vec<Buy> {
        let of = |i: usize, rarities: &[usize]| -> Vec<Buy> {
            let (side, base) = (i / 3, i % 3);
            let price = self.prices[side][base];
            let sold: Vec<usize> = rarities
                .iter()
                .copied()
                .filter(|r| price[*r].is_finite())
                .collect();
            if sold.is_empty() || grid.gains[side][base].iter().all(|x| *x == 0.0) {
                return vec![];
            }
            let mut c = cutter(&grid.gains[side][base], base, worth, self.near);
            let one = |&rarity: &usize| {
                let (net, gold) = mean(&mut c, rarity);
                let price = price[rarity];
                Buy {
                    kind: Kind { side, base, rarity },
                    net: net - price,
                    gold: gold + price,
                }
            };
            sold.iter().map(one).collect()
        };
        let cheap: Vec<Vec<Buy>> = (0..6).into_par_iter().map(|i| of(i, &[1, 2])).collect();
        // epics take most of the time, and only do well where the others nearly do
        let rate = |b: &Vec<Buy>| {
            b.iter()
                .map(|b| (b.net + b.gold) / b.gold)
                .fold(0.0, f64::max)
        };
        let top = cheap.iter().map(rate).fold(0.0, f64::max);
        let near = |i: &usize| rate(&cheap[*i]) >= top / 2.0;
        let epics: Vec<Buy> = (0..6)
            .into_par_iter()
            .filter(near)
            .flat_map_iter(|i| of(i, &[0]))
            .collect();
        cheap.into_iter().flatten().chain(epics).collect()
    }

    /// About the least gold per 1% CP that buying comes to at this grid, and the kind: cut at that price, buying
    /// just pays. `guess`: where to start looking; the kind is meant to be cut at the price given with it.
    pub fn break_even(&self, grid: &Grid, guess: f64) -> Even {
        let mut at = guess;
        loop {
            let all = self.buys(grid, &|gain| at * gain);
            let rate = |b: &Buy| at * b.gold / (b.net + b.gold).max(1e-300);
            let best = all.iter().min_by(|a, b| rate(a).total_cmp(&rate(b)));
            let Some(best) = best.filter(|_| at < 1e12) else {
                return Even {
                    price: f64::INFINITY,
                    at,
                    kind: None,
                    top: vec![],
                };
            };
            let price = rate(best);
            if price > 1.5 * at {
                at *= 3.0;
            } else if price < at / 1.5 {
                at = price;
            } else {
                let mut by: Vec<&Buy> = all.iter().collect();
                by.sort_by(|a, b| rate(a).total_cmp(&rate(b)));
                let mut top: Vec<usize> = vec![];
                for b in by {
                    let i = 3 * b.kind.side + b.kind.base;
                    if !top.contains(&i) && top.len() < 3 {
                        top.push(i);
                    }
                }
                return Even {
                    price,
                    at,
                    kind: Some(best.kind),
                    top,
                };
            }
        }
    }

    /// Buys gems of a kind until one improves the grid: the new grid's gems, how many, and the gold.
    pub fn until_better(
        &self,
        grid: &Grid,
        kind: Kind,
        worth: Worth,
        rng: &mut StdRng,
    ) -> ([Vec<Gem>; 2], usize, f64) {
        let gains = &grid.gains[kind.side][kind.base];
        let mut c = cutter(gains, kind.base, worth, self.near);
        let (mut n, mut gold) = (0, 0.0);
        loop {
            n += 1;
            let mut sl = [rng.random_range(0..4), rng.random_range(0..3)];
            sl[1] += (sl[1] >= sl[0]) as usize;
            c.start(kind.rarity, sl);
            let cut = c.play(rng.random());
            gold += cut.gold + self.prices[kind.side][kind.base][kind.rarity];
            if cut.worth > 0.0 {
                let mut gems = grid.gems.clone();
                gems[kind.side].push((self.seen)(cut.gem.unwrap()));
                return (gems, n, gold);
            }
        }
    }
}

pub type Worth<'a> = &'a (dyn Fn(f64) -> f64 + Sync);

pub struct Even {
    pub price: f64,
    /// the price to cut at
    pub at: f64,
    pub kind: Option<Kind>,
    /// the best 3 of the sides and bases (3 × side + base)
    top: Vec<usize>,
}

/// the cutter of gems with these gains when a gain is worth that much gold
pub fn cutter(gains: &[f64], base: usize, worth: Worth, near: bool) -> Cutter {
    let term = gains.iter().map(|x| worth(*x).max(0.0) / UNIT).collect();
    let new = if near { Cutter::near } else { Cutter::new };
    // the cheapest to solve; `start` does the others
    new(term, base, 2, STARTS[0].0, 1.0 / UNIT, None)
}

/// mean gold it saves and takes over the start effects a bought gem can have
pub fn mean(c: &mut Cutter, rarity: usize) -> (f64, f64) {
    STARTS.iter().fold((0.0, 0.0), |a, &(sl, p)| {
        c.start(rarity, sl);
        (a.0 + p * c.value * UNIT, a.1 + p * c.gold)
    })
}

/// step of `Curve`, in % CP
const STEP: f64 = 0.01;

/// What gems cost further on: by % CP gained from where it starts, the least gold per 1% CP. It hardly depends on
/// what the CP is worth, so one serves every `Rest`.
#[derive(Clone)]
pub struct Curve(pub Vec<f64>);

/// the gold still to pay if gems go on, by `Curve` and `Rest`, from some grid on
pub struct ToGo {
    rest: Rest,
    ln_cp: f64,
    price: Vec<f64>,
    /// what is to pay now
    pub now: f64,
    /// at every STEP
    left: Vec<f64>,
}

impl ToGo {
    pub fn new(curve: &Curve, gained: f64, ln_cp: f64, rest: &Rest) -> ToGo {
        let from = ((gained / STEP) as usize).min(curve.0.len());
        let price = curve.0[from..].to_vec();
        let mut left = vec![rest.at(ln_cp + price.len() as f64 * STEP / 100.0); price.len() + 1];
        for i in (0..price.len()).rev() {
            let stop = rest.at(ln_cp + i as f64 * STEP / 100.0);
            left[i] = stop.min(left[i + 1] + price[i] * STEP);
        }
        ToGo {
            rest: rest.clone(),
            ln_cp,
            price,
            now: left[0],
            left,
        }
    }

    /// gold that a gain of so many % CP saves
    pub fn worth(&self, gain: f64) -> f64 {
        if gain > 0.0 {
            self.now - self.at(gain)
        } else {
            0.0
        }
    }

    /// after this much more % CP
    pub fn at(&self, gain: f64) -> f64 {
        let stop = self.rest.at(self.ln_cp + gain / 100.0);
        let i = (gain / STEP) as usize;
        if i >= self.price.len() {
            return stop;
        }
        let part = (i + 1) as f64 - gain / STEP;
        stop.min(self.left[i + 1] + self.price[i] * STEP * part)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Stop,
    /// the owned gem of this index
    Cut(usize),
    Buy(Kind),
}

pub struct Next {
    /// cut what it names by `ahead.worth`
    pub act: Act,
    /// mean gold that buying from here on saves in all, owned gems not counted
    pub saves: f64,
    /// and what cutting each owned gem now saves on top
    pub owned: Vec<f64>,
    /// gold per 1% CP of the best buy
    pub price: f64,
    pub ahead: ToGo,
}

impl Place<'_> {
    /// The mean of what follows a gain, `then`, when a gem of this kind is cut by `worth`; 0 if it isn't used
    pub fn after(&self, grid: &Grid, kind: Kind, worth: Worth, then: Worth) -> f64 {
        let gains = &grid.gains[kind.side][kind.base];
        let mut c = cutter(gains, kind.base, worth, self.near);
        let gold = mean(&mut c, kind.rarity).1;
        let then = gains
            .iter()
            .map(|x| if worth(*x) > 0.0 { then(*x) } else { 0.0 })
            .collect();
        let mut c = c.followed_by(then, 0.0);
        mean(&mut c, kind.rarity).1 - gold
    }

    /// mean gold of one gem with its price
    pub fn cost(&self, grid: &Grid, kind: Kind, worth: Worth) -> f64 {
        let mut c = cutter(
            &grid.gains[kind.side][kind.base],
            kind.base,
            worth,
            self.near,
        );
        mean(&mut c, kind.rarity).1 + self.prices[kind.side][kind.base][kind.rarity]
    }

    /// The best next step, with gems owned or not, for any `rest`, when gems get dearer by `curve` from `gained` on.
    /// `guess`: a price to start looking from, the last one's.
    pub fn next(
        &self,
        grid: &Grid,
        owned: &[Uncut],
        rest: &Rest,
        curve: &Curve,
        gained: f64,
        guess: f64,
    ) -> Next {
        let even = self.break_even(grid, guess);
        let mut ahead = ToGo::new(curve, gained, grid.ln_cp, rest);
        let stop = rest.at(grid.ln_cp);
        let mut buy = None;
        if let Some(k) = even.kind {
            // A gem that is not used leaves all as it was, so what is to pay now is where a buy just pays: first if
            // this kind is cut at its break-even price. The best cutting for it pays a little less.
            let plain = |gain: f64| even.price * gain;
            let used = self.after(grid, k, &plain, &|_| 1.0);
            let then = self.after(grid, k, &plain, &|gain| ahead.at(gain));
            let left = (self.cost(grid, k, &plain) + then) / used;
            ahead.now = left.min(stop);
            buy = (self.buys(grid, &|gain| ahead.worth(gain)).into_iter())
                .max_by(|a, b| a.net.total_cmp(&b.net))
                .filter(|b| b.net > 0.0 || left < stop)
                .map(|b| b.kind);
        }
        if buy.is_none() {
            // no gems later either
            ahead = ToGo::new(&Curve(vec![]), 0.0, grid.ln_cp, rest);
        }
        let owned: Vec<f64> = self.owned(grid, owned, &|gain| ahead.worth(gain));
        let best = (0..owned.len()).max_by(|&a, &b| owned[a].total_cmp(&owned[b]));
        let act = match (best.filter(|&i| owned[i] > 0.0), buy) {
            (Some(i), _) => Act::Cut(i),
            (None, Some(kind)) => Act::Buy(kind),
            (None, None) => Act::Stop,
        };
        Next {
            act,
            saves: stop - ahead.now,
            owned,
            price: even.price,
            ahead,
        }
    }

    /// mean gold that cutting each of these saves
    pub fn owned(&self, grid: &Grid, owned: &[Uncut], worth: Worth) -> Vec<f64> {
        let of = |u: &Uncut| {
            let mut c = cutter(&grid.gains[u.side][u.base], u.base, worth, self.near);
            c.start(u.rarity, u.effects);
            c.value * UNIT
        };
        owned.par_iter().map(of).collect()
    }
}

/// Buying one kind until a gem improves the grid
#[derive(Clone, Copy, Debug)]
pub struct Stretch {
    pub kind: Kind,
    /// gold per 1% CP it comes to on average
    pub price: f64,
    /// % CP gained before it, and by it
    pub from: f64,
    pub gain: f64,
    pub gems: usize,
    pub gold: f64,
}

impl Place<'_> {
    /// Buys at the break-even price of each grid until that reaches `most`.
    pub fn run(&self, start: &Grid, most: f64, seed: u64) -> Vec<Stretch> {
        self.run_seen(start, most, seed, &mut |_, _| ())
    }

    /// `look` gets every grid (its gains may be of the best kinds only) and its price
    pub fn run_seen(
        &self,
        start: &Grid,
        most: f64,
        seed: u64,
        look: &mut dyn FnMut(&Grid, f64),
    ) -> Vec<Stretch> {
        let mut rng = StdRng::seed_from_u64(seed);
        let (mut out, mut grid, mut guess) = (vec![], None::<Grid>, 1e5);
        // side and base of the best kinds, and when all were last compared
        let (mut top, mut compared) = (vec![], 0.0);
        loop {
            let at = grid.as_ref().unwrap_or(start);
            let from = 100.0 * (at.ln_cp - start.ln_cp);
            let even = self.break_even(at, guess);
            let done = !(even.price < most);
            if (done || even.price > 2.0 * guess) && compared < from {
                grid = Some(self.grid(&at.gems));
                compared = from;
                top.clear();
                continue;
            }
            look(at, even.price);
            if done {
                return out;
            }
            let kind = even.kind.unwrap();
            if top.is_empty() {
                top = even.top;
            }
            let (gems, n, gold) = self.until_better(at, kind, &|x| x * even.at, &mut rng);
            let ln_cp = at.ln_cp;
            let all = from - compared > 0.5;
            let next = if all {
                self.grid(&gems)
            } else {
                self.grid_of(&gems, &top)
            };
            if all {
                compared = 100.0 * (next.ln_cp - start.ln_cp);
                top = vec![];
            }
            let gain = 100.0 * (next.ln_cp - ln_cp);
            out.push(Stretch {
                kind,
                price: even.price,
                from,
                gain,
                gems: n,
                gold,
            });
            grid = Some(next);
            guess = even.price;
        }
    }
}

/// % CP over which gems get about twice as dear, from played accounts (0.6 to 2 times right on what buying saves)
const DOUBLE: f64 = 2.1;

impl Curve {
    /// from this price on
    pub fn rising(price: f64) -> Curve {
        let at = |i| price * 2f64.powf(i as f64 * STEP / DOUBLE);
        Curve((0..3000).map(at).take_while(|p| p.is_finite()).collect())
    }

    /// from runs of buying up to a price that is never worth paying
    pub fn new(runs: &[Vec<Stretch>], most: f64) -> Curve {
        let price = |run: &Vec<Stretch>, c: f64| {
            let i = run.partition_point(|x| x.from + x.gain <= c);
            run.get(i).map_or(most, |x| x.price)
        };
        let mean = |i: usize| {
            let c = i as f64 * STEP;
            runs.iter().map(|r| price(r, c)).sum::<f64>() / runs.len() as f64
        };
        Curve((0..).map(mean).take_while(|p| *p < 0.99 * most).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::astrogems::cut::gem_at;
    use crate::astrogems::tests::wearer;
    use std::collections::HashMap;

    // The small game: one core, and a finished gem turns into one of a chain, by the sum of its levels, each better in
    // all than the last. Then the best 4 are always worn and what falls out is never missed, so the worn gems are the
    // whole state. Least sum, then willpower, points and boss level of each.
    type Chain = &'static [(u32, [u32; 3])];
    const LONG: Chain = &[
        (0, [9, 1, 0]),
        (6, [4, 3, 1]),
        (8, [4, 4, 2]),
        (10, [4, 4, 3]),
        (12, [4, 5, 4]),
        (14, [4, 5, 5]),
    ];
    const SHORT: Chain = &[
        (0, [9, 1, 0]),
        (7, [4, 3, 1]),
        (9, [4, 4, 3]),
        (12, [4, 5, 5]),
    ];
    fn class(chain: Chain, g: Gem) -> usize {
        let sum = 9 - g.req.min(9) + g.pt + g.st[2];
        chain.iter().rposition(|x| sum >= x.0).unwrap()
    }
    fn of_class(chain: Chain, c: usize) -> Gem {
        let [req, pt, boss] = chain[c].1;
        Gem {
            req,
            pt,
            st: [0, 0, boss],
        }
    }
    fn long(g: Gem) -> Gem {
        of_class(LONG, class(LONG, g))
    }
    fn short(g: Gem) -> Gem {
        of_class(SHORT, class(SHORT, g))
    }

    type State = [usize; 4];
    fn with(s: State, c: usize) -> State {
        let mut s = s;
        if c > s[0] {
            s[0] = c;
            s.sort();
        }
        s
    }

    struct Toy<'a> {
        chain: Chain,
        place: Place<'a>,
        grids: HashMap<State, Grid>,
        /// by the sum of their classes, best first
        layers: Vec<Vec<State>>,
    }

    impl Toy<'_> {
        fn new<'a>(wearer: &'a Wearer, chain: Chain, kinds: &[(usize, usize)]) -> Toy<'a> {
            let classes = chain.len();
            let mut prices = [[[f64::INFINITY; 3]; 3]; 2];
            let all = super::prices(&Market::korea());
            for &(base, rarity) in kinds {
                prices[0][base][rarity] = all[0][base][rarity];
            }
            let mut cores = [Core::NONE; 6];
            cores[2] = wearer.core("질서 별", 3);
            let place = Place {
                wearer,
                cores,
                prices,
                seen: if classes == 4 { short } else { long },
                keep: 0,
                near: false,
            };
            let mut states = vec![];
            for i in 0..classes.pow(4) {
                let s = [0, 1, 2, 3].map(|k| i / classes.pow(3 - k) % classes);
                if s.is_sorted() {
                    states.push(s);
                }
            }
            let grid = |s: &State| {
                let gems = s
                    .iter()
                    .filter(|c| **c > 0)
                    .map(|c| of_class(chain, *c))
                    .collect();
                (*s, place.grid(&[gems, vec![]]))
            };
            let grids = states.par_iter().map(grid).collect();
            let mut layers = vec![vec![]; 4 * classes - 3];
            for s in states {
                layers[4 * classes - 4 - s.iter().sum::<usize>()].push(s);
            }
            Toy {
                chain,
                place,
                grids,
                layers,
            }
        }

        // where each finished gem leads
        fn ends(&self, s: State, base: usize) -> Vec<State> {
            (0..10000)
                .map(|i| gem_at(base, i).map_or(s, |g| with(s, class(self.chain, g))))
                .collect()
        }

        /// the least mean gold still to pay from every state, by solving each against those above it
        fn exact(&self, rest: &Rest) -> HashMap<State, f64> {
            let mut v = HashMap::new();
            for layer in &self.layers {
                let one = |&s: &State| {
                    let stop = rest.at(self.grids[&s].ln_cp);
                    let sold = |b: &usize| self.place.prices[0][*b].iter().any(|p| p.is_finite());
                    let ends: Vec<(usize, Vec<f64>)> = (0..3)
                        .filter(sold)
                        .map(|b| {
                            (
                                b,
                                self.ends(s, b)
                                    .iter()
                                    .map(|t| if *t == s { f64::INFINITY } else { v[t] })
                                    .collect(),
                            )
                        })
                        .collect();
                    // what the best buy is over (or under) at `left`
                    let net = |left: f64| {
                        let mut best = f64::NEG_INFINITY;
                        for (base, ends) in &ends {
                            let term = ends.iter().map(|x| (left - x).max(0.0) / UNIT).collect();
                            let mut c = Cutter::new(term, *base, 2, STARTS[0].0, 1.0 / UNIT, None);
                            for r in 0..3 {
                                if self.place.prices[0][*base][r].is_finite() {
                                    best = best
                                        .max(mean(&mut c, r).0 - self.place.prices[0][*base][r]);
                                }
                            }
                        }
                        best
                    };
                    // convex and rising, 0 where the state is worth its best buy: secants from the right
                    let (mut a, mut at_a) = (stop, net(stop));
                    if at_a <= 0.0 {
                        return (s, stop);
                    }
                    let mut b = a - 1e-3 * at_a;
                    loop {
                        let at_b = net(b);
                        let next = b - at_b * (a - b) / (at_a - at_b);
                        (a, at_a, b) = (b, at_b, next);
                        if (a - b).abs() < 0.5 {
                            break;
                        }
                    }
                    (s, b)
                };
                let done: Vec<_> = layer.par_iter().map(one).collect();
                v.extend(done);
            }
            v
        }

        /// what a rule really pays from every state: it gives the next kind and what gains are worth, or stops
        fn paid(&self, rest: &Rest, rule: &(dyn Fn(&Grid) -> Plan + Sync)) -> HashMap<State, f64> {
            let mut v: HashMap<State, f64> = HashMap::new();
            for layer in &self.layers {
                let one = |&s: &State| {
                    let grid = &self.grids[&s];
                    let Some((kind, worth)) = rule(grid) else {
                        return (s, rest.at(grid.ln_cp));
                    };
                    let solve = |same: f64, on: f64| {
                        let after = (self.ends(s, kind.base).iter())
                            .map(|t| if *t == s { same } else { on * v[t] })
                            .collect();
                        let c = cutter(&grid.gains[0][kind.base], kind.base, &*worth, false);
                        mean(&mut c.followed_by(after, same), kind.rarity).1
                    };
                    let (gold, all) = (solve(0.0, 0.0), solve(0.0, 1.0));
                    let same = solve(1.0, 0.0) - gold;
                    (
                        s,
                        (all + self.place.prices[0][kind.base][kind.rarity]) / (1.0 - same),
                    )
                };
                let done: Vec<_> = layer.par_iter().map(one).collect();
                v.extend(done);
            }
            v
        }
    }

    type Plan = Option<(Kind, Box<dyn Fn(f64) -> f64 + Sync>)>;

    /// (what the best saves from no gems, by rule what it loses there and over all states together, in shares of that)
    fn against(toy: &Toy, rest: &Rest, curve: &Curve) -> (f64, Vec<(&'static str, f64, f64)>) {
        let empty = &toy.grids[&[0; 4]];
        let exact = toy.exact(rest);
        let place = &toy.place;
        let gained = |g: &Grid| 100.0 * (g.ln_cp - empty.ln_cp);
        let present = |g: &Grid| -> Plan {
            let (r, c) = (rest.clone(), g.ln_cp);
            let worth = move |x: f64| r.at(c) - r.at(c + x / 100.0);
            let all = place.buys(g, &worth);
            let best = all
                .iter()
                .max_by(|a, b| a.net.total_cmp(&b.net))
                .filter(|b| b.net > 0.0)?;
            Some((best.kind, Box::new(worth)))
        };
        let even = |g: &Grid| -> Plan {
            let e = place.break_even(g, 1e5);
            let ahead = ToGo::new(curve, gained(g), g.ln_cp, rest);
            let on = match rest {
                Rest::Price(p) => e.price < *p,
                _ => ahead.now < rest.at(g.ln_cp),
            };
            (on && e.kind.is_some())
                .then(|| (e.kind.unwrap(), Box::new(move |x: f64| x * e.price) as _))
        };
        let next = |g: &Grid| -> Plan {
            let next = place.next(g, &[], rest, curve, gained(g), 1e5);
            let Act::Buy(kind) = next.act else {
                return None;
            };
            Some((kind, Box::new(move |x: f64| next.ahead.worth(x))))
        };
        let rules: [(&str, &(dyn Fn(&Grid) -> Plan + Sync)); 3] = [
            ("present grid", &present),
            ("break-even", &even),
            ("next", &next),
        ];
        let stop = |s: &State| rest.at(toy.grids[s].ln_cp);
        let all: f64 = exact.iter().map(|(s, v)| stop(s) - v).sum();
        let none = [0; 4];
        let saved = stop(&none) - exact[&none];
        let lost = rules.map(|(name, rule)| {
            let paid = toy.paid(rest, rule);
            // nobody pays less than the exact best
            assert!(exact.iter().all(|(s, v)| paid[s] > v - 1.0), "{name}");
            let sum: f64 = exact.iter().map(|(s, v)| paid[s] - v).sum();
            (name, (paid[&none] - exact[&none]) / saved, sum / all)
        });
        (saved, lost.to_vec())
    }

    fn curve(toy: &Toy) -> Curve {
        let runs: Vec<_> = (0..8)
            .into_par_iter()
            .map(|i| toy.place.run(&toy.grids[&[0; 4]], 3e7, i))
            .collect();
        Curve::new(&runs, 3e7)
    }

    // ten small stairs of 100k up to `to` % CP from no gems, the last with `high` more
    fn stairs(toy: &Toy, to: f64, high: f64) -> Rest {
        let at = |i: usize| toy.grids[&[0; 4]].ln_cp + to / 1000.0 * i as f64 - 1e-9;
        let mut s: Vec<(f64, f64)> = (0..10)
            .map(|i| (at(i), high + 1e5 * (10 - i) as f64))
            .collect();
        s.push((at(10), 0.0));
        Rest::stairs(s)
    }

    /// over ten minutes: the small game with more kinds and a longer chain
    #[test]
    #[ignore]
    fn exact_long() {
        let w = wearer(Role::Dps);
        for kinds in [[(1, 2), (0, 2)], [(1, 1), (1, 0)]] {
            let toy = Toy::new(&w, LONG, &kinds);
            let curve = curve(&toy);
            let one = |name: &str, rest: Rest| {
                println!("{kinds:?} {name}: {:.3?}", against(&toy, &rest, &curve));
            };
            one("1M a % CP", Rest::Price(1e6));
            one("tall stair at 7.3%", stairs(&toy, 7.3, 1e6));
            one("out of reach at 9%", stairs(&toy, 9.0, 1e7));
        }
    }

    /// against the exact best with buying without end, for a price and for a tall stair
    #[test]
    fn next_is_nearly_exact() {
        let w = wearer(Role::Dps);
        let toy = Toy::new(&w, SHORT, &[(1, 2)]);
        let curve = curve(&toy);
        for rest in [Rest::Price(1e6), stairs(&toy, 7.3, 1e6)] {
            let (saved, lost) = against(&toy, &rest, &curve);
            println!("saves {saved:.0}: {lost:.3?}");
            // with pheons gems save little before the tall stair, so 8% there is about 25k gold
            let most = if matches!(rest, Rest::Price(_)) {
                0.02
            } else {
                0.1
            };
            assert!(saved > 0.0 && lost[2].1 < most && lost[2].2 < most);
        }
    }

    /// With nothing for sale every owned gem is cut just as before there was any buying, and buying only adds.
    #[test]
    fn no_worse_than_without_buying() {
        let all = crate::accounts::Account::read();
        for role in [Role::Dps, Role::Support] {
            let a = all
                .iter()
                .find(|a| !a.held && a.character.role() == role && a.character.cp > 4500.0)
                .unwrap();
            let (wearer, cores, gems) = worn(&a.character);
            let none = [[[f64::INFINITY; 3]; 3]; 2];
            let place = |prices| Place {
                wearer: &wearer,
                cores,
                prices,
                seen: |g| g,
                keep: 4,
                near: true,
            };
            let (no, yes) = (place(none), place(prices(&Market::korea())));
            let grid = no.grid(&gems);
            let g = 3e5;
            let curve = Curve::rising(1e5);
            let next = |p: &Place| p.next(&grid, &a.uncut, &Rest::Price(g), &curve, 0.0, 1e5);
            let (no, yes) = (next(&no), next(&yes));
            assert_eq!(no.saves, 0.0);
            for (u, x) in a.uncut.iter().zip(&no.owned) {
                let term = grid.gains[u.side][u.base].clone();
                let old = Cutter::near(term, u.base, u.rarity, u.effects, 1.0 / g, None).value * g;
                assert!((x - old).abs() < 1e-3 * old + 1.0, "{x} {old}");
            }
            println!(
                "{role:?}: owned gems {:.0?} without buying, {:.0?} with, which saves {:.0}",
                no.owned, yes.owned, yes.saves
            );
            assert!(yes.saves > 0.0);
        }
    }
}
