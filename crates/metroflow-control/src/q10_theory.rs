//! Read-only Q10 theoretical specification & empirical verifier (`R01`..`R10`).
//! Contains zero simulation engine mutations; audits frozen Q09/Q10 data, exact
//! mathematical models, boundary cases, and contract bindings.

use crate::{read_json, require, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

pub const BIN_WIDTH_S: f64 = 60.0;
pub const N_BINS: usize = 1440;
pub const HORIZON_S: f64 = 86_400.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PathDomain {
    /// No repeated cells allowed (matches online simulator simple-path remainder rule).
    SimpleCell,
    /// Repeated cells allowed (finite optimal walk when all `free_s >= delta > 0` and `U < inf`).
    Walk,
}

#[derive(Clone, Debug)]
pub struct OutwardCarTrip {
    pub id: usize,
    pub first: usize,
    pub last: usize,
    pub dep_switch: usize,
    pub enroute_switches: usize,
    pub release: f64,
    pub offer: f64,
    pub exit: f64,
    pub complete: f64,
    pub orig_mask: usize,
    pub final_mask: usize,
}

impl OutwardCarTrip {
    /// Horizon-capped realized road duration `min(exit, 86400) - offer`, matching
    /// Q09's censoring convention while keeping `is_horizon_censored()` explicit.
    pub fn road_cost_s(&self) -> f64 {
        let ex = if !self.exit.is_finite() || self.exit > HORIZON_S {
            HORIZON_S
        } else {
            self.exit
        };
        (ex - self.offer).max(0.0)
    }

    pub fn pre_offer_wait_s(&self) -> f64 {
        (self.offer - self.release).max(0.0)
    }

    pub fn post_exit_s(&self) -> f64 {
        if !self.complete.is_finite() || !self.exit.is_finite() {
            return 0.0;
        }
        (self.complete - self.exit).max(0.0)
    }

    pub fn peak_exposed(&self) -> bool {
        (25_200.0..36_000.0).contains(&self.release) && self.orig_mask != 0
    }

    pub fn is_horizon_censored(&self) -> bool {
        !self.exit.is_finite() || self.exit > HORIZON_S
    }
}

/// Static network + realized 60 s link delay trajectory (read-only).
#[derive(Clone, Debug)]
pub struct ExPostGraph {
    pub n_cells: usize,
    pub succ: Vec<Vec<u32>>,
    pub car_free: Vec<f64>,
    pub v_car: f64,
    /// Half-open closure windows `(start_s, end_s, factor)` per cell.
    pub windows: Vec<Vec<(f64, f64, f64)>>,
    /// Per 60 s bin (`0..1440`), sparse map `cell -> delay_s`.
    pub bin_delays: Vec<HashMap<u32, f64>>,
    pub n_turns: usize,
    pub n_windows: usize,
    pub n_delay_entries: usize,
}

/// Exact opening instant `O(t)` over arbitrary overlapping half-open windows `[a, b)`
/// with `factor <= 0.0`. Returns the merged upper endpoint `x` directly without
/// intermediate `t + (x - t)` rounding; returns `NaN` on invalid non-finite or negative inputs.
pub fn closure_open_exact(windows: &[(f64, f64, f64)], t: f64) -> f64 {
    if !t.is_finite() || t < 0.0 {
        return f64::NAN;
    }
    if windows.is_empty() {
        return t;
    }
    for &(a, b, f) in windows {
        if !a.is_finite() || !b.is_finite() || !f.is_finite() || a >= b {
            return f64::NAN;
        }
    }
    let mut x = t;
    // Upper bound `windows.len() + 1` guarantees exact convergence even for >= 33 overlaps.
    for _ in 0..=windows.len() {
        let mut nxt: Option<f64> = None;
        for &(a, b, f) in windows {
            if f <= 0.0 && a <= x && x < b {
                nxt = Some(nxt.map_or(b, |y| y.max(b)));
            }
        }
        match nxt {
            Some(e) if e > x => x = e,
            _ => break,
        }
    }
    x
}

/// Exact fixed-point closure wait over arbitrary overlapping half-open windows `[a, b)`
/// with `factor <= 0.0`. Terminates in at most `windows.len()` iterations because each
/// strictly advancing step consumes at least one distinct window upper endpoint `b`.
pub fn closure_wait_exact(windows: &[(f64, f64, f64)], t: f64) -> f64 {
    if windows.is_empty() || !t.is_finite() {
        return 0.0;
    }
    let mut x = t;
    // Upper bound `windows.len() + 1` guarantees exact convergence even for >= 33 overlaps.
    for _ in 0..=windows.len() {
        let mut nxt: Option<f64> = None;
        for &(a, b, f) in windows {
            if f <= 0.0 && a.is_finite() && b.is_finite() && a <= x && x < b {
                nxt = Some(nxt.map_or(b, |y| y.max(b)));
            }
        }
        match nxt {
            Some(e) if e > x => x = e,
            _ => break,
        }
    }
    x - t
}

/// Legacy Q09 32-iteration capped closure wait (preserved strictly for counterexample contrast).
pub fn closure_wait_legacy_32(windows: &[(f64, f64, f64)], t: f64) -> f64 {
    if windows.is_empty() || !t.is_finite() {
        return 0.0;
    }
    let mut x = t;
    for _ in 0..32 {
        let nxt = windows
            .iter()
            .filter(|w| w.2 <= 0.0 && w.0 <= x && x < w.1)
            .map(|w| w.1)
            .fold(None, |m: Option<f64>, e| Some(m.map_or(e, |y| y.max(e))));
        match nxt {
            Some(e) => x = e,
            None => break,
        }
    }
    x - t
}

/// Half-open 60 s bin mapping `[60k, 60(k+1))`, clamped to `0` for `t < 0` and
/// `1439` (post-86,400 s constant-last-bin extension) for `t >= 86400`.
pub fn bin_index_clamped(t: f64) -> usize {
    if t == f64::INFINITY {
        return N_BINS - 1;
    }
    if !t.is_finite() || t <= 0.0 {
        return 0;
    }
    ((t / BIN_WIDTH_S).floor() as isize).clamp(0, (N_BINS - 1) as isize) as usize
}

impl ExPostGraph {
    pub fn load(manifest_path: &Path, traj_path: &Path) -> Result<Self> {
        let m = read_json(manifest_path)?;
        let st = &m["static"];
        let links: Vec<String> =
            serde_json::from_value(st["link_ids"].clone()).map_err(|e| e.to_string())?;
        let turns: Vec<(String, String)> =
            serde_json::from_value(st["allowed_turns"].clone()).map_err(|e| e.to_string())?;
        let groups: Vec<Vec<f64>> =
            serde_json::from_value(st["groups"].clone()).map_err(|e| e.to_string())?;
        let classes: Vec<Vec<f64>> =
            serde_json::from_value(st["classes"].clone()).map_err(|e| e.to_string())?;
        let wins: Vec<(usize, f64, f64, f64)> =
            serde_json::from_value(st["windows"].clone()).map_err(|e| e.to_string())?;
        let n = links.len();
        let idx: HashMap<&str, usize> =
            links.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
        require(n > 0 && idx.len() == n && groups.len() == n, "invalid link catalog")?;
        require(classes.first().and_then(|c| c.first()).is_some_and(|v| *v > 0.)
            && groups.iter().all(|g| g.len() >= 2 && g[0] > 0. && g[1] > 0.), "invalid car geometry")?;
        let mut succ = vec![Vec::<u32>::new(); n];
        for (a, b) in &turns {
            let i = *idx.get(a.as_str()).ok_or("unknown turn origin")?;
            let j = *idx.get(b.as_str()).ok_or("unknown turn destination")?;
            succ[i].push(j as u32);
        }
        let mut n_turns = 0usize;
        for s in &mut succ {
            s.sort_unstable();
            s.dedup();
            n_turns += s.len();
        }
        let v_car = classes[0][0];
        let car_free: Vec<f64> = groups
            .iter()
            .map(|g| {
                let v = v_car.min(g[1]);
                if v > 0.0 { g[0] / v } else { 0.0 }
            })
            .collect();
        require(car_free.iter().all(|t| t.is_finite() && *t > 0.0),
            "invalid derived free time")?;
        let mut windows = vec![Vec::new(); n];
        let mut n_windows = 0usize;
        for (c, a, b, f) in wins {
            require(
                c < n && a.is_finite() && b.is_finite() && f.is_finite() && a < b,
                "invalid closure window",
            )?;
            windows[c].push((a, b, f));
            n_windows += 1;
        }
        let traj = read_json(traj_path)?;
        let mut bin_delays = vec![HashMap::new(); N_BINS];
        let mut n_delay_entries = 0usize;
        for row in traj["entries"].as_array().ok_or("missing delay entries")? {
            let e = row.as_array().ok_or("invalid delay row")?;
            require(e.len() == 3, "invalid delay columns")?;
            let b = e[0].as_f64().ok_or("invalid delay bin")?;
            let c = e[1].as_f64().ok_or("invalid delay cell")?;
            let d = e[2].as_f64().ok_or("invalid delay value")?;
            require((0.0..N_BINS as f64).contains(&b) && b.fract() == 0.0
                && (0.0..n as f64).contains(&c) && c.fract() == 0.0
                && d.is_finite() && d >= 0.0, "invalid delay coordinates or value")?;
            require(bin_delays[b as usize].insert(c as u32, d).is_none(), "duplicate delay")?;
            n_delay_entries += usize::from(d > 0.0);
        }
        for bin in &mut bin_delays {
            bin.retain(|_, d| *d > 0.0);
        }
        Ok(Self {
            n_cells: n,
            succ,
            car_free,
            v_car,
            windows,
            bin_delays,
            n_turns,
            n_windows,
            n_delay_entries,
        })
    }

    /// Validate the complete `ExPostGraph` domain contract (`R01`) before any indexing.
    /// Guarantees zero-panic error propagation for directly constructed or mutated structs.
    pub fn validate(&self) -> Result<()> {
        let n = self.n_cells;
        require(n > 0 && n < u32::MAX as usize, "invalid graph cell count")?;
        require(
            self.succ.len() == n
                && self.car_free.len() == n
                && self.windows.len() == n
                && self.bin_delays.len() == N_BINS,
            "invalid graph dimensions",
        )?;
        require(
            self.v_car.is_finite() && self.v_car > 0.0,
            "invalid v_car",
        )?;
        for &f in &self.car_free {
            require(
                f.is_finite() && f > 0.0,
                "all cells must have finite positive free time",
            )?;
        }
        let total_turns: usize = self
            .succ
            .iter()
            .try_fold(0usize, |acc, row| acc.checked_add(row.len()))
            .ok_or("turn count overflow")?;
        require(total_turns <= u32::MAX as usize, "turn count exceeds u32")?;
        for row in &self.succ {
            require(
                row.iter().all(|&v| (v as usize) < n),
                "turn destination out of bounds",
            )?;
        }
        for wrow in &self.windows {
            require(
                wrow.iter()
                    .all(|&(a, b, k)| a.is_finite() && b.is_finite() && k.is_finite() && a < b),
                "invalid closure window",
            )?;
        }
        for bin in &self.bin_delays {
            require(
                bin.iter()
                    .all(|(&c, &d)| (c as usize) < n && d.is_finite() && d >= 0.0),
                "invalid delay entry",
            )?;
        }
        Ok(())
    }

    pub fn open_at(&self, c: usize, t: f64) -> f64 {
        closure_open_exact(&self.windows[c], t)
    }

    pub fn closure_wait(&self, c: usize, t: f64) -> f64 {
        closure_wait_exact(&self.windows[c], t)
    }

    pub fn delay_at(&self, c: usize, t_in: f64) -> f64 {
        let bin = bin_index_clamped(t_in);
        self.bin_delays[bin].get(&(c as u32)).copied().unwrap_or(0.0)
    }

    /// Exact baseline ex-post link traversal arrival time without voluntary waiting:
    /// direct entry opening endpoint -> bin delay at `t_in` -> free travel -> direct exit opening endpoint.
    /// Matches `CertifiedTdspGraph::through` operation-for-operation in IEEE-754 binary64.
    pub fn through(&self, c: usize, t: f64) -> f64 {
        if !t.is_finite() || t < 0.0 {
            return f64::NAN;
        }
        let u = self.open_at(c, t);
        if !u.is_finite() {
            return f64::NAN;
        }
        let d = self.delay_at(c, u);
        let v = (u + self.car_free[c]) + d;
        if !v.is_finite() {
            return f64::INFINITY;
        }
        self.open_at(c, v)
    }

    /// Replay a sequence of cells `[c_0, c_1, ..., c_k]` from `t0 = offer`, validating
    /// full graph domain, start, target, allowed turns, and path-domain admissibility
    /// (`SimpleCell` vs `Walk`) before any slice indexing.
    pub fn replay_path(
        &self,
        path: &[usize],
        start: usize,
        target: usize,
        t0: f64,
        domain: PathDomain,
    ) -> Result<f64> {
        self.validate()?;
        require(!path.is_empty(), "empty path")?;
        require(t0.is_finite() && t0 >= 0.0, "invalid offer time")?;
        require(start < self.n_cells && target < self.n_cells, "endpoint out of bounds")?;
        require(path.iter().all(|&c| c < self.n_cells), "cell out of bounds")?;
        require(path[0] == start, "path start mismatch")?;
        require(*path.last().unwrap() == target, "path target mismatch")?;
        if domain == PathDomain::SimpleCell {
            let mut seen = std::collections::HashSet::with_capacity(path.len());
            for &c in path {
                require(seen.insert(c), "simple-cell path revisits cell")?;
            }
        }
        for w in path.windows(2) {
            require(
                self.succ[w[0]].contains(&(w[1] as u32)),
                "disallowed turn in path",
            )?;
        }
        let mut t = t0;
        for &c in path {
            t = self.through(c, t);
            require(t.is_finite(), "non-finite route time")?;
        }
        Ok((t - t0).max(0.0))
    }
}

pub fn load_outward_cars(csv_path: &Path) -> Result<Vec<OutwardCarTrip>> {
    let f = File::open(csv_path).map_err(|e| format!("{}: {e}", csv_path.display()))?;
    let mut lines = BufReader::new(f).lines();
    let header = lines
        .next()
        .ok_or("empty trips.csv")?
        .map_err(|e| e.to_string())?;
    require(header.starts_with("id,mode,leg,"), "unexpected trips.csv header")?;
    let mut out = Vec::with_capacity(28_613);
    for (idx, row) in lines.enumerate() {
        let line = row.map_err(|e| e.to_string())?;
        let p: Vec<&str> = line.split(',').collect();
        require(p.len() == 18, "trips.csv column count")?;
        let mode: usize = p[1].parse().map_err(|_| "mode")?;
        let leg: usize = p[2].parse().map_err(|_| "leg")?;
        if mode != 0 || leg % 2 != 0 {
            continue;
        }
        let id: usize = p[0].parse().map_err(|_| "id")?;
        require(id == idx, "expected outward cars in prefix order")?;
        out.push(OutwardCarTrip {
            id,
            first: p[5].parse().map_err(|_| "first")?,
            last: p[6].parse().map_err(|_| "last")?,
            dep_switch: p[7].parse().map_err(|_| "dep")?,
            enroute_switches: p[8].parse().map_err(|_| "enroute")?,
            release: p[9].parse().map_err(|_| "release")?,
            offer: p[10].parse().map_err(|_| "offer")?,
            exit: p[11].parse().map_err(|_| "exit")?,
            complete: p[12].parse().map_err(|_| "complete")?,
            orig_mask: p[13].parse().map_err(|_| "orig_mask")?,
            final_mask: p[14].parse().map_err(|_| "final_mask")?,
        });
    }
    Ok(out)
}

/// R01 empirical domain audit across the manifest and 4 frozen Q09 arms.
pub fn audit_r01_domain(raw_root: &Path) -> Result<Value> {
    let man = raw_root.join("input/connected/closure0.manifest.sparse.json");
    let arms = [
        "fixed",
        "spillback_enroute_off",
        "spillback_enroute_on",
        "uncontrolled_q08_enroute_on",
    ];
    let mut arm_reports = serde_json::Map::new();
    let mut network_summary = Value::Null;
    for arm in arms {
        let dir = raw_root.join("n04_route/runs").join(arm).join("coarse");
        let g = ExPostGraph::load(&man, &dir.join("link_traj.json"))?;
        if network_summary.is_null() {
            let min_free = g.car_free.iter().copied().fold(f64::INFINITY, f64::min);
            let max_free = g.car_free.iter().copied().fold(0.0_f64, f64::max);
            let zero_free = g.car_free.iter().filter(|&&x| !(x > 0.0)).count();
            network_summary = json!({
                "n_cells": g.n_cells,
                "n_turns": g.n_turns,
                "n_closure_windows": g.n_windows,
                "v_car_mps": g.v_car,
                "min_car_free_s": min_free,
                "max_car_free_s": max_free,
                "nonpositive_free_cells": zero_free,
                "bin_width_s": BIN_WIDTH_S,
                "n_bins": N_BINS,
                "horizon_s": HORIZON_S,
            });
        }
        let trips = load_outward_cars(&dir.join("trips.csv"))?;
        let n = trips.len();
        let peak_n = trips.iter().filter(|t| t.peak_exposed()).count();
        let same_start_end = trips.iter().filter(|t| t.first == t.last).count();
        let offer_lt_release = trips.iter().filter(|t| t.offer < t.release - 1e-12).count();
        let exit_lt_offer = trips
            .iter()
            .filter(|t| t.exit.is_finite() && t.exit < t.offer - 1e-12)
            .count();
        let complete_lt_exit = trips
            .iter()
            .filter(|t| t.complete.is_finite() && t.exit.is_finite() && t.complete < t.exit - 1e-12)
            .count();
        let pre_offer_gt0 = trips.iter().filter(|t| t.pre_offer_wait_s() > 1e-9).count();
        let post_exit_gt0 = trips.iter().filter(|t| t.post_exit_s() > 1e-9).count();
        let censored_ge_86400 = trips.iter().filter(|t| t.is_horizon_censored()).count();
        let dep_switched = trips.iter().filter(|t| t.dep_switch > 0).count();
        let enroute_switched = trips.iter().filter(|t| t.enroute_switches > 0).count();
        let max_exit = trips
            .iter()
            .filter(|t| t.exit.is_finite())
            .map(|t| t.exit)
            .fold(0.0_f64, f64::max);
        let min_offer = trips.iter().map(|t| t.offer).fold(f64::INFINITY, f64::min);
        arm_reports.insert(
            arm.to_owned(),
            json!({
                "n_outward_cars": n,
                "n_peak_exposed": peak_n,
                "n_delay_entries": g.n_delay_entries,
                "same_start_end_count": same_start_end,
                "offer_lt_release_count": offer_lt_release,
                "exit_lt_offer_count": exit_lt_offer,
                "complete_lt_exit_count": complete_lt_exit,
                "pre_offer_wait_positive_count": pre_offer_gt0,
                "post_exit_positive_count": post_exit_gt0,
                "horizon_censored_ge_86400_count": censored_ge_86400,
                "dep_switched_count": dep_switched,
                "enroute_switched_count": enroute_switched,
                "min_offer_s": min_offer,
                "max_exit_s": max_exit,
            }),
        );
    }
    // Check 35 strictly overlapping closure windows [i - 0.1, i + 1.0) requiring 35 advances (> legacy 32 cap).
    let chain35: Vec<(f64, f64, f64)> = (0..35)
        .map(|i| ((i as f64 - 0.1).max(0.0), (i as f64) + 1.0, 0.0))
        .collect();
    let legacy_35 = closure_wait_legacy_32(&chain35, 0.0);
    let exact_35 = closure_wait_exact(&chain35, 0.0);
    Ok(json!({
        "network": network_summary,
        "arms": arm_reports,
        "boundary_checks": {
            "bin_neg_1s": bin_index_clamped(-1.0),
            "bin_0s": bin_index_clamped(0.0),
            "bin_59_999s": bin_index_clamped(59.999),
            "bin_60s": bin_index_clamped(60.0),
            "bin_86399_999s": bin_index_clamped(86_399.999),
            "bin_86400s_post_horizon_extension": bin_index_clamped(86_400.0),
            "overlapping_35_closures_legacy_32_wait_s": legacy_35,
            "overlapping_35_closures_exact_wait_s": exact_35,
        }
    }))
}

/// R02 FIFO audit on an `ExPostGraph`: detects every cell & 60 s bin boundary where
/// `through(c, 60*k - eps) > through(c, 60*k)` (true non-FIFO delay drop exceeding bin width),
/// WITHOUT monotonizing or adding voluntary waiting.
pub fn scan_expost_fifo_violations(g: &ExPostGraph) -> Value {
    let mut non_fifo_cells = 0usize;
    let mut total_drop_boundaries = 0usize;
    let mut max_inversion_s = 0.0_f64;
    let mut worst_cell = 0usize;
    let mut worst_boundary_s = 0.0_f64;

    for c in 0..g.n_cells {
        let mut cell_drops = 0usize;
        let mut prev_d = g.bin_delays[0].get(&(c as u32)).copied().unwrap_or(0.0);
        for b in 1..N_BINS {
            let cur_d = g.bin_delays[b].get(&(c as u32)).copied().unwrap_or(0.0);
            if prev_d > cur_d {
                // Check exact left-limit (1 ULP below boundary 60*b) vs boundary 60*b through full closure+delay map.
                let tb = (b as f64) * BIN_WIDTH_S;
                let t_left = f64::from_bits(tb.to_bits() - 1);
                let out_left = g.through(c, t_left);
                let out_right = g.through(c, tb);
                if out_left > out_right {
                    cell_drops += 1;
                    total_drop_boundaries += 1;
                    let inv = out_left - out_right;
                    if inv > max_inversion_s {
                        max_inversion_s = inv;
                        worst_cell = c;
                        worst_boundary_s = tb;
                    }
                }
            }
            prev_d = cur_d;
        }
        if cell_drops > 0 {
            non_fifo_cells += 1;
        }
    }
    let c2750_41339 = if g.n_cells > 2750 { g.through(2750, 41_339.0) } else { f64::NAN };
    let c2750_41340 = if g.n_cells > 2750 { g.through(2750, 41_340.0) } else { f64::NAN };
    json!({
        "n_cells": g.n_cells,
        "non_fifo_cells": non_fifo_cells,
        "fifo_cells": g.n_cells - non_fifo_cells,
        "total_drop_boundaries": total_drop_boundaries,
        "max_inversion_s": max_inversion_s,
        "worst_cell": worst_cell,
        "worst_boundary_s": worst_boundary_s,
        "cell_2750_at_41339_s": c2750_41339,
        "cell_2750_at_41340_s": c2750_41340,
        "cell_2750_inversion_s": c2750_41339 - c2750_41340,
    })
}

/// R02 empirical FIFO audit across all 4 frozen Q09 arms + minimal 59s/60s merge witness.
pub fn audit_r02_fifo(raw_root: &Path) -> Result<Value> {
    let man = raw_root.join("input/connected/closure0.manifest.sparse.json");
    let arms = [
        "fixed",
        "spillback_enroute_off",
        "spillback_enroute_on",
        "uncontrolled_q08_enroute_on",
    ];
    let mut arm_reports = serde_json::Map::new();
    for arm in arms {
        let dir = raw_root.join("n04_route/runs").join(arm).join("coarse");
        let g = ExPostGraph::load(&man, &dir.join("link_traj.json"))?;
        arm_reports.insert(arm.to_owned(), scan_expost_fifo_violations(&g));
    }
    // Minimal branch-and-merge counterexample: cell 0 (59s) vs cell 1 (60s) -> cell 2 (free=1s, delay 100 -> 0 at 60s).
    let mut bd = vec![HashMap::new(); N_BINS];
    bd[0].insert(2u32, 100.0);
    let mini = ExPostGraph {
        n_cells: 3,
        succ: vec![vec![2], vec![2], vec![]],
        car_free: vec![59.0, 60.0, 1.0],
        v_car: 10.0,
        windows: vec![vec![]; 3],
        bin_delays: bd,
        n_turns: 2,
        n_windows: 0,
        n_delay_entries: 1,
    };
    let fast_prefix_exit = mini.replay_path(&[0, 2], 0, 2, 0.0, PathDomain::SimpleCell)?;
    let slow_prefix_exit = mini.replay_path(&[1, 2], 1, 2, 0.0, PathDomain::SimpleCell)?;
    Ok(json!({
        "expost_delay_table_fifo_by_arm": arm_reports,
        "minimal_59_60_merge_graph": {
            "fast_prefix_arrival_at_merge_s": 59.0,
            "slow_prefix_arrival_at_merge_s": 60.0,
            "fast_prefix_final_exit_s": fast_prefix_exit,
            "slow_prefix_final_exit_s": slow_prefix_exit,
            "inversion_s": fast_prefix_exit - slow_prefix_exit,
        }
    }))
}

/// Reverse free-flow shortest-path remaining travel time `h_free(u)` AFTER exiting cell `u`
/// (so `h_free(target) = 0`, preventing double-counting of `start` or `target`).
pub fn reverse_h_free(g: &ExPostGraph, target: usize) -> Vec<f64> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let mut rev: Vec<Vec<u32>> = vec![Vec::new(); g.n_cells];
    for (u, row) in g.succ.iter().enumerate() {
        for &v in row {
            rev[v as usize].push(u as u32);
        }
    }
    let mut h = vec![f64::INFINITY; g.n_cells];
    let mut heap: BinaryHeap<Reverse<(u64, u32)>> = BinaryHeap::new();
    h[target] = 0.0;
    heap.push(Reverse((0.0_f64.to_bits(), target as u32)));
    while let Some(Reverse((bits, v))) = heap.pop() {
        let v = v as usize;
        let dv = f64::from_bits(bits);
        if dv > h[v] {
            continue;
        }
        let step = g.car_free[v] + dv;
        for &u_u32 in &rev[v] {
            let u = u_u32 as usize;
            if step < h[u] {
                h[u] = step;
                heap.push(Reverse((step.to_bits(), u_u32)));
            }
        }
    }
    h
}

/// Pointwise FIFO lower envelope `E_c(t) = inf_{tau >= t} through(c, tau)` represented by
/// per-bin suffix minima of `through(c, 60*b)` (plus `+-1 ULP` boundary guard).
pub struct FifoLowerEnvelope {
    /// For each cell `c`, `suffix_min[c][b] = min_{b' >= b} through(c, 60 * b')` (only for delayed cells; empty => FIFO).
    pub suffix_min: Vec<Vec<f64>>,
}

impl FifoLowerEnvelope {
    pub fn build(g: &ExPostGraph) -> Self {
        let mut suffix_min = vec![Vec::new(); g.n_cells];
        for c in 0..g.n_cells {
            let mut has_drop = false;
            let mut prev = g.bin_delays[0].get(&(c as u32)).copied().unwrap_or(0.0);
            for b in 1..N_BINS {
                let d = g.bin_delays[b].get(&(c as u32)).copied().unwrap_or(0.0);
                if d < prev {
                    has_drop = true;
                    break;
                }
                prev = d;
            }
            if !has_drop {
                continue;
            }
            let mut suf = vec![f64::INFINITY; N_BINS];
            // Bin 1439 extends to +inf; minimum on [60*b, +inf) is achieved either at `t` itself or at a future bin start `60*b'`.
            let mut run = f64::INFINITY;
            for b in (0..N_BINS).rev() {
                let tb = (b as f64) * BIN_WIDTH_S;
                let v = g.through(c, tb);
                if v < run {
                    run = v;
                }
                suf[b] = run;
            }
            suffix_min[c] = suf;
        }
        Self { suffix_min }
    }

    /// Evaluates sound monotone lower envelope `E_c(t) <= through(c, t)` with `+-1 ULP`
    /// guard across 60 s bin boundaries.
    pub fn eval(&self, g: &ExPostGraph, c: usize, t: f64) -> f64 {
        let cur = g.through(c, t);
        let suf = &self.suffix_min[c];
        if suf.is_empty() {
            return cur;
        }
        // Check bin of `t` and next bin (+-1 ULP guard against rounding onto 60*k boundary).
        let t_hi = if t.is_finite() { f64::from_bits(t.to_bits().saturating_add(1)) } else { t };
        let b_lo = bin_index_clamped(t);
        let b_hi = bin_index_clamped(t_hi);
        let mut lb = cur;
        if b_lo + 1 < N_BINS {
            lb = lb.min(suf[b_lo + 1]);
        }
        if b_hi < N_BINS && b_hi > b_lo {
            lb = lb.min(suf[b_hi]);
        }
        // Step down 1 ULP for strict floating-point soundness margin.
        if lb > 0.0 && lb.is_finite() {
            f64::from_bits(lb.to_bits() - 1)
        } else {
            lb
        }
    }
}

/// R03 empirical verification of reverse `h_free`, FIFO lower envelope, and walk-length cap
/// on the flagship network (`spillback_enroute_on`).
pub fn audit_r03_bounds(raw_root: &Path) -> Result<Value> {
    let man = raw_root.join("input/connected/closure0.manifest.sparse.json");
    let dir = raw_root.join("n04_route/runs/spillback_enroute_on/coarse");
    let g = ExPostGraph::load(&man, &dir.join("link_traj.json"))?;
    let t0 = std::time::Instant::now();
    let env = FifoLowerEnvelope::build(&g);
    let env_build_ms = t0.elapsed().as_secs_f64() * 1e3;

    // Spot-check envelope soundness & monotonicity on cell 2750 across all 1440 bin starts and midpoints.
    let mut sound_violations = 0usize;
    let mut mono_violations = 0usize;
    let mut prev_e = -f64::INFINITY;
    for b in 0..N_BINS {
        for off in [0.0_f64, 30.0, 59.999] {
            let t = (b as f64) * BIN_WIDTH_S + off;
            let e = env.eval(&g, 2750, t);
            let actual = g.through(2750, t);
            if e > actual {
                sound_violations += 1;
            }
            if e + 1e-9 < prev_e {
                mono_violations += 1;
            }
            prev_e = e;
        }
    }
    let h_trip13 = reverse_h_free(&g, 2750);
    let min_free = g.car_free.iter().copied().fold(f64::INFINITY, f64::min);
    let walk_cap_at_1000s = (1000.0 / min_free).floor() as usize;
    Ok(json!({
        "envelope_build_ms": env_build_ms,
        "envelope_cells_with_suffix_table": env.suffix_min.iter().filter(|v| !v.is_empty()).count(),
        "cell_2750_envelope_samples": N_BINS * 3,
        "cell_2750_sound_violations": sound_violations,
        "cell_2750_monotonicity_violations": mono_violations,
        "cell_2750_env_at_41339_s": env.eval(&g, 2750, 41_339.0),
        "cell_2750_actual_at_41339_s": g.through(2750, 41_339.0),
        "h_free_target_zero_check": h_trip13[2750],
        "h_free_reachable_cells_to_2750": h_trip13.iter().filter(|x| x.is_finite()).count(),
        "min_car_free_delta_s": min_free,
        "walk_max_cells_for_U_1000s": walk_cap_at_1000s,
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegretInterval {
    pub trip_id: usize,
    pub lower_s: f64,
    pub upper_s: f64,
    pub exact: bool,
    pub reachable: bool,
    pub censored: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyDominanceVerdict {
    /// `U_improved < L_control` (strictly proven reduction).
    ProvenReduction,
    /// `U_control < L_improved` (strictly proven regression).
    ProvenRegression,
    /// Intervals overlap (e.g., `[1,5]` vs `[2,3]`): lower-bound order alone is insufficient.
    Inconclusive,
    /// One or more trips are unreachable, missing, duplicate, or non-finite.
    InvalidOrIncomplete,
}

/// Computes single-trip sound regret interval `[max(0, c_lo - u), max(0, c_hi - l)]`.
/// Never coerces unreachable (`!l.is_finite() || !u.is_finite()`) to `0.0`.
pub fn trip_regret_interval(
    trip_id: usize,
    c_lo: f64,
    c_hi: f64,
    best_l: f64,
    best_u: f64,
    exact: bool,
    censored: bool,
) -> Result<RegretInterval> {
    require(c_lo.is_finite() && c_lo >= 0.0 && c_hi.is_finite() && c_lo <= c_hi, "invalid realized cost interval")?;
    if !best_l.is_finite() || !best_u.is_finite() {
        return Ok(RegretInterval {
            trip_id,
            lower_s: f64::NAN,
            upper_s: f64::NAN,
            exact: false,
            reachable: false,
            censored,
        });
    }
    require(best_l >= 0.0 && best_l <= best_u, "inverted best-response bound L > U")?;
    let lo_raw = (c_lo - best_u).max(0.0);
    let hi_raw = (c_hi - best_l).max(0.0);
    // Outward 1-ULP step on positive values to absorb subtraction rounding.
    let lower_s = if lo_raw > 0.0 { f64::from_bits(lo_raw.to_bits() - 1) } else { 0.0 };
    let upper_s = if censored { f64::INFINITY } else if hi_raw > 0.0 { f64::from_bits(hi_raw.to_bits() + 1) } else { 0.0 };
    Ok(RegretInterval {
        trip_id,
        lower_s,
        upper_s,
        exact,
        reachable: true,
        censored,
    })
}

/// Outward-rounded mean regret interval `[L_mean, U_mean]` with strict ID matching,
/// rejecting missing, duplicate, or unreachable trips (never coercing them to 0).
pub fn outward_mean_regret(rows: &[RegretInterval], expected_ids: &[usize]) -> Result<(f64, f64, usize)> {
    require(!expected_ids.is_empty(), "empty expected trip ID set")?;
    require(rows.len() == expected_ids.len(), "trip row count mismatch (missing or extra IDs)")?;
    let mut seen = std::collections::HashSet::with_capacity(rows.len());
    let mut sum_lo = 0.0_f64;
    let mut sum_hi = 0.0_f64;
    let mut censored_n = 0usize;
    for (r, &eid) in rows.iter().zip(expected_ids.iter()) {
        require(r.trip_id == eid, "trip ID order/identity mismatch")?;
        require(seen.insert(r.trip_id), "duplicate trip ID")?;
        require(r.reachable && r.lower_s.is_finite() && r.lower_s >= 0.0 && r.lower_s <= r.upper_s
            && (if r.censored { r.upper_s == f64::INFINITY } else { r.upper_s.is_finite() }),
            "unreachable, inverted or invalid censored interval")?;
        if r.censored {
            censored_n += 1;
        }
        // Direct each addition outward. Do not advance exact zero or turn
        // positive infinity into NaN by manipulating its bit pattern.
        sum_lo = (sum_lo + r.lower_s).next_down().max(0.0);
        sum_hi += r.upper_s;
        if sum_hi > 0.0 { sum_hi = sum_hi.next_up(); }
    }
    let n = rows.len() as f64;
    let mean_lo = (sum_lo / n).next_down().max(0.0);
    let mean_hi = if sum_hi == 0.0 { 0.0 } else { (sum_hi / n).next_up() };
    Ok((mean_lo, mean_hi, censored_n))
}

/// Strict policy comparison decision rule (`R04`): requires `U_imp < L_ctrl` for proven reduction.
pub fn compare_policy_intervals(imp: (f64, f64), ctrl: (f64, f64)) -> PolicyDominanceVerdict {
    let valid = |(lo, hi): (f64, f64)| lo.is_finite() && lo >= 0.0 && lo <= hi;
    if !valid(imp) || !valid(ctrl) {
        return PolicyDominanceVerdict::InvalidOrIncomplete;
    }
    if imp.1 < ctrl.0 {
        PolicyDominanceVerdict::ProvenReduction
    } else if ctrl.1 < imp.0 {
        PolicyDominanceVerdict::ProvenRegression
    } else {
        PolicyDominanceVerdict::Inconclusive
    }
}

/// Orders trip indices by descending bound width `U - L` for widest-gap-first refinement.
pub fn widest_gap_refinement_order(rows: &[RegretInterval]) -> Vec<usize> {
    let mut idxs: Vec<usize> = (0..rows.len()).collect();
    idxs.sort_by(|&a, &b| {
        let wa = rows[a].upper_s - rows[a].lower_s;
        let wb = rows[b].upper_s - rows[b].lower_s;
        wb.total_cmp(&wa).then_with(|| rows[a].trip_id.cmp(&rows[b].trip_id))
    });
    idxs
}

/// R05 exact 1152-bit binary-rational (dyadic) systematic integerization reference
/// accumulator. Represents every finite non-negative IEEE-754 `f64` (`2^-1074 .. 2^1023`)
/// without rounding error; rejects negative, `NaN`, `Inf`, and `u32` step overflow fail-closed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExactDyadicSystematic {
    int_sum: u128,
    /// 18 * 64 = 1152 fractional bits: `frac[0]` MSB (bit 63) is `2^-1`, `frac[17]` LSB is `2^-1152`.
    frac: [u64; 18],
    prev: u128,
}

impl ExactDyadicSystematic {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, x: f64) -> Result<u32> {
        if !x.is_finite() {
            return Err("exact systematic rejects non-finite input (NaN/Inf)".to_owned());
        }
        if x < 0.0 {
            return Err(format!("exact systematic rejects negative input: {x}"));
        }
        if x > 0.0 {
            let bits = x.to_bits();
            let raw_exp = ((bits >> 52) & 0x7ff) as i32;
            let sig = bits & ((1u64 << 52) - 1);
            let (mant, exp2): (u64, i32) = if raw_exp == 0 {
                (sig, -1074)
            } else {
                ((1u64 << 52) | sig, raw_exp - 1023 - 52)
            };
            if exp2 >= 0 {
                let sh = exp2 as u32;
                if sh >= 128 || ((mant as u128).leading_zeros() < sh) {
                    return Err("exact systematic integer accumulator overflow".to_owned());
                }
                self.int_sum = self
                    .int_sum
                    .checked_add((mant as u128) << sh)
                    .ok_or_else(|| "exact systematic integer accumulator overflow".to_owned())?;
            } else {
                let neg = (-exp2) as usize; // 1..=1074
                let int_part = if neg < 64 { (mant >> neg) as u128 } else { 0u128 };
                let frac_mant = if neg < 64 {
                    mant & ((1u64 << neg) - 1)
                } else {
                    mant
                };
                if int_part > 0 {
                    self.int_sum = self
                        .int_sum
                        .checked_add(int_part)
                        .ok_or_else(|| "exact systematic integer accumulator overflow".to_owned())?;
                }
                if frac_mant != 0 {
                    let w = (neg - 1) / 64; // 0..=16
                    let bit_in_word = 63 - ((neg - 1) % 64); // 0..=63
                    let shifted = (frac_mant as u128) << bit_in_word;
                    let lo = shifted as u64;
                    let hi = (shifted >> 64) as u64;
                    let (s0, c0) = self.frac[w].overflowing_add(lo);
                    self.frac[w] = s0;
                    let mut carry = (hi as u128) + u128::from(c0);
                    let mut idx = w;
                    while carry > 0 && idx > 0 {
                        idx -= 1;
                        let sum = (self.frac[idx] as u128) + carry;
                        self.frac[idx] = sum as u64;
                        carry = sum >> 64;
                    }
                    if carry > 0 {
                        self.int_sum = self
                            .int_sum
                            .checked_add(carry)
                            .ok_or_else(|| "exact systematic carry overflow".to_owned())?;
                    }
                }
            }
        }
        let next = self
            .int_sum
            .checked_add((self.frac[0] >> 63) as u128)
            .ok_or_else(|| "exact systematic cumulative count overflow".to_owned())?;
        let step = next - self.prev;
        if step > u32::MAX as u128 {
            return Err(format!(
                "exact systematic step count {step} exceeds u32::MAX (no silent saturation)"
            ));
        }
        self.prev = next;
        Ok(step as u32)
    }

    pub fn batch(xs: &[f64]) -> Result<Vec<u32>> {
        let mut s = Self::new();
        let mut out = Vec::with_capacity(xs.len());
        for &x in xs {
            out.push(s.push(x)?);
        }
        Ok(out)
    }
}

/// R06 strict no-sink elision eligibility contract (mirrors the exact C04 engine guard).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrictElisionPremise {
    pub is_v03_bulk: bool,
    pub is_whole_footprint: bool,
    pub clock_events: bool,
    pub clock_anchors: bool,
    pub t_now: f64,
    pub dt: f64,
}

impl StrictElisionPremise {
    pub fn eligible(&self) -> bool {
        !self.is_v03_bulk
            && self.is_whole_footprint
            && self.clock_events
            && self.clock_anchors
            && self.t_now.is_finite()
            && self.dt.is_finite()
            && self.dt > 0.0
            && (self.t_now + self.dt).is_finite()
            && (self.t_now + self.dt) > self.t_now
    }
}

/// Conservative lower bound on earliest sink crossing time in a FIFO cell under R06.
/// Returns `true` ONLY when no sink can fire in half-open `[t_now, t_now + dt)`.
pub fn r06_cell_no_sink_strict(
    prem: StrictElisionPremise,
    send_hi: f64,
    debt_rem: f64,
    // `(target_s, mass, is_sink, downstream_rec_rate, downstream_space_ub_ok)`
    queue: &[(f64, f64, bool, f64, bool)],
) -> bool {
    if !prem.eligible() {
        return false;
    }
    if queue.is_empty() {
        return true;
    }
    let end = prem.t_now + prem.dt;
    let has_ready_sink = queue.iter().any(|&(tgt, _, is_sink, _, _)| {
        !tgt.is_finite() || (is_sink && tgt < end)
    });
    if queue.iter().any(|&(tgt, m, _, _, _)| !tgt.is_finite() || !m.is_finite() || m <= 0.0) {
        return false;
    }
    if !has_ready_sink {
        return true;
    }
    if !(send_hi.is_finite() && send_hi > 0.0) {
        return true; // Zero send capacity (closed or red): zero departures possible.
    }
    if !debt_rem.is_finite() || debt_rem < 0.0 {
        return false;
    }
    let t_free_raw = if debt_rem > 0.0 {
        prem.t_now + (debt_rem / send_hi) * (1.0 - 1e-12)
    } else {
        prem.t_now
    };
    let mut earliest = if t_free_raw > prem.t_now {
        f64::from_bits(t_free_raw.to_bits() - 1)
    } else {
        prem.t_now
    };
    for &(tgt, mass, is_sink, rec_j, space_ok) in queue {
        let cross = tgt.max(earliest);
        if cross >= end {
            break;
        }
        if is_sink {
            return false;
        }
        // Downstream receiving budget blocked (conservative 1e-14 threshold vs 1e-13 runtime cutoff).
        if !(rec_j.is_finite() && rec_j * prem.dt > 1e-14) {
            break;
        }
        // Downstream pre-existing storage upper bound insufficient (new holes do not mature same step).
        if !space_ok {
            break;
        }
        let next_e = cross + (mass / send_hi) * (1.0 - 1e-12);
        earliest = if next_e > cross {
            f64::from_bits(next_e.to_bits() - 1)
        } else {
            cross
        };
    }
    true
}

pub const PERF_WALL_LIMIT_S: f64 = 600.0;
pub const PERF_RSS_LIMIT_BYTES: u64 = 4 * 1024 * 1024 * 1024; // 4 GiB = 4,294,967,296 bytes
pub const GENERAL_SIM_WALL_LIMIT_S: f64 = 7_200.0;
pub const GENERAL_SIM_RSS_LIMIT_BYTES: u64 = 8 * 1024 * 1024 * 1024; // 8 GiB

/// R07 strict target check: BOTH wall time and peak RSS must satisfy strict `<`
/// (equality `wall_s == 600.0` or `peak_rss_bytes == 4 GiB` MUST fail).
pub fn r07_meets_strict_fast_budget(wall_s: f64, peak_rss_bytes: u64) -> bool {
    wall_s.is_finite()
        && wall_s > 0.0
        && wall_s < PERF_WALL_LIMIT_S
        && peak_rss_bytes > 0
        && peak_rss_bytes < PERF_RSS_LIMIT_BYTES
}

/// R07 per-thread scratch memory upper bound for C02 parallel route certification.
pub fn r07_route_scratch_bytes_per_thread(n_cells: usize, max_frontier_entries: usize) -> usize {
    // Per-thread reusable arrays: dist (8B) + seen (4B) + stamp/latest (8B) + pred (4B) + frontier (32B/entry)
    n_cells * 24 + max_frontier_entries * 32
}

/// R08 exact dyadic CFL internal substep formula matching `v1_qim_engine.rs::dt_cfl()`.
pub fn r08_dyadic_dt_cfl(outer_dt: f64, min_len_m: f64, v_char_mps: f64) -> (f64, u32) {
    let mut sub = outer_dt;
    let mut m = 0u32;
    if min_len_m.is_finite() && min_len_m > 0.0 && v_char_mps.is_finite() && v_char_mps > 0.0 {
        while sub * v_char_mps >= min_len_m && m < 12 {
            sub *= 0.5;
            m += 1;
        }
    }
    (sub, m)
}

/// R08 guard against invalid PDE convergence-order inference: empirical order `p` is ONLY
/// admissible when the internal effective step actually refined (`dt_cfl_fine < dt_cfl_coarse`).
pub fn r08_allows_pde_order_inference(dt_cfl_coarse: f64, dt_cfl_fine: f64) -> bool {
    dt_cfl_coarse.is_finite() && dt_cfl_fine.is_finite() && dt_cfl_fine < dt_cfl_coarse - 1e-12
}

/// R08 network stock & ledger conservation check:
/// per-cell `delta_stock == inflow - outflow` and network-wide internal transfers cancel so
/// `offered == completed + on_road + pending` (residual == 0 within `eps`).
pub fn r08_check_conservation(
    cell_deltas: &[(f64, f64, f64)], // `(delta_stock, inflow, outflow)`
    offered: f64,
    completed: f64,
    on_road: f64,
    pending: f64,
    eps: f64,
) -> bool {
    let cells_ok = cell_deltas
        .iter()
        .all(|&(ds, inf, out)| (ds - (inf - out)).abs() <= eps);
    let ledger_ok = (offered - (completed + on_road + pending)).abs() <= eps;
    cells_ok && ledger_ok
}

/// R09 typed estimand binding: binds a point estimate strictly to its OWN matched
/// town-clustered CI95 (`ci95_lo <= point <= ci95_hi` when symmetric/contained, exact
/// estimand ID match, and town-cluster count `n_towns < n_realizations`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoundMorphEstimand {
    pub estimand_id: String,
    pub unit: String,
    pub n_towns: usize,
    pub n_seeds_per_town: usize,
    pub point_estimate: f64,
    pub ci95_estimand_id: String,
    pub ci95: Option<(f64, f64)>,
}

impl BoundMorphEstimand {
    pub fn validate(&self) -> Result<()> {
        require(!self.estimand_id.is_empty(), "empty estimand_id")?;
        require(self.n_towns > 0 && self.n_seeds_per_town >= 2, "invalid town-cluster design")?;
        require(self.point_estimate.is_finite(), "non-finite point_estimate")?;
        if let Some((lo, hi)) = self.ci95 {
            require(
                self.ci95_estimand_id == self.estimand_id,
                &format!(
                    "estimand/CI mismatch: point is '{}' but CI95 belongs to '{}'",
                    self.estimand_id, self.ci95_estimand_id
                ),
            )?;
            require(lo.is_finite() && hi.is_finite() && lo <= hi, "invalid CI95 bounds")?;
            require(
                lo <= self.point_estimate + 1e-12 && self.point_estimate <= hi + 1e-12,
                &format!(
                    "point_estimate {} lies outside its own CI95 [{lo}, {hi}]",
                    self.point_estimate
                ),
            )?;
        }
        Ok(())
    }
}

/// Deterministic town-clustered paired geometric-mean ratio bootstrap CI95 (`M` towns,
/// collapsing each town's seeds to its town-mean log-ratio before resampling towns).
/// Invariant to permuting seed order within any town.
pub fn r09_town_clustered_log_ratio_ci95(
    town_seed_pairs: &[(f64, f64)], // per town: `(seed0_log_diff, seed1_log_diff)`
    n_boot: usize,
    seed: u64,
) -> Result<(f64, (f64, f64))> {
    require(!town_seed_pairs.is_empty() && n_boot >= 100, "invalid bootstrap inputs")?;
    let town_means: Vec<f64> = town_seed_pairs
        .iter()
        .map(|&(a, b)| 0.5 * (a + b))
        .collect();
    let m = town_means.len();
    let point = (town_means.iter().sum::<f64>() / m as f64).exp();
    let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut next_u64 = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut draws = Vec::with_capacity(n_boot);
    for _ in 0..n_boot {
        let mut s = 0.0;
        for _ in 0..m {
            let idx = (next_u64() as usize) % m;
            s += town_means[idx];
        }
        draws.push((s / m as f64).exp());
    }
    draws.sort_by(f64::total_cmp);
    let lo = draws[((0.025 * (n_boot as f64)).floor() as usize).min(n_boot - 1)];
    let hi = draws[((0.975 * (n_boot as f64)).ceil() as usize).min(n_boot - 1)];
    Ok((point, (lo, hi)))
}
