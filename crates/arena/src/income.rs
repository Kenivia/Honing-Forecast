//! How far planning on average income is from random income. Random players collect week by
//! week and pick their Hell rewards by worth, as the Choices page ranks them; an average player
//! collects the expectation. See `AI notes/Forecasting/Income variance.md`.

use hf_core::honing_utils::state_bundle::StateBundle;
use hf_core::optimizer::{Previous, solve};
use hf_core::payload::Payload;
use hf_core::probe::Probe;
use hf_core::tuning::Tuning;
use hf_hell::{Bag, RARE, Rewards, descend};
use rand::prelude::*;
use rand_distr::{Distribution, Gamma};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

#[derive(clap::Args)]
pub struct Args {
    /// written by `research/income/income_noise/export.test.ts`
    #[arg(long, default_value = "research/income/income_noise/base.json")]
    pub base: PathBuf,
    /// a folder of results; what is there already is not run again
    #[arg(long, default_value = "research/income/income_noise/runs")]
    pub out: PathBuf,
    #[arg(long, default_value_t = 100)]
    pub players: usize,
    #[arg(long, default_value_t = 30)]
    pub weeks: usize,
    /// what is random: `both`, `rift` or `hell`, comma separated
    #[arg(long, default_value = "both")]
    pub modes: String,
    /// standard deviation of one rift run's drop over its mean
    #[arg(long, default_value_t = 0.5)]
    pub cv: f64,
    /// solves of the average player's and the mean stock's recorded value
    #[arg(long, default_value_t = 8)]
    pub seeds: u64,
    /// players whose Hell picks are ranked again with full runs
    #[arg(long, default_value_t = 0)]
    pub audit: usize,
    #[arg(long)]
    pub jobs: Option<usize>,
    /// instead of running players, score the average player's plan on the saved players' stocks
    #[arg(long)]
    pub fixed: bool,
}

const RUNS: u32 = 7;
const KEYS: usize = 3;
/// keys drawn for the expected pick
const DRAWS: usize = 400_000;

#[derive(Deserialize)]
struct Base {
    payload: Payload,
    /// per week by band
    constant: [Bag; 3],
    /// one run
    rift: Bag,
}

#[derive(Serialize, Deserialize, Clone, Default)]
struct Stock {
    owned: [Bag; 3],
    special: f64,
}

impl Stock {
    fn add(&mut self, band: usize, bag: &Bag, special: &str) {
        for (label, amount) in bag {
            if label == special {
                self.special += amount;
            } else {
                *self.owned[band].entry(label.clone()).or_default() += amount;
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Row {
    player: usize,
    week: usize,
    /// expected tradable gold spent less what the leftovers are worth
    cost: f64,
    /// chance [bound, +roster, +tradable] is enough, per material
    chance: BTreeMap<String, [f64; 3]>,
    stock: Stock,
    /// the average player's expected pick of each key
    #[serde(default)]
    picks: Vec<Bag>,
    /// [decisions, decisions full runs agree with, gold lost to the others]
    #[serde(default)]
    audit: [f64; 3],
}

struct Study {
    base: Base,
    rewards: Rewards,
}

fn value(state_bundle: &mut StateBundle) -> f64 {
    let tuning = std::mem::replace(&mut state_bundle.tuning, Tuning::reference());
    let (metric_per_plan, ..) = state_bundle.ui_average_gold_metric(&mut Probe::default());
    state_bundle.tuning = tuning;
    metric_per_plan[state_bundle.prep_output.optimizer_plan]
}

fn chances(state_bundle: &StateBundle) -> BTreeMap<String, [f64; 3]> {
    let output = &state_bundle.prep_output;
    output
        .materials
        .iter()
        .enumerate()
        .map(|(row, mat)| {
            let mut cumulative = 0.0;
            let chance = [mat.bound, mat.roster, mat.tradable].map(|owned| {
                cumulative += owned;
                state_bundle.one_dimension_prob(row as i64, cumulative, &mut Probe::default())
            });
            (output.table.labels[row].clone(), chance)
        })
        .collect()
}

fn previous(state_bundle: &StateBundle) -> Previous {
    Previous::of(state_bundle, &[])
}

fn seed_of(parts: &[u64]) -> u64 {
    parts.iter().fold(0x9e37_79b9_7f4a_7c15, |hash, &part| {
        (hash ^ part).wrapping_mul(0x0100_0000_01b3).rotate_left(23)
    })
}

impl Study {
    fn special(&self) -> &str {
        &self.base.payload.special_label
    }

    fn payload(&self, stock: &Stock) -> Payload {
        let mut payload = self.base.payload.clone();
        for (label, mat) in payload.materials.iter_mut() {
            let of = |band: usize| stock.owned[band].get(label).map_or(0.0, |x| x.floor());
            (mat.bound, mat.roster, mat.tradable) = (of(0), of(1), of(2));
        }
        payload.special_budget = stock.special.floor() as i64;
        payload
    }

    fn run(&self, stock: &Stock, from: Option<&Previous>, quick: bool, seed: u64) -> StateBundle {
        let mut payload = self.payload(stock);
        payload.quick = quick;
        let mut rng = StdRng::seed_from_u64(seed);
        solve(
            &mut rng,
            StateBundle::from_payload(payload),
            from,
            &mut Probe::default(),
        )
        .best
    }

    /// The better of a run going on from `from` and a cold one, so that no chain drifts.
    fn settled(&self, stock: &Stock, from: Option<&Previous>, seed: u64) -> (f64, StateBundle) {
        [from, None]
            .into_iter()
            .take(if from.is_some() { 2 } else { 1 })
            .enumerate()
            .map(|(index, from)| {
                let mut best = self.run(stock, from, false, seed_of(&[seed, index as u64]));
                (value(&mut best), best)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    }

    fn with(&self, stock: &Stock, bag: &Bag) -> Stock {
        let mut out = stock.clone();
        out.add(0, bag, self.special());
        out
    }

    /// Each distinct bag's worth on top of `stock`, the way the Choices page runs its options.
    fn worths<'a>(
        &self,
        stock: &Stock,
        base: &StateBundle,
        bags: impl Iterator<Item = &'a Bag>,
        quick: bool,
        seed: u64,
    ) -> Vec<(Bag, f64, StateBundle)> {
        let from = previous(base);
        let mut seen = HashSet::new();
        bags.filter(|bag| seen.insert(format!("{bag:?}")))
            .enumerate()
            .map(|(index, bag)| {
                let mut best = self.run(
                    &self.with(stock, bag),
                    Some(&from),
                    quick,
                    seed_of(&[seed, index as u64]),
                );
                (bag.clone(), value(&mut best), best)
            })
            .collect()
    }

    fn weekly(&self, stock: &mut Stock, rift: &Bag) {
        for (band, bag) in self.base.constant.iter().enumerate() {
            stock.add(band, bag, self.special());
        }
        stock.add(0, rift, self.special());
    }

    fn mean_rift(&self) -> Bag {
        self.base
            .rift
            .iter()
            .map(|(label, mean)| (label.clone(), mean * RUNS as f64))
            .collect()
    }

    fn row(player: usize, week: usize, cost: f64, best: &StateBundle, stock: &Stock) -> Row {
        Row {
            player,
            week,
            cost,
            chance: chances(best),
            stock: stock.clone(),
            picks: Vec::new(),
            audit: [0.0; 3],
        }
    }

    /// The recorded value of a stock, the mean over seeds: one row per seed would do as well,
    /// but only the mean is used.
    fn averaged(&self, week: usize, stock: &Stock, from: Option<&Previous>, seeds: u64) -> Row {
        let runs: Vec<(f64, StateBundle)> = (0..seeds)
            .into_par_iter()
            .map(|seed| self.settled(stock, from, seed_of(&[1, week as u64, seed])))
            .collect();
        let n = runs.len() as f64;
        let cost = -runs.iter().map(|run| run.0).sum::<f64>() / n;
        let mut out = Self::row(0, week, cost, &runs[0].1, stock);
        for (_, best) in &runs[1..] {
            for (label, chance) in chances(best) {
                let sum = out.chance.get_mut(&label).unwrap();
                *sum = std::array::from_fn(|i| sum[i] + chance[i]);
            }
        }
        for chance in out.chance.values_mut() {
            *chance = chance.map(|x| x / n);
        }
        out
    }

    /// The player who gets the expectation: each key gives the mean of what would be picked by
    /// this player's own worths.
    fn average_player(&self, args: &Args) -> Vec<Row> {
        let mut stock = Stock::default();
        let mut from: Option<Previous> = None;
        let mean_rift = self.mean_rift();
        let all: Vec<&Bag> = self
            .rewards
            .levels
            .iter()
            .flatten()
            .flat_map(|main| &main.takes)
            .flat_map(|take| [&take.plain, &take.wealth])
            .collect();
        let mut out = Vec::new();
        for week in 1..=args.weeks {
            let started = Instant::now();
            self.weekly(&mut stock, &mean_rift);
            let (_, mut base) = self.settled(&stock, from.as_ref(), seed_of(&[2, week as u64]));
            let mut picks = Vec::new();
            for key in 0..KEYS {
                let seed = seed_of(&[3, week as u64, key as u64]);
                let from_base = previous(&base);
                let mut seen = HashSet::new();
                let distinct: Vec<&Bag> = all
                    .iter()
                    .copied()
                    .filter(|bag| seen.insert(format!("{bag:?}")))
                    .collect();
                let worths: HashMap<String, f64> = distinct
                    .par_iter()
                    .enumerate()
                    .map(|(index, bag)| {
                        let mut best = self.run(
                            &self.with(&stock, bag),
                            Some(&from_base),
                            true,
                            seed_of(&[seed, index as u64]),
                        );
                        (format!("{bag:?}"), value(&mut best))
                    })
                    .collect();
                let mut rng = StdRng::seed_from_u64(seed);
                let mut times: HashMap<String, (usize, Bag)> = HashMap::new();
                for _ in 0..DRAWS {
                    let run = descend(&mut rng, RARE);
                    let offered = self.rewards.offer(&mut rng, &run);
                    let pick = offered
                        .iter()
                        .flatten()
                        .map(|bag| (format!("{bag:?}"), bag))
                        .max_by(|a, b| worths[&a.0].total_cmp(&worths[&b.0]))
                        .unwrap();
                    times.entry(pick.0).or_insert((0, pick.1.clone())).0 += 1;
                }
                let mut mean = Bag::new();
                let mut taken: Vec<_> = times.into_iter().collect();
                // a fixed order, so the sum repeats
                taken.sort_by(|a, b| a.0.cmp(&b.0));
                for (_, (count, bag)) in taken {
                    for (label, amount) in bag {
                        *mean.entry(label).or_default() += amount * count as f64 / DRAWS as f64;
                    }
                }
                stock.add(0, &mean, self.special());
                picks.push(mean);
                base = self
                    .settled(&stock, Some(&from_base), seed_of(&[seed, 99]))
                    .1;
            }
            from = Some(previous(&base));
            let mut row = self.averaged(week, &stock, from.as_ref(), args.seeds);
            row.picks = picks;
            println!(
                "average week {week}: cost {:.0} ({:.0}s)",
                row.cost,
                started.elapsed().as_secs_f64()
            );
            out.push(row);
        }
        out
    }

    fn random_player(&self, player: usize, mode: &str, average: &[Row], args: &Args) -> Vec<Row> {
        let (random_rift, random_hell) = (mode != "hell", mode != "rift");
        let audit = player < args.audit;
        let mut stock = Stock::default();
        let mut from: Option<Previous> = None;
        let shape = 1.0 / (args.cv * args.cv);
        let mut out = Vec::new();
        for week in 1..=args.weeks {
            let id = [player as u64, week as u64];
            // the same draws whatever else is random
            let mut rift_rng = StdRng::seed_from_u64(seed_of(&[4, id[0], id[1]]));
            let mut hell_rng = StdRng::seed_from_u64(seed_of(&[5, id[0], id[1]]));
            let rift: Bag = if random_rift {
                // the sum of the week's runs, each gamma
                self.base
                    .rift
                    .iter()
                    .map(|(label, mean)| {
                        let gamma = Gamma::new(shape * RUNS as f64, mean / shape).unwrap();
                        (label.clone(), gamma.sample(&mut rift_rng))
                    })
                    .collect()
            } else {
                self.mean_rift()
            };
            self.weekly(&mut stock, &rift);
            let (_, mut base) = self.settled(&stock, from.as_ref(), seed_of(&[6, id[0], id[1]]));
            let mut tally = [0.0; 3];
            for key in 0..KEYS {
                if !random_hell {
                    stock.add(0, &average[week - 1].picks[key], self.special());
                    continue;
                }
                let run = descend(&mut hell_rng, RARE);
                let offered = self.rewards.offer(&mut hell_rng, &run);
                let seed = seed_of(&[7, id[0], id[1], key as u64]);
                let mut quick = self.worths(&stock, &base, offered.iter().flatten(), true, seed);
                let best = (0..quick.len())
                    .max_by(|&a, &b| quick[a].1.total_cmp(&quick[b].1))
                    .unwrap();
                if audit {
                    let full = self.worths(
                        &stock,
                        &base,
                        offered.iter().flatten(),
                        false,
                        seed_of(&[seed, 1]),
                    );
                    let top = full.iter().map(|x| x.1).fold(f64::MIN, f64::max);
                    let lost = top - full[best].1;
                    tally[0] += 1.0;
                    tally[1] += f64::from(lost <= 1.0);
                    tally[2] += lost;
                }
                let (bag, _, chosen) = quick.swap_remove(best);
                stock.add(0, &bag, self.special());
                base = chosen;
            }
            if !random_hell {
                base = self
                    .settled(&stock, Some(&previous(&base)), seed_of(&[8, id[0], id[1]]))
                    .1;
            }
            let (worth, best) =
                self.settled(&stock, Some(&previous(&base)), seed_of(&[9, id[0], id[1]]));
            from = Some(previous(&best));
            let mut row = Self::row(player, week, -worth, &best, &stock);
            row.audit = tally;
            out.push(row);
        }
        out
    }

    /// the stock that is the mean of the players', week by week
    fn mean_stocks(&self, players: &[Row], args: &Args) -> Vec<Row> {
        let mut from: Option<Previous> = None;
        (1..=args.weeks)
            .map(|week| {
                let rows: Vec<&Row> = players.iter().filter(|row| row.week == week).collect();
                let n = rows.len() as f64;
                let mut stock = Stock::default();
                for row in &rows {
                    for (band, bag) in row.stock.owned.iter().enumerate() {
                        for (label, amount) in bag {
                            *stock.owned[band].entry(label.clone()).or_default() += amount / n;
                        }
                    }
                    stock.special += row.stock.special / n;
                }
                // to the material, as a stock a hair under a whole number is floored to the one below
                for bag in &mut stock.owned {
                    for amount in bag.values_mut() {
                        *amount = amount.round();
                    }
                }
                stock.special = stock.special.round();
                // every value has a run to go on from beside its cold one, the first week's too
                let before = from
                    .take()
                    .unwrap_or_else(|| previous(&self.run(&stock, None, false, 0)));
                let row = self.averaged(week, &stock, Some(&before), args.seeds);
                from = Some(previous(&self.run(
                    &stock,
                    Some(&before),
                    false,
                    week as u64,
                )));
                row
            })
            .collect()
    }

    /// `best` with its owned amounts replaced by `stock`, the plan kept
    fn restocked(&self, best: &StateBundle, stock: &Stock) -> StateBundle {
        let payload = self.payload(stock);
        let mut out = best.clone();
        let prep = &mut out.prep_output;
        for (row, mat) in prep.base_materials.iter_mut().enumerate() {
            if let Some(owned) = payload.materials.get(&prep.table.labels[row]) {
                (mat.bound, mat.roster, mat.tradable) = (owned.bound, owned.roster, owned.tradable);
            }
        }
        prep.base_special_budget = payload.special_budget;
        out.apply_chest_state(true);
        out
    }

    /// The average player's plan each week (best of `seeds`), scored on its own stock (`plan`)
    /// and on each player's stock without optimizing again (`players`).
    fn fixed(&self, average: &[Row], players: &[Row], args: &Args) -> (Vec<Row>, Vec<Row>) {
        let (mut plan, mut out) = (Vec::new(), Vec::new());
        let mut from: Option<Previous> = None;
        for week in 1..=args.weeks {
            let stock = &average[week - 1].stock;
            let (_, best) = (0..args.seeds)
                .into_par_iter()
                .map(|seed| self.settled(stock, from.as_ref(), seed_of(&[10, week as u64, seed])))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            from = Some(previous(&best));
            let mut own = self.restocked(&best, stock);
            plan.push(Self::row(0, week, -value(&mut own), &own, stock));
            let rows: Vec<Row> = players
                .par_iter()
                .filter(|row| row.week == week)
                .map(|row| {
                    let mut sb = self.restocked(&best, &row.stock);
                    let mut out =
                        Self::row(row.player, week, -value(&mut sb), &sb, &Stock::default());
                    // the stock mirrored about the average player's, so a pair cancels the linear part
                    let mut mirror = stock.clone();
                    for (band, bag) in mirror.owned.iter_mut().enumerate() {
                        for (label, amount) in bag.iter_mut() {
                            let theirs = row.stock.owned[band].get(label).copied().unwrap_or(0.0);
                            *amount = (2.0 * *amount - theirs).max(0.0);
                        }
                    }
                    mirror.special = (2.0 * stock.special - row.stock.special).max(0.0);
                    out.audit[0] = -value(&mut self.restocked(&best, &mirror));
                    out
                })
                .collect();
            println!("fixed week {week}: {:.0}", plan[week - 1].cost);
            out.extend(rows);
        }
        (plan, out)
    }
}

fn read(path: &Path) -> Vec<Row> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

fn write(file: &mut File, rows: &[Row]) {
    let text: String = rows
        .iter()
        .map(|row| serde_json::to_string(row).unwrap() + "\n")
        .collect();
    file.write_all(text.as_bytes()).unwrap();
    file.flush().unwrap();
}

pub fn run(args: &Args) {
    if let Some(jobs) = args.jobs {
        rayon::ThreadPoolBuilder::new()
            .num_threads(jobs)
            .build_global()
            .unwrap();
    }
    let study = Study {
        base: serde_json::from_str(&fs::read_to_string(&args.base).unwrap()).unwrap(),
        rewards: Rewards::new(1750),
    };
    fs::create_dir_all(&args.out).unwrap();

    let path = args.out.join("average.jsonl");
    let mut average = read(&path);
    if average.len() < args.weeks {
        average = study.average_player(args);
        write(&mut File::create(&path).unwrap(), &average);
    }

    if args.fixed {
        for mode in args.modes.split(',') {
            let players = read(&args.out.join(format!("players_{mode}.jsonl")));
            let (plan, rows) = study.fixed(&average, &players, args);
            write(
                &mut File::create(args.out.join("fixed_plan.jsonl")).unwrap(),
                &plan,
            );
            write(
                &mut File::create(args.out.join(format!("fixed_{mode}.jsonl"))).unwrap(),
                &rows,
            );
        }
        return;
    }

    for mode in args.modes.split(',') {
        assert!(["both", "rift", "hell"].contains(&mode), "no mode {mode}");
        let path = args.out.join(format!("players_{mode}.jsonl"));
        let mut rows = read(&path);
        let done: HashSet<usize> = rows
            .iter()
            .filter(|row| row.week == args.weeks)
            .map(|row| row.player)
            .collect();
        rows.retain(|row| done.contains(&row.player));
        let mut file = File::create(&path).unwrap();
        write(&mut file, &rows);
        drop(file);
        let file = Mutex::new((OpenOptions::new().append(true).open(&path).unwrap(), rows));
        let todo: Vec<usize> = (0..args.players).filter(|p| !done.contains(p)).collect();
        let (finished, started) = (AtomicUsize::new(0), Instant::now());
        todo.par_iter().for_each(|&player| {
            let rows = study.random_player(player, mode, &average, args);
            let mut file = file.lock().unwrap();
            write(&mut file.0, &rows);
            file.1.extend(rows);
            let at = finished.fetch_add(1, Ordering::Relaxed) + 1;
            println!(
                "{mode}: {at}/{} players, {:.0}s",
                todo.len(),
                started.elapsed().as_secs_f64()
            );
        });
        let mut rows = file.into_inner().unwrap().1;
        rows.retain(|row| row.player < args.players && row.week <= args.weeks);
        rows.sort_by_key(|row| (row.player, row.week));
        let mean = study.mean_stocks(&rows, args);
        write(
            &mut File::create(args.out.join(format!("mean_{mode}.jsonl"))).unwrap(),
            &mean,
        );
        println!("{mode}: done");
    }
}
