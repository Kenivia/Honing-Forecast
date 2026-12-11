//! Scores policies for gaining combat power (research/combat power/README.md). A policy picks the
//! next step, with its instructions, from the state the earlier steps left; a play is scored only
//! as a whole, at its end: %CP of the final state minus the gold value of everything used, through
//! the starting bands, / G. Luck is keyed by the step's identity (an upgrade, a gem), so policies
//! that order steps differently still compare on the same luck. Each play also has an
//! expectation-replaced score: every cut's realized %CP gain minus gold / G (the grid's gain
//! telescopes into one term a cut, each against the grid it started from) swapped for its DP's
//! exact expectation at that grid. Each swapped term has mean zero given the grid, so the score
//! stays unbiased and the gems' own luck drops out of it.
pub mod astrogems;
pub mod cp;
pub mod policy;

use ahash::AHashMap;
use astrogems::cut::{Cutter, myopic_table};
use astrogems::{Core, Gem, grid_log};
use cp::{CpModel, PIECES};
use hf_core::eval::common::mix_hash;
use hf_core::honing_utils::state_bundle::StateBundle;
use hf_core::payload::Payload;
use hf_core::ui::gold_dist::{add_outcome, live_rows, spent};
use hf_core::upgrade::Upgrade;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use serde::Deserialize;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

/// A deterministic upgrade bought with gold, for a fixed %CP.
#[derive(Deserialize, Clone)]
pub struct Accessory {
    pub name: String,
    pub gold: f64,
    pub pct: f64,
}

/// An uncut astrogem: base willpower cost (index into OPTS), side (0 order, 1 chaos), rarity
/// (0 epic, 1 rare, 2 uncommon) and start effects (slots into OPTS[base]).
#[derive(Deserialize, Clone)]
pub struct Uncut {
    pub name: String,
    pub base: usize,
    pub side: usize,
    pub rarity: usize,
    pub sl: [usize; 2],
}

/// The ark grid: its cores, the gems on hand at the start, and the gems still to cut.
pub struct Grid {
    pub cores: [Core; 6],
    pub start: [Vec<Gem>; 2],
    pub uncut: Vec<Uncut>,
    log0: f64,
}

impl Grid {
    pub fn new(cores: [Core; 6], start: [Vec<Gem>; 2], uncut: Vec<Uncut>) -> Grid {
        assert!(uncut.len() <= 32);
        Grid {
            log0: grid_log(&cores, &start),
            cores,
            start,
            uncut,
        }
    }
}

/// How to cut a gem. Myopic: the exact DP against the grid as it is when the cut starts, gold at 1/G.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CutRule {
    Myopic,
}

const MAX_CUTTERS: usize = 32;

pub struct World {
    /// the character: prices, owned stock, valuation plan; no upgrades, no special leaps
    pub payload: Payload,
    pub model: CpModel,
    pub accessories: Vec<Accessory>,
    pub grid: Option<Grid>,
    /// gold per 1% CP
    pub g: f64,
    pub gold_row: usize,
    bands: Vec<Vec<(f64, f64)>>,
    /// solved cuts by (grid, gem, rule)
    cutters: Mutex<AHashMap<(u64, usize, CutRule), Arc<Mutex<Cutter>>>>,
}

impl World {
    pub fn new(
        payload: Payload,
        model: CpModel,
        accessories: Vec<Accessory>,
        grid: Option<Grid>,
        g: f64,
    ) -> World {
        assert!(payload.upgrade_info.is_empty() && payload.special_budget == 0);
        assert!(accessories.len() <= 32);
        let sb = StateBundle::from_payload(payload.clone());
        let prep = &sb.prep_output;
        World {
            gold_row: prep.table.row(hf_core::honing_utils::materials::GOLD_LABEL),
            bands: prep.bands[prep.optimizer_plan].clone(),
            payload,
            model,
            accessories,
            grid,
            g,
            cutters: Mutex::default(),
        }
    }

    pub fn rows(&self) -> usize {
        self.bands.len()
    }

    pub fn start(&self) -> State {
        State {
            levels: self.model.start,
            accessories: 0,
            used: vec![0.0; self.rows()],
            uncut: self
                .grid
                .as_ref()
                .map_or(0, |g| ((1u64 << g.uncut.len()) - 1) as u32),
            grid: self
                .grid
                .as_ref()
                .map_or([vec![], vec![]], |g| g.start.clone()),
        }
    }

    pub fn pct(&self, s: &State) -> f64 {
        let acc: f64 = (0..self.accessories.len())
            .filter(|&a| s.has(a))
            .map(|a| self.accessories[a].pct)
            .sum();
        let gems = self
            .grid
            .as_ref()
            .map_or(0.0, |g| 100.0 * (grid_log(&g.cores, &s.grid) - g.log0));
        self.model.pct(&s.levels) + acc + gems
    }

    /// gold value of everything used so far
    pub fn gold(&self, s: &State) -> f64 {
        spent(&s.used, &self.bands) - spent(&vec![0.0; self.rows()], &self.bands)
    }

    pub fn score(&self, s: &State) -> f64 {
        self.pct(s) - self.gold(s) / self.g
    }

    /// the solved cut of gem `gem` from state `s`, shared by every play at the same grid
    pub fn cutter(&self, s: &State, gem: usize, rule: CutRule) -> Arc<Mutex<Cutter>> {
        let key = (hash(&s.grid), gem, rule);
        if let Some(c) = self.cutters.lock().unwrap().get(&key) {
            return c.clone();
        }
        let grid = self.grid.as_ref().unwrap();
        let u = &grid.uncut[gem];
        let term = match rule {
            CutRule::Myopic => myopic_table(&grid.cores, &s.grid, u.base, u.side),
        };
        let c = Arc::new(Mutex::new(Cutter::new(
            term,
            u.base,
            u.rarity,
            u.sl,
            1.0 / self.g,
        )));
        let mut cache = self.cutters.lock().unwrap();
        if cache.len() >= MAX_CUTTERS {
            cache.clear();
        }
        cache.insert(key, c.clone());
        c
    }

    /// how `action` ends from `s`, its luck fixed by `seed`
    pub fn sample(&self, s: &State, action: &Action, seed: u64) -> Outcome {
        match action {
            Action::Hone(upgrade) => {
                let u: f64 = SmallRng::seed_from_u64(seed).random();
                Outcome::Taps(draw(upgrade, u))
            }
            Action::Accessory(_) => Outcome::Fixed,
            Action::Cut(gem, rule) => {
                let cutter = self.cutter(s, *gem, *rule);
                let mut cutter = cutter.lock().unwrap();
                let (fin, gold) = cutter.play(seed);
                Outcome::Cut(fin, gold, cutter.value)
            }
            Action::Stop => unreachable!(),
        }
    }

    pub fn apply(&self, s: &State, action: &Action, outcome: &Outcome) -> State {
        let mut next = s.clone();
        match (action, outcome) {
            (Action::Hone(upgrade), Outcome::Taps(taps)) => {
                add_outcome(upgrade, &live_rows(upgrade), (*taps, 0, 0), &mut next.used);
                next.levels[upgrade.piece_index] = upgrade.upgrade_index + 1;
            }
            (Action::Accessory(a), Outcome::Fixed) => {
                next.used[self.gold_row] += self.accessories[*a].gold;
                next.accessories |= 1 << a;
            }
            (Action::Cut(gem, _), Outcome::Cut(fin, gold, _)) => {
                next.used[self.gold_row] += gold;
                next.uncut &= !(1 << gem);
                if let Some(g) = fin {
                    next.grid[self.grid.as_ref().unwrap().uncut[*gem].side].push(*g);
                }
            }
            _ => unreachable!(),
        }
        next
    }

    pub fn name(&self, action: &Action) -> String {
        match action {
            Action::Hone(u) => format!("{}{}", NAMES[u.piece_index], u.upgrade_index + 1),
            Action::Accessory(a) => self.accessories[*a].name.clone(),
            Action::Cut(g, _) => self.grid.as_ref().unwrap().uncut[*g].name.clone(),
            Action::Stop => "stop".into(),
        }
    }
}

pub const NAMES: [&str; 6] = ["H", "S", "C", "P", "G", "W"];

fn hash<T: Hash>(x: &T) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

#[derive(Clone, Debug)]
pub struct State {
    pub levels: [usize; PIECES],
    /// bit a: accessory a bought
    pub accessories: u32,
    /// every material used so far, by row
    pub used: Vec<f64>,
    /// bit k: gem k still uncut
    pub uncut: u32,
    /// every gem on hand, by side
    pub grid: [Vec<Gem>; 2],
}

impl State {
    pub fn has(&self, a: usize) -> bool {
        self.accessories >> a & 1 == 1
    }

    pub fn key(&self) -> u64 {
        let used: Vec<u64> = self.used.iter().map(|x| x.to_bits()).collect();
        hash(&(self.levels, self.accessories, used, self.uncut, &self.grid))
    }
}

/// One step with its instructions: an upgrade with its juice plan baked into its cost supports,
/// an accessory, or a gem with how to cut it.
#[derive(Clone)]
pub enum Action {
    Hone(Box<Upgrade>),
    Accessory(usize),
    Cut(usize, CutRule),
    Stop,
}

impl Action {
    /// what the step's luck is keyed by
    fn id(&self) -> u64 {
        match self {
            Action::Hone(u) => 1 + (u.piece_index * 64 + u.upgrade_index) as u64,
            Action::Cut(g, _) => 1000 + *g as u64,
            _ => 0,
        }
    }

    pub fn done(&self, s: &State) -> bool {
        match self {
            Action::Hone(u) => s.levels[u.piece_index] > u.upgrade_index,
            Action::Accessory(a) => s.has(*a),
            Action::Cut(g, _) => s.uncut >> g & 1 == 0,
            Action::Stop => true,
        }
    }
}

pub enum Outcome {
    Taps(usize),
    /// the finished gem (None: left raw), the gold spent, and the DP's expected gain - gold / G
    Cut(Option<Gem>, f64, f64),
    Fixed,
}

pub trait Policy: Sync {
    fn next(&self, world: &World, state: &State) -> Action;
}

fn draw(upgrade: &Upgrade, u: f64) -> usize {
    let dist = &upgrade.normal_dist;
    let mut cum = 0.0;
    for (i, &p) in dist.iter().enumerate() {
        cum += p;
        if u < cum {
            return i;
        }
    }
    (0..dist.len()).rev().find(|&i| dist[i] > 0.0).unwrap()
}

/// (E %CP, E gold) from `state`, every outcome enumerated: exact, for small trees of honing and
/// accessories (cuts are only sampled)
pub fn exact(world: &World, policy: &dyn Policy, state: &State) -> (f64, f64) {
    let action = policy.next(world, state);
    let outcomes: Vec<(f64, Outcome)> = match &action {
        Action::Stop => return (world.pct(state), world.gold(state)),
        Action::Hone(u) => (0..u.normal_dist.len())
            .filter(|&i| u.normal_dist[i] > 0.0)
            .map(|i| (u.normal_dist[i], Outcome::Taps(i)))
            .collect(),
        Action::Accessory(_) => vec![(1.0, Outcome::Fixed)],
        Action::Cut(..) => panic!("cuts are only sampled"),
    };
    let mut out = (0.0, 0.0);
    for (p, o) in outcomes {
        let (pct, gold) = exact(world, policy, &world.apply(state, &action, &o));
        out.0 += p * pct;
        out.1 += p * gold;
    }
    out
}

/// One play from `from`: step s of play `index` draws its luck from (seed, index, s's identity).
/// Returns (%CP, gold, replaced score - realized score, steps taken).
pub fn play(
    world: &World,
    policy: &dyn Policy,
    from: &State,
    seed: u64,
    index: u64,
) -> (f64, f64, f64, Vec<String>) {
    let mut state = from.clone();
    let mut steps = Vec::new();
    let mut swap = 0.0;
    loop {
        let action = policy.next(world, &state);
        if let Action::Stop = action {
            break;
        }
        let o = world.sample(
            &state,
            &action,
            mix_hash(mix_hash(seed, index), action.id()),
        );
        let shown = match &o {
            Outcome::Taps(t) => format!("({t})"),
            Outcome::Cut(Some(g), gold, _) => {
                format!("({}w{}p{:?} {:.0}k)", g.req, g.pt, g.st, gold / 1e3)
            }
            Outcome::Cut(None, gold, _) => format!("(raw {:.0}k)", gold / 1e3),
            Outcome::Fixed => String::new(),
        };
        steps.push(format!("{}{shown}", world.name(&action)));
        let next = world.apply(&state, &action, &o);
        if let Outcome::Cut(_, gold, value) = o {
            let grid = world.grid.as_ref().unwrap();
            let gain =
                100.0 * (grid_log(&grid.cores, &next.grid) - grid_log(&grid.cores, &state.grid));
            swap += value - (gain - gold / world.g);
        }
        state = next;
    }
    (world.pct(&state), world.gold(&state), swap, steps)
}

pub struct Sampled {
    /// per play (%CP, gold)
    pub plays: Vec<(f64, f64)>,
    /// per play, replaced score - realized score
    pub swaps: Vec<f64>,
    pub steps: Vec<Vec<String>>,
}

impl Sampled {
    /// realized: %CP - gold / G
    pub fn scores(&self, g: f64) -> Vec<f64> {
        self.plays.iter().map(|&(c, gold)| c - gold / g).collect()
    }

    /// expectation-replaced for every cut
    pub fn replaced(&self, g: f64) -> Vec<f64> {
        let s = self.scores(g);
        s.iter().zip(&self.swaps).map(|(a, b)| a + b).collect()
    }
}

/// `n` plays from `from`, over `threads` threads
pub fn sampled(
    world: &World,
    policy: &dyn Policy,
    from: &State,
    n: usize,
    seed: u64,
    threads: usize,
) -> Sampled {
    let runs = par_map(&(0..n).collect::<Vec<_>>(), threads, |&i| {
        play(world, policy, from, seed, i as u64)
    });
    let mut out = Sampled {
        plays: Vec::with_capacity(n),
        swaps: Vec::with_capacity(n),
        steps: Vec::with_capacity(n),
    };
    for (pct, gold, swap, steps) in runs {
        out.plays.push((pct, gold));
        out.swaps.push(swap);
        out.steps.push(steps);
    }
    out
}

/// f over items, in order, split across up to `threads` threads
pub fn par_map<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    f: impl Fn(&T) -> R + Sync,
) -> Vec<R> {
    let chunk = items.len().div_ceil(threads.max(1)).max(1);
    if threads <= 1 || items.len() <= 1 {
        return items.iter().map(f).collect();
    }
    let f = &f;
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|part| scope.spawn(move || part.iter().map(f).collect::<Vec<R>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    })
}

pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |t| t.get())
}

/// (mean, standard error)
pub fn mean_se(xs: &[f64]) -> (f64, f64) {
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, (var / n).sqrt())
}
