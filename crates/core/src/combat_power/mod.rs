//! Proof of concept for a fixed budget (research/combat power/README.md): hone along a prescribed
//! order until the gold runs out, and score the combat power that leaves. Juice and special leap
//! plans are frozen from one optimizer run over every upgrade in reach.
pub mod order;

use serde::Deserialize;

/// CP is proportional to base attack, sqrt(main stat * weapon power / 6).
#[derive(Deserialize, Clone)]
pub struct CpModel {
    pub cp_now: f64,
    /// current level of helmet, shoulder, chest, pants, gloves, weapon
    pub start: [usize; 6],
    /// main stat by level of each armour piece, in that order
    pub main_stat: [Vec<f64>; 5],
    pub weapon_power: Vec<f64>,
    /// the parts of the totals honing does not give
    pub main_stat_other: f64,
    pub weapon_power_other: f64,
}

impl CpModel {
    fn log_cp(&self, levels: &[usize; 6]) -> f64 {
        let ms = self.main_stat_other + (0..5).map(|p| self.main_stat[p][levels[p]]).sum::<f64>();
        let wp = self.weapon_power_other + self.weapon_power[levels[5]];
        0.5 * (ms.ln() + wp.ln())
    }

    pub fn cp(&self, levels: &[usize; 6]) -> f64 {
        self.cp_now * (self.log_cp(levels) - self.log_cp(&self.start)).exp()
    }
}
