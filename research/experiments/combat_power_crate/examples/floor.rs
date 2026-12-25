//! The default G of real accounts (research/experiments/combat power/README.md, "The default G").
//! args: accounts (gem_tuning/results/<set>_accounts.json), output (by id: every offer, cheapest
//! first, with the account's own bound and roster-bound stock and with none)
use hf_combat_power::floor::{Offer, SkillGem, honing, ladder, skill_gems};
use hf_core::parser::OneUpgradeInput;
use hf_core::payload::Payload;
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Account {
    id: usize,
    region: String,
    /// by tier it wears: what it owns, and its next honings with their %CP
    honing: Vec<Tier>,
    gems: Vec<SkillGem>,
    /// base attack % from everything but gems
    attack: f64,
    /// a support's attack share of CP
    share: Option<f64>,
    /// the last armour level with nothing owned, for accounts with nothing left to improve
    last: Tier,
}

#[derive(Deserialize)]
struct Tier {
    payload: Payload,
    next: Vec<(Vec<OneUpgradeInput>, f64)>,
}

#[derive(Deserialize)]
struct Input {
    accounts: Vec<Account>,
    /// by region, then cooldown / damage, then level
    gem_price: BTreeMap<String, [[Option<f64>; 11]; 2]>,
}

fn offers(input: &Input, a: &Account, stock: bool) -> Vec<Offer> {
    let mut out = skill_gems(&a.gems, &input.gem_price[&a.region], a.attack, a.share);
    for t in &a.honing {
        let mut p = t.payload.clone();
        if !stock {
            for (_, m) in p.materials.iter_mut() {
                (m.bound, m.roster) = (0.0, 0.0);
            }
        }
        out.extend(honing(&p, &t.next));
    }
    if out.is_empty() {
        out = honing(&a.last.payload, &a.last.next);
    }
    ladder(out)
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let input: Input = serde_json::from_reader(std::fs::File::open(&a[1]).unwrap()).unwrap();
    let clock = std::time::Instant::now();
    let out: BTreeMap<usize, _> = (input.accounts.par_iter())
        .map(|x| {
            let v = serde_json::json!({"stock": offers(&input, x, true), "bare": offers(&input, x, false)});
            (x.id, v)
        })
        .collect();
    serde_json::to_writer(std::fs::File::create(&a[2]).unwrap(), &out).unwrap();
    println!(
        "{} accounts in {:.1} s",
        out.len(),
        clock.elapsed().as_secs_f64()
    );
}
