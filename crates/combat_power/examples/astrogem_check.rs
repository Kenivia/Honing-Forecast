//! Speed of the packer, the end table and one epic cut, on accounts packed from 60 random gems a side.
//! `cargo run --release -p hf-cp --example astrogem_check`
use hf_cp::astrogems::cut::{Cutter, myopic_table};
use hf_cp::astrogems::packer::Pack;
use hf_cp::astrogems::{Gem, Wearer, random_gem};
use hf_cp::character::Character;
use hf_cp::tables::Role;
use rand::SeedableRng;
use rand::rngs::StdRng;
use std::time::Instant;

const CHARACTERS: &str = include_str!(concat!(
    env!("HF_ROOT"),
    "/research/combat-power-gate/data/characters.json"
));

fn main() {
    let all = Character::read(CHARACTERS);
    let pools: Vec<[Vec<Gem>; 2]> = (0..20)
        .map(|seed| {
            let mut rng = StdRng::seed_from_u64(seed);
            [0, 1].map(|_| (0..60).map(|_| random_gem(&mut rng)).collect())
        })
        .collect();
    let sets = [
        (Role::Dps, ["현란한 공격", "불타는 일격", "흡수의 일격"]),
        (Role::Dps, ["안정적인 공격", "공격", "무기"]),
        (Role::Support, ["신념의 강화", "낙인의 흔적", "무기"]),
    ];
    for (role, [a, b, c]) in sets {
        let who = all.iter().find(|c| c.role() == role).unwrap();
        let w = Wearer::new(role, who.total() - who.grid(), who.orb());
        let cores = ["질서 해", "질서 달", "질서 별", a, b, c].map(|n| w.core(n, 2));
        let t = Instant::now();
        let packs: Vec<Pack> = pools.iter().map(|g| Pack::new(&w, &cores, g)).collect();
        let pack = t.elapsed() / 20;
        // the gems of the best grid alone, as an account wears them
        let grids: Vec<_> = packs.iter().map(Pack::used).collect();
        let t = Instant::now();
        let terms: Vec<_> = (grids.iter())
            .map(|g| myopic_table(&Pack::new(&w, &cores, g), 1, 0))
            .collect();
        let table = t.elapsed() / 20;
        let t = Instant::now();
        let value = |reroll| -> f64 {
            let cut = |x: &Vec<f64>| Cutter::new(x.clone(), 1, 0, [0, 1], 1.0 / 4e5, reroll).value;
            terms.iter().map(cut).sum::<f64>() / 20.0
        };
        let mean = value(None);
        let cut = t.elapsed() / 20;
        println!(
            "{role:?} {c}: pack {pack:?}, table {table:?}, cut {cut:?}, mean value {mean:.4}, with Part 1's extra reroll {:.4}",
            value(Some(9900.0))
        );
    }
}
