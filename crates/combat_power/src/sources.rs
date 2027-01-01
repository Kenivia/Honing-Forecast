//! Where materials and things bought whole come from besides the market: owned boxes, coins, token shops, bundles for gold
//! (research/combat-power-gate/README.md, "Chests and other sources"). Each is a `Way`, and `choose` says how often to take it.
use crate::astrogems::buy;
use crate::astrogems::least::solve;
use crate::character::Character;
use crate::game::Act;
use crate::gate::{PIECES, Rule, Runs, Sure, Turn, slots};
use crate::items::Items;
use crate::system::{ACCESSORY_CORE, Amounts, HONED, MATERIALS, Market, Stock, TREASURE_CORE};
use rayon::prelude::*;
use serde::Deserialize;

/// One option of a box, or one thing in a shop: what taking it once costs and gives.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Way {
    pub gold: f64,
    /// in the order of `MATERIALS`
    pub gives: Amounts,
    pub items: Items,
    /// which limits it draws on, and how much of each
    pub draws: Vec<(usize, usize)>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Sources {
    pub ways: Vec<Way>,
    /// boxes of a stack, coins, tokens, or purchases left
    pub limits: Vec<usize>,
}

/// What the linear program is asked: to cover this use, with what is left over worth so much.
#[derive(Clone, Copy, Default)]
struct Ask {
    used: Amounts,
    over: Amounts,
}

/// how often each way is taken, and what is to pay then
#[derive(Clone)]
struct Tried {
    times: Vec<usize>,
    gold: f64,
    ask: Ask,
    /// what honing uses if it brings a quarter to all of the need, and the prices it is planned at
    uses: Vec<Amounts>,
    prices: Vec<Amounts>,
}

/// what a leftover counts for, of its price, where it only breaks a tie
const LITTLE: f64 = 0.02;
/// answers that differ by less of every limit are the same
const SAME: f64 = 0.02;
/// boxes of materials that are moved one by one if there are no more of them, where rounding matters
const FEW: usize = 20;
/// how many of the best answers are gone on from
const KEPT: usize = 3;
/// how often all is asked again by what the best plan so far uses
const AGAIN: usize = 2;

impl Sources {
    /// so many of something, each for one of these
    pub fn add(&mut self, count: usize, options: Vec<Way>) {
        let limit = self.limits.len();
        self.limits.push(count);
        self.ways.extend(options.into_iter().map(|mut w| {
            if w.draws.iter().all(|d| d.0 != limit) {
                w.draws.push((limit, 1));
            }
            w
        }));
    }

    /// growth coins at the coin shop's rates
    pub fn coins(&mut self, second: bool, count: usize) {
        use crate::system::{ARMOUR_STONE, FUSION, WEAPON_STONE};
        let options: &[(usize, usize, f64)] = match second {
            false => &[
                (10, WEAPON_STONE, 3.0),
                (10, ARMOUR_STONE, 30.0),
                (20, FUSION, 1.0),
                (125, ACCESSORY_CORE, 1.0),
                (375, TREASURE_CORE, 1.0),
            ],
            true => &[(50, ACCESSORY_CORE, 1.0), (150, TREASURE_CORE, 1.0)],
        };
        let limit = self.limits.len();
        let way = |(price, m, n): &(usize, usize, f64)| Way {
            draws: vec![(limit, *price)],
            ..Way::of(*m, *n)
        };
        self.add(count, options.iter().map(way).collect());
    }

    /// how often a way can be taken with these limits
    pub fn most(&self, way: usize, limits: &[usize]) -> usize {
        let draws = self.ways[way].draws.iter();
        draws.map(|(l, n)| limits[*l] / n).min().unwrap()
    }

    /// what is left of the limits; none if that is too much
    pub fn left(&self, times: &[usize]) -> Option<Vec<usize>> {
        let mut left = self.limits.clone();
        for (w, n) in self.ways.iter().zip(times) {
            for (l, each) in &w.draws {
                left[*l] = left[*l].checked_sub(each * n)?;
            }
        }
        Some(left)
    }

    /// What is owned after taking each way so often, and the gold for that.
    pub fn open(&self, times: &[usize], stock: &Stock, items: &Items) -> (Stock, Items, f64) {
        let (mut stock, mut items, mut gold) = (*stock, items.clone(), 0.0);
        for (w, n) in self.ways.iter().zip(times) {
            (0..MATERIALS.len()).for_each(|m| stock.0[m] += w.gives[m] * *n as f64);
            items.add(&w.items, *n);
            gold += w.gold * *n as f64;
        }
        (stock, items, gold)
    }

    /// The ways but those that are `set` taken so that a use is covered for the least gold, with the market as the last resort.
    fn fill(
        &self,
        times: &[usize],
        set: &[bool],
        stock: &Stock,
        ask: &Ask,
        market: &Amounts,
    ) -> Vec<usize> {
        let (w, m) = (self.ways.len(), MATERIALS.len());
        let given = self.only(times, set);
        let left = self.left(&given).unwrap();
        let own = self.open(&given, stock, &Items::default()).0;
        let free = |k: usize| !set[k];
        let over = |k: usize| {
            (0..m)
                .map(|i| ask.over[i] * self.ways[k].gives[i])
                .sum::<f64>()
        };
        // times of each way, then units bought of each material; in gold over the dearest way, for the solver's sake
        let most = self.ways.iter().map(|x| x.gold).fold(100.0, f64::max);
        let want: Vec<f64> = (0..w)
            .map(|k| (over(k) - self.ways[k].gold) / most)
            .chain((0..m).map(|i| -market[i] / most))
            .collect();
        let mut rows = self.rows(&left, w + m, free);
        for i in (0..m).filter(|i| ask.used[*i] > own.0[*i]) {
            let gives = (0..w).map(|k| (k, -self.ways[k].gives[i] / ask.used[i]));
            let row = gives.chain([(w + i, -1.0 / ask.used[i])]).collect();
            rows.push((row, own.0[i] / ask.used[i] - 1.0));
        }
        let mut x = solve(&want, &vec![0.0; w + m], &rows);
        x.truncate(w);
        // whole times: rounded down, then up where there is most over, and for gold only from a half
        let mut times: Vec<usize> = (0..w)
            .map(|k| {
                if free(k) {
                    (x[k].max(0.0) + 1e-4) as usize
                } else {
                    given[k]
                }
            })
            .collect();
        let mut by: Vec<(f64, usize)> = (0..w)
            .filter(|k| free(*k))
            .map(|k| (x[k] - times[k] as f64, k))
            .filter(|(over, k)| *over > if self.ways[*k].gold > 0.0 { 0.5 } else { 0.01 })
            .collect();
        by.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, k) in by {
            times[k] += 1;
            if self.left(&times).is_none() {
                times[k] -= 1;
            }
        }
        times
    }

    /// the limits as rows of the program, for the ways that may be taken, and nothing under 0
    fn rows(
        &self,
        left: &[usize],
        unknowns: usize,
        free: impl Fn(usize) -> bool,
    ) -> Vec<(Vec<(usize, f64)>, f64)> {
        let mut rows: Vec<_> = left.iter().map(|l| (vec![], *l as f64)).collect();
        for (k, w) in self.ways.iter().enumerate() {
            match free(k) {
                true => (w.draws.iter()).for_each(|(l, n)| rows[*l].0.push((k, *n as f64))),
                false => rows.push((vec![(k, 1.0)], 0.0)),
            }
        }
        rows.extend((0..unknowns).map(|k| (vec![(k, -1.0)], 0.0)));
        rows
    }

    /// how many times a use of honing the ways could cover, those for gold too or not
    fn times(&self, given: &[usize], stock: &Stock, used: &Amounts, paid: bool) -> f64 {
        let w = self.ways.len();
        let own = self.open(given, stock, &Items::default()).0;
        let free = |k: usize| self.ways[k].items.is_empty() && (paid || self.ways[k].gold == 0.0);
        let mut want = vec![0.0; w + 1];
        want[w] = 1.0;
        let mut rows = self.rows(&self.left(given).unwrap(), w + 1, free);
        rows.push((vec![(w, 1.0)], 1e3));
        for i in (0..HONED).filter(|i| used[*i] > 0.0) {
            let gives = (0..w).map(|k| (k, -self.ways[k].gives[i] / used[i]));
            rows.push((gives.chain([(w, 1.0)]).collect(), own.0[i] / used[i]));
        }
        solve(&want, &vec![0.0; w + 1], &rows)[w].max(1.0)
    }

    fn same(&self, a: &[usize], b: &[usize]) -> bool {
        self.ways.iter().zip(a.iter().zip(b)).all(|(w, (a, b))| {
            let off = |d: &(usize, usize)| (a.abs_diff(*b) * d.1) as f64;
            a == b
                || w.items.is_empty()
                    && (w.draws.iter()).all(|d| off(d) <= SAME * self.limits[d.0] as f64)
        })
    }

    /// How often to take each way for so much % CP, and what is to pay then as planned.
    ///
    /// Materials: a linear program covers what a plan would use, and more of it, as far as the ways could feed honing; each
    /// answer is planned. Things bought whole are tried a few more and a few fewer at a time, the materials fitted around them.
    pub fn choose(&self, player: &Player, target: f64) -> (Vec<usize>, f64) {
        let none = vec![0; self.ways.len()];
        let market = &player.market.materials;
        let look = |all: Vec<(Vec<usize>, Ask)>, tried: &mut Vec<Tried>| {
            let mut new: Vec<(Vec<usize>, Ask)> = vec![];
            for x in all {
                let known = tried
                    .iter()
                    .map(|t| &t.times)
                    .chain(new.iter().map(|n| &n.0));
                if !known.into_iter().any(|t| self.same(t, &x.0)) {
                    new.push(x);
                }
            }
            // more is never dearer once the prices of the plan without it are looked at too
            let also = tried[0].prices.clone();
            let plan = |(times, ask)| player.planned(self, times, ask, target, &also);
            tried.par_extend(new.into_par_iter().with_max_len(1).map(plan));
        };
        let best = |tried: &[Tried]| -> Tried {
            (tried.iter().min_by(|a, b| a.gold.total_cmp(&b.gold)))
                .unwrap()
                .clone()
        };
        let first = |tried: &[Tried]| -> Vec<Tried> {
            let mut by: Vec<&Tried> = tried.iter().collect();
            by.sort_by(|a, b| a.gold.total_cmp(&b.gold));
            by.into_iter().take(KEPT).cloned().collect()
        };
        let mut tried = vec![player.planned(self, none, Ask::default(), target, &[])];
        let most = |k: usize| self.most(k, &self.limits);
        let all = 0..self.ways.len();
        let whole: Vec<bool> = (all.clone())
            .map(|k| !self.ways[k].items.is_empty())
            .collect();
        let few: Vec<bool> = (all.clone()).map(|k| whole[k] || most(k) <= FEW).collect();
        for _ in 0..AGAIN {
            let now = best(&tried);
            let fill = |times: &[usize], set: &[bool], ask: Ask| {
                let times = self.fill(times, set, &player.stock, &ask, market);
                (times, ask)
            };
            let asks = self.asks(&now, &whole, &player.stock, market);
            let filled = asks.into_iter().map(|a| fill(&now.times, &whole, a));
            look(filled.collect(), &mut tried);
            // one way as often more or fewer as there can be, then two thirds of that, and so on, with the materials fitted around it
            // again, and in the end with each of few left as it is; from a few of the best, as several may have to change at once
            let mut part = (all.clone())
                .filter(|k| few[*k])
                .map(most)
                .max()
                .unwrap_or(0);
            while part > 0 {
                let from = first(&tried);
                let mut new = vec![];
                for (now, k) in from.iter().flat_map(|t| (all.clone()).map(move |k| (t, k))) {
                    if !few[k] {
                        continue;
                    }
                    let mut set = whole.clone();
                    set[k] = true;
                    for set in [&set, &few].into_iter().take(1 + (part == 1) as usize) {
                        let moved = self.moved(&now.times, k, part, set);
                        new.extend(moved.iter().map(|t| fill(t, set, now.ask)));
                    }
                }
                look(new, &mut tried);
                if (first(&tried).iter().zip(&from)).all(|(a, b)| a.times == b.times) {
                    part = part * 2 / 3;
                }
            }
        }
        let best = best(&tried);
        (best.times, best.gold)
    }

    /// these ways as often as they are, the others never
    fn only(&self, times: &[usize], set: &[bool]) -> Vec<usize> {
        let of = |(n, s): (&usize, &bool)| n * *s as usize;
        times.iter().zip(set).map(of).collect()
    }

    /// what to ask after a plan
    fn asks(&self, now: &Tried, whole: &[bool], stock: &Stock, market: &Amounts) -> Vec<Ask> {
        let one =
            |m: usize| -> Amounts { std::array::from_fn(|i| market[i] * (i == m) as u8 as f64) };
        // as much as there can be of each, and all that is under the market's price
        let used = Amounts::default();
        let mut asks: Vec<Ask> = (0..MATERIALS.len())
            .map(one)
            .chain([*market])
            .map(|over| Ask { used, over })
            .collect();
        let given = self.only(&now.times, whole);
        for used in &now.uses {
            let [free, all] = [false, true].map(|paid| self.times(&given, stock, used, paid));
            for by in [1.0, free.sqrt(), free, (free * all).sqrt(), all] {
                for core in [ACCESSORY_CORE, TREASURE_CORE] {
                    for worth in [LITTLE, 1.0] {
                        asks.push(Ask {
                            used: used.map(|x| by * x),
                            over: one(core).map(|x| worth * x),
                        });
                    }
                }
            }
        }
        asks
    }

    /// One way taken so many times more or fewer, and if it needs them instead of another of those that are `set`.
    fn moved(&self, times: &[usize], k: usize, by: usize, set: &[bool]) -> Vec<Vec<usize>> {
        let mut from = self.only(times, set);
        let mut all = vec![];
        let by = by.min(self.most(k, &self.limits));
        // fewer of something free only make room for what is not set
        let rival = |j: usize| {
            let same = |d: &(usize, usize)| self.ways[k].draws.iter().any(|x| x.0 == d.0);
            !set[j] && self.ways[j].draws.iter().any(same)
        };
        if self.ways[k].gold > 0.0 || (0..times.len()).any(rival) {
            let mut less = from.clone();
            less[k] -= by.min(from[k]);
            all.push(less);
        }
        from[k] += by;
        if self.left(&from).is_some() {
            // or in place of something for gold, which shares no limit but does the same
            for j in (0..times.len()).filter(|j| *j != k && from[*j] > 0) {
                if self.ways[j].gold > 0.0 {
                    let mut other = from.clone();
                    other[j] = 0;
                    all.push(other);
                }
            }
            all.push(from);
            return all;
        }
        for j in (0..times.len()).filter(|j| *j != k && from[*j] > 0) {
            let mut other = from.clone();
            while other[j] > 0 && self.left(&other).is_none() {
                other[j] -= 1;
            }
            // as many as the others leave
            while self.left(&other).is_none() {
                other[k] -= 1;
            }
            all.push(other);
        }
        all
    }
}

impl Way {
    pub fn of(material: usize, amount: f64) -> Way {
        let mut gives = Amounts::default();
        gives[material] = amount;
        Way {
            gives,
            ..Way::default()
        }
    }

    pub fn item(items: Items) -> Way {
        Way {
            items,
            ..Way::default()
        }
    }
}

/// Boxes of materials in the middle of a play. They are planned with as if open, each way taken as often as `times`, but one is
/// only opened when something in it is needed, and those still closed can be split anew.
#[derive(Clone)]
pub struct Closed {
    /// with the limits that are left
    pub sources: Sources,
    times: Vec<usize>,
    /// what is open of the stock that is planned with
    pub open: Stock,
}

impl Closed {
    /// The ways that give things bought whole are taken at once: what those come to, and the others closed.
    pub fn new(
        sources: &Sources,
        times: &[usize],
        stock: &Stock,
        items: &Items,
    ) -> (Closed, Items, f64) {
        let whole: Vec<bool> = sources.ways.iter().map(|w| !w.items.is_empty()).collect();
        let now = sources.only(times, &whole);
        let (open, items, gold) = sources.open(&now, stock, items);
        let closed = Closed {
            sources: Sources {
                limits: sources.left(&now).unwrap(),
                ways: sources.ways.clone(),
            },
            times: times.iter().zip(&now).map(|(a, b)| a - b).collect(),
            open,
        };
        (closed, items, gold)
    }

    /// what is planned with
    pub fn stock(&self) -> Stock {
        (self
            .sources
            .open(&self.times, &self.open, &Items::default()))
        .0
    }

    /// Opens what a use needs, in `done` before `at`, and uses it: gold for the ways.
    pub fn used(&mut self, used: &Amounts, market: &Market, done: &mut Vec<Act>, at: usize) -> f64 {
        let mut gold = 0.0;
        for m in (0..MATERIALS.len()).filter(|m| used[*m] > 0.0) {
            // what is free, before what could be sold
            let lots: f64 = market.lots(m).iter().map(|lot| lot.0).sum();
            while (self.open.0[m] - lots).max(0.0) < used[m] - 1e-9 {
                let gives = |k: &usize| self.times[*k] > 0 && self.sources.ways[*k].gives[m] > 0.0;
                let Some(k) = (0..self.times.len()).find(gives) else {
                    break;
                };
                let way = &self.sources.ways[k];
                (self.open.0.iter_mut().zip(&way.gives)).for_each(|(a, b)| *a += b);
                gold += way.gold;
                (way.draws.iter()).for_each(|(l, n)| self.sources.limits[*l] -= n);
                self.times[k] -= 1;
                done.insert(at, Act::Open(k, 1));
            }
        }
        self.open = self.open.less(used);
        gold
    }

    /// those still closed split for what is still to be used
    pub fn split(&self, still: &Amounts, market: &Market) -> Closed {
        let whole: Vec<bool> = (self.sources.ways.iter())
            .map(|w| !w.items.is_empty())
            .collect();
        let ask = Ask {
            used: *still,
            over: market.materials.map(|x| LITTLE * x),
        };
        let none = vec![0; self.times.len()];
        let times = (self.sources).fill(&none, &whole, &self.open, &ask, &market.materials);
        Closed {
            times,
            ..self.clone()
        }
    }

    /// gold for the ways that are still to be taken
    pub fn gold(&self) -> f64 {
        let ways = self.sources.ways.iter().zip(&self.times);
        ways.map(|(w, n)| w.gold * *n as f64).sum()
    }
}

/// Who the sources are for, and what is owned already.
pub struct Player<'a> {
    pub c: &'a Character,
    pub market: &'a Market,
    pub runs: &'a Runs,
    pub stock: Stock,
    pub items: Items,
}

impl Player<'_> {
    /// What is to pay for so much % CP by how often each way is taken: the gold for the ways, and the cheapest plan then.
    pub fn golds(&self, sources: &Sources, all: &[Vec<usize>], target: f64) -> Vec<f64> {
        let ask = Ask::default();
        let none = self.planned(sources, vec![0; sources.ways.len()], ask, target, &[]);
        let gold = |x: &Vec<usize>| {
            self.planned(sources, x.clone(), ask, target, &none.prices)
                .gold
        };
        all.par_iter().with_max_len(1).map(gold).collect()
    }

    fn planned(
        &self,
        sources: &Sources,
        times: Vec<usize>,
        ask: Ask,
        target: f64,
        also: &[Amounts],
    ) -> Tried {
        let (stock, items, mut gold) = sources.open(&times, &self.stock, &self.items);
        let (c, market, _) = items.used(self.c, self.market);
        let need = target - 100.0 * (c.cp / self.c.cp).ln();
        let (mut uses, mut prices) = (vec![], vec![]);
        if need > 1e-9 {
            // an astrogem is worth what one costs, if any are bought: plans with more of them would need runs of their own
            if !self.runs.by.is_empty() {
                let all = buy::prices(self.market);
                let least = all.iter().flatten().map(|p| p[0]).fold(f64::MAX, f64::min);
                gold -= (items.epics - self.items.epics) as f64 * least;
            }
            let sure = Sure::more(&c, &market, &stock, 6, need, also);
            prices = sure.prices(need, 2);
            let mut slots = slots(&c, &market, true);
            let order = [Turn::Slots(true), Turn::Gems, Turn::Slots(false)];
            gold += Rule::fixed(&order, &stock).gold(
                need,
                &mut slots,
                (&sure, self.runs, &market, &stock),
            );
            let start = PIECES.map(|p| c.slots[p].1 as u8);
            uses = [0.25, 0.5, 0.75, 1.0]
                .map(|part| sure.uses(start, part * need))
                .to_vec();
        }
        Tried {
            times,
            gold,
            ask,
            uses,
            prices,
        }
    }
}
