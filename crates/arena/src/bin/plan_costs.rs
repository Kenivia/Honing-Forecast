//! Expected materials of single upgrades for the market model (`AI notes/Forecasting/Market model.md`).
//! stdin: {"tier": 0 | 1, "prices": {label: gold per unit}, "double_balls": bool, "scrolls": bool,
//!         "upgrades": [{"piece": "armor" | "weapon" | "vambrace", "level": n, "advanced": bool}]}
//! Normal `level` is the target (+n); advanced `level` is the block (0 = 1-10 .. 3 = 31-40).
//! stdout: {"labels": [...], "use": [[expected units per label] per upgrade]}
//! Nothing owned; normal plans by the `simple` rule at these prices; advanced "full on grace"
//! (juice, and scroll when `scrolls`, on every grace tap). A label without a price is never bought.
use hf_core::advanced_honing::utils::tuple_to_index;
use hf_core::honing_utils::materials::{BandValue, NUM_BASE_MATS, OneMaterial, ValuationPlan};
use hf_core::honing_utils::state_bundle::StateBundle;
use hf_core::optimizer::lab::simple;
use hf_core::parser::OneUpgradeInput;
use hf_core::payload::Payload;
use hf_core::probe::Probe;
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use serde::Deserialize;
use smallvec::smallvec;
use std::collections::HashMap;

const T4: &[&str] = &[
    "Red",
    "Blue",
    "Leaps",
    "Shards",
    "Fusion",
    "Gold",
    "Silver",
    "Glacier's Breath",
    "Lava's Breath",
    "11-14 Armor",
    "11-14 Weapon",
    "15-18 Armor",
    "15-18 Weapon",
    "19-20 Armor",
    "19-20 Weapon",
    "Scroll 1 Armor",
    "Scroll 1 Weapon",
    "Scroll 2 Armor",
    "Scroll 2 Weapon",
    "Scroll 3 Armor",
    "Scroll 3 Weapon",
    "Scroll 4 Armor",
    "Scroll 4 Weapon",
    "Enhanced 19-20 Armor",
    "Enhanced 19-20 Weapon",
];
const SERCA: &[&str] = &[
    "Serca Red",
    "Serca Blue",
    "Serca Leaps",
    "Shards",
    "Serca Fusion",
    "Gold",
    "Silver",
    "Glacier's Breath",
    "Lava's Breath",
    "12-15 Armor",
    "12-15 Weapon",
    "16-19 Armor",
    "16-19 Weapon",
];
const UNBOUGHT: f64 = 1e9;

#[derive(Deserialize)]
struct Input {
    tier: usize,
    prices: HashMap<String, f64>,
    double_balls: bool,
    scrolls: bool,
    upgrades: Vec<Wanted>,
}

#[derive(Deserialize)]
struct Wanted {
    piece: String,
    level: usize,
    advanced: bool,
}

fn expected(input: &Input, labels: &[&str], wanted: &Wanted) -> Vec<f64> {
    let materials = labels
        .iter()
        .enumerate()
        .map(|(row, label)| {
            let price = match input.prices.get(*label) {
                Some(&p) => p,
                None if row >= NUM_BASE_MATS => UNBOUGHT,
                None => panic!("no price for {label}"),
            };
            let owned = OneMaterial {
                bound: 0.0,
                roster: 0.0,
                tradable: 0.0,
                taxed_price: price,
                market_price: price,
            };
            (label.to_string(), owned)
        })
        .collect();
    let piece_index = match wanted.piece.as_str() {
        "armor" => 0,
        "weapon" => 5,
        "vambrace" => 6,
        other => panic!("piece {other}"),
    };
    let full = tuple_to_index((255, 0));
    let upgrade = OneUpgradeInput {
        piece_index,
        upgrade_index: if wanted.advanced {
            wanted.level
        } else {
            wanted.level - 1
        },
        is_normal_honing: !wanted.advanced,
        starting_artisan: Some(0.0),
        starting_num_taps: Some(0),
        state: wanted.advanced.then(|| {
            vec![
                smallvec![full],
                smallvec![if input.scrolls { full } else { 0 }],
            ]
        }),
        unlocked: false,
        adv_progress: wanted.advanced.then_some((0, 0, false, false)),
        double_balls: input.double_balls,
    };
    let payload = Payload {
        material_labels: labels.iter().map(|l| l.to_string()).collect(),
        materials,
        plans: vec![ValuationPlan([BandValue::Worthless; 3])],
        optimizer_plan: 0,
        upgrade_info: vec![upgrade],
        special_budget: 0,
        special_state: None,
        chests: Default::default(),
        chest_states: None,
        special_label: String::new(),
        tier: input.tier,
        express_event: false,
        min_resolution: 1,
        num_threads: 1,
        metric_type: 1,
        adv_cache: None,
        dist_plan: None,
        quick: false,
        maxroll: Default::default(),
    };
    let mut probe = Probe::default();
    let bundle = StateBundle::from_payload(payload);
    let mut best = simple::solve(&mut StdRng::seed_from_u64(0), bundle, None, &mut probe).best;
    best.ui_average_gold_metric(&mut probe).1
}

fn main() {
    let input: Input = serde_json::from_reader(std::io::stdin()).unwrap();
    let labels = if input.tier == 0 { T4 } else { SERCA };
    let used: Vec<Vec<f64>> = input
        .upgrades
        .par_iter()
        .map(|w| expected(&input, labels, w))
        .collect();
    println!("{}", serde_json::json!({"labels": labels, "use": used}));
}
