//! The default G of an account (research/experiments/combat power/README.md, "The default G"): the gold per 1% CP
//! of the cheapest improvement open to it, over every system that can always be bought. An offer is a
//! whole plan of one step, from the account as it is. Other systems join by making offers.
use crate::policy::solved;
use hf_core::honing_utils::materials::{GOLD_LABEL, OneMaterial};
use hf_core::parser::OneUpgradeInput;
use hf_core::payload::Payload;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Clone, Debug)]
pub struct Offer {
    pub system: &'static str,
    pub step: String,
    pub gold: f64,
    pub pct: f64,
    /// gold per 1% CP
    pub g: f64,
}

impl Offer {
    fn new(system: &'static str, step: String, gold: f64, pct: f64) -> Offer {
        Offer {
            system,
            step,
            gold,
            pct,
            g: gold / pct,
        }
    }
}

/// cheapest per 1% CP first: the first is the default G, the rest are where a higher one starts to pay
pub fn ladder(mut offers: Vec<Offer>) -> Vec<Offer> {
    offers.sort_by(|a, b| a.g.total_cmp(&b.g));
    offers
}

/// Each next honing (one upgrade, or a stretch of one piece) with its %CP, at its mean gold from the
/// stock as it is: every one may use all of it, as only one is done. `payload` has no upgrades. An
/// account with nothing left to improve is given the last armour level, with nothing owned.
pub fn honing(payload: &Payload, next: &[(Vec<OneUpgradeInput>, f64)]) -> Vec<Offer> {
    let mut payload = payload.clone();
    let gold = OneMaterial {
        bound: 0.0,
        roster: 0.0,
        tradable: 0.0,
        taxed_price: 1.0,
        market_price: 1.0,
    };
    payload.materials.insert(GOLD_LABEL.into(), gold).unwrap();
    let worth = |ups: Vec<OneUpgradeInput>| {
        let mut p = payload.clone();
        p.upgrade_info = ups;
        solved(p).metric
    };
    let base = worth(vec![]);
    next.iter()
        .map(|(ups, pct)| {
            let u = ups.last().unwrap();
            let kind = if u.is_normal_honing { "+" } else { "adv " };
            let step = format!("piece {} {kind}{}", u.piece_index, u.upgrade_index + 1);
            Offer::new("honing", step, base - worth(ups.clone()), *pct)
        })
        .collect()
}

/// A worn gem of tier 4, level 1-10.
#[derive(Deserialize, Clone)]
pub struct SkillGem {
    pub level: usize,
    pub damage: bool,
    pub bound: bool,
}

/// CP factor (EFTable_BattlePoint type 22; DPS, support) and base attack (ItemGradeOptionStatic) by level, in %
const GEM_CP: [[f64; 11]; 2] = [
    [
        0.0, 1.28, 1.92, 2.56, 3.2, 3.84, 4.48, 5.12, 5.76, 6.4, 7.04,
    ],
    [
        0.0, 1.25, 2.5, 3.75, 5.0, 6.25, 7.5, 8.75, 10.0, 11.25, 12.5,
    ],
];
pub const GEM_ATTACK: [f64; 11] = [0.0, 0.0, 0.05, 0.1, 0.2, 0.3, 0.45, 0.6, 0.8, 1.0, 1.2];
const AUCTION_TAX: f64 = 0.05;

/// The cheapest way to raise each gem: buy a higher one (selling this one unless bound), or buy two
/// more of its level and fuse the three (three more if it is bound: bound and tradable gems don't
/// fuse). `price`: by cooldown / damage, then level (none: not listed).
/// `attack`: base attack % from everything but gems. `share`: a support's `CpModel::share`.
pub fn skill_gems(
    gems: &[SkillGem],
    price: &[[Option<f64>; 11]; 2],
    attack: f64,
    share: Option<f64>,
) -> Vec<Offer> {
    let gem_cp = GEM_CP[share.is_some() as usize];
    let all = 100.0 + attack + gems.iter().map(|g| GEM_ATTACK[g.level]).sum::<f64>();
    let pct = |from: usize, to: usize| {
        let cp = ((100.0 + gem_cp[to]) / (100.0 + gem_cp[from])).ln();
        100.0 * share.unwrap_or(1.0) * (cp + (1.0 + (GEM_ATTACK[to] - GEM_ATTACK[from]) / all).ln())
    };
    gems.iter()
        .filter_map(|g| {
            let (p, l) = (&price[g.damage as usize], g.level);
            let sold = match p[l] {
                Some(x) if !g.bound => x * (1.0 - AUCTION_TAX),
                _ => 0.0,
            };
            let fused = if g.bound { 3.0 } else { 2.0 };
            let buy = (l + 1..=10).filter_map(|k| Some((format!("buy {k}"), k, p[k]? - sold)));
            let fuse = (l < 10)
                .then(|| Some((format!("fuse {}", l + 1), l + 1, fused * p[l]?)))
                .flatten();
            buy.chain(fuse)
                .map(|(how, k, gold)| Offer::new("gem", format!("{l}: {how}"), gold, pct(l, k)))
                .min_by(|a, b| a.g.total_cmp(&b.g))
        })
        .collect()
}
