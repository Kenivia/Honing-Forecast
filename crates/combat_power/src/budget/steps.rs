//! Everything under one hard gold budget, in any order (research/combat_power_hard_budget/README.md,
//! "Steps"). A step is one upgrade with its juice and tap cap, one gem cut at a fixed price of gold,
//! or one purchase (skill gem, accessory), and is seen through before the next is picked.
//! `Account::menu` lists the steps open in a state with what each is worth; a policy picks one;
//! `Account::play` plays a policy from any state, the first step forced if asked, and keeps every
//! state, menu, pick and result.
//! What a state is worth (`worth`): the best purchases made and some gold set aside for gems, then the
//! best honing plan, what it leaves going to the gems and purchases left.
use super::gems::{By, Cuts, Cutting, Deck, clamp, g};
use super::{Budget, Curve, Luck, Plan, Spot, Task};
use crate::fixed::Fixed;
use crate::hash;
use hf_core::eval::common::mix_hash;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use serde::Deserialize;
use std::cmp::Ordering;

/// honing plans kept to value a state by
const KEEP: usize = 6;
/// plays behind a plan's value
const INNER: usize = 64;
/// sets of purchases to look ahead with
const SETS: usize = 4;
/// tries per tuned plan
const TRIES: usize = 300;
/// tuned plans of a library, ahead of its seeds
const TUNED: usize = 18;

/// A sure gain bought from other players, which bound gold can't pay.
#[derive(Deserialize, Clone)]
pub struct Good {
    pub name: String,
    pub gold: f64,
    pub pct: f64,
    /// bought only after this one
    #[serde(default)]
    pub after: Option<usize>,
}

#[derive(Clone)]
pub enum Step {
    Hone(Task),
    /// gem, %CP per gold
    Cut(usize, f64),
    Buy(usize),
}

pub enum Outcome {
    /// the tap that succeeded; None: bailed out
    Honed(Option<usize>),
    Cut(Cutting),
    Bought,
}

#[derive(Clone)]
pub struct State {
    pub spot: Spot,
    pub bag: super::gems::Bag,
    /// bit i: good i bought
    pub bought: u64,
}

/// A step picked, and what it was picked from (empty if the policy made no menu).
pub struct Choice {
    pub step: Step,
    pub menu: Vec<(Step, f64)>,
    /// worth of stopping
    pub stop: f64,
    /// what gold left over was taken to buy, only to take luck out
    rest: Curve,
}

impl Choice {
    /// a step with no menu
    pub fn of(step: Step) -> Choice {
        Choice {
            step,
            menu: vec![],
            stop: 0.0,
            rest: Curve::default(),
        }
    }
}

pub struct Log {
    /// before the step
    pub state: State,
    pub choice: Choice,
    pub outcome: Outcome,
}

pub struct Play {
    /// %CP over the start, luck of steps taken out
    pub score: f64,
    pub pct: f64,
    pub end: State,
    pub log: Vec<Log>,
}

/// a state with gold set aside for gems
struct Ahead {
    spot: Spot,
    /// %CP made sure of
    sure: f64,
    /// what gold left over buys
    rest: Curve,
    /// estimated final %CP
    q: f64,
}

/// one account at one budget
pub struct Account<'a> {
    pub b: Budget<'a>,
    pub deck: &'a Deck,
    pub goods: &'a [Good],
    /// plans tuned with honing alone, then their seeds
    alone: Vec<Plan>,
    /// those tuned ones, and as many tuned with gold left over buying the rest
    plans: Vec<Plan>,
    luck: Luck,
    /// what the last gold adds at the start, everything open to it: only to take luck out
    all: Curve,
}

impl<'a> Account<'a> {
    pub fn new(b: Budget<'a>, deck: &'a Deck, goods: &'a [Good]) -> Account<'a> {
        assert!(goods.len() < 64);
        let luck = b.luck(INNER, 2);
        let alone = b.library(TRIES, 1);
        let rest = deck.rest(&deck.begin(), None, &mut Cuts::default());
        let mut out = Account {
            plans: vec![],
            luck,
            all: Curve::default(),
            b,
            deck,
            goods,
            alone,
        };
        out.all = rest.join(&out.goods(0)).join(&out.hull(&out.b.begin()));
        let s = out.begin();
        let gems = deck.left(&s.bag, None, &mut Cuts::default());
        let rest = out.rest(&s.spot, 0, gems);
        let mut plans = out.b.with(rest).library(TRIES, 1);
        plans.truncate(TUNED);
        plans.extend(out.alone[..TUNED].iter().cloned());
        out.plans = plans;
        out
    }

    /// the same plans valued on other luck, with `times` the plays, `deck` likewise
    pub fn again(&self, deck: &'a Deck, times: usize) -> Account<'a> {
        Account {
            luck: self.b.luck(times * INNER, 3),
            deck,
            b: self.b.clone(),
            goods: self.goods,
            alone: self.alone.clone(),
            plans: self.plans.clone(),
            all: self.all.clone(),
        }
    }

    /// %CP by gold of honing alone
    fn hull(&self, s: &Spot) -> Curve {
        Curve::hull(self.b.by_gold(&self.alone, s, &self.luck, 48))
    }

    pub fn begin(&self) -> State {
        State {
            spot: self.b.begin(),
            bag: self.deck.begin(),
            bought: 0,
        }
    }

    /// %CP over the start
    pub fn pct(&self, s: &State) -> f64 {
        self.b.pct(&s.spot) + self.side(s)
    }

    /// %CP of gems and purchases
    fn side(&self, s: &State) -> f64 {
        let goods = self.goods.iter().enumerate();
        let bought = goods.filter(|(i, _)| s.bought >> i & 1 == 1);
        s.bag.pct + bought.map(|(_, x)| x.pct).sum::<f64>()
    }

    /// the purchases left, by gold, as if a part of one could be bought
    fn goods(&self, bought: u64) -> Curve {
        let left = (0..self.goods.len()).filter(|&i| bought >> i & 1 == 0);
        left.fold(Curve::default(), |c, i| {
            let x = &self.goods[i];
            c.join(&Curve::through(&[(0.0, 0.0), (x.gold, x.pct)]))
        })
    }

    /// purchases that can be made now, one of each kind, the most %CP per gold first
    fn open(&self, s: &State) -> Vec<usize> {
        let gold = self.b.purse - self.b.spent(&s.spot);
        let mut out: Vec<usize> = (0..self.goods.len())
            .filter(|&i| {
                let x = &self.goods[i];
                let ready = x.after.is_none_or(|a| s.bought >> a & 1 == 1);
                s.bought >> i & 1 == 0 && ready && x.gold <= gold
            })
            .collect();
        let rate = |i: usize| self.goods[i].pct / self.goods[i].gold;
        let cmp = |a: usize, b: usize| {
            let (x, y) = (self.goods[a].gold, self.goods[b].gold);
            rate(b).total_cmp(&rate(a)).then(x.total_cmp(&y))
        };
        out.sort_by(|&a, &b| cmp(a, b));
        out.dedup_by(|a, b| cmp(*a, *b) == Ordering::Equal);
        out
    }

    /// what a state's honing is worth with gold left over buying `rest`
    fn honing(&self, spot: &Spot, rest: &Curve) -> f64 {
        let b = self.b.with(rest.clone());
        let all = self.plans.iter().map(|p| b.value(p, spot, &self.luck));
        all.fold(b.end(spot), f64::max)
    }

    /// the most %CP of the gems (`gems`) and whole purchases left, by gold
    fn rest(&self, spot: &Spot, bought: u64, gems: Curve) -> Curve {
        let gold = self.b.gold(spot);
        let sets = sets(self.goods, bought, self.b.purse - self.b.spent(spot));
        if sets.len() == 1 {
            return gems;
        }
        let mut xs: Vec<f64> = (0..=100).map(|i| gold * i as f64 / 100.0).collect();
        // both sides of every jump
        xs.extend(sets[1..].iter().flat_map(|x| [x.0 - 1e-3, x.0]));
        xs.sort_by(f64::total_cmp);
        let most = |x: f64| {
            let all = sets.iter().take_while(|y| y.0 <= x);
            all.map(|y| y.1 + gems.at(x - y.0)).fold(0.0, f64::max)
        };
        let points: Vec<(f64, f64)> = xs.into_iter().map(|x| (x, most(x))).collect();
        Curve::through(&points)
    }

    /// the best share of the gold to set aside for gems, their %CP by mean gold and by a limit on it
    fn split(&self, spot: &Spot, bought: u64, (mean, limit): &(Curve, Curve)) -> Ahead {
        let most = mean.most().min(self.b.gold(spot));
        let all = (0..=if most > 0.0 { 4 } else { 0 }).map(|i| {
            let (x, mut spot) = (most * i as f64 / 4.0, *spot);
            self.b.pay(&mut spot, x);
            let sure = mean.at(x);
            let rest = self.rest(&spot, bought, limit.past(x, sure));
            Ahead {
                q: sure + self.honing(&spot, &rest),
                spot,
                sure,
                rest,
            }
        });
        all.max_by(|a, b| a.q.total_cmp(&b.q)).unwrap()
    }

    /// the purchases best made at once, and the rest split with them made
    fn ahead(&self, s: &State, gem: Option<usize>, cuts: &mut Cuts) -> (State, Ahead) {
        let gems = self.gems(s, gem, cuts);
        let mut all = sets(self.goods, s.bought, self.b.purse - self.b.spent(&s.spot));
        if all.len() > SETS {
            let (gold, quick) = (self.b.gold(&s.spot), gems.0.join(&self.hull(&s.spot)));
            let total = |x: &(f64, f64, u64)| x.1 + quick.at(gold - x.0);
            all.sort_by(|x, y| total(y).total_cmp(&total(x)));
            all.truncate(SETS);
        }
        let all = all.into_iter().map(|(gold, _, set)| {
            let mut s = s.clone();
            self.b.trade(&mut s.spot, gold);
            s.bought |= set;
            let mut a = self.split(&s.spot, s.bought, &gems);
            a.sure += self.side(&s);
            a.q += self.side(&s);
            (s, a)
        });
        all.max_by(|a, b| a.1.q.total_cmp(&b.1.q)).unwrap()
    }

    /// %CP of the gems left (but one) by mean gold, and by a limit on it
    fn gems(&self, s: &State, gem: Option<usize>, cuts: &mut Cuts) -> (Curve, Curve) {
        let mean = self.deck.rest(&s.bag, gem, cuts);
        (mean, self.deck.left(&s.bag, gem, cuts))
    }

    /// estimated final %CP from a state
    pub fn worth(&self, s: &State, cuts: &mut Cuts) -> f64 {
        self.ahead(s, None, cuts).1.q
    }

    /// Every step open with its estimated final %CP: each piece's upgrade at its best juice and cap,
    /// each kind of purchase, and the `wide` best gems, at the price the last gold has. The step is
    /// left to pick.
    pub fn menu(&self, s: &State, wide: usize, cuts: &mut Cuts) -> Choice {
        let gold = self.b.gold(&s.spot);
        let (then, a) = self.ahead(s, None, cuts);
        let b = self.b.with(a.rest.clone());
        let hones = b.offers(&self.plans, &a.spot, KEEP, &self.luck);
        let mut menu: Vec<(Step, f64)> = (hones.into_iter())
            .map(|(t, q)| (Step::Hone(t), a.sure + q))
            .collect();
        for i in self.open(s) {
            menu.push((Step::Buy(i), self.score(s, &Step::Buy(i), cuts)));
        }
        if gold >= 900.0 {
            let all = (self.deck.rest(&s.bag, None, cuts)).join(&self.hull(&then.spot));
            let price = clamp(all.slope(self.b.gold(&then.spot)));
            let gems: Vec<usize> = self.deck.top(&s.bag, price).take(wide).collect();
            for i in gems {
                let step = Step::Cut(i, price);
                let q = self.score(s, &step, cuts);
                menu.push((step, q));
            }
        }
        Choice {
            step: Step::Buy(usize::MAX),
            menu,
            stop: self.side(s) + self.b.end(&s.spot),
            rest: a.rest,
        }
    }

    /// estimated final %CP after one given step
    pub fn score(&self, s: &State, step: &Step, cuts: &mut Cuts) -> f64 {
        match step {
            Step::Hone(t) => {
                let (_, a) = self.ahead(s, None, cuts);
                let b = self.b.with(a.rest);
                a.sure + b.offer(&self.plans, &a.spot, KEEP, &self.luck, t)
            }
            &Step::Cut(i, price) => {
                let (s, _) = self.ahead(s, Some(i), cuts);
                let gems = self.gems(&s, Some(i), cuts);
                let after = |spent: f64| {
                    let mut spot = s.spot;
                    self.b.pay(&mut spot, spent);
                    self.split(&spot, s.bought, &gems).q
                };
                let gold = self.b.gold(&s.spot);
                self.side(&s) + (self.deck).worth(&s.bag, (i, price), gold, &after, cuts)
            }
            &Step::Buy(i) => {
                let mut s = s.clone();
                self.b.trade(&mut s.spot, self.goods[i].gold);
                s.bought |= 1 << i;
                self.worth(&s, cuts)
            }
        }
    }

    /// makes a step; also the luck its known mean takes out, to add
    fn step(&self, s: &mut State, c: &Choice, seed: u64, cuts: &mut Cuts) -> (Outcome, f64) {
        match &c.step {
            Step::Hone(t) => {
                // the plan tuned for the whole budget, gold left over counted if the policy does
                let plans = if c.menu.is_empty() {
                    &self.alone
                } else {
                    &self.plans
                };
                let (b, control) = (self.b.with(c.rest.clone()), (&plans[0], &self.luck));
                let (next, taps, swap) = b.hone(&s.spot, t, control, mix_hash(seed, 0));
                s.spot = next;
                (Outcome::Honed(taps), swap)
            }
            &Step::Cut(i, price) => {
                let gold = self.b.gold(&s.spot);
                let w = self.all.slope(gold);
                let cut = (self.deck).cut(&mut s.bag, gold, (i, price), w, seed, cuts);
                self.b.pay(&mut s.spot, cut.gold);
                (Outcome::Cut(cut), cut.swap)
            }
            &Step::Buy(i) => {
                self.b.trade(&mut s.spot, self.goods[i].gold);
                s.bought |= 1 << i;
                (Outcome::Bought, 0.0)
            }
        }
    }

    /// One play from a state, luck keyed by the upgrade or gem, so that plays which order steps
    /// differently share it. `first`: the first step, whatever the policy would do.
    pub fn play(
        &self,
        from: &State,
        mut first: Option<Choice>,
        policy: &mut dyn FnMut(&State, &mut Cuts) -> Option<Choice>,
        seed: u64,
        cuts: &mut Cuts,
    ) -> Play {
        let (mut s, mut log, mut swaps) = (from.clone(), vec![], 0.0);
        cuts.forget();
        while let Some(choice) = first.take().or_else(|| policy(&s, cuts)) {
            let state = s.clone();
            let (outcome, swap) = self.step(&mut s, &choice, seed, cuts);
            assert!(self.b.spent(&s.spot) <= self.b.purse + 1e-3);
            swaps += swap;
            log.push(Log {
                state,
                choice,
                outcome,
            });
        }
        let pct = self.pct(&s);
        Play {
            score: pct + swaps,
            pct,
            end: s,
            log,
        }
    }

    /// The step worth the most, in any order. `explore`: how often it is any step of the menu
    /// instead, by a draw of its own.
    pub fn mixed(
        &self,
        s: &State,
        wide: usize,
        explore: f64,
        seed: u64,
        cuts: &mut Cuts,
    ) -> Option<Choice> {
        let mut c = self.menu(s, wide, cuts);
        let key = mix_hash(hash(&s.bag.grid), mix_hash(s.bag.uncut, s.bought));
        let spot = mix_hash(s.spot.done as u64, self.b.spent(&s.spot).to_bits());
        let mut rng = SmallRng::seed_from_u64(mix_hash(mix_hash(seed, key), spot));
        c.step = if !c.menu.is_empty() && rng.random::<f64>() < explore {
            c.menu[rng.random_range(0..c.menu.len())].0.clone()
        } else {
            let best = (c.menu.iter()).max_by(|a, b| a.1.total_cmp(&b.1));
            best.filter(|b| b.1 > c.stop + 1e-9)?.0.clone()
        };
        Some(c)
    }
}

/// every set of whole purchases left that no cheaper one matches, up to some gold: gold, %CP, members
fn sets(goods: &[Good], bought: u64, gold: f64) -> Vec<(f64, f64, u64)> {
    let had = |i: usize| bought >> i & 1 == 1;
    let mut out = vec![(0.0, 0.0, 0)];
    for root in (0..goods.len()).filter(|&i| !had(i) && goods[i].after.is_none_or(had)) {
        let (mut all, mut sum, mut next) = (out.clone(), (0.0, 0.0, 0), Some(root));
        while let Some(i) = next {
            sum = (sum.0 + goods[i].gold, sum.1 + goods[i].pct, sum.2 | 1 << i);
            all.extend((out.iter()).map(|x| (x.0 + sum.0, x.1 + sum.1, x.2 | sum.2)));
            next = goods.iter().position(|x| x.after == Some(i));
        }
        all.retain(|x| x.0 <= gold.max(0.0));
        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
        let mut top = f64::NEG_INFINITY;
        all.retain(|x| {
            x.1 > top + 1e-9 && {
                top = x.1;
                true
            }
        });
        out = all;
    }
    out
}

/// The fixed orders: gems and purchases, then honing, then the gems and purchases left; or honing
/// first. By the slope of the curves, or at one price throughout (honing from `Fixed::with_g`).
/// Can start from any state.
pub struct Staged<'b, 'a> {
    a: &'b Account<'a>,
    /// what honing adds by gold from the first state asked about
    hull: Option<Curve>,
    price: Option<(usize, &'b Fixed)>,
    stage: usize,
}

impl<'b, 'a> Staged<'b, 'a> {
    pub fn new(a: &'b Account<'a>, price: Option<(usize, &'b Fixed)>, late: bool) -> Self {
        let stage = late as usize;
        Staged {
            a,
            hull: None,
            price,
            stage,
        }
    }

    /// a gem or a purchase, gold being worth `outside` besides
    fn side(&self, s: &State, outside: &Curve, cuts: &mut Cuts) -> Option<Step> {
        let (a, gold) = (self.a, self.a.b.gold(&s.spot));
        let goods = a.open(s);
        let buy = match self.price {
            Some((k, _)) => {
                let rate = |&i: &usize| a.goods[i].pct / a.goods[i].gold * g(k) >= 1.0 - 1e-9;
                goods.first().copied().filter(rate)
            }
            // one of the set that leaves the most, the gold left split by the curves
            None if !goods.is_empty() => {
                let curve = a.deck.rest(&s.bag, None, cuts).join(outside);
                let all = sets(a.goods, s.bought, a.b.purse - a.b.spent(&s.spot));
                let total = |x: &(f64, f64, u64)| x.1 + curve.at(gold - x.0);
                let best = all.iter().max_by(|x, y| total(x).total_cmp(&total(y)));
                let set = best.unwrap().2;
                let ready = |i: &usize| {
                    let had = |a: usize| s.bought >> a & 1 == 1;
                    set >> i & 1 == 1 && a.goods[*i].after.is_none_or(had)
                };
                (0..a.goods.len()).find(ready)
            }
            None => None,
        };
        if buy.is_some() {
            return buy.map(Step::Buy);
        }
        let by = match self.price {
            Some((k, _)) => By::Price(k),
            None => By::Curve(outside.clone()),
        };
        let gem = a.deck.next(&s.bag, gold, &by, cuts);
        gem.map(|(i, price)| Step::Cut(i, price))
    }

    pub fn next(&mut self, s: &State, cuts: &mut Cuts) -> Option<Choice> {
        let a = self.a;
        if self.hull.is_none() {
            self.hull = Some(a.hull(&s.spot));
        }
        loop {
            let step = match (self.stage, self.price) {
                (0, _) => self.side(s, self.hull.as_ref().unwrap(), cuts),
                (1, None) => (a.b.next(&a.alone, &s.spot, KEEP, &a.luck)).map(Step::Hone),
                (1, Some((_, f))) => a.b.priced(f, &s.spot).map(Step::Hone),
                (2, _) => self.side(s, &Curve::default(), cuts),
                _ => return None,
            };
            if step.is_some() {
                return step.map(Choice::of);
            }
            self.stage += 1;
            cuts.forget();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// against every subset that keeps to the chains
    #[test]
    fn sets_are_the_best_subsets() {
        let mut rng = SmallRng::seed_from_u64(1);
        for _ in 0..200 {
            let goods: Vec<Good> = (0..8)
                .map(|i| Good {
                    name: String::new(),
                    gold: rng.random_range(1..20) as f64,
                    pct: rng.random_range(1..9) as f64,
                    after: (i % 3 > 0).then(|| i - 1),
                })
                .collect();
            let bought = [0, 1, 3, 8][rng.random_range(0..4)];
            let cost = rng.random_range(5..80) as f64;
            let best = (0..256u64)
                .filter(|m| m & bought == 0)
                .filter(|m| {
                    let after =
                        |i: usize| goods[i].after.is_none_or(|a| (m | bought) >> a & 1 == 1);
                    (0..8).all(|i| m >> i & 1 == 0 || after(i))
                })
                .map(|m| {
                    let each = (0..8).filter(|i| m >> i & 1 == 1).map(|i| &goods[i]);
                    each.fold((0.0, 0.0), |a, x| (a.0 + x.gold, a.1 + x.pct))
                })
                .filter(|x| x.0 <= cost)
                .fold(0.0, |a, x| f64::max(a, x.1));
            assert_eq!(sets(&goods, bought, cost).last().unwrap().1, best);
        }
    }
}
