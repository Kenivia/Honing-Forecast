//! The model on real characters, from what they wear to the CP the game shows.
use hf_cp::character::Character;
use hf_cp::tables::Role;

const FILE: &str = concat!(
    env!("HF_ROOT"),
    "/research/combat-power-gate/data/characters.json"
);

fn read(role: Role) -> Vec<Character> {
    let mut all = Character::read(&std::fs::read_to_string(FILE).unwrap());
    all.retain(|c| c.role() == role);
    all
}

fn at(sorted: &[f64], q: f64) -> f64 {
    sorted[(q * (sorted.len() - 1) as f64) as usize]
}

/// the CP shown over the model's, in %, and the share that is exact
fn check(role: Role) -> f64 {
    let all = read(role);
    let off = |c: &Character| 100.0 * (c.cp / c.total().cp(c.orb())).ln();
    let mut off: Vec<f64> = all.iter().map(off).collect();
    off.sort_by(f64::total_cmp);
    let share = |low: f64, high: f64| off.iter().filter(|x| low <= **x && **x <= high).count();
    let exact = share(-0.01, 0.01);
    println!(
        "{role:?}: {} characters, {exact} exact, {} up to 2.3% less, {} other",
        off.len(),
        share(-2.3, -0.010001),
        off.len() - share(-2.3, 0.01)
    );
    println!(
        "  other: {:.1?}",
        off.iter()
            .filter(|x| !(-2.3..=0.01).contains(*x))
            .collect::<Vec<_>>()
    );
    exact as f64 / off.len() as f64
}

#[test]
fn cp_of_real_characters() {
    assert!(check(Role::Dps) > 0.6);
    assert!(check(Role::Support) > 0.5);
}

/// base attack from the gear alone: what is left over is small, the same thing on most characters
#[test]
fn base_attack_of_real_characters() {
    let mut left: Vec<f64> = read(Role::Dps).iter().map(Character::unexplained).collect();
    left.sort_by(f64::total_cmp);
    let q = [0.05, 0.25, 0.5, 0.75, 0.95].map(|q| at(&left, q));
    println!("base attack % left over, 5 / 25 / 50 / 75 / 95%: {q:.2?}");
    assert!(q[0] > -0.5 && q[4] < 5.0);
}
