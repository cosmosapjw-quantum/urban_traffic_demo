//! Bounded, read-only committed-movement and head-rejection observer outside wire state.
//! Discarded preview steps never reach this observer. Memory is strictly O(chunks + cap).
use super::{bad, CoreResult, QimEvent, QimRoadState, V1Road};
use crate::v1_road::v1_qim_road::QimRejectEvent;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs::OpenOptions, io::Write, path::PathBuf};

const CHUNK_SIZE: u64 = 1024;
const SLICE_CAP: usize = 512;
const MAX_WINDOW_CAP: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WindowKind {
    Moves,
    Rejects,
}

#[derive(Clone, Copy, Debug)]
struct WindowSpec {
    kind: WindowKind,
    start: u64,
    cap: usize,
}

fn parse_window(raw: &str) -> CoreResult<WindowSpec> {
    let parts: Vec<&str> = raw.split(':').collect();
    if parts.len() != 3 {
        return Err(bad(
            "METROFLOW_QIM_TRACE_WINDOW must be moves:<start>:<cap> or rejects:<start>:<cap>",
        ));
    }
    let kind = match parts[0] {
        "moves" => WindowKind::Moves,
        "rejects" => WindowKind::Rejects,
        _ => return Err(bad("METROFLOW_QIM_TRACE_WINDOW kind must be moves or rejects")),
    };
    let start: u64 = parts[1]
        .parse()
        .map_err(|_| bad("invalid METROFLOW_QIM_TRACE_WINDOW start"))?;
    let cap: usize = parts[2]
        .parse()
        .map_err(|_| bad("invalid METROFLOW_QIM_TRACE_WINDOW cap"))?;
    if cap == 0 || cap > MAX_WINDOW_CAP {
        return Err(bad("METROFLOW_QIM_TRACE_WINDOW cap must be in 1..=4096"));
    }
    Ok(WindowSpec { kind, start, cap })
}

fn reason_name(code: u8) -> &'static str {
    match code {
        1 => "zero_send_closed_or_red",
        2 => "fair_merge_contested",
        3 => "receive_budget_exhausted",
        4 => "storage_shortage",
        5 => "causal_source_residual_zero",
        6 => "causal_cycle_clearance_hold",
        _ => "unknown",
    }
}

fn hex_digest(h: Sha256) -> String {
    let mut s = String::with_capacity(64);
    for b in h.finalize() {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

fn opt_finite(x: f64) -> Value {
    if x.is_finite() {
        json!(x)
    } else {
        Value::Null
    }
}

fn move_json(seq: u64, e: &QimEvent, road: &V1Road, s: &QimRoadState) -> Value {
    let from = e.from as usize;
    let to_q = e.to.map(|j| s.cells[j as usize].queue.len());
    let to_stor = e.to.map(|j| road.qim_storage(s, j as usize));
    let fc = &s.cells[from];
    json!({
        "seq": seq,
        "t_s": e.end,
        "from": e.from,
        "to": e.to,
        "vehicle": e.atom.id,
        "tag": e.atom.tag,
        "offset": e.atom.offset,
        "ready_s": e.atom.target,
        "enter_s": e.atom.enter,
        "from_queue_len_after": fc.queue.len(),
        "to_queue_len_after": to_q,
        "from_debt_after": fc.debt,
        "from_deadline_s": fc.debt_epoch.map(|ep| ep.deadline),
        "to_storage_m": to_stor,
        "from_green": road.green(from, e.end),
    })
}

fn reject_json(seq: u64, r: &QimRejectEvent) -> Value {
    json!({
        "seq": seq,
        "t_s": r.t,
        "from": if r.from == u32::MAX { Value::Null } else { json!(r.from) },
        "to": if r.to == u32::MAX { Value::Null } else { json!(r.to) },
        "vehicle": r.vehicle,
        "ready_s": r.ready_s,
        "reason_code": r.reason,
        "reason": reason_name(r.reason),
        "required_m": r.required_m,
        "space_m": opt_finite(r.space_m),
        "holes_m": r.holes_m,
        "next_hole_s": opt_finite(r.next_hole_s),
        "dest_storage_m": opt_finite(r.dest_storage_m),
        "dest_occ_m": opt_finite(r.dest_occ_m),
        "green": r.green,
        "dest_road_busy": r.dest_road_busy,
        "dest_debt": r.dest_debt,
        "dest_deadline_s": opt_finite(r.dest_deadline_s),
    })
}

struct ChunkAcc {
    hasher: Sha256,
    count: u64,
    start_seq: u64,
    first_t: f64,
    last_t: f64,
    chunks: Vec<Value>,
}

impl ChunkAcc {
    fn new() -> Self {
        Self {
            hasher: Sha256::new(),
            count: 0,
            start_seq: 0,
            first_t: 0.,
            last_t: 0.,
            chunks: Vec::new(),
        }
    }
    fn push_bytes(&mut self, seq: u64, t: f64, bytes: &[u8]) {
        if self.count == 0 {
            self.start_seq = seq;
            self.first_t = t;
        }
        self.hasher.update(bytes);
        self.count += 1;
        self.last_t = t;
        if self.count == CHUNK_SIZE {
            self.flush();
        }
    }
    fn flush(&mut self) {
        if self.count == 0 {
            return;
        }
        let h = std::mem::replace(&mut self.hasher, Sha256::new());
        let idx = self.chunks.len() as u64;
        self.chunks.push(json!({
            "chunk": idx,
            "start_seq": self.start_seq,
            "end_seq": self.start_seq + self.count,
            "count": self.count,
            "first_t_s": self.first_t,
            "last_t_s": self.last_t,
            "sha256": hex_digest(h),
        }));
        self.count = 0;
    }
}

pub(super) struct Observer {
    path: PathBuf,
    window: Option<WindowSpec>,
    total_moves: u64,
    total_road_rejections: u64,
    total_source_rejections: u64,
    rejections_by_reason: [u64; 7],
    road_rejections_by_reason: [u64; 7],
    move_chunks: ChunkAcc,
    road_reject_chunks: ChunkAcc,
    first_moves: Vec<Value>,
    first_road_rejections: Vec<Value>,
    closure_onset_rejections: Vec<Value>,
    reopen_onset_rejections: Vec<Value>,
    window_moves: Vec<Value>,
    window_rejects: Vec<Value>,
}

impl Observer {
    pub(super) fn from_env() -> CoreResult<Option<Box<Self>>> {
        let Some(p) = std::env::var_os("METROFLOW_QIM_MOVE_TRACE") else {
            return Ok(None);
        };
        let path = PathBuf::from(p);
        let window_raw = match std::env::var("METROFLOW_QIM_TRACE_WINDOW") {
            Ok(s) if !s.trim().is_empty() => Some(s),
            Ok(_) | Err(std::env::VarError::NotPresent) => None,
            Err(_) => return Err(bad("invalid UTF-8 in METROFLOW_QIM_TRACE_WINDOW")),
        };
        Ok(Some(Box::new(Self::open(path, window_raw.as_deref())?)))
    }

    pub(super) fn open(path: PathBuf, window_raw: Option<&str>) -> CoreResult<Self> {
        if !path.is_absolute() || path.exists() || !path.parent().is_some_and(|d| d.is_dir()) {
            return Err(bad(
                "METROFLOW_QIM_MOVE_TRACE requires a fresh absolute path under an existing directory",
            ));
        }
        let window = match window_raw {
            Some(s) if !s.trim().is_empty() => Some(parse_window(s.trim())?),
            _ => None,
        };
        Ok(Self {
            path,
            window,
            total_moves: 0,
            total_road_rejections: 0,
            total_source_rejections: 0,
            rejections_by_reason: [0; 7],
            road_rejections_by_reason: [0; 7],
            move_chunks: ChunkAcc::new(),
            road_reject_chunks: ChunkAcc::new(),
            first_moves: Vec::new(),
            first_road_rejections: Vec::new(),
            closure_onset_rejections: Vec::new(),
            reopen_onset_rejections: Vec::new(),
            window_moves: Vec::new(),
            window_rejects: Vec::new(),
        })
    }

    pub(super) fn commit(
        &mut self,
        road: &V1Road,
        s: &QimRoadState,
        moves: &[QimEvent],
        rejections: &[QimRejectEvent],
    ) {
        let mut window_time_span: Option<(f64, f64)> = None;
        for e in moves {
            let seq = self.total_moves;
            self.total_moves += 1;
            let mut buf = [0u8; 40];
            buf[0..8].copy_from_slice(&seq.to_le_bytes());
            buf[8..12].copy_from_slice(&e.from.to_le_bytes());
            buf[12..16].copy_from_slice(&e.to.unwrap_or(u32::MAX).to_le_bytes());
            buf[16..20].copy_from_slice(&e.atom.id.to_le_bytes());
            buf[20..24].copy_from_slice(&e.atom.offset.to_le_bytes());
            buf[24..32].copy_from_slice(&e.start.to_bits().to_le_bytes());
            buf[32..40].copy_from_slice(&e.end.to_bits().to_le_bytes());
            self.move_chunks.push_bytes(seq, e.end, &buf);
            if self.first_moves.len() < SLICE_CAP {
                self.first_moves.push(move_json(seq, e, road, s));
            }
            if let Some(w) = self.window {
                if w.kind == WindowKind::Moves && seq >= w.start && seq < w.start + w.cap as u64 {
                    self.window_moves.push(move_json(seq, e, road, s));
                    window_time_span = Some(match window_time_span {
                        None => (e.end, e.end),
                        Some((a, b)) => (a.min(e.end), b.max(e.end)),
                    });
                }
            }
        }
        for r in rejections {
            let code = (r.reason as usize).min(6);
            self.rejections_by_reason[code] += 1;
            if r.from == u32::MAX {
                self.total_source_rejections += 1;
                continue;
            }
            self.road_rejections_by_reason[code] += 1;
            let seq = self.total_road_rejections;
            self.total_road_rejections += 1;
            let mut buf = [0u8; 45];
            buf[0..8].copy_from_slice(&seq.to_le_bytes());
            buf[8..16].copy_from_slice(&r.t.to_bits().to_le_bytes());
            buf[16..20].copy_from_slice(&r.from.to_le_bytes());
            buf[20..24].copy_from_slice(&r.to.to_le_bytes());
            buf[24..28].copy_from_slice(&r.vehicle.to_le_bytes());
            buf[28] = r.reason;
            buf[29..37].copy_from_slice(&r.space_m.to_bits().to_le_bytes());
            buf[37..45].copy_from_slice(&r.holes_m.to_bits().to_le_bytes());
            self.road_reject_chunks.push_bytes(seq, r.t, &buf);
            if self.first_road_rejections.len() < SLICE_CAP {
                self.first_road_rejections.push(reject_json(seq, r));
            }
            if r.t >= 25200. && self.closure_onset_rejections.len() < SLICE_CAP {
                self.closure_onset_rejections.push(reject_json(seq, r));
            }
            if r.t >= 36000. && self.reopen_onset_rejections.len() < SLICE_CAP {
                self.reopen_onset_rejections.push(reject_json(seq, r));
            }
            if let Some(w) = self.window {
                match w.kind {
                    WindowKind::Rejects => {
                        if seq >= w.start && seq < w.start + w.cap as u64 {
                            self.window_rejects.push(reject_json(seq, r));
                        }
                    }
                    WindowKind::Moves => {
                        if let Some((a, b)) = window_time_span {
                            if r.t >= a && r.t <= b && self.window_rejects.len() < w.cap {
                                self.window_rejects.push(reject_json(seq, r));
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn finish(&mut self, binding: &Value, report: &Value) -> CoreResult<()> {
        self.move_chunks.flush();
        self.road_reject_chunks.flush();
        let digests: Vec<Value> = report["state_digests"]
            .as_array()
            .map(|a| a.iter().map(|x| x["sha256"].clone()).collect())
            .unwrap_or_default();
        let reason_map = |arr: &[u64; 7]| {
            let mut m = serde_json::Map::new();
            m.insert("zero_send_closed_or_red".into(), json!(arr[1]));
            m.insert("fair_merge_contested".into(), json!(arr[2]));
            m.insert("receive_budget_exhausted".into(), json!(arr[3]));
            m.insert("storage_shortage".into(), json!(arr[4]));
            m.insert("causal_source_residual_zero".into(), json!(arr[5]));
            if arr[6] > 0 {
                m.insert("causal_cycle_clearance_hold".into(), json!(arr[6]));
            }
            Value::Object(m)
        };
        let doc = json!({
            "schema": "metroflow_qim_move_trace_v1",
            "binding": binding,
            "digests": digests,
            "chunk_size": CHUNK_SIZE,
            "slice_cap": SLICE_CAP,
            "max_window_cap": MAX_WINDOW_CAP,
            "total_moves": self.total_moves,
            "total_road_rejections": self.total_road_rejections,
            "total_source_rejections": self.total_source_rejections,
            "rejections_by_reason": reason_map(&self.rejections_by_reason),
            "road_rejections_by_reason": reason_map(&self.road_rejections_by_reason),
            "move_chunks": self.move_chunks.chunks,
            "road_reject_chunks": self.road_reject_chunks.chunks,
            "first_moves": self.first_moves,
            "first_road_rejections": self.first_road_rejections,
            "closure_onset_rejections": self.closure_onset_rejections,
            "reopen_onset_rejections": self.reopen_onset_rejections,
            "window_spec": self.window.map(|w| json!({
                "kind": if w.kind == WindowKind::Moves { "moves" } else { "rejects" },
                "start": w.start,
                "cap": w.cap,
            })),
            "window_moves": self.window_moves,
            "window_rejects": self.window_rejects,
        });
        let mut out = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&self.path)
            .map_err(|e| bad(e.to_string()))?;
        out.write_all(doc.to_string().as_bytes())
            .map_err(|e| bad(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_window_enforces_hard_bounds() {
        let w = parse_window("moves:1024:2048").unwrap();
        assert_eq!(w.kind, WindowKind::Moves);
        assert_eq!(w.start, 1024);
        assert_eq!(w.cap, 2048);
        let r = parse_window("rejects:0:4096").unwrap();
        assert_eq!(r.kind, WindowKind::Rejects);
        assert_eq!(r.cap, 4096);
        for bad_spec in [
            "",
            "moves:0:0",
            "moves:0:4097",
            "other:0:10",
            "moves:-1:10",
            "moves:0",
        ] {
            assert!(parse_window(bad_spec).is_err(), "accepted {bad_spec}");
        }
    }
}
