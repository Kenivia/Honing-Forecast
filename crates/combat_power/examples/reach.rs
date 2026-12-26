//! How far each test account can go: % CP (100 ln) from honing, purchases and infusion alone, summed and together.
use hf_cp::accounts::Account;
use hf_cp::character::Character;
use hf_cp::gate::{PIECES, SLOTS};
use hf_cp::infusion::{PHASES, SETS};
use hf_cp::parts;
use hf_cp::purchases::frontier;
use hf_cp::system::Market;

fn main() {
    let mut all: Vec<Account> = Account::read().into_iter().filter(|a| !a.held).collect();
    all.sort_by(|a, b| a.character.cp.total_cmp(&b.character.cp));
    println!("cp role | levels | honing purchases infusion | sum, together | cp at most");
    for a in &all {
        let c = &a.character;
        let (total, orb) = (c.total(), c.orb());
        let gain = |p| 100.0 * (p as hf_cp::cp::Part).cp(orb).ln() - 100.0 * total.cp(orb).ln();
        let hone = PIECES.iter().map(|p| {
            let k = Character::honed(p);
            parts::honing(k, 25) - parts::honing(k, c.slots[*p].1)
        });
        let hone = hone.sum();
        let bought = 100.0 * frontier(c, &Market::korea()).last().unwrap().gain;
        let mut infused = total;
        let mut each = 0.0;
        for s in SLOTS {
            let t = Character::treasure(s);
            let (phase, lines) = c.infused(s);
            let own = parts::infusion(t, phase, &lines);
            let of = |k: &usize| parts::infusion(t, PHASES, &SETS.lines[*k]);
            let best = (0..SETS.lines.len()).map(|k| of(&k)).max_by(|a, b| {
                (total - own + *a)
                    .cp(orb)
                    .total_cmp(&(total - own + *b).cp(orb))
            });
            each += gain(total - own + best.unwrap()).max(0.0);
            infused = infused - own + best.unwrap();
        }
        let (h, i) = (gain(total + hone), gain(infused));
        let both = gain(infused + hone) + bought;
        println!(
            "{:6.0} {:?} | {:?} | {h:5.1} {bought:5.1} {i:5.1} (slots summed {each:5.1}) | {:5.1} {both:5.1} | {:6.0}",
            c.cp,
            c.role(),
            PIECES.map(|p| c.slots[p].1),
            h + bought + each,
            c.cp * (both / 100.0).exp()
        );
    }
}
