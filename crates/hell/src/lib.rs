//! Paradise Hell by the game's rules: the descent, its altars, and the reward chests offered at
//! the end. The 10th floor gamble is never taken. See `AI notes/Forecasting/Paradise Hell.md`.

use rand::Rng;
use rand::seq::index::sample;
use serde::Deserialize;
use std::collections::BTreeMap;

pub type Bag = BTreeMap<String, f64>;

/// descents of a rare key
pub const RARE: u32 = 5;
const CHESTS: usize = 3;
const BOTTOM: u32 = 100;
/// altar effects by weight and how many times each can be held
const EFFECTS: [(Effect, u32, u32); 4] = [
    (Effect::Descent, 20, 1),
    (Effect::Chest, 40, 1),
    (Effect::Wealth, 20, 2),
    (Effect::Rocket, 20, 1),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Effect {
    Descent,
    Chest,
    Wealth,
    Rocket,
}

/// How a run ended.
#[derive(Clone, Copy, Default, Debug)]
pub struct Run {
    pub floor: u32,
    /// times each effect was got, in `Effect` order
    pub effects: [u32; 4],
    /// streak bonuses (season 4): one for every roll that is the 3rd or later same roll in a row
    pub streaks: u32,
}

impl Run {
    /// reward level, 0 (base) to 10
    pub fn level(&self) -> usize {
        (self.floor / 10) as usize
    }

    pub fn chests(&self) -> usize {
        CHESTS + self.effects[Effect::Chest as usize] as usize
    }

    pub fn wealth_chests(&self) -> usize {
        self.effects[Effect::Wealth as usize] as usize
    }
}

/// character-bound gold of each streak bonus
pub const STREAK_GOLD: f64 = 30000.0;

/// A run part way down: the run so far, descents left, next descent at least 16, last roll and its streak.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct State {
    floor: u32,
    effects: [u32; 4],
    streaks: u32,
    left: u32,
    rocket: bool,
    last: u32,
    streak: u32,
}

impl State {
    fn done(&self) -> bool {
        self.left == 0 || self.floor >= BOTTOM
    }

    /// after rolling `roll`, before any altar
    fn rolled(&self, roll: u32) -> State {
        let streak = if roll == self.last {
            self.streak + 1
        } else {
            1
        };
        State {
            floor: (self.floor + roll).min(BOTTOM),
            left: self.left - 1,
            rocket: false,
            last: roll,
            streak,
            streaks: self.streaks + (streak >= 3) as u32,
            ..*self
        }
    }

    /// the altar's effect weights here (all 0 if there is no altar or every effect is used up)
    fn altar(&self) -> [u32; 4] {
        // an altar stands on every 11th floor
        if self.floor % 11 != 0 || self.floor >= BOTTOM {
            return [0; 4];
        }
        EFFECTS.map(|(effect, weight, most)| {
            if self.effects[effect as usize] < most {
                weight
            } else {
                0
            }
        })
    }

    fn with(&self, index: usize) -> State {
        let mut next = *self;
        next.effects[index] += 1;
        match EFFECTS[index].0 {
            Effect::Descent => next.left += 1,
            Effect::Rocket => next.rocket = true,
            Effect::Chest | Effect::Wealth => {}
        }
        next
    }

    fn run(&self) -> Run {
        Run {
            floor: self.floor,
            effects: self.effects,
            streaks: self.streaks,
        }
    }
}

pub fn descend<R: Rng>(rng: &mut R, descents: u32) -> Run {
    let mut state = State {
        left: descents,
        ..State::default()
    };
    while !state.done() {
        let least = if state.rocket { 16 } else { 1 };
        state = state.rolled(rng.random_range(least..=20));
        let open = state.altar();
        let total: u32 = open.iter().sum();
        if total == 0 {
            continue;
        }
        let mut at = rng.random_range(0..total);
        let index = open
            .iter()
            .position(|&weight| {
                let here = at < weight;
                at = at.saturating_sub(weight);
                here
            })
            .unwrap();
        state = state.with(index);
    }
    state.run()
}

/// Exact distribution of how a run ends: every (floor, effects, streaks) with its probability.
pub fn ends(descents: u32) -> Vec<(Run, f64)> {
    let mut frontier = BTreeMap::from([(
        State {
            left: descents,
            ..State::default()
        },
        1.0,
    )]);
    let mut done: BTreeMap<(u32, [u32; 4], u32), f64> = BTreeMap::new();
    while !frontier.is_empty() {
        let mut next: BTreeMap<State, f64> = BTreeMap::new();
        for (state, p) in frontier {
            if state.done() {
                *done
                    .entry((state.floor, state.effects, state.streaks))
                    .or_default() += p;
                continue;
            }
            let least = if state.rocket { 16 } else { 1 };
            let q = p / (21 - least) as f64;
            for roll in least..=20 {
                let rolled = state.rolled(roll);
                let open = rolled.altar();
                let total: u32 = open.iter().sum();
                if total == 0 {
                    *next.entry(rolled).or_default() += q;
                    continue;
                }
                for (index, &weight) in open.iter().enumerate().filter(|(_, w)| **w > 0) {
                    *next.entry(rolled.with(index)).or_default() +=
                        q * weight as f64 / total as f64;
                }
            }
        }
        frontier = next;
    }
    done.into_iter()
        .map(|((floor, effects, streaks), p)| {
            (
                Run {
                    floor,
                    effects,
                    streaks,
                },
                p,
            )
        })
        .collect()
}

/// every k-subset of 0..n, in order
fn subsets(n: usize, k: usize) -> Vec<Vec<usize>> {
    if k == 0 {
        return vec![vec![]];
    }
    (k - 1..n)
        .flat_map(|last| {
            subsets(last, k - 1).into_iter().map(move |mut s| {
                s.push(last);
                s
            })
        })
        .collect()
}

/// the bag of highest worth, with its worth
fn best<'a, W: PartialOrd + Copy>(
    takes: impl Iterator<Item = (&'a Bag, &'a Bag)>,
    worth: &impl Fn(&Bag, &Bag) -> W,
) -> (W, &'a Bag) {
    takes
        .map(|(main, bag)| (worth(main, bag), bag))
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .unwrap()
}

/// One take of a main reward, as it is and as a Wealth chest.
#[derive(Clone)]
pub struct Take {
    pub plain: Bag,
    pub wealth: Bag,
    /// what this take adds to the level's base bag (all a level's rewards share it)
    pub main: Bag,
}

/// A main reward, with what can be chosen inside it.
#[derive(Clone)]
pub struct Main {
    pub name: String,
    pub takes: Vec<Take>,
}

/// The main rewards of every level at one item level.
pub struct Rewards {
    pub levels: Vec<Vec<Main>>,
}

#[derive(Deserialize)]
struct Choice {
    group: String,
    title: String,
    item_level: u32,
    names: Vec<String>,
    options: Vec<Bag>,
    wealth: Option<Vec<Bag>>,
}

impl Rewards {
    pub fn new(item_level: u32) -> Rewards {
        let all: Vec<Choice> =
            serde_json::from_str(include_str!("../../../frontend/Data/paradise.json")).unwrap();
        let levels = all
            .into_iter()
            .filter(|c| c.group == "Paradise: Destiny" && c.item_level == item_level)
            .enumerate()
            .map(|(index, choice)| {
                let want = if index == 0 {
                    "Base".to_string()
                } else {
                    format!("Level {index}")
                };
                assert_eq!(choice.title, want);
                let wealth = choice.wealth.unwrap();
                let mut mains: Vec<Main> = Vec::new();
                for ((name, plain), wealth) in
                    choice.names.into_iter().zip(choice.options).zip(wealth)
                {
                    // "chest: pick" rows are one main reward
                    let name = name.split(':').next().unwrap().to_string();
                    let take = Take {
                        plain,
                        wealth,
                        main: Bag::new(),
                    };
                    match mains.last_mut() {
                        Some(last) if last.name == name => last.takes.push(take),
                        _ => mains.push(Main {
                            name,
                            takes: vec![take],
                        }),
                    }
                }
                let plains: Vec<Bag> = mains
                    .iter()
                    .flat_map(|m| &m.takes)
                    .map(|t| t.plain.clone())
                    .collect();
                let base = |label: &String| {
                    plains
                        .iter()
                        .map(|b| b.get(label).copied().unwrap_or(0.0))
                        .fold(f64::MAX, f64::min)
                };
                for take in mains.iter_mut().flat_map(|m| &mut m.takes) {
                    take.main = take
                        .plain
                        .iter()
                        .map(|(l, u)| (l.clone(), u - base(l)))
                        .filter(|(_, u)| *u > 0.0)
                        .collect();
                }
                mains
            })
            .collect::<Vec<_>>();
        assert_eq!(levels.len(), 11);
        Rewards { levels }
    }

    /// The chests a run ends with: each what it can give.
    pub fn offer<R: Rng>(&self, rng: &mut R, run: &Run) -> Vec<Vec<Bag>> {
        let mains = &self.levels[run.level()];
        let picked = sample(rng, mains.len(), run.chests()).into_vec();
        let wealthy = sample(rng, picked.len(), run.wealth_chests()).into_vec();
        picked
            .iter()
            .enumerate()
            .map(|(chest, &main)| {
                mains[main]
                    .takes
                    .iter()
                    .map(|take| {
                        if wealthy.contains(&chest) {
                            take.wealth.clone()
                        } else {
                            take.plain.clone()
                        }
                    })
                    .collect()
            })
            .collect()
    }

    /// Exact expected bag picked over `ends` (from `ends`), taking the offered bag of highest `worth(main, bag)`.
    pub fn expected_pick<W: PartialOrd + Copy>(
        &self,
        ends: &[(Run, f64)],
        worth: impl Fn(&Bag, &Bag) -> W,
    ) -> Bag {
        let mut groups: BTreeMap<(usize, usize, usize), f64> = BTreeMap::new();
        for (run, p) in ends {
            *groups
                .entry((run.level(), run.chests(), run.wealth_chests()))
                .or_default() += p;
        }
        let mut mean = Bag::new();
        for ((level, chests, wealth), p) in groups {
            // each main reward's best take, plain and as a Wealth chest
            let mains: Vec<_> = self.levels[level]
                .iter()
                .map(|main| {
                    let plain = best(main.takes.iter().map(|t| (&t.main, &t.plain)), &worth);
                    let rich = best(main.takes.iter().map(|t| (&t.main, &t.wealth)), &worth);
                    [plain, rich]
                })
                .collect();
            let offers = subsets(mains.len(), chests);
            let placements = subsets(chests, wealth);
            let each = p / (offers.len() * placements.len()) as f64;
            for offer in &offers {
                for rich in &placements {
                    let pick = offer
                        .iter()
                        .enumerate()
                        .map(|(chest, &main)| mains[main][rich.contains(&chest) as usize])
                        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
                        .unwrap()
                        .1;
                    for (label, units) in pick {
                        *mean.entry(label.clone()).or_default() += units * each;
                    }
                }
            }
        }
        mean
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use std::collections::HashMap;

    /// reward level odds in percent from a community simulation of a million runs
    /// (r/lostarkgame 1m358mx, the same figures as inven 4821/108685)
    const COMMUNITY: [(u32, [f64; 11]); 3] = [
        (
            5,
            [
                0.0, 0.33, 2.97, 11.21, 23.08, 28.37, 21.44, 9.78, 2.46, 0.33, 0.03,
            ],
        ),
        (
            6,
            [
                0.0, 0.04, 0.60, 3.56, 11.10, 21.13, 26.14, 21.37, 11.42, 3.78, 0.86,
            ],
        ),
        (
            7,
            [
                0.0, 0.0, 0.10, 0.88, 3.96, 10.82, 19.65, 24.31, 21.02, 12.56, 6.70,
            ],
        ),
    ];

    #[test]
    fn matches_the_community_simulation() {
        let runs = 2_000_000;
        let mut rng = StdRng::seed_from_u64(1);
        for (descents, want) in COMMUNITY {
            let mut levels = [0.0; 11];
            let (mut floor, mut any, mut got) = (0.0, 0.0, [0.0; 4]);
            for _ in 0..runs {
                let run = descend(&mut rng, descents);
                levels[run.level()] += 100.0 / runs as f64;
                floor += run.floor as f64 / runs as f64;
                any += if run.effects.iter().sum::<u32>() > 0 {
                    100.0 / runs as f64
                } else {
                    0.0
                };
                for (total, &count) in got.iter_mut().zip(&run.effects) {
                    *total += if count > 0 { 100.0 / runs as f64 } else { 0.0 };
                }
            }
            println!("{descents} descents: mean floor {floor:.2}, any altar {any:.2}%");
            println!("  got descent / chest / wealth / rocket: {got:.2?}");
            println!("  levels {levels:.2?}");
            println!("  theirs {want:.2?}");
            for (level, (ours, theirs)) in levels.iter().zip(want).enumerate() {
                assert!((ours - theirs).abs() < 0.2, "level {level}");
            }
        }
    }

    #[test]
    fn exact_matches_the_community_simulation() {
        for (descents, want) in COMMUNITY {
            let ends = ends(descents);
            let mut levels = [0.0; 11];
            for (run, p) in &ends {
                levels[run.level()] += 100.0 * p;
            }
            println!("{descents} descents exact {levels:.2?}");
            assert!((levels.iter().sum::<f64>() - 100.0).abs() < 1e-9);
            for (level, (ours, theirs)) in levels.iter().zip(want).enumerate() {
                assert!((ours - theirs).abs() < 0.2, "level {level}");
            }
        }
    }

    #[test]
    fn exact_pick_matches_sampling() {
        let rewards = Rewards::new(1750);
        // fusion first, then the most units
        let worth = |main: &Bag, bag: &Bag| {
            let fusion = main.keys().any(|label| label.contains("Fusion"));
            (fusion, bag.values().sum::<f64>())
        };
        let ends = ends(RARE);
        let exact = rewards.expected_pick(&ends, worth);
        let mut mains = HashMap::new();
        for (level, takes) in rewards.levels.iter().enumerate() {
            for take in takes.iter().flat_map(|m| &m.takes) {
                mains.insert((level, format!("{:?}", take.plain)), take.main.clone());
                mains.insert((level, format!("{:?}", take.wealth)), take.main.clone());
            }
        }
        let (runs, mut sampled, mut streaks) = (1_000_000, Bag::new(), 0.0);
        let mut rng = StdRng::seed_from_u64(3);
        for _ in 0..runs {
            let run = descend(&mut rng, RARE);
            streaks += run.streaks as f64 / runs as f64;
            let main = |bag: &Bag| &mains[&(run.level(), format!("{bag:?}"))];
            let offered = rewards.offer(&mut rng, &run);
            let pick = offered
                .iter()
                .flatten()
                .max_by(|a, b| worth(main(a), a).partial_cmp(&worth(main(b), b)).unwrap())
                .unwrap();
            for (label, units) in pick {
                *sampled.entry(label.clone()).or_default() += units / runs as f64;
            }
        }
        for (label, units) in &exact {
            let got = sampled.get(label).copied().unwrap_or(0.0);
            println!("{label}: exact {units:.3}, sampled {got:.3}");
            assert!((got - units).abs() <= 0.02 * units, "{label}");
        }
        let exact_streaks: f64 = ends.iter().map(|(run, p)| run.streaks as f64 * p).sum();
        println!("streak bonuses a key: exact {exact_streaks:.5}, sampled {streaks:.5}");
        assert!((exact_streaks - streaks).abs() < 0.03 * exact_streaks);
    }

    #[test]
    fn offers_are_distinct_chests() {
        let rewards = Rewards::new(1750);
        let mut rng = StdRng::seed_from_u64(2);
        for _ in 0..1000 {
            let run = descend(&mut rng, RARE);
            assert_eq!(rewards.offer(&mut rng, &run).len(), run.chests());
        }
        for mains in &rewards.levels {
            assert!(mains.len() >= 4);
        }
    }
}
