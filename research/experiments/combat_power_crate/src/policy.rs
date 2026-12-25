//! Policies to score: a fixed ordered plan, re-planning honing and accessories, and a search
//! over every whole plan in every order (both finish every upgrade they start), and `Ahead`, which
//! chooses juice and tap caps by looking one step ahead.
use crate::cp::PIECES;
use crate::fixed::{Cache, Fixed, Player};
use crate::{Action, CutRule, FINISH, Policy, State, World, mean_se, par_map, play};
use ahash::AHashMap;
use hf_core::eval::common::mix_hash;
use hf_core::honing_utils::state_bundle::StateBundle;
use hf_core::optimizer::simulated_annealing::solve;
use hf_core::parser::OneUpgradeInput;
use hf_core::payload::Payload;
use hf_core::probe::Probe;
use hf_core::upgrade::Upgrade;
use rand::SeedableRng;
use rand::rngs::SmallRng;
use std::sync::{Arc, Mutex};

/// Steps with their instructions, in order; never looks at luck.
#[derive(Clone)]
pub struct Ordered {
    pub steps: Vec<Action>,
}

impl Policy for Ordered {
    fn next(&self, _: &World, state: &State) -> Action {
        self.steps
            .iter()
            .find(|a| !a.done(state))
            .cloned()
            .unwrap_or(Action::Stop)
    }
}

/// The character as `state` leaves it: what was used comes out of the bands in order (bound,
/// roster, tradable, then owing), as does `gold` more; upgrades from the state's levels to `goal`.
pub fn payload_at(world: &World, state: &State, goal: &[usize; PIECES], gold: f64) -> Payload {
    let mut p = world.payload.clone();
    assert_eq!(p.material_labels.len(), world.rows());
    for (row, label) in p.material_labels.iter().enumerate() {
        let m = p.materials.get_mut(label).unwrap();
        m.bound -= state.used[row] + if row == world.gold_row { gold } else { 0.0 };
        *m = m.settled();
    }
    p.upgrade_info = (0..PIECES)
        .flat_map(|piece| {
            (state.levels[piece] + 1..=goal[piece]).map(move |level| OneUpgradeInput {
                piece_index: piece,
                upgrade_index: level - 1,
                is_normal_honing: true,
                starting_artisan: Some(0.0),
                starting_num_taps: Some(0),
                state: None,
                unlocked: false,
                adv_progress: None,
                double_balls: false,
            })
        })
        .collect();
    p
}

/// the site's optimizer on a payload, with distributions ready to play
pub fn solved(payload: Payload) -> StateBundle {
    let mut rng = SmallRng::seed_from_u64(0);
    let mut sb = solve(
        &mut rng,
        StateBundle::from_payload(payload),
        None,
        &mut Probe::default(),
    )
    .best;
    sb.update_prob_dist();
    sb.update_cost_dist();
    sb
}

/// A whole plan from a state: honing up to `goal`, plus the accessories in `accessories`.
#[derive(Clone)]
pub struct Candidate {
    pub goal: [usize; PIECES],
    pub accessories: u32,
    /// E[%CP gain] − E[gold] / G of the whole plan from the state
    pub value: f64,
    pub gain: f64,
    pub cost: f64,
    /// its upgrades, juice solved jointly from the state's stock, in `piece_order`
    pub upgrades: Vec<Upgrade>,
}

/// At every report, values every whole plan from the state as it is (stock already
/// drawn on) and takes the first step of the best: honing piece by piece in `piece_order`, then
/// accessories.
pub struct Replan {
    pub goals: Vec<[usize; PIECES]>,
    pub piece_order: Vec<usize>,
    cache: Mutex<AHashMap<u64, Candidate>>,
}

impl Replan {
    pub fn new(goals: Vec<[usize; PIECES]>, piece_order: Vec<usize>) -> Replan {
        Replan {
            goals,
            piece_order,
            cache: Mutex::default(),
        }
    }

    /// every whole plan from `state`, best first
    pub fn candidates(&self, world: &World, state: &State) -> Vec<Candidate> {
        let base = solved(payload_at(world, state, &state.levels, 0.0)).metric;
        let gain0 = world.pct(state);
        let n = world.accessories.len();
        let mut out = Vec::new();
        for goal in &self.goals {
            if !state.reaches(goal) {
                continue;
            }
            for mask in (0..1u32 << n).filter(|m| m & state.accessories == 0) {
                let gold: f64 = (0..n)
                    .filter(|a| mask >> a & 1 == 1)
                    .map(|a| world.accessories[a].gold)
                    .sum();
                let sb = solved(payload_at(world, state, goal, gold));
                let mut after = state.clone();
                after.levels = *goal;
                after.accessories |= mask;
                let gain = world.pct(&after) - gain0;
                let cost = base - sb.metric;
                let mut upgrades = sb.upgrade_arr;
                upgrades.sort_by_key(|u| {
                    let rank = self.piece_order.iter().position(|&p| p == u.piece_index);
                    (rank.unwrap(), u.upgrade_index)
                });
                out.push(Candidate {
                    goal: *goal,
                    accessories: mask,
                    value: gain - cost / world.g,
                    gain,
                    cost,
                    upgrades,
                });
            }
        }
        out.sort_by(|a, b| b.value.total_cmp(&a.value));
        out
    }

    /// the best whole plan from `state`, cached by state
    pub fn choose(&self, world: &World, state: &State) -> Candidate {
        let key = state.key();
        if let Some(c) = self.cache.lock().unwrap().get(&key) {
            return c.clone();
        }
        let best = self.candidates(world, state).swap_remove(0);
        self.cache.lock().unwrap().insert(key, best.clone());
        best
    }
}

impl Candidate {
    /// its upgrades in order, then its accessories
    pub fn fixed(&self) -> Ordered {
        let ups = self
            .upgrades
            .iter()
            .map(|u| Action::Hone(Box::new(u.clone()), FINISH));
        let accs = (0..32)
            .filter(|a| self.accessories >> a & 1 == 1)
            .map(Action::Accessory);
        Ordered {
            steps: ups.chain(accs).collect(),
        }
    }
}

impl Policy for Replan {
    fn prepare(&self, world: &World, states: &[State]) {
        par_map(states, |s| {
            self.choose(world, s);
        });
    }

    fn next(&self, world: &World, state: &State) -> Action {
        self.choose(world, state).fixed().next(world, state)
    }
}

/// The best honing policy so far, and the one to beat: accessories worth their gold, then gems in
/// order, each with the later ones in mind (`CutRule::One`), then `player` on `fixed` (`Player::Juiced(true)`: the upgrade, juice by tap and tap cap
/// with the best mean value of the state they leave). Gold is linear, so honing interacts with
/// nothing else.
pub struct Ahead {
    pub fixed: Arc<Fixed>,
    player: Player,
    cache: Cache,
}

impl Ahead {
    pub fn new(fixed: Arc<Fixed>, player: Player) -> Ahead {
        Ahead {
            fixed,
            player,
            cache: Cache::default(),
        }
    }
}

impl Policy for Ahead {
    fn prepare(&self, world: &World, states: &[State]) {
        par_map(states, |s| {
            self.next(world, s);
        });
    }

    fn next(&self, world: &World, state: &State) -> Action {
        let acc = (world.accessories.iter().enumerate())
            .find(|(i, a)| !state.has(*i) && a.pct > a.gold / world.g);
        if let Some((i, _)) = acc {
            return Action::Accessory(i);
        }
        if state.uncut > 0 {
            return Action::Cut(state.uncut.trailing_zeros() as usize, CutRule::One);
        }
        let f = &self.fixed;
        // gold spent so far shifts every choice alike
        let mut at = f.at(world, state);
        at.flat = 0.0;
        match self.cache.next(f, &self.player, &at, &mut Vec::new()) {
            None => Action::Stop,
            Some(s) => {
                let u = f.with_juice(s.piece, state.levels[s.piece], &s.how.juice);
                Action::Hone(Box::new(u), s.cap)
            }
        }
    }
}

/// A whole plan with its value from the state it was planned at.
pub struct Scored {
    pub steps: Vec<Action>,
    pub value: f64,
    pub se: f64,
}

/// At every report, every whole plan from the state: a honing goal (juice solved jointly from the
/// state's stock), any accessories and gems still open, in every order the pieces' levels allow.
/// Each is valued by `inner` plays of it from the state (cuts expectation-replaced, honing too
/// unless `hone_mean` is turned off), luck shared across plans; the first step
/// of the best is taken (a stable sort: the first listed wins a tie). Exhaustive, so only for small
/// cases.
/// states valued together (their plans are held in memory), and the inner plays in one work item
const BATCH: usize = 256;
const BLOCK: usize = 16;

pub struct Search {
    pub goals: Vec<[usize; PIECES]>,
    pub inner: usize,
    pub seed: u64,
    pub hone_mean: bool,
    cache: Mutex<AHashMap<u64, Vec<Action>>>,
}

impl Search {
    pub fn new(goals: Vec<[usize; PIECES]>, inner: usize, seed: u64) -> Search {
        Search {
            goals,
            inner,
            seed,
            hone_mean: true,
            cache: Mutex::default(),
        }
    }

    /// every whole plan from `state`, best first
    pub fn plans(&self, world: &World, state: &State) -> Vec<Scored> {
        self.evaluate(world, std::slice::from_ref(state))
            .swap_remove(0)
    }

    /// the honing goals still open from `state`
    fn open(&self, state: &State) -> Vec<[usize; PIECES]> {
        let mut seen = vec![state.levels];
        for goal in &self.goals {
            if state.reaches(goal) && !seen.contains(goal) {
                seen.push(*goal);
            }
        }
        seen.split_off(1)
    }

    /// every plan from `state`, given the solved upgrades of each honing goal
    fn list(&self, world: &World, state: &State, honing: &[Vec<Upgrade>]) -> Vec<Ordered> {
        let accs = (0..world.accessories.len())
            .filter(|&a| !state.has(a))
            .map(Action::Accessory);
        let gems = (0..64)
            .filter(|g| state.uncut >> g & 1 == 1)
            .map(|g| Action::Cut(g, CutRule::Myopic));
        let others: Vec<Action> = accs.chain(gems).collect();
        let mut plans = Vec::new();
        for ups in honing {
            for mask in 0..1u32 << others.len() {
                // listed first, so exact ties (steps that don't interact) go to cuts first
                let mut items: Vec<Action> = (0..others.len())
                    .filter(|k| mask >> k & 1 == 1)
                    .map(|k| others[k].clone())
                    .collect();
                items.extend(
                    ups.iter()
                        .map(|u| Action::Hone(Box::new(u.clone()), FINISH)),
                );
                orders(
                    &items,
                    &mut vec![],
                    &mut vec![false; items.len()],
                    &mut plans,
                );
            }
        }
        plans.into_iter().map(|steps| Ordered { steps }).collect()
    }

    /// every whole plan from each state, best first; the best is cached
    fn evaluate(&self, world: &World, states: &[State]) -> Vec<Vec<Scored>> {
        let solves: Vec<(usize, [usize; PIECES])> = (0..states.len())
            .flat_map(|s| self.open(&states[s]).into_iter().map(move |g| (s, g)))
            .collect();
        let mut honing: Vec<Vec<Vec<Upgrade>>> = vec![vec![vec![]]; states.len()];
        let solved = par_map(&solves, |(s, goal)| {
            solved(payload_at(world, &states[*s], goal, 0.0)).upgrade_arr
        });
        for ((s, _), ups) in solves.iter().zip(solved) {
            honing[*s].push(ups);
        }
        let pairs: Vec<(&State, &Vec<Vec<Upgrade>>)> = states.iter().zip(&honing).collect();
        let plans: Vec<Vec<Ordered>> = par_map(&pairs, |(s, h)| self.list(world, s, h));
        // blocks of one plan's inner plays, so threads on one plan are on different plays
        let mut items = Vec::new();
        for (s, ps) in plans.iter().enumerate() {
            let seed = mix_hash(self.seed, states[s].key());
            for p in ps {
                for at in (0..self.inner).step_by(BLOCK) {
                    items.push((s, seed, p, at));
                }
            }
        }
        let mut scores = par_map(&items, |&(s, seed, p, at)| {
            (at..self.inner.min(at + BLOCK))
                .map(|i| {
                    let (pct, gold, cut, hone, _) = play(world, p, &states[s], seed, i as u64);
                    pct - gold / world.g + cut + if self.hone_mean { hone } else { 0.0 }
                })
                .collect::<Vec<f64>>()
        })
        .into_iter();
        let blocks = self.inner.div_ceil(BLOCK);
        let mut out = Vec::new();
        for (state, ps) in states.iter().zip(&plans) {
            let mut scored: Vec<Scored> = ps
                .iter()
                .map(|p| {
                    let (value, se) =
                        mean_se(&scores.by_ref().take(blocks).flatten().collect::<Vec<_>>());
                    Scored {
                        steps: p.steps.clone(),
                        value,
                        se,
                    }
                })
                .collect();
            // float rounding must not break exact ties
            let rounded = |p: &Scored| (p.value * 1e9).round();
            scored.sort_by(|a, b| rounded(b).total_cmp(&rounded(a)));
            let best = scored[0].steps.clone();
            self.cache.lock().unwrap().insert(state.key(), best);
            out.push(scored);
        }
        out
    }

    fn choose(&self, world: &World, state: &State) -> Vec<Action> {
        if let Some(c) = self.cache.lock().unwrap().get(&state.key()) {
            return c.clone();
        }
        self.plans(world, state).swap_remove(0).steps
    }
}

impl Policy for Search {
    fn prepare(&self, world: &World, states: &[State]) {
        let new: Vec<State> = {
            let cache = self.cache.lock().unwrap();
            let new = states.iter().filter(|s| !cache.contains_key(&s.key()));
            new.cloned().collect()
        };
        for batch in new.chunks(BATCH) {
            self.evaluate(world, batch);
        }
    }

    fn next(&self, world: &World, state: &State) -> Action {
        Ordered {
            steps: self.choose(world, state),
        }
        .next(world, state)
    }
}

/// every order of `items` that keeps each piece's levels in sequence
fn orders(items: &[Action], cur: &mut Vec<Action>, used: &mut [bool], out: &mut Vec<Vec<Action>>) {
    if cur.len() == items.len() {
        out.push(cur.clone());
        return;
    }
    for i in 0..items.len() {
        if used[i] {
            continue;
        }
        if let Action::Hone(u, _) = &items[i] {
            let waits = (0..items.len()).any(|j| {
                !used[j]
                    && matches!(&items[j], Action::Hone(v, _)
                        if v.piece_index == u.piece_index && v.upgrade_index < u.upgrade_index)
            });
            if waits {
                continue;
            }
        }
        used[i] = true;
        cur.push(items[i].clone());
        orders(items, cur, used, out);
        cur.pop();
        used[i] = false;
    }
}
