//! Today's honing route to CP: honing level → main stat or weapon power (client `ItemLevelOption`),
//! base attack = (sqrt(main stat · weapon power / 6) + flat) · (1 + attack %), so without a vambrace
//! ln CP moves by half of each total's ln.
use serde::Deserialize;

pub const PIECES: usize = 7;
pub const VAMBRACE: usize = 6;

/// levels of the six pieces, the vambrace left at 0
pub fn six(levels: [usize; 6]) -> [usize; PIECES] {
    std::array::from_fn(|p| levels.get(p).copied().unwrap_or(0))
}

fn levels<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[usize; PIECES], D::Error> {
    let v: Vec<usize> = Deserialize::deserialize(d)?;
    Ok(std::array::from_fn(|p| v.get(p).copied().unwrap_or(0)))
}

/// What the vambrace gives by level, its limit breaks (+1% base attack at 10, 15 and 20) done.
#[derive(Deserialize, Clone)]
pub struct Vambrace {
    pub main_stat: Vec<f64>,
    pub weapon_power: Vec<f64>,
    pub flat: Vec<f64>,
    /// base attack % from everything else
    pub attack_other: f64,
}

#[derive(Deserialize, Clone)]
pub struct CpModel {
    /// current level of helmet, shoulder, chest, pants, gloves, weapon, vambrace (may be left out)
    #[serde(deserialize_with = "levels")]
    pub start: [usize; PIECES],
    /// main stat by level of each armour piece, in that order
    pub main_stat: [Vec<f64>; 5],
    pub weapon_power: Vec<f64>,
    /// the parts of the totals honing does not give
    pub main_stat_other: f64,
    pub weapon_power_other: f64,
    pub vambrace: Option<Vambrace>,
}

impl CpModel {
    fn log_cp(&self, levels: &[usize; PIECES]) -> f64 {
        let ms = self.main_stat_other + (0..5).map(|p| self.main_stat[p][levels[p]]).sum::<f64>();
        let wp = self.weapon_power_other + self.weapon_power[levels[5]];
        let Some(v) = &self.vambrace else {
            return 0.5 * (ms.ln() + wp.ln());
        };
        let l = levels[VAMBRACE];
        let base = ((ms + v.main_stat[l]) * (wp + v.weapon_power[l]) / 6.0).sqrt() + v.flat[l];
        let breaks = (l / 5).saturating_sub(1).min(3) as f64;
        base.ln() + (100.0 + v.attack_other + breaks).ln()
    }

    /// %CP over the start, 100·Δln CP
    pub fn pct(&self, levels: &[usize; PIECES]) -> f64 {
        100.0 * (self.log_cp(levels) - self.log_cp(&self.start))
    }
}
