//! Buying players, one-character rosters. Each week: income, then whole path steps while the q-th percentile of a
//! step's gold cost (after what is owned) fits the tradable gold (all income scaled by the player's multiplier); a committed step is rolled and paid in full.
//! Some characters are parked (never hone again): a share at the start by item level, then a constant weekly drop-out
//! rate; new characters arrive at 1640 at a fixed weekly rate. `full` runs that rule; `paired` replays its commit counts with players picked regardless of stock (model b),
//! the expected shortfall at the step's mean stock (model a) and the expected use with nothing owned (model 0).
use crate::prep::{Inputs, Pool, STARTING, index, labels};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde::Deserialize;

#[derive(Deserialize, Clone)]
pub struct Config {
    pub inputs: String,
    pub out: String,
    pub agents: usize,
    pub seed: u64,
    /// (q, share of players)
    pub q_mix: Vec<(f64, f64)>,
    /// (income multiplier, share of players), drawn independently of q
    pub income_mix: Vec<(f64, f64)>,
    pub pool: usize,
    pub check: usize,
    /// starting gold: uniform from 0 to this many weeks of the player's gold income
    pub start_gold_weeks: f64,
    /// share parked at the start on a step starting at 1640 and at 1730+, linear in item level between
    #[serde(default)]
    pub park_1640: f64,
    #[serde(default)]
    pub park_1730: f64,
    /// weekly chance an active character parks
    #[serde(default)]
    pub dropout: f64,
    /// characters arriving at 1640 each week, as a share of the starting characters
    #[serde(default)]
    pub arrivals: f64,
    pub regions: Vec<String>,
}

pub struct World<'a> {
    pub pools: &'a [Vec<Pool>],
    /// gold per unit by week and label, 0 where unpriced (never bought)
    pub prices: Vec<Vec<f64>>,
    /// units a week by week, step and label: [bound, tradable]
    pub income: Vec<Vec<Vec<[f64; 2]>>>,
    pub start: Vec<f64>,
    /// item level a character on each step sits at
    pub ilvl: Vec<f64>,
    pub gold: usize,
    pub labels: usize,
    pub steps: usize,
    pub weeks: usize,
}

impl<'a> World<'a> {
    pub fn new(inputs: &Inputs, pools: &'a [Vec<Pool>], region: &str) -> Self {
        let all = labels();
        let prices = inputs.prices[region]
            .iter()
            .map(|p| all.iter().map(|l| *p.get(*l).unwrap_or(&0.0)).collect())
            .collect();
        let income = inputs
            .income
            .iter()
            .map(|week| {
                week.iter()
                    .map(|step| {
                        all.iter()
                            .map(|l| *step.get(*l).unwrap_or(&[0.0, 0.0]))
                            .collect()
                    })
                    .collect()
            })
            .collect();
        World {
            pools,
            prices,
            income,
            start: inputs.start.clone(),
            ilvl: inputs.steps.iter().map(|s| s.start).collect(),
            gold: index(&all, "Gold"),
            labels: all.len(),
            steps: inputs.steps.len(),
            weeks: inputs.weeks.len(),
        }
    }
}

pub struct Agent {
    /// the week it appears, and the week it parks for good
    arrive: usize,
    park: usize,
    step: usize,
    q: f64,
    income: f64,
    own: Vec<f64>,
    bound: f64,
    gold: f64,
    rng: StdRng,
}

/// per-character totals of one model
#[derive(Clone)]
pub struct Acc {
    pub bought: Vec<f64>,
    pub spent: Vec<f64>,
    pub commits: Vec<f64>,
    pub at: Vec<f64>,
    pub parked: Vec<f64>,
}

impl Acc {
    fn new(world: &World) -> Self {
        Acc {
            bought: vec![0.0; world.weeks * world.labels],
            spent: vec![0.0; world.weeks],
            commits: vec![0.0; world.weeks * world.steps],
            at: vec![0.0; world.weeks * (world.steps + 1)],
            parked: vec![0.0; world.weeks * (world.steps + 1)],
        }
    }

    fn merge(mut self, other: Acc) -> Acc {
        for (a, b) in [
            (&mut self.bought, &other.bought),
            (&mut self.spent, &other.spent),
            (&mut self.commits, &other.commits),
            (&mut self.at, &other.at),
            (&mut self.parked, &other.parked),
        ] {
            for (x, y) in a.iter_mut().zip(b) {
                *x += y;
            }
        }
        self
    }

    pub fn per_character(mut self, n: usize) -> Acc {
        for v in [
            &mut self.bought,
            &mut self.spent,
            &mut self.commits,
            &mut self.at,
            &mut self.parked,
        ] {
            v.iter_mut().for_each(|x| *x /= n as f64);
        }
        self
    }
}

/// a value from a (value, share) mix
fn pick(rng: &mut StdRng, mix: &[(f64, f64)]) -> f64 {
    let total: f64 = mix.iter().map(|m| m.1).sum();
    let mut r = rng.random::<f64>() * total;
    mix.iter()
        .find(|m| {
            r -= m.1;
            r < 0.0
        })
        .unwrap_or(mix.last().unwrap())
        .0
}

/// the week each character appears: the starting ones, then `arrivals` a week from week 1
pub fn arrivals(world: &World, cfg: &Config) -> Vec<usize> {
    let a = cfg.arrivals * cfg.agents as f64;
    let mut out = vec![0; cfg.agents];
    for w in 1..world.weeks {
        let n = (w as f64 * a).floor() - ((w - 1) as f64 * a).floor();
        out.extend(std::iter::repeat_n(w, n as usize));
    }
    out
}

/// the starting step by quantile (arrivals at 1640), q and income drawn from their mixes, starting stock and gold,
/// and when it parks
fn init(world: &World, cfg: &Config, i: usize, arrive: usize) -> Agent {
    let mut rng = StdRng::seed_from_u64(cfg.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ i as u64);
    let u = (i as f64 + 0.5) / cfg.agents as f64;
    let mut cum = 0.0;
    let step = if arrive > 0 {
        0
    } else {
        world
            .start
            .iter()
            .position(|s| {
                cum += s;
                u < cum
            })
            .unwrap_or(world.steps)
    };
    let q = pick(&mut rng, &cfg.q_mix);
    let income = pick(&mut rng, &cfg.income_mix);
    let mut agent = Agent {
        arrive,
        park: usize::MAX,
        step,
        q,
        income,
        own: vec![0.0; world.labels],
        bound: 0.0,
        gold: 0.0,
        rng,
    };
    if step < world.steps {
        let pool = &world.pools[arrive][step];
        let all = labels();
        let tier = if pool.rows.contains(&index(&all, "Serca Red")) {
            1
        } else {
            0
        };
        // red, blue and leaps: one uniform share of the step's pity amount for all three
        let share: f64 = agent.rng.random();
        for name in STARTING[tier] {
            let g = index(&all, name);
            agent.own[g] = share * pool.pity[pool.rows.iter().position(|&r| r == g).unwrap()];
        }
        let weeks = agent.rng.random::<f64>() * cfg.start_gold_weeks * income;
        let [b, t] = world.income[arrive][step][world.gold];
        agent.bound = b * weeks;
        agent.gold = t * weeks;
    }
    let x = ((world.ilvl.get(step).unwrap_or(&1730.0) - 1640.0) / 90.0).clamp(0.0, 1.0);
    let parked = cfg.park_1640 + (cfg.park_1730 - cfg.park_1640) * x;
    let u: f64 = agent.rng.random();
    if arrive == 0 && agent.rng.random::<f64>() < parked {
        agent.park = 0;
    } else if cfg.dropout > 0.0 {
        agent.park = arrive + 1 + (u.ln() / (1.0 - cfg.dropout).ln()).floor() as usize;
    }
    agent
}

/// counts the character where it stands; true if it is active this week
fn count(world: &World, agent: &Agent, w: usize, acc: &mut Acc) -> bool {
    if w < agent.arrive {
        return false;
    }
    acc.at[w * (world.steps + 1) + agent.step] += 1.0;
    if w >= agent.park {
        acc.parked[w * (world.steps + 1) + agent.step] += 1.0;
        return false;
    }
    true
}

fn earn(world: &World, agent: &mut Agent, w: usize) {
    if agent.step >= world.steps {
        return;
    }
    for (g, [b, t]) in world.income[w][agent.step].iter().enumerate() {
        if g == world.gold {
            agent.bound += b * agent.income;
            agent.gold += t * agent.income;
        } else {
            agent.own[g] += (b + t) * agent.income;
        }
    }
}

/// tradable gold this outcome takes: shortfalls bought, and tap gold past the bound gold
fn need(world: &World, pool: &Pool, w: usize, own: &[f64], bound: f64, draw: &[f32]) -> f64 {
    let prices = &world.prices[w];
    let mut total = 0.0;
    for (&g, &u) in pool.rows.iter().zip(draw) {
        if g == world.gold {
            total += (u as f64 - bound).max(0.0);
        } else if prices[g] > 0.0 {
            total += prices[g] * (u as f64 - own[g]).max(0.0);
        }
    }
    total
}

fn commits(world: &World, cfg: &Config, agent: &Agent, w: usize) -> bool {
    let pool = &world.pools[w][agent.step];
    let mut costs: Vec<f64> = (0..cfg.check.min(cfg.pool))
        .map(|i| need(world, pool, w, &agent.own, agent.bound, pool.draw(i)))
        .collect();
    let k = ((costs.len() - 1) as f64 * agent.q).round() as usize;
    *costs.select_nth_unstable_by(k, |a, b| a.total_cmp(b)).1 <= agent.gold
}

/// one rolled outcome of the agent's step, paid (debt allowed), and the agent moves on
fn play(world: &World, cfg: &Config, agent: &mut Agent, w: usize, acc: &mut Acc) {
    let pool = &world.pools[w][agent.step];
    let i = agent.rng.random_range(0..cfg.pool);
    let prices = &world.prices[w];
    for (&g, &u) in pool.rows.iter().zip(pool.draw(i)) {
        let u = u as f64;
        if g == world.gold {
            let from_bound = u.min(agent.bound);
            agent.bound -= from_bound;
            agent.gold -= u - from_bound;
            continue;
        }
        let take = u.min(agent.own[g]);
        agent.own[g] -= take;
        if prices[g] > 0.0 {
            let short = u - take;
            acc.bought[w * world.labels + g] += short;
            acc.spent[w] += short * prices[g];
            agent.gold -= short * prices[g];
        }
    }
    acc.commits[w * world.steps + agent.step] += 1.0;
    agent.step += 1;
}

/// model c: the q rule; fixed chunks merged in order, so a seed repeats exactly
pub fn full(world: &World, cfg: &Config, arrive: &[usize]) -> Acc {
    let chunks: Vec<Acc> = (0..arrive.len().div_ceil(1000))
        .into_par_iter()
        .map(|chunk| {
            let mut acc = Acc::new(world);
            for i in chunk * 1000..((chunk + 1) * 1000).min(arrive.len()) {
                let mut agent = init(world, cfg, i, arrive[i]);
                for w in 0..world.weeks {
                    if !count(world, &agent, w, &mut acc) {
                        continue;
                    }
                    earn(world, &mut agent, w);
                    while agent.step < world.steps && commits(world, cfg, &agent, w) {
                        play(world, cfg, &mut agent, w, &mut acc);
                    }
                }
            }
            acc
        })
        .collect();
    chunks.into_iter().fold(Acc::new(world), Acc::merge)
}

/// models b, a and 0 on model c's commit counts (totals, not per character)
pub fn paired(world: &World, cfg: &Config, arrive: &[usize], counts: &[f64]) -> [Acc; 3] {
    let mut agents: Vec<Agent> = (0..arrive.len())
        .map(|i| init(world, cfg, i, arrive[i]))
        .collect();
    let mut rng = StdRng::seed_from_u64(cfg.seed ^ 0xB0B);
    let [mut b, mut a, mut zero] = [Acc::new(world), Acc::new(world), Acc::new(world)];
    for w in 0..world.weeks {
        let mut active = vec![false; agents.len()];
        for (i, x) in agents.iter_mut().enumerate() {
            active[i] = count(world, x, w, &mut b);
            if active[i] {
                earn(world, x, w);
            }
        }
        let prices = &world.prices[w];
        for s in 0..world.steps {
            let n = counts[w * world.steps + s].round() as usize;
            if n == 0 {
                continue;
            }
            let mut here: Vec<usize> = (0..agents.len())
                .filter(|&i| active[i] && agents[i].step == s)
                .collect();
            let pool = &world.pools[w][s];
            // model a: the expected shortfall at these players' mean stock; model 0: the expected use
            let mut mean = vec![0.0; world.labels];
            for &i in &here {
                for (m, x) in mean.iter_mut().zip(&agents[i].own) {
                    *m += x / here.len().max(1) as f64;
                }
            }
            for (k, &g) in pool.rows.iter().enumerate() {
                if g == world.gold || prices[g] <= 0.0 {
                    continue;
                }
                let short: f64 = (0..cfg.pool)
                    .map(|i| (pool.draw(i)[k] as f64 - mean[g]).max(0.0))
                    .sum::<f64>()
                    / cfg.pool as f64;
                a.bought[w * world.labels + g] += n as f64 * short;
                a.spent[w] += n as f64 * short * prices[g];
                zero.bought[w * world.labels + g] += n as f64 * pool.mean[k];
                zero.spent[w] += n as f64 * pool.mean[k] * prices[g];
            }
            here.shuffle(&mut rng);
            for &i in here.iter().take(n) {
                play(world, cfg, &mut agents[i], w, &mut b);
            }
        }
    }
    [b, a, zero]
}
