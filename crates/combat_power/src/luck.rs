//! Plays with their luck taken off (research/theory/problem.tex, section 7; Lean: `Measuring.lean`). Every random
//! step goes through `Luck::pick`: it draws the result and takes off how much more is to pay after it than on
//! average, by a guess. The mean is over the very chances drawn by, so the score is unbiased for any policy and any
//! guess; a bad guess only leaves more luck in.

use crate::game::Act;

/// How a guess is spoiled, to test that guesses don't matter and chances do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spoil {
    No,
    /// guesses that have nothing to do with the step
    Guess,
    /// means by slightly wrong chances: must give a wrong score
    Chance,
}

enum Source {
    /// of the play, of the case, and which play it is
    Seed(u64, u64, u64),
    /// the results to take, then the first of each: `every` walks through all
    Path(Vec<usize>),
}

pub struct Luck {
    source: Source,
    spoil: Spoil,
    /// steps still allowed; a play that runs out just stops there, which is a policy too
    limit: usize,
    /// steps so far: the results taken, and how many could still have come after each
    taken: Vec<(usize, Option<usize>)>,
    /// chance of the results taken
    chance: f64,
    /// luck so far: gold more to pay than on average
    pub off: f64,
    /// what the planner did, for `game.rs` to do again
    pub done: Vec<Act>,
    /// tried to choose by, not to be judged (`Luck::trial`)
    trial: bool,
}

/// evenly spread bits (splitmix64)
fn mix(x: u64) -> u64 {
    let x = x.wrapping_add(0x9e3779b97f4a7c15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}

impl Luck {
    fn from(source: Source, spoil: Spoil, limit: usize) -> Luck {
        Luck {
            source,
            spoil,
            limit,
            taken: vec![],
            chance: 1.0,
            off: 0.0,
            done: vec![],
            trial: false,
        }
    }

    /// Play `play` of a case. Two cases must not share a number, or their errors are not independent; policies
    /// compared on one case must.
    pub fn new(case: u64, play: u64) -> Luck {
        Luck::spoiled(case, play, Spoil::No)
    }

    /// A play to choose a policy by (`gate::chosen`): its luck and its run of gems are no other play's.
    pub fn trial(play: u64) -> Luck {
        Luck {
            trial: true,
            ..Luck::new(u64::MAX, play)
        }
    }

    /// Over before it begins: to ask what would be played.
    pub fn none() -> Luck {
        Luck::from(Source::Path(vec![]), Spoil::No, 0)
    }

    pub fn spoiled(case: u64, play: u64, spoil: Spoil) -> Luck {
        let source = Source::Seed(mix(mix(case) ^ play), mix(case), play);
        Luck::from(source, spoil, usize::MAX)
    }

    /// Even over 0 to 1 by what the luck is of, not by when it is asked for, so that policies which do things in
    /// another order meet the same. Each may be used for one step only.
    pub fn of(&self, what: u64, nth: u64) -> f64 {
        match self.source {
            Source::Seed(seed, ..) => {
                (mix(mix(mix(seed) ^ what) ^ nth) >> 11) as f64 / (1u64 << 53) as f64
            }
            Source::Path(_) => 0.0,
        }
    }

    /// Which of `n` things played beforehand this play takes: none twice within a case. None where every way is walked.
    /// A trial takes every second one past them, from an even place (`Played::run`).
    pub fn nth(&self, n: usize) -> Option<usize> {
        match self.source {
            Source::Seed(.., play) if self.trial && n > 0 => {
                Some(n.next_multiple_of(2) + 2 * play as usize)
            }
            Source::Seed(_, case, play) if n > 0 => {
                Some((case.wrapping_add(play) % n as u64) as usize)
            }
            _ => None,
        }
    }

    /// whether every way is walked through
    pub fn walked(&self) -> bool {
        matches!(self.source, Source::Path(_))
    }

    pub fn over(&self) -> bool {
        self.taken.len() >= self.limit
    }

    /// Takes a result by its chance, `x` being even over 0 to 1. `guess`: gold still to pay after each, any
    /// constant left out.
    pub fn pick(&mut self, x: f64, p: &[f64], guess: &[f64]) -> usize {
        let i = self.choose(x, p);
        self.off += self.lucky(p, guess, i);
        i
    }

    /// `pick` without taking any luck off
    pub fn choose(&mut self, x: f64, p: &[f64]) -> usize {
        let can = |i: &usize| p[*i] > 0.0;
        let i = match &self.source {
            Source::Seed(..) => {
                let mut sum = 0.0;
                (0..p.len())
                    .filter(can)
                    .find(|i| {
                        sum += p[*i];
                        x < sum
                    })
                    .or((0..p.len()).rfind(can))
                    .unwrap()
            }
            Source::Path(path) => (path.get(self.taken.len()).copied())
                .or((0..p.len()).find(can))
                .unwrap(),
        };
        let next = (i + 1..p.len()).find(can);
        self.taken.push((i, next));
        self.chance *= p[i];
        i
    }

    /// how much more is to pay by a guess after the result `i` than on average
    pub fn lucky(&self, p: &[f64], guess: &[f64], i: usize) -> f64 {
        let can = |i: &usize| p[*i] > 0.0;
        let guess: Vec<f64> = match self.spoil {
            Spoil::Guess => (0..p.len() as u64)
                .map(|i| 1e6 * (mix(i ^ mix(self.taken.len() as u64)) % 1000) as f64 / 1e3)
                .collect(),
            _ => guess.to_vec(),
        };
        // no guess at all where one has no end
        if !(0..p.len()).filter(can).all(|i| guess[i].is_finite()) {
            return 0.0;
        }
        let mean = (0..p.len())
            .filter(can)
            .map(|i| p[i] * guess[i])
            .sum::<f64>();
        let first = (0..p.len()).find(can).unwrap();
        let last = (0..p.len()).rfind(can).unwrap();
        let wrong = match self.spoil {
            Spoil::Chance => 0.02 * p[first].min(p[last]) * (guess[last] - guess[first]),
            _ => 0.0,
        };
        guess[i] - mean - wrong
    }
}

/// Every way a play of at most `limit` steps can go: `play` is run once for each, and the chance of it is given
/// to `see` with what came of it and the luck in it. False if `see` broke it off.
pub fn every<T>(
    limit: usize,
    spoil: Spoil,
    mut play: impl FnMut(&mut Luck) -> T,
    mut see: impl FnMut(f64, T, f64) -> bool,
) -> bool {
    let mut path = vec![];
    loop {
        let mut luck = Luck::from(Source::Path(path), spoil, limit);
        let out = play(&mut luck);
        if !see(luck.chance, out, luck.off) {
            return false;
        }
        let mut taken = luck.taken;
        while taken.last().is_some_and(|t| t.1.is_none()) {
            taken.pop();
        }
        let Some((_, Some(next))) = taken.pop() else {
            return true;
        };
        path = taken.iter().map(|t| t.0).chain([next]).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A coin tapped until it succeeds, four times at most, at 10 gold a tap, by guesses that are plainly wrong.
    #[test]
    fn every_way_once() {
        let game = |luck: &mut Luck| {
            let mut gold = 0.0;
            for tap in 0..4 {
                gold += 10.0;
                let x = luck.of(1, tap);
                if luck.pick(x, &[0.3, 0.0, 0.7], &[0.0, 0.0, 17.0]) == 0 {
                    break;
                }
            }
            gold
        };
        let right = 10.0 * (1.0 + 0.7 + 0.49 + 0.343);
        for (spoil, fair) in [
            (Spoil::No, true),
            (Spoil::Guess, true),
            (Spoil::Chance, false),
        ] {
            let (mut p, mut raw, mut score) = (0.0, 0.0, 0.0);
            let see = |q: f64, gold: f64, off: f64| {
                p += q;
                raw += q * gold;
                score += q * (gold - off);
                true
            };
            every(9, spoil, game, see);
            assert!((p - 1.0).abs() < 1e-12 && (raw - right).abs() < 1e-9);
            assert_eq!((score - right).abs() < 1e-6, fair, "{spoil:?} {score}");
        }
        let n = 200_000;
        let mean = (0..n).map(|k| game(&mut Luck::new(3, k))).sum::<f64>() / n as f64;
        assert!((mean - right).abs() < 0.1, "{mean}");
    }
}
