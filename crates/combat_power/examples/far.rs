//! Plans for targets of any size. `far <runs file> <plays> <targets>`, targets as CP (`5000`), `+4` % or `raid` and `reward`; `CP=1979`
//! takes one account, `OWNED=western` a stock of its own (none by default), `GROWN=1e6` infuses it first. `ITEMS=<file>`: owned scrolls,
//! books, manuals and skill gems, as `Items` in json: {"manuals": 300, "scrolls": [["ring", 4, false]], "books": {"원한": [3, 0]},
//! "buy_bound": true}.
use hf_cp::accounts::Account;
use hf_cp::gate::*;
use hf_cp::items::Items;
use hf_cp::luck::Luck;
use hf_cp::system::{Market, Stock};
use rand::SeedableRng;
use rand::rngs::StdRng;
use rayon::prelude::*;
use serde_json::json;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let plays: usize = args[1].parse().unwrap();
    let only = std::env::var("CP").ok().map(|x| x.parse::<f64>().unwrap());
    let (market, gems) = (Market::korea(), Runs::read(&args[0]));
    let accounts: Vec<Account> = (Account::read().into_iter())
        .filter(|a| !a.held && only.is_none_or(|cp| a.character.cp.round() == cp))
        .collect();
    let jobs: Vec<(&Account, usize, &String)> = (accounts.iter().enumerate())
        .flat_map(|(i, a)| args[2..].iter().map(move |t| (a, i, t)))
        .collect();
    jobs.par_iter().with_max_len(1).for_each(|(a, i, to)| {
        let t = Instant::now();
        let mut c = a.character.clone();
        if let Ok(g) = std::env::var("GROWN") {
            let rng = &mut StdRng::seed_from_u64(*i as u64);
            c = infused(&c, &market, g.parse().unwrap(), rng);
        }
        let stock = std::env::var("OWNED").map_or(Stock::default(), |n| {
            a.stocks.iter().find(|s| s.name == n).unwrap().stock()
        });
        let (start, mut market) = (c.cp, market.clone());
        if let Ok(file) = std::env::var("ITEMS") {
            let items: Items = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
            (c, market) = items.used(&c, &market);
        }
        let from = |cp: f64| 100.0 * (cp / c.cp).ln();
        let target = match (to.strip_prefix('+'), to.parse()) {
            (Some(x), _) => from(start * (x.parse::<f64>().unwrap() / 100.0).exp()),
            (_, Ok(cp)) => from(cp),
            _ => (a.targets.iter().find(|t| t.name == **to)).map_or(0.0, |t| from(t.cp)),
        };
        if target <= 0.0 {
            return;
        }
        let runs = gems.get(&(a.character.cp.round() as i64)).cloned().unwrap_or_default();
        let found = plan_to(&c, &market, &stock, &runs, target, 6);
        let planning = t.elapsed().as_secs_f64();
        let mut row = json!({"cp": c.cp, "role": format!("{:?}", c.role()), "to": to, "target": target, "planning": planning});
        match found {
            Err(why) => row["error"] = json!(why),
            Ok(mut p) => {
                let case = (*i as u64) << 32 | (target * 100.0) as u64;
                let score = |p: &mut Planned, again| {
                    let all: Vec<Paid> = (0..plays)
                        .map(|k| {
                            let luck = &mut Luck::new(case, k as u64);
                            play(&c, &p.rule, &mut p.slots, (&p.sure, &runs, &market, &stock), target, again, luck)
                        })
                        .collect();
                    // plays that end short of the target have no gold: counted apart, never averaged in
                    let short = all.iter().filter(|x| !x.gold.is_finite()).count();
                    let all: Vec<Paid> = all.into_iter().filter(|x| x.gold.is_finite()).collect();
                    // went back to something
                    let back = all.iter().filter(|x| x.back.iter().any(|b| b.2 > 0.0)).count();
                    let (m, off) = judged(&all);
                    let gold = all.iter().map(|x| x.gold).sum::<f64>() / all.len() as f64;
                    (m, off, gold, short, back)
                };
                row["planned"] = json!(p.gold);
                row["kept"] = json!(score(&mut p, (0, Within::Never)));
                row["kept seconds"] = json!(t.elapsed().as_secs_f64() - planning);
                if std::env::var("STREAKS").is_ok() {
                    row["streaks"] = json!(score(&mut p, (6, Within::Streak)));
                }
            }
        }
        row["seconds"] = json!(t.elapsed().as_secs_f64());
        println!("{row}");
    });
}
