//! A real character (research/combat-power-gate/data/characters.json) as a sum of parts.
use crate::cp::Part;
use crate::parts::{self, Honed, Kind, Line, amount};
use crate::polishing::Opened;
use crate::tables::{Role, TABLES, WEIGHTS};
use serde::Deserialize;
use std::collections::HashMap;

pub const ARMOUR: [&str; 6] = ["helmet", "pauldrons", "chest", "pants", "gloves", "belt"];
pub const TREASURES: [&str; 2] = ["relic", "seal"];
pub const ACCESSORIES: [&str; 6] = [
    "necklace", "earring1", "earring2", "ring1", "ring2", "bracelet",
];
#[derive(Deserialize, Clone)]
pub struct Character {
    /// its roster
    pub group: usize,
    pub class: String,
    pub ilvl: f64,
    pub cp: f64,
    pub base_attack: f64,
    /// item level, honing level and infusion phase of each slot
    pub slots: HashMap<String, (usize, usize, usize)>,
    /// lines as shown, [kind, value]
    infusion: HashMap<String, Vec<(String, f64)>>,
    polish: HashMap<String, Vec<(String, f64)>>,
    /// name, power in millions
    orb: (String, f64),
    /// what the gear itself gives
    main_stat: f64,
    weapon_power: f64,
    avatar_pct: f64,
    crit: f64,
    spec: f64,
    swift: f64,
    prowess: f64,
    /// points of the special polishing lines: two for a DPS, two for a support
    extreme: f64,
    mastery: f64,
    blessing: f64,
    stigma: f64,
    /// Esther weapons worn: not in the model
    pub esther: usize,
    /// name, slot level, relic step
    pub engravings: Vec<(String, usize, usize)>,
    pub grid: HashMap<String, usize>,
    /// order or chaos, sun moon or star, name, points, grade
    pub cores: Vec<(String, String, String, usize, String)>,
    pub damage_gems: Vec<usize>,
    pub cooldown_gems: Vec<usize>,
    /// every core worn: order or chaos, sun moon or star, name, grade, its gems
    pub astrogems: Vec<(String, String, String, String, Vec<Astrogem>)>,
    /// what other systems are expected to have added when this one is planned
    #[serde(skip)]
    pub more: Part,
}

/// willpower cost, points, then both effects (by the names of `grid`) with their levels
pub type Astrogem = (u32, u32, String, u32, String, u32);

fn kind(name: &str) -> Kind {
    match name.trim_end_matches("_support") {
        "skill_power" => Kind::SkillPower,
        "skill_damage" => Kind::SkillDamage,
        "flat_attack" => Kind::FlatAttack,
        "main_stat" => Kind::MainStat,
        _ => Kind::None,
    }
}

impl Character {
    /// Those of the file whose CP can be worked out: five engravings, all of which count for the role.
    pub fn read(json: &str) -> Vec<Character> {
        let all: Vec<Character> = serde_json::from_str(json).unwrap();
        all.into_iter()
            .filter(|c| c.engravings.len() == 5 && (c.fits(Role::Dps) || c.fits(Role::Support)))
            .collect()
    }

    fn fits(&self, role: Role) -> bool {
        let known = WEIGHTS.engraving.of(role);
        self.engravings.iter().all(|e| known.contains_key(&e.0))
    }

    /// by the engravings: support classes with a DPS's count as DPS
    pub fn role(&self) -> Role {
        if self.fits(Role::Dps) {
            Role::Dps
        } else {
            Role::Support
        }
    }

    pub fn treasure(slot: &str) -> bool {
        TREASURES.contains(&slot)
    }

    pub fn honed(slot: &str) -> Honed {
        match slot {
            "weapon" => Honed::Weapon,
            "vambrace" => Honed::Vambrace,
            _ => Honed::Armour,
        }
    }

    /// phase (at least 1) and lines of an infusable slot
    pub fn infused(&self, slot: &str) -> (usize, Vec<Line>) {
        let phase = self.slots[slot].2.max(1);
        let treasure = Self::treasure(slot);
        let support = TABLES.infusion.support_values.of(treasure);
        let lines = self.infusion[slot].iter().map(|(name, x)| {
            let k = kind(name);
            let shown = |g: usize| match (k, name.ends_with("_support")) {
                (Kind::SkillPower, true) => support.skill_power[g] * parts::grown(phase),
                (Kind::SkillDamage, true) => support.skill_damage[g] * parts::grown(phase),
                _ => parts::value(treasure, Line(k, g), phase),
            };
            let off = |g: usize| (shown(g) - x).abs();
            let grade = (0..5).min_by(|a, b| off(*a).total_cmp(&off(*b))).unwrap();
            Line(k, grade)
        });
        (phase, lines.collect())
    }

    /// with a slot infused otherwise; the base attack and CP shown move along
    pub fn infuse(&mut self, slot: &str, phase: usize, lines: &[Line]) {
        let (before, old) = (self.total(), self.infusions());
        let treasure = Self::treasure(slot);
        let name = |k: Kind| match k {
            Kind::SkillPower => "skill_power",
            Kind::SkillDamage => "skill_damage",
            Kind::FlatAttack => "flat_attack",
            Kind::MainStat => "main_stat",
            Kind::None => "none",
        };
        let shown = lines.iter().map(|l| {
            let x = if l.0 == Kind::None {
                0.0
            } else {
                parts::value(treasure, *l, phase)
            };
            (name(l.0).to_string(), x)
        });
        self.infusion.insert(slot.to_string(), shown.collect());
        self.slots.get_mut(slot).unwrap().2 = phase;
        self.now(before - old + self.infusions());
    }

    /// the same for a piece honed to a level
    pub fn hone(&mut self, piece: &str, level: usize) {
        let (before, old) = (self.total(), self.honing());
        self.slots.get_mut(piece).unwrap().1 = level;
        self.now(before - old + self.honing());
    }

    /// the same with another's astrogems and cores
    pub fn wear_grid(&mut self, o: &Character) {
        let (before, old) = (self.total(), self.grid());
        self.grid = o.grid.clone();
        self.cores = o.cores.clone();
        self.astrogems = o.astrogems.clone();
        self.now(before - old + self.grid());
    }

    /// The same with other skill gems, 0 for none; CP doesn't ask which slot they are in.
    pub fn wear_gems(&mut self, levels: Vec<usize>) {
        let (before, old) = (self.total(), self.gems());
        self.damage_gems = levels.into_iter().filter(|l| *l > 0).collect();
        self.cooldown_gems = vec![];
        self.now(before - old + self.gems());
    }

    /// the same with other slot levels and relic steps of engravings
    pub fn engrave(&mut self, to: impl FnOnce(&mut Vec<(String, usize, usize)>)) {
        let before = self.total();
        let role = self.role();
        let all = |c: &Character| -> Part {
            let of = |(name, slot, step): &(String, usize, usize)| {
                parts::engraving(role, name, *step, *slot)
            };
            c.engravings.iter().map(of).sum()
        };
        let old = all(self);
        to(&mut self.engravings);
        self.now(before - old + all(self));
    }

    fn now(&mut self, total: Part) {
        self.base_attack = total.base_attack();
        self.cp = total.cp(self.orb());
    }

    pub fn honing(&self) -> Part {
        let slots = ["weapon", "vambrace"].into_iter().chain(ARMOUR);
        slots
            .map(|s| parts::honing(Self::honed(s), self.slots[s].1))
            .sum()
    }

    pub fn infusions(&self) -> Part {
        let slots = TREASURES.into_iter().chain(ACCESSORIES);
        slots
            .map(|s| {
                let (phase, lines) = self.infused(s);
                parts::infusion(Self::treasure(s), phase, &lines)
            })
            .sum()
    }

    /// polishing lines, by place
    pub fn opened(&self) -> Vec<Opened> {
        let of = |(slot, lines): (&String, &Vec<(String, f64)>)| -> Vec<Opened> {
            (lines.iter().enumerate())
                .map(|(i, (name, x))| Opened::shown(self.role(), slot, i + 1, name, *x))
                .collect()
        };
        let mut all: Vec<Opened> = self.polish.iter().flat_map(of).collect();
        all.sort_by(|a, b| (&a.slot, a.place).cmp(&(&b.slot, b.place)));
        all
    }

    pub fn polishing(&self) -> Part {
        let line = |(name, x): &(String, f64)| match &**name {
            "weapon_power_pct" => Part {
                weapon_pct: *x,
                ..Part::default()
            },
            _ => amount(kind(name), *x),
        };
        let special = match self.role() {
            Role::Dps => self.extreme + self.mastery,
            Role::Support => self.blessing + self.stigma,
        };
        parts::special(special) + self.polish.values().flatten().map(line).sum()
    }

    pub fn gems(&self) -> Part {
        let worn = self.damage_gems.iter().chain(&self.cooldown_gems);
        worn.map(|l| parts::gem(*l)).sum()
    }

    pub fn grid(&self) -> Part {
        let role = self.role();
        let cores = self.cores.iter().map(|(side, place, name, points, grade)| {
            let key = match &**side {
                "질서" => format!("{side} {place}"),
                _ => name.clone(),
            };
            let grade = ["영웅", "전설", "유물", "고대"]
                .iter()
                .position(|g| g == grade);
            parts::core(role, &key, grade.unwrap(), *points)
        });
        parts::nodes(role, &self.grid) + cores.sum()
    }

    pub fn orb(&self) -> f64 {
        let (name, power) = &self.orb;
        match WEIGHTS.orbs.get(name) {
            Some([flat, each]) if *power > 0.0 => flat + each * power,
            _ => 0.0,
        }
    }

    /// Everything together. What of the shown base attack nothing above explains counts as base attack %:
    /// companions, 1-2% on most rosters, but on some pages also a bonus that CP does not count.
    pub fn total(&self) -> Part {
        let gear = Part {
            main_stat: self.main_stat,
            main_pct: self.avatar_pct,
            weapon_power: self.weapon_power,
            ..Part::default()
        };
        let engravings = self.engravings.iter();
        let mut all = gear
            + self.honing()
            + self.infusions()
            + self.polishing()
            + self.gems()
            + self.grid()
            + engravings
                .map(|(name, slot, step)| parts::engraving(self.role(), name, *step, *slot))
                .sum()
            + parts::stats(self.crit + self.spec + self.swift + self.prowess)
            + parts::cards();
        all.attack_pct += (100.0 + all.attack_pct) * (self.base_attack / all.base_attack() - 1.0);
        all + self.more
    }

    /// base attack % that nothing known gives
    pub fn unexplained(&self) -> f64 {
        let known = self.infusions() + self.gems();
        self.total().attack_pct - known.attack_pct
    }
}
