//! Ways to play the game (`game.rs`): simple ones, bad on purpose, to test that the score is right for any and to
//! compare the planner with; and the planner itself, done again act by act.
use crate::astrogems::run::Rule;
use crate::astrogems::ways::start_of;
use crate::game::{Act, Game, Paid};
use crate::gate::PIECES;
use crate::honing::Upgrade;
use crate::infusion::SETS;
use crate::luck::Luck;
use rand::rngs::StdRng;
use rand::seq::IndexedRandom;
use rand::{Rng, SeedableRng};

pub trait Policy {
    /// what to do now; none gives up
    fn act(&mut self, game: &Game) -> Option<Act>;
}

/// acts after which a play has failed: over 100M gold if they are infusions, where the planner takes some hundred acts
pub const MOST: usize = 20_000;

/// Plays from the start until the target is reached or the policy gives up.
pub fn play(game: &mut Game, policy: &mut dyn Policy, luck: Luck) -> Paid {
    game.again(luck);
    let mut acts = 0;
    while acts < MOST && !game.reached() && !game.over() {
        let Some(act) = policy.act(game) else { break };
        game.act(act);
        acts += 1;
    }
    game.paid(acts)
}

/// Hones the piece whose next level is cheapest on average, to its end, never with juice; then buys.
pub struct Cheapest;

impl Policy for Cheapest {
    fn act(&mut self, g: &Game) -> Option<Act> {
        let cost = |i: &usize| {
            let up = g.upgrade(*i);
            mean(&up, 0, g)
        };
        let open = (0..8).filter(|i| g.state.levels[*i] < 25);
        let begun = open.clone().find(|i| g.state.artisan[*i] > 0);
        let next = begun.or(open.min_by(|a, b| cost(a).total_cmp(&cost(b))));
        next.map(|i| Act::Tap(i, 0)).or(best_sold(g))
    }
}

/// Mean gold of a level from its start with the same juice on every tap and everything bought.
pub fn mean(up: &Upgrade, juice: usize, g: &Game) -> f64 {
    let step = up.step(&up.plan(0, |_| juice));
    step.cost(&g.market.materials)
}

/// the skill gem or book with the most CP for its gold
fn best_sold(g: &Game) -> Option<Act> {
    let all = g.sold().into_iter().map(|x| (g.gain(x.2) / x.1, x.0));
    all.max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
}

/// One piece to 25 before the next, all the juice on every tap; then buys.
pub struct OnePiece;

impl Policy for OnePiece {
    fn act(&mut self, g: &Game) -> Option<Act> {
        let next = (0..PIECES.len()).find(|i| g.state.levels[*i] < 25);
        next.map(|i| Act::Tap(i, g.upgrade(i).juice))
            .or(best_sold(g))
    }
}

/// Infuses every slot to a phase whatever it costs, saving what is better, then hones the cheapest.
pub struct Chaser(pub usize);

impl Policy for Chaser {
    fn act(&mut self, g: &Game) -> Option<Act> {
        for k in 0..8 {
            if g.rolled(k).is_some_and(|x| x > 0.0) {
                return Some(Act::Save(k));
            }
            if g.state.slots[k].phase < self.0 {
                return Some(Act::Infuse(k));
            }
        }
        Cheapest.act(g)
    }
}

/// Whatever gives most CP for its gold by itself, as if nothing were owned and nothing came after it.
#[derive(Default)]
pub struct Greedy {
    /// by slot, phase and saved lines: the % CP an infusion adds on average
    known: Vec<(usize, [crate::parts::Line; 3], f64)>,
}

impl Policy for Greedy {
    fn act(&mut self, g: &Game) -> Option<Act> {
        let need = g.need();
        let mut best = (0.0, None);
        let mut look = |gain: f64, gold: f64, act: Act| {
            let by = gain.min(need) / gold;
            if by > best.0 {
                best = (by, Some(act));
            }
        };
        for i in (0..8).filter(|i| g.state.levels[*i] < 25) {
            let (gold, juice) = g.finish(i);
            look(g.gain(g.upgrade(i).part), gold, Act::Tap(i, juice));
        }
        for (act, gold, part) in g.sold() {
            look(g.gain(part), gold, act);
        }
        self.known.resize(8, (0, SETS.lines[0], 0.0));
        for k in 0..8 {
            if g.rolled(k).is_some_and(|x| x > 0.0) {
                return Some(Act::Save(k));
            }
            // hardly moved by what the rest of the character does
            let s = g.state.slots[k];
            if (self.known[k].0, self.known[k].1) != (s.phase, s.saved) {
                let worth = g.worth(k, s.phase);
                let more = worth.iter().zip(&SETS.prob).map(|(w, p)| w.max(0.0) * p);
                self.known[k] = (s.phase, s.saved, more.sum());
            }
            look(self.known[k].2, g.infusion_gold(k), Act::Infuse(k));
            for grade in 1..=6 {
                if let Some((gold, gain)) = g.scroll(k, grade) {
                    look(gain, gold.max(1.0), Act::Scroll(k, grade));
                }
            }
        }
        best.1
    }
}

/// Astrogems first, for as long as 1% CP by them costs less than this: owned ones, each time the one that brings most, then
/// bought ones as the planner buys them, by the buyer's rule (`Buyer::choose`). Then another policy.
pub struct Gems<P> {
    pub price: f64,
    pub then: P,
    /// by how often the grid had changed, and owned ones left, what is best
    known: Option<((usize, usize), Option<Act>)>,
}

impl<P> Gems<P> {
    pub fn new(price: f64, then: P) -> Gems<P> {
        let known = None;
        Gems { price, then, known }
    }

    fn best(&self, g: &Game) -> Option<Act> {
        let (buyer, held) = g.gems()?;
        // what counts for something later is kept
        let spares = buyer.rule != Rule::Now;
        let next = buyer.choose(held, self.price, f64::INFINITY);
        let mut best = (0.0, None);
        for (i, c) in g.state.owned.uncut.iter().enumerate() {
            let start = start_of(c.effects);
            let worth = next.as_ref().map_or(&held.gains, |n| &n.0);
            for (k, w) in buyer.book.of(c.base, c.rarity) {
                let net = self.price * w.mean(start, &worth[c.side][c.base]) - w.gold[start];
                if net > best.0 {
                    best = (net, Some(Act::Cut(i, k, spares)));
                }
            }
        }
        best.1.or_else(|| {
            let buy = next?.1;
            (buy.price < self.price).then_some(Act::Buy(buy.side, buy.way, spares))
        })
    }
}

impl<P: Policy> Policy for Gems<P> {
    fn act(&mut self, g: &Game) -> Option<Act> {
        let now = (g.state.changed, g.state.owned.uncut.len());
        if self.known.is_none_or(|k| k.0 != now) {
            self.known = Some((now, self.best(g)));
        }
        self.known.unwrap().1.or_else(|| self.then.act(g))
    }
}

/// Another policy that does anything at all instead, so often. With 1 it is random.
pub struct Mistaken<P> {
    pub of: P,
    pub rate: f64,
    pub rng: StdRng,
}

impl<P: Policy> Mistaken<P> {
    pub fn new(of: P, rate: f64, seed: u64) -> Mistaken<P> {
        let rng = StdRng::seed_from_u64(seed);
        Mistaken { of, rate, rng }
    }
}

impl<P: Policy> Policy for Mistaken<P> {
    fn act(&mut self, g: &Game) -> Option<Act> {
        if self.rng.random::<f64>() < self.rate {
            return g.options().choose(&mut self.rng).copied();
        }
        self.of.act(g)
    }
}

/// what was done before, again
pub struct Again<'a>(pub std::slice::Iter<'a, Act>);

impl Policy for Again<'_> {
    fn act(&mut self, _: &Game) -> Option<Act> {
        self.0.next().copied()
    }
}

/// The simple policies by name, each with a seed for its own chance.
pub const SIMPLE: [&str; 8] = [
    "cheapest",
    "one piece",
    "chaser",
    "greedy",
    "greedy 5%",
    "greedy 20%",
    "greedy 50%",
    "random",
];

pub fn simple(name: &str, seed: u64) -> Box<dyn Policy> {
    let mistaken = |rate| Box::new(Mistaken::new(Greedy::default(), rate, seed));
    match name {
        "cheapest" => Box::new(Cheapest),
        "one piece" => Box::new(OnePiece),
        "chaser" => Box::new(Chaser(5)),
        "greedy" => Box::new(Greedy::default()),
        "greedy 5%" => mistaken(0.05),
        "greedy 20%" => mistaken(0.2),
        "greedy 50%" => mistaken(0.5),
        "random" => mistaken(1.0),
        _ => panic!("no policy {name}"),
    }
}
