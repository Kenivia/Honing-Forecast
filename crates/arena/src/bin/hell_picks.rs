//! Exact expected bag of one hell key per query: stdin {"queries": [{"item_level", "streaks", "descents"?}]} (descents
//! 5 rare, the default; 6 epic, 7 legendary), stdout [{label: units}]. Each run picks the chest whose own reward ranks first in `ORDER`; `streaks` adds the season 4
//! streak gold.

use hf_hell::{Bag, RARE, Rewards, STREAK_GOLD, ends};
use rayon::prelude::*;
use serde::Deserialize;
use std::io::Read;

#[derive(Deserialize)]
struct Query {
    item_level: u32,
    streaks: bool,
    #[serde(default = "rare")]
    descents: u32,
}

fn rare() -> u32 {
    RARE
}

#[derive(Deserialize)]
struct Input {
    queries: Vec<Query>,
}

/// chest types by preference (the user, 2026-12-05); every other chest gives nothing of its own and ranks last
const ORDER: [&[&str]; 8] = [
    &["Special Leap", "Serca Special Leap"],
    &["Fusion", "Serca Fusion"],
    &["Lava's Breath", "Glacier's Breath"],
    &["Gold"],
    &["Red", "Serca Red"],
    &["Blue", "Serca Blue"],
    &["Leaps", "Serca Leaps"],
    &["Shards"],
];

fn main() {
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw).unwrap();
    let input: Input = serde_json::from_str(&raw).unwrap();
    let all: std::collections::HashMap<u32, Vec<_>> = input
        .queries
        .iter()
        .map(|q| (q.descents, ends(q.descents)))
        .collect();
    let out: Vec<Bag> = input
        .queries
        .par_iter()
        .map(|query| {
            let ends = &all[&query.descents];
            let streaks: f64 = ends.iter().map(|(run, p)| run.streaks as f64 * p).sum();
            let mut bag =
                Rewards::new(query.item_level).expected_pick(ends, |main: &Bag, _: &Bag| {
                    let first = ORDER
                        .iter()
                        .position(|labels| labels.iter().any(|l| main.contains_key(*l)));
                    first.map_or(0, |i| ORDER.len() - i)
                });
            if query.streaks {
                *bag.entry("Gold".to_string()).or_default() += streaks * STREAK_GOLD;
            }
            bag
        })
        .collect();
    println!("{}", serde_json::to_string(&out).unwrap());
}
