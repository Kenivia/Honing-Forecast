//! How CP is counted. Everything a character has is a `Part`; parts add up, and CP is a function of the sum.
//! So an upgrade is one part taken off and another put on, and any state of any systems scores exactly.
//! DPS and supports count alike: only what a part is worth (`parts.rs`) depends on the role.
use crate::tables::WEIGHTS;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Mul, Sub};

/// What some item, line or level gives. Percentages are in %.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Part {
    pub main_stat: f64,
    pub main_pct: f64,
    pub weapon_power: f64,
    pub weapon_pct: f64,
    pub flat_attack: f64,
    pub amplification: f64,
    pub attack_pct: f64,
    /// each is one factor however many sources it has, in bp: infusion lines of skill power and damage,
    /// skill gems, attack % and additional damage of the ark grid
    pub infusion: f64,
    pub gems: f64,
    pub grid_attack: f64,
    pub grid_additional: f64,
    /// flat attack of the core "Attack", added to the base attack
    pub grid_flat: f64,
    /// ln of the factors that multiply CP
    pub log: f64,
}

impl Part {
    /// a factor of 1 + this many 1/100 %
    pub fn bp(bp: f64) -> Part {
        Part {
            log: (bp / 1e4).ln_1p(),
            ..Part::default()
        }
    }

    pub fn base_attack(&self) -> f64 {
        let main = self.main_stat * (1.0 + self.main_pct / 100.0);
        let weapon = self.weapon_power * (1.0 + self.weapon_pct / 100.0);
        ((main * weapon / 6.0).sqrt() + self.flat_attack)
            * (1.0 + self.amplification / 14_000.0)
            * (1.0 + self.attack_pct / 100.0)
    }

    /// CP of all of a character's parts; the Paradise orb is a plain sum on top
    pub fn cp(&self, orb: f64) -> f64 {
        let level = 1.0 + WEIGHTS.level["70"] / 1e4;
        let sums = [
            self.infusion,
            self.gems,
            self.grid_attack,
            self.grid_additional,
        ];
        let sums: f64 = sums.iter().map(|bp| 1.0 + bp / 1e4).product();
        WEIGHTS.base * level * (self.base_attack() + self.grid_flat) / 1e6 * sums * self.log.exp()
            + orb
    }
}

impl Add for Part {
    type Output = Part;
    fn add(self, o: Part) -> Part {
        Part {
            main_stat: self.main_stat + o.main_stat,
            main_pct: self.main_pct + o.main_pct,
            weapon_power: self.weapon_power + o.weapon_power,
            weapon_pct: self.weapon_pct + o.weapon_pct,
            flat_attack: self.flat_attack + o.flat_attack,
            amplification: self.amplification + o.amplification,
            attack_pct: self.attack_pct + o.attack_pct,
            infusion: self.infusion + o.infusion,
            gems: self.gems + o.gems,
            grid_attack: self.grid_attack + o.grid_attack,
            grid_additional: self.grid_additional + o.grid_additional,
            grid_flat: self.grid_flat + o.grid_flat,
            log: self.log + o.log,
        }
    }
}

impl Sub for Part {
    type Output = Part;
    fn sub(self, o: Part) -> Part {
        Part {
            main_stat: self.main_stat - o.main_stat,
            main_pct: self.main_pct - o.main_pct,
            weapon_power: self.weapon_power - o.weapon_power,
            weapon_pct: self.weapon_pct - o.weapon_pct,
            flat_attack: self.flat_attack - o.flat_attack,
            amplification: self.amplification - o.amplification,
            attack_pct: self.attack_pct - o.attack_pct,
            infusion: self.infusion - o.infusion,
            gems: self.gems - o.gems,
            grid_attack: self.grid_attack - o.grid_attack,
            grid_additional: self.grid_additional - o.grid_additional,
            grid_flat: self.grid_flat - o.grid_flat,
            log: self.log - o.log,
        }
    }
}

impl Mul<f64> for Part {
    type Output = Part;
    fn mul(self, x: f64) -> Part {
        Part {
            main_stat: self.main_stat * x,
            main_pct: self.main_pct * x,
            weapon_power: self.weapon_power * x,
            weapon_pct: self.weapon_pct * x,
            flat_attack: self.flat_attack * x,
            amplification: self.amplification * x,
            attack_pct: self.attack_pct * x,
            infusion: self.infusion * x,
            gems: self.gems * x,
            grid_attack: self.grid_attack * x,
            grid_additional: self.grid_additional * x,
            grid_flat: self.grid_flat * x,
            log: self.log * x,
        }
    }
}

impl AddAssign for Part {
    fn add_assign(&mut self, o: Part) {
        *self = *self + o;
    }
}

impl Sum for Part {
    fn sum<I: Iterator<Item = Part>>(parts: I) -> Part {
        parts.fold(Part::default(), Part::add)
    }
}
