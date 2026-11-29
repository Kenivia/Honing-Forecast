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

pub fn descend<R: Rng>(rng: &mut R, descents: u32) -> Run {
    let mut run = Run::default();
    let (mut left, mut rocket) = (descents, false);
    while left > 0 && run.floor < BOTTOM {
        let least = if rocket { 16 } else { 1 };
        rocket = false;
        run.floor = (run.floor + rng.random_range(least..=20)).min(BOTTOM);
        left -= 1;
        // an altar stands on every 11th floor
        if run.floor % 11 != 0 || run.floor >= BOTTOM {
            continue;
        }
        let open = EFFECTS.map(|(effect, weight, most)| {
            if run.effects[effect as usize] < most {
                weight
            } else {
                0
            }
        });
        let mut at = rng.random_range(0..open.iter().sum::<u32>());
        let index = open
            .iter()
            .position(|&weight| {
                let here = at < weight;
                at = at.saturating_sub(weight);
                here
            })
            .unwrap();
        run.effects[index] += 1;
        match EFFECTS[index].0 {
            Effect::Descent => left += 1,
            Effect::Rocket => rocket = true,
            Effect::Chest | Effect::Wealth => {}
        }
    }
    run
}

/// One take of a main reward, as it is and as a Wealth chest.
#[derive(Clone)]
pub struct Take {
    pub plain: Bag,
    pub wealth: Bag,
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
                    let take = Take { plain, wealth };
                    match mains.last_mut() {
                        Some(last) if last.name == name => last.takes.push(take),
                        _ => mains.push(Main {
                            name,
                            takes: vec![take],
                        }),
                    }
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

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
