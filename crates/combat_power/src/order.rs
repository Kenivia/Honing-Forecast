//! Which system to work at next, told by experiments and nothing else (research/combat-power-gate/README.md, "In which
//! order"). Each is played alone at many prices of CP. The one whose luck is large for how much more or less it gives when
//! the price moves goes first: the others can answer its luck, it could hardly answer theirs. Measured from where the play
//! stands, so it is asked again after every part.

/// What a part gives by price of CP, as measured on it alone.
#[derive(Clone, Debug, Default)]
pub struct Part {
    /// mean gain
    pub gain: Vec<f64>,
    /// variance of what its end says that the system will give in all at that price, on bought input too
    pub luck: Vec<f64>,
}

/// The parts that are left at the same rising prices, and what sure upgrades give.
pub struct Measured {
    pub prices: Vec<f64>,
    pub parts: Vec<Part>,
    pub sure: Vec<f64>,
}

impl Measured {
    /// By part, its luck and its flexibility: gain per rise of the price. At the price where all together give the need on
    /// average, between those where the luck of all is a standard deviation good or bad.
    pub fn numbers(&self, need: f64) -> Vec<(f64, f64)> {
        let all = |k: usize| self.sure[k] + self.parts.iter().map(|p| p.gain[k]).sum::<f64>();
        let last = self.prices.len() - 1;
        let at = |need: f64| (0..last).find(|k| all(*k) >= need).unwrap_or(last);
        let mid = at(need);
        let spread = (self.parts.iter().map(|p| p.luck[mid]).sum::<f64>()).sqrt();
        let low = at(need - spread).min(mid.saturating_sub(1));
        let high = at(need + spread).max((mid + 1).min(last));
        let width = self.prices[high] - self.prices[low];
        let of = |p: &Part| {
            let luck = p.luck[low..=high].iter().sum::<f64>() / (high - low + 1) as f64;
            (luck, ((p.gain[high] - p.gain[low]) / width).max(0.0))
        };
        self.parts.iter().map(of).collect()
    }

    /// the parts, the next one first
    pub fn order(&self, need: f64) -> Vec<usize> {
        // less is rounding
        let ratio = |(luck, flex): (f64, f64)| if luck > 1e-9 { luck / flex } else { 0.0 };
        let by: Vec<f64> = self.numbers(need).into_iter().map(ratio).collect();
        let mut order: Vec<usize> = (0..by.len()).collect();
        order.sort_by(|a, b| by[*b].total_cmp(&by[*a]));
        order
    }
}
