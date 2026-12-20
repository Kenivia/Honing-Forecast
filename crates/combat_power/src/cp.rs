//! Today's honing route to CP: honing level → main stat or weapon power (client `ItemLevelOption`),
//! base attack = (sqrt(main stat · weapon power / 6) + flat) · (1 + attack %), so without a vambrace
//! ln CP moves by half of each total's ln. A support's CP is a part that moves like this plus a part that
//! moves with its HP.
use serde::Deserialize;

pub const PIECES: usize = 7;
pub const VAMBRACE: usize = 6;

/// levels of the six pieces, the vambrace left at 0
pub fn six(levels: [usize; 6]) -> [usize; PIECES] {
    std::array::from_fn(|p| levels.get(p).copied().unwrap_or(0))
}

/// seven levels, or six with the vambrace left at 0
pub fn levels<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[usize; PIECES], D::Error> {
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

/// What makes a support's CP: the attack part's share of it at the start, the rest going with HP.
#[derive(Deserialize, Clone)]
pub struct Support {
    pub share: f64,
    /// HP by level of each armour piece and of the vambrace, and from everything else
    pub hp: [Vec<f64>; 5],
    pub hp_vambrace: Vec<f64>,
    pub hp_other: f64,
}

impl Support {
    fn hp(&self, levels: &[usize; PIECES]) -> f64 {
        let armour = (0..5).map(|p| self.hp[p][levels[p]]).sum::<f64>();
        self.hp_other + armour + self.hp_vambrace[levels[VAMBRACE]]
    }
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
    /// weapon power before its percentages, and those (1.07), both without the Chaos Star core "Weapon"
    #[serde(default)]
    pub weapon: Option<[f64; 2]>,
    /// none: a DPS
    pub support: Option<Support>,
}

impl CpModel {
    /// ln of base attack, up to a constant
    fn log_attack(&self, levels: &[usize; PIECES]) -> f64 {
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
        self.change(self, levels)
    }

    /// %CP of advanced honing that gives a piece this much more main stat or weapon power, and HP
    pub fn advanced(&self, piece: usize, stat: f64, hp: f64) -> f64 {
        let mut to = self.clone();
        if piece == 5 {
            to.weapon_power_other += stat;
        } else {
            to.main_stat_other += stat;
        }
        if let Some(s) = &mut to.support {
            s.hp_other += hp;
        }
        self.change(&to, &self.start)
    }

    fn change(&self, to: &CpModel, levels: &[usize; PIECES]) -> f64 {
        let attack = to.log_attack(levels) - self.log_attack(&self.start);
        let (Some(s), Some(t)) = (&self.support, &to.support) else {
            return 100.0 * attack;
        };
        let hp = t.hp(levels) / s.hp(&self.start);
        100.0 * (s.share * attack.exp() + (1.0 - s.share) * hp).ln()
    }

    /// what that core does to base attack at the start, as a factor, when it adds this weapon power and percentage
    pub fn weapon_core(&self, flat: f64, pct: f64) -> Option<f64> {
        let [weapon, percent] = self.weapon?;
        let at = |wp: f64| {
            let other = self.weapon_power[self.start[5]]
                + self
                    .vambrace
                    .as_ref()
                    .map_or(0.0, |v| v.weapon_power[self.start[VAMBRACE]]);
            let mut to = self.clone();
            to.weapon_power_other = wp - other;
            to.log_attack(&self.start)
        };
        Some((at((weapon + flat) * (percent + pct)) - at(weapon * percent)).exp())
    }

    /// share of CP that moves with the attack factors (ark grid, skill gems)
    pub fn share(&self) -> f64 {
        self.support.as_ref().map_or(1.0, |s| s.share)
    }
}
