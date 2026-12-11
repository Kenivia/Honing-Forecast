//! Today's honing route to CP: honing level → main stat or weapon power (client `ItemLevelOption`),
//! base attack = sqrt(main stat · weapon power / 6), so ln CP moves by half of each total's ln.
use serde::Deserialize;

pub const PIECES: usize = 6;

#[derive(Deserialize, Clone)]
pub struct CpModel {
    /// current level of helmet, shoulder, chest, pants, gloves, weapon
    pub start: [usize; PIECES],
    /// main stat by level of each armour piece, in that order
    pub main_stat: [Vec<f64>; 5],
    pub weapon_power: Vec<f64>,
    /// the parts of the totals honing does not give
    pub main_stat_other: f64,
    pub weapon_power_other: f64,
}

impl CpModel {
    fn log_cp(&self, levels: &[usize; PIECES]) -> f64 {
        let ms = self.main_stat_other + (0..5).map(|p| self.main_stat[p][levels[p]]).sum::<f64>();
        let wp = self.weapon_power_other + self.weapon_power[levels[5]];
        0.5 * (ms.ln() + wp.ln())
    }

    /// %CP over the start, 100·Δln CP
    pub fn pct(&self, levels: &[usize; PIECES]) -> f64 {
        100.0 * (self.log_cp(levels) - self.log_cp(&self.start))
    }
}
