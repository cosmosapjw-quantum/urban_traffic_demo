//! Read-only, hash-bound spatial projection of actually recorded QIM checkpoints.
//! No traffic evolution, inferred velocity, or reconstruction of unobserved times.
use crate::{qim_replay::read_selected, require, sha, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    path::Path,
};

const SAFE: u64 = (1u64 << 53) - 1;
const REPORT_FIELDS: &[&str] = &[
    "schema",
    "manifest_sha256",
    "original_identity",
    "executable_sha256",
    "model_identity",
    "run_spec",
    "replica_scale",
    "time_s",
    "step_s",
    "state_digests",
    "series_per_minute",
];
fn text<'a>(v: &'a Value, name: &str) -> Result<&'a str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing {name}"))
}
fn digest(v: &Value, name: &str) -> Result<String> {
    let s = text(v, name)?;
    require(
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        name,
    )?;
    Ok(s.to_owned())
}
fn finite(v: &Value, name: &str) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("invalid {name}"))
}
fn count(v: &Value, name: &str) -> Result<u64> {
    if let Some(n) = v.as_u64() {
        require(n <= SAFE, name)?;
        return Ok(n);
    }
    let x = finite(v, name)?;
    require(x >= 0. && x <= SAFE as f64 && x.fract() == 0., name)?;
    Ok(x as u64)
}
fn list<'a>(v: &'a Value, name: &str) -> Result<&'a Vec<Value>> {
    v.as_array().ok_or_else(|| format!("invalid array: {name}"))
}
fn decode<T: serde::de::DeserializeOwned>(v: Value, name: &str) -> Result<T> {
    serde_json::from_value(v).map_err(|e| format!("{name}: {e}"))
}
fn seal(v: &mut Value, key: &str) -> Result<String> {
    let old = digest(&v[key], key)?;
    v[key] = json!("");
    let new = sha(&serde_json::to_vec(v).map_err(|e| e.to_string())?);
    v[key] = json!(old);
    require(old == new, &format!("{key} canonical SHA mismatch"))?;
    Ok(old)
}
#[derive(Deserialize)]
struct Node {
    id: String,
    xyz: [f64; 3],
}
#[derive(Deserialize)]
struct SectionInput {
    id: String,
    start: String,
    end: String,
    length_m: f64,
    points: Vec<[f64; 3]>,
    forward_lanes: u32,
    backward_lanes: u32,
    facility: String,
    hierarchy: String,
}
#[derive(Serialize)]
struct Section {
    id: String,
    start: String,
    end: String,
    length_m: f64,
    points_xy: String,
    facility: String,
    hierarchy: String,
}
#[derive(Serialize)]
struct Link {
    id: String,
    section: usize,
    direction: u8,
    tail: String,
    head: String,
    length_m: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct Row(u64, u64, u64, u64, f64);
#[derive(Serialize)]
#[serde(tag = "encoding", content = "rows", rename_all = "snake_case")]
enum Rows {
    Dense(Vec<Row>),
    Delta(Vec<(usize, Row)>),
}
#[derive(Serialize)]
struct Frame {
    time_s: f64,
    state_sha256: String,
    total_atoms: u64,
    total_pending: u64,
    max_atoms: u64,
    nonempty_links: usize,
    changed_count: usize,
    dense_payload_bytes: usize,
    delta_payload_bytes: Option<usize>,
    #[serde(flatten)]
    rows: Rows,
}
#[derive(Default)]
struct Counter(usize);
impl Write for Counter {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0 = self
            .0
            .checked_add(b.len())
            .ok_or(io::Error::other("size overflow"))?;
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn encoded_len<T: Serialize>(v: &T) -> Result<usize> {
    let mut c = Counter::default();
    serde_json::to_writer(&mut c, v).map_err(|e| e.to_string())?;
    Ok(c.0)
}
fn changes(prev: &[Row], now: &[Row], parallel: bool) -> Vec<(usize, Row)> {
    if parallel {
        // Indexed map preserves original registry order, including absent records.
        prev.par_iter()
            .zip(now.par_iter())
            .enumerate()
            .map(|(i, (a, b))| (a != b).then_some((i, *b)))
            .collect::<Vec<_>>()
            .into_iter()
            .flatten()
            .collect()
    } else {
        prev.iter()
            .zip(now)
            .enumerate()
            .filter_map(|(i, (a, b))| (a != b).then_some((i, *b)))
            .collect()
    }
}
fn topology(city: &mut Value, st: &Value) -> Result<(Vec<Section>, Vec<Link>, [f64; 4])> {
    let nodes: Vec<Node> = decode(city["roadmap"]["nodes"].take(), "nodes")?;
    let inputs: Vec<SectionInput> = decode(city["roadmap"]["sections"].take(), "sections")?;
    require(!nodes.is_empty() && !inputs.is_empty(), "empty topology")?;
    let mut node_map = BTreeMap::new();
    for n in nodes {
        require(
            !n.id.is_empty() && n.xyz.iter().all(|x| x.is_finite()),
            "invalid node",
        )?;
        require(node_map.insert(n.id, n.xyz).is_none(), "duplicate node")?;
    }
    let mut sections = Vec::with_capacity(inputs.len());
    let mut expected = BTreeMap::<String, (usize, u8, String, String, f64)>::new();
    let mut section_ids = BTreeSet::new();
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for (j, s) in inputs.into_iter().enumerate() {
        require(
            !s.id.is_empty() && section_ids.insert(s.id.clone()),
            "duplicate or empty section",
        )?;
        require(
            s.start != s.end
                && s.points.len() >= 2
                && s.length_m.is_finite()
                && s.length_m > 0.
                && (s.forward_lanes > 0 || s.backward_lanes > 0),
            "invalid section",
        )?;
        require(
            s.points.first() == node_map.get(&s.start) && s.points.last() == node_map.get(&s.end),
            "section endpoint mismatch",
        )?;
        let mut points = String::new();
        for p in s.points {
            require(p.iter().all(|x| x.is_finite()), "invalid point")?;
            let (x, y) = (p[0], -p[1]);
            bounds[0] = bounds[0].min(x);
            bounds[1] = bounds[1].min(y);
            bounds[2] = bounds[2].max(x);
            bounds[3] = bounds[3].max(y);
            if !points.is_empty() {
                points.push(' ');
            }
            use std::fmt::Write as _;
            write!(&mut points, "{x},{y}").map_err(|e| e.to_string())?;
        }
        for (dir, lanes, tail, head) in [
            (0, s.forward_lanes, &s.start, &s.end),
            (1, s.backward_lanes, &s.end, &s.start),
        ] {
            if lanes > 0 {
                let id = format!("{}|{}", s.id, dir);
                require(
                    expected
                        .insert(id, (j, dir, tail.clone(), head.clone(), s.length_m))
                        .is_none(),
                    "duplicate directed link",
                )?;
            }
        }
        sections.push(Section {
            id: s.id,
            start: s.start,
            end: s.end,
            length_m: s.length_m,
            points_xy: points,
            facility: s.facility,
            hierarchy: s.hierarchy,
        });
    }
    let w = bounds[2] - bounds[0];
    let h = bounds[3] - bounds[1];
    require(
        w.is_finite() && h.is_finite() && (w > 0. || h > 0.),
        "degenerate view bounds",
    )?;
    let pad = 0.02 * w.max(h);
    let vb = [bounds[0] - pad, bounds[1] - pad, w + 2. * pad, h + 2. * pad];
    require(
        vb.iter().all(|x| x.is_finite()) && vb[2] > 0. && vb[3] > 0.,
        "invalid view box",
    )?;
    let ids = list(&st["link_ids"], "link_ids")?;
    let groups = list(&st["groups"], "groups")?;
    let arcs = list(&st["route_arcs"], "route_arcs")?;
    require(
        ids.len() == groups.len() && ids.len() == arcs.len() && ids.len() == expected.len(),
        "link registry cardinality mismatch",
    )?;
    let mut arc_map = BTreeMap::new();
    for a in arcs {
        let row = list(a, "route arc")?;
        require(row.len() == 3, "route arc shape")?;
        require(
            arc_map
                .insert(
                    text(&row[0], "arc id")?,
                    (text(&row[1], "tail")?, text(&row[2], "head")?),
                )
                .is_none(),
            "duplicate arc",
        )?;
    }
    let mut links = Vec::with_capacity(ids.len());
    for (i, id) in ids.iter().enumerate() {
        let id = text(id, "link id")?;
        let (section, direction, tail, head, length) = expected
            .remove(id)
            .ok_or_else(|| format!("unknown/duplicate link {id}"))?;
        require(
            arc_map.remove(id) == Some((tail.as_str(), head.as_str())),
            "directed arc endpoint mismatch",
        )?;
        let g = list(&groups[i], "group")?;
        require(
            g.len() == 6 && finite(&g[0], "length")? == length,
            "group length mismatch",
        )?;
        links.push(Link {
            id: id.into(),
            section,
            direction,
            tail,
            head,
            length_m: length,
        });
    }
    require(
        expected.is_empty() && arc_map.is_empty(),
        "incomplete link registry",
    )?;
    Ok((sections, links, vb))
}
fn extract(receipt: &Value, n: usize) -> Result<(Vec<Frame>, Vec<f64>)> {
    extract_with(receipt, n, false)
}
fn extract_with(receipt: &Value, n: usize, parallel: bool) -> Result<(Vec<Frame>, Vec<f64>)> {
    let horizon = finite(&receipt["time_s"], "time_s")?;
    let dt = finite(&receipt["step_s"], "step_s")?;
    require(
        horizon > 0. && horizon <= 86400. && dt > 0.,
        "invalid physical clock",
    )?;
    let mut minutes = BTreeMap::new();
    for row in list(&receipt["series_per_minute"], "minute series")? {
        let a = list(row, "minute row")?;
        require(a.len() == 7, "minute row shape")?;
        let t = count(&a[0], "minute time")?;
        require(
            t > 0 && t % 60 == 0 && t as f64 <= horizon,
            "invalid minute time",
        )?;
        require(
            minutes
                .insert(
                    t,
                    (
                        count(&a[1], "minute atoms")?,
                        count(&a[2], "minute pending")?,
                    ),
                )
                .is_none(),
            "duplicate minute time",
        )?;
    }
    let mut previous: Option<Vec<Row>> = None;
    let mut t0 = 0.;
    let mut frames = Vec::new();
    let mut absent = Vec::new();
    let digests = list(&receipt["state_digests"], "digests")?;
    require(
        !digests.is_empty() && digests.len() <= 288,
        "digest count outside bounded spatial scope",
    )?;
    for f in digests {
        let t = finite(&f["time_s"], "digest time")?;
        require(
            t > t0 && t <= horizon && (t / dt - (t / dt).round()).abs() <= 1e-8,
            "invalid or unordered digest time",
        )?;
        t0 = t;
        let state_sha256 = digest(&f["sha256"], "state sha256")?;
        let Some(cells) = f.get("cells") else {
            absent.push(t);
            continue;
        };
        let cols = ["mass", "pending", "entered", "exited", "speed"];
        let a: Vec<_> = cols
            .iter()
            .map(|k| list(&cells[*k], k))
            .collect::<Result<_>>()?;
        require(
            a.iter().all(|v| v.len() == n),
            "cell arrays do not match link count",
        )?;
        let mut rows = Vec::with_capacity(n);
        let (mut total_atoms, mut total_pending, mut max_atoms, mut nonempty_links) =
            (0u64, 0u64, 0u64, 0usize);
        for i in 0..n {
            let m = count(&a[0][i], "atom stock")?;
            let p = count(&a[1][i], "pending stock")?;
            let e = count(&a[2][i], "entered")?;
            let o = count(&a[3][i], "exited")?;
            let v = finite(&a[4][i], "internal speed field")?;
            require(
                v >= 0. && e.checked_sub(o) == Some(m),
                &format!("local conservation failure at {i}"),
            )?;
            let row = Row(m, p, e, o, if v == 0. { 0. } else { v });
            if let Some(prev) = &previous {
                require(
                    e >= prev[i].2 && o >= prev[i].3,
                    "cumulative count decreased",
                )?;
            }
            total_atoms = total_atoms.checked_add(m).ok_or("atom total overflow")?;
            total_pending = total_pending
                .checked_add(p)
                .ok_or("pending total overflow")?;
            max_atoms = max_atoms.max(m);
            nonempty_links += usize::from(m > 0);
            rows.push(row);
        }
        require(
            total_atoms <= SAFE && total_pending <= SAFE,
            "unsafe display total",
        )?;
        if t.fract() == 0. && (t as u64) % 60 == 0 {
            require(
                minutes.get(&(t as u64)) == Some(&(total_atoms, total_pending)),
                "minute/spatial stock mismatch",
            )?;
        }
        let dense_payload_bytes = encoded_len(&rows)?;
        let (mut changed_count, mut delta_payload_bytes) = (n, None);
        let mut sparse = None;
        if let Some(prev) = &previous {
            let delta = changes(prev, &rows, parallel);
            changed_count = delta.len();
            let size = encoded_len(&delta)?;
            delta_payload_bytes = Some(size);
            if size < dense_payload_bytes {
                sparse = Some(delta);
            }
        }
        let payload = match sparse {
            Some(d) => Rows::Delta(d),
            None => Rows::Dense(rows.clone()),
        };
        frames.push(Frame {
            time_s: t,
            state_sha256,
            total_atoms,
            total_pending,
            max_atoms,
            nonempty_links,
            changed_count,
            dense_payload_bytes,
            delta_payload_bytes,
            rows: payload,
        });
        previous = Some(rows);
    }
    require(t0 == horizon, "missing terminal digest")?;
    require(!frames.is_empty(), "no observed spatial frames")?;
    Ok((frames, absent))
}
pub fn command(args: &[String]) -> Result<Value> {
    require(args.len()==6||(args.len()==7&&args[6]=="--parallel"),
        "usage: metroflow qim-spatial CITY CITY_SHA MANIFEST MANIFEST_SHA RECEIPT RECEIPT_SHA [--parallel]")?;
    let parallel = args.len() == 7;
    let mut city = Value::Object(read_selected(Path::new(&args[0]), &args[1], None)?);
    require(
        city["schema"] == "metroflow_city_v1"
            && city["identity_scheme"] == "metroflow_native_city_v1",
        "native city schema",
    )?;
    let city_id = seal(&mut city, "identity")?;
    let mut m = Value::Object(read_selected(Path::new(&args[2]), &args[3], None)?);
    require(
        m["schema"] == "metroflow_native_declaration_v1"
            && m["static"]["schema"] == "native_calendar_static_v1",
        "native manifest schema",
    )?;
    let schedule = seal(&mut m["calendar"], "schedule_identity")?;
    let static_id = seal(&mut m["static"], "identity")?;
    require(
        m["static"]["city_identity"] == city_id
            && m["calendar"]["city_identity"] == city_id
            && m["static"]["schedule_identity"] == schedule,
        "city/schedule binding mismatch",
    )?;
    let r = Value::Object(read_selected(
        Path::new(&args[4]),
        &args[5],
        Some(REPORT_FIELDS),
    )?);
    require(
        r["schema"] == "metroflow_qim_receipt_v1" && r["manifest_sha256"] == args[3],
        "receipt manifest binding mismatch",
    )?;
    let identity = text(&r["original_identity"], "original_identity")?;
    require(
        identity.split(':').nth(0) == Some("native-whole-v1")
            && identity.split(':').nth(1) == Some(static_id.as_str()),
        "receipt static binding mismatch",
    )?;
    let spec = text(&r["run_spec"], "run_spec")?;
    require(
        count(&r["replica_scale"], "replica_scale")? == 1
            && spec.starts_with("kinematic-wave;")
            && spec
                .split(';')
                .filter(|s| s.starts_with("replica="))
                .collect::<Vec<_>>()
                == ["replica=1"],
        "requires fresh unit-replica kinematic-wave QIM",
    )?;
    require(
        finite(&r["step_s"], "receipt step")? == finite(&m["static"]["step_s"], "manifest step")?,
        "step binding mismatch",
    )?;
    digest(&r["executable_sha256"], "producer sha")?;
    text(&r["model_identity"], "model identity")?;
    let (sections, links, view_box) = topology(&mut city, &m["static"])?;
    let n = links.len();
    let (frames, absent) = if parallel {
        extract_with(&r, n, true)?
    } else {
        extract(&r, n)?
    };
    Ok(json!({"schema":"metroflow_qim_spatial_v1",
        "scope":"actual recorded directed link samples; XY synthetic city; no interpolation or acceptance verdict",
        "city_sha256":args[1],"manifest_sha256":args[3],"source_sha256":args[5],
        "city_identity":city_id,"manifest_static_identity":static_id,"schedule_identity":schedule,
        "model_identity":r["model_identity"],"run_spec":r["run_spec"],"producer_sha256":r["executable_sha256"],
        "time_s":r["time_s"],"step_s":r["step_s"],"replica_scale":1,"link_count":n,
        "row_fields":["atoms_on_road","pending_atoms","entered_atom_count","exited_atom_count","internal_speed_field_not_observed_velocity"],
        "view_box":view_box,"sections":sections,"links":links,"frames":frames,"unobserved_digest_times_s":absent
    }))
}
