//! Reproduces the exact two-gem anchors (research/experiments/combat power/README.md) with the live packer and
//! DP: every stored grid table, the joint value, and the myopic rule's value under the joint table.
//! The extra reroll is free here, as it was there.
//! arg: accounts' gem history to check (40, 200; default both).
use hf_combat_power::astrogems::cut::{Cutter, myopic_table};
use hf_combat_power::astrogems::{Gem, configs};
use rayon::prelude::*;
use std::fs;

const DIR: &str = "research/experiments/combat power/gem_pack/results/anchors";
const STARTS: [[usize; 2]; 4] = [[0, 1], [0, 2], [1, 2], [2, 3]];

fn main() {
    let only = std::env::args().nth(1);
    let accounts: Vec<(usize, usize, u64, [Vec<Gem>; 2])> =
        serde_json::from_reader(fs::File::open(format!("{DIR}/accounts.json")).unwrap()).unwrap();
    let index = fs::read_to_string(format!("{DIR}/index.csv")).unwrap();
    // the pair's name may hold a comma: fields counted from the end
    let rows: Vec<Vec<&str>> = (index.lines().skip(1))
        .map(|l| l.split(',').collect())
        .filter(|r: &Vec<&str>| only.as_ref().is_none_or(|h| r[2] == h))
        .collect();
    // per row: G, largest table difference, joint and myopic stored, then both as found
    let out: Vec<(String, [f64; 5])> = rows
        .par_iter()
        .with_max_len(1)
        .map(|r| {
            let f = |k: usize| r[r.len() - k].parse::<f64>().unwrap();
            let u = |k: usize| f(k) as usize;
            let (hist, config, seed) = (r[2], r[3], r[4]);
            let (_, _, _, grid) = (accounts.iter())
                .find(|a| {
                    a.0.to_string() == hist && a.1.to_string() == config && a.2.to_string() == seed
                })
                .unwrap();
            let bytes = fs::read(format!("{DIR}/{}.bin", r[0])).unwrap();
            let table = |k: usize| -> Vec<f64> {
                bytes[k * 80000..(k + 1) * 80000]
                    .chunks(8)
                    .map(|c| f64::from_le_bytes(c.try_into().unwrap()))
                    .collect()
            };
            let (base, side, rarity) = (u(13), u(12), u(11));
            let (own, joint) = (table(0), table(1 + u(5)));
            let live = myopic_table(&configs()[u_of(config)].1, grid, base, side);
            let off = (0..10000)
                .filter(|t| t / 4 % 4 != t % 4)
                .map(|t| (live[t] - own[t]).abs())
                .fold(0.0, f64::max);
            let (sl, price) = (STARTS[u(6)], 1.0 / f(7));
            let best = Cutter::new(joint.clone(), None, base, rarity, sl, price, 0.0).value;
            let myopic = Cutter::new(live, Some(joint), base, rarity, sl, price, 0.0).value;
            (
                r[r.len() - 7].to_string(),
                [off, f(3), f(2), best + f(4), myopic + f(4)],
            )
        })
        .collect();
    println!(
        "{:>8} {:>5} {:>10} {:>10} {:>10} {:>14} {:>14}",
        "G", "rows", "table off", "joint off", "myopic off", "myopic stored", "myopic now"
    );
    for g in ["inf", "1000000", "200000", "50000"] {
        let v: Vec<&[f64; 5]> = (out.iter()).filter(|x| x.0 == g).map(|x| &x.1).collect();
        let max = |f: &dyn Fn(&[f64; 5]) -> f64| v.iter().map(|x| f(x)).fold(0.0, f64::max);
        let mean = |k: usize| v.iter().map(|x| x[k]).sum::<f64>() / v.len() as f64;
        println!(
            "{g:>8} {:>5} {:>10.1e} {:>10.1e} {:>10.1e} {:>14.6} {:>14.6}",
            v.len(),
            max(&|x| x[0]),
            max(&|x| (x[3] - x[1]).abs()),
            max(&|x| (x[4] - x[2]).abs()),
            mean(2),
            mean(4)
        );
    }
}

fn u_of(x: &str) -> usize {
    x.parse().unwrap()
}
