//! Four controlled growth interventions, evaluated on a common origin universe.
use super::growth_pair::sorted_arm;
use super::{count, read_full, Summary};
use serde::Serialize;
use std::{fs::File, io::BufReader};

#[derive(Serialize)]
pub struct Effects {
    pub scores_00_10_01_11: [Option<f64>; 4],
    pub a_at_b_off: Option<f64>,
    pub a_at_b_on: Option<f64>,
    pub b_at_a_off: Option<f64>,
    pub b_at_a_on: Option<f64>,
    pub interaction: Option<f64>,
}
fn effects(x: [Option<f64>; 4]) -> Effects {
    let diff = |i: usize, j: usize| x[i].zip(x[j]).map(|(a, b)| a - b);
    let a_off = diff(1, 0);
    let a_on = diff(3, 2);
    Effects {
        scores_00_10_01_11: x,
        a_at_b_off: a_off,
        a_at_b_on: a_on,
        b_at_a_off: diff(2, 0),
        b_at_a_on: diff(3, 1),
        interaction: a_on.zip(a_off).map(|(p, q)| p - q),
    }
}
#[derive(Serialize)]
pub struct Target {
    id: String,
    residents: [u64; 4],
    requests: [u64; 4],
    effects: Effects,
}
impl Target {
    fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            residents: [0; 4],
            requests: [0; 4],
            effects: effects([None; 4]),
        }
    }
}
#[derive(Serialize)]
pub struct Report {
    schema: &'static str,
    arm_order: [&'static str; 4],
    arm_ledgers: Vec<Summary>,
    city: Effects,
    block_a: Target,
    block_b: Target,
}
fn check_factor(residents: [u64; 4], is_a: bool) -> bool {
    let [off, on, other, both] = if is_a {
        residents
    } else {
        [residents[0], residents[2], residents[1], residents[3]]
    };
    off == other && on == both && on > off
}
pub fn evaluate(ids: [&str; 2], paths: [&str; 4]) -> Result<Report, String> {
    if ids[0].is_empty() || ids[1].is_empty() || ids[0] == ids[1] {
        return Err("two distinct nonempty origin keys required".into());
    }
    let mut baseline = Vec::new();
    let mut baseline_scale = None;
    let mut targets = ids.map(Target::new);
    let mut city = [None; 4];
    let mut ledgers = Vec::with_capacity(4);
    for (arm_idx, &path) in paths.iter().enumerate() {
        let file = File::open(path).map_err(|e| format!("{path}: {e}"))?;
        let (full, arm) = sorted_arm(read_full(BufReader::new(file))?)?;
        let scale = (full.tau_s, full.budgets_s, full.end_s);
        if baseline_scale.get_or_insert(scale) != &scale {
            return Err("four arms need equal score scales, budgets and horizon".into());
        }
        if arm_idx > 0 && full.rows.len() != baseline.len() {
            return Err("origin universe differs".into());
        }
        let mut found = [false; 2];
        for (i, row) in full.rows.iter().enumerate() {
            let residents = count(&row.residents)?;
            let target = ids.iter().position(|id| *id == row.block);
            if arm_idx == 0 {
                baseline.push((row.block.clone(), residents));
            } else if row.block != baseline[i].0 || target.is_none() && residents != baseline[i].1 {
                return Err(format!(
                    "unexpected origin or non-target resident change at {}",
                    row.block
                ));
            }
            if let Some(j) = target {
                found[j] = true;
                targets[j].residents[arm_idx] = residents;
                targets[j].requests[arm_idx] = count(&row.counts.requested)?;
                targets[j].effects.scores_00_10_01_11[arm_idx] = row.impedance_mean;
            }
        }
        if found != [true; 2] {
            return Err("target origin absent from ledger".into());
        }
        city[arm_idx] = Some(arm.mean_impedance);
        ledgers.push(arm.ledger);
    }
    let [mut a, mut b] = targets;
    if !check_factor(a.residents, true) || !check_factor(b.residents, false) {
        return Err("target residents do not form the declared two-factor design".into());
    }
    a.effects = effects(a.effects.scores_00_10_01_11);
    b.effects = effects(b.effects.scores_00_10_01_11);
    Ok(Report {
        schema: "qim_fixed_growth_factorial_v1",
        arm_order: ["00_neither", "10_only_a", "01_only_b", "11_both"],
        arm_ledgers: ledgers,
        city: effects(city),
        block_a: a,
        block_b: b,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controlled_effects_and_interaction() {
        let e = effects([Some(0.125), Some(0.25), Some(0.5), Some(0.875)]);
        assert_eq!(
            (
                e.a_at_b_off,
                e.a_at_b_on,
                e.b_at_a_off,
                e.b_at_a_on,
                e.interaction
            ),
            (
                Some(0.125),
                Some(0.375),
                Some(0.375),
                Some(0.625),
                Some(0.25)
            )
        );
        let s = effects([Some(0.125), Some(0.25), None, Some(0.875)]);
        assert!(s.interaction.is_none() && s.a_at_b_on.is_none());
        assert_eq!(s.a_at_b_off, Some(0.125));
    }
    #[test]
    fn factor_requires_matching_margin_and_fixed_other_level() {
        assert!(check_factor([20, 120, 20, 120], true));
        assert!(check_factor([20, 20, 120, 120], false));
        assert!(!check_factor([20, 120, 20, 121], true));
        assert!(!check_factor([20, 120, 20, 120], false));
    }
}
