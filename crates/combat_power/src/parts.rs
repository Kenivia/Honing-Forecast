//! What each system gives, as a `Part`.
use crate::cp::Part;
use crate::tables::{HoningTable, Role, TABLES, WEIGHTS};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Honed {
    Weapon,
    Vambrace,
    Armour,
}

impl Honed {
    pub fn table(self) -> &'static HoningTable {
        match self {
            Honed::Weapon => &TABLES.honing.weapon,
            Honed::Vambrace => &TABLES.honing.vambrace,
            Honed::Armour => &TABLES.honing.armour,
        }
    }
}

pub fn honing(slot: Honed, level: usize) -> Part {
    Part {
        amplification: match level {
            0 => 0.0,
            _ => slot.table().amplification[level - 1],
        },
        ..Part::default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    SkillPower,
    SkillDamage,
    FlatAttack,
    MainStat,
    /// mana or a defence: no CP
    None,
}

/// an infusion line: its kind and grade, 0 the lowest
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Deserialize)]
pub struct Line(pub Kind, pub usize);

/// what a line shows
pub fn value(treasure: bool, Line(kind, grade): Line, phase: usize) -> f64 {
    let v = TABLES.infusion.values.of(treasure);
    let at_1 = match kind {
        Kind::SkillPower => v.skill_power[grade],
        Kind::SkillDamage => v.skill_damage[grade],
        Kind::FlatAttack => v.flat_attack[grade],
        Kind::MainStat => v.main_stat[grade],
        Kind::None => 0.0,
    };
    at_1 * grown(phase)
}

/// lines grow with the phase
pub fn grown(phase: usize) -> f64 {
    1.0 + 0.15 * (phase - 1) as f64
}

/// an infused slot's line
pub fn line(treasure: bool, line: Line, phase: usize) -> Part {
    let bp = WEIGHTS.infusion.of(treasure);
    match line.0 {
        Kind::SkillPower => infused(bp.skill_power[line.1][phase - 1]),
        Kind::SkillDamage => infused(bp.skill_damage[line.1][phase - 1]),
        kind => amount(kind, value(treasure, line, phase)),
    }
}

fn infused(bp: f64) -> Part {
    Part {
        infusion: bp,
        ..Part::default()
    }
}

/// flat attack or main stat
pub fn amount(kind: Kind, x: f64) -> Part {
    match kind {
        Kind::FlatAttack => Part {
            flat_attack: x,
            ..Part::default()
        },
        Kind::MainStat => Part {
            main_stat: x,
            ..Part::default()
        },
        _ => Part::default(),
    }
}

/// the base attack % a phase gives, with or without lines
pub fn phase(treasure: bool, phase: usize) -> Part {
    Part {
        attack_pct: TABLES.infusion.phase.attack_pct.of(treasure)[phase - 1],
        ..Part::default()
    }
}

/// An infused slot. Treasure slots are the relic and the seal, the other six are accessories.
pub fn infusion(treasure: bool, at: usize, lines: &[Line]) -> Part {
    phase(treasure, at) + lines.iter().map(|l| line(treasure, *l, at)).sum()
}

/// a skill gem of level 1-12, in either slot
pub fn gem(level: usize) -> Part {
    Part {
        attack_pct: TABLES.gems.attack_pct[level - 1],
        gems: WEIGHTS.gems[level - 1],
        ..Part::default()
    }
}

/// phase and lines of a scroll, if a slot takes any of that grade
pub fn scroll(slot: &str, grade: usize) -> Option<(usize, [Line; 3])> {
    let all = match slot {
        "relic" => return None,
        "seal" => &TABLES.scrolls.seal,
        _ => &TABLES.scrolls.accessory,
    };
    let s = all.iter().find(|s| s.grade == grade)?;
    Some((s.phase, s.lines))
}

/// an engraving by its Korean name: its relic step 0-4 (5 books each) and its slot's level 0-7
pub fn engraving(role: Role, name: &str, step: usize, slot: usize) -> Part {
    match WEIGHTS.engraving.of(role).get(name) {
        Some(weight) => Part::bp(WEIGHTS.engraving_bp[weight][slot][step]),
        None => Part::default(),
    }
}

/// points of the special polishing lines that count for the role. Taken as one factor; on more than one
/// character's data it may turn out to be two (0.04% of CP at most).
pub fn special(points: f64) -> Part {
    Part::bp(WEIGHTS.special_point * points)
}

/// levels of the ark grid's nodes, by the names of `characters.json`
pub fn nodes(role: Role, levels: &HashMap<String, usize>) -> Part {
    let n = &WEIGHTS.nodes;
    let at = |by_level: &[f64], name| by_level[levels.get(name).copied().unwrap_or(0)];
    match role {
        Role::Dps => {
            let sums = Part {
                grid_attack: at(&n.attack, "attack"),
                grid_additional: at(&n.additional, "additional"),
                ..Part::default()
            };
            sums + Part::bp(at(&n.boss, "boss"))
        }
        Role::Support => {
            Part::bp(at(&n.ally_damage, "ally_damage"))
                + Part::bp(at(&n.brand, "brand"))
                + Part::bp(at(&n.ally_attack, "ally_attack"))
        }
    }
}

/// A core at some points. Order cores go by their place ("질서 해", sun; "질서 달", moon; "질서 별", star),
/// Chaos cores by name. Grade: 0 epic, 1 legendary, 2 relic, 3 ancient.
pub fn core(role: Role, core: &str, grade: usize, points: usize) -> Part {
    let Some(step) = [10, 14, 17, 18, 19, 20].iter().rposition(|p| points >= *p) else {
        return Part::default();
    };
    let at = |by_grade: &crate::tables::CoreValues| by_grade[grade].map_or(0.0, |v| v[step]);
    let factor = WEIGHTS.cores.of(role).get(core).map_or(0.0, at);
    let stats = WEIGHTS.core_stats.get(core);
    let stat = |name| stats.and_then(|s| s.get(name)).map_or(0.0, at);
    // attack and additional damage count for a DPS only
    let dps = |name| if role == Role::Dps { stat(name) } else { 0.0 };
    Part {
        grid_attack: dps("attack"),
        grid_additional: dps("additional"),
        grid_flat: dps("flat_attack"),
        weapon_power: stat("weapon_power"),
        weapon_pct: stat("weapon_pct") / 100.0,
        ..Part::bp(factor)
    }
}

/// crit, specialization, swiftness and prowess together
pub fn stats(points: f64) -> Part {
    Part::bp(WEIGHTS.stat_point * points)
}

/// the best full card set's effect, which nearly every roster has
pub fn cards() -> Part {
    Part::bp(1500.0)
}
