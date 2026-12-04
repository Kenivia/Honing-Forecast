//! Expected bag of one rare hell key per query: stdin {"draws", "queries": [{"item_level", "prices": {label: unit}}]},
//! stdout [{label: units}]. Each run takes a special honing pick if offered, else the bag worth most at the prices.

use hf_hell::{Bag, RARE, Rewards, descend};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::Read;

#[derive(Deserialize)]
struct Query {
    item_level: u32,
    prices: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
struct Input {
    draws: usize,
    queries: Vec<Query>,
}

fn main() {
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw).unwrap();
    let input: Input = serde_json::from_str(&raw).unwrap();
    let out: Vec<Bag> = input
        .queries
        .par_iter()
        .map(|query| {
            let rewards = Rewards::new(query.item_level);
            let worth = |bag: &Bag| {
                let special = bag.keys().any(|label| label.contains("Special Leap"));
                let gold: f64 = bag
                    .iter()
                    .map(|(label, units)| units * query.prices.get(label).copied().unwrap_or(0.0))
                    .sum();
                (special, gold)
            };
            let mut rng = StdRng::seed_from_u64(query.item_level as u64);
            let mut mean = Bag::new();
            for _ in 0..input.draws {
                let run = descend(&mut rng, RARE);
                let offered = rewards.offer(&mut rng, &run);
                let pick = offered
                    .iter()
                    .flatten()
                    .max_by(|a, b| worth(a).partial_cmp(&worth(b)).unwrap())
                    .unwrap();
                for (label, units) in pick {
                    *mean.entry(label.clone()).or_default() += units / input.draws as f64;
                }
            }
            mean
        })
        .collect();
    println!("{}", serde_json::to_string(&out).unwrap());
}
