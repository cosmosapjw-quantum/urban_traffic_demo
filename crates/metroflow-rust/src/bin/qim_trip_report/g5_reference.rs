//! Independent G5 diagnostics, ported from the archived Python oracle.
//! The formulas, RK4 step, windows and acceptance tolerances are unchanged.
//! No production road/traversal solver is used to construct these references.
use super::Res;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path};

const EXACT_COUNT: u64 = 9_007_199_254_740_992;
const RK4_STEP: f64 = 1e-3;
const RK4_MAX_STEPS: usize = 10_000_000;

#[derive(Deserialize)]
struct Cases {
    corridor: Corridor,
    merge: Merge,
    diverge: Diverge,
    free_traversal: FreeTraversal,
    finite_storage: FiniteStorage,
}
#[derive(Deserialize)]
struct Corridor {
    links: usize,
    length_m: f64,
    lanes: f64,
    footprint_m: f64,
    capacity_veh_s: f64,
    free_speed_m_s: f64,
    inflow_veh_s: f64,
    cut_on_s: f64,
    cut_off_s: f64,
    runs: Vec<CorridorRun>,
}
#[derive(Deserialize)]
struct CorridorRun {
    dt: f64,
    wave_speed: f64,
    law: String,
    cut_factor: f64,
    link_counts_per_step_then_source_pending: Vec<Vec<u64>>,
    sink_times: Vec<f64>,
}
// Exported events are [atom_id, from, to_or_minus_one, start_s, end_s].
type Event = (u64, u64, i64, f64, f64);
#[derive(Deserialize)]
struct Merge {
    weights: [f64; 2],
    receive: f64,
    events: Vec<Event>,
}
#[derive(Deserialize)]
struct Diverge {
    red_on_branch_b: [f64; 2],
    branch_b_storage_m: f64,
    events: Vec<Event>,
}
#[derive(Deserialize)]
struct FreeTraversal {
    class: Vec<f64>,
    rows_len_vmax_v0_time: Vec<[f64; 4]>,
}
#[derive(Deserialize)]
struct FiniteStorage {
    storage_m: f64,
    footprint_m: f64,
    peak_atoms_by_law: BTreeMap<String, u64>,
}
#[derive(Clone, Copy, PartialEq)]
enum Law {
    Kinematic,
    Spatial,
    Point,
}
fn require(ok: bool, why: &str) -> Res<()> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn positive(x: f64, why: &str) -> Res<()> {
    require(x.is_finite() && x > 0., why)
}
fn nonnegative(x: f64, why: &str) -> Res<()> {
    require(x.is_finite() && x >= 0., why)
}
fn law(name: &str) -> Res<Law> {
    // Preserve the historical prefix convention for versioned law names.
    if name.starts_with("kinematic") {
        Ok(Law::Kinematic)
    } else if name.starts_with("spatial") {
        Ok(Law::Spatial)
    } else if name.starts_with("point") {
        Ok(Law::Point)
    } else {
        Err(format!("unsupported G5 law: {name}").into())
    }
}
fn events_valid(events: &[Event]) -> Res<()> {
    for e in events {
        nonnegative(e.3, "event start must be finite and nonnegative")?;
        nonnegative(e.4, "event end must be finite and nonnegative")?;
        require(e.2 >= -1 && e.4 >= e.3, "event destination/time order")?;
    }
    Ok(())
}
// CPython float // first removes fmod's remainder. floor(x/y) alone differs
// at decimal boundaries (e.g. 0.9 // 0.1 == 8), so retain that convention.
fn floor_count(x: f64, y: f64) -> Res<u64> {
    nonnegative(x, "storage must be finite and nonnegative")?;
    positive(y, "footprint must be finite and positive")?;
    let div = (x - x % y) / y;
    let floor = div.floor();
    let count = if div - floor > 0.5 { floor + 1. } else { floor };
    require(
        count.is_finite() && count <= EXACT_COUNT as f64,
        "storage count outside exact range",
    )?;
    Ok(count as u64)
}

#[derive(Serialize)]
struct Link {
    link: usize,
    distance_up_m: f64,
    distance_down_m: f64,
    plateau: u64,
    predicted_load: f64,
    t_full: Option<f64>,
    predicted_t_full: f64,
    lwr_t_full: f64,
    sq_t_full_dt0: f64,
    reached_in_lwr: bool,
    t_drop: Option<f64>,
    lwr_t_drop: f64,
}
fn corridor_run(c: &Corridor, r: &CorridorRun) -> Res<Value> {
    let kind = law(&r.law)?;
    positive(r.dt, "corridor dt must be finite and positive")?;
    positive(
        r.wave_speed,
        "corridor wave speed must be finite and positive",
    )?;
    require(
        r.cut_factor.is_finite() && (0.0..=1.0).contains(&r.cut_factor),
        "corridor cut factor outside [0,1]",
    )?;
    let (n, len, dt, w) = (c.links, c.length_m, r.dt, r.wave_speed);
    let (t_on, t_off, qu) = (c.cut_on_s, c.cut_off_s, c.inflow_veh_s);
    let kj = c.lanes / c.footprint_m;
    let qb = r.cut_factor * c.capacity_veh_s;
    let ku = qu / c.free_speed_m_s;
    let kb = kj - qb / w;
    let k_sq = kj - qb * dt / len;
    require(
        qu > qb && kb > ku && k_sq > ku,
        "G5 corridor requires a positive upstream shock speed",
    )?;
    let u_lwr = (qu - qb) / (kb - ku);
    let u_sq = (qu - qb) / (kj - ku);
    let u_sq_dt = (qu - qb) / (k_sq - ku);
    require(
        [
            kj,
            qb,
            ku,
            kb,
            k_sq,
            u_lwr,
            u_sq,
            u_sq_dt,
            kb * len,
            kj * len,
        ]
        .iter()
        .all(|x| x.is_finite()),
        "nonfinite corridor reference",
    )?;
    let counts = &r.link_counts_per_step_then_source_pending;
    require(!counts.is_empty(), "empty corridor history")?;
    for row in counts {
        require(
            row.len() == n + 1 && row.iter().all(|&x| x <= EXACT_COUNT),
            "corridor history requires links+1 exact counts",
        )?;
    }
    require(
        (dt * counts.len() as f64).is_finite(),
        "corridor time overflow",
    )?;
    for &t in &r.sink_times {
        nonnegative(t, "sink time must be finite and nonnegative")?;
    }
    let mut per_link = Vec::with_capacity(n - 1);
    for j in 0..n - 1 {
        let plateau = counts
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                let t = dt * (*i + 1) as f64;
                t_on < t && t <= t_off
            })
            .map(|(_, row)| row[j])
            .max()
            .unwrap_or(0);
        let d_up = (n - 1 - j) as f64 * len;
        let d_down = (n - 2 - j) as f64 * len;
        let lwr_t_full = t_on + d_up / u_lwr;
        let predicted_t_full = t_on + d_up / if kind == Law::Spatial { u_sq_dt } else { u_lwr };
        let predicted_load = if kind == Law::Spatial { k_sq } else { kb } * len;
        let t_full = if plateau as f64 >= 0.5 * kb * len {
            counts.iter().enumerate().find_map(|(i, row)| {
                let t = dt * (i + 1) as f64;
                (t > t_on && row[j] as f64 >= plateau as f64 - 1.).then_some(t)
            })
        } else {
            None
        };
        let t_drop = if t_full.is_some() {
            counts.iter().enumerate().find_map(|(i, row)| {
                let t = dt * (i + 1) as f64;
                (t > t_off && row[j] as f64 <= plateau as f64 - 2.).then_some(t)
            })
        } else {
            None
        };
        let sq_t_full_dt0 = t_on + d_up / u_sq;
        let lwr_t_drop = t_off + d_down / w;
        require(
            [
                d_up,
                d_down,
                predicted_t_full,
                predicted_load,
                lwr_t_full,
                sq_t_full_dt0,
                lwr_t_drop,
            ]
            .iter()
            .all(|x| x.is_finite()),
            "corridor prediction overflow",
        )?;
        per_link.push(Link {
            link: j,
            distance_up_m: d_up,
            distance_down_m: d_down,
            plateau,
            predicted_load,
            t_full,
            predicted_t_full,
            lwr_t_full,
            sq_t_full_dt0,
            reached_in_lwr: lwr_t_full <= t_off,
            t_drop,
            lwr_t_drop,
        });
    }
    let cut_flow = r
        .sink_times
        .iter()
        .filter(|&&t| t_on + 600. <= t && t < t_off)
        .count() as f64
        / (t_off - t_on - 600.).max(1.);
    let tol_t = 3. * dt + 2. / (qu - qb).max(1e-9);
    require(tol_t.is_finite(), "corridor onset tolerance overflow")?;
    let mut checks = Vec::new();
    if kind == Law::Kinematic || kind == Law::Spatial {
        for p in &per_link {
            if let Some(t_full) = p.t_full {
                if p.predicted_t_full <= t_off - tol_t {
                    checks.push(json!([
                        "onset",
                        p.link,
                        t_full,
                        p.predicted_t_full,
                        (t_full - p.predicted_t_full).abs() <= tol_t
                    ]));
                    checks.push(json!([
                        "load",
                        p.link,
                        p.plateau,
                        p.predicted_load,
                        (p.plateau as f64 - p.predicted_load).abs() <= 2.
                    ]));
                    if kind == Law::Kinematic {
                        if let Some(t_drop) = p.t_drop {
                            checks.push(json!([
                                "recovery",
                                p.link,
                                t_drop,
                                p.lwr_t_drop,
                                (t_drop - p.lwr_t_drop).abs() <= 3. * dt
                            ]));
                        }
                    }
                }
            }
        }
    }
    if kind == Law::Point {
        checks.push(json!([
            "no_spillback",
            null,
            null,
            null,
            per_link
                .iter()
                .take(per_link.len() - 1)
                .all(|p| p.t_full.is_none())
        ]));
    }
    checks.push(json!([
        "bottleneck_flow",
        null,
        cut_flow,
        qb,
        (cut_flow - qb).abs() <= 0.1 * qb + 1. / 600.
    ]));
    let checks_passed = checks.iter().filter(|c| c[4] == true).count();
    Ok(
        json!({"law":r.law,"w":w,"dt":dt,"cut":r.cut_factor,"u_lwr":u_lwr,"u_sq":u_sq,
        "k_b_L":kb*len,"k_j_L":kj*len,"bottleneck_flow_measured":cut_flow,
        "bottleneck_flow_expected":qb,"links":per_link,"checks_total":checks.len(),
        "checks_passed":checks_passed,"checks":checks}),
    )
}
fn corridor(c: &Corridor) -> Res<Value> {
    require(
        c.links >= 2 && c.links < usize::MAX,
        "corridor needs at least two links",
    )?;
    for x in [
        c.length_m,
        c.lanes,
        c.footprint_m,
        c.capacity_veh_s,
        c.free_speed_m_s,
        c.inflow_veh_s,
    ] {
        positive(
            x,
            "corridor dimensions, speeds and flows must be finite and positive",
        )?;
    }
    nonnegative(
        c.cut_on_s,
        "corridor cut onset must be finite and nonnegative",
    )?;
    require(
        c.cut_off_s.is_finite() && c.cut_off_s > c.cut_on_s,
        "corridor cut interval",
    )?;
    require(!c.runs.is_empty(), "empty corridor run list")?;
    let rows = c
        .runs
        .par_iter()
        .map(|r| corridor_run(c, r))
        .collect::<Res<Vec<_>>>()?;
    Ok(json!(rows))
}
fn merge(m: &Merge) -> Res<Value> {
    events_valid(&m.events)?;
    positive(
        m.receive,
        "merge receiving rate must be finite and positive",
    )?;
    for &w in &m.weights {
        positive(w, "merge weights must be finite and positive")?;
    }
    let a = m
        .events
        .iter()
        .filter(|e| e.1 == 0 && e.2 == 2 && 600. <= e.4 && e.4 < 3000.)
        .count();
    let b = m
        .events
        .iter()
        .filter(|e| e.1 == 1 && e.2 == 2 && 600. <= e.4 && e.4 < 3000.)
        .count();
    let wsum = m.weights[0] + m.weights[1];
    let expected = m.weights.map(|w| m.receive * w / wsum * 2400.);
    require(
        wsum.is_finite() && expected.iter().all(|x| x.is_finite()),
        "merge reference overflow",
    )?;
    let pass = (a as f64 - expected[0]).abs() <= 3. && (b as f64 - expected[1]).abs() <= 3.;
    Ok(json!({"crossings":[a,b],"expected_progressive_filling":expected,"pass":pass}))
}
fn diverge(d: &Diverge) -> Res<Value> {
    events_valid(&d.events)?;
    let [red0, red1] = d.red_on_branch_b;
    nonnegative(red0, "diverge red onset must be finite and nonnegative")?;
    require(red1.is_finite() && red1 > red0, "diverge red interval")?;
    let full = floor_count(d.branch_b_storage_m, 5.)?;
    let b_entries = d
        .events
        .iter()
        .filter(|e| e.2 == 2 && red0 <= e.4 && e.4 < red1)
        .count();
    let a_after = d
        .events
        .iter()
        .filter(|e| e.1 == 0 && e.2 == 1 && red0 + 120. <= e.4 && e.4 < red1)
        .count();
    Ok(
        json!({"branch_b_capacity_cars":full,"branch_b_entries_during_red":b_entries,
        "approach_exits_to_a_after_blocking":a_after,"pass":a_after==0}),
    )
}
fn rk4_traversal(len: f64, vmax: f64, v0: f64, class: &[f64]) -> Res<f64> {
    require(
        class.len() >= 4,
        "free traversal class requires speed, tau, acceleration and braking",
    )?;
    for &x in &class[..4] {
        positive(
            x,
            "free traversal class parameters must be finite and positive",
        )?;
    }
    positive(len, "free traversal length must be finite and positive")?;
    positive(
        vmax,
        "free traversal speed limit must be finite and positive",
    )?;
    nonnegative(
        v0,
        "free traversal initial speed must be finite and nonnegative",
    )?;
    let target = class[0].min(vmax);
    let (tau, acc, brk) = (class[1], class[2], class[3]);
    let f = |v: f64| (-brk).max(acc.min((target - v) / tau));
    let h = RK4_STEP;
    let (mut t, mut x, mut v) = (0., 0., v0);
    for _ in 0..RK4_MAX_STEPS {
        let k1 = f(v);
        let k2 = f(v + 0.5 * h * k1);
        let k3 = f(v + 0.5 * h * k2);
        let k4 = f(v + h * k3);
        let dv = h * (k1 + 2. * k2 + 2. * k3 + k4) / 6.;
        let dx = h * (v + (v + dv)) / 2.;
        require(
            dx.is_finite() && dx > 0.,
            "RK4 traversal has nonpositive/nonfinite displacement",
        )?;
        if x + dx >= len {
            let result = t + h * (len - x) / dx;
            positive(result, "nonfinite RK4 traversal time")?;
            return Ok(result);
        }
        x += dx;
        v += dv;
        t += h;
    }
    Err("RK4 traversal exceeded the explicit 10,000,000-step diagnostic resource bound".into())
}
fn free_traversal(f: &FreeTraversal) -> Res<Value> {
    require(
        !f.rows_len_vmax_v0_time.is_empty(),
        "empty free traversal rows",
    )?;
    let rows = f
        .rows_len_vmax_v0_time
        .par_iter()
        .map(|&[len, vmax, v0, tq]| {
            positive(tq, "QIM traversal time must be finite and positive")?;
            let tr = rk4_traversal(len, vmax, v0, &f.class)?;
            Ok([len, vmax, v0, tq, tr])
        })
        .collect::<Res<Vec<_>>>()?;
    let worst = rows
        .iter()
        .map(|r| (r[4] - r[3]).abs() / r[3])
        .fold(0., f64::max);
    require(worst.is_finite(), "nonfinite relative traversal error")?;
    Ok(json!({"rows_len_vmax_v0_qim_rk4":rows,"max_rel_diff":worst,"pass":worst<=1e-4}))
}
fn storage(s: &FiniteStorage) -> Res<Value> {
    let expected = floor_count(s.storage_m, s.footprint_m)?;
    require(
        !s.peak_atoms_by_law.is_empty(),
        "empty finite storage peaks",
    )?;
    let mut pass = true;
    for (name, &peak) in &s.peak_atoms_by_law {
        pass &= if law(name)? == Law::Point {
            peak > expected
        } else {
            peak == expected
        };
    }
    Ok(json!({"expected_cars":expected,"peaks":s.peak_atoms_by_law,"pass":pass}))
}
pub fn run(input: &Path) -> Res<Value> {
    let cases: Cases = serde_json::from_slice(&fs::read(input)?)?;
    let corridor = corridor(&cases.corridor)?;
    let corridor_ok = corridor
        .as_array()
        .ok_or("internal corridor report shape")?
        .iter()
        .all(|r| r["checks_passed"] == r["checks_total"]);
    let merge = merge(&cases.merge)?;
    let diverge = diverge(&cases.diverge)?;
    let free_traversal = free_traversal(&cases.free_traversal)?;
    let finite_storage = storage(&cases.finite_storage)?;
    let results = json!({"corridor":corridor_ok,"merge":merge["pass"],"diverge":diverge["pass"],
        "free_traversal":free_traversal["pass"],"finite_storage":finite_storage["pass"]});
    Ok(
        json!({"corridor":corridor,"merge":merge,"diverge":diverge,"free_traversal":free_traversal,
        "finite_storage":finite_storage,"results":results}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn small_corridor() -> Corridor {
        Corridor {
            links: 2,
            length_m: 200.,
            lanes: 1.,
            footprint_m: 5.,
            capacity_veh_s: 0.45,
            free_speed_m_s: 10.,
            inflow_veh_s: 0.3,
            cut_on_s: 600.,
            cut_off_s: 3600.,
            runs: vec![CorridorRun {
                dt: 10.,
                wave_speed: 5.,
                law: "spatial-queue-finite-response".into(),
                cut_factor: 0.5,
                link_counts_per_step_then_source_pending: vec![vec![0, 0, 0]],
                sink_times: vec![1199.9, 1200., 3599.9, 3600.],
            }],
        }
    }
    #[test]
    fn independent_rk4_constant_speed_and_constant_acceleration() {
        let class = [10., 2., 2., 4.];
        assert!((rk4_traversal(12.345, 5., 5., &class).unwrap() - 2.469).abs() < 1e-10);
        assert!((rk4_traversal(1., 10., 0., &class).unwrap() - 1.).abs() < 1e-10);
    }
    #[test]
    fn undefined_traversal_domains_return_errors() {
        assert!(rk4_traversal(1., 0., 0., &[10., 2., 2., 4.]).is_err());
        assert!(rk4_traversal(1., 10., 0., &[10., 0., 2., 4.]).is_err());
        assert!(rk4_traversal(1., 10., f64::NAN, &[10., 2., 2., 4.]).is_err());
        assert!(rk4_traversal(1., 10., 0., &[]).is_err());
    }
    #[test]
    fn fractional_floor_preserves_python_boundary() {
        assert_eq!(floor_count(37., 5.).unwrap(), 7);
        assert_eq!(floor_count(0.9, 0.1).unwrap(), 8);
        assert!(floor_count(1., 0.).is_err());
    }
    #[test]
    fn corridor_window_and_scientific_failure_are_preserved() {
        let r = corridor(&small_corridor()).unwrap();
        assert_eq!(r[0]["bottleneck_flow_measured"], json!(2. / 2400.));
        assert_eq!(r[0]["checks_total"], 1);
        assert_eq!(r[0]["checks_passed"], 0);
        assert!(r[0]["links"][0]["t_full"].is_null());
    }
    #[test]
    fn malformed_corridor_cannot_be_a_success() {
        let mut c = small_corridor();
        c.runs[0].law = "unknown-road".into();
        assert!(corridor(&c).is_err());
        c.runs[0].law = "spatial".into();
        c.runs[0].link_counts_per_step_then_source_pending[0].pop();
        assert!(corridor(&c).is_err());
        c.runs.clear();
        assert!(corridor(&c).is_err());
    }
    #[test]
    fn traversal_failure_keeps_declared_tolerance() {
        let r = free_traversal(&FreeTraversal {
            class: vec![10., 2., 2., 4.],
            rows_len_vmax_v0_time: vec![[1., 10., 0., 2.]],
        })
        .unwrap();
        assert_eq!(r["pass"], false);
        assert!((r["max_rel_diff"].as_f64().unwrap() - 0.5).abs() < 1e-10);
    }
    #[test]
    fn weighted_merge_and_fifo_use_end_time_windows() {
        let mut events = vec![(1, 0, 2, 0., 600.); 660];
        events.extend(vec![(2, 1, 2, 0., 1000.); 1980]);
        events.push((3, 0, 2, 0., 3000.));
        let m = Merge {
            weights: [1., 3.],
            receive: 1.1,
            events,
        };
        assert_eq!(merge(&m).unwrap()["crossings"], json!([660, 1980]));
        assert_eq!(merge(&m).unwrap()["pass"], true);
        let d = Diverge {
            red_on_branch_b: [300., 1200.],
            branch_b_storage_m: 15.,
            events: vec![
                (1, 0, 1, 0., 419.9),
                (2, 0, 1, 0., 420.),
                (3, 0, 1, 0., 1200.),
                (4, 0, 2, 0., 300.),
            ],
        };
        let r = diverge(&d).unwrap();
        assert_eq!(r["approach_exits_to_a_after_blocking"], 1);
        assert_eq!(r["branch_b_entries_during_red"], 1);
        assert_eq!(r["pass"], false);
    }
}
