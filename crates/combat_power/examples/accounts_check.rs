//! The test accounts a line each: `cargo run --release -p hf-cp --example accounts_check`. With `rows`, what
//! accounts.py needs instead: which rows of characters.json qualify and what each one's next honing levels use.
use hf_cp::accounts::{Account, grids};
use hf_cp::character::{ARMOUR, Character};
use hf_cp::honing::Upgrade;
use hf_cp::system::{Amounts, Market, Stock};
use hf_cp::tables::Role;
use serde_json::{Value, json};

const CHARACTERS: &str = concat!(
    env!("HF_ROOT"),
    "/research/combat-power-gate/data/characters.json"
);

/// mean materials of the next 2 levels on each of 3 slots, the slots below 25 taken alike, from no Artisan's; half
/// by no juice and half by all of it, so that no price enters
fn need(c: &Character) -> Amounts {
    let (mut sum, mut slots) = (Amounts::default(), 0);
    for slot in ["weapon", "vambrace"].into_iter().chain(ARMOUR) {
        let level = c.slots[slot].1;
        if level >= 25 {
            continue;
        }
        slots += 1;
        for l in level..(level + 2).min(25) {
            let up = Upgrade::new(Character::honed(slot), l);
            for juice in [0, up.juice] {
                for o in up.step(&up.plan(0, |_| juice)).outcomes {
                    for m in 0..sum.len() {
                        sum[m] += 0.5 * o.p * o.used[m];
                    }
                }
            }
        }
    }
    sum.map(|x| 3.0 * x / slots.max(1) as f64)
}

fn rows() {
    let all: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(CHARACTERS).unwrap()).unwrap();
    // the first test a row fails, in this order
    let tests = [
        "engravings not in the model",
        "Esther weapon",
        "CP off by over 0.01%",
        "no skill gems",
    ];
    let mut failed = [[0; 4]; 2];
    let mut out = vec![];
    for (row, v) in all.iter().enumerate() {
        let Some(c) = Character::read(&format!("[{v}]")).pop() else {
            failed[0][0] += 1;
            continue;
        };
        let role = c.role();
        let fails = [
            false,
            c.esther > 0,
            (c.total().cp(c.orb()) / c.cp - 1.0).abs() > 1e-4,
            c.damage_gems.is_empty() && c.cooldown_gems.is_empty(),
        ];
        match fails.iter().position(|f| *f) {
            Some(i) => failed[(role == Role::Support) as usize][i] += 1,
            None => out.push(json!({
                "row": row,
                "support": role == Role::Support,
                "need": need(&c),
            })),
        }
    }
    for (i, test) in tests.iter().enumerate() {
        eprintln!(
            "dropped, {test}: DPS {} support {}",
            failed[0][i], failed[1][i]
        );
    }
    println!("{}", Value::Array(out));
}

fn main() {
    if std::env::args().any(|a| a == "rows") {
        return rows();
    }
    let price = Market::korea().materials;
    println!("role held   ilvl      CP honing   error%  pack%  value of each stock, gold");
    let all = Account::read();
    for a in &all {
        let c = &a.character;
        let (own, best) = grids(c);
        let honing: usize = ["weapon", "vambrace"]
            .iter()
            .chain(&ARMOUR)
            .map(|s| c.slots[*s].1)
            .sum();
        // what buying it would cost
        let value = |s: Stock| -> f64 { (0..price.len()).map(|m| s.0[m] * price[m]).sum() };
        let stocks: Vec<String> = (a.stocks.iter())
            .map(|s| format!("{} {:.0}", s.name, value(s.stock())))
            .collect();
        println!(
            "{:<4} {:<4} {:>6.1} {:>7.1} {honing:>6} {:>8.4} {:>6.3}  {}",
            match c.role() {
                Role::Dps => "dps",
                Role::Support => "sup",
            },
            if a.held { "held" } else { "" },
            c.ilvl,
            c.cp,
            100.0 * (c.total().cp(c.orb()) / c.cp - 1.0),
            100.0 * (best - own),
            stocks.join(", ")
        );
    }
}
