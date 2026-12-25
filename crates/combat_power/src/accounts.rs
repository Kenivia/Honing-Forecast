//! The test accounts (research/combat-power-gate/data/accounts.json, written by accounts.py beside it).
use crate::astrogems::buy::worn;
use crate::astrogems::packer::Pack;
use crate::character::Character;
use crate::system::{MATERIALS, Stock};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct Account {
    /// for the last check only
    pub held: bool,
    pub character: Character,
    pub stocks: Vec<Owned>,
    /// tuning stones by kind, as `polishing::STONES` (made up)
    pub stones: [usize; 4],
    /// unpolished copies owned, by slot (made up)
    pub copies: HashMap<String, usize>,
    /// uncut astrogems owned (made up)
    pub uncut: Vec<Uncut>,
    pub targets: Vec<Target>,
}

#[derive(Deserialize)]
pub struct Owned {
    pub name: String,
    amounts: HashMap<String, f64>,
    /// growth coins 1
    pub coins: f64,
}

impl Owned {
    pub fn stock(&self) -> Stock {
        Stock(MATERIALS.map(|m| self.amounts[m]))
    }
}

/// side 0 order, 1 chaos; base cost 0-2 (8, 9, 10); rarity 0 epic, 1 rare, 2 uncommon; two of the base's four effects
#[derive(Deserialize)]
pub struct Uncut {
    pub side: usize,
    pub base: usize,
    pub rarity: usize,
    pub effects: [usize; 2],
}

#[derive(Deserialize)]
pub struct Target {
    pub name: String,
    pub cp: f64,
}

impl Account {
    pub fn read() -> Vec<Account> {
        let json = include_str!(concat!(
            env!("HF_ROOT"),
            "/research/combat-power-gate/data/accounts.json"
        ));
        serde_json::from_str(json).unwrap()
    }
}

/// ln CP of the worn grid, and of the best grid of the same gems in the same cores
pub fn grids(c: &Character) -> (f64, f64) {
    let (wearer, cores, gems) = worn(c);
    let pack = Pack::new(&wearer, &cores, &gems);
    (c.total().cp(c.orb()).ln(), pack.ln_cp())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tables::Role;

    #[test]
    fn accounts_load_and_hold_up() {
        let all = Account::read();
        let (mut error, mut least, mut most) = (0.0_f64, f64::INFINITY, f64::NEG_INFINITY);
        for a in &all {
            let c = &a.character;
            let off = c.total().cp(c.orb()) / c.cp - 1.0;
            assert!(off.abs() <= 1e-4, "group {}: {off}", c.group);
            error = error.max(off.abs());
            let (own, best) = grids(c);
            assert!(best >= own - 1e-12, "group {}: {own} {best}", c.group);
            (least, most) = (least.min(best - own), most.max(best - own));
            for s in &a.stocks {
                let amounts = s.stock().0;
                assert!(amounts.iter().all(|x| x.is_finite() && *x >= 0.0));
            }
        }
        println!(
            "{} accounts, worst CP error {:.4}%, exact pack over worn grid {:.4}% to {:.4}% CP",
            all.len(),
            100.0 * error,
            100.0 * least,
            100.0 * most
        );
        let dps = all.iter().filter(|a| a.character.role() == Role::Dps);
        assert_eq!(dps.count(), 40);
        let held = |h| {
            let of = all.iter().filter(move |a| a.held == h);
            of.map(|a| a.character.group)
        };
        assert!(held(true).all(|g| held(false).all(|o| o != g)));
    }
}
