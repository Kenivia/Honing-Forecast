//! A sum the exact lattice is too big for, split by how its variance is spread.
//!
//! The saddlepoint formula is a smooth curve through the sum, so where a few upgrades carry
//! most of the variance their pity taps give it the wrong shape, and no other base or higher
//! order term fixes that (`Evaluation pipeline.md`). So the upgrades with at least
//! `Tuning::split_share` of the variance go on a grid of `split_cells` points a standard
//! deviation of the rest, as a coarse lattice does, and the rest, which then has no upgrade
//! that stands out, takes a formula: E[(t - S)+] is the sum over grid points d of
//! P(D = d) E[(t - d - R)+], and P(S <= t) the same. The rest is its Edgeworth series at zero,
//! or with `split_table` a table of the saddlepoint formulas along theta, which needs no root.
//! Nothing on the grid is the saddlepoint formula; nothing left over the coarse lattice.

use crate::constants::float_tol;
use crate::core::cumulants::KsTuple;
use crate::core::lattice::{Grid, Lattice, grid};
use crate::core::saddlepoint_approximation::{edgeworth, edgeworth_leftover, span_of};
use crate::probe::{Counter, Probe};
use crate::state_bundle::StateBundle;
use crate::support::Support;
use statrs::distribution::{Continuous, ContinuousCDF, Normal};
use std::f64::consts::PI;

pub struct Split {
    min_value: f64,
    max_value: f64,
    mean: f64,
    /// the value of `pmf[0]`
    origin: f64,
    step: f64,
    pmf: Vec<f64>,
    /// the variance the grid added
    added: f64,
    rest: Rest,
}

/// The sum of the upgrades that are not on the grid
struct Rest {
    low: f64,
    high: f64,
    mean: f64,
    sd: f64,
    /// of the normal density the grid's added variance is taken off with: no narrower than a
    /// grid step, so that it is the sum's and not each grid point's
    smooth: f64,
    span: f64,
    zero: KsTuple,
    /// by x, from the saddlepoint formulas; empty for the series
    nodes: Vec<Node>,
}

/// E[(x - R)+], P(R <= x - span/2) and the density at x. Each is the slope of the one before.
struct Node {
    x: f64,
    leftover: f64,
    below: f64,
    density: f64,
}

impl Split {
    /// The probability of being within t, and the biased one that makes t F - mean F' the
    /// expected leftover.
    pub fn pair(&self, t: f64) -> (f64, f64) {
        if t > self.max_value - float_tol(self.max_value) {
            return (1.0, 1.0);
        }
        if t < self.min_value - float_tol(self.min_value) {
            return (0.0, 0.0);
        }
        let normal = Normal::new(0.0, 1.0).unwrap();
        let (mut leftover, mut below, mut density) = (0.0, 0.0, 0.0);
        for (index, &mass) in self.pmf.iter().enumerate() {
            let y = t - (self.origin + index as f64 * self.step);
            if y <= self.rest.low {
                break;
            }
            let (l, b, d) = self.rest.at(y, &normal);
            leftover += mass * l;
            below += mass * b;
            density += mass * d;
        }
        // the grid's added variance, taken off as half of it times the density
        let leftover = (leftover - 0.5 * self.added * density).max((t - self.mean).max(0.0));
        let plain = below.clamp(0.0, 1.0);
        (plain, (t * plain - leftover) / self.mean)
    }
}

impl Rest {
    /// E[(y - R)+], P(R <= y) and a normal density at y
    fn at(&self, y: f64, normal: &Normal) -> (f64, f64, f64) {
        let density = normal.pdf((y - self.mean) / self.smooth) / self.smooth;
        if y <= self.low {
            return (0.0, 0.0, density);
        }
        if y >= self.high {
            return (y - self.mean, 1.0, density);
        }
        let (leftover, below) = if self.nodes.is_empty() {
            (
                edgeworth_leftover(self.zero, y, self.span, normal),
                edgeworth(self.zero, y + self.span / 2.0, false, normal),
            )
        } else {
            (
                hermite(&self.nodes, y, |node| node.leftover, |node| node.below),
                hermite(
                    &self.nodes,
                    y + self.span / 2.0,
                    |node| node.below,
                    |node| node.density,
                ),
            )
        };
        // what any distribution on the range has
        let ceiling = (y - self.low) / (self.high - self.low) * (self.high - self.mean);
        let leftover = leftover.max((y - self.mean).max(0.0)).min(ceiling);
        (leftover, below.clamp(0.0, 1.0), density)
    }

    /// The one saddlepoint leftover and the Lugannani-Rice probability at x = K'(theta) on a
    /// grid of theta, so no root: `half` points either side of zero evenly to 4 standard
    /// deviations, two further out, the series at zero and the two ends. At a quarter of a
    /// standard deviation apart the cubic is within 1e-5 of one.
    fn table(&mut self, supports: &[&Support], half: usize, probe: &mut Probe) {
        let normal = Normal::new(0.0, 1.0).unwrap();
        let (low, high, mean, sd, span, zero) = (
            self.low, self.high, self.mean, self.sd, self.span, self.zero,
        );
        let (gamma3, gamma4) = (zero.3 / sd.powi(3), zero.4 / sd.powi(4));
        let mut nodes = vec![
            Node {
                x: low,
                leftover: 0.0,
                below: 0.0,
                density: 0.0,
            },
            Node {
                x: mean,
                leftover: edgeworth_leftover(zero, mean, span, &normal),
                below: edgeworth(zero, mean, false, &normal),
                density: normal.pdf(0.0) / sd * (1.0 + gamma4 / 8.0 - 5.0 * gamma3 * gamma3 / 24.0),
            },
            Node {
                x: high,
                leftover: high - mean,
                below: 1.0,
                density: 0.0,
            },
        ];
        let far = [8.0, 16.0];
        for z in (1..=half)
            .map(|at| 4.0 * at as f64 / half as f64)
            .chain(far)
        {
            for sign in [-1.0, 1.0] {
                let theta = sign * z / sd;
                probe.count(Counter::Ks);
                let ks = supports.iter().fold(KsTuple::default(), |sum, support| {
                    sum.add(support.one_cumulant(theta, false))
                });
                let x = ks.1;
                if !(low + span < x && x < high - span) {
                    continue;
                }
                let d = x - mean;
                let w = theta.signum() * (2.0 * (theta * x - ks.0)).max(0.0).sqrt();
                let s_span = 2.0 / span * (span * theta / 2.0).sinh();
                let root = ks.2.sqrt();
                let node = Node {
                    x,
                    leftover: d * normal.cdf(w)
                        + normal.pdf(w) * (d / w - d / w.powi(3) + 1.0 / (s_span * s_span * root)),
                    below: normal.cdf(w) + normal.pdf(w) * (1.0 / w - 1.0 / (s_span * root)),
                    density: (ks.0 - theta * x).exp() / (2.0 * PI * ks.2).sqrt(),
                };
                if node.leftover.is_finite() && node.below.is_finite() && node.density.is_finite() {
                    nodes.push(node);
                }
            }
        }
        nodes.sort_by(|a, b| a.x.total_cmp(&b.x));
        nodes.dedup_by(|later, earlier| later.x <= earlier.x);
        self.nodes = nodes;
    }
}

/// The cubic between the two nodes around x with the slopes given there
fn hermite(
    nodes: &[Node],
    x: f64,
    value: impl Fn(&Node) -> f64,
    slope: impl Fn(&Node) -> f64,
) -> f64 {
    let at = nodes
        .partition_point(|node| node.x <= x)
        .clamp(1, nodes.len() - 1);
    let (a, b) = (&nodes[at - 1], &nodes[at]);
    let h = b.x - a.x;
    let s = (x - a.x) / h;
    let (s2, s3) = (s * s, s * s * s);
    (2.0 * s3 - 3.0 * s2 + 1.0) * value(a)
        + (s3 - 2.0 * s2 + s) * h * slope(a)
        + (3.0 * s2 - 2.0 * s3) * value(b)
        + (s3 - s2) * h * slope(b)
}

impl StateBundle {
    /// None where it is off, no upgrade stands out, or the grid would take more than
    /// `max_coarse_work`. With nothing left over, the coarse lattice at `split_cells`.
    pub fn split(
        &self,
        support_index: i64,
        skip_count: usize,
        reach: f64,
        probe: &mut Probe,
    ) -> Option<Lattice> {
        let tuning = &self.tuning;
        if tuning.split_share <= 0.0 && tuning.split_neff <= 0.0 {
            return None;
        }
        let shape = self.shape(support_index, skip_count);
        if !(shape.zero.2 > 0.0) || !shape.min_delta.is_finite() {
            return None;
        }
        let mut rest: Vec<&Support> = self
            .special_state
            .iter()
            .skip(skip_count)
            .map(|&u_index| self.support_from_index(u_index, support_index))
            .filter(|support| support.access_collapsed(false).len() > 1)
            .collect();
        // largest first, onto the grid while it stands out or the rest is too few
        rest.sort_by(|a, b| b.zero.2.total_cmp(&a.zero.2));
        let (mut total, mut squares) = (
            shape.zero.2,
            rest.iter()
                .map(|support| support.zero.2.powi(2))
                .sum::<f64>(),
        );
        let mut taken = 0;
        while taken < rest.len()
            && (rest[taken].zero.2 >= tuning.split_share * shape.zero.2
                || total * total < tuning.split_neff * squares)
        {
            total -= rest[taken].zero.2;
            squares -= rest[taken].zero.2.powi(2);
            taken += 1;
        }
        let on_grid: Vec<&Support> = rest.drain(..taken).collect();
        if on_grid.is_empty() {
            return None;
        }
        if rest.is_empty() {
            return self
                .coarse(support_index, skip_count, reach, tuning.split_cells, probe)
                .map(Lattice::Coarse);
        }

        let zero = rest
            .iter()
            .fold(KsTuple::default(), |sum, support| sum.add(support.zero));
        let low: f64 = rest.iter().map(|support| support.access_min(false)).sum();
        let high: f64 = rest.iter().map(|support| support.access_max(false)).sum();
        let sd = zero.2.sqrt();
        // no finer than a quarter of the cells a standard deviation of the whole sum, which a
        // rest that is next to nothing would make far too many; a whole number of the grid's own
        // spans where it has one, so outcomes on it stay put
        let mut step =
            (sd / tuning.split_cells).max(shape.zero.2.sqrt() / (4.0 * tuning.split_cells));
        let (grid_span, grid_delta) = span_of(on_grid.iter().copied());
        if grid_delta >= 1.0 {
            step = grid_span * (step / grid_span).floor().max(1.0);
        }
        // grid points past this are not needed
        let keep = if reach.is_finite() {
            (reach / step) as usize + 4
        } else {
            usize::MAX
        };
        let Some(Grid { start, pmf, added }) = grid(
            on_grid
                .iter()
                .map(|support| support.access_collapsed(false)),
            step,
            keep,
            tuning.max_coarse_work,
            Counter::SplitTooBig,
            probe,
        ) else {
            return self
                .coarse(support_index, skip_count, reach, tuning.split_cells, probe)
                .map(Lattice::Coarse);
        };
        let mut rest_sum = Rest {
            low,
            high,
            mean: zero.1,
            sd,
            smooth: sd.hypot(step),
            span: span_of(rest.iter().copied()).0,
            zero,
            nodes: Vec::new(),
        };
        if tuning.split_table > 0 {
            rest_sum.table(&rest, tuning.split_table, probe);
        }
        probe.count(Counter::Split);
        Some(Lattice::Split(Split {
            min_value: shape.min_value,
            max_value: shape.max_value,
            mean: shape.mean,
            // the grid starts from the minimum of what is on it, and every upgrade with one outcome
            origin: shape.min_value - low + start as f64 * step,
            step,
            pmf,
            added,
            rest: rest_sum,
        }))
    }
}
