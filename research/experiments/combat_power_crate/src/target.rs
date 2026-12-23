//! The cheapest set of upgrades that surely reaches a CP target, for a whole account with owned stock
//! (research/experiments/combat_power_target/README.md, "Owned stock"). At fixed material prices upgrades cost a sum, so
//! the cheapest set is found exactly (`Gear::cheapest`). Prices no higher than the market's never overstate
//! what stock saves by more than a constant, so they also bound the real cost from below, whatever the
//! player does (`Gear::bound`). `Gear::real` is a set's real mean cost.
use crate::World;
use crate::cp::{CpModel, PIECES, VAMBRACE};
use crate::fixed::{Fixed, Outcomes};
use crate::policy::{payload_at, solved};
use ahash::AHashMap;
use rand::Rng;
use rand::rngs::SmallRng;
use std::cell::RefCell;
use std::sync::Arc;

pub mod joint;

pub type Levels = [usize; PIECES];
/// amounts used are followed on this many points up to all that is owned
const GRID: usize = 512;

/// armour, weapon, vambrace
fn kind(p: usize) -> usize {
    p.saturating_sub(4)
}

/// what is owned of a material: worth nothing left over, and worth its price less tax
#[derive(Clone, Copy, Default)]
pub struct Own {
    pub free: f64,
    pub sold: f64,
}

impl Own {
    fn times(&self, x: f64) -> Own {
        Own {
            free: self.free * x,
            sold: self.sold * x,
        }
    }
}

/// A skill gem level to buy
#[derive(Clone, Copy)]
pub struct Buy {
    pub gold: f64,
    pub log: f64,
    pub attack: f64,
}

#[derive(Clone)]
pub struct Gear {
    /// the account, with a little of everything owned
    world: Arc<World>,
    pub model: CpModel,
    pub top: Levels,
    /// levels had by now; CP is still counted from the model's start
    pub from: Levels,
    /// market price and price less tax, by row
    pub price: Vec<f64>,
    pub taxed: Vec<f64>,
    /// place of each row in the payload's labels
    pub rows: Vec<usize>,
    /// by kind: the ladders, and the level of the first
    kinds: Arc<Vec<(Fixed, usize, usize)>>,
    buys: Vec<Buy>,
    /// gold and gain of the purchases worth making, by vambrace level
    deals: Vec<Vec<(f64, f64)>>,
}

/// how an upgrade is done, with what it uses on average
pub struct Way {
    pub how: Outcomes,
    pub used: Vec<f64>,
    pub flat: f64,
}

fn way(how: Outcomes, rows: usize) -> Way {
    let mean =
        |f: &dyn Fn(usize) -> f64| -> f64 { how.p.iter().enumerate().map(|(i, p)| p * f(i)).sum() };
    let used = (0..rows).map(|r| mean(&|i| how.used[i][r])).collect();
    let flat = mean(&|i| how.flat[i]);
    Way { how, used, flat }
}

/// Every upgrade by kind and level at some prices: mean gold, and how it goes.
pub struct Priced {
    pub price: Vec<f64>,
    pub gold: Vec<Vec<f64>>,
    pub ways: Vec<Vec<Arc<Way>>>,
}

/// a way for every upgrade of a set, by piece
pub type Plan = [Vec<Arc<Way>>; PIECES];

/// a set's real mean cost, and the mean price of one more of each material
pub struct Real {
    pub gold: f64,
    pub margin: Vec<f64>,
}

struct Armour {
    gold: f64,
    stat: f64,
    hp: f64,
    at: [usize; 5],
}

/// cheapest first, only those better in stat or HP than all before
fn prune(mut v: Vec<Armour>) -> Vec<Armour> {
    v.sort_by(|a, b| {
        a.gold
            .total_cmp(&b.gold)
            .then(b.stat.total_cmp(&a.stat))
            .then(b.hp.total_cmp(&a.hp))
    });
    // best so far as a staircase: stat falling, HP rising
    let mut best: Vec<(f64, f64)> = vec![];
    v.retain(|a| {
        let i = best.partition_point(|b| b.0 >= a.stat);
        if i > 0 && best[i - 1].1 >= a.hp {
            return false;
        }
        let end = i + best[i..].partition_point(|b| b.1 <= a.hp);
        best.splice(i..end, [(a.stat, a.hp)]);
        true
    });
    v
}

impl Gear {
    /// `payload` prices of `world` are used, not its stock. `goods`: (gold, %CP, attack %, bought after)
    pub fn new(world: &World, top: Levels, goods: &[(f64, f64, f64, Option<usize>)]) -> Gear {
        let model = world.model.clone();
        let mut payload = world.payload.clone();
        for m in payload.materials.values_mut() {
            (m.bound, m.roster, m.tradable) = (1.0, 0.0, 0.0);
        }
        let own = World::new(payload, model.clone(), vec![], None, 1.0);
        let mut kinds = vec![];
        for k in 0..3 {
            let of = (0..PIECES).filter(|&p| kind(p) == k && top[p] > model.start[p]);
            let Some(p) = of.clone().min_by_key(|&p| model.start[p]) else {
                kinds.push(None);
                continue;
            };
            let mut one = model.start;
            one[p] = of.map(|p| top[p]).max().unwrap();
            kinds.push(Some((Fixed::new(&own, one, false, &[]), p, model.start[p])));
        }
        let some = kinds.iter().flatten().next().unwrap().0.curved.clone();
        // a kind with nothing to do is never looked at
        let spare = kinds.iter().flatten().next().unwrap().clone();
        let kinds: Vec<_> = kinds
            .into_iter()
            .map(|k| k.unwrap_or_else(|| (spare.0.clone(), spare.1, usize::MAX)))
            .collect();
        let of = |f: fn(&hf_core::honing_utils::materials::OneMaterial) -> f64| {
            let label = |&r: &usize| &world.payload.material_labels[r];
            some.iter()
                .map(|r| f(world.payload.materials.get(label(r)).unwrap()))
                .collect()
        };
        let mut out = Gear {
            world: Arc::new(own),
            price: of(|m| m.market_price),
            taxed: of(|m| m.taxed_price),
            rows: some,
            top,
            from: model.start,
            kinds: Arc::new(kinds),
            buys: vec![],
            deals: vec![],
            model,
        };
        out.shop(goods);
        out
    }

    fn shop(&mut self, goods: &[(f64, f64, f64, Option<usize>)]) {
        let m = &self.model;
        let mut all = vec![Buy {
            gold: 0.0,
            log: 0.0,
            attack: 0.0,
        }];
        for root in (0..goods.len()).filter(|&i| goods[i].3.is_none()) {
            let (mut chain, mut next) = (vec![all[0]], Some(root));
            while let Some(i) = next {
                let (last, side) = (chain[chain.len() - 1], m.bought(goods[i].1, goods[i].2));
                chain.push(Buy {
                    gold: last.gold + goods[i].0,
                    log: last.log + side.log,
                    attack: last.attack + side.attack,
                });
                next = goods.iter().position(|x| x.3 == Some(i));
            }
            let mix = all.iter().flat_map(|a| {
                chain.iter().map(move |b| Armour {
                    gold: a.gold + b.gold,
                    stat: a.log + b.log,
                    hp: a.attack + b.attack,
                    at: [0; 5],
                })
            });
            all = prune(mix.collect())
                .iter()
                .map(|a| Buy {
                    gold: a.gold,
                    log: a.stat,
                    attack: a.hp,
                })
                .collect();
        }
        self.buys = all;
        self.deals = (0..=self.top[VAMBRACE])
            .map(|v| {
                let mut at = m.start;
                at[VAMBRACE] = v;
                let base = 100.0 + m.attack_pct(&at);
                let mut best = -1.0;
                (self.buys.iter())
                    .map(|b| (b.gold, b.log + (b.attack / base).ln_1p()))
                    .filter(|x| {
                        x.1 > best + 1e-12 && {
                            best = x.1;
                            true
                        }
                    })
                    .collect()
            })
            .collect();
    }

    /// ln of the gain purchases must give, from what honing gave; by the attack part and the HP part
    fn missing(&self, target: f64, attack: f64, hp: f64) -> f64 {
        let left = ((target - 1e-9) / 100.0).exp() - hp;
        let share = self.model.share();
        if left <= 0.0 {
            f64::NEG_INFINITY
        } else {
            (left / share).ln() - attack
        }
    }

    /// gold of the cheapest purchases that give this much
    fn deal(&self, vambrace: usize, need: f64) -> f64 {
        let d = &self.deals[vambrace];
        d.get(d.partition_point(|x| x.1 < need))
            .map_or(f64::INFINITY, |x| x.0)
    }

    /// gold of the purchases a set of levels still needs
    pub fn rest(&self, l: &Levels, target: f64) -> f64 {
        let m = &self.model;
        let stat = (0..5).map(|p| m.main_stat[p][l[p]]).sum();
        let hp = (m.support.as_ref()).map_or(0.0, |s| (0..5).map(|p| s.hp[p][l[p]]).sum());
        let start = self.start();
        let (attack, hp) = self.parts(stat, hp, l[5], l[VAMBRACE], start);
        self.deal(l[VAMBRACE], self.missing(target, attack, hp))
    }

    fn start(&self) -> f64 {
        let (m, s) = (&self.model, &self.model.start);
        let stat = (0..5).map(|p| m.main_stat[p][s[p]]).sum();
        self.log(stat, s[5], s[VAMBRACE])
    }

    /// ln of base attack
    fn log(&self, stat: f64, weapon: usize, vambrace: usize) -> f64 {
        let m = &self.model;
        let v = m.vambrace.as_ref();
        let at = |f: fn(&crate::cp::Vambrace) -> &Vec<f64>| v.map_or(0.0, |v| f(v)[vambrace]);
        let stat = m.main_stat_other + stat + at(|v| &v.main_stat);
        let power = m.weapon_power_other + m.weapon_power[weapon] + at(|v| &v.weapon_power);
        let mut l = m.start;
        l[VAMBRACE] = vambrace;
        ((stat * power / 6.0).sqrt() + at(|v| &v.flat)).ln() + (100.0 + m.attack_pct(&l)).ln()
    }

    /// ln of the attack part over the start, and the HP part
    fn parts(&self, stat: f64, hp: f64, weapon: usize, vambrace: usize, start: f64) -> (f64, f64) {
        let of = |s: &crate::cp::Support| {
            let was = s.hp_other
                + s.hp_vambrace[self.model.start[VAMBRACE]]
                + (0..5).map(|p| s.hp[p][self.model.start[p]]).sum::<f64>();
            (1.0 - s.share) * (s.hp_other + s.hp_vambrace[vambrace] + hp) / was
        };
        let hp = self.model.support.as_ref().map_or(0.0, of);
        (self.log(stat, weapon, vambrace) - start, hp)
    }

    /// every upgrade done the cheapest way at these prices, taps juiced as is best
    pub fn priced(&self, price: &[f64]) -> Priced {
        let mut out = Priced {
            price: price.to_vec(),
            gold: vec![],
            ways: vec![],
        };
        for (f, p, start) in self.kinds.iter() {
            let (mut gold, mut ways) = (vec![], vec![]);
            if *start < usize::MAX {
                for l in &f.ladders[*p] {
                    let at = |m: &(Vec<f64>, f64)| {
                        m.1 + m.0.iter().zip(price).map(|(a, b)| a * b).sum::<f64>()
                    };
                    let juice = [at(&l.juice[0]), at(&l.juice[1])];
                    let (tap, n) = (at(&l.cost), l.nodes.len());
                    let (mut on, mut pick) = (vec![0.0; n], vec![0u8; n]);
                    for i in (0..n).rev() {
                        let mut best = f64::INFINITY;
                        for (m, p, to) in l.taps(i) {
                            let extra: f64 = (0..2).map(|k| (m >> k & 1) as f64 * juice[k]).sum();
                            let x = tap + extra + (1.0 - p) * on[to];
                            if x < best - 1e-9 {
                                (best, pick[i]) = (x, m);
                            }
                        }
                        on[i] = if best.is_finite() { best } else { 0.0 };
                    }
                    let o = l.walk(|i| pick[i]).0;
                    gold.push(at(&l.unlock) + on[0]);
                    ways.push(Arc::new(way(o, price.len())));
                }
            }
            out.gold.push(gold);
            out.ways.push(ways);
        }
        out
    }

    /// a set with every upgrade done as at these prices
    pub fn plan(&self, at: &Priced, l: &Levels) -> Plan {
        std::array::from_fn(|p| {
            (self.from[p]..l[p])
                .map(|x| at.ways[kind(p)][x - self.kinds[kind(p)].2].clone())
                .collect()
        })
    }

    fn levels(&self, plan: &Plan) -> Levels {
        std::array::from_fn(|p| self.from[p] + plan[p].len())
    }

    /// The cheapest set at fixed prices, exactly: armour only adds up main stat and HP, so its sets are
    /// thinned out beforehand, and every weapon and vambrace level is tried. None: out of reach.
    pub fn cheapest(&self, at: &Priced, target: f64) -> Option<(f64, Levels)> {
        let (m, s) = (&self.model, &self.from);
        let hp = |p: usize, l: usize| m.support.as_ref().map_or(0.0, |s| s.hp[p][l]);
        let sums = |p: usize| -> Vec<f64> {
            let from = self.kinds[kind(p)].2;
            let mut sum = vec![0.0];
            for l in s[p]..self.top[p] {
                sum.push(sum[sum.len() - 1] + at.gold[kind(p)][l - from]);
            }
            sum
        };
        let mut armour = vec![Armour {
            gold: 0.0,
            stat: 0.0,
            hp: 0.0,
            at: [0; 5],
        }];
        for p in 0..5 {
            let sum = sums(p);
            let next = armour.iter().flat_map(|a| {
                sum.iter().enumerate().map(move |(i, g)| {
                    let l = s[p] + i;
                    let mut at = a.at;
                    at[p] = l;
                    Armour {
                        gold: a.gold + g,
                        stat: a.stat + m.main_stat[p][l],
                        hp: a.hp + hp(p, l),
                        at,
                    }
                })
            });
            armour = prune(next.collect());
        }
        let (weapon, vambrace, start) = (sums(5), sums(VAMBRACE), self.start());
        let mut best = (f64::INFINITY, *s);
        for (i, gw) in weapon.iter().enumerate() {
            for (j, gv) in vambrace.iter().enumerate() {
                let (w, v) = (s[5] + i, s[VAMBRACE] + j);
                for a in &armour {
                    let gold = gw + gv + a.gold;
                    if gold >= best.0 {
                        break;
                    }
                    let (attack, hp) = self.parts(a.stat, a.hp, w, v, start);
                    let gold = gold + self.deal(v, self.missing(target, attack, hp));
                    if gold < best.0 {
                        let at = std::array::from_fn(|p| match p {
                            0..5 => a.at[p],
                            5 => w,
                            _ => v,
                        });
                        best = (gold, at);
                    }
                }
            }
        }
        best.0.is_finite().then_some(best)
    }

    /// mean use of a plan
    pub fn uses(&self, plan: &Plan) -> Vec<f64> {
        let mut out = vec![0.0; self.price.len()];
        for w in plan.iter().flatten() {
            out.iter_mut().zip(&w.used).for_each(|(a, b)| *a += b);
        }
        out
    }

    /// real gold of having used this much of a row
    fn paid(&self, r: usize, own: &Own, u: f64) -> f64 {
        let over = u - own.free;
        self.taxed[r] * over.clamp(0.0, own.sold) + self.price[r] * (over - own.sold).max(0.0)
    }

    /// a plan's cost if every upgrade used its mean: never more than the real one
    pub fn rough(&self, plan: &Plan, own: &[Own], target: f64) -> f64 {
        let used = self.uses(plan);
        let rows = (0..own.len()).map(|r| self.paid(r, &own[r], used[r]));
        rows.sum::<f64>() + self.flat(plan, target)
    }

    fn flat(&self, plan: &Plan, target: f64) -> f64 {
        let ways: f64 = plan.iter().flatten().map(|w| w.flat).sum();
        ways + self.rest(&self.levels(plan), target)
    }

    /// chance of a plan using each amount of a row short of `last`, on a grid, and its step
    fn spent(&self, plan: &Plan, r: usize, last: f64) -> (f64, Vec<f64>) {
        let step = last / GRID as f64;
        let mut have = vec![0.0; GRID];
        have[0] = 1.0;
        for w in plan.iter().flatten().filter(|w| w.used[r] > 0.0) {
            let o = &w.how;
            let mut next = vec![0.0; GRID];
            for (p, u) in o.p.iter().zip(&o.used) {
                let x = u[r] / step;
                let (at, w) = (x as usize, x.fract());
                for (at, p) in [(at, p * (1.0 - w)), (at + 1, p * w)] {
                    if at < GRID && p > 0.0 {
                        (next[at..].iter_mut().zip(&have)).for_each(|(n, h)| *n += p * h);
                    }
                }
            }
            have = next;
        }
        (step, have)
    }

    /// The real mean cost of a plan with the stock owned. Upgrades are independent, so each material's use is
    /// followed by itself, up to all that is owned.
    pub fn real(&self, plan: &Plan, own: &[Own], target: f64) -> Real {
        let mean = self.uses(plan);
        let mut gold = self.flat(plan, target);
        let mut margin = self.price.clone();
        for (r, own) in own.iter().enumerate() {
            gold += self.price[r] * mean[r];
            let last = own.free + own.sold;
            if last <= 0.0 {
                continue;
            }
            let (step, have) = self.spent(plan, r, last);
            let short: f64 = have.iter().sum();
            let saved = |u: f64| self.price[r] * u - self.paid(r, own, u);
            let some: f64 = (have.iter().enumerate())
                .map(|(i, p)| p * saved(i as f64 * step))
                .sum();
            gold -= some + (1.0 - short) * saved(last);
            let free: f64 = (have.iter().enumerate())
                .filter(|x| (x.0 as f64 * step) < own.free)
                .map(|x| x.1)
                .sum();
            margin[r] = self.taxed[r] * (short - free) + self.price[r] * (1.0 - short);
        }
        Real { gold, margin }
    }

    /// what the stock saves at most when materials are counted at these prices
    fn saved(&self, own: &[Own], price: &[f64]) -> f64 {
        let row =
            |r: usize| price[r] * own[r].free + (price[r] - self.taxed[r]).max(0.0) * own[r].sold;
        (0..own.len()).map(row).sum()
    }
}

#[derive(Clone)]
pub struct Found {
    pub levels: Levels,
    pub gold: f64,
    pub plan: Plan,
    pub at: Arc<Priced>,
}

/// What each way of choosing costs for real, and the bound no player can beat.
pub struct Outcome {
    /// set and juice picked at market prices
    pub market: Found,
    /// that set, juiced for the stock
    pub juiced: f64,
    /// priced again at the market set's use, once
    pub once: Found,
    /// priced again up to six times, the best
    pub again: Found,
    /// the best at prices tuned by climbing the bound, one price a material for the whole plan
    pub tuned: f64,
    /// levels swapped and juice changed from the market's plan, no prices tuned
    pub swapped: f64,
    /// the best found by any means
    pub best: Found,
    pub bound: f64,
    /// every set scored, with its honing's gold
    pub seen: Vec<(Levels, f64)>,
    /// every price tried
    pub prices: Vec<Arc<Priced>>,
}

impl Gear {
    /// a set juiced by the site's optimizer, which sees the stock
    pub fn optimized(&self, own: &[Own], l: &Levels) -> Plan {
        let mut payload = self.world.payload.clone();
        for m in payload.materials.values_mut() {
            (m.bound, m.roster, m.tradable) = (0.0, 0.0, 0.0);
        }
        for (r, own) in own.iter().enumerate() {
            let label = &payload.material_labels[self.rows[r]];
            let m = payload.materials.get_mut(label).unwrap();
            (m.bound, m.tradable) = (own.free, own.sold);
        }
        let world = World::new(payload, self.model.clone(), vec![], None, 1.0);
        let ups = solved(payload_at(&world, &world.start(), l, 0.0)).upgrade_arr;
        std::array::from_fn(|p| {
            (self.model.start[p]..l[p])
                .map(|x| {
                    let u = (ups.iter())
                        .find(|u| u.piece_index == p && u.upgrade_index == x)
                        .unwrap();
                    let how = self.kinds[kind(p)].0.outcomes(&self.world, u);
                    Arc::new(way(how, self.price.len()))
                })
                .collect()
        })
    }

    /// Least gold still to pay for every target of `at`, by the best of all plans seen while solving for
    /// `knots` of them.
    pub fn curve(&self, own: &[Own], at: &[f64], knots: &[f64]) -> Vec<f64> {
        // no honing at all is always open
        let mut pool: AHashMap<Levels, f64> = [(self.from, 0.0)].into_iter().collect();
        for &t in knots {
            for (l, gold) in self.solve(own, t, 60).unwrap().seen {
                let x = pool.entry(l).or_insert(gold);
                *x = x.min(gold);
            }
        }
        (at.iter())
            .map(|&t| {
                let all = pool.iter().map(|(l, gold)| gold + self.rest(l, t));
                all.fold(f64::INFINITY, f64::min)
            })
            .collect()
    }

    /// the juice changed one upgrade at a time while that helps, to any way seen
    fn juice(&self, f: &mut Found, seen: &[Arc<Priced>], own: &[Own], target: f64) {
        loop {
            let was = f.gold;
            for p in 0..PIECES {
                for i in 0..f.plan[p].len() {
                    let at = self.from[p] + i - self.kinds[kind(p)].2;
                    let mut tried = vec![f.plan[p][i].clone()];
                    for s in seen {
                        let way = &s.ways[kind(p)][at];
                        if tried.iter().any(|t| t.how.juice == way.how.juice) {
                            continue;
                        }
                        tried.push(way.clone());
                        let old = std::mem::replace(&mut f.plan[p][i], way.clone());
                        // the mean's cost is never over the real one
                        if self.rough(&f.plan, own, target) < f.gold - 1.0 {
                            let gold = self.real(&f.plan, own, target).gold;
                            if gold < f.gold - 1.0 {
                                f.gold = gold;
                                continue;
                            }
                        }
                        f.plan[p][i] = old;
                    }
                }
            }
            if f.gold >= was - 1.0 - 1e-4 * was {
                return;
            }
        }
    }

    /// levels swapped around a set while that helps
    fn swap(&self, f: &mut Found, own: &[Own], target: f64) {
        loop {
            let l = f.levels;
            let moves =
                |p: usize| l[p].saturating_sub(2).max(self.from[p])..=(l[p] + 2).min(self.top[p]);
            let mut near = vec![];
            for p in 0..PIECES {
                for x in moves(p) {
                    for q in p + 1..PIECES {
                        for y in moves(q) {
                            let mut n = l;
                            (n[p], n[q]) = (x, y);
                            let mut plan = self.plan(&f.at, &n);
                            for (new, old) in plan.iter_mut().zip(&f.plan) {
                                new.iter_mut().zip(old).for_each(|(a, b)| *a = b.clone());
                            }
                            let rough = self.rough(&plan, own, target);
                            if rough < f.gold {
                                near.push((rough, n, plan));
                            }
                        }
                    }
                }
            }
            near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            near.dedup_by_key(|x| x.1);
            let was = f.gold;
            for (rough, n, plan) in near.into_iter().take(40) {
                if rough >= f.gold {
                    break;
                }
                let gold = self.real(&plan, own, target).gold;
                if gold < f.gold {
                    (f.gold, f.levels, f.plan) = (gold, n, plan);
                }
            }
            if f.gold >= was - 1.0 {
                return;
            }
        }
    }

    pub fn solve(&self, own: &[Own], target: f64, steps: usize) -> Option<Outcome> {
        let sets = RefCell::new(vec![]);
        let note = |f: &Found| {
            sets.borrow_mut()
                .push((f.levels, f.gold - self.rest(&f.levels, target)));
        };
        let mut seen = vec![];
        let mut try_at = |price: &[f64]| {
            let at = Arc::new(self.priced(price));
            let (gold, levels) = self.cheapest(&at, target)?;
            let plan = self.plan(&at, &levels);
            let real = self.real(&plan, own, target);
            let bound = gold - self.saved(own, price);
            let found = Found {
                levels,
                gold: real.gold,
                plan,
                at,
            };
            seen.push(found.at.clone());
            note(&found);
            Some((found, real.margin, bound))
        };
        let (market, mut margin, mut bound) = try_at(&self.price)?;
        let (mut best, mut once) = (market.clone(), None);
        let mut top = self.price.clone();
        for _ in 0..6 {
            let (f, next, b) = try_at(&margin)?;
            if b > bound {
                (bound, top) = (b, margin.clone());
            }
            once.get_or_insert(f.clone());
            if f.gold < best.gold {
                best = f;
            }
            if next
                .iter()
                .zip(&margin)
                .all(|(a, b)| (a - b).abs() < 1e-6 * b.abs())
            {
                break;
            }
            margin = next;
        }
        let again = best.clone();
        // climb the bound: a price goes up where its material would be used past the stock
        let (mut price, mut pace, mut idle) = (top.clone(), 1.0, 0);
        for _ in 0..steps {
            let (f, _, b) = try_at(&price)?;
            let used = self.uses(&f.plan);
            if f.gold < best.gold {
                best = f;
            }
            idle += 1;
            if b > bound + 1e-6 * bound.abs() {
                (bound, top, idle) = (b, price.clone(), 0);
            } else if idle == 6 {
                (price, pace, idle) = (top.clone(), pace * 0.5, 0);
                if pace < 0.02 {
                    break;
                }
            }
            let slope: Vec<f64> = (0..own.len())
                .map(|r| {
                    let sold = if price[r] > self.taxed[r] {
                        own[r].sold
                    } else {
                        0.0
                    };
                    let s = (used[r] - own[r].free - sold) * self.price[r];
                    let stuck =
                        (s > 0.0 && price[r] >= self.price[r]) || (s < 0.0 && price[r] <= 0.0);
                    if stuck { 0.0 } else { s }
                })
                .collect();
            let size: f64 = slope.iter().map(|s| s * s).sum();
            if size == 0.0 {
                break;
            }
            let go = pace * (best.gold - b).max(1.0) / size;
            for r in 0..own.len() {
                price[r] = (price[r] + go * slope[r] * self.price[r]).clamp(0.0, self.price[r]);
            }
        }
        let tuned = best.gold;
        let improve = |f: &mut Found, seen: &[Arc<Priced>]| {
            for _ in 0..3 {
                let was = f.gold;
                self.swap(f, own, target);
                self.juice(f, seen, own, target);
                note(f);
                if f.gold >= was - 1.0 {
                    break;
                }
            }
        };
        improve(&mut best, &seen);
        // the juice of the first two prices only: the market's, and what its set makes them
        let mut swapped = market.clone();
        improve(&mut swapped, &seen[..2]);
        if swapped.gold < best.gold {
            best = swapped.clone();
        }
        // the market's set as well, from its own juice and from the best one's
        let mut same = market.clone();
        same.plan = self.plan(&best.at, &same.levels);
        same.gold = self.real(&same.plan, own, target).gold;
        if market.gold < same.gold {
            same = market.clone();
        }
        self.juice(&mut same, &seen, own, target);
        if same.gold < best.gold {
            best = same.clone();
        }
        Some(Outcome {
            seen: sets.take(),
            prices: seen,
            juiced: same.gold,
            tuned,
            swapped: swapped.gold,
            once: once.unwrap(),
            market,
            again,
            best,
            bound,
        })
    }
}

/// which upgrade of the plan is done next
#[derive(Clone, Copy, Debug)]
pub enum Order {
    /// by piece: armour, weapon, vambrace
    Piece,
    /// the one whose cost varies most, or least
    Wild,
    Calm,
    /// the one most of the prices tried would do too, then the wildest
    Shared,
}

/// how the plan is made again after an upgrade
#[derive(Clone, Copy, Debug)]
pub enum Again {
    Full,
    /// at the prices tried for the first plan only, then swaps
    Quick,
    /// the set is kept, only its juice changes
    Juice,
    /// as Quick, and the next upgrade is picked by the best plans after each of its outcomes
    Look,
    /// as Look, and it may be bailed out of; the piece is then left for good
    Cap,
}

#[derive(Default)]
pub struct Play {
    /// gold really paid
    pub paid: f64,
    /// mean gold saved by the changes of plan, each against keeping the plan: its mean over plays is what
    /// planning again saves
    pub saved: f64,
    pub upgrades: usize,
    /// changes of set worth over 100 gold
    pub changed: usize,
    /// taps after which an upgrade was to be bailed out of, for each one started so
    pub caps: Vec<usize>,
    pub bailed: usize,
}

/// A plan's cost for any stock left: the mean use of each row, and the mean use past every amount on a grid.
struct Table {
    flat: f64,
    mean: Vec<f64>,
    past: Vec<(f64, Vec<f64>)>,
}

/// one upgrade tried next: the juice by node, where it stops, and the plan followed from each node
struct Trial {
    piece: usize,
    gold: f64,
    pick: Vec<u8>,
    stop: Vec<bool>,
    plans: [Vec<Found>; 2],
    then: [Vec<usize>; 2],
}

impl Gear {
    fn again(
        &self,
        how: Again,
        own: &[Own],
        target: f64,
        keep: &Found,
        prices: &[Arc<Priced>],
    ) -> Found {
        let mut best = keep.clone();
        match how {
            Again::Full => {
                let new = self.solve(own, target, 60).unwrap().best;
                if new.gold < best.gold {
                    best = new;
                }
                self.swap(&mut best, own, target);
            }
            Again::Quick | Again::Look | Again::Cap => {
                for at in prices {
                    let levels = self.cheapest(at, target).unwrap().1;
                    let plan = self.plan(at, &levels);
                    if self.rough(&plan, own, target) < best.gold {
                        let gold = self.real(&plan, own, target).gold;
                        if gold < best.gold {
                            best = Found {
                                levels,
                                gold,
                                plan,
                                at: at.clone(),
                            };
                        }
                    }
                }
                self.swap(&mut best, own, target);
                self.juice(&mut best, prices, own, target);
            }
            Again::Juice => self.juice(&mut best, prices, own, target),
        }
        best
    }

    fn next(&self, order: Order, plan: &Plan, target: f64, prices: &[Arc<Priced>]) -> usize {
        let spread = |p: usize| {
            let o = &plan[p][0].how;
            let gold = |i: usize| -> f64 {
                o.flat[i]
                    + (o.used[i].iter().zip(&self.price))
                        .map(|(a, b)| a * b)
                        .sum::<f64>()
            };
            let mean = |f: &dyn Fn(f64) -> f64| -> f64 {
                (0..o.p.len()).map(|i| o.p[i] * f(gold(i))).sum()
            };
            mean(&|x| x * x) - mean(&|x| x).powi(2)
        };
        let mut shared = [0; PIECES];
        if matches!(order, Order::Shared) {
            for at in prices {
                let l = self.cheapest(at, target).unwrap().1;
                (0..PIECES).for_each(|p| shared[p] += (l[p] > self.from[p]) as usize);
            }
        }
        let worth = |p: usize| match order {
            Order::Piece => (0, -(p as f64)),
            Order::Wild => (0, spread(p)),
            Order::Calm => (0, -spread(p)),
            Order::Shared => (shared[p], spread(p)),
        };
        (0..PIECES)
            .filter(|&p| !plan[p].is_empty())
            .max_by(|&a, &b| {
                let (a, b) = (worth(a), worth(b));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
            .unwrap()
    }

    fn table(&self, plan: &Plan, own: &[Own], target: f64) -> Table {
        let mean = self.uses(plan);
        let past = (own.iter().enumerate())
            .map(|(r, o)| {
                let last = o.free + o.sold;
                if last <= 0.0 {
                    return (1.0, vec![mean[r]]);
                }
                let (step, have) = self.spent(plan, r, last);
                // the mean of (amount - use) where that is over 0
                let (mut under, mut mass, mut out) = (0.0, 0.0, vec![]);
                for i in 0..=GRID {
                    out.push(mean[r] - i as f64 * step + under);
                    mass += have.get(i).unwrap_or(&0.0);
                    under += mass * step;
                }
                (step, out)
            })
            .collect();
        Table {
            flat: self.flat(plan, target),
            mean,
            past,
        }
    }

    /// mean gold in all, after having used `used` and then following the plan
    fn after(&self, t: &Table, own: &[Own], used: &[f64]) -> f64 {
        let row = |r: usize| {
            let (step, past) = &t.past[r];
            let over = |a: f64| {
                let x = (a - used[r]) / step;
                if x <= 0.0 {
                    return t.mean[r] + used[r] - a;
                }
                let i = (x as usize).min(past.len().saturating_sub(2));
                past[i] + (x - i as f64) * (past[i + 1] - past[i])
            };
            if past.len() == 1 {
                return self.price[r] * (t.mean[r] + used[r]);
            }
            let all = over(own[r].free + own[r].sold);
            let some = if own[r].sold > 0.0 {
                over(own[r].free)
            } else {
                all
            };
            self.taxed[r] * (some - all) + self.price[r] * all
        };
        t.flat + (0..own.len()).map(row).sum::<f64>()
    }

    /// The upgrade of a piece done next with the best juice for what follows, and with `cap` the best places
    /// to bail out. Its gold is the mean of really doing so.
    fn trial(
        &self,
        piece: usize,
        own: &[Own],
        target: f64,
        keep: &Found,
        prices: &[Arc<Priced>],
        cap: bool,
    ) -> Trial {
        let (mut won, mut lost) = (self.clone(), self.clone());
        won.from[piece] += 1;
        lost.top[piece] = self.from[piece];
        let options = |g: &Gear, first: Option<Found>| -> Vec<Found> {
            let mut out: Vec<Found> = first.into_iter().collect();
            for at in prices {
                let Some((_, levels)) = g.cheapest(at, target) else {
                    break;
                };
                let plan = g.plan(at, &levels);
                let gold = g.rough(&plan, own, target);
                out.push(Found {
                    levels,
                    gold,
                    plan,
                    at: at.clone(),
                });
            }
            let n = out.len().min(1);
            // the best few by their least possible cost, with all, half and a tenth of the stock
            let mut good = vec![false; out.len()];
            good[..n].fill(true);
            for share in [1.0, 0.5, 0.1] {
                let own: Vec<Own> = own.iter().map(|o| o.times(share)).collect();
                let mut order: Vec<(f64, usize)> = (n..out.len())
                    .map(|i| (g.rough(&out[i].plan, &own, target), i))
                    .collect();
                order.sort_by(|a, b| a.0.total_cmp(&b.0));
                order.dedup_by(|a, b| a.0 == b.0 && out[a.1].levels == out[b.1].levels);
                order.iter().take(3).for_each(|x| good[x.1] = true);
            }
            let mut good = good.into_iter();
            out.retain(|_| good.next().unwrap());
            out
        };
        let mut next = keep.clone();
        let has = !next.plan[piece].is_empty();
        if has {
            next.plan[piece].remove(0);
        }
        let plans = [
            options(&won, has.then_some(next)),
            if cap {
                options(&lost, (!has).then(|| keep.clone()))
            } else {
                vec![]
            },
        ];
        let l = self.ladder(piece);
        let used: Vec<_> = (0..l.nodes.len()).map(|i| l.used(i)).collect();
        let (mut worth, mut then) = ([vec![], vec![]], [vec![], vec![]]);
        for (k, g) in [&won, &lost].into_iter().enumerate() {
            let tables: Vec<Table> = (plans[k].iter())
                .map(|f| g.table(&f.plan, own, target))
                .collect();
            for (u, flat) in &used {
                let all = tables.iter().map(|t| g.after(t, own, u) + flat);
                let best = (all.enumerate())
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .unwrap_or((0, f64::INFINITY));
                then[k].push(best.0);
                worth[k].push(-best.1);
            }
        }
        let (pick, stop, gold) = l.choose(&worth[0], cap.then_some(&worth[1]));
        Trial {
            piece,
            gold: -gold,
            pick,
            stop,
            plans,
            then,
        }
    }

    /// the best trial of all, the plan's own next upgrade if as good
    fn best_trial(
        &self,
        own: &[Own],
        target: f64,
        keep: &Found,
        prices: &[Arc<Priced>],
        cap: bool,
    ) -> Option<Trial> {
        let mut all: Vec<Trial> = (0..PIECES)
            .filter(|&p| self.from[p] < self.top[p])
            .map(|p| self.trial(p, own, target, keep, prices, cap))
            .collect();
        let best = (0..all.len()).min_by(|&a, &b| all[a].gold.total_cmp(&all[b].gold))?;
        let mut pick = best;
        if keep.plan.iter().any(|p| !p.is_empty()) {
            let next = self.next(Order::Wild, &keep.plan, target, prices);
            let own = all.iter().position(|t| t.piece == next).unwrap();
            if all[own].gold < all[best].gold + 1.0 {
                pick = own;
            }
        }
        Some(all.swap_remove(pick))
    }

    fn ladder(&self, piece: usize) -> &crate::fixed::Ladder {
        let (f, p, start) = &self.kinds[kind(piece)];
        &f.ladders[*p][self.from[piece] - start]
    }

    /// a few of the prices tried, the best plan's among them
    fn few(first: &Outcome) -> Vec<Arc<Priced>> {
        let n = first.prices.len();
        let mut few: Vec<Arc<Priced>> = (0..n.min(12))
            .map(|i| first.prices[i * n / n.min(12)].clone())
            .collect();
        few.push(first.best.at.clone());
        few
    }

    /// what is owned after using this much
    fn spend(&self, own: &mut [Own], used: &[f64]) {
        for (own, used) in own.iter_mut().zip(used) {
            let free = used.min(own.free);
            own.free -= free;
            own.sold = (own.sold - (used - free)).max(0.0);
        }
    }

    /// plays a trial and pays for it: the node it ends at, whether it succeeded, what it used
    fn run(
        &self,
        t: &Trial,
        own: &mut [Own],
        luck: u64,
        out: &mut Play,
    ) -> (usize, bool, Vec<f64>) {
        let l = self.ladder(t.piece);
        let mut rng = joint::luck_of(luck, t.piece, self.from[t.piece]);
        let step = |i: usize| l.taps(i).find(|x| x.0 == t.pick[i]).unwrap();
        // the way of only failing, for the cap
        let mut i = 0;
        while !t.stop[i] && step(i).1 < 1.0 {
            i = step(i).2;
        }
        if t.stop[i] {
            out.caps.push(l.nodes[i].taps);
        }
        let (mut i, mut won) = (0, false);
        while !won && !t.stop[i] {
            let (_, p, to) = step(i);
            (i, won) = (to, rng.random::<f64>() < p);
        }
        let (used, flat) = l.used(i);
        out.paid += flat
            + (0..own.len())
                .map(|r| self.paid(r, &own[r], used[r]))
                .sum::<f64>();
        self.spend(own, &used);
        out.upgrades += 1;
        out.bailed += !won as usize;
        (i, won, used)
    }

    /// a run from a plan where each upgrade is a trial
    #[allow(clippy::too_many_arguments)]
    fn finish(
        &self,
        mut now: Found,
        mut own: Vec<Own>,
        target: f64,
        (prices, few): (&[Arc<Priced>], &[Arc<Priced>]),
        cap: bool,
        luck: u64,
        out: &mut Play,
    ) {
        let mut me = self.clone();
        let how = if cap { Again::Cap } else { Again::Look };
        while let Some(t) = me.best_trial(&own, target, &now, few, cap) {
            let empty = now.plan.iter().all(|p| p.is_empty());
            if empty && t.gold > now.gold - 1.0 {
                break;
            }
            out.saved += now.gold - t.gold;
            let (i, won, _) = me.run(&t, &mut own, luck, out);
            if won {
                me.from[t.piece] += 1;
            } else {
                me.top[t.piece] = me.from[t.piece];
            }
            let k = !won as usize;
            now = t.plans[k][t.then[k][i]].clone();
            now.gold = me.real(&now.plan, &own, target).gold;
            let new = me.again(how, &own, target, &now, prices);
            out.saved += now.gold - new.gold;
            out.changed += (new.levels != now.levels && now.gold - new.gold > 100.0) as usize;
            now = new;
        }
        out.paid += me.rest(&me.from, target);
    }

    /// One run from a plan, planned again after every finished upgrade; purchases come last.
    pub fn play(
        &self,
        first: &Outcome,
        own: &[Own],
        target: f64,
        (order, how): (Order, Again),
        rng: &mut SmallRng,
    ) -> Play {
        if matches!(how, Again::Look | Again::Cap) {
            let (mut out, cap) = (Play::default(), matches!(how, Again::Cap));
            let few = Gear::few(first);
            let now = first.best.clone();
            self.finish(
                now,
                own.to_vec(),
                target,
                (&first.prices, &few),
                cap,
                rng.random(),
                &mut out,
            );
            return out;
        }
        let (mut me, mut own, mut now) = (self.clone(), own.to_vec(), first.best.clone());
        let mut out = Play::default();
        while now.plan.iter().any(|p| !p.is_empty()) {
            let p = me.next(order, &now.plan, target, &first.prices);
            let way = now.plan[p].remove(0);
            let (mut roll, mut i) = (rng.random::<f64>(), 0);
            while i + 1 < way.how.p.len() && roll >= way.how.p[i] {
                roll -= way.how.p[i];
                i += 1;
            }
            out.paid += way.how.flat[i];
            for (r, own) in own.iter_mut().enumerate() {
                let u = way.how.used[i][r];
                out.paid += me.paid(r, own, u);
                let free = u.min(own.free);
                own.free -= free;
                own.sold = (own.sold - (u - free)).max(0.0);
            }
            me.from[p] += 1;
            out.upgrades += 1;
            now.gold = me.real(&now.plan, &own, target).gold;
            let new = me.again(how, &own, target, &now, &first.prices);
            out.saved += now.gold - new.gold;
            out.changed += (new.levels != now.levels && now.gold - new.gold > 100.0) as usize;
            now = new;
        }
        out.paid += me.rest(&me.from, target);
        out
    }
}
