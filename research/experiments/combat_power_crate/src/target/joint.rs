//! Gems and upgrades towards one CP target, in any order (research/experiments/combat_power_target/README.md, "Gems and
//! honing in one order"). A state is valued by cutting the gems left at the best of ten prices each, then the
//! best of a few fixed plans. An option is valued by that after each of its outcomes, so any order can be
//! measured by the changes of value on the way, whatever the values' own errors.
use super::*;
use crate::Uncut;
use crate::astrogems::cut::{Cutter, REROLL, gem_at, myopic_table};
use crate::astrogems::{Core, Gem};
use crate::budget::gems::{PRICES, g};
use rand::SeedableRng;
use rayon::prelude::*;

/// %CP of a unit; gem gains are rounded down to it
pub const UNIT: f64 = 0.01;
/// gold of 1 in an end table that is in gold
const GOLD: f64 = 1e5;
const PLAYS: u64 = 1000;
/// targets a state's plans are looked for at, and those after an upgrade beside the plans it had
const KNOTS: [usize; 2] = [24, 5];

pub struct GemWay {
    uncut: Uncut,
    /// gold of the first tap over 900
    cost: f64,
    /// gain in units by finished gem
    units: Vec<usize>,
    at: AHashMap<Gem, usize>,
    /// chance of every gain, and mean gold, by price
    ways: Vec<(Vec<(usize, f64)>, f64)>,
    most: usize,
}

impl GemWay {
    pub fn new(u: &Uncut, cores: &[Core; 6], grid: &[Vec<Gem>; 2], base: f64) -> GemWay {
        let table = myopic_table(cores, grid, u.base, u.side);
        let units: Vec<usize> = (table.iter())
            .map(|x| (x / UNIT + 1e-9).max(0.0) as usize)
            .collect();
        let at: AHashMap<Gem, usize> = (0..units.len())
            .filter_map(|i| Some((gem_at(u.base, i)?, units[i])))
            .collect();
        let mut out = GemWay {
            uncut: u.clone(),
            cost: base / 900.0,
            most: *units.iter().max().unwrap(),
            units,
            at,
            ways: vec![],
        };
        let term: Vec<f64> = out.units.iter().map(|&x| x as f64 * UNIT).collect();
        out.ways = (0..PRICES)
            .into_par_iter()
            .map(|k| {
                let mut c = out.cutter(term.clone(), 1.0 / g(k));
                if c.value <= 0.0 {
                    return (vec![(0, 1.0)], 0.0);
                }
                let (mut p, mut gold) = (vec![0.0; out.most + 1], 0.0);
                for i in 0..PLAYS {
                    let (x, paid) = out.play(&mut c, i);
                    p[x] += 1.0 / PLAYS as f64;
                    gold += paid / PLAYS as f64;
                }
                let p = p.into_iter().enumerate().filter(|x| x.1 > 0.0).collect();
                (p, gold)
            })
            .collect();
        out
    }

    /// dearer taps are cheaper gold with a cheaper reroll
    fn cutter(&self, term: Vec<f64>, price: f64) -> Cutter {
        let u = &self.uncut;
        let (price, reroll) = (price * self.cost, REROLL / self.cost);
        Cutter::new(term, None, u.base, u.rarity, u.sl, price, reroll)
    }

    /// units gained and gold paid
    fn play(&self, c: &mut Cutter, seed: u64) -> (usize, f64) {
        let cut = c.play(seed);
        (cut.gem.map_or(0, |g| self.at[&g]), cut.gold * self.cost)
    }
}

/// what is done first
#[derive(Clone, Copy, Debug)]
pub enum First {
    Gems,
    Hone,
    /// whichever is worth more by the values after it
    Any,
    /// the same, less what an upgrade's own juice and cap would gain after the gems too
    Fair,
}

#[derive(Default)]
pub struct Joint {
    pub play: Play,
    /// value at the start
    pub start: f64,
    /// upgrades tried before the last gem
    pub before: usize,
    /// gems left to cut by choice after the first upgrade
    pub late: usize,
}

enum Act {
    /// the cutter, none if not worth a tap; then the gold left by units still to gain, from the last field
    Cut(Option<Cutter>, Vec<f64>, usize),
    /// and the plans after a success and a stop
    Hone(Box<Trial>, [Option<Folio>; 2]),
}

struct Step {
    /// value of the state, and of the act
    now: f64,
    gold: f64,
    act: Act,
}

struct Run {
    me: Gear,
    own: Vec<Own>,
    left: usize,
    /// the next to cut
    gem: usize,
    /// value of the state as the last step had it
    held: f64,
    luck: u64,
    out: Joint,
}

impl Run {
    fn go(&mut self, step: &mut Step, gems: &[GemWay]) {
        if self.held.is_nan() {
            (self.out.start, self.held) = (step.now, step.now);
        }
        self.out.play.saved += self.held - step.gold;
        match &mut step.act {
            Act::Hone(t, to) => {
                self.out.before += 1;
                let (me, own) = (&mut self.me, &mut self.own);
                let was = own.clone();
                let (_, won, used) = me.run(t, own, self.luck, &mut self.out.play);
                let whole = to[!won as usize].as_ref().unwrap();
                let paid: f64 = (0..was.len()).map(|r| me.paid(r, &was[r], used[r])).sum();
                self.held = whole.worth(me, &was, &used, gems) - paid;
                if won {
                    me.from[t.piece] += 1;
                } else {
                    me.top[t.piece] = me.from[t.piece];
                }
            }
            Act::Cut(cutter, next, lo) => {
                self.out.late += (self.out.before > 0) as usize;
                if let Some(c) = cutter {
                    let (x, paid) = gems[0].play(c, self.luck.wrapping_add(gems.len() as u64));
                    self.out.play.paid += paid;
                    self.left = self.left.saturating_sub(x);
                }
                self.held = next[self.left.max(*lo) - *lo];
                self.gem += 1;
            }
        }
    }

    /// the honing once no gem is left
    fn end(self, few: &[Arc<Priced>], prices: &[Arc<Priced>]) -> Joint {
        let (me, own, mut out, mut held) = (self.me, self.own, self.out, self.held);
        if self.left == 0 {
            // `held` is 0 unless the table is out by its rounding
            out.play.saved += held;
            return out;
        }
        let target = self.left as f64 * UNIT;
        let folio = me.folio(&own, (self.left, self.left), few, None).unwrap();
        let mut best = (folio.plans.into_iter())
            .map(|f| Found {
                gold: me.real(&f.found.plan, &own, target).gold,
                ..f.found
            })
            .min_by(|a, b| a.gold.total_cmp(&b.gold))
            .unwrap();
        best = me.again(Again::Cap, &own, target, &best, prices);
        if held.is_nan() {
            (out.start, held) = (best.gold, best.gold);
        }
        out.play.saved += held - best.gold;
        me.finish(
            best,
            own,
            target,
            (prices, few),
            true,
            self.luck,
            &mut out.play,
        );
        out
    }
}

/// a plan's cost for any stock left, and its purchases for every target from `lo`
struct Fixed {
    found: Found,
    table: Table,
    rest: Vec<f64>,
}

/// the plans of a state, for `lo..=left` units still to gain
struct Folio {
    lo: usize,
    plans: Vec<Fixed>,
}

impl Folio {
    /// least gold by units still to gain, after using this much
    fn curve(&self, me: &Gear, own: &[Own], used: &[f64]) -> Vec<f64> {
        let mut out = vec![f64::INFINITY; self.plans[0].rest.len()];
        for f in &self.plans {
            let gold = me.after(&f.table, own, used);
            (out.iter_mut().zip(&f.rest)).for_each(|(o, r)| *o = o.min(gold + r));
        }
        out
    }

    /// The curves with the last 0, 1, .. gems still to cut; all but the first only from where they are needed.
    fn chain(&self, gems: &[GemWay], curve: Vec<f64>) -> Vec<Vec<f64>> {
        let mut out = vec![curve];
        for (i, gem) in gems.iter().enumerate().rev() {
            let least = self.lo + gems[i..].iter().map(|x| x.most).sum::<usize>();
            let last = &out[out.len() - 1];
            let at = |d: usize| {
                let d = d + self.lo;
                if d < least && self.lo > 0 {
                    return f64::NAN;
                }
                let way = |(p, gold): &(Vec<(usize, f64)>, f64)| {
                    gold + (p.iter())
                        .map(|&(x, p)| p * last[d.saturating_sub(x).max(self.lo) - self.lo])
                        .sum::<f64>()
                };
                gem.ways.iter().map(way).fold(last[d - self.lo], f64::min)
            };
            let next = (0..last.len()).map(at).collect();
            out.push(next);
        }
        out
    }

    fn worth(&self, me: &Gear, own: &[Own], used: &[f64], gems: &[GemWay]) -> f64 {
        *(self.chain(gems, self.curve(me, own, used)).last().unwrap())
            .last()
            .unwrap()
    }
}

impl Gear {
    /// `had`: sets to look at as well, where they are in reach
    fn folio(
        &self,
        own: &[Own],
        (lo, left): (usize, usize),
        prices: &[Arc<Priced>],
        had: Option<&Folio>,
    ) -> Option<Folio> {
        let knots = |n: usize| -> Vec<f64> {
            let n = n.min(left - lo + 1);
            (0..n)
                .map(|i| (left - (left - lo) * i / (n - 1).max(1)) as f64 * UNIT)
                .collect()
        };
        let mut sets: Vec<(Levels, Plan, Arc<Priced>)> = vec![];
        let add = |l: Levels, at: &Arc<Priced>, sets: &mut Vec<(Levels, Plan, Arc<Priced>)>| {
            if !sets.iter().any(|s| s.0 == l && Arc::ptr_eq(&s.2, at)) {
                sets.push((l, self.plan(at, &l), at.clone()));
            }
        };
        for &t in &knots(KNOTS[had.is_some() as usize]) {
            for at in prices {
                add(self.cheapest(at, t)?.1, at, &mut sets);
            }
        }
        for f in had.iter().flat_map(|h| &h.plans) {
            let l = std::array::from_fn(|p| f.found.levels[p].clamp(self.from[p], self.top[p]));
            add(l, &f.found.at, &mut sets);
        }
        let knots = knots(KNOTS[0]);
        // the best few by their least possible cost, with the stock as it is and with half of it
        let half: Vec<Own> = own.iter().map(|o| o.times(0.5)).collect();
        let mut good = vec![false; sets.len()];
        for own in [own, &half] {
            let gold: Vec<f64> = sets.iter().map(|s| self.rough(&s.1, own, 0.0)).collect();
            for &t in &knots {
                let mut order: Vec<(f64, usize)> = (0..sets.len())
                    .map(|i| (gold[i] + self.rest(&sets[i].0, t), i))
                    .collect();
                order.sort_by(|a, b| a.0.total_cmp(&b.0));
                order.iter().take(2).for_each(|x| good[x.1] = true);
            }
        }
        let plans = (sets.into_iter().zip(good))
            .filter(|x| x.1)
            .map(|((levels, plan, at), _)| Fixed {
                table: self.table(&plan, own, 0.0),
                rest: (lo..=left)
                    .map(|d| self.rest(&levels, d as f64 * UNIT))
                    .collect(),
                found: Found {
                    levels,
                    gold: 0.0,
                    plan,
                    at,
                },
            })
            .collect();
        Some(Folio { lo, plans })
    }

    /// what to do at a state: cut the next gem, or try an upgrade
    fn decide(
        &self,
        own: &[Own],
        left: usize,
        gems: &[GemWay],
        prices: &[Arc<Priced>],
        how: First,
    ) -> Step {
        let none = vec![0.0; own.len()];
        let lo = left.saturating_sub(gems.iter().map(|x| x.most).sum());
        let folio = self.folio(own, (lo, left), prices, None).unwrap();
        let mut chain = folio.chain(gems, folio.curve(self, own, &none));
        let now = *chain[gems.len()].last().unwrap();

        // the next gem, cut by what is left to pay after it
        let next = chain.swap_remove(gems.len() - 1);
        let raw = *next.last().unwrap();
        let after = |x: usize| next[left.saturating_sub(x).max(lo) - lo];
        let term: Vec<f64> = (gems[0].units.iter())
            .map(|&x| ((raw - after(x)) / GOLD).max(0.0))
            .collect();
        let cutter = (term.iter().any(|&x| x > 0.0)).then(|| gems[0].cutter(term, 1.0 / GOLD));
        let cut = raw - cutter.as_ref().map_or(0.0, |c| GOLD * c.value.max(0.0));

        // upgrades, juiced and capped for what the gems should leave
        let mut hone: Option<(f64, f64, Trial, [Option<Folio>; 2])> = None;
        if !matches!(how, First::Gems) {
            let mut gain = 0.0;
            for gem in gems {
                let value = |w: &(Vec<(usize, f64)>, f64)| {
                    w.1 + (w.0.iter()).map(|&(x, p)| p * after(x)).sum::<f64>()
                };
                let w = (gem.ways.iter())
                    .min_by(|a, b| value(a).total_cmp(&value(b)))
                    .unwrap();
                if value(w) < raw {
                    gain += w.0.iter().map(|&(x, p)| x as f64 * p).sum::<f64>();
                }
            }
            let aim = left.saturating_sub(gain as usize).max(lo).max(1);
            let target = aim as f64 * UNIT;
            let (gold, best) = (folio.plans.iter())
                .map(|f| (self.after(&f.table, own, &none) + f.rest[aim - lo], f))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            let mut plan = best.found.clone();
            plan.gold = gold;
            let wanted = plan.plan.iter().any(|p| !p.is_empty());
            for p in (0..PIECES).filter(|&p| self.from[p] < self.top[p]) {
                if matches!(how, First::Hone) && !wanted {
                    break;
                }
                let t = self.trial(p, own, target, &plan, prices, true);
                let (mut won, mut lost) = (self.clone(), self.clone());
                won.from[p] += 1;
                lost.top[p] = self.from[p];
                let to = [&won, &lost].map(|g| g.folio(own, (lo, left), prices, Some(&folio)));
                let gold: f64 = (self.ends(&t).iter())
                    .map(|&(i, w, chance)| {
                        let (used, flat) = self.ladder(p).used(i);
                        let rest = (to[!w as usize].as_ref())
                            .map_or(f64::INFINITY, |f| f.worth(self, own, &used, gems));
                        chance * (flat + rest)
                    })
                    .sum();
                let own = match how {
                    First::Fair => (plan.gold - t.gold).max(0.0),
                    _ => 0.0,
                };
                if gold.is_finite() && hone.as_ref().is_none_or(|h| gold + own < h.0) {
                    hone = Some((gold + own, gold, t, to));
                }
            }
        }
        match hone {
            Some((by, gold, t, to)) if matches!(how, First::Hone) || by < cut - 1.0 => Step {
                now,
                gold,
                act: Act::Hone(Box::new(t), to),
            },
            _ => Step {
                now,
                gold: cut,
                act: Act::Cut(cutter, next, lo),
            },
        }
    }

    /// Runs to `left` units with gems to cut, rarest first among themselves, one for each luck. They go step by
    /// step together, as those that have tried no upgrade yet share their states.
    pub fn joint(
        &self,
        first: &Outcome,
        own: &[Own],
        left: usize,
        gems: &[GemWay],
        how: First,
        lucks: &[u64],
    ) -> Vec<Joint> {
        let few = Gear::few(first);
        let mut runs: Vec<Run> = (lucks.iter())
            .map(|&luck| Run {
                me: self.clone(),
                own: own.to_vec(),
                left,
                gem: 0,
                held: f64::NAN,
                luck,
                out: Joint::default(),
            })
            .collect();
        loop {
            let mut same: AHashMap<(u64, usize, usize), Vec<&mut Run>> = AHashMap::new();
            for r in runs.iter_mut() {
                if r.left > 0 && r.gem < gems.len() {
                    let alone = if r.out.before > 0 { r.luck } else { 0 };
                    same.entry((alone, r.gem, r.left)).or_default().push(r);
                }
            }
            if same.is_empty() {
                break;
            }
            let same: Vec<_> = same.into_values().collect();
            same.into_par_iter().with_max_len(1).for_each(|all| {
                let r = &all[0];
                let left = &gems[r.gem..];
                let mut step = r.me.decide(&r.own, r.left, left, &few, how);
                all.into_iter().for_each(|r| r.go(&mut step, left));
            });
        }
        (runs.into_par_iter().with_max_len(1))
            .map(|r| r.end(&few, &first.prices))
            .collect()
    }

    /// every end of a trial: node, whether it succeeded, chance
    fn ends(&self, t: &Trial) -> Vec<(usize, bool, f64)> {
        let l = self.ladder(t.piece);
        let (mut out, mut i, mut left) = (vec![], 0, 1.0);
        while !t.stop[i] {
            let (_, p, to) = l.taps(i).find(|x| x.0 == t.pick[i]).unwrap();
            out.push((to, true, left * p));
            left *= 1.0 - p;
            i = to;
            if p >= 1.0 {
                return out;
            }
        }
        out.push((i, false, left));
        out
    }
}

/// luck of its own for every upgrade level of a run
pub(super) fn luck_of(luck: u64, piece: usize, level: usize) -> SmallRng {
    SmallRng::seed_from_u64(
        luck ^ ((piece * 32 + level + 1) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
    )
}
