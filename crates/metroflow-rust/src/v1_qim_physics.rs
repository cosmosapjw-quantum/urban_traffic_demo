//! Optional, read-only QIM crossing and storage audit, outside model state.
//! Each committed segment discharges an ordered prefix of the old queue, then
//! appends arrivals. Discarded preview trajectories never reach this observer.
use super::{bad, CoreResult, QimEvent, QimRoadState, V1Road};
use serde_json::{json, Value};
use std::{fs::OpenOptions, io::Write, path::PathBuf};

#[derive(Default)]
struct Cell {
    order: Vec<(u32, f64)>,
    cursor: usize,
    entered: f64,
    exited: f64,
    last_exit: f64,
    last_entry: f64,
    length: f64,
}
#[derive(serde::Serialize)]
struct Window {
    start_s: f64,
    end_s: f64,
    accumulation_veh: f64,
    production_veh_m_s: f64,
    exits: u64,
    stock_end_veh: u64,
}
fn area(points: &[Window]) -> f64 {
    points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(a, b)| {
            a.accumulation_veh * b.production_veh_m_s - b.accumulation_veh * a.production_veh_m_s
        })
        .sum::<f64>()
        * 0.5
}

#[derive(Default, serde::Serialize)]
struct Readiness {
    total_new: u64,
    count: u64,
    sum_gap_s: f64,
    max_gap_s: f64,
    count_gt_2s: u64,
}

pub(super) struct Observer {
    path: PathBuf,
    links: Vec<Cell>,
    t: f64,
    window_start: f64,
    vehicle_seconds: f64,
    vehicle_metres: f64,
    exits: u64,
    stock: u64,
    windows: Vec<Window>,
    segments: u64,
    fifo_checks: u64,
    fifo_violations: u64,
    conservation_violations: u64,
    negative_occupancy_cells: u64,
    max_abs_residual: f64,
    first_issue: Option<Value>,
    ready_before_end: Readiness,
}
impl Observer {
    pub(super) fn from_env(
        road: &V1Road,
        s: &QimRoadState,
        dt: f64,
    ) -> CoreResult<Option<Box<Self>>> {
        let Some(path) = std::env::var_os("METROFLOW_QIM_PHYSICS") else {
            return Ok(None);
        };
        let path = PathBuf::from(path);
        if !path.is_absolute() || path.exists() || !path.parent().is_some_and(|p| p.is_dir()) {
            return Err(bad("METROFLOW_QIM_PHYSICS requires a new absolute output path under an existing directory"));
        }
        if s.t != 0. || s.scale != 1. || !dt.is_finite() || dt <= 0. || 300. % dt != 0. {
            return Err(bad(
                "physics audit requires a fresh unit-replica run and dt dividing 300 s",
            ));
        }
        Ok(Some(Box::new(Self::new(road, s, path)?)))
    }
    pub(super) fn new(road: &V1Road, s: &QimRoadState, path: PathBuf) -> CoreResult<Self> {
        if s.law == super::QimLaw::V03Bulk {
            return Err(bad("physics readiness requires temporal cell targets"));
        }
        let mut links = Vec::with_capacity(s.cells.len());
        let mut stock = 0;
        for (i, c) in s.cells.iter().enumerate() {
            let length = road.qim_cell_length(i);
            if !length.is_finite()
                || length <= 0.
                || c.counters[0] - c.counters[1] != c.queue.len() as f64
            {
                return Err(bad("invalid physics audit initial cell"));
            }
            stock += c.queue.len() as u64;
            links.push(Cell {
                length,
                entered: c.counters[0],
                exited: c.counters[1],
                last_entry: c.queue.back().map_or(0., |a| a.enter),
                order: c.queue.iter().map(|a| (a.id, a.enter)).collect(),
                ..Cell::default()
            });
        }
        Ok(Self {
            path,
            links,
            t: s.t,
            window_start: s.t,
            vehicle_seconds: 0.,
            vehicle_metres: 0.,
            exits: 0,
            stock,
            windows: vec![],
            segments: 0,
            fifo_checks: 0,
            fifo_violations: 0,
            conservation_violations: 0,
            negative_occupancy_cells: 0,
            max_abs_residual: 0.,
            first_issue: None,
            ready_before_end: Readiness::default(),
        })
    }

    pub(super) fn commit(&mut self, s: &QimRoadState, moves: &[QimEvent]) -> CoreResult<()> {
        if !s.t.is_finite()
            || s.t < self.t
            || s.cells.len() != self.links.len()
            || s.t - self.window_start > 300.
        {
            return Err(bad("physics audit invalid committed segment"));
        }
        self.segments += 1;
        // A departing old resident contributes [segment start, exit).
        for e in moves {
            let c = self
                .links
                .get_mut(e.from as usize)
                .ok_or_else(|| bad("physics audit cell id"))?;
            if !e.end.is_finite() || e.end < self.t || e.end > s.t || e.atom.mass != 1. {
                return Err(bad(format!(
                    "physics exit {} outside [{}, {}] or non-unit atom",
                    e.end, self.t, s.t
                )));
            }
            self.fifo_checks += 1;
            if c.order.get(c.cursor) != Some(&(e.atom.id, e.atom.enter))
                || e.end < c.last_exit
                || e.end < e.atom.enter
            {
                self.fifo_violations += 1;
                self.first_issue.get_or_insert_with(|| {
                    json!({"kind":"discharge","cell":e.from,"time_s":e.end,
                    "vehicle":e.atom.id,"expected":c.order.get(c.cursor),"last_exit_s":c.last_exit})
                });
            }
            c.last_exit = e.end;
            c.cursor += 1;
            self.vehicle_seconds += e.end - self.t;
            self.vehicle_metres += c.length;
            self.exits += 1;
        }
        self.stock = 0;
        for (i, (old, cell)) in self.links.iter_mut().zip(&s.cells).enumerate() {
            let [entered, exited, ..] = cell.counters;
            if [entered, exited].iter().any(|&x| {
                !x.is_finite() || x < 0. || x >= 9_007_199_254_740_992. || x.fract() != 0.
            }) {
                return Err(bad("physics counters outside exact integer range"));
            }
            let n = cell.queue.len();
            let carried = old.order.len().saturating_sub(old.cursor);
            let residual = (entered - exited - n as f64).abs();
            self.max_abs_residual = self.max_abs_residual.max(residual);
            self.negative_occupancy_cells += u64::from(entered < exited);
            if residual != 0.
                || old.cursor > old.order.len()
                || n < carried
                || exited - old.exited != old.cursor as f64
                || entered - old.entered != n as f64 - carried as f64
            {
                self.conservation_violations += 1;
                self.first_issue.get_or_insert_with(||json!({"kind":"stock","cell":i,"time_s":s.t,"entered":entered,"exited":exited,"stock":n}));
            }
            // Survivors contribute the entire segment; new entrants contribute
            // [entry, segment end). No pending time or passengers are included.
            self.vehicle_seconds += carried as f64 * (s.t - self.t);
            self.stock += n as u64;
            for (k, a) in cell.queue.iter().enumerate() {
                if k < carried {
                    if old.order[k + old.cursor] != (a.id, a.enter) {
                        self.fifo_violations += 1;
                        self.first_issue.get_or_insert_with(
                            || json!({"kind":"survivor","cell":i,"time_s":s.t,"vehicle":a.id}),
                        );
                    }
                } else {
                    if a.mass != 1. || !a.enter.is_finite() || a.enter < self.t || a.enter > s.t {
                        return Err(bad(format!(
                            "physics entry {} outside [{}, {}] or non-unit atom",
                            a.enter, self.t, s.t
                        )));
                    }
                    if a.enter < old.last_entry {
                        self.fifo_violations += 1;
                        self.first_issue.get_or_insert_with(||json!({"kind":"arrival","cell":i,"time_s":a.enter,"previous_s":old.last_entry}));
                    }
                    old.last_entry = a.enter;
                    // Non-bulk targets include the FIFO predecessor floor. A gap is
                    // time to the next boundary, not identifiable marginal delay.
                    if !a.target.is_finite() || a.target < a.enter {
                        return Err(bad("invalid temporal readiness target"));
                    }
                    let gap = (s.t - a.target).max(0.);
                    let r = &mut self.ready_before_end;
                    r.total_new += 1;
                    r.count += u64::from(gap > 0.);
                    r.sum_gap_s += gap;
                    r.max_gap_s = r.max_gap_s.max(gap);
                    r.count_gt_2s += u64::from(gap > 2.);
                    self.vehicle_seconds += s.t - a.enter;
                }
            }
            if old.cursor > 0 || n != old.order.len() {
                old.order.clear();
                old.order.extend(cell.queue.iter().map(|a| (a.id, a.enter)));
            }
            old.cursor = 0;
            old.entered = entered;
            old.exited = exited;
        }
        self.t = s.t;
        if self.t - self.window_start == 300. {
            self.flush();
        }
        Ok(())
    }

    fn flush(&mut self) {
        let duration = self.t - self.window_start;
        if duration == 0. {
            return;
        }
        self.windows.push(Window {
            start_s: self.window_start,
            end_s: self.t,
            accumulation_veh: self.vehicle_seconds / duration,
            production_veh_m_s: self.vehicle_metres / duration,
            exits: self.exits,
            stock_end_veh: self.stock,
        });
        self.window_start = self.t;
        self.exits = 0;
        self.vehicle_seconds = 0.;
        self.vehicle_metres = 0.;
    }

    pub(super) fn finish(&mut self, binding: &Value, report: &Value) -> CoreResult<()> {
        self.flush();
        let signed = area(&self.windows);
        if !signed.is_finite()
            || self.windows.is_empty()
            || self.windows.iter().map(|w| w.exits).sum::<u64>() != self.fifo_checks
        {
            return Err(bad("physics observer missing windows or invalid area"));
        }
        let output = json!({
            "schema":"metroflow_qim_physics_v1","binding":binding,
            "steps":report["steps"],"step_s":report["step_s"],"time_s":self.t,
            "state_digests":report["state_digests"].as_array().unwrap().iter().map(|d|json!({"time_s":d["time_s"],"sha256":d["sha256"]})).collect::<Vec<_>>(),
            "cells":self.links.len(),"committed_segments":self.segments,"cell_checks":self.segments*self.links.len() as u64,
            "fifo_scope":"Directed cell queues, committed discharges including sinks vs prior vehicle-ID/entry-time prefix, survivor order, entry and exit chronology. No source or across-path FIFO claim.",
            "fifo_checks":self.fifo_checks,"fifo_violations":self.fifo_violations,
            "negative_occupancy_cells":self.negative_occupancy_cells,
            "conservation_violations":self.conservation_violations,"max_abs_cell_residual_veh":self.max_abs_residual,
            "first_issue":self.first_issue,
            "ready_before_end":self.ready_before_end,
            "readiness_scope":"New directed cell admissions and transfers, gap=max(committed segment end - FIFO-adjusted target,0). Diagnostic opportunity only, not identified delay.",
            "accumulation":"Time-mean committed in-road vehicle leg count, from within-segment entry and exit times. Pending vehicles excluded.",
            "production":"Exit proxy sum(length_m * directed cell exits) / window_s. No within-cell distance reconstruction.",
            "area_convention":"Closed by last-to-first chord. Signed shoelace area in veh^2 m/s; clockwise negative. Winding alone does not identify a causal mechanism.",
            "signed_area":signed,"clockwise":signed<0.,"intervals":self.windows
        });
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&self.path)
            .map_err(|e| bad(e.to_string()))?;
        let bytes = serde_json::to_vec_pretty(&output).map_err(|e| bad(e.to_string()))?;
        file.write_all(&bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| bad(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v1_road::v1_qim_road::{QimAtom, QimLaw};

    fn road() -> V1Road {
        V1Road::new_shared_routes(
            "observer".into(),
            5.,
            vec![vec![100., 14., 1.1, 1.1, 200., 3.]],
            vec![None],
            vec![vec![0]],
            vec![(0, 0)],
            vec![vec![10., 2., 2., 4., 2., 1., 5., 1., 0.2, 0.3, 10., 0., 5.]],
            vec![vec![0]],
            vec![],
            100000,
            Some(100000),
            true,
        )
        .unwrap()
    }
    fn atom(id: u32, enter: f64) -> QimAtom {
        QimAtom {
            id,
            tag: 0,
            offset: 0,
            mass: 1.,
            birth: 0.,
            target: enter + 6.,
            enter,
        }
    }
    fn event(atom: QimAtom, end: f64) -> QimEvent {
        QimEvent {
            from: 0,
            to: None,
            atom,
            start: end,
            end,
        }
    }

    #[test]
    fn physics_fractional_residence_and_zero_duration_commits() {
        let road = road();
        let mut s = road.qim_blank_law(0., QimLaw::KinematicWave);
        let mut audit = Observer::new(&road, &s, PathBuf::new()).unwrap();
        s.t = 10.;
        s.cells[0].queue.extend([atom(0, 1.25), atom(1, 1.25)]);
        s.cells[0].counters[0] = 2.;
        audit.commit(&s, &[]).unwrap();
        let a = s.cells[0].queue.pop_front().unwrap();
        s.cells[0].counters[1] = 1.;
        audit.commit(&s, &[event(a, 10.)]).unwrap();
        let b = s.cells[0].queue.pop_front().unwrap();
        s.cells[0].counters[1] = 2.;
        s.t = 300.;
        audit.commit(&s, &[event(b, 20.)]).unwrap();
        assert_eq!(
            (
                audit.conservation_violations,
                audit.fifo_violations,
                audit.fifo_checks
            ),
            (0, 0, 2)
        );
        let w = &audit.windows[0];
        let r = &audit.ready_before_end;
        assert_eq!((r.total_new, r.count, r.count_gt_2s), (2, 2, 2));
        assert_eq!((r.sum_gap_s, r.max_gap_s), (5.5, 2.75));
        assert_eq!(w.accumulation_veh, 27.5 / 300.);
        assert_eq!(w.production_veh_m_s, 200. / 300.);
        assert_eq!((w.exits, w.stock_end_veh), (2, 0));
    }

    #[test]
    fn physics_detects_equal_time_identity_inversion_and_signed_deficit() {
        let road = road();
        let mut s = road.qim_blank_law(0., QimLaw::KinematicWave);
        s.cells[0].queue.extend([atom(3, 0.), atom(8, 0.)]);
        s.cells[0].counters[0] = 2.;
        let mut audit = Observer::new(&road, &s, PathBuf::new()).unwrap();
        s.t = 10.;
        s.cells[0].queue.clear();
        s.cells[0].counters[1] = 2.;
        audit
            .commit(&s, &[event(atom(8, 0.), 10.), event(atom(3, 0.), 10.)])
            .unwrap();
        assert_eq!(
            (
                audit.fifo_checks,
                audit.fifo_violations,
                audit.conservation_violations
            ),
            (2, 2, 0)
        );
        s.t = 20.;
        s.cells[0].counters[1] = 3.;
        audit.commit(&s, &[]).unwrap();
        assert_eq!(
            (
                audit.negative_occupancy_cells,
                audit.conservation_violations
            ),
            (1, 1)
        );
        assert_eq!(audit.max_abs_residual, 1.);
    }

    #[test]
    fn physics_shoelace_orientation_and_chord() {
        let mut w = [(1., 1.), (1., 3.), (3., 3.), (3., 1.)].map(|(n, p)| Window {
            start_s: 0.,
            end_s: 1.,
            accumulation_veh: n,
            production_veh_m_s: p,
            stock_end_veh: 0,
            exits: 0,
        });
        assert_eq!(area(&w), -4.);
        w.reverse();
        assert_eq!(area(&w), 4.);
        assert_eq!(area(&w[..2]), 0.);
    }
}
