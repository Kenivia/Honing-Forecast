//! Today's honing route to CP: honing level → main stat or weapon power (client `ItemLevelOption`),
//! base attack = (sqrt(main stat · weapon power / 6) + flat) · (1 + attack %), so without a vambrace
//! ln CP moves by half of each total's ln. A support's CP is a part that moves like this plus a part that
//! moves with its HP.
//! `total` is exact for any state of every system together; `pct` is honing's alone. Policies add systems
//! up, each at what it is worth in the state at hand.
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

/// What systems other than honing have given since the start. None of them moves a support's HP.
#[derive(Clone, Copy, Default, Debug)]
pub struct Side {
    /// ln of the factors on the attack part, but for the two below
    pub log: f64,
    /// base attack %, which the vambrace's limit breaks add to
    pub attack: f64,
    /// the Chaos Star core "Weapon", which adds to the weapon power honing gives
    pub weapon: Option<WeaponCore>,
}

#[derive(Clone, Copy, Debug)]
pub struct WeaponCore {
    /// weapon power and percentage it gives at the start and now
    pub start: (f64, f64),
    pub now: (f64, f64),
    /// percentages of the model's weapon power, the core as worn included
    pub percent: f64,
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
    /// base attack % of a character without a vambrace
    #[serde(default)]
    pub attack_other: f64,
    /// weapon power before its percentages, and those (1.07), both without the Chaos Star core "Weapon"
    #[serde(default)]
    pub weapon: Option<[f64; 2]>,
    /// none: a DPS
    pub support: Option<Support>,
}

impl CpModel {
    fn worn_weapon_power(&self, levels: &[usize; PIECES]) -> f64 {
        let v = self.vambrace.as_ref();
        self.weapon_power_other
            + self.weapon_power[levels[5]]
            + v.map_or(0.0, |v| v.weapon_power[levels[VAMBRACE]])
    }

    /// base attack % at some levels, the purchases' left out
    pub(crate) fn attack_pct(&self, levels: &[usize; PIECES]) -> f64 {
        let breaks = (levels[VAMBRACE] / 5).saturating_sub(1).min(3) as f64;
        (self.vambrace.as_ref()).map_or(self.attack_other, |v| v.attack_other + breaks)
    }

    /// ln of base attack, up to a constant, with more base attack % and the weapon core at some points
    fn log_attack(
        &self,
        levels: &[usize; PIECES],
        attack: f64,
        core: Option<((f64, f64), f64)>,
    ) -> f64 {
        let mut ms =
            self.main_stat_other + (0..5).map(|p| self.main_stat[p][levels[p]]).sum::<f64>();
        let mut wp = self.worn_weapon_power(levels);
        if let Some(((flat, pct), worn)) = core {
            let [weapon, percent] = self.weapon.unwrap();
            let honed = (wp - self.worn_weapon_power(&self.start)) / worn;
            wp = (weapon + honed + flat) * (percent + pct);
        }
        let mut flat = 0.0;
        if let Some(v) = &self.vambrace {
            ms += v.main_stat[levels[VAMBRACE]];
            flat = v.flat[levels[VAMBRACE]];
        }
        ((ms * wp / 6.0).sqrt() + flat).ln() + (100.0 + self.attack_pct(levels) + attack).ln()
    }

    /// %CP of honing alone over the start, 100·Δln CP
    pub fn pct(&self, levels: &[usize; PIECES]) -> f64 {
        self.total(levels, &Side::default())
    }

    /// %CP over the start of every system together, exact
    pub fn total(&self, levels: &[usize; PIECES], side: &Side) -> f64 {
        let (attack, hp) = self.parts(levels, side);
        100.0 * (attack + hp).ln()
    }

    /// share of CP that moves with the attack factors in some state
    pub fn share_at(&self, levels: &[usize; PIECES], side: &Side) -> f64 {
        let (attack, hp) = self.parts(levels, side);
        attack / (attack + hp)
    }

    /// the attack part and the HP part, CP at the start being 1
    fn parts(&self, levels: &[usize; PIECES], side: &Side) -> (f64, f64) {
        let core = |w: fn(&WeaponCore) -> (f64, f64)| side.weapon.map(|c| (w(&c), c.percent));
        let attack = self.log_attack(levels, side.attack, core(|c| c.now))
            - self.log_attack(&self.start, 0.0, core(|c| c.start))
            + side.log;
        match &self.support {
            None => (attack.exp(), 0.0),
            Some(s) => (
                s.share * attack.exp(),
                (1.0 - s.share) * s.hp(levels) / s.hp(&self.start),
            ),
        }
    }

    /// what a purchase that alone adds `pct` %CP at the start, `attack` base attack % among it, gives
    pub fn bought(&self, pct: f64, attack: f64) -> Side {
        let all = 100.0 + self.attack_pct(&self.start);
        Side {
            log: pct / (100.0 * self.share()) - (attack / all).ln_1p(),
            attack,
            weapon: None,
        }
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
        let at = |m: &CpModel| m.log_attack(&self.start, 0.0, None);
        let attack = at(&to) - at(self);
        let (Some(s), Some(t)) = (&self.support, &to.support) else {
            return 100.0 * attack;
        };
        let hp = t.hp(&self.start) / s.hp(&self.start);
        100.0 * (s.share * attack.exp() + (1.0 - s.share) * hp).ln()
    }

    /// what that core does to base attack at the start, as a factor, when it adds this weapon power and percentage
    pub fn weapon_core(&self, flat: f64, pct: f64) -> Option<f64> {
        self.weapon?;
        let at = |core| self.log_attack(&self.start, 0.0, Some((core, 1.0)));
        Some((at((flat, pct)) - at((0.0, 0.0))).exp())
    }

    /// the weapon power percentages of the model's weapon power, which has the core at one of these
    pub fn worn_percent(&self, options: impl Iterator<Item = (f64, f64)>) -> Option<f64> {
        let [weapon, percent] = self.weapon?;
        let worn = self.worn_weapon_power(&self.start);
        let off = |o: &(f64, f64)| ((weapon + o.0) * (percent + o.1) - worn).abs();
        let best = options.min_by(|a, b| off(a).total_cmp(&off(b))).unwrap();
        Some(percent + best.1)
    }

    /// share of CP that moves with the attack factors (ark grid, skill gems) at the start
    pub fn share(&self) -> f64 {
        self.support.as_ref().map_or(1.0, |s| s.share)
    }
}
