//! Read-only, after all route updates. Fresh whole-vehicle KW runs only.
use super::{val, CoreResult, QimAdmission, QimLaw, QimRoadState, V1Road, QIM_SPACE_EPS};
#[path = "v1_lock_graph.rs"]
mod graph;
use graph::NONE;
#[derive(Default)]
pub(crate) struct Frame {
    // One row per road, never per vehicle. need=0 suppresses a candidate.
    next: Vec<u32>,
    need: Vec<u16>,
    room: Vec<u16>,
    free: Vec<u16>,
    count: Vec<u32>,
    head: Vec<u32>,
    ready: Vec<bool>,
    busy: Vec<bool>,
    green: Vec<bool>,
    holes: Vec<bool>,
    occupied: Vec<u32>,
}
fn length(x: f64) -> CoreResult<u16> {
    if x >= 1. && x <= u16::MAX as f64 && x.fract() == 0. {
        Ok(x as u16)
    } else {
        Err(val(
            "queue certificate requires positive integer footprint metres",
        ))
    }
}
impl Frame {
    pub(crate) fn extract(&mut self, road: &V1Road, s: &QimRoadState) -> CoreResult<()> {
        let n = s.cells.len();
        if n >= NONE as usize
            || s.law != QimLaw::KinematicWave
            || s.admission != QimAdmission::WholeFootprint
            || s.scale != 1.
            || !s.holes_event
        {
            return Err(val("unsupported storage or admission in queue certificate"));
        }
        let ext = &s.extra_routes;
        self.free.resize(n, 0);
        self.count.resize(n, 0);
        self.holes.resize(n, false);
        self.need.resize(n, 0);
        self.room.resize(n, 0);
        self.next.resize(n, NONE);
        self.ready.resize(n, false);
        self.busy.resize(n, false);
        self.green.resize(n, false);
        self.head.resize(n, NONE);
        self.occupied.resize(n, 0);
        for (i, c) in s.cells.iter().enumerate() {
            let cap = road.qim_storage(s, i);
            if !cap.is_finite() || cap < 0. {
                return Err(val("invalid storage"));
            }
            let mut occ = 0u32;
            for a in &c.queue {
                if a.mass != 1. || a.id == NONE {
                    return Err(val("non-unit atom or reserved ID"));
                }
                occ = occ
                    .checked_add(length(road.qim_footprint(ext, a.tag))? as u32)
                    .ok_or_else(|| val("occupancy overflow"))?;
            }
            self.occupied[i] = occ;
            self.free[i] = ((cap - occ as f64).max(0.) + QIM_SPACE_EPS) as u16;
            self.count[i] = c.queue.len() as u32;
            self.holes[i] = !c.holes.is_empty();
        }
        for (i, c) in s.cells.iter().enumerate() {
            self.next[i] = NONE;
            self.need[i] = 0;
            self.room[i] = 0;
            self.head[i] = NONE;
            let Some(a) = c.queue.front() else { continue };
            self.head[i] = a.id;
            self.ready[i] = a.target <= s.t;
            self.busy[i] = c.road_busy(s.clock_anchors);
            self.green[i] = road.green(i, s.t);
            let Some(j) = road.qim_dest(ext, a) else {
                continue;
            };
            if j >= n {
                return Err(val("invalid next cell"));
            }
            if c.head_claim || self.holes[j] {
                continue;
            }
            self.next[i] = j as u32;
            self.need[i] = length(road.qim_footprint(ext, a.tag))?;
            self.room[i] = self.free[j];
        }
        Ok(())
    }
}
#[cfg(test)]
mod extraction {
    use super::*;
    #[test]
    fn integer_metres_only() {
        for a in [0., -1., f64::NAN, 5.5, 65536., f64::INFINITY] {
            assert!(length(a).is_err());
        }
        for a in [5u16, 10, 12, 65535] {
            assert_eq!(length(a as f64).unwrap(), a);
        }
    }
}
