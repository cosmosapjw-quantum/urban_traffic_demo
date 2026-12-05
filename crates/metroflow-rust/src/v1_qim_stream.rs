//! Bounded, read-only streaming observer for the native QIM reporting grid.
//! No physical transition, cache or checkpoint format is defined here.
use super::{bad, sha256_hex, ticks_to, CoreResult, QimEngine, QimLaw, QimRunConfig};
use serde::{ser::SerializeSeq, Serialize, Serializer};
use serde_json::{json, Value};
use std::{collections::BTreeSet, io::Write, path::Path};

const MAX_COUNT: u64 = (1 << 53) - 1;
const MAX_LINKS: usize = 20_000;
const MAX_FRAMES: u64 = 288;
pub(super) type Row = [u64; 4];

fn digits(n: u64) -> usize {
    if n == 0 {
        1
    } else {
        n.ilog10() as usize + 1
    }
}
fn row_len(r: &Row) -> usize {
    5 + r.iter().copied().map(digits).sum::<usize>()
}
fn cost(prev: Option<&[Row]>, rows: &[Row], changed: &mut Vec<usize>) -> (usize, Option<usize>) {
    changed.clear();
    let mut dense = 2 + rows.len().saturating_sub(1);
    let mut delta = 2;
    for (i, r) in rows.iter().enumerate() {
        let n = row_len(r);
        dense += n;
        if prev.is_some_and(|p| p[i] != *r) {
            if !changed.is_empty() {
                delta += 1;
            }
            delta += 3 + digits(i as u64) + n;
            changed.push(i);
        }
    }
    (dense, prev.map(|_| delta))
}
struct Delta<'a> {
    rows: &'a [Row],
    indices: &'a [usize],
}
impl Serialize for Delta<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(self.indices.len()))?;
        for &i in self.indices {
            seq.serialize_element(&(i, self.rows[i]))?;
        }
        seq.end()
    }
}
#[derive(Serialize)]
#[serde(untagged)]
enum Payload<'a> {
    Dense(&'a [Row]),
    Delta(Delta<'a>),
}
#[derive(Serialize)]
struct Frame<'a> {
    kind: &'static str,
    seq: u64,
    time_s: f64,
    encoding: &'static str,
    total_atoms: u64,
    total_pending: u64,
    max_atoms: u64,
    nonempty_links: usize,
    changed_count: usize,
    dense_payload_bytes: usize,
    delta_payload_bytes: Option<usize>,
    rows: Payload<'a>,
}
fn send(writer: &mut dyn Write, record: &impl Serialize) -> CoreResult<()> {
    serde_json::to_writer(&mut *writer, record)
        .map_err(|e| bad(format!("stream serialization/write: {e}")))?;
    writer
        .write_all(b"\n")
        .and_then(|_| writer.flush())
        .map_err(|e| bad(format!("stream write/flush: {e}")))
}
fn count(x: f64) -> CoreResult<u64> {
    if !x.is_finite() || x < 0. || x > MAX_COUNT as f64 || x.fract() != 0. {
        return Err(bad(
            "stream counter outside exact nonnegative integer domain",
        ));
    }
    Ok(x as u64)
}
pub(super) struct StreamObserver<'a> {
    writer: &'a mut dyn Write,
    checkpoint: Option<&'a str>,
    manifest_sha: String,
    static_id: String,
    city_id: String,
    link_hash: String,
    dt: f64,
    end_s: f64,
    interval_s: f64,
    end_tick: u64,
    interval_tick: u64,
    next: Option<u64>,
    expected: u64,
    frames: u64,
    n: usize,
    previous: Vec<Row>,
    current: Vec<Row>,
    changed: Vec<usize>,
    dense_bytes: u64,
    selected_bytes: u64,
    delta_frames: u64,
    observe_s: f64,
}
impl<'a> StreamObserver<'a> {
    pub(super) fn new(
        manifest: &Value,
        end_s: f64,
        interval_s: f64,
        manifest_sha: &str,
        writer: &'a mut dyn Write,
        checkpoint: Option<&'a str>,
    ) -> CoreResult<Self> {
        let dt = manifest["static"]["step_s"]
            .as_f64()
            .ok_or_else(|| bad("stream missing manifest step_s"))?;
        // Restrict this lane to integer seconds: every admitted grid point is exact in f64.
        if !dt.is_finite()
            || dt <= 0.
            || dt.fract() != 0.
            || dt > 86400.
            || !end_s.is_finite()
            || end_s <= 0.
            || end_s > 86400.
            || end_s.fract() != 0.
            || !interval_s.is_finite()
            || interval_s <= 0.
            || interval_s > 86400.
            || interval_s.fract() != 0.
        {
            return Err(bad(
                "stream requires positive integer-second grid and horizon <= 86400",
            ));
        }
        let end_tick = ticks_to(0., end_s, dt)?;
        let interval_tick = ticks_to(0., interval_s, dt)?;
        if end_tick == 0 || interval_tick == 0 {
            return Err(bad(
                "stream interval/horizon must contain at least one tick",
            ));
        }
        let expected = end_tick.div_ceil(interval_tick);
        if expected > MAX_FRAMES {
            return Err(bad("stream exceeds 288 frame limit"));
        }
        let ids = manifest["static"]["link_ids"]
            .as_array()
            .ok_or_else(|| bad("stream missing ordered link ids"))?;
        let n = ids.len();
        if n == 0 || n > MAX_LINKS {
            return Err(bad("stream link count outside 1..=20000"));
        }
        let mut unique = BTreeSet::new();
        for id in ids {
            let id = id
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| bad("stream invalid link id"))?;
            if !unique.insert(id) {
                return Err(bad("stream duplicate link id"));
            }
        }
        let link_hash = sha256_hex(&serde_json::to_vec(ids).map_err(|e| bad(e.to_string()))?);
        let hex = |s: &str| {
            s.len() == 64
                && s.bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        };
        if !hex(manifest_sha) {
            return Err(bad("stream manifest SHA-256 must be lowercase hexadecimal"));
        }
        let static_id = manifest["static"]["identity"]
            .as_str()
            .filter(|s| hex(s))
            .ok_or_else(|| bad("stream invalid static identity"))?
            .to_owned();
        let city_id = manifest["calendar"]["city_identity"]
            .as_str()
            .filter(|s| hex(s))
            .ok_or_else(|| bad("stream invalid city identity"))?
            .to_owned();
        if manifest["static"]["city_identity"] != city_id {
            return Err(bad("stream city binding differs"));
        }
        Ok(Self {
            writer,
            checkpoint,
            manifest_sha: manifest_sha.into(),
            static_id,
            city_id,
            link_hash,
            dt,
            end_s,
            interval_s,
            end_tick,
            interval_tick,
            next: Some(interval_tick.min(end_tick)),
            expected,
            frames: 0,
            n,
            previous: Vec::with_capacity(n),
            current: Vec::with_capacity(n),
            changed: Vec::with_capacity(n),
            dense_bytes: 0,
            selected_bytes: 0,
            delta_frames: 0,
            observe_s: 0.,
        })
    }
    pub(super) fn header(&mut self, q: &QimEngine<'_>, cfg: &QimRunConfig) -> CoreResult<()> {
        if cfg.law != QimLaw::KinematicWave
            || cfg.replica != 1
            || !cfg.clock_anchors
            || cfg.routing.is_some()
            || cfg.mm.is_none()
            || q.dt != self.dt
            || q.road_state.cells.len() != self.n
        {
            return Err(bad("stream requires fresh unit-replica anchors KW, fixed routing, multimodal and matched registry"));
        }
        send(
            self.writer,
            &json!({"kind":"header","schema":"metroflow_qim_stream_v1","manifest_sha256":self.manifest_sha,
            "manifest_static_identity":self.static_id,"city_identity":self.city_id,"link_ids_sha256":self.link_hash,
            "model_identity":cfg.identity(),"run_spec":cfg.canonical(),"step_s":self.dt,"end_s":self.end_s,
            "interval_s":self.interval_s,"link_count":self.n,"expected_frames":self.expected,
            "row_fields":["atoms_on_road","pending_atoms","entered_atoms","exited_atoms"],
            "scope":"recorded committed endpoints; no interpolation, speed inference or live interventions"}),
        )
    }
    pub(super) fn advance_to(
        &mut self,
        q: &mut QimEngine<'_>,
        target: f64,
        wall: &mut f64,
    ) -> CoreResult<()> {
        let target_tick = ticks_to(0., target, self.dt)?;
        while let Some(tick) = self.next {
            if tick > target_tick {
                break;
            }
            q.advance(tick as f64 * self.dt, wall)?;
            self.frame(q)?;
            self.next = if tick == self.end_tick {
                None
            } else {
                Some((tick + self.interval_tick).min(self.end_tick))
            };
        }
        q.advance(target, wall)
    }
    fn frame(&mut self, q: &QimEngine<'_>) -> CoreResult<()> {
        let started = std::time::Instant::now();
        self.current.clear();
        let (mut total, mut pending, mut maximum, mut nonempty) = (0u64, 0u64, 0u64, 0usize);
        for (i, c) in q.road_state.cells.iter().enumerate() {
            let m = c.queue.len() as u64;
            let p = c.pending.len() as u64;
            let e = count(c.counters[0])?;
            let x = count(c.counters[1])?;
            if m > MAX_COUNT || p > MAX_COUNT || e.checked_sub(x) != Some(m) {
                return Err(bad(format!("stream local conservation at link {i}")));
            }
            if self.frames > 0 && (e < self.previous[i][2] || x < self.previous[i][3]) {
                return Err(bad("stream cumulative counter decreased"));
            }
            total = total
                .checked_add(m)
                .filter(|v| *v <= MAX_COUNT)
                .ok_or_else(|| bad("stream atom sum overflow"))?;
            pending = pending
                .checked_add(p)
                .filter(|v| *v <= MAX_COUNT)
                .ok_or_else(|| bad("stream pending sum overflow"))?;
            maximum = maximum.max(m);
            nonempty += usize::from(m > 0);
            self.current.push([m, p, e, x]);
        }
        let tick = q
            .series
            .last()
            .ok_or_else(|| bad("stream missing last tick"))?;
        if self.current.len() != self.n
            || tick[0] != q.road_state.t
            || count(tick[1])? != total
            || count(tick[2])? != pending
        {
            return Err(bad("stream spatial and tick stock mismatch"));
        }
        let (dense, delta) = cost(
            (self.frames > 0).then_some(self.previous.as_slice()),
            &self.current,
            &mut self.changed,
        );
        let use_delta = delta.is_some_and(|d| d < dense);
        let rows = if use_delta {
            Payload::Delta(Delta {
                rows: &self.current,
                indices: &self.changed,
            })
        } else {
            Payload::Dense(&self.current)
        };
        let f = Frame {
            kind: "frame",
            seq: self.frames,
            time_s: q.road_state.t,
            encoding: if use_delta { "delta" } else { "dense" },
            total_atoms: total,
            total_pending: pending,
            max_atoms: maximum,
            nonempty_links: nonempty,
            changed_count: if self.frames == 0 {
                self.n
            } else {
                self.changed.len()
            },
            dense_payload_bytes: dense,
            delta_payload_bytes: delta,
            rows,
        };
        send(self.writer, &f)?;
        self.dense_bytes += dense as u64;
        self.selected_bytes += if use_delta { delta.unwrap() } else { dense } as u64;
        self.delta_frames += u64::from(use_delta);
        self.frames += 1;
        std::mem::swap(&mut self.previous, &mut self.current);
        self.observe_s += started.elapsed().as_secs_f64();
        Ok(())
    }
    pub(super) fn finish(
        &mut self,
        report: &mut Value,
        bytes: &[u8],
        state_sha: &str,
    ) -> CoreResult<()> {
        if self.frames != self.expected || self.next.is_some() {
            return Err(bad("incomplete stream schedule"));
        }
        if let Some(path) = self.checkpoint {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(Path::new(path))
                .map_err(|e| bad(e.to_string()))?;
            f.write_all(bytes)
                .and_then(|_| f.sync_all())
                .map_err(|e| bad(e.to_string()))?;
            report["stream_checkpoint"] =
                json!({"sha256":state_sha,"state_bytes":bytes.len(),"time_s":self.end_s});
        }
        report["stream"] = json!({"schema":"metroflow_qim_stream_v1","frames":self.frames,"delta_frames":self.delta_frames,
            "dense_payload_bytes":self.dense_bytes,"selected_payload_bytes":self.selected_bytes,"observer_wall_s":self.observe_s,
            "row_capacity_bytes":(self.previous.capacity()+self.current.capacity())*std::mem::size_of::<Row>(),
            "changed_index_capacity_bytes":self.changed.capacity()*std::mem::size_of::<usize>(),
            "pending_application_frame_queue":0,"link_count":self.n,"link_ids_sha256":self.link_hash,"interval_s":self.interval_s});
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_cost_and_boundaries() {
        let vals = [0, 1, 9, 10, 99, 100, 999, 1000, MAX_COUNT];
        let mut changed = Vec::new();
        for &a in &vals {
            for &b in &vals {
                for &c in &vals {
                    let rows = [[a, b, c, 0], [b, c, 0, a], [c, 0, a, b]];
                    let prev = [[0; 4]; 3];
                    let (d, s) = cost(Some(&prev), &rows, &mut changed);
                    assert_eq!(d, serde_json::to_vec(&rows).unwrap().len());
                    assert_eq!(
                        s.unwrap(),
                        serde_json::to_vec(&Delta {
                            rows: &rows,
                            indices: &changed
                        })
                        .unwrap()
                        .len()
                    );
                    assert_eq!(
                        changed,
                        rows.iter()
                            .enumerate()
                            .filter(|(_, r)| **r != [0; 4])
                            .map(|(i, _)| i)
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
        let rows = [[0; 4]; 2];
        let (_, s) = cost(Some(&rows), &rows, &mut changed);
        assert_eq!(s, Some(2));
        assert!(changed.is_empty());
        assert_eq!(cost(None, &[], &mut changed), (2, None));
        assert!(count(-1.).is_err() && count(1.5).is_err() && count(f64::NAN).is_err());
    }
    #[test]
    fn failed_writer_never_acknowledges_frame() {
        struct Fail;
        impl Write for Fail {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        assert!(send(&mut Fail, &json!({"kind":"frame"})).is_err());
    }
}
