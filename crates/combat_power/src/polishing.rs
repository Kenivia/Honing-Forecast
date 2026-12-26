//! Polishing with owned things only. A step takes an unpolished copy and gold, gives +5 item level for sure and on
//! ancient gear opens a line at its place. A reroll takes a tuning stone of the piece's kind and gold and draws
//! the place's line anew; a flashed place stays at the best value.
//!
//! Stones of a kind are shared by its lines. Each line is solved alone, exactly, with a price per stone on top of
//! the gold; the price is the least at which the expected use of all lines fits what is left, found again after
//! every reroll, and the line with the most to gain is rerolled. One line alone is exact.
//!
//! To choose, gains are ln CP against the state the `Pool` was made in, taken as adding up over lines (exact for
//! one line); what the policy comes to is scored on whole CP.
use crate::character::{ACCESSORIES, ARMOUR, Character, TREASURES};
use crate::cp::Part;
use crate::parts;
use crate::system::Rest;
use crate::tables::Role;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct File {
    polishing: Tables,
    base_stats: Base,
}

#[derive(Deserialize)]
struct Tables {
    weapon_types: Vec<String>,
    gold: HashMap<String, Value>,
    reroll: Reroll,
    lines_1_2_4: Lines,
    lines_3_5: Lines,
}

#[derive(Deserialize)]
struct Reroll {
    gold: HashMap<String, f64>,
}

/// values are [low, high, flash]
#[derive(Deserialize)]
struct Lines {
    chance_pct: HashMap<String, f64>,
    weapon_types: HashMap<String, [f64; 3]>,
    other: HashMap<String, [f64; 3]>,
}

#[derive(Deserialize)]
struct Base {
    weapon_power_at_1680: HashMap<String, f64>,
    main_stat_at_1675: HashMap<String, f64>,
}

static FILE: LazyLock<File> = LazyLock::new(|| {
    let json = include_str!(concat!(
        env!("HF_ROOT"),
        "/research/combat-power-gate/data/tables.json"
    ));
    serde_json::from_str(json).unwrap()
});

/// base stat per 5 item levels (tables.json, base_stats.rule)
const PER_STEP: f64 = 1.02834;
const ANCIENT: usize = 1800;
const FLASH: f64 = 0.05;
/// stone prices tried, besides none
const PRICE_STEPS: usize = 60;

/// stones by kind: weapon, armour, treasure, accessory
pub const STONES: [&[&str]; 4] = [&["weapon", "vambrace"], &ARMOUR, &TREASURES, &ACCESSORIES];

pub fn stone_kind(slot: &str) -> usize {
    STONES.iter().position(|s| s.contains(&slot)).unwrap()
}

fn side(slot: &str) -> &'static str {
    match FILE.polishing.weapon_types.iter().any(|s| s == slot) {
        true => "weapon_types",
        false => "other",
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    WeaponPct,
    FlatAttack,
    MainStat,
    Special,
    /// mana, HP, stagger
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Line {
    pub kind: Kind,
    pub value: f64,
    pub flash: bool,
}

/// an opened line of a piece, place 1-5
#[derive(Clone, PartialEq, Debug)]
pub struct Opened {
    pub slot: String,
    pub place: usize,
    pub line: Line,
}

fn lines_at(place: usize) -> &'static Lines {
    match place {
        3 | 5 => &FILE.polishing.lines_3_5,
        _ => &FILE.polishing.lines_1_2_4,
    }
}

fn named(name: &str) -> Kind {
    match name {
        "weapon_power_pct" => Kind::WeaponPct,
        "flat_attack" => Kind::FlatAttack,
        "main_stat" => Kind::MainStat,
        "special" => Kind::Special,
        _ => Kind::Nothing,
    }
}

impl Opened {
    /// from a page's [kind, value]; a flash is known by its value
    pub fn shown(role: Role, slot: &str, place: usize, name: &str, value: f64) -> Opened {
        let special = match role {
            Role::Dps => ["extreme", "mastery"],
            Role::Support => ["blessing", "stigma"],
        };
        let name = if special.contains(&name) {
            "special"
        } else {
            name
        };
        let kind = named(name);
        let table = lines_at(place);
        let values = match side(slot) {
            "weapon_types" => &table.weapon_types,
            _ => &table.other,
        };
        let flash = values.get(name).is_some_and(|v| value >= v[2] - 1e-9);
        let line = Line { kind, value, flash };
        Opened {
            slot: slot.to_string(),
            place,
            line,
        }
    }
}

/// what a fresh line can come to at a place, and its chances: from an unflashed place, and from a flashed one.
/// Six even values from low to high, cut off as shown (official page). No-CP kinds are one, with no value.
pub fn draws(slot: &str, place: usize) -> (Vec<Line>, [Vec<f64>; 2]) {
    let table = lines_at(place);
    let values = match side(slot) {
        "weapon_types" => &table.weapon_types,
        _ => &table.other,
    };
    let (mut lines, mut p) = (vec![], [vec![], vec![]]);
    let mut add = |line: Line, fresh: f64, flashed: f64| {
        lines.push(line);
        p[0].push(fresh);
        p[1].push(flashed);
    };
    let mut names: Vec<&String> = table.chance_pct.keys().collect();
    names.sort();
    let mut nothing = 0.0;
    for name in names {
        let chance = table.chance_pct[name] / 100.0;
        let kind = named(name);
        if kind == Kind::Nothing {
            nothing += chance;
            continue;
        }
        let [low, high, best] = values[name];
        let unit = if kind == Kind::WeaponPct { 100.0 } else { 1.0 };
        let line = |value, flash| Line { kind, value, flash };
        add(line(best, true), chance * FLASH, chance);
        for k in 0..6 {
            let value = ((low + k as f64 * (high - low) / 5.0) * unit + 1e-6).floor() / unit;
            add(line(value, false), chance * (1.0 - FLASH) / 6.0, 0.0);
        }
    }
    let line = |flash| Line {
        kind: Kind::Nothing,
        value: 0.0,
        flash,
    };
    add(line(true), nothing * FLASH, nothing);
    add(line(false), nothing * (1.0 - FLASH), 0.0);
    (lines, p)
}

/// gold of a reroll
pub fn reroll_gold(slot: &str) -> f64 {
    FILE.polishing.reroll.gold[side(slot)]
}

/// Whether a line can't be rerolled any more: a flash of the best kind its place has. That the best kind is the
/// rarest is taken from the notice's words, not checked.
pub fn is_best(line: &Opened) -> bool {
    let best = match line.place {
        3 | 5 => Kind::Special,
        _ => Kind::WeaponPct,
    };
    line.line.flash && line.line.kind == best
}

/// what a line adds; special points are summed apart
fn amount(line: Line) -> Part {
    match line.kind {
        Kind::WeaponPct => Part {
            weapon_pct: line.value,
            ..Part::default()
        },
        Kind::FlatAttack => parts::amount(parts::Kind::FlatAttack, line.value),
        Kind::MainStat => parts::amount(parts::Kind::MainStat, line.value),
        _ => Part::default(),
    }
}

/// all lines together, as `Character::polishing` counts them
pub fn lines_part(lines: &[Opened]) -> Part {
    let points: f64 = (lines.iter())
        .filter(|l| l.line.kind == Kind::Special)
        .map(|l| l.line.value)
        .sum();
    parts::special(points) + lines.iter().map(|l| amount(l.line)).sum()
}

#[derive(Clone)]
pub struct State {
    /// everything but the opened lines
    others: Part,
    pub orb: f64,
    pub lines: Vec<Opened>,
    /// by kind, as `STONES`
    pub stones: [usize; 4],
}

impl State {
    /// `total` has these lines in it
    pub fn new(total: Part, orb: f64, lines: Vec<Opened>, stones: [usize; 4]) -> State {
        State {
            others: total - lines_part(&lines),
            orb,
            lines,
            stones,
        }
    }

    pub fn part(&self) -> Part {
        self.others + lines_part(&self.lines)
    }

    pub fn ln_cp(&self) -> f64 {
        self.part().cp(self.orb).ln()
    }
}

/// the lines' outcomes at one of the two sets of places, in gold
#[derive(Default)]
struct Odds {
    lines: Vec<Line>,
    worth: Vec<f64>,
    p: [Vec<f64>; 2],
}

/// by stones left and whether the place has flashed: the value of rerolling once more and going on at best, and
/// the stones that then go
struct Solved {
    value: Vec<[f64; 2]>,
    uses: Vec<[f64; 2]>,
}

impl Odds {
    fn solve(&self, cost: f64, stones: usize) -> Solved {
        let mut value = vec![[f64::NEG_INFINITY; 2]];
        let mut uses = vec![[0.0; 2]];
        for m in 1..=stones {
            let (mut v, mut u) = ([-cost; 2], [1.0; 2]);
            for f in 0..2 {
                for (i, line) in self.lines.iter().enumerate() {
                    let (p, to) = (self.p[f][i], line.flash as usize);
                    let on = value[m - 1][to];
                    if self.worth[i] < on {
                        v[f] += p * on;
                        u[f] += p * uses[m - 1][to];
                    } else {
                        v[f] += p * self.worth[i];
                    }
                }
            }
            value.push(v);
            uses.push(u);
        }
        Solved { value, uses }
    }
}

/// The rerolls of one kind of stone at G gold per 1% CP.
pub struct Pool {
    /// places 1, 2, 4 and places 3, 5
    odds: [Odds; 2],
    /// gold of a reroll
    pub gold: f64,
    /// 100 G
    scale: f64,
    /// everything but the opened lines, and what a line's gain is taken on
    others: Part,
    base: Part,
    orb: f64,
    /// whether special lines are worth anything
    special: bool,
    prices: Vec<f64>,
    /// by price, then places
    solved: Vec<[Solved; 2]>,
}

impl Pool {
    pub fn new(state: &State, kind: usize, g: f64, special: bool) -> Pool {
        let slot = STONES[kind][0];
        let stones = state.stones[kind];
        let mut pool = Pool {
            odds: Default::default(),
            gold: FILE.polishing.reroll.gold[side(slot)],
            scale: 100.0 * g,
            others: state.others,
            base: match state
                .lines
                .iter()
                .filter(|l| stone_kind(&l.slot) == kind)
                .count()
            {
                1 => {
                    let rest = state.lines.iter().filter(|l| stone_kind(&l.slot) != kind);
                    state.others + lines_part(&rest.cloned().collect::<Vec<_>>())
                }
                _ => state.part(),
            },
            orb: state.orb,
            special,
            prices: vec![0.0],
            solved: vec![],
        };
        for (class, place) in [1, 3].into_iter().enumerate() {
            let (lines, p) = draws(slot, place);
            let worth = lines.iter().map(|l| pool.worth(*l)).collect();
            pool.odds[class] = Odds { lines, worth, p };
        }
        let most = pool.odds.iter().flat_map(|o| &o.worth);
        let most = most.fold(0.0_f64, |a, b| a.max(*b));
        let steps =
            (0..=PRICE_STEPS).map(|k| most * 1e-4_f64.powf(1.0 - k as f64 / PRICE_STEPS as f64));
        pool.prices.extend(steps);
        pool.solved = (pool.prices.iter())
            .map(|price| [0, 1].map(|class| pool.odds[class].solve(pool.gold + price, stones)))
            .collect();
        pool
    }

    /// gold that a line is worth
    pub fn worth(&self, line: Line) -> f64 {
        let part = match line.kind {
            Kind::Special if self.special => parts::special(line.value),
            _ => amount(line),
        };
        self.scale * ((self.base + part).cp(self.orb) / self.base.cp(self.orb)).ln()
    }

    /// gold that the whole state with these lines is worth
    fn score(&self, lines: &[Opened]) -> f64 {
        let mut part = self.others + lines_part(lines);
        if !self.special {
            let points = lines.iter().filter(|l| l.line.kind == Kind::Special);
            part = part - parts::special(points.map(|l| l.line.value).sum());
        }
        self.scale * part.cp(self.orb).ln()
    }

    fn at(&self, line: &Opened) -> (usize, f64, usize) {
        let class = matches!(line.place, 3 | 5) as usize;
        (class, self.worth(line.line), line.line.flash as usize)
    }

    /// The line to reroll next, of those given that are of this kind, with this many stones left.
    pub fn next(&self, lines: &[Opened], kind: usize, left: usize) -> Option<usize> {
        if left == 0 {
            return None;
        }
        let mine: Vec<_> = (lines.iter().enumerate())
            .filter(|(_, l)| stone_kind(&l.slot) == kind)
            .map(|(i, l)| (i, self.at(l)))
            .collect();
        let fits = |k: usize| {
            let used: f64 = (mine.iter())
                .map(|(_, (class, worth, f))| {
                    let s = &self.solved[k][*class];
                    if *worth < s.value[left][*f] {
                        s.uses[left][*f]
                    } else {
                        0.0
                    }
                })
                .sum();
            used <= left as f64 + 1e-9
        };
        // the last price at which it doesn't fit, so that no stone is left over for nothing
        let (mut low, mut high) = (0, self.prices.len());
        while low < high {
            let mid = (low + high) / 2;
            if fits(mid) {
                high = mid;
            } else {
                low = mid + 1;
            }
        }
        let k = low.saturating_sub(1);
        (mine.iter())
            .map(|(i, (class, worth, f))| (*i, self.solved[k][*class].value[left][*f] - worth))
            .filter(|(_, gain)| *gain > 1e-9)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// No policy gains more gold than this on average: each line alone, the stones bought at a price.
    pub fn bound(&self, lines: &[Opened], kind: usize, stones: usize) -> f64 {
        let mine = lines.iter().filter(|l| stone_kind(&l.slot) == kind);
        let mine: Vec<_> = mine.map(|l| self.at(l)).collect();
        (self.prices.iter().zip(&self.solved))
            .map(|(price, solved)| {
                let gains = mine
                    .iter()
                    .map(|(class, worth, f)| (solved[*class].value[stones][*f] - worth).max(0.0));
                stones as f64 * price + gains.sum::<f64>()
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// Mean and standard error of the gold gained over `runs`, choosing by this pool and scored by `truth`
    /// (which differs when this one is wrong about what lines are worth).
    pub fn play(
        &self,
        truth: &Pool,
        lines: &[Opened],
        kind: usize,
        stones: usize,
        runs: usize,
        seed: u64,
    ) -> (f64, f64) {
        let (mut sum, mut squares) = (0.0, 0.0);
        for run in 0..runs {
            let mut rng = StdRng::seed_from_u64(seed.wrapping_add(run as u64));
            let mut now = lines.to_vec();
            let mut paid = 0.0;
            let mut left = stones;
            while let Some(i) = self.next(&now, kind, left) {
                let class = matches!(now[i].place, 3 | 5) as usize;
                let odds = &truth.odds[class];
                let p = &odds.p[now[i].line.flash as usize];
                let mut x: f64 = rng.random();
                let mut o = 0;
                while o + 1 < p.len() && x >= p[o] {
                    x -= p[o];
                    o += 1;
                }
                // the last outcome is not reachable from a flashed place
                while p[o] == 0.0 {
                    o -= 1;
                }
                paid += truth.gold;
                now[i].line = odds.lines[o];
                left -= 1;
            }
            let gained = truth.score(&now) - truth.score(lines) - paid;
            sum += gained;
            squares += gained * gained;
        }
        let mean = sum / runs as f64;
        let var = (squares / runs as f64 - mean * mean).max(0.0);
        (mean, (var / runs as f64).sqrt())
    }
}

/// The gold per 1% CP that a `Rest` comes to over the next 1% CP: how the stones are used against it.
pub fn price_of(rest: &Rest, ln_cp: f64) -> f64 {
    let span = 1.01_f64.ln();
    (rest.at(ln_cp) - rest.at(ln_cp + span)) / (100.0 * span)
}

pub struct Solution {
    /// gold the stones save on average, rerolls paid
    pub value: f64,
    /// by stone kind, the line of the state to reroll now
    pub next: [Option<usize>; 4],
}

/// The stones are used at the gold per 1% CP that the rest comes to (`price_of`). `runs` of the policy give the
/// value; one line of a kind needs none.
pub fn solve(state: &State, rest: &Rest, runs: usize) -> Solution {
    let g = price_of(rest, state.ln_cp());
    let mut value = 0.0;
    let next = [0, 1, 2, 3].map(|kind| {
        let pool = Pool::new(state, kind, g, true);
        let stones = state.stones[kind];
        let mine = state.lines.iter().filter(|l| stone_kind(&l.slot) == kind);
        let mine: Vec<_> = mine.collect();
        value += match mine[..] {
            [] => 0.0,
            [one] => {
                let (class, worth, f) = pool.at(one);
                (pool.solved[0][class].value[stones][f] - worth).max(0.0)
            }
            _ => pool.play(&pool, &state.lines, kind, stones, runs, 1).0,
        };
        pool.next(&state.lines, kind, stones)
    });
    Solution { value, next }
}

/// one step of one piece with an owned copy
#[derive(Clone)]
pub struct CopyStep {
    pub slot: &'static str,
    /// the step taken, 1-5
    pub place: usize,
    pub gold: f64,
    /// what +5 item level adds, for sure
    pub part: Part,
    /// ln CP gained by it, and on average by the line it opens (before any reroll), each against the character as it is
    pub gain: f64,
    pub line_gain: f64,
    /// whether it opens a line
    pub opens: bool,
}

/// Every step still open to each piece of a character, by the item level its pages show. A fully polished piece of
/// one grade reads as an unpolished one of the next.
pub fn steps(c: &Character) -> Vec<CopyStep> {
    let (total, orb) = (c.total(), c.orb());
    let ln = |p: Part| p.cp(orb).ln();
    let mut all = vec![];
    for slot in STONES.into_iter().flatten().copied() {
        let ilvl = c.slots[slot].0;
        // Part 1 leftovers and Esther weapons
        if !(1675..=1825).contains(&ilvl) {
            continue;
        }
        let (grade, done) = match ilvl >= ANCIENT {
            true => ("ancient", (ilvl - ANCIENT) / 5),
            false => (
                ["uncommon", "rare", "epic", "legendary", "relic"][(ilvl - 1675) / 25],
                (ilvl - 1675) % 25 / 5,
            ),
        };
        // the two lowest grades cost silver only
        let gold =
            (FILE.polishing.gold.get(grade)).map_or(0.0, |g| g[side(slot)].as_f64().unwrap());
        let base = &FILE.base_stats;
        let at = |level: usize| {
            let grown = |from: f64| PER_STEP.powf((level as f64 - from) / 5.0);
            match base.weapon_power_at_1680.get(slot) {
                Some(x) => Part {
                    weapon_power: x * grown(1680.0),
                    ..Part::default()
                },
                None => Part {
                    main_stat: base.main_stat_at_1675[slot.trim_end_matches(['1', '2'])]
                        * grown(1675.0),
                    ..Part::default()
                },
            }
        };
        for place in done + 1..=5 {
            let level = ilvl + 5 * (place - done);
            let part = at(level) - at(level - 5);
            let line_gain = if grade == "ancient" {
                let (lines, p) = draws(slot, place);
                let lines = lines.iter().zip(&p[0]);
                lines
                    .map(|(l, p)| {
                        let line = match l.kind {
                            Kind::Special => parts::special(l.value),
                            _ => amount(*l),
                        };
                        p * (ln(total + line) - ln(total))
                    })
                    .sum()
            } else {
                0.0
            };
            all.push(CopyStep {
                slot,
                place,
                gold,
                part,
                gain: ln(total + part) - ln(total),
                line_gain,
                opens: grade == "ancient",
            });
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a round state of about the level the game starts at
    fn state(lines: Vec<Opened>, stones: usize) -> State {
        let gear = Part {
            main_stat: 2_000_000.0,
            weapon_power: 500_000.0,
            ..Part::default()
        };
        State::new(gear + lines_part(&lines), 0.0, lines, [stones; 4])
    }

    fn open(slot: &str, place: usize, name: &str, value: f64) -> Opened {
        Opened::shown(Role::Dps, slot, place, name, value)
    }

    #[test]
    fn chances_sum_to_one() {
        for slot in ["weapon", "helmet", "relic", "ring1"] {
            for place in 1..=5 {
                let (lines, p) = draws(slot, place);
                for f in 0..2 {
                    assert!((p[f].iter().sum::<f64>() - 1.0).abs() < 1e-12);
                }
                // a flashed place only gives flashes
                assert!(lines.iter().zip(&p[1]).all(|(l, p)| l.flash || *p == 0.0));
            }
        }
        let flat = draws("helmet", 1).0;
        let flat: Vec<f64> = (flat.iter())
            .filter(|l| l.kind == Kind::FlatAttack && !l.flash)
            .map(|l| l.value)
            .collect();
        assert_eq!(flat, [200.0, 240.0, 280.0, 320.0, 360.0, 400.0]);
    }

    /// best gold from here by trying everything
    fn brute(pool: &Pool, class: usize, worth: f64, flash: usize, stones: usize) -> f64 {
        if stones == 0 {
            return worth;
        }
        let odds = &pool.odds[class];
        let on: f64 = (0..odds.lines.len())
            .filter(|i| odds.p[flash][*i] > 0.0)
            .map(|i| {
                let to = odds.lines[i].flash as usize;
                odds.p[flash][i] * brute(pool, class, odds.worth[i], to, stones - 1)
            })
            .sum();
        worth.max(on - pool.gold)
    }

    #[test]
    fn one_line_matches_brute_force() {
        for (slot, place) in [("weapon", 3), ("helmet", 1)] {
            for g in [3e3, 1e6] {
                let line = open(slot, place, "flat_attack", 200.0);
                let s = state(vec![line.clone()], 4);
                let pool = Pool::new(&s, stone_kind(slot), g, true);
                let (class, worth, f) = pool.at(&line);
                for n in 1..=4 {
                    let dp = pool.solved[0][class].value[n][f].max(worth);
                    let by_hand = brute(&pool, class, worth, f, n);
                    assert!((dp - by_hand).abs() < 1e-6, "{dp} {by_hand}");
                }
            }
        }
    }

    /// Gold gained from every state of up to 3 lines with every stone count: the best, and the policy's.
    fn exact(pool: &Pool, lines: &[Opened], kind: usize, stones: usize) -> (f64, f64) {
        let odds: Vec<&Odds> = (lines.iter().map(|l| &pool.odds[pool.at(l).0])).collect();
        // each line's states: every outcome, and last the one it starts from
        let size: Vec<usize> = odds.iter().map(|o| o.lines.len() + 1).collect();
        let all: usize = size.iter().product();
        let line = |l: usize, i: usize| *odds[l].lines.get(i).unwrap_or(&lines[l].line);
        let digits = |mut s: usize| -> Vec<usize> {
            size.iter()
                .map(|n| {
                    let d = s % n;
                    s /= n;
                    d
                })
                .collect()
        };
        let total: Vec<f64> = (0..all)
            .map(|s| {
                let d = digits(s);
                (0..lines.len()).map(|l| pool.worth(line(l, d[l]))).sum()
            })
            .collect();
        let (mut best, mut ours) = (total.clone(), total.clone());
        for m in 1..=stones {
            let (mut next_best, mut next_ours) = (total.clone(), total.clone());
            for s in 0..all {
                let d = digits(s);
                let now: Vec<Opened> = (0..lines.len())
                    .map(|l| Opened {
                        line: line(l, d[l]),
                        ..lines[l].clone()
                    })
                    .collect();
                let choice = pool.next(&now, kind, m);
                let mut step = 1;
                for l in 0..lines.len() {
                    let p = &odds[l].p[line(l, d[l]).flash as usize];
                    let mean = |v: &[f64]| -> f64 {
                        let to = |i| v[s - d[l] * step + i * step];
                        (0..p.len()).map(|i| p[i] * to(i)).sum::<f64>() - pool.gold
                    };
                    next_best[s] = next_best[s].max(mean(&best));
                    if choice == Some(l) {
                        next_ours[s] = mean(&ours);
                    }
                    step *= size[l];
                }
            }
            (best, ours) = (next_best, next_ours);
        }
        let start = all - 1;
        (best[start] - total[start], ours[start] - total[start])
    }

    #[test]
    fn policy_against_the_exact_best() {
        let cases = [
            vec![
                open("weapon", 1, "flat_attack", 600.0),
                open("weapon", 3, "mana", 24.0),
            ],
            vec![
                open("helmet", 3, "extreme", 5.0),
                open("chest", 5, "flat_attack", 200.0),
            ],
            vec![
                open("necklace", 1, "flat_attack", 200.0),
                open("ring1", 2, "mana", 3.0),
                open("ring2", 3, "weapon_power_pct", 0.26),
            ],
        ];
        for lines in cases {
            let kind = stone_kind(&lines[0].slot);
            for g in [1e5, 1e6] {
                for n in [1, 3, 10, 30] {
                    let s = state(lines.clone(), n);
                    let pool = Pool::new(&s, kind, g, true);
                    let (best, ours) = exact(&pool, &lines, kind, n);
                    let bound = pool.bound(&lines, kind, n);
                    let loss = if best > 0.0 { 1.0 - ours / best } else { 0.0 };
                    println!(
                        "{} {} lines, G {g}, {n} stones: best {best:.0}, policy {ours:.0}, \
                         loss {:.3}%, bound {bound:.0}",
                        lines[0].slot,
                        lines.len(),
                        100.0 * loss
                    );
                    assert!(ours <= best + 1e-6 && best <= bound + 1e-6);
                    assert!(loss < 0.05);
                }
            }
        }
    }

    #[test]
    fn solve_takes_a_rest() {
        let s = state(vec![open("relic", 1, "mana", 24.0)], 5);
        let price = solve(&s, &Rest::Price(1e6), 0);
        let c = s.ln_cp();
        let stairs = Rest::stairs(vec![(c - 1.0, 2e6), (c + 0.005, 1e6), (c + 0.02, 0.0)]);
        let target = solve(&s, &stairs, 0);
        assert_eq!(price.next[2], Some(0));
        assert!(price.value > 0.0 && target.value > 0.0);
    }
}
