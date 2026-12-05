//! Inputs, and per week pools of sampled outcomes: one per path upgrade on a single piece, and one per whole path step.
//! Plans by the `simple` rule at that week's prices, nothing owned, advanced full on grace (as `hf-arena`'s `plan_costs`).
use hf_core::advanced_honing::utils::tuple_to_index;
use hf_core::honing_utils::materials::{BandValue, NUM_BASE_MATS, OneMaterial, ValuationPlan};
use hf_core::honing_utils::state_bundle::StateBundle;
use hf_core::honing_utils::used::{adv_used, normal_used};
use hf_core::optimizer::lab::simple;
use hf_core::parser::OneUpgradeInput;
use hf_core::payload::Payload;
use hf_core::probe::Probe;
use rand::distr::Distribution;
use rand::distr::weighted::WeightedIndex;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use serde::Deserialize;
use smallvec::smallvec;
use std::collections::HashMap;

pub const T4: &[&str] = &[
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
pub const SERCA: &[&str] = &[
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
/// what each tier's red, blue and leaps are called
pub const STARTING: [[&str; 3]; 2] = [
    ["Red", "Blue", "Leaps"],
    ["Serca Red", "Serca Blue", "Serca Leaps"],
];
const UNBOUGHT: f64 = 1e9;

#[derive(Deserialize, Clone)]
pub struct Upgrade {
    pub tier: usize,
    pub piece: String,
    pub level: usize,
    pub advanced: bool,
    pub count: usize,
    pub scale: HashMap<String, f64>,
}

#[derive(Deserialize)]
pub struct Step {
    pub upgrades: Vec<Upgrade>,
}

/// a starting gear state: per piece (weapon, then five armour) [tier, level, advanced level]
#[derive(Deserialize)]
pub struct StartState {
    pub gear: Vec<[u8; 3]>,
    pub ilvl: f64,
    /// share of the starting characters
    pub share: f64,
    /// lostark.bible's active share at its item level
    pub active: f64,
}

#[derive(Deserialize)]
pub struct Inputs {
    pub weeks: Vec<String>,
    pub double_balls: Vec<bool>,
    pub steps: Vec<Step>,
    pub prices: HashMap<String, Vec<HashMap<String, f64>>>,
    /// per week, per 10-ilvl bin from 1640: label to [bound, tradable] units a week
    pub income: Vec<Vec<HashMap<String, [f64; 2]>>>,
    /// per bin, the week before the window
    pub pre_income: Vec<HashMap<String, [f64; 2]>>,
    pub start_states: Vec<StartState>,
}

/// one upgrade of the path, on one piece of its kind
pub struct Unit {
    pub step: usize,
    pub tier: u8,
    pub weapon: bool,
    pub level: u8,
    pub advanced: bool,
}

pub fn units(inputs: &Inputs) -> Vec<Unit> {
    let mut out = vec![];
    for (s, st) in inputs.steps.iter().enumerate() {
        for u in &st.upgrades {
            out.push(Unit {
                step: s,
                tier: u.tier as u8,
                weapon: u.piece == "weapon",
                level: u.level as u8,
                advanced: u.advanced,
            });
        }
    }
    out
}

/// every label of both tiers
pub fn labels() -> Vec<&'static str> {
    let mut out = T4.to_vec();
    out.extend(SERCA.iter().filter(|l| !T4.contains(l)));
    out
}

pub fn index(labels: &[&str], label: &str) -> usize {
    labels.iter().position(|l| *l == label).unwrap()
}

/// sampled outcomes: `draws` rows of `rows.len()` units, `rows` the global indices of the labels used and priced (and gold)
pub struct Pool {
    pub rows: Vec<usize>,
    pub draws: Vec<f32>,
    pub mean: Vec<f64>,
    /// every upgrade at its most taps (advanced: the most of 1024 runs, label by label)
    pub pity: Vec<f64>,
}

impl Pool {
    /// outcome i, wrapping around the pool
    pub fn draw(&self, i: usize) -> &[f32] {
        let n = self.draws.len() / self.rows.len().max(1);
        let i = i % n.max(1);
        &self.draws[i * self.rows.len()..(i + 1) * self.rows.len()]
    }

    /// from outcomes over a tier's labels: only labels used, and priced this week or gold
    fn new(
        names: &[&str],
        prices: &HashMap<String, f64>,
        draws: Vec<Vec<f64>>,
        pity: Vec<f64>,
    ) -> Pool {
        let all = labels();
        let mut mean = vec![0.0; names.len()];
        for d in &draws {
            for (m, x) in mean.iter_mut().zip(d) {
                *m += x / draws.len() as f64;
            }
        }
        let keep: Vec<usize> = (0..names.len())
            .filter(|&r| mean[r] > 0.0 && (names[r] == "Gold" || prices.contains_key(names[r])))
            .collect();
        Pool {
            rows: keep.iter().map(|&r| index(&all, names[r])).collect(),
            draws: draws
                .iter()
                .flat_map(|d| keep.iter().map(|&r| d[r] as f32))
                .collect(),
            mean: keep.iter().map(|&r| mean[r]).collect(),
            pity: keep.iter().map(|&r| pity[r]).collect(),
        }
    }
}

/// per week: one pool per unit (a single piece) and one per whole step
pub struct Pools {
    pub unit: Vec<Vec<Pool>>,
    pub step: Vec<Vec<Pool>>,
}

enum Sampler {
    Normal {
        dist: WeightedIndex<f64>,
        used: Vec<Vec<f64>>,
    },
    Adv {
        bundle: StateBundle,
        rows: Vec<usize>,
        scale: Vec<f64>,
    },
}

impl Sampler {
    fn sample<R: Rng>(&self, rng: &mut R) -> Vec<f64> {
        match self {
            Sampler::Normal { dist, used } => used[dist.sample(rng)].clone(),
            Sampler::Adv {
                bundle,
                rows,
                scale,
            } => {
                let mut out = vec![0.0; scale.len()];
                for (row, x) in adv_used(bundle, 0, rng).into_iter().enumerate() {
                    out[rows[row]] += x * scale[rows[row]];
                }
                out
            }
        }
    }

    fn pity(&self) -> Vec<f64> {
        match self {
            Sampler::Normal { used, .. } => used.last().unwrap().clone(),
            Sampler::Adv { scale, .. } => {
                let mut rng = StdRng::seed_from_u64(0);
                let mut out = vec![0.0; scale.len()];
                for _ in 0..1024 {
                    for (o, x) in out.iter_mut().zip(self.sample(&mut rng)) {
                        *o = x.max(*o);
                    }
                }
                out
            }
        }
    }
}

fn sampler(
    tier: usize,
    prices: &HashMap<String, f64>,
    up: &Upgrade,
    double_balls: bool,
) -> Sampler {
    let names = if tier == 0 { T4 } else { SERCA };
    let materials = names
        .iter()
        .enumerate()
        .map(|(row, label)| {
            let price = match prices.get(*label) {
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
    let full = tuple_to_index((255, 0));
    let upgrade = OneUpgradeInput {
        piece_index: if up.piece == "armor" { 0 } else { 5 },
        upgrade_index: if up.advanced { up.level } else { up.level - 1 },
        is_normal_honing: !up.advanced,
        starting_artisan: Some(0.0),
        starting_num_taps: Some(0),
        state: up.advanced.then(|| vec![smallvec![full], smallvec![full]]),
        unlocked: false,
        adv_progress: up.advanced.then_some((0, 0, false, false)),
        double_balls,
    };
    let payload = Payload {
        material_labels: names.iter().map(|l| l.to_string()).collect(),
        materials,
        plans: vec![ValuationPlan([BandValue::Worthless; 3])],
        optimizer_plan: 0,
        upgrade_info: vec![upgrade],
        special_budget: 0,
        special_state: None,
        chests: Default::default(),
        chest_states: None,
        special_label: String::new(),
        tier,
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
    let best = simple::solve(&mut StdRng::seed_from_u64(0), bundle, None, &mut probe).best;
    // table rows to positions in the tier's label list, and each position's scale
    let rows: Vec<usize> = best
        .prep_output
        .table
        .labels
        .iter()
        .map(|l| index(names, l))
        .collect();
    let scale: Vec<f64> = names
        .iter()
        .map(|l| *up.scale.get(*l).unwrap_or(&1.0))
        .collect();
    if up.advanced {
        return Sampler::Adv {
            bundle: best,
            rows,
            scale,
        };
    }
    let this = &best.upgrade_arr[0];
    let used = (0..this.normal_dist.len())
        .map(|taps| {
            let mut out = vec![0.0; names.len()];
            for (row, x) in normal_used(&best, 0, taps).into_iter().enumerate() {
                out[rows[row]] += x * scale[rows[row]];
            }
            out
        })
        .collect();
    Sampler::Normal {
        dist: WeightedIndex::new(this.normal_dist.iter()).unwrap(),
        used,
    }
}

/// the pools of one region
pub fn pools(inputs: &Inputs, region: &str, size: usize, seed: u64) -> Pools {
    let units = units(inputs);
    let weeks: Vec<(Vec<Pool>, Vec<Pool>)> = (0..inputs.weeks.len())
        .into_par_iter()
        .map(|w| {
            let prices = &inputs.prices[region][w];
            let mut samplers: HashMap<(usize, String, usize, bool), Sampler> = HashMap::new();
            for up in inputs.steps.iter().flat_map(|s| &s.upgrades) {
                samplers
                    .entry((up.tier, up.piece.clone(), up.level, up.advanced))
                    .or_insert_with(|| sampler(up.tier, prices, up, inputs.double_balls[w]));
            }
            let ups: Vec<&Upgrade> = inputs.steps.iter().flat_map(|s| &s.upgrades).collect();
            let one = |up: &Upgrade| &samplers[&(up.tier, up.piece.clone(), up.level, up.advanced)];
            let unit = ups
                .iter()
                .enumerate()
                .map(|(k, up)| {
                    let names = if up.tier == 0 { T4 } else { SERCA };
                    let mut rng =
                        StdRng::seed_from_u64(seed ^ ((w as u64) << 32) ^ ((k as u64) << 16) ^ 1);
                    let draws = (0..size).map(|_| one(up).sample(&mut rng)).collect();
                    Pool::new(names, prices, draws, one(up).pity())
                })
                .collect();
            let step = inputs
                .steps
                .iter()
                .enumerate()
                .map(|(s, st)| {
                    let names = if st.upgrades[0].tier == 0 { T4 } else { SERCA };
                    let mut rng =
                        StdRng::seed_from_u64(seed ^ ((w as u64) << 32) ^ ((s as u64) << 16));
                    let mut pity = vec![0.0; names.len()];
                    for up in &st.upgrades {
                        for (p, x) in pity.iter_mut().zip(one(up).pity()) {
                            *p += x * up.count as f64;
                        }
                    }
                    let draws = (0..size)
                        .map(|_| {
                            let mut total = vec![0.0; names.len()];
                            for up in &st.upgrades {
                                for _ in 0..up.count {
                                    for (t, x) in total.iter_mut().zip(one(up).sample(&mut rng)) {
                                        *t += x;
                                    }
                                }
                            }
                            total
                        })
                        .collect();
                    Pool::new(names, prices, draws, pity)
                })
                .collect();
            (unit, step)
        })
        .collect();
    assert_eq!(units.len(), weeks[0].0.len());
    let (unit, step) = weeks.into_iter().unzip();
    Pools { unit, step }
}
