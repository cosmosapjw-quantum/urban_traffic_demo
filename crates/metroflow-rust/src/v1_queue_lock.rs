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

use serde_json::{json, Value};
use std::{io::Write, path::PathBuf, time::Instant};

fn filter(next: &mut [u32], need: &[u16], room: &[u16]) {
    assert_eq!(next.len(), need.len());
    assert_eq!(next.len(), room.len());
    let mut k = 0;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        // SAFETY: SSE2 is baseline x86-64. Equal-length disjoint slices have
        // at least eight valid elements per iteration. All accesses unaligned.
        unsafe {
            let sign = _mm_set1_epi16(i16::MIN);
            while k + 8 <= next.len() {
                let a = _mm_xor_si128(_mm_loadu_si128(need.as_ptr().add(k).cast()), sign);
                let b = _mm_xor_si128(_mm_loadu_si128(room.as_ptr().add(k).cast()), sign);
                let mask = _mm_cmpgt_epi16(a, b);
                for (off, m) in [
                    (0, _mm_unpacklo_epi16(mask, mask)),
                    (4, _mm_unpackhi_epi16(mask, mask)),
                ] {
                    let p = next.as_mut_ptr().add(k + off).cast();
                    let r =
                        _mm_or_si128(_mm_loadu_si128(p), _mm_andnot_si128(m, _mm_set1_epi32(-1)));
                    _mm_storeu_si128(p, r);
                }
                k += 8;
            }
        }
    }
    for i in k..next.len() {
        if need[i] <= room[i] {
            next[i] = NONE
        }
    }
}

#[derive(Default)]
pub(crate) struct Audit {
    file: PathBuf,
    frame: Frame,
    graph: graph::Graph,
    prev: Vec<u32>,
    rows: Vec<Value>,
    cycles: Vec<Value>,
    seen: Vec<bool>,
    elapsed: f64,
    scan: f64,
    walk: f64,
    last: u64,
    first: Option<f64>,
}
impl Audit {
    pub(crate) fn open(dt: f64, end_s: f64) -> CoreResult<Option<Box<Self>>> {
        let Some(p) = std::env::var_os("METROFLOW_QIM_QUEUE_CERT") else {
            return Ok(None);
        };
        sample_count(end_s)?;
        let file = PathBuf::from(p);
        if !file.is_absolute()
            || file.exists()
            || !file.parent().is_some_and(|p| p.is_dir())
            || dt <= 0.
            || 300. % dt != 0.
        {
            return Err(val(
                "need fresh absolute queue output and dt dividing 300 s",
            ));
        }
        Ok(Some(Box::new(Self {
            file,
            ..Self::default()
        })))
    }
    pub(crate) fn sample(&mut self, road: &V1Road, s: &QimRoadState) -> CoreResult<()> {
        if s.t % 300. != 0. {
            return Ok(());
        }
        if s.t != (self.rows.len() + 1) as f64 * 300. {
            return Err(val("noncontiguous queue snapshots"));
        }
        let start = Instant::now();
        let f = &mut self.frame;
        f.extract(road, s)?;
        self.scan += start.elapsed().as_secs_f64();
        let t = Instant::now();
        filter(&mut f.next, &f.need, &f.room);
        self.graph.solve(&f.next);
        self.walk += t.elapsed().as_secs_f64();
        let mut road_count = 0u64;
        let mut b = 0u64;
        let (mut cells, mut ready, mut debt, mut red) = (0u32, 0u32, 0u32, 0u32);
        self.prev.resize(f.next.len(), NONE);
        for (i, prior) in self.prev.iter_mut().enumerate() {
            road_count += f.count[i] as u64;
            let locked = self.graph.locked(i);
            if *prior != NONE && (!locked || f.head[i] != *prior) {
                return Err(val("certified head left, or lock set shrank"));
            }
            if !locked {
                continue;
            }
            *prior = f.head[i];
            cells += 1;
            b += f.count[i] as u64;
            ready += f.ready[i] as u32;
            debt += f.busy[i] as u32;
            red += (!f.green[i]) as u32;
        }
        if b < self.last || b > road_count {
            return Err(val("nonmonotone or excessive trapped mass"));
        }
        self.last = b;
        if b != 0 {
            self.first.get_or_insert(s.t);
        }
        let nc = self.graph.cycles.len();
        self.seen.resize(f.next.len(), false);
        let cyclic: usize = self.graph.cycles.iter().map(Vec::len).sum();
        // Only retain a cycle when first observed. Identical cycles can rotate.
        for c in &self.graph.cycles {
            let k = *c.iter().min().ok_or_else(|| val("empty cycle"))?;
            if self.seen[k as usize] {
                continue;
            }
            self.seen[k as usize] = true;
            let edges: Vec<_> = c
                .iter()
                .map(|&v| {
                    let i = v as usize;
                    let j = f.next[i] as usize;
                    json!({"from":v,"to":j,"vehicle":f.head[i],"required_m":f.need[i],
                      "target_used_m":f.occupied[j],"target_storage_m":road.qim_storage(s,j),
                      "available_integer_m":f.room[i],"target_return_queue_empty":!f.holes[j]})
                })
                .collect();
            self.cycles
                .push(json!({"min_cell":k,"first_sample_s":s.t,"edges":edges}));
        }
        if nc != self.cycles.len() {
            return Err(val("lost a witnessed cycle"));
        }
        self.rows.push(json!({"t":s.t,"cycles":nc,"cyclic_cells":cyclic,"locked_cells":cells,
           "locked_vehicles":b,"on_road":road_count,"ready_heads":ready,"busy_heads":debt,"red_heads":red}));
        self.elapsed += start.elapsed().as_secs_f64();
        Ok(())
    }
    pub(crate) fn finish(&self, run: &Value, binding: &Value) -> CoreResult<()> {
        let end = run["time_s"]
            .as_f64()
            .ok_or_else(|| val("missing horizon"))?;
        if self.rows.len() != sample_count(end)?
            || self.rows.last().and_then(|r| r["t"].as_f64()) != Some(end)
        {
            return Err(val("missing final queue sample"));
        }
        let v = json!({"schema":"metroflow_queue_bound_v1","binding":binding,
            "digests":run["state_digests"].as_array().ok_or_else(||val("no state evidence"))?.iter().map(|v|v["sha256"].clone()).collect::<Vec<_>>(),
            "sample_s":300,"first_sample_s":self.first,"locked_end":self.last,
            "cycles":self.cycles,"samples":self.rows,"scan_s":self.scan,"graph_s":self.walk,"audit_s":self.elapsed,
            "scope":"Confirmed whole-footprint in-road stock only, no pending vehicles. Zero is inconclusive."});
        let mut out = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&self.file)
            .map_err(|e| val(&e.to_string()))?;
        out.write_all(v.to_string().as_bytes())
            .map_err(|e| val(&e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod gate_tests {
    use super::*;
    #[test]
    fn all_lanes_offsets_and_saturation() {
        for n in 0..=67 {
            for seed in [0u16, 1, 32766, 32767, 32768, 65534, 65535] {
                let p: Vec<u16> = (0..n).map(|i| seed.wrapping_add(i as u16)).collect();
                let a: Vec<u16> = (0..n)
                    .map(|i| p[i].wrapping_add((i % 3) as u16).wrapping_sub(1))
                    .collect();
                let mut dst: Vec<_> = (0..n as u32).collect();
                filter(&mut dst, &p, &a);
                for i in 0..n {
                    assert_eq!(dst[i], if p[i] > a[i] { i as u32 } else { NONE })
                }
            }
        }
    }
    #[test]
    fn strict_float_gate_agrees_with_packed_metres() {
        for m in [0., 1., 4., 5., 10., 12., 65535., 100000.] {
            for d in [-2e-9, -1e-9, -0.5e-9, 0., 1e-9] {
                let a = (m + d as f64).max(0.) + QIM_SPACE_EPS;
                for p in [1u16, 5, 10, 12, 65535] {
                    assert_eq!(p > a as u16, p as f64 > a);
                }
            }
        }
    }
    #[test]
    fn counterexample_and_upstream_closure() {
        let mut g = graph::Graph::default();
        for (mut next, need, room, expected) in [
            ([1, 0, 1], [5, 5, 5], [4, 0, 4], 6),
            ([1, 0, 1], [5, 5, 5], [5, 0, 5], 0),
            ([NONE, NONE, NONE], [0; 3], [0; 3], 0),
        ] {
            filter(&mut next, &need, &room);
            g.solve(&next);
            assert_eq!(
                (0..3)
                    .filter(|&i| g.locked(i))
                    .map(|i| [2, 1, 3][i])
                    .sum::<i32>(),
                expected
            );
        }
    }
}

fn sample_count(s: f64) -> CoreResult<usize> {
    if !s.is_finite() || s <= 0. || s % 300. != 0. || s / 300. >= usize::MAX as f64 {
        return Err(val(
            "queue observation horizon must be a positive multiple of 300 seconds",
        ));
    }
    Ok((s / 300.) as usize)
}

#[cfg(test)]
mod complete_horizon {
    use super::*;
    #[test]
    fn no_stale_end_claim() {
        for end in [0., 180., 450., -300., f64::NAN, f64::INFINITY] {
            assert!(sample_count(end).is_err());
        }
        assert_eq!(sample_count(86400.).unwrap(), 288);
        let mut q = Audit::default();
        q.rows.push(json!({"t":300.}));
        let err = q.finish(&json!({"time_s":600.}), &Value::Null).unwrap_err();
        assert!(format!("{err:?}").contains("missing final queue sample"));
    }
}
