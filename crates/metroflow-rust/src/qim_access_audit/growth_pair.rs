//! Compare two complete, origin-keyed outward-person ledgers on the same city geography.
//! External run/stock lineage is checked by the campaign harness. This computation
//! is also meaningful for two independently supplied valid ledgers with shared keys.
use super::{count, read_full, validate_full, Full, Summary};
use serde::Serialize;
use std::io::Read;

#[derive(Clone, Debug, Serialize)]
pub struct Arm {
    pub ledger: Summary,
    pub mean_impedance: f64,
}

#[derive(Debug, Serialize)]
pub struct Pair {
    pub schema: &'static str,
    pub arms: [Arm; 2],
    pub common_observed: usize,
    pub neither_observed: usize,
    pub newly_observed: usize,
    pub formerly_observed: usize,
    pub entrant_share: f64,
    pub exit_share: f64,
    pub within: f64,
    pub composition: f64,
    pub turnover: f64,
    pub delta: f64,
    pub closure_residual: f64,
}

#[derive(Default)]
struct Terms {
    within: f64,
    composition: f64,
    turnover: f64,
    common: usize,
    neither: usize,
    entrants: usize,
    exits: usize,
    entrant_share: f64,
    exit_share: f64,
}

impl Terms {
    // Positive mass in an arm requires an observed score. A zero share has no score.
    fn add(&mut self, p: [f64; 2], m: [Option<f64>; 2]) {
        match m {
            [Some(a), Some(b)] => {
                self.common += 1;
                self.within += 0.5 * (p[1] + p[0]) * (b - a);
                self.composition += 0.5 * (b + a) * (p[1] - p[0]);
            }
            [None, Some(b)] => {
                self.entrants += 1;
                self.entrant_share += p[1];
                self.turnover += p[1] * b;
            }
            [Some(a), None] => {
                self.exits += 1;
                self.exit_share += p[0];
                self.turnover -= p[0] * a;
            }
            [None, None] => self.neither += 1,
        }
    }
}

pub(super) fn sorted_arm(mut f: Full) -> Result<(Full, Arm), String> {
    let ledger = validate_full(&f)?;
    if ledger.requested == 0 {
        return Err("undefined city mean with zero requests".into());
    }
    f.rows.sort_unstable_by(|a, b| a.block.cmp(&b.block));
    let mut moment = 0.0;
    for row in &f.rows {
        if let Some(score) = row.impedance_mean {
            moment += count(&row.counts.requested)? as f64 * score;
        }
    }
    let mean_impedance = moment / ledger.requested as f64;
    Ok((
        f,
        Arm {
            ledger,
            mean_impedance,
        },
    ))
}

pub fn compare_access(left: impl Read, right: impl Read) -> Result<Pair, String> {
    pair(
        &sorted_arm(read_full(left)?)?,
        &sorted_arm(read_full(right)?)?,
    )
}

fn pair((a, arm0): &(Full, Arm), (b, arm1): &(Full, Arm)) -> Result<Pair, String> {
    if a.tau_s != b.tau_s || a.budgets_s != b.budgets_s || a.end_s != b.end_s {
        return Err("different access scale, budgets or horizon".into());
    }
    // A missing key cannot be silently substituted for an explicit zero-request row.
    if a.rows.len() != b.rows.len() {
        return Err("origin universe differs".into());
    }
    let mut terms = Terms::default();
    for (left, right) in a.rows.iter().zip(&b.rows) {
        if left.block != right.block {
            return Err(format!(
                "different origin keys: {} / {}",
                left.block, right.block
            ));
        }
        let shares = [
            count(&left.counts.requested)? as f64 / arm0.ledger.requested as f64,
            count(&right.counts.requested)? as f64 / arm1.ledger.requested as f64,
        ];
        terms.add(shares, [left.impedance_mean, right.impedance_mean]);
    }
    let delta = arm1.mean_impedance - arm0.mean_impedance;
    let closure_residual = delta - (terms.within + terms.composition + terms.turnover);
    Ok(Pair {
        schema: "qim_requested_growth_pair_v1",
        arms: [arm0.clone(), arm1.clone()],
        common_observed: terms.common,
        neither_observed: terms.neither,
        newly_observed: terms.entrants,
        formerly_observed: terms.exits,
        entrant_share: terms.entrant_share,
        exit_share: terms.exit_share,
        within: terms.within,
        composition: terms.composition,
        turnover: terms.turnover,
        delta,
        closure_residual,
    })
}

#[derive(Debug, Serialize)]
pub struct PathSummary {
    pub transitions: Vec<Pair>,
    pub endpoint: Pair,
    pub sum_of_transition_deltas: f64,
    pub telescoping_residual: f64,
}

/// Read every ledger exactly once. Keep the initial, previous and next arm only.
pub fn trajectory(paths: &[String]) -> Result<PathSummary, String> {
    let open = |path: &str| {
        let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
        sorted_arm(read_full(std::io::BufReader::new(file))?)
    };
    if paths.len() < 2 {
        return Err("trajectory requires at least two chronological access files".into());
    }
    let initial = open(&paths[0])?;
    let mut previous = None;
    let mut transitions = Vec::with_capacity(paths.len() - 1);
    for path in &paths[1..] {
        let current = open(path)?;
        transitions.push(pair(previous.as_ref().unwrap_or(&initial), &current)?);
        previous = Some(current);
    }
    let endpoint = pair(&initial, previous.as_ref().expect("at least two inputs"))?;
    let sum_of_transition_deltas = transitions.iter().map(|t| t.delta).sum::<f64>();
    let telescoping_residual = endpoint.delta - sum_of_transition_deltas;
    Ok(PathSummary {
        transitions,
        endpoint,
        sum_of_transition_deltas,
        telescoping_residual,
    })
}

#[cfg(test)]
mod tests {
    use super::Terms;

    #[test]
    fn asymmetric_shares_and_means() {
        let mut t = Terms::default();
        t.add([0.5, 0.25], [Some(0.), Some(1.)]);
        t.add([0.5, 0.75], [Some(1.), Some(1.)]);
        assert_eq!((t.within, t.composition, t.turnover), (0.375, 0.125, 0.));
    }

    #[test]
    fn explicit_entry_exit_and_empty() {
        let mut t = Terms::default();
        t.add([1., 0.], [Some(1.), None]);
        t.add([0., 1.], [None, Some(0.)]);
        t.add([0., 0.], [None, None]);
        assert_eq!((t.entrant_share, t.exit_share, t.turnover), (1., 1., -1.));
        assert_eq!((t.common, t.entrants, t.exits, t.neither), (0, 1, 1, 1));
    }
}
