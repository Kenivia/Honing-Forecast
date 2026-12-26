//! The numbers, from research/combat-power-gate/data: game tables, the CP weights and Korean prices.
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::collections::HashMap;
use std::sync::LazyLock;

macro_rules! data {
    ($file:literal) => {
        include_str!(concat!(
            env!("HF_ROOT"),
            "/research/combat-power-gate/data/",
            $file
        ))
    };
}

fn read<T: DeserializeOwned>(json: &str) -> T {
    serde_json::from_str(json).unwrap()
}

pub static TABLES: LazyLock<Tables> = LazyLock::new(|| read(data!("tables.json")));
pub static WEIGHTS: LazyLock<Weights> = LazyLock::new(|| read(data!("weights.json")));
/// other prices from the file `PRICES`
pub static PRICES: LazyLock<Prices> = LazyLock::new(|| match std::env::var("PRICES") {
    Ok(file) => read(&std::fs::read_to_string(file).unwrap()),
    _ => read(data!("prices.json")),
});

#[derive(Deserialize)]
pub struct Tables {
    pub honing: Honing,
    pub infusion: Infusion,
    pub gems: Gems,
    pub scrolls: Scrolls,
    pub engraving_slots: EngravingSlots,
}

#[derive(Deserialize)]
pub struct EngravingSlots {
    pub cost_to_level_1_to_7: Manuals,
}

#[derive(Deserialize)]
pub struct Manuals {
    #[serde(rename = "engraving_manual (각인 비법서, 65221001)")]
    pub manuals: [usize; 7],
}

#[derive(Deserialize)]
pub struct Honing {
    pub weapon: HoningTable,
    pub vambrace: HoningTable,
    pub armour: HoningTable,
}

/// Index n is the tap from level n to n + 1; amplification is the total at n + 1.
#[derive(Deserialize)]
pub struct HoningTable {
    pub rate_bp: Vec<f64>,
    pub stone: Vec<f64>,
    pub fusion: Vec<f64>,
    pub silver: Vec<f64>,
    pub gold: Vec<f64>,
    pub juice: Vec<usize>,
    pub amplification: Vec<f64>,
}

#[derive(Deserialize)]
pub struct Infusion {
    pub grade_pct_low_to_high: [f64; 5],
    pub kind_pct: HashMap<String, f64>,
    pub values: BySlot<LineValues>,
    pub support_values: BySlot<SkillLines>,
    pub phase: Phase,
}

/// what a support's lines show at phase 1, low to high
#[derive(Deserialize)]
pub struct SkillLines {
    pub skill_power: [f64; 5],
    pub skill_damage: [f64; 5],
}

/// treasure slots are the relic and the seal
#[derive(Deserialize)]
pub struct BySlot<T> {
    pub treasure: T,
    pub accessory: T,
}

impl<T> BySlot<T> {
    pub fn of(&self, treasure: bool) -> &T {
        if treasure {
            &self.treasure
        } else {
            &self.accessory
        }
    }
}

/// at phase 1, low to high
#[derive(Deserialize)]
pub struct LineValues {
    pub skill_power: [f64; 5],
    pub skill_damage: [f64; 5],
    pub flat_attack: [f64; 5],
    pub main_stat: [f64; 5],
}

/// Index n is the step from phase n + 1 to n + 2, but for attack_pct: the total at phase n + 1.
#[derive(Deserialize)]
pub struct Phase {
    pub max: usize,
    pub attack_pct: BySlot<[f64; 11]>,
    pub xp_needed_from_phase_1: Vec<u32>,
    pub infusion_instant_pct: Vec<f64>,
    pub infusion_xp: Vec<u32>,
    pub alteration_instant_pct: Vec<f64>,
    pub alteration_xp: Vec<u32>,
}

/// by level from 1
#[derive(Deserialize)]
pub struct Gems {
    pub damage_pct: [f64; 12],
    pub attack_pct: [f64; 12],
}

#[derive(Deserialize)]
pub struct Scrolls {
    pub accessory: Vec<Scroll>,
    pub seal: Vec<Scroll>,
}

#[derive(Deserialize)]
pub struct Scroll {
    pub grade: usize,
    pub phase: usize,
    pub lines: [crate::parts::Line; 3],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Role {
    Dps,
    Support,
}

#[derive(Deserialize)]
pub struct ByRole<T> {
    pub dps: T,
    pub support: T,
}

impl<T> ByRole<T> {
    pub fn of(&self, role: Role) -> &T {
        match role {
            Role::Dps => &self.dps,
            Role::Support => &self.support,
        }
    }
}

/// by grade from epic to ancient, then at 10, 14, 17, 18, 19 and 20 points
pub type CoreValues = [Option<[f64; 6]>; 4];

/// From the client, in bp unless said. Names are Korean.
#[derive(Deserialize)]
pub struct Weights {
    pub base: f64,
    pub level: HashMap<String, f64>,
    pub stat_point: f64,
    pub special_point: f64,
    /// by the first rank's card set, then rank
    pub cards: ByRole<HashMap<String, Vec<f64>>>,
    /// full, half or small
    pub engraving: ByRole<HashMap<String, String>>,
    /// by slot level, then relic step
    pub engraving_bp: HashMap<String, [[f64; 5]; 8]>,
    pub gems: [f64; 12],
    pub nodes: Nodes,
    pub cores: ByRole<HashMap<String, CoreValues>>,
    /// Chaos cores that give stats
    pub core_stats: HashMap<String, HashMap<String, CoreValues>>,
    /// by grade, then phase
    pub infusion: BySlot<InfusionBp>,
    /// CP, and CP per million of power
    pub orbs: HashMap<String, [f64; 2]>,
}

/// by level from 0
#[derive(Deserialize)]
pub struct Nodes {
    pub attack: Vec<f64>,
    pub additional: Vec<f64>,
    pub boss: Vec<f64>,
    pub ally_damage: Vec<f64>,
    pub brand: Vec<f64>,
    pub ally_attack: Vec<f64>,
}

#[derive(Deserialize)]
pub struct InfusionBp {
    pub skill_power: [[f64; 11]; 5],
    pub skill_damage: [[f64; 11]; 5],
}

#[derive(Deserialize, Clone, Copy)]
pub struct Price {
    pub price: f64,
    pub low: f64,
    pub high: f64,
}

#[derive(Deserialize)]
pub struct Prices {
    /// gold for 100 crystals
    pub crystals: f64,
    pub materials: HashMap<String, Price>,
    /// skill gems by level from 1
    pub gems: [Price; 12],
    /// by slot, then grade from 1
    pub scrolls: HashMap<String, [Price; 6]>,
    /// relic engraving books, by Korean name
    pub books: HashMap<String, Price>,
    /// uncut
    pub astrogems: HashMap<String, Price>,
}
