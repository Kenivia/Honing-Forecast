//! Scores policies for gaining combat power (research/experiments/combat power/README.md). A policy picks the
//! next step, with its instructions, from the state the earlier steps left; a play is scored only
//! as a whole, at its end: %CP of the final state minus the gold value of everything used, through
//! the starting bands, / G. Luck is keyed by the step's identity (an upgrade, a gem), so policies
//! that order steps differently still compare on the same luck. Each play also has an
//! expectation-replaced score: every cut's realized %CP gain minus gold / G (the grid's gain
//! telescopes into one term a cut, each against the grid it started from) swapped for its DP's
//! exact expectation at that grid. The gain may be valued by any end table instead (a rule's own, or
//! `World::gem_control`'s), which also takes out the luck that reaches later gems. Each swapped term
//! has mean zero given the grid, so the score stays unbiased. Honing can be replaced the same way: the
//! change each upgrade makes to the score so far, or to `World::control`'s value of the state,
//! swapped for its mean over the ways the step can end.
//! An upgrade is done for at most a number of taps; a piece bailed out of is left for good.
//! `World::budgeted` is the same world under a hard gold budget (honing and accessories): bound gold
//! is owned, a tap past the budget is never made, and the score is %CP.
pub mod astrogems;
pub mod budget;
pub mod cp;
pub mod fixed;
pub mod floor;
pub mod lookahead;
pub mod policy;
pub mod target;

use ahash::{AHashMap, AHashSet};
use astrogems::cut::{Cut, Cutter, REROLL, myopic_table};
use astrogems::{Core, Gem, Laid, laid};
use cp::{CpModel, PIECES, Side};
use fixed::Fixed;
use hf_core::eval::common::mix_hash;
use hf_core::honing_utils::materials::{GOLD_LABEL, OneMaterial};
use hf_core::honing_utils::state_bundle::StateBundle;
use hf_core::payload::Payload;
use hf_core::ui::gold_dist::{add_outcome, live_rows, spent};
use hf_core::upgrade::Upgrade;
use lookahead::{Kind, SAMPLES, Way, table, ways};
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde::Deserialize;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

/// A deterministic upgrade bought with gold, for a fixed %CP.
#[derive(Deserialize, Clone)]
pub struct Accessory {
    pub name: String,
    pub gold: f64,
    pub pct: f64,
}

/// An uncut astrogem: base willpower cost (index into OPTS), side (0 order, 1 chaos), rarity
/// (0 epic, 1 rare, 2 uncommon), start effects (slots into OPTS[base]) and whether it costs no gold
/// (roster-bound: silver, ignored).
#[derive(Deserialize, Clone)]
pub struct Uncut {
    pub name: String,
    pub base: usize,
    pub side: usize,
    pub rarity: usize,
    pub sl: [usize; 2],
    #[serde(default)]
    pub free: bool,
}

/// The ark grid: its cores, the gems on hand at the start, and the gems still to cut.
#[derive(Clone)]
pub struct Grid {
    pub cores: [Core; 6],
    pub start: [Vec<Gem>; 2],
    pub uncut: Vec<Uncut>,
    start_laid: Laid,
}

impl Grid {
    pub fn new(cores: [Core; 6], start: [Vec<Gem>; 2], uncut: Vec<Uncut>) -> Grid {
        assert!(uncut.len() < 64);
        Grid {
            start_laid: laid(&cores, &start),
            cores,
            start,
            uncut,
        }
    }
}

/// How to cut a gem: the exact DP, gold at 1/G, against an end table. One (the default): with the
/// gems still to come, each cut one fixed way worked out at the world's start (`lookahead`). Myopic:
/// the grid as it is when the cut starts. Table: `World::tables` by index.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub enum CutRule {
    #[default]
    One,
    Myopic,
    Table(usize),
}

/// %CP each finished gem is worth, against leaving it raw (0), from the state and the gem about to be
/// cut. May look at the whole state's grid and uncut gems, nothing else in it (solved cuts are shared
/// by those), and must not use rayon inside (other threads wait on it).
pub type EndTable = Box<dyn Fn(&World, &State, usize) -> Vec<f64> + Send + Sync>;

/// a solved cut, with the plays already made of it by seed (plans compared on the same luck repeat them)
pub struct Solved {
    /// expected worth - gold / G, by the rule's own table or `World::gem_control`'s
    pub value: f64,
    /// expected to earn less than `World::min_profit`: left raw without a look
    pub skip: bool,
    plays: Mutex<(Cutter, AHashMap<u64, Cut>)>,
}

impl Solved {
    fn play(&self, seed: u64) -> Cut {
        if self.skip {
            return Cut::default();
        }
        let mut p = self.plays.lock().unwrap();
        let (cutter, done) = &mut *p;
        *done.entry(seed).or_insert_with(|| cutter.play(seed))
    }
}

pub struct World {
    /// the character: prices, owned stock, valuation plan; no upgrades, no special leaps
    pub payload: Payload,
    pub model: CpModel,
    pub accessories: Vec<Accessory>,
    pub grid: Option<Grid>,
    /// gold per 1% CP
    pub g: f64,
    /// most gold that can be spent: the budget and what the owned stock would sell for
    pub purse: Option<f64>,
    pub gold_row: usize,
    bands: Vec<Vec<(f64, f64)>>,
    /// values states for honing's replaced score, far less noisy than the score so far
    pub control: Option<Arc<Fixed>>,
    /// how `CutRule::One` takes the later gems to be cut
    ways: OnceLock<Vec<Way>>,
    /// end tables to cut by
    pub tables: Vec<EndTable>,
    /// values every cut for its replaced score, whatever its rule: far less noise between rules
    pub gem_control: Option<CutRule>,
    /// gold of a gem's extra reroll
    pub reroll: f64,
    /// gold a cut must be expected to earn, after its cost, to be worth the bother
    pub min_profit: f64,
    /// solved cuts kept, about 40 MB each
    pub max_cutters: usize,
    /// solved cuts by (grid, uncut gems if a table sees them, gem, rule)
    cutters: Mutex<AHashMap<(u64, u64, usize, CutRule), Arc<OnceLock<Solved>>>>,
}

impl World {
    /// Gold is overwritten: none owned, at face value, so it costs the same however much is spent
    /// and only it joins honing to the other systems. How much the user has only sets G.
    pub fn new(
        payload: Payload,
        model: CpModel,
        accessories: Vec<Accessory>,
        grid: Option<Grid>,
        g: f64,
    ) -> World {
        World::with_gold(payload, model, accessories, grid, g, [0.0; 2])
    }

    /// Under a hard budget of tradable gold: the payload's bound and roster-bound gold is spent
    /// first, and pays for everything but accessories.
    pub fn budgeted(
        payload: Payload,
        model: CpModel,
        accessories: Vec<Accessory>,
        budget: f64,
    ) -> World {
        let gold = payload.materials.get(GOLD_LABEL).unwrap();
        let bound = [gold.bound, gold.roster];
        let mut out = World::with_gold(payload, model, accessories, None, f64::INFINITY, bound);
        let stock: Vec<f64> = out.bands.iter().map(|b| b.last().unwrap().0).collect();
        let sells = spent(&stock, &out.bands) - spent(&vec![0.0; out.rows()], &out.bands);
        out.purse = Some(budget + sells);
        out
    }

    fn with_gold(
        mut payload: Payload,
        model: CpModel,
        accessories: Vec<Accessory>,
        grid: Option<Grid>,
        g: f64,
        [bound, roster]: [f64; 2],
    ) -> World {
        assert!(payload.upgrade_info.is_empty() && payload.special_budget == 0);
        assert!(accessories.len() <= 32);
        let gold = OneMaterial {
            bound,
            roster,
            tradable: 0.0,
            taxed_price: 1.0,
            market_price: 1.0,
        };
        payload.materials.insert(GOLD_LABEL.into(), gold).unwrap();
        let sb = StateBundle::from_payload(payload.clone());
        let prep = &sb.prep_output;
        World {
            gold_row: prep.table.row(GOLD_LABEL),
            bands: prep.bands[prep.optimizer_plan].clone(),
            payload,
            model,
            accessories,
            grid,
            g,
            purse: None,
            control: None,
            ways: OnceLock::new(),
            tables: Vec::new(),
            gem_control: None,
            reroll: REROLL,
            min_profit: 0.0,
            max_cutters: 32,
            cutters: Mutex::default(),
        }
    }

    pub fn rows(&self) -> usize {
        self.bands.len()
    }

    pub fn start(&self) -> State {
        State {
            levels: self.model.start,
            dropped: 0,
            accessories: 0,
            used: vec![0.0; self.rows()],
            traded: 0.0,
            uncut: self.grid.as_ref().map_or(0, |g| (1 << g.uncut.len()) - 1),
            grid: self
                .grid
                .as_ref()
                .map_or([vec![], vec![]], |g| g.start.clone()),
        }
    }

    /// %CP over the start, honing and the grid exactly together
    pub fn pct(&self, s: &State) -> f64 {
        let acc: f64 = (0..self.accessories.len())
            .filter(|&a| s.has(a))
            .map(|a| self.accessories[a].pct)
            .sum();
        let side = self.grid.as_ref().map_or(Side::default(), |g| {
            laid(&g.cores, &s.grid).since(&g.start_laid)
        });
        self.model.total(&s.levels, &side) + acc
    }

    /// gold value of everything used so far
    pub fn gold(&self, s: &State) -> f64 {
        s.traded + spent(&s.used, &self.bands) - spent(&vec![0.0; self.rows()], &self.bands)
    }

    /// the tap cap, or the most taps the purse has gold for
    fn reach(&self, s: &State, u: &Upgrade, cap: usize) -> usize {
        let Some(purse) = self.purse else {
            return cap;
        };
        let most = u.normal_dist.iter().rposition(|&p| p > 0.0).unwrap();
        let live = live_rows(u);
        let fits = |taps: usize| {
            let mut next = s.clone();
            add_outcome(u, &live, (taps, 0, 0), &mut next.used);
            self.gold(&next) <= purse + 1e-6
        };
        let taps: Vec<usize> = (1..=most.min(cap)).collect();
        taps.partition_point(|&t| fits(t))
    }

    pub fn score(&self, s: &State) -> f64 {
        self.pct(s) - self.gold(s) / self.g
    }

    /// what `CutRule::One` cuts by, worked out on first use (0.2-0.6 s a gem)
    pub fn ways(&self) -> &[Way] {
        (self.ways).get_or_init(|| ways(self, &self.start(), Kind::One, SAMPLES))
    }

    fn end_table(&self, s: &State, gem: usize, rule: CutRule) -> Vec<f64> {
        let grid = self.grid.as_ref().unwrap();
        let u = &grid.uncut[gem];
        match rule {
            CutRule::Myopic => myopic_table(&grid.cores, &s.grid, u.base, u.side),
            CutRule::One => table(self, s, gem, self.ways()).0,
            CutRule::Table(i) => self.tables[i](self, s, gem),
        }
    }

    /// what gold costs gem `gem`, in %CP
    pub fn price(&self, gem: usize) -> f64 {
        if self.grid.as_ref().unwrap().uncut[gem].free {
            0.0
        } else {
            1.0 / self.g
        }
    }

    /// the solved cut of gem `gem` from state `s`, shared by every play at the same grid (and gems
    /// to come, if a table sees them) and solved once, however many threads ask
    pub fn cutter(&self, s: &State, gem: usize, rule: CutRule) -> Arc<OnceLock<Solved>> {
        let control = self.gem_control.unwrap_or(rule);
        let blind = rule == CutRule::Myopic && control == CutRule::Myopic;
        let uncut = if blind { 0 } else { s.uncut };
        let key = (hash(&s.grid), uncut, gem, rule);
        let slot = {
            let mut cache = self.cutters.lock().unwrap();
            if cache.len() >= self.max_cutters && !cache.contains_key(&key) {
                cache.clear();
            }
            cache.entry(key).or_default().clone()
        };
        slot.get_or_init(|| {
            let u = &self.grid.as_ref().unwrap().uncut[gem];
            let term = self.end_table(s, gem, rule);
            let worth = (control != rule).then(|| self.end_table(s, gem, control));
            let price = self.price(gem);
            let cutter = Cutter::new(term, worth, u.base, u.rarity, u.sl, price, self.reroll);
            assert!(self.min_profit == 0.0 || control == rule);
            let skip = cutter.value < self.min_profit * price;
            Solved {
                value: if skip { 0.0 } else { cutter.value },
                skip,
                plays: Mutex::new((cutter, AHashMap::new())),
            }
        });
        slot
    }

    /// how `action` ends from `s`, its luck fixed by `seed`
    pub fn sample(&self, s: &State, action: &Action, seed: u64) -> Outcome {
        match action {
            Action::Hone(upgrade, cap) => {
                let u: f64 = SmallRng::seed_from_u64(seed).random();
                let cap = self.reach(s, upgrade, *cap);
                match draw(upgrade, u) {
                    taps if taps <= cap => Outcome::Taps(taps),
                    _ => Outcome::Bail,
                }
            }
            Action::Accessory(_) => Outcome::Fixed,
            Action::Cut(gem, rule) => {
                let cutter = self.cutter(s, *gem, *rule);
                let cutter = cutter.get().unwrap();
                let mut cut = cutter.play(seed);
                let price = self.price(*gem);
                let free = self.grid.as_ref().unwrap().uncut[*gem].free;
                if free {
                    cut.gold = 0.0;
                }
                Outcome::Cut(cut, cutter.value - (cut.worth - cut.gold * price))
            }
            Action::Stop => unreachable!(),
        }
    }

    /// every way a step can end, with its chance (cuts are only sampled)
    pub fn outcomes(&self, s: &State, action: &Action) -> Vec<(f64, Outcome)> {
        match action {
            Action::Hone(u, cap) => {
                let dist = &u.normal_dist;
                let n = dist.len().min(self.reach(s, u, *cap).saturating_add(1));
                let mut out: Vec<(f64, Outcome)> = (0..n)
                    .filter(|&i| dist[i] > 0.0)
                    .map(|i| (dist[i], Outcome::Taps(i)))
                    .collect();
                let left: f64 = dist[n..].iter().sum();
                if left > 0.0 {
                    out.push((left, Outcome::Bail));
                }
                out
            }
            Action::Accessory(_) => vec![(1.0, Outcome::Fixed)],
            Action::Cut(..) | Action::Stop => unreachable!(),
        }
    }

    /// honing's part of what a state is worth, for its replaced score
    fn worth(&self, s: &State) -> f64 {
        match &self.control {
            Some(f) => f.worth(self, s),
            None => self.model.pct(&s.levels) - self.gold(s) / self.g,
        }
    }

    pub fn apply(&self, s: &State, action: &Action, outcome: &Outcome) -> State {
        let mut next = s.clone();
        match (action, outcome) {
            (Action::Hone(upgrade, cap), Outcome::Bail) => {
                let taps = self.reach(s, upgrade, *cap);
                if taps > 0 {
                    add_outcome(upgrade, &live_rows(upgrade), (taps, 0, 0), &mut next.used);
                }
                next.dropped |= 1 << upgrade.piece_index;
            }
            (Action::Hone(upgrade, _), Outcome::Taps(taps)) => {
                assert!(s.dropped >> upgrade.piece_index & 1 == 0);
                add_outcome(upgrade, &live_rows(upgrade), (*taps, 0, 0), &mut next.used);
                next.levels[upgrade.piece_index] = upgrade.upgrade_index + 1;
            }
            (Action::Accessory(a), Outcome::Fixed) => {
                next.traded += self.accessories[*a].gold;
                next.accessories |= 1 << a;
                assert!(self.purse.is_none_or(|p| self.gold(&next) <= p + 1e-6));
            }
            (Action::Cut(gem, _), Outcome::Cut(cut, _)) => {
                next.used[self.gold_row] += cut.gold;
                next.uncut &= !(1 << gem);
                if let Some(g) = cut.gem {
                    next.grid[self.grid.as_ref().unwrap().uncut[*gem].side].push(g);
                }
            }
            _ => unreachable!(),
        }
        next
    }

    pub fn name(&self, action: &Action) -> String {
        match action {
            Action::Hone(u, _) => format!("{}{}", NAMES[u.piece_index], u.upgrade_index + 1),
            Action::Accessory(a) => self.accessories[*a].name.clone(),
            Action::Cut(g, _) => self.grid.as_ref().unwrap().uncut[*g].name.clone(),
            Action::Stop => "stop".into(),
        }
    }
}

pub const NAMES: [&str; PIECES] = ["H", "S", "C", "P", "G", "W", "V"];

fn hash<T: Hash>(x: &T) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

#[derive(Clone, Debug)]
pub struct State {
    pub levels: [usize; PIECES],
    /// bit p: piece p bailed out of
    pub dropped: u32,
    /// bit a: accessory a bought
    pub accessories: u32,
    /// every material used so far, by row
    pub used: Vec<f64>,
    /// gold spent on trading with players, which bound gold can't pay
    pub traded: f64,
    /// bit k: gem k still uncut
    pub uncut: u64,
    /// every gem on hand, by side
    pub grid: [Vec<Gem>; 2],
}

impl State {
    pub fn has(&self, a: usize) -> bool {
        self.accessories >> a & 1 == 1
    }

    pub fn key(&self) -> u64 {
        let used: Vec<u64> = self.used.iter().map(|x| x.to_bits()).collect();
        let traded = self.traded.to_bits();
        let key = hash(&(
            self.levels,
            self.accessories,
            used,
            traded,
            self.uncut,
            &self.grid,
        ));
        match self.dropped {
            0 => key,
            d => mix_hash(key, d as u64),
        }
    }

    /// whether a honing goal can still be reached: nothing undone, nothing more on dropped pieces
    pub fn reaches(&self, goal: &[usize; PIECES]) -> bool {
        (0..PIECES).all(|p| {
            goal[p] == self.levels[p] || (goal[p] > self.levels[p] && self.dropped >> p & 1 == 0)
        })
    }
}

/// a tap cap that never bails out
pub const FINISH: usize = usize::MAX;

/// One step with its instructions: an upgrade with its juice by tap (its `state`, baked into its
/// distribution and cost supports) for at most a number of taps, an accessory, or a gem with how
/// to cut it.
#[derive(Clone)]
pub enum Action {
    Hone(Box<Upgrade>, usize),
    Accessory(usize),
    Cut(usize, CutRule),
    Stop,
}

impl Action {
    /// what the step's luck is keyed by
    fn id(&self) -> u64 {
        match self {
            Action::Hone(u, _) => 1 + (u.piece_index * 64 + u.upgrade_index) as u64,
            Action::Cut(g, _) => 1000 + *g as u64,
            _ => 0,
        }
    }

    /// done, or given up on
    pub fn done(&self, s: &State) -> bool {
        match self {
            Action::Hone(u, _) => {
                s.levels[u.piece_index] > u.upgrade_index || s.dropped >> u.piece_index & 1 == 1
            }
            Action::Accessory(a) => s.has(*a),
            Action::Cut(g, _) => s.uncut >> g & 1 == 0,
            Action::Stop => true,
        }
    }
}

pub enum Outcome {
    /// done at this tap
    Taps(usize),
    /// the tap cap reached without success
    Bail,
    /// and the DP's expected worth - gold / G less what came out
    Cut(Cut, f64),
    Fixed,
}

pub trait Policy: Sync {
    fn next(&self, world: &World, state: &State) -> Action;
    /// decides these distinct states ahead of `next`, in parallel
    fn prepare(&self, _: &World, _: &[State]) {}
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
    if let Action::Stop = action {
        return (world.pct(state), world.gold(state));
    }
    let mut out = (0.0, 0.0);
    for (p, o) in world.outcomes(state, &action) {
        let (pct, gold) = exact(world, policy, &world.apply(state, &action, &o));
        out.0 += p * pct;
        out.1 += p * gold;
    }
    out
}

/// A play under way.
struct Run {
    state: State,
    swap: f64,
    hone_swap: f64,
    steps: Vec<String>,
    live: bool,
}

impl Run {
    fn new(from: &State) -> Run {
        Run {
            state: from.clone(),
            swap: 0.0,
            hone_swap: 0.0,
            steps: Vec::new(),
            live: true,
        }
    }

    /// the policy's next step; `seed` is the play's own
    fn step(&mut self, world: &World, policy: &dyn Policy, seed: u64) {
        let action = policy.next(world, &self.state);
        if let Action::Stop = action {
            self.live = false;
            return;
        }
        let o = world.sample(&self.state, &action, mix_hash(seed, action.id()));
        let shown = match &o {
            Outcome::Taps(t) => format!("({t})"),
            Outcome::Bail => "(bail)".into(),
            Outcome::Cut(c, _) => match c.gem {
                Some(g) => format!("({}w{}p{:?} {:.0}k)", g.req, g.pt, g.st, c.gold / 1e3),
                None => "(raw)".into(),
            },
            Outcome::Fixed => String::new(),
        };
        self.steps.push(format!("{}{shown}", world.name(&action)));
        let next = world.apply(&self.state, &action, &o);
        if let Outcome::Cut(_, swap) = o {
            self.swap += swap;
        }
        if let Action::Hone(..) = &action {
            let mean: f64 = (world.outcomes(&self.state, &action).iter())
                .map(|(p, o)| p * world.worth(&world.apply(&self.state, &action, o)))
                .sum();
            self.hone_swap += mean - world.worth(&next);
        }
        self.state = next;
    }

    fn end(self, world: &World) -> (f64, f64, f64, f64, Vec<String>) {
        let s = &self.state;
        (
            world.pct(s),
            world.gold(s),
            self.swap,
            self.hone_swap,
            self.steps,
        )
    }
}

/// One play from `from`: step s of play `index` draws its luck from (seed, index, s's identity).
/// Returns (%CP, gold, replaced score - realized score for cuts, then for honing, steps taken).
pub fn play(
    world: &World,
    policy: &dyn Policy,
    from: &State,
    seed: u64,
    index: u64,
) -> (f64, f64, f64, f64, Vec<String>) {
    let mut run = Run::new(from);
    while run.live {
        run.step(world, policy, mix_hash(seed, index));
    }
    run.end(world)
}

pub struct Sampled {
    /// per play (%CP, gold)
    pub plays: Vec<(f64, f64)>,
    /// per play, replaced score - realized score, for cuts and for honing
    pub swaps: Vec<f64>,
    pub hone_swaps: Vec<f64>,
    pub steps: Vec<Vec<String>>,
}

impl Sampled {
    /// realized: %CP - gold / G
    pub fn scores(&self, g: f64) -> Vec<f64> {
        self.plays.iter().map(|&(c, gold)| c - gold / g).collect()
    }

    /// expectation-replaced for every cut, and for every upgrade if `honing`
    pub fn replaced(&self, g: f64, honing: bool) -> Vec<f64> {
        let h = if honing { 1.0 } else { 0.0 };
        let s = self.scores(g);
        (0..s.len())
            .map(|i| s[i] + self.swaps[i] + h * self.hone_swaps[i])
            .collect()
    }
}

/// `n` plays from `from`, in parallel and in step: the distinct states reached are decided together
/// before every step, so no state is decided twice
pub fn sampled(world: &World, policy: &dyn Policy, from: &State, n: usize, seed: u64) -> Sampled {
    let mut runs: Vec<Run> = (0..n).map(|_| Run::new(from)).collect();
    while runs.iter().any(|r| r.live) {
        let mut seen = AHashSet::new();
        let states: Vec<State> = runs
            .iter()
            .filter(|r| r.live && seen.insert(r.state.key()))
            .map(|r| r.state.clone())
            .collect();
        policy.prepare(world, &states);
        runs.par_iter_mut()
            .enumerate()
            .with_max_len(8)
            .filter(|(_, r)| r.live)
            .for_each(|(i, r)| r.step(world, policy, mix_hash(seed, i as u64)));
    }
    let mut out = Sampled {
        plays: Vec::with_capacity(n),
        swaps: Vec::with_capacity(n),
        hone_swaps: Vec::with_capacity(n),
        steps: Vec::with_capacity(n),
    };
    for (pct, gold, swap, hone_swap, steps) in runs.into_iter().map(|r| r.end(world)) {
        out.plays.push((pct, gold));
        out.swaps.push(swap);
        out.hone_swaps.push(hone_swap);
        out.steps.push(steps);
    }
    out
}

/// f over items, results in order, handed to the threads one at a time
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    items.par_iter().with_max_len(1).map(&f).collect()
}

/// (mean, standard error)
pub fn mean_se(xs: &[f64]) -> (f64, f64) {
    let n = xs.len() as f64;
    let mean = xs.iter().sum::<f64>() / n;
    let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, (var / n).sqrt())
}
