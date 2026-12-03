//! Exact sparse product-measure diagnostics for common-day Q03 updates.
//! The only aggregation is an unchanged destination complement; no joint tensor
//! is materialized. All reductions use canonical numeric-ID order.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = super::super::Result<T>;
type Window = [f64; 3];
type ChoiceRows = BTreeMap<(u32, u32), BTreeMap<u32, f64>>;
type TargetTuple = (u32, u32, u32, f64, f64, bool, Vec<(u32, f64)>);
const NORM_TOL: f64 = 1e-12;
const TV_TOL: f64 = 1e-10;
const HORIZON: f64 = 86_400.;

struct Target {
    profile: usize,
    demand: f64,
    total_stock: f64,
    stock: BTreeMap<u32, f64>,
    positive_destinations: usize,
}
struct Domain {
    population: f64,
    homes: BTreeMap<u32, f64>,
    targets: BTreeMap<u32, Target>,
    modes: Vec<f64>,
    profiles: Vec<Vec<Window>>,
    choices: ChoiceRows,
}
struct Partition {
    masses: Vec<(f64, f64)>,
    tv: f64,
}

fn finite(v: &Value) -> Result<f64> {
    Ok(v.as_f64()
        .filter(|v| v.is_finite())
        .ok_or("nonfinite certificate value")?)
}
fn sum_valid(sum: f64, expected: f64) -> bool {
    sum.is_finite()
        && expected.is_finite()
        && expected > 0.
        && (sum - expected).abs() <= NORM_TOL * expected
}
fn label(labels: &[String], id: u32) -> Result<()> {
    if labels.get(id as usize).is_none_or(String::is_empty) {
        return Err("unknown certificate label".into());
    }
    Ok(())
}

/// Remove precisely the allowed derived identities and mutable factor fields.
/// Calendar target ordering and every non-outward target field remain fixed.
fn fixed_view(v: &Value) -> Result<Value> {
    let mut out = v.clone();
    let st = out["static"]
        .as_object_mut()
        .ok_or("missing manifest static object")?;
    st.remove("identity");
    st.remove("schedule_identity");
    let cal = out["calendar"]
        .as_object_mut()
        .ok_or("missing manifest calendar")?;
    for key in [
        "schedule_identity",
        "destination_choice",
        "modes",
        "profiles",
    ] {
        cal.remove(key);
    }
    let targets = cal
        .get_mut("targets")
        .and_then(Value::as_array_mut)
        .ok_or("missing targets")?;
    for target in targets {
        let t = target
            .as_array_mut()
            .filter(|r| r.len() == 7)
            .ok_or("invalid certificate target tuple")?;
        t[1] = Value::Null;
    }
    Ok(out)
}

fn modes_metadata(v: &Value) -> Result<Value> {
    let rows = v["calendar"]["modes"]
        .as_array()
        .ok_or("missing mode tuples")?;
    let mut result = Vec::with_capacity(rows.len());
    for r in rows {
        let mut r = r
            .as_array()
            .filter(|r| r.len() == 5)
            .ok_or("invalid certificate mode tuple")?
            .clone();
        r[2] = Value::Null;
        result.push(Value::Array(r));
    }
    Ok(Value::Array(result))
}

fn validate_profile(windows: &[Window]) -> Result<()> {
    if windows.is_empty() {
        return Err("empty outward profile".into());
    }
    let mut previous_end = 0.;
    let mut mass = 0.;
    for &[a, b, p] in windows {
        if !a.is_finite()
            || !b.is_finite()
            || !p.is_finite()
            || a < 0.
            || b > HORIZON
            || a >= b
            || p <= 0.
            || a < previous_end
        {
            return Err("invalid, unordered or overlapping outward profile".into());
        }
        previous_end = b;
        mass += p;
    }
    if !sum_valid(mass, 1.) {
        return Err("outward profile mass is not one".into());
    }
    Ok(())
}

fn domain(manifest: &Value) -> Result<Domain> {
    let cal = &manifest["calendar"];
    let labels: Vec<String> = serde_json::from_value(cal["labels"].clone())?;
    let population = finite(&cal["config"][0])?;
    if population <= 0. {
        return Err("nonpositive certificate population".into());
    }
    let home_rows: Vec<(u32, f64, u32)> = serde_json::from_value(cal["homes"].clone())?;
    let mut homes = BTreeMap::new();
    for (id, mass, _) in home_rows {
        label(&labels, id)?;
        if !mass.is_finite() || mass < 0. || homes.insert(id, mass).is_some() {
            return Err("invalid or duplicate certificate home".into());
        }
    }
    if !sum_valid(homes.values().sum(), population) {
        return Err("certificate home population mismatch".into());
    }
    let profiles: Vec<Vec<Window>> = serde_json::from_value(cal["profiles"].clone())?;
    // Appended profiles are scientific declarations too; reject malformed
    // inactive appendices instead of creating a latent malformed input.
    for profile in &profiles {
        validate_profile(profile)?;
    }
    let target_rows: Vec<TargetTuple> = serde_json::from_value(cal["targets"].clone())?;
    let mut targets = BTreeMap::new();
    for (id, outward, return_profile, demand, total_stock, external, ds) in target_rows {
        label(&labels, id)?;
        if external
            || !demand.is_finite()
            || demand < 0.
            || !total_stock.is_finite()
            || total_stock <= 0.
            || outward as usize >= profiles.len()
            || return_profile as usize >= profiles.len()
        {
            return Err("invalid certificate target/profile".into());
        }
        let mut stock = BTreeMap::new();
        let mut positive_destinations = 0usize;
        for (d, s) in ds {
            label(&labels, d)?;
            if !s.is_finite() || s < 0. || stock.insert(d, s).is_some() {
                return Err("invalid or duplicate destination stock".into());
            }
            positive_destinations += usize::from(s > 0.);
        }
        if !sum_valid(stock.values().sum(), total_stock) {
            return Err("certificate destination stock normalization".into());
        }
        if targets
            .insert(
                id,
                Target {
                    profile: outward as usize,
                    demand,
                    total_stock,
                    stock,
                    positive_destinations,
                },
            )
            .is_some()
        {
            return Err("duplicate certificate purpose".into());
        }
    }
    if targets.is_empty() {
        return Err("no certificate targets".into());
    }
    let mode_rows = cal["modes"].as_array().ok_or("missing modes")?;
    let mut modes = Vec::with_capacity(mode_rows.len());
    let mut mode_ids = BTreeSet::new();
    for row in mode_rows {
        let row = row
            .as_array()
            .filter(|r| r.len() == 5)
            .ok_or("invalid certificate mode tuple")?;
        let id = u32::try_from(row[0].as_u64().ok_or("invalid mode label")?)?;
        let class_id = u32::try_from(row[1].as_u64().ok_or("invalid mode class label")?)?;
        label(&labels, id)?;
        label(&labels, class_id)?;
        let share = finite(&row[2])?;
        let occupancy = finite(&row[3])?;
        if share <= 0. || occupancy <= 0. || !row[4].is_boolean() || !mode_ids.insert(id) {
            return Err("nonpositive or duplicate certificate mode".into());
        }
        modes.push(share);
    }
    if !sum_valid(modes.iter().sum(), 1.) {
        return Err("certificate modes do not sum to one".into());
    }
    let mut choices = BTreeMap::new();
    if let Some(raw) = cal.get("destination_choice") {
        let rows: Vec<(u32, u32, Vec<(u32, f64)>)> = serde_json::from_value(raw.clone())?;
        for (home, purpose, destinations) in rows {
            let target = targets.get(&purpose).ok_or("unknown choice purpose")?;
            if !homes.contains_key(&home)
                || destinations.is_empty()
                || choices.contains_key(&(home, purpose))
            {
                return Err("unknown or duplicate certificate choice row".into());
            }
            let mut old_sum = 0.;
            let mut new_sum = 0.;
            let mut supplied = BTreeMap::new();
            for (d, w) in destinations {
                let s = *target.stock.get(&d).ok_or("unknown choice destination")?;
                if s <= 0. || !w.is_finite() || w <= 0. || supplied.insert(d, w).is_some() {
                    return Err("invalid or duplicate certificate choice weight".into());
                }
                old_sum += s;
                new_sum += w;
            }
            // Same relative tolerance as the owning destination kernel.
            if !sum_valid(new_sum, old_sum) {
                return Err("certificate choice row normalization".into());
            }
            supplied.retain(|d, w| *w != target.stock[d]);
            choices.insert((home, purpose), supplied);
        }
    }
    Ok(Domain {
        population,
        homes,
        targets,
        modes,
        profiles,
        choices,
    })
}

fn partition(old: &[Window], new: &[Window]) -> Result<Partition> {
    let mut endpoints = Vec::with_capacity(2 * (old.len() + new.len()));
    for w in old.iter().chain(new) {
        endpoints.extend_from_slice(&w[..2]);
    }
    endpoints.sort_by(f64::total_cmp);
    endpoints.dedup();
    let mut positions = [0usize; 2];
    let mut totals = [0.; 2];
    let mut tv = 0.;
    let mut masses = Vec::with_capacity(endpoints.len().saturating_sub(1));
    for ab in endpoints.windows(2) {
        let (a, b) = (ab[0], ab[1]);
        let mut pair = [0.; 2];
        for (j, windows) in [old, new].into_iter().enumerate() {
            while positions[j] < windows.len() && windows[positions[j]][1] <= a {
                positions[j] += 1;
            }
            if let Some(&[start, end, p]) = windows.get(positions[j]) {
                if start <= a && b <= end {
                    pair[j] = p * ((b - a) / (end - start));
                    if !pair[j].is_finite() || pair[j] <= 0. {
                        return Err("common-partition probability underflow".into());
                    }
                }
            }
            totals[j] += pair[j];
        }
        if (pair[0] > 0.) != (pair[1] > 0.) {
            return Err("Q03 outward time support changed".into());
        }
        tv += (pair[1] - pair[0]).abs() / 2.;
        masses.push((pair[0], pair[1])); // Includes zero-mass gaps exactly.
    }
    if !totals.iter().all(|s| sum_valid(*s, 1.)) {
        return Err("common-partition normalization residual".into());
    }
    Ok(Partition { masses, tv })
}

fn term_count(destinations: usize, modes: usize, intervals: usize) -> Result<u64> {
    Ok(u64::try_from(destinations)?
        .checked_mul(u64::try_from(modes)?)
        .and_then(|n| n.checked_mul(intervals as u64))
        .ok_or("certificate term count overflow")?)
}

fn bounds(tv: f64, d: f64, m: f64, t: f64) -> Result<(f64, f64, f64)> {
    if [tv, d, m, t].iter().any(|x| !x.is_finite() || *x < 0.) {
        return Err("invalid probability distance".into());
    }
    let lower = d.max(m).max(t);
    let upper = 1. - (1. - d) * (1. - m) * (1. - t);
    let residual = (lower - tv).max(tv - upper).max(tv - 1.).max(0.);
    if residual > TV_TOL {
        return Err("product TV bound residual".into());
    }
    Ok((lower, upper, residual))
}

pub(super) fn compare(before: &Value, after: &Value) -> Result<Value> {
    if fixed_view(before)? != fixed_view(after)?
        || modes_metadata(before)? != modes_metadata(after)?
    {
        return Err("Q03 immutable fields or mode metadata changed".into());
    }
    let old_profiles = before["calendar"]["profiles"]
        .as_array()
        .ok_or("missing prior profiles")?;
    let new_profiles = after["calendar"]["profiles"]
        .as_array()
        .ok_or("missing next profiles")?;
    if new_profiles.len() < old_profiles.len()
        || new_profiles[..old_profiles.len()] != old_profiles[..]
    {
        return Err("Q03 profiles are not append-only".into());
    }
    let old = domain(before)?;
    let new = domain(after)?;
    let mode_tv = old
        .modes
        .iter()
        .zip(&new.modes)
        .map(|(a, b)| (a - b).abs() / 2.)
        .sum::<f64>();
    let mut partitions = BTreeMap::new();
    for (&g, target) in &old.targets {
        let next = new.targets.get(&g).ok_or("missing next purpose")?;
        partitions.insert(
            g,
            partition(&old.profiles[target.profile], &new.profiles[next.profile])?,
        );
    }
    let outward_persons: f64 = old.targets.values().map(|t| t.demand).sum();
    if !outward_persons.is_finite() || outward_persons <= 0. {
        return Err("certificate requires positive total outward demand".into());
    }
    let mut rows = Vec::new();
    let mut joint_mass = 0.;
    let mut destination_mass = 0.;
    let mut time_mass = 0.;
    let mut upper_mass = 0.;
    let mut row_mass = 0.;
    let mut max_tv: f64 = 0.;
    let mut max_bound_residual: f64 = 0.;
    let mut max_normalization_residual: f64 = 0.;
    let mut terms = 0u64;
    let mut dense_terms = 0u64;
    let empty = BTreeMap::new();
    for (&home, &home_mass) in &old.homes {
        for (&purpose, target) in &old.targets {
            let amount = target.demand * (home_mass / old.population);
            if !amount.is_finite() {
                return Err("outward row demand overflow".into());
            }
            if amount == 0. {
                continue;
            }
            let previous = old.choices.get(&(home, purpose)).unwrap_or(&empty);
            let next = new.choices.get(&(home, purpose)).unwrap_or(&empty);
            let union: BTreeSet<_> = previous.keys().chain(next.keys()).copied().collect();
            let mut destinations = Vec::with_capacity(union.len() + 1);
            let mut union_stock = 0.;
            let mut destination_tv = 0.;
            for d in &union {
                let stock = *target.stock.get(d).ok_or("unknown union destination")?;
                let p = *previous.get(d).unwrap_or(&stock) / target.total_stock;
                let q = *next.get(d).unwrap_or(&stock) / target.total_stock;
                if !p.is_finite() || !q.is_finite() || p <= 0. || q <= 0. {
                    return Err("destination probability underflow".into());
                }
                union_stock += stock;
                destination_tv += (q - p).abs() / 2.;
                destinations.push((p, q));
            }
            // If all positive stock entries are explicitly represented, the
            // complement is structurally zero, regardless of summation roundoff.
            let complement = if union.len() == target.positive_destinations {
                0.
            } else {
                let mass = (target.total_stock - union_stock) / target.total_stock;
                if !mass.is_finite() || mass <= 0. {
                    return Err("unchanged destination complement underflow".into());
                }
                mass
            };
            if complement > 0. {
                destinations.push((complement, complement));
            }
            let old_total: f64 = destinations.iter().map(|p| p.0).sum();
            let new_total: f64 = destinations.iter().map(|p| p.1).sum();
            if !sum_valid(old_total, 1.) || !sum_valid(new_total, 1.) {
                return Err("sparse destination normalization residual".into());
            }
            max_normalization_residual = max_normalization_residual
                .max((old_total - 1.).abs())
                .max((new_total - 1.).abs());
            let part = &partitions[&purpose];
            let mut joint_tv = 0.;
            for &(p, q) in &destinations {
                for (&a, &b) in old.modes.iter().zip(&new.modes) {
                    for &(f, g) in &part.masses {
                        joint_tv += (q * b * g - p * a * f).abs() / 2.;
                    }
                }
            }
            let (lower, upper, residual) = bounds(joint_tv, destination_tv, mode_tv, part.tv)?;
            let row_terms = term_count(destinations.len(), old.modes.len(), part.masses.len())?;
            let row_dense = term_count(
                target.positive_destinations,
                old.modes.len(),
                part.masses.len(),
            )?;
            terms = terms
                .checked_add(row_terms)
                .ok_or("certificate terms overflow")?;
            dense_terms = dense_terms
                .checked_add(row_dense)
                .ok_or("dense certificate terms overflow")?;
            row_mass += amount;
            joint_mass += amount * joint_tv;
            destination_mass += amount * destination_tv;
            time_mass += amount * part.tv;
            upper_mass += amount * upper;
            max_tv = max_tv.max(joint_tv);
            max_bound_residual = max_bound_residual.max(residual);
            rows.push(json!({
                "home":home,"purpose":purpose,"outward_persons":amount,
                "joint_tv":joint_tv,"mode_tv":mode_tv,"destination_tv":destination_tv,
                "time_tv":part.tv,"lower_bound":lower,"upper_bound":upper,
                "complement_mass":complement,"terms":row_terms,"dense_terms":row_dense
            }));
        }
    }
    if !sum_valid(row_mass, outward_persons) {
        return Err("certificate row-demand normalization".into());
    }
    let joint_tv = joint_mass / outward_persons;
    let destination_tv = destination_mass / outward_persons;
    let time_tv = time_mass / outward_persons;
    let lower = mode_tv.max(destination_tv).max(time_tv);
    let upper = upper_mass / outward_persons;
    max_bound_residual = max_bound_residual
        .max(lower - joint_tv)
        .max(joint_tv - upper);
    if !joint_tv.is_finite() || max_bound_residual > TV_TOL {
        return Err("city product TV bound residual".into());
    }
    Ok(json!({
        "schema":"qim_joint_product_tv_v1",
        "outward_persons":outward_persons,"joint_tv":joint_tv,
        "mode_tv":mode_tv,"destination_tv":destination_tv,"time_tv":time_tv,
        "lower_bound":lower,"upper_bound":upper,"max_joint_tv":max_tv,
        "normalization_residual_max":max_normalization_residual,
        "tv_bound_residual_max":max_bound_residual,
        "rows":rows,"terms":terms,"dense_terms":dense_terms,
        "fixed_fields_preserved":true
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        json!({
            "schema":"native_fixture","byte_budget":8589934592u64,
            "static":{"identity":"old-static","schedule_identity":"old-schedule",
                      "city_identity":"city","step_s":5.0,"roads":[1,2]},
            "calendar":{
                "city_identity":"city","schedule_identity":"old-schedule",
                "config":[10.0,0.2,0.0,3600.0,1000.0],
                "labels":["null","home-a","home-b","job-a","job-b","job-c",
                          "work","car","bus","noncar"],
                "homes":[[1,4.0,0],[2,6.0,0]],
                "targets":[[6,0,1,10.0,10.0,false,[[3,2.0],[4,3.0],[5,5.0]]]],
                "modes":[[7,7,0.6,1.25,false],[8,8,0.25,25.0,false],
                         [9,0,0.15,1.0,true]],
                "profiles":[[[0.0,3600.0,0.5],[7200.0,10800.0,0.5]],
                            [[3600.0,7200.0,1.0]]],
                "freight":[[1,3,1.0]],"freight_profile":1,"laws":[0]
            }
        })
    }

    fn number(v: &Value, key: &str) -> f64 {
        v[key].as_f64().unwrap()
    }

    fn revised() -> Value {
        let mut after = fixture();
        after["static"]["identity"] = json!("next-static");
        after["static"]["schedule_identity"] = json!("next-schedule");
        after["calendar"]["schedule_identity"] = json!("next-schedule");
        for (i, share) in [0.5, 0.3, 0.2].into_iter().enumerate() {
            after["calendar"]["modes"][i][2] = json!(share);
        }
        after["calendar"]["destination_choice"] = json!([[1, 6, [[3, 3.0], [4, 2.0]]]]);
        after["calendar"]["profiles"]
            .as_array_mut()
            .unwrap()
            .push(json!([
                [0.0, 1800.0, 0.2],
                [1800.0, 3600.0, 0.3],
                [7200.0, 10800.0, 0.5]
            ]));
        after["calendar"]["targets"][0][1] = json!(2);
        after
    }

    #[test]
    fn certificate_identity_and_common_partition_gaps() {
        let before = fixture();
        let mut after = before.clone();
        after["calendar"]["profiles"]
            .as_array_mut()
            .unwrap()
            .push(json!([
                [0.0, 1800.0, 0.25],
                [1800.0, 3600.0, 0.25],
                [7200.0, 9000.0, 0.25],
                [9000.0, 10800.0, 0.25]
            ]));
        after["calendar"]["targets"][0][1] = json!(2);
        let same = compare(&before, &before).unwrap();
        let partition = compare(&before, &after).unwrap();
        assert_eq!(number(&same, "joint_tv"), 0.0);
        assert!(number(&partition, "joint_tv").abs() < 1e-15);
        assert_eq!(number(&partition, "outward_persons"), 10.0);
        assert_eq!(partition["fixed_fields_preserved"], true);
    }

    #[test]
    fn certificate_sparse_matches_explicit_cells() {
        let before = fixture();
        let after = revised();
        let got = compare(&before, &after).unwrap();
        let old_modes = [0.6_f64, 0.25, 0.15];
        let new_modes = [0.5_f64, 0.3, 0.2];
        // Independent uniform 1800 s cells include both zero-mass gap cells.
        let old_times = [0.25_f64, 0.25, 0.0, 0.0, 0.25, 0.25];
        let new_times = [0.2_f64, 0.3, 0.0, 0.0, 0.25, 0.25];
        let old_dest = [0.2_f64, 0.3, 0.5];
        let new_dest = [[0.3_f64, 0.2, 0.5], old_dest];
        let mut expected = 0.0;
        for (r, mass) in [0.4, 0.6].into_iter().enumerate() {
            let mut delta = 0.0;
            for d in 0..3 {
                for m in 0..3 {
                    for h in 0..6 {
                        delta += (new_dest[r][d] * new_modes[m] * new_times[h]
                            - old_dest[d] * old_modes[m] * old_times[h])
                            .abs()
                            / 2.0;
                    }
                }
            }
            expected += mass * delta;
        }
        assert!((number(&got, "joint_tv") - expected).abs() < 1e-14);
        assert!((number(&got, "mode_tv") - 0.1).abs() < 1e-14);
        assert!((number(&got, "destination_tv") - 0.04).abs() < 1e-14);
        assert!((number(&got, "time_tv") - 0.05).abs() < 1e-14);
        assert!(got["terms"].as_u64().unwrap() < got["dense_terms"].as_u64().unwrap());
        for row in got["rows"].as_array().unwrap() {
            assert!(number(row, "joint_tv") + 1e-12 >= number(row, "lower_bound"));
            assert!(number(row, "joint_tv") <= number(row, "upper_bound") + 1e-12);
        }
    }

    #[test]
    fn certificate_zero_complement() {
        let before = fixture();
        let mut after = before.clone();
        after["calendar"]["destination_choice"] = json!([[1, 6, [[3, 3.0], [4, 4.0], [5, 3.0]]]]);
        let got = compare(&before, &after).unwrap();
        assert!((number(&got, "joint_tv") - 0.08).abs() < 1e-14);
        assert_eq!(number(&got["rows"][0], "complement_mass"), 0.0);
    }

    #[test]
    fn certificate_rejects_invalid_rows_modes_support_and_fixed_fields() {
        let before = fixture();
        let mut cases = Vec::new();
        let mut v = before.clone();
        v["calendar"]["destination_choice"] = json!([[1, 6, [[3, 3.0]]]]);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["destination_choice"] = json!([[1, 6, [[99, 2.0]]]]);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["destination_choice"] = json!([[1, 6, [[3, 2.0], [3, 2.0]]]]);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["destination_choice"] = json!([[1, 6, [[3, -1.0], [4, 6.0]]]]);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["modes"][0][2] = json!(0.7);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["modes"][0][2] = json!(0.0);
        v["calendar"]["modes"][1][2] = json!(0.85);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["modes"][0][3] = json!(2.0);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["profiles"][0][0][2] = json!(0.4);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["profiles"]
            .as_array_mut()
            .unwrap()
            .push(json!([[0.0, 7200.0, 0.5], [3600.0, 10800.0, 0.5]]));
        v["calendar"]["targets"][0][1] = json!(2);
        cases.push(v);
        let mut v = before.clone();
        v["calendar"]["profiles"]
            .as_array_mut()
            .unwrap()
            .push(json!([[7200.0, 10800.0, 0.5], [0.0, 3600.0, 0.5]]));
        v["calendar"]["targets"][0][1] = json!(2);
        cases.push(v);
        let mut v = before.clone();
        v["static"]["roads"] = json!([1, 3]);
        cases.push(v);
        for (i, after) in cases.into_iter().enumerate() {
            assert!(
                compare(&before, &after).is_err(),
                "accepted malformed case {i}"
            );
        }
    }
}
