//! mode frontier: least mean gold of every honing goal. mode pairs: exact adaptive optimum for a target, two upgrades
use hf_combat_power::cp::{CpModel, PIECES, levels};
use hf_combat_power::fixed::Fixed;
use hf_combat_power::{World, par_map};
use hf_core::payload::Payload;
use serde::Deserialize;
use serde_json::json;
#[derive(Deserialize)]
struct Scenario {
    name: String,
    #[serde(deserialize_with = "levels")]
    top: [usize; PIECES],
    model: CpModel,
    payload: Payload,
}
const G: f64 = 1e6;
fn costs(f: &Fixed) -> Vec<f64> {
    let f = f.with_g(G);
    let mut v = vec![];
    f.values(&f.begin(), &mut v);
    let mut c = vec![f64::INFINITY; f.size()];
    for (i, x) in v.iter().enumerate() {
        let goal = f.plans[i].0;
        c[goal] = c[goal].min((f.gain[goal] - x) * G);
    }
    c
}
/// worst rise of the least mean gold left after a failed tap, at market prices, and gold from scratch
fn rise(f: &Fixed) -> Vec<(f64, f64)> {
    let mut out = vec![];
    for l in f.ladders.iter().flatten() {
        let price = |m: &(Vec<f64>, f64)| {
            m.1 + f
                .rows
                .iter()
                .zip(&m.0)
                .map(|(r, u)| r.price * u)
                .sum::<f64>()
        };
        let (tap, juice) = (price(&l.cost), [price(&l.juice[0]), price(&l.juice[1])]);
        let mut c = vec![0.0; l.nodes.len()];
        for i in (0..c.len()).rev() {
            let b = l
                .taps(i)
                .map(|(m, p, to)| {
                    tap + (0..2).map(|k| (m >> k & 1) as f64 * juice[k]).sum::<f64>()
                        + (1.0 - p) * c[to]
                })
                .fold(f64::INFINITY, f64::min);
            c[i] = if b.is_finite() { b } else { 0.0 };
        }
        let mut worst = f64::NEG_INFINITY;
        for i in 0..c.len() {
            for (_, p, to) in l.taps(i) {
                if p < 1.0 {
                    worst = worst.max(c[to] - c[i]);
                }
            }
        }
        out.push((worst, c[0]));
    }
    out
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let sc: Vec<Scenario> = serde_json::from_reader(std::fs::File::open(&a[2]).unwrap()).unwrap();
    rayon::ThreadPoolBuilder::new()
        .num_threads(6)
        .build_global()
        .unwrap();
    if a[1] == "frontier" {
        par_map(&sc, |s| {
            let w = World::budgeted(s.payload.clone(), s.model.clone(), vec![], 0.0);
            let f = Fixed::new(&w, s.top, false, &[]);
            println!(
                "{}",
                json!({"name": s.name, "gold": costs(&f), "pct": f.gain, "sells": w.purse, "rise": rise(&f)})
            );
        });
        return;
    }
    // (scenario, two pieces, nothing owned)
    let mut items = vec![];
    for (i, s) in sc.iter().enumerate() {
        let ps: Vec<usize> = (0..PIECES)
            .filter(|&p| s.top[p] > s.model.start[p])
            .collect();
        for x in 0..ps.len() {
            for y in x + 1..ps.len() {
                for bare in [false, true] {
                    items.push((i, ps[x], ps[y], bare));
                }
            }
        }
    }
    par_map(&items, |&(i, x, y, bare)| {
        let s = &sc[i];
        let mut top = s.model.start;
        top[x] += 1;
        top[y] += 1;
        let mut p = s.payload.clone();
        if bare {
            for m in p.materials.values_mut() {
                m.bound = 0.0;
                m.roster = 0.0;
                m.tradable = 0.0;
            }
        }
        let w = World::budgeted(p, s.model.clone(), vec![], 0.0);
        let f = Fixed::new(&w, top, true, &[]);
        let c = costs(&f);
        for t in 1..f.size() {
            let need = f.gain[t] - 1e-9;
            let set = (0..f.size())
                .filter(|&b| f.gain[b] >= need)
                .map(|b| c[b])
                .fold(f64::INFINITY, f64::min);
            let best = f.optimum_by(
                true,
                40_000_000,
                |pct, gold| if pct >= need { -gold } else { -1e9 },
            );
            println!(
                "{}",
                json!({"name": s.name, "pieces": [x, y], "bare": bare, "goal": t, "pct": f.gain[t], "set": set, "best": best.map(|b| -b)})
            );
        }
    });
}
