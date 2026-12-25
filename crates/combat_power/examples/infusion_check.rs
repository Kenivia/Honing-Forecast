//! Infusion: speed, what `Keep::Now` loses, simulation, the policy in numbers and two slots together:
//! `cargo run --release -p hf-cp --example infusion_check -- [time|sim|policy|policy2|support|marginal|scrolls|quick|two]`
use hf_cp::character::Character;
use hf_cp::cp::Part;
use hf_cp::infusion::{Action, Chain, Keep, SETS, Solved};
use hf_cp::parts::{self, Kind, Line};
use hf_cp::system::{Market, Rest};
use hf_cp::tables::{Role, TABLES};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use rayon::prelude::*;
use std::time::Instant;

const FILE: &str = concat!(
    env!("HF_ROOT"),
    "/research/combat-power-gate/data/characters.json"
);
const GS: [f64; 5] = [1e5, 3e5, 1e6, 3e6, 1e7];
const SLOTS: [(&str, Option<&str>); 4] = [
    ("relic", None),
    ("necklace", Some("necklace")),
    ("earring1", Some("earring")),
    ("ring1", Some("ring")),
];

/// the character of the median CP
fn mid(role: Role) -> Character {
    let mut all = Character::read(&std::fs::read_to_string(FILE).unwrap());
    all.retain(|c| c.role() == role && c.esther == 0);
    all.sort_by(|a, b| a.cp.total_cmp(&b.cp));
    all.swap_remove(all.len() / 2)
}

struct Setup {
    others: Part,
    orb: f64,
    treasure: bool,
    kind: Option<&'static str>,
}

fn setup(c: &Character, (slot, kind): (&str, Option<&'static str>)) -> Setup {
    let treasure = Character::treasure(slot);
    let (phase, lines) = c.infused(slot);
    Setup {
        others: c.total() - parts::infusion(treasure, phase, &lines),
        orb: c.orb(),
        treasure,
        kind,
    }
}

impl Setup {
    fn chain(&self, rest: &Rest) -> Chain {
        let market = Market::korea();
        Chain::slot(
            self.treasure,
            self.kind,
            &market,
            self.others,
            self.orb,
            rest,
        )
    }
}

/// %CP of a ln CP over that with nothing on the slot
fn gain(chain: &Chain, worth: f64) -> f64 {
    100.0 * (worth - chain.worth[0][SETS.nothing()]).exp_m1()
}

fn name(set: usize) -> String {
    let one = |Line(kind, grade): &Line| match kind {
        Kind::SkillPower => format!("SP{}", grade + 1),
        Kind::SkillDamage => format!("SD{}", grade + 1),
        Kind::FlatAttack => format!("ATK{}", grade + 1),
        Kind::MainStat => format!("MS{}", grade + 1),
        Kind::None => "-".into(),
    };
    SETS.lines[set]
        .iter()
        .map(one)
        .collect::<Vec<_>>()
        .join("/")
}

fn time(c: &Character) {
    println!("## exact solve, Keep::Best against Keep::Now");
    for slot in [SLOTS[0], SLOTS[3]] {
        let s = setup(c, slot);
        for g in GS {
            let chain = s.chain(&Rest::Price(g));
            let run = |keep| {
                let t = Instant::now();
                let solved = chain.solve(keep);
                (solved, 1e3 * t.elapsed().as_secs_f64())
            };
            let ((best, tb), (now, tn)) = (run(Keep::Best), run(Keep::Now));
            // the most any state loses, over those whose value is comparable
            let mut worst: f64 = 0.0;
            for p in 1..=11 {
                let counts = chain.rise.get(p - 1).map_or(1, |r| r.0);
                for x in 0..counts {
                    for set in 0..SETS.lines.len() {
                        worst = worst.max(best.value(p, x, set) - now.value(p, x, set));
                    }
                }
            }
            let start = best.value(1, 0, SETS.nothing());
            let lost = start - now.value(1, 0, SETS.nothing());
            let spent = best.stats(1, 0, SETS.nothing()).gold;
            println!(
                "{:8} G {g:>8.0}: Best {tb:5.1} ms ({} passes), Now {tn:5.1} ms; Now loses {lost:.2} gold from nothing (mean spent {spent:.0}), at most {worst:.0} in any state",
                slot.0, best.passes,
            );
        }
    }
}

/// the same against targets
fn keep_stairs(c: &Character) {
    println!("## Keep::Now against Keep::Best with a target (6 stairs), from nothing");
    for (i, g, pct) in [(0, 1e6, 2.0), (0, 3e6, 6.0), (3, 3e6, 2.5), (3, 1e7, 3.5)] {
        let s = setup(c, SLOTS[i]);
        let chain = s.chain(&target(&s, g, pct, 6));
        let [best, now] =
            [Keep::Best, Keep::Now].map(|k| chain.solve(k).value(1, 0, SETS.nothing()));
        println!(
            "{:8} +{pct}% at {g:.0}: value {best:.0}, Now loses {:.2} gold",
            SLOTS[i].0,
            best - now
        );
    }
}

/// lines rolled one by one, xp counted as such, only the policy taken from the solve
fn play(
    rng: &mut StdRng,
    s: &Setup,
    solved: &Solved,
    start: (usize, [Line; 3]),
    rest: &Rest,
) -> (f64, f64, f64) {
    let t = &TABLES.infusion;
    let prices = &Market::korea();
    let core = prices.materials[if s.treasure { 6 } else { 5 }];
    let cost = 10.0 * core + if s.treasure { 3000.0 } else { 1000.0 };
    let (mut phase, mut lines) = start;
    let (mut xp, mut count, mut gold, mut infusions) = (0, 0, 0.0, 0.0);
    let roll = |rng: &mut StdRng| {
        let mut x = rng.random_range(0.0..100.0);
        let mut kind = Kind::None;
        for (k, n) in [
            (Kind::SkillPower, "skill_power"),
            (Kind::SkillDamage, "skill_damage"),
            (Kind::FlatAttack, "flat_attack"),
            (Kind::MainStat, "main_stat"),
        ] {
            if x < t.kind_pct[n] {
                kind = k;
                break;
            }
            x -= t.kind_pct[n];
        }
        let mut y = rng.random_range(0.0..100.0);
        let mut grade = 0;
        while grade < 4 && y >= t.grade_pct_low_to_high[grade] {
            y -= t.grade_pct_low_to_high[grade];
            grade += 1;
        }
        Line(kind, grade)
    };
    loop {
        let set = SETS.of(&lines);
        match solved.action(phase, count, set) {
            Action::Stop => break,
            Action::Scroll(_) => {
                // the one scroll the solve found best
                let Action::Scroll(k) = solved.action(phase, count, set) else {
                    unreachable!()
                };
                let scroll = &TABLES.scrolls.accessory[k];
                gold += prices.scrolls[s.kind.unwrap()][scroll.grade - 1];
                (phase, lines, xp, count) = (scroll.phase, scroll.lines, 0, 0);
            }
            Action::Infuse => {
                gold += cost;
                infusions += 1.0;
                let new = [roll(rng), roll(rng), roll(rng)];
                if phase < 11 {
                    xp += t.phase.infusion_xp[phase - 1];
                    count += 1;
                    let instant =
                        rng.random::<f64>() * 100.0 < t.phase.infusion_instant_pct[phase - 1];
                    if instant || xp >= t.phase.xp_needed_from_phase_1[phase - 1] {
                        (phase, xp, count) = (phase + 1, 0, 0);
                    }
                }
                if solved.keep(phase, count, set, SETS.of(&new)) != set {
                    lines = new;
                }
            }
        }
    }
    let cp = (s.others + parts::infusion(s.treasure, phase, &lines)).cp(s.orb);
    (-rest.at(cp.ln()), gold, infusions)
}

fn simulate(label: &str, s: &Setup, rest: &Rest, keep: Keep, plays: usize) {
    let chain = s.chain(rest);
    let solved = chain.solve(keep);
    let start = (1, [Line(Kind::None, 0); 3]);
    let set = SETS.nothing();
    let stats = solved.stats(1, 0, set);
    let chunks = 64;
    let sums = (0..chunks)
        .into_par_iter()
        .map(|i| {
            let mut rng = StdRng::seed_from_u64(i as u64 + 1);
            let mut sum = [0.0f64; 6];
            for _ in 0..plays / chunks {
                let (end, gold, infusions) = play(&mut rng, s, &solved, start, rest);
                for (j, v) in [end - gold, gold, infusions].into_iter().enumerate() {
                    sum[2 * j] += v;
                    sum[2 * j + 1] += v * v;
                }
            }
            sum
        })
        .reduce(|| [0.0; 6], |a, b| std::array::from_fn(|i| a[i] + b[i]));
    let n = (plays / chunks * chunks) as f64;
    let of = |j: usize| {
        let mean = sums[2 * j] / n;
        (mean, ((sums[2 * j + 1] / n - mean * mean) / n).sqrt())
    };
    let show = |what: &str, exact: f64, (mean, se): (f64, f64)| {
        format!(
            "{what} {exact:.0} / {mean:.0} ± {se:.0} ({:+.1} se)",
            (mean - exact) / se.max(1e-9)
        )
    };
    println!(
        "{label}: {}; {}; {}; stats pass stop - gold {:.0}",
        show("value", solved.value(1, 0, set), of(0)),
        show("gold", stats.gold, of(1)),
        show("infusions", stats.infusions, of(2)),
        stats.stop - stats.gold,
    );
}

/// stairs of a target `pct` %CP above nothing, the way there costing g a 1%
fn target(s: &Setup, g: f64, pct: f64, stairs: usize) -> Rest {
    let base = s.chain(&Rest::Price(0.0)).worth[0][SETS.nothing()];
    let to = pct / 100.0;
    let at = |i: usize| {
        let done = to * i as f64 / stairs as f64;
        (base + done, 100.0 * g * (to - done))
    };
    Rest::stairs((0..=stairs).map(at).collect())
}

fn sim(c: &Character) {
    println!("## simulation: exact / simulated mean ± standard error");
    for (slot, g) in [(0, 1e6), (0, 1e7), (3, 3e5), (3, 3e6), (1, 1e7)] {
        let s = setup(c, SLOTS[slot]);
        let label = format!("{:8} Price {g:.0}", SLOTS[slot].0);
        simulate(&label, &s, &Rest::Price(g), Keep::Best, 128_000);
    }
    for (slot, g, pct, stairs) in [(3, 1e7, 3.5, 6), (0, 3e6, 3.0, 6)] {
        let s = setup(c, SLOTS[slot]);
        let label = format!("{:8} Stairs {stairs} to +{pct}% at {g:.0}", SLOTS[slot].0);
        simulate(&label, &s, &target(&s, g, pct, stairs), Keep::Best, 128_000);
    }
}

/// value of infusing once from nothing and going on as solved
fn infuse_first(chain: &Chain, solved: &Solved) -> f64 {
    let nothing = SETS.nothing();
    let (n, q) = chain.rise[0];
    assert!(n > 1);
    let on: f64 = (0..SETS.lines.len())
        .map(|new| {
            let at = |p, x| solved.value(p, x, solved.keep(p, x, nothing, new));
            SETS.prob[new] * (q * at(2, 0) + (1.0 - q) * at(1, 1))
        })
        .sum();
    on - chain.cost
}

/// the stop rule at a phase: the least line %CP to stop at, and whether it is a clean threshold
fn threshold(chain: &Chain, solved: &Solved, p: usize, x: usize) -> String {
    let nothing = SETS.nothing();
    let lines = |s: usize| 100.0 * (chain.worth[p - 1][s] - chain.worth[p - 1][nothing]).exp_m1();
    let (mut stop, mut on) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut stopping = 0.0;
    let mut scroll = 0;
    for s in 0..SETS.lines.len() {
        match solved.action(p, x, s) {
            Action::Stop => {
                stop = stop.min(lines(s));
                stopping += SETS.prob[s];
            }
            Action::Infuse => on = on.max(lines(s)),
            Action::Scroll(_) => scroll += 1,
        }
    }
    let scroll = if scroll > 0 { " (+scroll)" } else { "" };
    if stop == f64::INFINITY {
        format!("never{scroll}")
    } else if stop <= 1e-9 && on == f64::NEG_INFINITY {
        format!("always{scroll}")
    } else {
        let unclean = if on > stop + 1e-6 {
            format!("~{on:.2}")
        } else {
            String::new()
        };
        format!("{stop:.2}{unclean} [{:.2}%]{scroll}", 100.0 * stopping)
    }
}

fn policy(c: &Character, slots: &[usize]) {
    println!("## policy from nothing (phase 1, no lines)");
    for &i in slots {
        let s = setup(c, SLOTS[i]);
        println!("### {}", SLOTS[i].0);
        let rows: Vec<String> = GS
            .par_iter()
            .map(|&g| {
                let chain = s.chain(&Rest::Price(g));
                let solved = chain.solve(Keep::Best);
                let nothing = SETS.nothing();
                let stats = solved.stats(1, 0, nothing);
                let first = match solved.action(1, 0, nothing) {
                    Action::Scroll(k) => format!("scroll {}", TABLES.scrolls.accessory[k].grade),
                    a => format!("{a:?}"),
                };
                let phase: f64 = stats.phase.iter().enumerate().map(|(p, m)| (p + 1) as f64 * m).sum();
                let top = stats.phase[10];
                let used: Vec<String> = (stats.scrolls.iter().enumerate())
                    .filter(|u| *u.1 > 1e-9)
                    .map(|(k, u)| format!("g{}×{u:.3}", TABLES.scrolls.accessory[k].grade))
                    .collect();
                let late: Vec<String> = (stats.late_scrolls.iter().enumerate())
                    .filter(|u| *u.1 > 1e-9)
                    .map(|(p, u)| format!("ph{}:{u:.2e}", p + 1))
                    .collect();
                let value = solved.value(1, 0, nothing);
                let first_cost = value - infuse_first(&chain, &solved);
                let gain = gain(&chain, stats.worth);
                let mut row = format!(
                    "G {g:>8.0}: first {first}; infusions {:.0}; gold {:.0}; phase {phase:.2} (11: {:.0}%); +{gain:.3}% CP; scrolls {used:?}; after infusing {late:?}; infusing first loses {first_cost:.0}",
                    stats.infusions, stats.gold, 100.0 * top,
                );
                let at: Vec<String> = [1, 3, 5, 7, 9, 10, 11]
                    .iter()
                    .map(|&p| format!("{p}: {}", threshold(&chain, &solved, p, 0)))
                    .collect();
                row += &format!("\n    stop at line %CP >= (count 0) [share of rolls]: {}", at.join(", "));
                let last: Vec<String> = [1, 5, 9]
                    .iter()
                    .map(|&p| format!("{p}: {}", threshold(&chain, &solved, p, chain.rise[p - 1].0 - 1)))
                    .collect();
                row += &format!("\n    same, one infusion before the sure rise: {}", last.join(", "));
                // sets held at which a scroll is taken, at the best one's own phase or above
                if let Some(&(_, ph, own)) = chain.scrolls.iter().find(|_| matches!(solved.action(1, 0, nothing), Action::Scroll(_))).and_then(|_| {
                    let Action::Scroll(k) = solved.action(1, 0, nothing) else { return None };
                    chain.scrolls.get(k)
                }) {
                    let mut found = Vec::new();
                    for p in ph + 1..=11 {
                        let counts = chain.rise.get(p - 1).map_or(1, |r| r.0);
                        let held = (0..SETS.lines.len()).filter(|&set| {
                            chain.worth[p - 1][set] >= chain.worth[p - 1][own]
                                && (0..counts).any(|x| matches!(solved.action(p, x, set), Action::Scroll(_)))
                        });
                        let held: Vec<usize> = held.collect();
                        if let Some(best) = held.iter().max_by(|a, b| chain.worth[p - 1][**a].total_cmp(&chain.worth[p - 1][**b])) {
                            found.push(format!("ph{p}: {} sets, best {}", held.len(), name(*best)));
                        }
                    }
                    row += &format!("\n    reachable states (held >= the scroll's lines) that scroll again: {found:?}");
                }
                row
            })
            .collect();
        rows.iter().for_each(|r| println!("{r}"));
    }
}

/// least G at which one more infusion beats stopping, no scrolls
fn break_even(s: &Setup, p: usize, set: usize) -> f64 {
    let (mut low, mut high) = (3.0f64, 10.0f64);
    for _ in 0..14 {
        let mid = (low + high) / 2.0;
        let mut chain = s.chain(&Rest::Price(10f64.powf(mid)));
        chain.scrolls.clear();
        if chain.solve(Keep::Now).action(p, 0, set) == Action::Infuse {
            high = mid;
        } else {
            low = mid;
        }
    }
    10f64.powf(high)
}

fn marginal(c: &Character) {
    let held = [
        ("none", SETS.nothing()),
        ("g5 lines", SETS.of(&TABLES.scrolls.accessory[4].lines)),
        ("g3 lines", SETS.of(&TABLES.scrolls.accessory[2].lines)),
    ];
    println!(
        "## marginal cost, million gold per 1% CP: next infusion alone / least G to infuse on (count 0)"
    );
    for i in [0, 3] {
        let s = setup(c, SLOTS[i]);
        let chain = s.chain(&Rest::Price(0.0));
        println!(
            "{}: one infusion {:.0} gold; held: {}",
            SLOTS[i].0,
            chain.cost,
            held.map(|h| format!("{} = {}", h.0, name(h.1))).join(", ")
        );
        let rows: Vec<String> = (1..=11)
            .into_par_iter()
            .map(|p| {
                let cells = held.map(|(label, set)| {
                    let (n, q) = chain.rise.get(p - 1).copied().unwrap_or((2, 0.0));
                    let q = if n == 1 { 1.0 } else { q };
                    let best =
                        |at: usize, new: usize| chain.worth[at][new].max(chain.worth[at][set]);
                    let gain: f64 = (0..SETS.lines.len())
                        .map(|new| {
                            let up = if q > 0.0 { q * best(p, new) } else { 0.0 };
                            SETS.prob[new] * (up + (1.0 - q) * best(p - 1, new))
                        })
                        .sum::<f64>()
                        - chain.worth[p - 1][set];
                    let myopic = chain.cost / (100.0 * gain) / 1e6;
                    format!(
                        "{label} {myopic:6.3} / {:6.3}",
                        break_even(&s, p, set) / 1e6
                    )
                });
                format!("phase {p:2}: {}", cells.join(" | "))
            })
            .collect();
        rows.iter().for_each(|r| println!("{r}"));
    }
}

/// whether a scroll is bought later than at the start, over prices and hard targets, and what states take one
fn scrolls(c: &Character) {
    println!("## scrolls after the start");
    for i in [1, 2, 3] {
        let s = setup(c, SLOTS[i]);
        // prices from 30k to 30M
        let by_price: Vec<(f64, f64, f64)> = (0..61)
            .into_par_iter()
            .map(|k| {
                let g = 10f64.powf(4.5 + k as f64 * 0.05);
                let chain = s.chain(&Rest::Price(g));
                let solved = chain.solve(Keep::Now);
                let nothing = SETS.nothing();
                let late = solved.stats(1, 0, nothing).late_scrolls.iter().sum();
                let first = match solved.action(1, 0, nothing) {
                    Action::Infuse => f64::NAN,
                    _ => solved.value(1, 0, nothing) - infuse_first(&chain, &solved),
                };
                (g, late, first)
            })
            .collect();
        let infused: Vec<f64> = by_price
            .iter()
            .filter(|r| r.2.is_nan())
            .map(|r| r.0)
            .collect();
        let least = by_price.iter().filter(|r| !r.2.is_nan()).map(|r| r.2);
        println!(
            "{}: 61 prices 30k-30M: most late scroll uses {:.2e}; G at which infusing starts the slot {infused:.0?}; infusing first loses at least {:.0}",
            SLOTS[i].0,
            by_price.iter().map(|r| r.1).fold(0.0, f64::max),
            least.fold(f64::INFINITY, f64::min),
        );
        let base = s.chain(&Rest::Price(0.0)).worth[0][SETS.nothing()];
        let by_target: Vec<String> = (2..=76)
            .into_par_iter()
            .filter_map(|k| {
                let pct = k as f64 * 0.05;
                let to = base + (pct / 100.0f64).ln_1p();
                let chain = s.chain(&Rest::stairs(vec![(to, 0.0)]));
                let solved = chain.solve(Keep::Now);
                let nothing = SETS.nothing();
                let value = solved.value(1, 0, nothing);
                if value == f64::NEG_INFINITY {
                    return None;
                }
                let stats = solved.stats(1, 0, nothing);
                let late: f64 = stats.late_scrolls.iter().sum();
                let sure = (chain.scrolls.iter())
                    .filter(|x| chain.worth[x.1][x.2] >= to)
                    .map(|x| x.0)
                    .fold(f64::INFINITY, f64::min);
                let first = match solved.action(1, 0, nothing) {
                    Action::Scroll(k) => format!("scroll {}", TABLES.scrolls.accessory[k].grade),
                    a => format!("{a:?}"),
                };
                let used: Vec<String> = (stats.scrolls.iter().enumerate())
                    .filter(|u| *u.1 > 1e-12)
                    .map(|(k, u)| format!("g{}×{u:.2e}", TABLES.scrolls.accessory[k].grade))
                    .collect();
                (late > 1e-6 || first == "Infuse").then(|| {
                    format!(
                        "+{pct:.2}%: first {first}, mean gold {:.0} (cheapest sure scroll {sure:.0}), {used:?}, after infusing {late:.1e}",
                        -value
                    )
                })
            })
            .collect();
        println!(
            "  hard targets 0.10..3.80% where a scroll comes later or infusing comes first: {}",
            by_target.len()
        );
        by_target.iter().for_each(|r| println!("  {r}"));
    }
    // every price times 1/4 to 4
    for i in [1, 2, 3] {
        let s = setup(c, SLOTS[i]);
        let found: Vec<(bool, f64)> = (0..200)
            .into_par_iter()
            .map(|seed| {
                let mut rng = StdRng::seed_from_u64(seed);
                let market = Market::korea().shuffled(&mut rng, 4.0);
                let rest = Rest::Price(GS[seed as usize % 5]);
                let chain = Chain::slot(s.treasure, s.kind, &market, s.others, s.orb, &rest);
                let solved = chain.solve(Keep::Now);
                let stats = solved.stats(1, 0, SETS.nothing());
                let infuses = solved.action(1, 0, SETS.nothing()) == Action::Infuse;
                (infuses, stats.late_scrolls.iter().sum())
            })
            .collect();
        println!(
            "{}: 200 shuffled markets: infusing starts the slot in {}, a scroll comes later in {} (most uses {:.1e})",
            SLOTS[i].0,
            found.iter().filter(|f| f.0).count(),
            found.iter().filter(|f| f.1 > 1e-6).count(),
            found.iter().map(|f| f.1).fold(0.0, f64::max),
        );
    }
    let s = setup(c, SLOTS[3]);
    println!(
        "ring: best line %CP still replaced by a scroll, by phase (count 0), for a slot already held"
    );
    for g in GS {
        let chain = s.chain(&Rest::Price(g));
        let solved = chain.solve(Keep::Now);
        let nothing = SETS.nothing();
        let row: Vec<String> = (1..=11)
            .map(|p| {
                let worth = |set: usize| {
                    100.0 * (chain.worth[p - 1][set] - chain.worth[p - 1][nothing]).exp_m1()
                };
                let most = (0..SETS.lines.len())
                    .filter_map(|set| match solved.action(p, 0, set) {
                        Action::Scroll(_) => Some(worth(set)),
                        _ => None,
                    })
                    .fold(f64::NEG_INFINITY, f64::max);
                if most.is_finite() {
                    format!("{p}: {most:.2}")
                } else {
                    format!("{p}: -")
                }
            })
            .collect();
        println!("  G {g:>8.0}: {}", row.join(", "));
    }
}

/// value of the policy of a coarse solve, played on the whole chain
fn value_of(chain: &Chain, coarse: &Chain, bin: &[usize]) -> f64 {
    let quick = coarse.solve(Keep::Now);
    let (n, top) = (SETS.lines.len(), chain.rise.len());
    let order: Vec<Vec<usize>> = (chain.worth.iter())
        .map(|w| {
            let mut o: Vec<usize> = (0..n).collect();
            o.sort_by(|a, b| w[*a].total_cmp(&w[*b]));
            o
        })
        .collect();
    // E value of the better of s and a new set
    let expect = |order: &[usize], v: &[f64]| {
        let (mut out, mut below, mut above) = (vec![0.0; n], 0.0, 0.0);
        for &s in order {
            below += chain.prob[s];
            out[s] = v[s] * below;
        }
        for &s in order.iter().rev() {
            out[s] += above;
            above += chain.prob[s] * v[s];
        }
        out
    };
    let mut w = f64::NEG_INFINITY;
    loop {
        let mut at_start = vec![vec![0.0; n]; top + 1];
        let mut v = vec![0.0; n];
        let (mut below, mut above) = (1.0, 0.0);
        for &s in order[top].iter().rev() {
            below -= chain.prob[s];
            v[s] = match quick.action(top + 1, 0, bin[s]) {
                Action::Stop => chain.stop[top][s],
                Action::Scroll(_) => w,
                Action::Infuse => (above - chain.cost) / (1.0 - below - chain.prob[s]).max(1e-300),
            };
            above += chain.prob[s] * v[s];
        }
        at_start[top] = v;
        for p in (0..top).rev() {
            let (count, chance) = chain.rise[p];
            let risen = expect(&order[p + 1], &at_start[p + 1]);
            let mut v = vec![0.0; n];
            for x in (0..count).rev() {
                let q = if x == count - 1 { 1.0 } else { chance };
                let stay = if q < 1.0 {
                    expect(&order[p], &v)
                } else {
                    vec![0.0; n]
                };
                v = (0..n)
                    .map(|s| match quick.action(p + 1, x, bin[s]) {
                        Action::Stop => chain.stop[p][s],
                        Action::Scroll(_) => w,
                        Action::Infuse => q * risen[s] + (1.0 - q) * stay[s] - chain.cost,
                    })
                    .collect();
            }
            at_start[p] = v;
        }
        let nothing = SETS.nothing();
        let found = match quick.action(1, 0, bin[nothing]) {
            Action::Scroll(k) => k,
            _ => 0,
        };
        let next = chain
            .scrolls
            .get(found)
            .map_or(f64::NEG_INFINITY, |&(price, p, set)| {
                at_start[p][set] - price
            });
        if next <= w + 1.0 {
            return at_start[0][nothing];
        }
        w = next;
    }
}

fn quick(c: &Character) {
    println!("## coarse solve: sets within `width` %CP as one");
    for i in [0, 3] {
        let s = setup(c, SLOTS[i]);
        for width in [0.02, 0.05, 0.1] {
            let rows: Vec<(f64, f64, usize, f64)> = GS
                .iter()
                .map(|&g| {
                    let chain = s.chain(&Rest::Price(g));
                    let t = Instant::now();
                    let (coarse, bin) = chain.coarse(width / 100.0);
                    let solved = coarse.solve(Keep::Now);
                    let ms = 1e3 * t.elapsed().as_secs_f64();
                    let exact = chain.solve(Keep::Now);
                    let nothing = SETS.nothing();
                    let best = exact.value(1, 0, nothing);
                    let says = solved.value(1, 0, bin[nothing]) - best;
                    (
                        best - value_of(&chain, &coarse, &bin),
                        says,
                        coarse.prob.len(),
                        ms,
                    )
                })
                .collect();
            let show = |f: fn(&(f64, f64, usize, f64)) -> f64| {
                rows.iter()
                    .map(|r| format!("{:.0}", f(r)))
                    .collect::<Vec<_>>()
                    .join(" / ")
            };
            println!(
                "{} width {width}: {} sets, {:.2} ms at most; gold lost by G {}; value off by {}",
                SLOTS[i].0,
                rows[0].2,
                rows.iter().map(|r| r.3).fold(0.0, f64::max),
                show(|r| r.0),
                show(|r| r.1),
            );
        }
    }
}

/// a bin of sets in the coarse model of one accessory slot
#[derive(Clone, Copy)]
struct Held {
    set: usize,
    prob: f64,
}

/// sets by their lines at phase 6, the bins narrowing towards the top as best-of-many lives there; scroll
/// lines on their own. Each bin stands as its likeliest set.
fn bins(chain: &Chain, count: usize) -> (Vec<Held>, Vec<usize>) {
    let mut order: Vec<usize> = (0..SETS.lines.len()).collect();
    order.sort_by(|a, b| chain.worth[5][*a].total_cmp(&chain.worth[5][*b]));
    let (mut bins, mut of) = (Vec::<Held>::new(), vec![0; order.len()]);
    let (mut tail, mut key, mut likeliest) = (1.0f64, None, 0.0);
    for (i, &s) in order.iter().enumerate() {
        let alone = chain.scrolls.iter().any(|x| x.2 == s);
        let level =
            (-tail.max(1e-12).log10() / 5.0 * count as f64).min(count as f64 - 1.0) as usize;
        let next = if alone { (i + 1, 0) } else { (0, level) };
        if key != Some(next) {
            bins.push(Held { set: s, prob: 0.0 });
            (key, likeliest) = (Some(next), 0.0);
        }
        let b = bins.last_mut().unwrap();
        if chain.prob[s] > likeliest {
            (b.set, likeliest) = (s, chain.prob[s]);
        }
        b.prob += chain.prob[s];
        of[s] = bins.len() - 1;
        tail -= chain.prob[s];
    }
    (bins, of)
}

/// One coarse slot: states are phase x bin. A phase rises at its mean rate, with no count.
struct Coarse {
    bins: Vec<Held>,
    rate: Vec<f64>,
    cost: f64,
}

impl Coarse {
    fn states(&self) -> usize {
        11 * self.bins.len()
    }

    /// value of infusing from a state, `v` by the state of this slot
    fn infuse(&self, state: usize, v: impl Fn(usize) -> f64) -> f64 {
        let n = self.bins.len();
        let (p, b) = (state / n, state % n);
        let r = self.rate.get(p).copied().unwrap_or(0.0);
        let (mut on, mut below) = (-self.cost, 0.0);
        for new in 0..n {
            let q = self.bins[new].prob;
            if r > 0.0 {
                on += r * q * v((p + 1) * n + b.max(new));
            }
            if new > b {
                on += (1.0 - r) * q * v(p * n + new);
            } else {
                below += q;
            }
        }
        // what stays where it is, solved for
        let out = 1.0 - (1.0 - r) * below;
        if out > 1e-12 {
            on / out
        } else {
            f64::NEG_INFINITY
        }
    }

    /// values and whether to infuse, from the values of stopping; `fixed` plays a policy
    fn solve(&self, stop: &[f64], fixed: Option<&[bool]>) -> (Vec<f64>, Vec<bool>) {
        let n = self.bins.len();
        let (mut v, mut goes) = (vec![0.0; self.states()], vec![false; self.states()]);
        for p in (0..11).rev() {
            for s in (p * n..(p + 1) * n).rev() {
                let on = self.infuse(s, |t| v[t]);
                goes[s] = fixed.map_or(on > stop[s], |f| f[s]);
                v[s] = if goes[s] { on } else { stop[s] };
            }
        }
        (v, goes)
    }
}

/// price and state of each start of a slot
type Starts = Vec<(f64, usize)>;

fn best_start(v: &[f64], starts: &Starts) -> (f64, f64, usize) {
    (starts.iter())
        .map(|&(c, i)| (v[i] - c, c, i))
        .max_by(|x, y| x.0.total_cmp(&y.0))
        .unwrap()
}

/// two accessory slots that share one `Rest`
fn two(c: &Character) {
    println!(
        "## two accessory slots (necklace, ring), one shared rest; a scroll may be bought at the start"
    );
    let market = Market::korea();
    let slot_part = |slot: &str| {
        let (phase, lines) = c.infused(slot);
        parts::infusion(false, phase, &lines)
    };
    let others = c.total() - slot_part("necklace") - slot_part("ring1");
    let orb = c.orb();
    let empty = parts::infusion(false, 1, &[]);
    let base = (others + empty + empty).cp(orb).ln();
    let chains = ["necklace", "ring"]
        .map(|k| Chain::slot(false, Some(k), &market, others, orb, &Rest::Price(0.0)));
    for bin_count in [20, 40] {
        let model = |chain: &Chain| -> (Coarse, Starts) {
            let (bins, of) = bins(chain, bin_count);
            let rate = chain.rise.iter();
            let rate = rate.map(|&(n, q)| q / (1.0 - (1.0 - q).powi(n as i32)));
            let coarse = Coarse {
                bins,
                rate: rate.collect(),
                cost: chain.cost,
            };
            // nothing, then the scrolls
            let n = coarse.bins.len();
            let mut starts = vec![(0.0, of[SETS.nothing()])];
            let scrolls = chain.scrolls.iter();
            starts.extend(scrolls.map(|&(price, p, set)| (price, p * n + of[set])));
            (coarse, starts)
        };
        let ((a, starts_a), (b, starts_b)) = (model(&chains[0]), model(&chains[1]));
        let parts_of = |m: &Coarse| -> Vec<Part> {
            let n = m.bins.len();
            (0..m.states())
                .map(|s| parts::infusion(false, s / n + 1, &SETS.lines[m.bins[s % n].set]))
                .collect()
        };
        let (pa, pb) = (parts_of(&a), parts_of(&b));
        let (na, nb) = (a.states(), b.states());
        let (n_a, n_b) = (a.bins.len(), b.bins.len());
        println!("{n_a} and {n_b} bins ({na} and {nb} states)");
        // a G of 0 is a hard target
        for (g, pct) in [
            (3e5, 1.5),
            (1e6, 2.5),
            (1e6, 4.0),
            (3e6, 4.0),
            (3e6, 7.0),
            (0.0, 2.5),
            (0.0, 4.0),
            (0.0, 6.0),
        ] {
            let to = base + (pct / 100.0f64).ln_1p();
            let rest = if g == 0.0 {
                Rest::stairs(vec![(to, 0.0)])
            } else {
                let step = |i: usize| {
                    let at = base + (to - base) * i as f64 / 2000.0;
                    (at, 100.0 * g * (to - at))
                };
                Rest::stairs((0..=2000).map(step).collect())
            };
            let u: Vec<f64> = (0..na * nb)
                .into_par_iter()
                .map(|s| -rest.at((others + pa[s / nb] + pb[s % nb]).cp(orb).ln()))
                .collect();
            // together: either slot at any time
            let mut joint = vec![0.0; na * nb];
            for p in (0..11).rev() {
                for q in (0..11).rev() {
                    for i in (p * n_a..(p + 1) * n_a).rev() {
                        for j in (q * n_b..(q + 1) * n_b).rev() {
                            let one = a.infuse(i, |t| joint[t * nb + j]);
                            let other = b.infuse(j, |t| joint[i * nb + t]);
                            joint[i * nb + j] = u[i * nb + j].max(one).max(other);
                        }
                    }
                }
            }
            let mut together = f64::NEG_INFINITY;
            for (ca, i) in &starts_a {
                for (cb, j) in &starts_b {
                    together = together.max(joint[i * nb + j] - ca - cb);
                }
            }
            // one after the other, `first` being a (true) or b
            let orders = [true, false].map(|a_first| {
                let (first, then, mine, theirs) = if a_first {
                    (&a, &b, &starts_a, &starts_b)
                } else {
                    (&b, &a, &starts_b, &starts_a)
                };
                let at = |i: usize, j: usize| u[if a_first { i * nb + j } else { j * nb + i }];
                // what the second makes of each state the first can leave
                let left: Vec<f64> = (0..first.states())
                    .into_par_iter()
                    .map(|i| {
                        let stop: Vec<f64> = (0..then.states()).map(|j| at(i, j)).collect();
                        best_start(&then.solve(&stop, None).0, theirs).0
                    })
                    .collect();
                // knowing what the other will do
                let informed = best_start(&first.solve(&left, None).0, mine).0;
                // planned as if the other stayed empty, then the other against what is left
                let naive = (g > 0.0).then(|| {
                    let alone: Vec<f64> = (0..first.states()).map(|i| at(i, theirs[0].1)).collect();
                    let (planned, goes) = first.solve(&alone, None);
                    let (_, c, i) = best_start(&planned, mine);
                    first.solve(&left, Some(&goes)).0[i] - c
                });
                (informed, naive)
            });
            let nothing_done = u[starts_a[0].1 * nb + starts_b[0].1];
            let scale = if g > 0.0 {
                together - nothing_done
            } else {
                -together
            };
            let what = if g > 0.0 { "net gain" } else { "mean gold" };
            let lost = |v: f64| {
                format!(
                    "{:.0} ({:.3}%)",
                    together - v,
                    100.0 * (together - v) / scale
                )
            };
            let naive = orders.map(|o| o.1.map_or("-".into(), &lost));
            println!(
                "  G {g:>7.0} target +{pct}%: together {what} {scale:.0}; lost knowing the other's reply, necklace / ring first: {} / {}; planning alone first: {} / {}",
                lost(orders[0].0),
                lost(orders[1].0),
                naive[0],
                naive[1],
            );
        }
    }
}

fn main() {
    let which: Vec<String> = std::env::args().skip(1).collect();
    let run = |name: &str| which.is_empty() || which.iter().any(|w| w == name);
    let dps = mid(Role::Dps);
    let support = mid(Role::Support);
    println!(
        "DPS {} {:.0} CP, support {} {:.0} CP",
        dps.class, dps.cp, support.class, support.cp
    );
    if run("time") {
        time(&dps);
        keep_stairs(&dps);
    }
    if run("sim") {
        sim(&dps);
    }
    if run("policy") {
        policy(&dps, &[0, 1]);
    }
    if run("policy2") {
        policy(&dps, &[2, 3]);
    }
    if run("support") {
        println!("# support");
        policy(&support, &[0, 3]);
    }
    if run("two") {
        two(&dps);
    }
    if run("scrolls") {
        scrolls(&dps);
    }
    if run("quick") {
        quick(&dps);
    }
    if run("marginal") {
        marginal(&dps);
    }
}
