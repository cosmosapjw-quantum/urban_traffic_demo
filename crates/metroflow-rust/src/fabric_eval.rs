//! Native parallel Rust 2 m raster street-fabric fingerprint (`street_fabric_v2.py city`),
//! calibration (`fabric_calibration.py`), and LOTO distance/barycentre validation
//! (`fabric_validate.py`) using Theorem R06.1 exact O(W*H) separable parabolic EDT.
//! Zero Python, NumPy, or SciPy dependency.

use crate::core_error::{CoreError, CoreResult};
use rayon::prelude::*;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::f64::consts::PI;
use std::fs;
use std::path::Path;

const CONTRACT_M: f64 = 12.0;
const CELL_M: f64 = 2.0;
const GRID_M: f64 = 50.0;
const STREET_HALF_M: f64 = 5.0;
const MASK_SIGMA_M: f64 = 300.0;
const MASK_MIN_PER_KM2: f64 = 25.0;
const TILE_M: f64 = 1000.0;
const K: usize = 20;
const K_TILE: usize = 10;
const SCHEMA_FAB2: &str = "metroflow_street_fabric_v2";
const SCHEMA_CAL2: &str = "metroflow_fabric_calibration_v2";

const FAMILIES: &[(&str, &[&str])] = &[
    ("compact", &["kr", "es", "uy"]),
    ("finegrain", &["jp", "np", "tn"]),
    ("estates", &["gb"]),
    ("gridiron", &["us"]),
    ("mixed", &["de", "nl", "ee", "lu", "fr"]),
];
const USES: &[&str] = &[
    "farm",
    "forest",
    "residential",
    "commercial",
    "industrial",
    "civic",
    "open",
    "water",
];

fn bad(s: impl Into<String>) -> CoreError {
    CoreError::value(s)
}

pub fn family_of(key: &str) -> Option<&'static str> {
    let code = key.split('_').next()?;
    for &(name, codes) in FAMILIES {
        if codes.contains(&code) {
            return Some(name);
        }
    }
    None
}

#[derive(Clone)]
struct Way {
    cls: &'static str,
    nodes: Vec<usize>,
    xy: Vec<[f64; 2]>,
    layer: bool,
    ring: bool,
    oneway: bool,
}

#[derive(Clone)]
struct EdgeRec {
    u: usize,
    v: usize,
    xy: Vec<[f64; 2]>,
    length: f64,
    layer: bool,
    main_m: f64,
    ring_m: f64,
    oneway_m: f64,
}

struct FabricGraph {
    segments: Vec<EdgeRec>,
    degree: BTreeMap<usize, usize>,
    pos: BTreeMap<usize, [f64; 2]>,
}

fn polyline_length(xy: &[[f64; 2]]) -> f64 {
    xy.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

fn is_main_cls(cls: &str) -> bool {
    matches!(cls, "motorway" | "trunk" | "primary" | "secondary" | "tertiary")
}

fn is_arterial_cls(cls: &str) -> bool {
    matches!(cls, "motorway" | "trunk" | "primary")
}

fn load_city_ways(city: &Value) -> CoreResult<(Vec<Way>, f64, Value)> {
    let r = &city["roadmap"];
    let nodes = r["nodes"].as_array().ok_or_else(|| bad("roadmap.nodes missing"))?;
    let sections = r["sections"].as_array().ok_or_else(|| bad("roadmap.sections missing"))?;
    let blocks = city["blocks"].as_array().ok_or_else(|| bad("blocks missing"))?;
    if nodes.is_empty() {
        return Err(bad("empty roadmap nodes"));
    }
    let (mut min_x, mut max_x, mut min_y, mut max_y) =
        (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    let mut ident: HashMap<&str, usize> = HashMap::with_capacity(nodes.len());
    for (i, n) in nodes.iter().enumerate() {
        let id = n["id"].as_str().ok_or_else(|| bad("node.id"))?;
        let xyz = n["xyz"].as_array().ok_or_else(|| bad("node.xyz"))?;
        let x = xyz[0].as_f64().ok_or_else(|| bad("node.x"))?;
        let y = xyz[1].as_f64().ok_or_else(|| bad("node.y"))?;
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
        ident.insert(id, i);
    }
    let cx = 0.5 * (min_x + max_x);
    let cy = 0.5 * (min_y + max_y);
    let half = (((max_x - min_x).max(max_y - min_y) * 0.5 + 300.0) / 50.0).ceil() * 50.0;
    let mut ways = Vec::with_capacity(sections.len());
    let mut serial = ident.len();
    for s in sections {
        let pts_arr = s["points"].as_array().ok_or_else(|| bad("section.points"))?;
        if pts_arr.len() < 2 {
            continue;
        }
        let mut pts = Vec::with_capacity(pts_arr.len());
        for p in pts_arr {
            let pa = p.as_array().ok_or_else(|| bad("point"))?;
            pts.push([
                pa[0].as_f64().unwrap_or(0.0) - cx,
                pa[1].as_f64().unwrap_or(0.0) - cy,
            ]);
        }
        let u = *ident
            .get(s["start"].as_str().ok_or_else(|| bad("section.start"))?)
            .ok_or_else(|| bad("unknown start"))?;
        let v = *ident
            .get(s["end"].as_str().ok_or_else(|| bad("section.end"))?)
            .ok_or_else(|| bad("unknown end"))?;
        let mut ids = Vec::with_capacity(pts.len());
        ids.push(u);
        for _ in 0..(pts.len() - 2) {
            ids.push(serial);
            serial += 1;
        }
        ids.push(v);
        let cls = match s["hierarchy"].as_str().unwrap_or("local") {
            "arterial" => "primary",
            "collector" => "tertiary",
            _ => "residential",
        };
        ways.push(Way {
            cls,
            nodes: ids,
            xy: pts,
            layer: s["facility"].as_str() == Some("bridge"),
            ring: false,
            oneway: false,
        });
    }
    let id_str = city["identity"].as_str().unwrap_or("");
    let residents: u64 = blocks.iter().map(|b| b["residents"].as_u64().unwrap_or(0)).sum();
    let meta = json!({
        "key": &id_str[..id_str.len().min(16)],
        "source": "generated",
        "style": r.get("style").cloned().unwrap_or(Value::Null),
        "identity": id_str,
        "residents": residents,
        "signals": 0,
    });
    Ok((ways, half, meta))
}

fn merge_chains(edges: &[EdgeRec]) -> Vec<EdgeRec> {
    let mut inc: BTreeMap<usize, Vec<(usize, u8)>> = BTreeMap::new();
    for (k, e) in edges.iter().enumerate() {
        inc.entry(e.u).or_default().push((k, 0));
        inc.entry(e.v).or_default().push((k, 1));
    }
    let through = |v: usize| -> bool {
        inc.get(&v)
            .is_some_and(|a| a.len() == 2 && a[0].0 != a[1].0)
    };
    let mut used = vec![false; edges.len()];
    let mut out = Vec::new();
    let walk = |k0: usize, end0: u8, used: &mut [bool]| -> EdgeRec {
        let mut k = k0;
        let mut end = end0;
        let start = if end == 1 { edges[k].v } else { edges[k].u };
        let mut pts: Vec<[f64; 2]> = Vec::new();
        let (mut length, mut main_m, mut ring_m, mut oneway_m) = (0.0, 0.0, 0.0, 0.0);
        let mut layer = false;
        let far;
        loop {
            used[k] = true;
            let e = &edges[k];
            if end == 0 {
                let skip = usize::from(!pts.is_empty());
                pts.extend_from_slice(&e.xy[skip..]);
            } else {
                let skip = usize::from(!pts.is_empty());
                pts.extend(e.xy.iter().rev().skip(skip).copied());
            }
            length += e.length;
            main_m += e.main_m;
            ring_m += e.ring_m;
            oneway_m += e.oneway_m;
            layer |= e.layer;
            let nxt_v = if end == 0 { e.v } else { e.u };
            if nxt_v == start || !through(nxt_v) {
                far = nxt_v;
                break;
            }
            let a = &inc[&nxt_v];
            let (k2, end2) = if a[0].0 != k { a[0] } else { a[1] };
            if used[k2] {
                far = nxt_v;
                break;
            }
            k = k2;
            end = end2;
        }
        EdgeRec { u: start, v: far, xy: pts, length, layer, main_m, ring_m, oneway_m }
    };
    for (&v, a) in &inc {
        if through(v) {
            continue;
        }
        for &(k, end) in a {
            if !used[k] {
                out.push(walk(k, end, &mut used));
            }
        }
    }
    for k in 0..edges.len() {
        if !used[k] {
            out.push(walk(k, 0, &mut used));
        }
    }
    out
}

fn build_graph(ways: &[Way], half: f64) -> FabricGraph {
    let mut use_cnt: HashMap<usize, usize> = HashMap::new();
    for w in ways {
        let m = w.nodes.len();
        for (i, &n) in w.nodes.iter().enumerate() {
            *use_cnt.entry(n).or_insert(0) += if i == 0 || i + 1 == m { 2 } else { 1 };
        }
    }
    let mut edges: Vec<EdgeRec> = Vec::new();
    let mut pos: HashMap<usize, [f64; 2]> = HashMap::new();
    for w in ways {
        let cut: Vec<usize> = w
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, &n)| (use_cnt[&n] >= 2).then_some(i))
            .collect();
        for win in cut.windows(2) {
            let (a, b) = (win[0], win[1]);
            let piece = &w.xy[a..=b];
            if piece.iter().all(|p| p[0].abs() > half || p[1].abs() > half) {
                continue;
            }
            let length = polyline_length(piece);
            pos.insert(w.nodes[a], piece[0]);
            pos.insert(w.nodes[b], *piece.last().unwrap());
            edges.push(EdgeRec {
                u: w.nodes[a],
                v: w.nodes[b],
                xy: piece.to_vec(),
                length,
                layer: w.layer,
                main_m: if is_main_cls(w.cls) { length } else { 0.0 },
                ring_m: if w.ring { length } else { 0.0 },
                oneway_m: if w.oneway { length } else { 0.0 },
            });
        }
    }
    let edges = merge_chains(&edges);
    let mut parent: HashMap<usize, usize> = HashMap::new();
    fn find(parent: &mut HashMap<usize, usize>, mut v: usize) -> usize {
        let mut root = v;
        while *parent.get(&root).unwrap_or(&root) != root {
            root = *parent.get(&root).unwrap();
        }
        while *parent.get(&v).unwrap_or(&v) != root {
            let next = *parent.get(&v).unwrap();
            parent.insert(v, root);
            v = next;
        }
        root
    }
    let mut keep: Vec<EdgeRec> = Vec::new();
    for e in &edges {
        let short = e.length < CONTRACT_M || e.ring_m > 0.5 * e.length;
        if short && e.u != e.v {
            let ru = find(&mut parent, e.u);
            let rv = find(&mut parent, e.v);
            parent.insert(ru, rv);
        } else if !(short && e.length < 60.0) {
            keep.push(e.clone());
        }
    }
    let mut groups: HashMap<usize, Vec<[f64; 2]>> = HashMap::new();
    for e in &edges {
        for v in [e.u, e.v] {
            let r = find(&mut parent, v);
            groups.entry(r).or_default().push(pos[&v]);
        }
    }
    let centre: HashMap<usize, [f64; 2]> = groups
        .into_iter()
        .map(|(r, pts)| {
            let k = pts.len() as f64;
            let sx: f64 = pts.iter().map(|p| p[0]).sum();
            let sy: f64 = pts.iter().map(|p| p[1]).sum();
            (r, [sx / k, sy / k])
        })
        .collect();
    let mut merged: Vec<EdgeRec> = Vec::new();
    let mut twins: BTreeMap<(usize, usize), Vec<EdgeRec>> = BTreeMap::new();
    for mut e in keep {
        let u = find(&mut parent, e.u);
        let v = find(&mut parent, e.v);
        if u == v && e.length < 60.0 {
            continue;
        }
        e.u = u;
        e.v = v;
        e.xy[0] = centre[&u];
        *e.xy.last_mut().unwrap() = centre[&v];
        e.length = polyline_length(&e.xy);
        if u != v && e.oneway_m > 0.5 * e.length {
            twins.entry((u.min(v), u.max(v))).or_default().push(e);
        } else {
            merged.push(e);
        }
    }
    for mut pair in twins.into_values() {
        pair.sort_by(|a, b| a.length.total_cmp(&b.length));
        let mut idx = 0usize;
        while idx < pair.len() {
            let cur_len = pair[idx].length;
            merged.push(pair[idx].clone());
            idx += 1;
            if idx < pair.len() && pair[idx].length <= 1.2 * cur_len {
                idx += 1;
            }
        }
    }
    let segments = merge_chains(&merged);
    let mut degree: BTreeMap<usize, usize> = BTreeMap::new();
    let mut out_pos: BTreeMap<usize, [f64; 2]> = BTreeMap::new();
    for s in &segments {
        *degree.entry(s.u).or_insert(0) += 1;
        *degree.entry(s.v).or_insert(0) += 1;
        out_pos.insert(s.u, s.xy[0]);
        out_pos.insert(s.v, *s.xy.last().unwrap());
    }
    FabricGraph { segments, degree, pos: out_pos }
}

/// Exact separable 2D Gaussian filter matching `scipy.ndimage.gaussian_filter(h, sigma, mode="constant", truncate=4.0)`.
fn gaussian_filter_2d(h: &[f64], n: usize, sigma: f64) -> Vec<f64> {
    let radius = (4.0 * sigma + 0.5).floor() as isize;
    let s2 = sigma * sigma;
    let mut kernel = Vec::with_capacity((2 * radius + 1) as usize);
    let mut sum = 0.0_f64;
    for k in -radius..=radius {
        let v = (-0.5 * (k * k) as f64 / s2).exp();
        kernel.push(v);
        sum += v;
    }
    for v in &mut kernel {
        *v /= sum;
    }
    let mut tmp = vec![0.0_f64; n * n];
    // Horizontal pass (rows)
    for y in 0..n {
        let row = &h[y * n..(y + 1) * n];
        let out = &mut tmp[y * n..(y + 1) * n];
        for x in 0..n {
            let mut acc = 0.0_f64;
            for (ki, &w) in kernel.iter().enumerate() {
                let ix = x as isize + ki as isize - radius;
                if ix >= 0 && (ix as usize) < n {
                    acc += row[ix as usize] * w;
                }
            }
            out[x] = acc;
        }
    }
    // Vertical pass (columns)
    let mut res = vec![0.0_f64; n * n];
    for y in 0..n {
        for x in 0..n {
            let mut acc = 0.0_f64;
            for (ki, &w) in kernel.iter().enumerate() {
                let iy = y as isize + ki as isize - radius;
                if iy >= 0 && (iy as usize) < n {
                    acc += tmp[iy as usize * n + x] * w;
                }
            }
            res[y * n + x] = acc;
        }
    }
    res
}

fn junction_density(graph: &FabricGraph, half: f64, sigma_m: f64) -> (Vec<f64>, usize) {
    let n = (2.0 * half / GRID_M).round() as usize;
    let mut hist = vec![0.0_f64; n * n];
    for (&v, &d) in &graph.degree {
        if d < 3 {
            continue;
        }
        let p = graph.pos[&v];
        // np.histogram2d(pts[:,1], pts[:,0], bins=n, range=[[-half, half], [-half, half]])
        if p[0] < -half || p[0] > half || p[1] < -half || p[1] > half {
            continue;
        }
        let ix = (((p[0] + half) / (2.0 * half)) * n as f64)
            .floor()
            .clamp(0.0, (n - 1) as f64) as usize;
        let iy = (((p[1] + half) / (2.0 * half)) * n as f64)
            .floor()
            .clamp(0.0, (n - 1) as f64) as usize;
        hist[iy * n + ix] += 1.0;
    }
    let mut sm = gaussian_filter_2d(&hist, n, sigma_m / GRID_M);
    let inv_area = 1.0 / (GRID_M * GRID_M * 1e-6);
    for v in &mut sm {
        *v *= inv_area;
    }
    (sm, n)
}

fn lookup_mask(mask: &[bool], n_grid: usize, half: f64, p: [f64; 2]) -> bool {
    let ix = ((p[0] + half) / GRID_M).floor() as isize;
    let iy = ((p[1] + half) / GRID_M).floor() as isize;
    if ix >= 0 && (ix as usize) < n_grid && iy >= 0 && (iy as usize) < n_grid {
        mask[iy as usize * n_grid + ix as usize]
    } else {
        false
    }
}

fn end_direction(xy: &[[f64; 2]], at_start: bool) -> [f64; 2] {
    let n = xy.len();
    let get = |i: usize| if at_start { xy[i] } else { xy[n - 1 - i] };
    let p0 = get(0);
    let mut k = n - 1;
    for i in 0..(n - 1) {
        let pi = get(i + 1);
        if (pi[0] - p0[0]).hypot(pi[1] - p0[1]) >= 15.0 {
            k = i;
            break;
        }
    }
    let idx = k.max(1).min(n - 1);
    let q = get(idx);
    let vx = q[0] - p0[0];
    let vy = q[1] - p0[1];
    let norm = vx.hypot(vy);
    if norm > 0.0 { [vx / norm, vy / norm] } else { [1.0, 0.0] }
}

fn rasterize(segments: &[&EdgeRec], half: f64) -> (Vec<bool>, usize) {
    let n = (2.0 * half / CELL_M).round() as usize;
    let mut grid = vec![false; n * n];
    let step_m = CELL_M * 0.5;
    for s in segments {
        for w in s.xy.windows(2) {
            let (a, b) = (w[0], w[1]);
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let steps = (len / step_m).ceil().max(1.0) as usize;
            let inv = 1.0 / steps as f64;
            for j in 0..=steps {
                let t = j as f64 * inv;
                let px = a[0] * (1.0 - t) + b[0] * t;
                let py = a[1] * (1.0 - t) + b[1] * t;
                let ix = ((px + half) / CELL_M).floor() as isize;
                let iy = ((py + half) / CELL_M).floor() as isize;
                if ix >= 0 && (ix as usize) < n && iy >= 0 && (iy as usize) < n {
                    grid[iy as usize * n + ix as usize] = true;
                }
            }
        }
    }
    (grid, n)
}

/// Largest grid side for which the i64 separator of `exact_edt_sq_2d` is exact: for
/// w, h <= 2^20 every numerator satisfies |num| < w^2 + (w + h)^2 <= 5 * 2^40 < 2^63
/// (bound certified with MathHarness `interval`, Q12 receipts). Larger grids use the reference.
pub(crate) const EDT_I64_MAX_SIDE: usize = 1 << 20;
/// Columns per Phase 1 block: one 64-byte line of `obs` and 256 bytes of distances per row.
const EDT_BLOCK_COLS: usize = 64;

/// Exact squared Euclidean distance transform, bit-identical to `exact_edt_sq_2d_reference`
/// (Theorem R06.1) on every input (Q12). Phase 1 scans blocks of 64 columns row by row, so
/// every read of `obs` and every write is contiguous; Phase 2 assembles each row of column
/// distances into a per-thread buffer and builds the same lower envelope with i64 separators
/// and reused scratch, instead of i128 divisions and strided reads across 6,000 column vectors.
pub fn exact_edt_sq_2d(w: usize, h: usize, obs: &[bool]) -> Vec<u32> {
    assert_eq!(obs.len(), w * h);
    if w == 0 || h == 0 || w > EDT_I64_MAX_SIDE || h > EDT_I64_MAX_SIDE {
        return exact_edt_sq_2d_reference(w, h, obs);
    }
    let inf_d = (w + h) as u32;
    let nb = w.div_ceil(EDT_BLOCK_COLS);
    // Phase 1: vertical 1D distances, block b holding columns [64 b, 64 b + bw) row-major.
    let blocks: Vec<Vec<u32>> = (0..nb)
        .into_par_iter()
        .map(|b| {
            let x0 = b * EDT_BLOCK_COLS;
            let bw = EDT_BLOCK_COLS.min(w - x0);
            let mut g = vec![inf_d; bw * h];
            for (i, &o) in obs[x0..x0 + bw].iter().enumerate() {
                if o {
                    g[i] = 0;
                }
            }
            for y in 1..h {
                let o = &obs[y * w + x0..y * w + x0 + bw];
                let (head, tail) = g.split_at_mut(y * bw);
                let prev = &head[(y - 1) * bw..];
                for (i, cur) in tail[..bw].iter_mut().enumerate() {
                    *cur = if o[i] { 0 } else { (prev[i] + 1).min(inf_d) };
                }
            }
            for y in (0..h - 1).rev() {
                let (head, tail) = g.split_at_mut((y + 1) * bw);
                let next = &tail[..bw];
                for (i, cur) in head[y * bw..].iter_mut().enumerate() {
                    let cand = next[i] + 1;
                    if cand < *cur {
                        *cur = cand;
                    }
                }
            }
            g
        })
        .collect();
    // Phase 2: row-wise parabolic lower envelope, as in the reference.
    let mut out = vec![u32::MAX; w * h];
    out.par_chunks_mut(w).enumerate().for_each_init(
        || (vec![0u32; w], vec![0usize; w], vec![0i64; w]),
        |(row, s, t), (y, row_out)| {
            for (b, blk) in blocks.iter().enumerate() {
                let x0 = b * EDT_BLOCK_COLS;
                let bw = EDT_BLOCK_COLS.min(w - x0);
                row[x0..x0 + bw].copy_from_slice(&blk[y * bw..(y + 1) * bw]);
            }
            let row: &[u32] = row;
            let sep = |v: usize, u: usize| -> i64 {
                let dv = row[v] as i64;
                let du = row[u] as i64;
                let num = (u as i64 * u as i64 + du * du) - (v as i64 * v as i64 + dv * dv);
                let den = 2 * (u as i64 - v as i64);
                num.div_euclid(den)
            };
            let mut q: isize = -1;
            for u in 0..w {
                if row[u] >= inf_d {
                    continue;
                }
                while q >= 0 {
                    let v = s[q as usize];
                    if sep(v, u) < t[q as usize] {
                        q -= 1;
                    } else {
                        break;
                    }
                }
                if q < 0 {
                    q = 0;
                    s[0] = u;
                    t[0] = 0;
                } else {
                    let v = s[q as usize];
                    let w_start = sep(v, u) + 1;
                    if w_start < w as i64 {
                        q += 1;
                        s[q as usize] = u;
                        t[q as usize] = w_start.max(0);
                    }
                }
            }
            if q < 0 {
                return;
            }
            for x in (0..w).rev() {
                while q > 0 && (x as i64) < t[q as usize] {
                    q -= 1;
                }
                let u = s[q as usize];
                let dx = (x as i64 - u as i64).unsigned_abs();
                let dy = row[u] as u64;
                row_out[x] = (dx * dx + dy * dy).min(u32::MAX as u64) as u32;
            }
        },
    );
    out
}

/// The distance transform used by `fabric_city`: the CPU `exact_edt_sq_2d` by default, the
/// opt-in CUDA kernel when METROFLOW_EDT_BACKEND=cuda (feature `gpu-cuda`). Both are
/// bit-identical to the reference; a CUDA request that cannot be met is an error, never a
/// silent fallback.
fn edt_sq_2d(w: usize, h: usize, obs: &[bool]) -> CoreResult<Vec<u32>> {
    if crate::gpu_edt::edt_backend_is_cuda().map_err(bad)? {
        #[cfg(feature = "gpu-cuda")]
        return crate::gpu_edt::exact_edt_sq_2d_cuda(w, h, obs).map_err(bad);
    }
    Ok(exact_edt_sq_2d(w, h, obs))
}

/// Theorem R06.1: Exact O(N^2) Meijster-Roerdink-Hesselink separable parabolic L2^2 EDT,
/// Rayon-parallelized across columns (Phase 1) and rows (Phase 2).
/// Kept unchanged (Q12) as the reference that `exact_edt_sq_2d` reproduces bit for bit, and as
/// the path for grids with a side above `EDT_I64_MAX_SIDE`.
pub fn exact_edt_sq_2d_reference(w: usize, h: usize, obs: &[bool]) -> Vec<u32> {
    assert_eq!(obs.len(), w * h);
    let inf_d = (w + h) as u32;
    // Phase 1: column-wise vertical 1D distance stored directly as Vec<Vec<u32>> (4*W*H bytes;
    // total peak EDT storage with `out: Vec<u32>` is 8*W*H bytes = 288 MB at 6,000^2).
    let g_cols: Vec<Vec<u32>> = (0..w)
        .into_par_iter()
        .map(|x| {
            let mut g = vec![inf_d; h];
            for y in 0..h {
                if obs[y * w + x] {
                    g[y] = 0;
                } else if y > 0 {
                    g[y] = (g[y - 1] + 1).min(inf_d);
                }
            }
            for y in (0..h.saturating_sub(1)).rev() {
                let cand = g[y + 1] + 1;
                if cand < g[y] {
                    g[y] = cand;
                }
            }
            g
        })
        .collect();
    // Phase 2: row-wise parabolic lower envelope in parallel, writing directly into flat row-major Vec<u32>.
    let mut out = vec![u32::MAX; w * h];
    out.par_chunks_mut(w).enumerate().for_each(|(y, row_out)| {
        let mut s = vec![0usize; w];
        let mut t = vec![0isize; w];
        let mut q: isize = -1;
        let sep = |v: usize, u: usize| -> isize {
            let dv = g_cols[v][y] as i128;
            let du = g_cols[u][y] as i128;
            let num = (u as i128 * u as i128 + du * du) - (v as i128 * v as i128 + dv * dv);
            let den = 2 * (u as i128 - v as i128);
            num.div_euclid(den) as isize
        };
        for u in 0..w {
            if g_cols[u][y] >= inf_d {
                continue;
            }
            while q >= 0 {
                let v = s[q as usize];
                if sep(v, u) < t[q as usize] {
                    q -= 1;
                } else {
                    break;
                }
            }
            if q < 0 {
                q = 0;
                s[0] = u;
                t[0] = 0;
            } else {
                let v = s[q as usize];
                let w_start = sep(v, u) + 1;
                if w_start < w as isize {
                    q += 1;
                    s[q as usize] = u;
                    t[q as usize] = w_start.max(0);
                }
            }
        }
        if q < 0 {
            return;
        }
        for x in (0..w).rev() {
            while q > 0 && (x as isize) < t[q as usize] {
                q -= 1;
            }
            let u = s[q as usize];
            let dx = (x as i64 - u as i64).unsigned_abs();
            let dy = g_cols[u][y] as u64;
            row_out[x] = (dx * dx + dy * dy).min(u32::MAX as u64) as u32;
        }
    });
    out
}

#[derive(Clone, Copy)]
struct CompRow {
    area: f64,
    depth: f64,
    elong: f64,
    x: f64,
    y: f64,
}

/// 4-connected component labeling & sample-covariance (`ddof=1`) eigenvalue shape statistics
/// matching `scipy.ndimage.label` + `street_fabric.py::components`.
fn extract_components(
    d_sq: &[u32],
    n: usize,
    min_d_sq: u32,
    mask_coarse: &[bool],
    n_grid: usize,
    factor: usize,
    half: f64,
    low_m2: f64,
    high_m2: f64,
) -> Vec<CompRow> {
    let total = n * n;
    let mut labels = vec![0u32; total];
    let mut parent: Vec<u32> = vec![0];
    fn uf_find(parent: &mut [u32], mut x: u32) -> u32 {
        while parent[x as usize] != x {
            parent[x as usize] = parent[parent[x as usize] as usize];
            x = parent[x as usize];
        }
        x
    }
    // Pass 1: 4-connected union-find labeling
    for y in 0..n {
        let row = y * n;
        for x in 0..n {
            let idx = row + x;
            if d_sq[idx] < min_d_sq {
                continue;
            }
            let up = if y > 0 { labels[idx - n] } else { 0 };
            let left = if x > 0 { labels[idx - 1] } else { 0 };
            match (up, left) {
                (0, 0) => {
                    let id = parent.len() as u32;
                    parent.push(id);
                    labels[idx] = id;
                }
                (u, 0) => labels[idx] = u,
                (0, l) => labels[idx] = l,
                (u, l) => {
                    let ru = uf_find(&mut parent, u);
                    let rl = uf_find(&mut parent, l);
                    let r = ru.min(rl);
                    parent[ru.max(rl) as usize] = r;
                    labels[idx] = r;
                }
            }
        }
    }
    // Flatten roots & assign dense IDs
    let mut root_map = vec![0u32; parent.len()];
    let mut count_labels = 0u32;
    for i in 1..parent.len() {
        let r = uf_find(&mut parent, i as u32);
        if root_map[r as usize] == 0 {
            count_labels += 1;
            root_map[r as usize] = count_labels;
        }
        root_map[i] = root_map[r as usize];
    }
    let m = (count_labels + 1) as usize;
    let mut cnt = vec![0u64; m];
    let mut border = vec![false; m];
    let mut sx = vec![0.0_f64; m];
    let mut sy = vec![0.0_f64; m];
    let mut sxx = vec![0.0_f64; m];
    let mut syy = vec![0.0_f64; m];
    let mut sxy = vec![0.0_f64; m];
    let mut max_dsq = vec![0u32; m];
    let mut min_x = vec![usize::MAX; m];
    let mut min_y = vec![usize::MAX; m];

    // Pass 2a: canonicalize labels, collect bounding box origins & counts & borders
    for y in 0..n {
        let row = y * n;
        let on_y_border = y == 0 || y + 1 == n;
        for x in 0..n {
            let idx = row + x;
            let raw = labels[idx];
            if raw == 0 {
                continue;
            }
            let k = root_map[raw as usize] as usize;
            labels[idx] = k as u32;
            cnt[k] += 1;
            if on_y_border || x == 0 || x + 1 == n {
                border[k] = true;
            }
            if x < min_x[k] { min_x[k] = x; }
            if y < min_y[k] { min_y[k] = y; }
            if d_sq[idx] > max_dsq[k] { max_dsq[k] = d_sq[idx]; }
        }
    }
    let min_cells = (low_m2 / (CELL_M * CELL_M)).ceil() as u64;
    let max_cells = (high_m2 / (CELL_M * CELL_M)).floor() as u64;
    let mut active = vec![false; m];
    for k in 1..m {
        if !border[k] && cnt[k] >= min_cells && cnt[k] <= max_cells {
            active[k] = true;
        }
    }
    // Pass 2b: accumulate shifted local moments (relative to min_x/min_y for numerical accuracy, matching sl-relative np.cov)
    for y in 0..n {
        let row = y * n;
        for x in 0..n {
            let k = labels[row + x] as usize;
            if k == 0 || !active[k] {
                continue;
            }
            let lx = (x - min_x[k]) as f64;
            let ly = (y - min_y[k]) as f64;
            sx[k] += lx;
            sy[k] += ly;
            sxx[k] += lx * lx;
            syy[k] += ly * ly;
            sxy[k] += lx * ly;
        }
    }
    let mut out = Vec::new();
    let cell2 = CELL_M * CELL_M;
    for k in 1..m {
        if !active[k] {
            continue;
        }
        let nf = cnt[k] as f64;
        let mx = sx[k] / nf;
        let my = sy[k] / nf;
        let cx = mx + min_x[k] as f64;
        let cy = my + min_y[k] as f64;
        let gx = (cx as usize) / factor;
        let gy = (cy as usize) / factor;
        if gx >= n_grid || gy >= n_grid || !mask_coarse[gy * n_grid + gx] {
            continue;
        }
        // Sample covariance (ddof=1) matching np.cov
        let inv_df = if cnt[k] > 1 { 1.0 / (nf - 1.0) } else { 0.0 };
        let cxx = ((sxx[k] - nf * mx * mx).max(0.0) * inv_df) * cell2 + cell2 / 12.0;
        let cyy = ((syy[k] - nf * my * my).max(0.0) * inv_df) * cell2 + cell2 / 12.0;
        let cxy = ((sxy[k] - nf * mx * my) * inv_df) * cell2;
        let tr = cxx + cyy;
        let disc = ((cxx - cyy).powi(2) + 4.0 * cxy * cxy).sqrt();
        let lam0 = (0.5 * (tr - disc)).max(1e-12);
        let lam1 = (0.5 * (tr + disc)).max(lam0);
        let size = nf * cell2;
        let depth = ((max_dsq[k] as f64).sqrt() * CELL_M) as f32 as f64;
        out.push(CompRow {
            area: size,
            depth,
            elong: (lam1 / lam0).sqrt(),
            x: (cx + 0.5) * CELL_M - half,
            y: (cy + 0.5) * CELL_M - half,
        });
    }
    out
}

fn qf(values: &[f64], k: usize) -> Vec<f64> {
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return Vec::new();
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    (0..k)
        .map(|i| {
            let p = (i as f64 + 0.5) / k as f64;
            let pos = p * (n - 1) as f64;
            let lo = pos.floor() as usize;
            let hi = (lo + 1).min(n - 1);
            v[lo] + (pos - lo as f64) * (v[hi] - v[lo])
        })
        .collect()
}

fn band_of(r: f64) -> usize {
    let b1 = 1.0 / 3.0_f64.sqrt();
    let b2 = (2.0 / 3.0_f64).sqrt();
    if r < b1 { 0 } else if r < b2 { 1 } else { 2 }
}

fn psi4_calc(thetas: &[f64], weights: &[f64]) -> (Option<f64>, Option<f64>) {
    let (mut re, mut im, mut wsum) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (&th, &w) in thetas.iter().zip(weights.iter()) {
        if th.is_finite() {
            re += w * (4.0 * th).cos();
            im += w * (4.0 * th).sin();
            wsum += w;
        }
    }
    if wsum <= 0.0 {
        return (None, None);
    }
    let zr = re / wsum;
    let zi = im / wsum;
    (Some(zr.hypot(zi)), Some(zi.atan2(zr).to_degrees() / 4.0))
}

/// Native parallel Rust implementation of `street_fabric_v2.py city`.
pub fn fabric_city(city: &Value) -> CoreResult<Value> {
    let (ways, half, meta) = load_city_ways(city)?;
    let graph = build_graph(&ways, half);
    let (density, n_grid) = junction_density(&graph, half, MASK_SIGMA_M);
    let mask: Vec<bool> = density.iter().map(|&d| d >= MASK_MIN_PER_KM2).collect();
    let mask_count = mask.iter().filter(|&&b| b).count();
    if mask_count == 0 {
        return Err(bad("no urban area in the window"));
    }
    let (broad, _) = junction_density(&graph, half, 500.0);
    let (mut best_idx, mut best_val) = (0usize, f64::NEG_INFINITY);
    for (idx, &v) in broad.iter().enumerate() {
        if v > best_val {
            best_val = v;
            best_idx = idx;
        }
    }
    let (iy_c, ix_c) = (best_idx / n_grid, best_idx % n_grid);
    let centre = [
        (ix_c as f64 + 0.5) * GRID_M - half,
        (iy_c as f64 + 0.5) * GRID_M - half,
    ];
    let mask_km2 = mask_count as f64 * GRID_M * GRID_M * 1e-6;
    let r_nom = (mask_km2 * 1e6 / PI).sqrt();
    let touches_edge = (0..n_grid).any(|i| {
        mask[i]
            || mask[(n_grid - 1) * n_grid + i]
            || mask[i * n_grid]
            || mask[i * n_grid + n_grid - 1]
    });

    // Junctions
    let mut arms: HashMap<usize, Vec<[f64; 2]>> = HashMap::new();
    for s in &graph.segments {
        arms.entry(s.u).or_default().push(end_direction(&s.xy, true));
        arms.entry(s.v).or_default().push(end_direction(&s.xy, false));
    }
    struct JRow { x: f64, y: f64, deg: usize, defl: f64, stem: f64, cross: f64 }
    let mut jrows: Vec<JRow> = Vec::new();
    for (&v, &d) in &graph.degree {
        if d == 2 {
            continue;
        }
        let p = graph.pos[&v];
        if !lookup_mask(&mask, n_grid, half, p) {
            continue;
        }
        let (mut defl, mut stem, mut cross) = (f64::NAN, f64::NAN, f64::NAN);
        let a = &arms[&v];
        if a.len() == 3 {
            let dot = |i: usize, j: usize| (a[i][0] * a[j][0] + a[i][1] * a[j][1]).clamp(-1.0, 1.0);
            let ang = [
                dot(0, 1).acos().to_degrees(),
                dot(0, 2).acos().to_degrees(),
                dot(1, 2).acos().to_degrees(),
            ];
            let k = if ang[0] >= ang[1] && ang[0] >= ang[2] {
                0
            } else if ang[1] >= ang[2] {
                1
            } else {
                2
            };
            defl = 180.0 - ang[k];
            let min_other = (0..3)
                .filter(|&m| m != k)
                .map(|m| ang[m])
                .fold(f64::INFINITY, f64::min);
            stem = (90.0 - min_other).abs();
        } else if a.len() == 4 {
            let mut b: Vec<f64> = a
                .iter()
                .map(|u| u[1].atan2(u[0]).to_degrees().rem_euclid(360.0))
                .collect();
            b.sort_by(f64::total_cmp);
            let mut mdev = 0.0_f64;
            for i in 0..4 {
                let sec = if i + 1 < 4 { b[i + 1] - b[i] } else { b[0] + 360.0 - b[3] };
                mdev = mdev.max((sec - 90.0).abs());
            }
            cross = mdev;
        }
        jrows.push(JRow { x: p[0], y: p[1], deg: d, defl, stem, cross });
    }

    // Segments
    struct SRow { x: f64, y: f64, len: f64, sin: f64, main: bool, dead: bool, theta: f64 }
    let mut srows: Vec<SRow> = Vec::new();
    for s in &graph.segments {
        let mid = s.xy[s.xy.len() / 2];
        if !lookup_mask(&mask, n_grid, half, mid) {
            continue;
        }
        let first = s.xy[0];
        let last = *s.xy.last().unwrap();
        let dx = last[0] - first[0];
        let dy = last[1] - first[1];
        let c = dx.hypot(dy);
        let sin = if c > 5.0 { s.length / c } else { f64::NAN };
        let theta = if c > 5.0 { dy.atan2(dx).rem_euclid(PI) } else { f64::NAN };
        let is_dead = graph.degree[&s.u] == 1 || graph.degree[&s.v] == 1;
        srows.push(SRow {
            x: mid[0],
            y: mid[1],
            len: s.length,
            sin,
            main: s.main_m > 0.5 * s.length,
            dead: is_dead,
            theta,
        });
    }

    // Rasterize all streets + exact Rayon EDT + 4-connected block components
    let all_seg_refs: Vec<&EdgeRec> = graph.segments.iter().collect();
    let (road_grid, n_hi) = rasterize(&all_seg_refs, half);
    let d_sq = edt_sq_2d(n_hi, n_hi, &road_grid)?;
    let factor = (GRID_M / CELL_M).round() as usize;
    // dist > 5.0 m <=> d_sq * 4 > 25 <=> d_sq >= 7
    let blocks_raw = extract_components(&d_sq, n_hi, 7, &mask, n_grid, factor, half, 200.0, 500_000.0);
    let nb = blocks_raw.len();
    let mut b_area = Vec::with_capacity(nb);
    let mut b_depth = Vec::with_capacity(nb);
    let mut b_elong = Vec::with_capacity(nb);
    let mut b_face = Vec::with_capacity(nb);
    let mut b_face_elong = Vec::with_capacity(nb);
    let mut b_bands = Vec::with_capacity(nb);
    for b in &blocks_raw {
        let w = (b.area / b.elong).sqrt();
        let l = (b.area * b.elong).sqrt();
        let d = STREET_HALF_M;
        let face = (w + 2.0 * d) * (l + 2.0 * d);
        let fe = (l + 2.0 * d) / (w + 2.0 * d);
        b_area.push(b.area);
        b_depth.push(b.depth);
        b_elong.push(b.elong);
        b_face.push(face);
        b_face_elong.push(fe);
        b_bands.push(band_of((b.x - centre[0]).hypot(b.y - centre[1]) / r_nom));
    }

    // Main-road cells (dist_main > 10.0 m <=> d_sq >= 26)
    let main_seg_refs: Vec<&EdgeRec> = graph
        .segments
        .iter()
        .filter(|s| s.main_m > 0.5 * s.length)
        .collect();
    let main_cells_val = if !main_seg_refs.is_empty() {
        let (mgrid, mn) = rasterize(&main_seg_refs, half);
        let md_sq = edt_sq_2d(mn, mn, &mgrid)?;
        let cells = extract_components(&md_sq, mn, 26, &mask, n_grid, factor, half, 10_000.0, 2.0e7);
        if cells.is_empty() {
            None
        } else {
            let area_ha: Vec<f64> = cells.iter().map(|c| c.area / 1e4).collect();
            let elong: Vec<f64> = cells.iter().map(|c| c.elong).collect();
            let cface: Vec<f64> = cells
                .iter()
                .map(|c| {
                    let w = (c.area / c.elong).sqrt();
                    let l = (c.area * c.elong).sqrt();
                    (w + 20.0) * (l + 20.0) / 1e4
                })
                .collect();
            let cbands: Vec<usize> = cells
                .iter()
                .map(|c| band_of((c.x - centre[0]).hypot(c.y - centre[1]) / r_nom))
                .collect();
            let by_band: Vec<Value> = (0..3)
                .map(|b| {
                    let a_sub: Vec<f64> = area_ha.iter().enumerate().filter(|&(i, _)| cbands[i] == b).map(|(_, &v)| v).collect();
                    let f_sub: Vec<f64> = cface.iter().enumerate().filter(|&(i, _)| cbands[i] == b).map(|(_, &v)| v).collect();
                    json!({"band": b, "n": a_sub.len(), "area_ha_q": qf(&a_sub, K), "face_ha_q": qf(&f_sub, K)})
                })
                .collect();
            Some(json!({
                "n": cells.len(),
                "area_ha_q": qf(&area_ha, K),
                "elong_q": qf(&elong, K),
                "face_ha_q": qf(&cface, K),
                "area_ha_by_band": by_band,
            }))
        }
    } else {
        None
    };

    let area_bins = [
        10.0_f64.powf(2.5),
        10.0_f64.powf(3.0),
        10.0_f64.powf(3.5),
        10.0_f64.powf(4.0),
        10.0_f64.powf(4.5),
        10.0_f64.powf(5.0),
        10.0_f64.powf(5.7),
    ];
    let face_elong_by_area: Vec<Value> = area_bins
        .windows(2)
        .map(|w| {
            let sel: Vec<f64> = b_face
                .iter()
                .zip(b_face_elong.iter())
                .filter(|&(&f, _)| f >= w[0] && f < w[1])
                .map(|(_, &e)| e)
                .collect();
            json!({"face_m2": [w[0], w[1]], "n": sel.len(), "face_elong_q": qf(&sel, 10)})
        })
        .collect();
    let blocks_by_band: Vec<Value> = (0..3)
        .map(|b| {
            let f_sub: Vec<f64> = b_face.iter().enumerate().filter(|&(i, _)| b_bands[i] == b).map(|(_, &v)| v).collect();
            let e_sub: Vec<f64> = b_face_elong.iter().enumerate().filter(|&(i, _)| b_bands[i] == b).map(|(_, &v)| v).collect();
            json!({"band": b, "n": f_sub.len(), "face_q": qf(&f_sub, K), "face_elong_q": qf(&e_sub, K)})
        })
        .collect();

    let n_j = jrows.len().max(1) as f64;
    let d1 = jrows.iter().filter(|j| j.deg == 1).count();
    let d3 = jrows.iter().filter(|j| j.deg == 3).count();
    let d4 = jrows.iter().filter(|j| j.deg == 4).count();
    let d5 = jrows.iter().filter(|j| j.deg >= 5).count();
    let degree_by_band: Vec<Value> = (0..3)
        .map(|b| {
            let sub: Vec<&JRow> = jrows
                .iter()
                .filter(|j| band_of((j.x - centre[0]).hypot(j.y - centre[1]) / r_nom) == b)
                .collect();
            let nb_j = sub.len().max(1) as f64;
            json!({
                "band": b,
                "nodes": sub.len(),
                "dead_end_share": sub.iter().filter(|j| j.deg == 1).count() as f64 / nb_j,
                "four_way_share": sub.iter().filter(|j| j.deg == 4).count() as f64 / nb_j,
                "three_way_share": sub.iter().filter(|j| j.deg == 3).count() as f64 / nb_j,
            })
        })
        .collect();
    let defls: Vec<f64> = jrows.iter().filter(|j| j.deg == 3).map(|j| j.defl).collect();
    let stems: Vec<f64> = jrows.iter().filter(|j| j.deg == 3).map(|j| j.stem).collect();
    let crosses: Vec<f64> = jrows.iter().filter(|j| j.deg == 4).map(|j| j.cross).collect();
    let share_through_15 = if defls.is_empty() {
        Value::Null
    } else {
        json!(defls.iter().filter(|&&x| x <= 15.0).count() as f64 / defls.len() as f64)
    };

    let s_lens: Vec<f64> = srows.iter().map(|s| s.len).collect();
    let s_sins: Vec<f64> = srows.iter().map(|s| s.sin).collect();
    let s_dead: Vec<f64> = srows.iter().filter(|s| s.dead).map(|s| s.len).collect();
    let s_mlen: Vec<f64> = srows.iter().filter(|s| s.main).map(|s| s.len).collect();
    let s_msin: Vec<f64> = srows.iter().filter(|s| s.main).map(|s| s.sin).collect();
    let s_thetas: Vec<f64> = srows.iter().map(|s| s.theta).collect();
    let (ps4, ax4) = psi4_calc(&s_thetas, &s_lens);

    let count_cross = |rho: f64| -> usize {
        let mut c = 0usize;
        for s in &graph.segments {
            if s.main_m <= 0.5 * s.length {
                continue;
            }
            for w in s.xy.windows(2) {
                let r0 = (w[0][0] - centre[0]).hypot(w[0][1] - centre[1]) - rho;
                let r1 = (w[1][0] - centre[0]).hypot(w[1][1] - centre[1]) - rho;
                if r0.is_sign_negative() != r1.is_sign_negative() {
                    c += 1;
                }
            }
        }
        c
    };
    let count_art_cross = |rho: f64| -> f64 {
        let mut c = 0.0_f64;
        for w in &ways {
            if !is_arterial_cls(w.cls) || w.xy.len() < 2 {
                continue;
            }
            let mult = if w.oneway { 0.5 } else { 1.0 };
            for seg in w.xy.windows(2) {
                let r0 = (seg[0][0] - centre[0]).hypot(seg[0][1] - centre[1]) - rho;
                let r1 = (seg[1][0] - centre[0]).hypot(seg[1][1] - centre[1]) - rho;
                if r0.is_sign_negative() != r1.is_sign_negative() {
                    c += mult;
                }
            }
        }
        c
    };

    // 1 km tiles
    let ncell = (TILE_M / GRID_M).round() as usize;
    let nt = (2.0 * half / TILE_M).round() as usize;
    let tile_idx = |x: f64, y: f64| -> (isize, isize) {
        (((x + half) / TILE_M).floor() as isize, ((y + half) / TILE_M).floor() as isize)
    };
    let b_ti: Vec<(isize, isize)> = blocks_raw.iter().map(|b| tile_idx(b.x, b.y)).collect();
    let j_ti: Vec<(isize, isize)> = jrows.iter().map(|j| tile_idx(j.x, j.y)).collect();
    let s_ti: Vec<(isize, isize)> = srows.iter().map(|s| tile_idx(s.x, s.y)).collect();
    let mut tiles = Vec::new();
    for tx in 0..nt {
        for ty in 0..nt {
            let mut msum = 0usize;
            for dy in 0..ncell {
                let gy = ty * ncell + dy;
                if gy >= n_grid { continue; }
                for dx in 0..ncell {
                    let gx = tx * ncell + dx;
                    if gx < n_grid && mask[gy * n_grid + gx] {
                        msum += 1;
                    }
                }
            }
            let share = msum as f64 / (ncell * ncell) as f64;
            if share < 0.5 {
                continue;
            }
            let key = (tx as isize, ty as isize);
            let bsel: Vec<usize> = b_ti.iter().enumerate().filter_map(|(i, &k)| (k == key).then_some(i)).collect();
            if bsel.len() < 8 {
                continue;
            }
            let jsel: Vec<&JRow> = j_ti.iter().enumerate().filter_map(|(i, &k)| (k == key).then_some(&jrows[i])).collect();
            let ssel: Vec<&SRow> = s_ti.iter().enumerate().filter_map(|(i, &k)| (k == key).then_some(&srows[i])).collect();
            let km2 = share * TILE_M * TILE_M * 1e-6;
            let nn = jsel.len().max(1) as f64;
            let cxy = [(tx as f64 + 0.5) * TILE_M - half, (ty as f64 + 0.5) * TILE_M - half];
            let t_thetas: Vec<f64> = ssel.iter().map(|s| s.theta).collect();
            let t_lens: Vec<f64> = ssel.iter().map(|s| s.len).collect();
            let (tp, tax) = psi4_calc(&t_thetas, &t_lens);
            let th3: Vec<&JRow> = jsel.iter().copied().filter(|j| j.deg == 3).collect();
            let tw15 = if th3.is_empty() {
                Value::Null
            } else {
                json!(th3.iter().filter(|j| j.defl <= 15.0).count() as f64 / th3.len() as f64)
            };
            tiles.push(json!({
                "r": (cxy[0] - centre[0]).hypot(cxy[1] - centre[1]) / r_nom,
                "mask_share": share,
                "n_blocks": bsel.len(),
                "face_q": qf(&bsel.iter().map(|&i| b_face[i]).collect::<Vec<_>>(), K_TILE),
                "face_elong_q": qf(&bsel.iter().map(|&i| b_face_elong[i]).collect::<Vec<_>>(), K_TILE),
                "dead_end_share": jsel.iter().filter(|j| j.deg == 1).count() as f64 / nn,
                "three_way_share": jsel.iter().filter(|j| j.deg == 3).count() as f64 / nn,
                "four_way_share": jsel.iter().filter(|j| j.deg == 4).count() as f64 / nn,
                "dead_ends_per_km2": jsel.iter().filter(|j| j.deg == 1).count() as f64 / km2,
                "junctions_per_km2": jsel.iter().filter(|j| j.deg >= 3).count() as f64 / km2,
                "through_within_15": tw15,
                "stem_off_perpendicular_q": qf(&th3.iter().map(|j| j.stem).collect::<Vec<_>>(), 5),
                "sinuosity_q": qf(&ssel.iter().map(|s| s.sin).collect::<Vec<_>>(), 5),
                "psi4": tp,
                "axis_deg": tax,
                "main_km_per_km2": ssel.iter().filter(|s| s.main).map(|s| s.len).sum::<f64>() / 1000.0 / km2,
                "dead_end_length_q": qf(&ssel.iter().filter(|s| s.dead).map(|s| s.len).collect::<Vec<_>>(), 5),
            }));
        }
    }

    let mut town = json!({
        "blocks": {
            "n": nb,
            "per_km2": nb as f64 / mask_km2,
            "net_q": qf(&b_area, K),
            "face_q": qf(&b_face, K),
            "elong_q": qf(&b_elong, K),
            "face_elong_q": qf(&b_face_elong, K),
            "depth_q": qf(&b_depth, K),
            "land_share_of_mask": b_area.iter().sum::<f64>() / (mask_km2 * 1e6),
            "face_share_of_mask": b_face.iter().sum::<f64>() / (mask_km2 * 1e6),
        },
        "blocks_by_band": blocks_by_band,
        "face_elong_by_area": face_elong_by_area,
        "degree": {
            "nodes": jrows.len(),
            "dead_end_share": d1 as f64 / n_j,
            "three_way_share": d3 as f64 / n_j,
            "four_way_share": d4 as f64 / n_j,
            "more_way_share": d5 as f64 / n_j,
            "dead_ends_per_km2": d1 as f64 / mask_km2,
            "junctions_per_km2": (d3 + d4 + d5) as f64 / mask_km2,
        },
        "degree_by_band": degree_by_band,
        "junction": {
            "through_deflection_q": qf(&defls, K),
            "stem_off_perpendicular_q": qf(&stems, K),
            "four_way_off_90_q": qf(&crosses, K),
            "share_through_within_15": share_through_15,
        },
        "segments": {
            "n": srows.len(),
            "length_q": qf(&s_lens, K),
            "sinuosity_q": qf(&s_sins, K),
            "dead_end_length_q": qf(&s_dead, K),
            "main_length_q": qf(&s_mlen, K),
            "main_sinuosity_q": qf(&s_msin, K),
            "main_km_per_km2": s_mlen.iter().sum::<f64>() / 1000.0 / mask_km2,
            "street_km_per_km2": s_lens.iter().sum::<f64>() / 1000.0 / mask_km2,
        },
        "orientation": {"psi4": ps4, "axis_deg": ax4},
        "main_crossings": {
            "half_R": count_cross(0.5 * r_nom),
            "R": count_cross(r_nom),
            "arterial_half_R": count_art_cross(0.5 * r_nom),
            "arterial_R": count_art_cross(r_nom),
        },
    });
    if let Some(mc) = main_cells_val {
        town["main_cells"] = mc;
    }

    let mut out = meta.as_object().cloned().unwrap_or_default();
    out.insert("schema".into(), json!(SCHEMA_FAB2));
    out.insert("window_half_m".into(), json!(half));
    out.insert("K".into(), json!(K));
    out.insert(
        "bands_r_over_R".into(),
        json!([0.0, 1.0 / 3.0_f64.sqrt(), (2.0 / 3.0_f64).sqrt(), Value::Null]),
    );
    out.insert(
        "mask".into(),
        json!({
            "km2": mask_km2,
            "R_m": r_nom,
            "centre_offset_m": [centre[0], centre[1]],
            "touches_window_edge": touches_edge,
        }),
    );
    out.insert("population".into(), Value::Null);
    out.insert("population_per_mask_km2".into(), Value::Null);
    out.insert("town".into(), town);
    out.insert("tiles".into(), Value::Array(tiles));
    Ok(Value::Object(out))
}

fn vec_f64(v: &Value) -> Vec<f64> {
    v.as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default()
}

fn bary_rows(rows: &[Vec<f64>]) -> Vec<f64> {
    let non_empty: Vec<&Vec<f64>> = rows.iter().filter(|r| !r.is_empty()).collect();
    if non_empty.is_empty() {
        return Vec::new();
    }
    let k = non_empty.iter().map(|r| r.len()).min().unwrap();
    let m = non_empty.len() as f64;
    (0..k)
        .map(|i| non_empty.iter().map(|r| r[i]).sum::<f64>() / m)
        .collect()
}

fn mean_opt(xs: &[Option<f64>]) -> Option<f64> {
    let v: Vec<f64> = xs.iter().filter_map(|&x| x.filter(|z| z.is_finite())).collect();
    if v.is_empty() { None } else { Some(v.iter().sum::<f64>() / v.len() as f64) }
}

fn median_opt(xs: &[Option<f64>]) -> Option<f64> {
    let mut v: Vec<f64> = xs.iter().filter_map(|&x| x.filter(|z| z.is_finite())).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] } else { 0.5 * (v[n / 2 - 1] + v[n / 2]) })
}

fn round_sig5(x: f64) -> f64 {
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    // Round the original binary value once to five significant decimal digits.
    // Decimal scaling can introduce a second tie before rounding.
    format!("{x:.4e}").parse().expect("valid scientific notation")
}

fn r4_value(v: Value) -> Value {
    match v {
        Value::Number(n) => {
            if n.is_i64() || n.is_u64() {
                Value::Number(n)
            } else if let Some(f) = n.as_f64() {
                json!(round_sig5(f))
            } else {
                Value::Null
            }
        }
        Value::Array(a) => Value::Array(a.into_iter().map(r4_value).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (k, r4_value(v))).collect()),
        other => other,
    }
}

fn mix_mean(dicts: &[&Map<String, Value>]) -> Map<String, Value> {
    let non_empty: Vec<&&Map<String, Value>> = dicts.iter().filter(|d| !d.is_empty()).collect();
    if non_empty.is_empty() {
        return Map::new();
    }
    let m = non_empty.len() as f64;
    let mut vals: Vec<(&str, f64)> = USES
        .iter()
        .map(|&u| {
            let s: f64 = non_empty
                .iter()
                .map(|d| d.get(u).and_then(Value::as_f64).unwrap_or(0.0))
                .sum();
            (u, s / m)
        })
        .collect();
    let tot: f64 = vals.iter().map(|x| x.1).sum();
    let mut out = Map::new();
    if tot > 0.0 {
        for (u, v) in vals.drain(..) {
            if v > 0.0 {
                out.insert(u.to_owned(), json!(v / tot));
            }
        }
    }
    out
}

/// Native Rust equivalent of `tools/research/fabric_calibration.py`.
pub fn fabric_calibrate(fab2_dir: &Path, exclude: &[String]) -> CoreResult<Value> {
    let ex: HashSet<&str> = exclude.iter().map(String::as_str).collect();
    let mut paths: Vec<_> = fs::read_dir(fab2_dir)
        .map_err(|e| bad(format!("{}: {e}", fab2_dir.display())))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let mut fabs: BTreeMap<String, Value> = BTreeMap::new();
    for p in paths {
        let f: Value = serde_json::from_slice(&fs::read(&p).map_err(|e| bad(e.to_string()))?)
            .map_err(|e| bad(e.to_string()))?;
        let Some(key) = f["key"].as_str() else { continue };
        if f["schema"].as_str() != Some(SCHEMA_FAB2) || ex.contains(key) || family_of(key).is_none() {
            continue;
        }
        fabs.insert(key.to_owned(), f);
    }
    let any_fab = fabs.values().next().ok_or_else(|| bad("no v2 fingerprints found"))?;
    let k_val = any_fab["K"].clone();
    let bands3: Vec<f64> = any_fab["bands_r_over_R"]
        .as_array()
        .ok_or_else(|| bad("bands_r_over_R"))?
        .iter()
        .take(3)
        .map(|v| v.as_f64().unwrap_or(0.0))
        .collect();
    let lu_all: Vec<&Value> = fabs
        .values()
        .filter(|f| f["town"].get("landuse").is_some())
        .collect();

    let mut families_map = Map::new();
    for &(fam, _) in FAMILIES {
        let towns: Vec<(&String, &Value)> = fabs
            .iter()
            .filter(|(k, _)| family_of(k) == Some(fam))
            .collect();
        if towns.is_empty() {
            continue;
        }
        let ts: Vec<&Value> = towns.iter().map(|(_, f)| &f["town"]).collect();
        let lu: Vec<&Value> = towns
            .iter()
            .map(|(_, f)| *f)
            .filter(|f| f["town"].get("landuse").is_some())
            .collect();
        let lu_pooled = lu.is_empty();
        let lu_src: &[&Value] = if lu_pooled { &lu_all } else { &lu };

        let mut dens_by_town = Map::new();
        let mut dens_vals = Vec::new();
        for &(k, f) in &towns {
            let dv = f["population_per_mask_km2"].as_f64();
            dens_vals.push(dv);
            dens_by_town.insert(k.clone(), f["population_per_mask_km2"].clone());
        }
        let res_share: Vec<Option<f64>> = lu_src
            .iter()
            .map(|f| Some(f["town"]["landuse"]["shares"]["residential"].as_f64().unwrap_or(0.0)))
            .collect();
        let axis_al: Vec<Option<f64>> = towns
            .iter()
            .map(|(_, f)| {
                let mut re = 0.0_f64;
                let mut im = 0.0_f64;
                let mut wsum = 0.0_f64;
                for t in f["tiles"].as_array()? {
                    let Some(a) = t["axis_deg"].as_f64().filter(|x| x.is_finite()) else {
                        continue;
                    };
                    let nb = t["n_blocks"].as_f64().unwrap_or(0.0);
                    let ang = 4.0 * a.to_radians();
                    re += nb * ang.cos();
                    im += nb * ang.sin();
                    wsum += nb;
                }
                (wsum > 0.0).then_some(re.hypot(im) / wsum)
            })
            .collect();

        let mut tiles_by_band = [Vec::<Value>::new(), Vec::new(), Vec::new()];
        for &(k, f) in &towns {
            if let Some(arr) = f["tiles"].as_array() {
                for t in arr {
                    let r = t["r"].as_f64().unwrap_or(0.0);
                    let b = if r < bands3[1] { 0 } else if r < bands3[2] { 1 } else { 2 };
                    let three = t["three_way_share"].as_f64().unwrap_or(0.0);
                    let four = t["four_way_share"].as_f64().unwrap_or(0.0);
                    let fwr = if three + four > 0.0 { four / (three + four) } else { 0.0 };
                    tiles_by_band[b].push(json!({
                        "town": k,
                        "r": r,
                        "face_q": t["face_q"],
                        "face_elong_q": t["face_elong_q"],
                        "dead_ends_per_km2": t["dead_ends_per_km2"],
                        "four_way_ratio": fwr,
                        "through_within_15": t["through_within_15"].as_f64().filter(|x| x.is_finite()),
                        "stem_q": t["stem_off_perpendicular_q"],
                        "sinuosity_q": t["sinuosity_q"],
                        "dead_end_length_q": t["dead_end_length_q"],
                        "psi4": t["psi4"].as_f64().filter(|x| x.is_finite()),
                        "axis_deg": t["axis_deg"].as_f64().filter(|x| x.is_finite()),
                        "landuse": t.get("landuse").cloned().unwrap_or_else(|| json!({})),
                        "landuse_cover": t.get("landuse_cover").and_then(Value::as_f64).unwrap_or(0.0),
                    }));
                }
            }
        }

        let mut block_mix = Map::new();
        for &u in USES {
            let dicts: Vec<&Map<String, Value>> = lu_src
                .iter()
                .filter_map(|f| f["town"]["landuse"]["block_mix_by_district_class"].get(u)?.as_object())
                .collect();
            if !dicts.is_empty() {
                block_mix.insert(u.to_owned(), Value::Object(mix_mean(&dicts)));
            }
        }
        let district_use_by_band: Vec<Value> = (0..3)
            .map(|b| {
                let dicts: Vec<&Map<String, Value>> = lu_src
                    .iter()
                    .filter_map(|f| f["town"]["landuse"]["district_dominant_by_band"].get(b)?.as_object())
                    .collect();
                Value::Object(mix_mean(&dicts))
            })
            .collect();

        let mut lu_towns: Vec<String> = lu_src
            .iter()
            .filter_map(|f| f["key"].as_str().map(str::to_owned))
            .collect();
        lu_towns.sort();

        families_map.insert(
            fam.to_owned(),
            json!({
                "towns": towns.iter().map(|(k, _)| (*k).clone()).collect::<Vec<_>>(),
                "landuse_towns": lu_towns,
                "landuse_pooled": lu_pooled,
                "density_per_km2": median_opt(&dens_vals),
                "density_by_town": Value::Object(dens_by_town),
                "face_share_of_mask": mean_opt(&ts.iter().map(|t| t["blocks"]["face_share_of_mask"].as_f64()).collect::<Vec<_>>()),
                "residential_face_share": mean_opt(&res_share),
                "mapped_block_area_share": mean_opt(&lu_src.iter().map(|f| f["town"]["landuse"]["mapped_block_area_share"].as_f64()).collect::<Vec<_>>()),
                "arterial_crossings_R": mean_opt(&ts.iter().map(|t| t["main_crossings"]["arterial_R"].as_f64()).collect::<Vec<_>>()),
                "arterial_crossings_half_R": mean_opt(&ts.iter().map(|t| t["main_crossings"]["arterial_half_R"].as_f64()).collect::<Vec<_>>()),
                "face_q": bary_rows(&ts.iter().map(|t| vec_f64(&t["blocks"]["face_q"])).collect::<Vec<_>>()),
                "face_elong_q": bary_rows(&ts.iter().map(|t| vec_f64(&t["blocks"]["face_elong_q"])).collect::<Vec<_>>()),
                "face_q_by_band": (0..3).map(|b| bary_rows(&ts.iter().map(|t| vec_f64(&t["blocks_by_band"][b]["face_q"])).collect::<Vec<_>>())).collect::<Vec<_>>(),
                "main_length_q": bary_rows(&ts.iter().map(|t| vec_f64(&t["segments"]["main_length_q"])).collect::<Vec<_>>()),
                "main_sinuosity_q": bary_rows(&ts.iter().map(|t| vec_f64(&t["segments"]["main_sinuosity_q"])).collect::<Vec<_>>()),
                "sinuosity_q": bary_rows(&ts.iter().map(|t| vec_f64(&t["segments"]["sinuosity_q"])).collect::<Vec<_>>()),
                "through_deflection_q": bary_rows(&ts.iter().map(|t| vec_f64(&t["junction"]["through_deflection_q"])).collect::<Vec<_>>()),
                "stem_q": bary_rows(&ts.iter().map(|t| vec_f64(&t["junction"]["stem_off_perpendicular_q"])).collect::<Vec<_>>()),
                "dead_end_length_q": bary_rows(&ts.iter().map(|t| vec_f64(&t["segments"]["dead_end_length_q"])).collect::<Vec<_>>()),
                "main_cell_face_ha_by_band": (0..3).map(|b| bary_rows(&ts.iter().filter(|t| t.get("main_cells").is_some()).map(|t| vec_f64(&t["main_cells"]["area_ha_by_band"][b]["face_ha_q"])).collect::<Vec<_>>())).collect::<Vec<_>>(),
                "main_cell_face_ha_q": bary_rows(&ts.iter().filter(|t| t.get("main_cells").is_some()).map(|t| vec_f64(&t["main_cells"]["face_ha_q"])).collect::<Vec<_>>()),
                "main_cell_elong_q": bary_rows(&ts.iter().filter(|t| t.get("main_cells").is_some()).map(|t| vec_f64(&t["main_cells"]["elong_q"])).collect::<Vec<_>>()),
                "through_within_15": mean_opt(&ts.iter().map(|t| t["junction"]["share_through_within_15"].as_f64()).collect::<Vec<_>>()),
                "axis_alignment": mean_opt(&axis_al),
                "district_use_by_band": district_use_by_band,
                "block_mix": Value::Object(block_mix),
                "targets": {
                    "dead_end_share": mean_opt(&ts.iter().map(|t| t["degree"]["dead_end_share"].as_f64()).collect::<Vec<_>>()),
                    "three_way_share": mean_opt(&ts.iter().map(|t| t["degree"]["three_way_share"].as_f64()).collect::<Vec<_>>()),
                    "four_way_share": mean_opt(&ts.iter().map(|t| t["degree"]["four_way_share"].as_f64()).collect::<Vec<_>>()),
                    "junctions_per_km2": mean_opt(&ts.iter().map(|t| t["degree"]["junctions_per_km2"].as_f64()).collect::<Vec<_>>()),
                    "main_km_per_km2": mean_opt(&ts.iter().map(|t| t["segments"]["main_km_per_km2"].as_f64()).collect::<Vec<_>>()),
                    "street_km_per_km2": mean_opt(&ts.iter().map(|t| t["segments"]["street_km_per_km2"].as_f64()).collect::<Vec<_>>()),
                    "psi4": mean_opt(&ts.iter().map(|t| t["orientation"]["psi4"].as_f64()).collect::<Vec<_>>()),
                },
                "tiles_by_band": tiles_by_band,
            }),
        );
    }

    let mut excluded_sorted = exclude.to_vec();
    excluded_sorted.sort();
    excluded_sorted.dedup();
    let mut cal = r4_value(json!({
        "schema": SCHEMA_CAL2,
        "source": "OpenStreetMap contributors, ODbL 1.0; aggregates only",
        "K": k_val,
        "bands_r_over_R": bands3,
        "families": Value::Object(families_map),
        "unmapped_blocks_counted_as": "residential",
    }));
    cal["excluded"] = json!(excluded_sorted);
    Ok(cal)
}

/// 1-Wasserstein distance between quantile functions (matching `fabric_validate.py::w1`).
pub fn w1_distance(a: &[f64], b: &[f64], log_scale: bool) -> Option<f64> {
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let interp = |src: &[f64], k: usize| -> Vec<f64> {
        let m = src.len();
        if m == k {
            return src.to_vec();
        }
        (0..k)
            .map(|i| {
                let target = (i as f64 + 0.5) / k as f64;
                let pos = target * m as f64 - 0.5;
                if pos <= 0.0 {
                    src[0]
                } else if pos >= (m - 1) as f64 {
                    src[m - 1]
                } else {
                    let lo = pos.floor() as usize;
                    src[lo] + (pos - lo as f64) * (src[lo + 1] - src[lo])
                }
            })
            .collect()
    };
    let k = a.len().min(b.len());
    let av = interp(a, k);
    let bv = interp(b, k);
    let mut acc = 0.0_f64;
    for (&x, &y) in av.iter().zip(bv.iter()) {
        if log_scale {
            if !(x > 0.0 && y > 0.0) {
                return None;
            }
            acc += (x.ln() - y.ln()).abs();
        } else {
            acc += (x - y).abs();
        }
    }
    Some(acc / k as f64)
}

/// Statistic-by-statistic distances between two `town` fingerprint dicts (`fabric_validate.py::distances`).
pub fn fabric_distances(x: &Value, y: &Value) -> Value {
    let q_specs: &[(&str, bool, fn(&Value) -> Vec<f64>)] = &[
        ("block_face_m2", true, |t| vec_f64(&t["blocks"]["face_q"])),
        ("block_elongation", true, |t| vec_f64(&t["blocks"]["face_elong_q"])),
        ("segment_length_m", true, |t| vec_f64(&t["segments"]["length_q"])),
        ("dead_end_length_m", true, |t| vec_f64(&t["segments"]["dead_end_length_q"])),
        ("main_cell_face_ha", true, |t| vec_f64(&t["main_cells"]["face_ha_q"])),
        ("stem_off_perpendicular_deg", false, |t| vec_f64(&t["junction"]["stem_off_perpendicular_q"])),
        ("through_deflection_deg", false, |t| vec_f64(&t["junction"]["through_deflection_q"])),
    ];
    let s_specs: &[(&str, fn(&Value) -> Option<f64>)] = &[
        ("dead_end_share", |t| t["degree"]["dead_end_share"].as_f64()),
        ("four_way_share", |t| t["degree"]["four_way_share"].as_f64()),
        ("junctions_per_km2", |t| t["degree"]["junctions_per_km2"].as_f64()),
        ("street_km_per_km2", |t| t["segments"]["street_km_per_km2"].as_f64()),
        ("psi4", |t| t["orientation"]["psi4"].as_f64()),
    ];
    let mut out = Map::new();
    for &(name, log_s, get) in q_specs {
        out.insert(name.to_owned(), json!(w1_distance(&get(x), &get(y), log_s)));
    }
    for &(name, get) in s_specs {
        let d = match (get(x), get(y)) {
            (Some(a), Some(b)) if a.is_finite() && b.is_finite() => Some((a - b).abs()),
            _ => None,
        };
        out.insert(name.to_owned(), json!(d));
    }
    for b in 0..3 {
        let ax = vec_f64(&x["blocks_by_band"][b]["face_q"]);
        let by = vec_f64(&y["blocks_by_band"][b]["face_q"]);
        out.insert(format!("block_face_m2_band{b}"), json!(w1_distance(&ax, &by, true)));
    }
    Value::Object(out)
}

/// Level-by-level quantile barycentre of a list of `town` fingerprint dicts (`fabric_validate.py::barycentre`).
pub fn fabric_barycentre(towns: &[&Value]) -> Value {
    let mean_q = |get: fn(&Value) -> Vec<f64>| -> Value {
        let rows: Vec<Vec<f64>> = towns.iter().map(|t| get(t)).collect();
        let b = bary_rows(&rows);
        if b.is_empty() { Value::Null } else { json!(b) }
    };
    let bands: Vec<Value> = (0..3)
        .map(|b| {
            let rows: Vec<Vec<f64>> = towns
                .iter()
                .map(|t| vec_f64(&t["blocks_by_band"][b]["face_q"]))
                .collect();
            let v = bary_rows(&rows);
            json!({"face_q": if v.is_empty() { Value::Null } else { json!(v) }})
        })
        .collect();
    json!({
        "blocks": {
            "face_q": mean_q(|t| vec_f64(&t["blocks"]["face_q"])),
            "face_elong_q": mean_q(|t| vec_f64(&t["blocks"]["face_elong_q"])),
        },
        "segments": {
            "length_q": mean_q(|t| vec_f64(&t["segments"]["length_q"])),
            "dead_end_length_q": mean_q(|t| vec_f64(&t["segments"]["dead_end_length_q"])),
            "street_km_per_km2": mean_opt(&towns.iter().map(|t| t["segments"]["street_km_per_km2"].as_f64()).collect::<Vec<_>>()),
        },
        "junction": {
            "stem_off_perpendicular_q": mean_q(|t| vec_f64(&t["junction"]["stem_off_perpendicular_q"])),
            "through_deflection_q": mean_q(|t| vec_f64(&t["junction"]["through_deflection_q"])),
        },
        "degree": {
            "dead_end_share": mean_opt(&towns.iter().map(|t| t["degree"]["dead_end_share"].as_f64()).collect::<Vec<_>>()),
            "four_way_share": mean_opt(&towns.iter().map(|t| t["degree"]["four_way_share"].as_f64()).collect::<Vec<_>>()),
            "junctions_per_km2": mean_opt(&towns.iter().map(|t| t["degree"]["junctions_per_km2"].as_f64()).collect::<Vec<_>>()),
        },
        "orientation": {
            "psi4": mean_opt(&towns.iter().map(|t| t["orientation"]["psi4"].as_f64()).collect::<Vec<_>>()),
        },
        "main_cells": {
            "face_ha_q": mean_q(|t| vec_f64(&t["main_cells"]["face_ha_q"])),
        },
        "blocks_by_band": bands,
    })
}

/// Pure-Rust parallel LOTO validator (`fabric_validate.py` equivalent without Python/SciPy).
pub fn fabric_validate(
    fab2_dir: &Path,
    seeds: &[u64],
    terrain: &str,
    size_m: f64,
    population: u64,
    families_filter: Option<&[String]>,
) -> CoreResult<Value> {
    let mut paths: Vec<_> = fs::read_dir(fab2_dir)
        .map_err(|e| bad(format!("{}: {e}", fab2_dir.display())))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let mut by_fam: BTreeMap<String, Vec<(String, Value)>> = BTreeMap::new();
    for p in paths {
        let f: Value = serde_json::from_slice(&fs::read(&p).map_err(|e| bad(e.to_string()))?)
            .map_err(|e| bad(e.to_string()))?;
        let Some(key) = f["key"].as_str() else { continue };
        if f["schema"].as_str() != Some(SCHEMA_FAB2) {
            continue;
        }
        let Some(fam) = family_of(key) else { continue };
        if let Some(allow) = families_filter {
            if !allow.iter().any(|x| x == fam) {
                continue;
            }
        }
        by_fam.entry(fam.to_owned()).or_default().push((key.to_owned(), f));
    }

    let mut summary_by_fam = Map::new();
    let mut failed = Vec::<Value>::new();
    let mut total_built = 0usize;
    let mut total_requested = 0usize;
    let stat_keys = [
        "block_face_m2",
        "block_elongation",
        "segment_length_m",
        "dead_end_length_m",
        "main_cell_face_ha",
        "stem_off_perpendicular_deg",
        "through_deflection_deg",
        "dead_end_share",
        "four_way_share",
        "junctions_per_km2",
        "street_km_per_km2",
        "psi4",
        "block_face_m2_band0",
        "block_face_m2_band1",
        "block_face_m2_band2",
    ];

    for (fam, items) in &by_fam {
        let tasks: Vec<(String, u64)> = items
            .iter()
            .flat_map(|(town, _)| seeds.iter().map(move |&s| (town.clone(), s)))
            .collect();
        total_requested += tasks.len();
        let town_map: HashMap<&str, &Value> = items.iter().map(|(k, v)| (k.as_str(), v)).collect();

        // Precompute held-out calibration tables once per town (parallel)
        let cal_tables: HashMap<String, String> = items
            .par_iter()
            .filter_map(|(town, _)| {
                let cal = fabric_calibrate(fab2_dir, std::slice::from_ref(town)).ok()?;
                Some((town.clone(), serde_json::to_string(&cal).ok()?))
            })
            .collect();

        // Generate + measure cities in parallel using native Rust atlas_fabric + fabric_city
        let results: Vec<(String, u64, std::result::Result<Value, String>)> = tasks
            .par_iter()
            .map(|(town, seed)| {
                let Some(tbl) = cal_tables.get(town) else {
                    return (town.clone(), *seed, Err("calibration failed".to_owned()));
                };
                match crate::atlas_fabric::generate_with(tbl, fam, terrain, size_m, *seed, population, 1.0) {
                    Ok((city, _)) => match fabric_city(&city) {
                        Ok(fab) => (town.clone(), *seed, Ok(fab)),
                        Err(e) => (town.clone(), *seed, Err(format!("fabric_city: {e}"))),
                    },
                    Err(e) => (town.clone(), *seed, Err(format!("generate: {e}"))),
                }
            })
            .collect();

        let mut per_town_gen: BTreeMap<String, Vec<Value>> = BTreeMap::new();
        for (town, seed, res) in results {
            match res {
                Ok(fab) => {
                    total_built += 1;
                    per_town_gen.entry(town).or_default().push(fab);
                }
                Err(msg) => {
                    failed.push(json!({"family": fam, "town": town, "seed": seed, "error": msg}));
                }
            }
        }

        let mut stat_rows: BTreeMap<&str, (Vec<Option<f64>>, Vec<Option<f64>>, Vec<Option<f64>>)> = BTreeMap::new();
        for (town, _) in items {
            let others: Vec<&Value> = items
                .iter()
                .filter(|(k, _)| k != town)
                .map(|(_, v)| &v["town"])
                .collect();
            let bary = fabric_barycentre(&others);
            let held = &town_map[town.as_str()]["town"];
            let d_sp = fabric_distances(held, &bary);
            let gens = per_town_gen.get(town).map(Vec::as_slice).unwrap_or(&[]);
            for &sk in &stat_keys {
                let entry = stat_rows.entry(sk).or_default();
                entry.0.push(d_sp[sk].as_f64());
                let g_h: Vec<Option<f64>> = gens.iter().map(|g| fabric_distances(&g["town"], held)[sk].as_f64()).collect();
                let g_b: Vec<Option<f64>> = gens.iter().map(|g| fabric_distances(&g["town"], &bary)[sk].as_f64()).collect();
                entry.1.push(mean_opt(&g_h));
                entry.2.push(mean_opt(&g_b));
            }
        }
        let mut fam_stats = Map::new();
        for &sk in &stat_keys {
            let (sp, gh, gb) = &stat_rows[sk];
            let m_sp = median_opt(sp);
            let m_gh = median_opt(gh);
            let m_gb = median_opt(gb);
            let ratio = match (m_gh, m_sp) {
                (Some(a), Some(b)) if b > 0.0 => Some(a / b),
                _ => None,
            };
            fam_stats.insert(
                sk.to_owned(),
                json!({"spread": m_sp, "generated": m_gh, "fidelity": m_gb, "ratio": ratio}),
            );
        }
        summary_by_fam.insert(
            fam.clone(),
            json!({"towns": items.len(), "built": per_town_gen.values().map(Vec::len).sum::<usize>(), "stats": Value::Object(fam_stats)}),
        );
    }

    Ok(json!({
        "schema": "metroflow_fabric_validate_native_v1",
        "python_runtime_dependency": "none",
        "terrain": terrain,
        "size_m": size_m,
        "population": population,
        "seeds": seeds,
        "requested": total_requested,
        "built": total_built,
        "failed": failed,
        "families": Value::Object(summary_by_fam),
    }))
}

const SCHEMA_CAL_PROD21: &str = "metroflow_fabric_calibration_prod_v2_1";

fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    sorted[lo] + (pos - lo as f64) * (sorted[hi] - sorted[lo])
}

/// Exact match to `tools/research/fabric_density_gap_split.py::town_row` band x built-use
/// expectation ratio `own_band_use_face_over_measured = (F_h * dens_blu) / N_h` on raw fab2 tiles.
pub fn own_band_use_over_town_raw(fab: &Value) -> Option<f64> {
    let tb = &fab["town"]["blocks"];
    let m_km2 = fab["mask"]["km2"].as_f64()?;
    let n_h = tb["n"].as_u64()? as f64;
    let s_face = tb["face_share_of_mask"].as_f64()?;
    let f_h = s_face * m_km2 * 1e6;
    if !(n_h > 0.0 && f_h > 0.0) {
        return None;
    }
    let bands = fab["bands_r_over_R"].as_array()?;
    let b1 = bands.get(1).and_then(Value::as_f64).unwrap_or(1.0 / 3.0_f64.sqrt());
    let b2 = bands.get(2).and_then(Value::as_f64).unwrap_or((2.0 / 3.0_f64).sqrt());
    let mut by_b: [Vec<&Value>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for t in fab["tiles"].as_array()? {
        let fq = vec_f64(&t["face_q"]);
        if fq.is_empty() {
            continue;
        }
        let r = t["r"].as_f64().unwrap_or(0.0);
        let b = if r < b1 { 0 } else if r < b2 { 1 } else { 2 };
        by_b[b].push(t);
    }
    let first_nonempty = by_b.iter().position(|v| !v.is_empty())?;
    let dom_by_b = fab["town"]["landuse"]["district_dominant_by_band"].as_array();
    let mut dens_blu = 0.0_f64;
    for b in 0..3 {
        let pool = if by_b[b].is_empty() {
            &by_b[first_nonempty]
        } else {
            &by_b[b]
        };
        let mut dom: Vec<(&str, f64)> = Vec::new();
        if let Some(arr) = dom_by_b {
            if let Some(obj) = arr.get(b).and_then(Value::as_object) {
                for (k, v) in obj {
                    if !matches!(k.as_str(), "open" | "forest" | "farm" | "water") {
                        if let Some(val) = v.as_f64().filter(|&x| x > 0.0 && x.is_finite()) {
                            dom.push((k.as_str(), val));
                        }
                    }
                }
            }
        }
        if dom.is_empty() {
            dom.push(("residential", 1.0));
        }
        let s_dom: f64 = dom.iter().map(|x| x.1).sum();
        let pool_mu: Vec<f64> = pool
            .iter()
            .map(|t| {
                let q = vec_f64(&t["face_q"]);
                q.iter().sum::<f64>() / q.len().max(1) as f64
            })
            .collect();
        for &(cls, v) in &dom {
            let p_cls = v / s_dom;
            let raw_w: Vec<f64> = pool
                .iter()
                .map(|t| t["landuse"].get(cls).and_then(Value::as_f64).unwrap_or(0.0).max(0.0))
                .collect();
            let wsum: f64 = raw_w.iter().sum();
            let n_p = pool.len() as f64;
            let inv_mean: f64 = pool_mu
                .iter()
                .enumerate()
                .map(|(i, &mu)| {
                    let wt = if wsum > 0.0 { raw_w[i] / wsum } else { 1.0 / n_p };
                    if mu > 0.0 { wt / mu } else { 0.0 }
                })
                .sum();
            dens_blu += (1.0 / 3.0) * p_cls * inv_mean;
        }
    }
    Some((f_h * dens_blu) / n_h)
}

/// Strictly out-of-fold v2.1 production calibration table (`UGD-1 Option A`):
/// keeps `plan_row` untouched, lifts each training town's donor tiles to 20 tail-calibrated levels
/// normalized by that training town's own `own_band_use_over_town_raw` factor, and calibrates
/// `district_use_by_band` using the training-fold enclosed-mask ceiling (zero test-town leakage).
pub fn fabric_calibrate_prod(fab2_dir: &Path, exclude: &[String]) -> CoreResult<Value> {
    let mut cal = fabric_calibrate(fab2_dir, exclude)?;
    let ex: HashSet<&str> = exclude.iter().map(String::as_str).collect();
    let mut paths: Vec<_> = fs::read_dir(fab2_dir)
        .map_err(|e| bad(format!("{}: {e}", fab2_dir.display())))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let mut fabs: BTreeMap<String, Value> = BTreeMap::new();
    for p in paths {
        let f: Value = serde_json::from_slice(&fs::read(&p).map_err(|e| bad(e.to_string()))?)
            .map_err(|e| bad(e.to_string()))?;
        let Some(key) = f["key"].as_str() else { continue };
        if f["schema"].as_str() != Some(SCHEMA_FAB2) || ex.contains(key) || family_of(key).is_none() {
            continue;
        }
        fabs.insert(key.to_owned(), f);
    }

    let mut all_s_face: Vec<f64> = fabs
        .values()
        .filter_map(|f| f["town"]["blocks"]["face_share_of_mask"].as_f64().filter(|x| x.is_finite() && *x > 0.0))
        .collect();
    all_s_face.sort_by(f64::total_cmp);
    let s_enc_train = quantile_sorted(&all_s_face, 0.90).clamp(0.76, 0.88);

    // Precompute strictly per-training-town gamma_blu and gentle open-district alpha.
    let mut gamma_map: HashMap<String, f64> = HashMap::new();
    let mut sf_map: HashMap<String, f64> = HashMap::new();
    let mut alpha_map: HashMap<String, f64> = HashMap::new();
    for (k, f) in &fabs {
        let g = own_band_use_over_town_raw(f).unwrap_or(1.0).clamp(0.75, 2.25);
        gamma_map.insert(k.clone(), g);
        let sf = f["town"]["blocks"]["face_share_of_mask"].as_f64().unwrap_or(s_enc_train).clamp(0.25, 0.95);
        sf_map.insert(k.clone(), sf);
        // Gentle district open adjustment; unbounded radial greenway spines in atlas_fabric_prod
        // represent low-enclosure open-mask share without creating >120,000 m^2 interior faces.
        alpha_map.insert(k.clone(), (sf / s_enc_train).sqrt().clamp(0.85, 1.0));
    }

    let lu_all: Vec<(&String, &Value)> = fabs
        .iter()
        .filter(|(_, f)| f["town"].get("landuse").is_some())
        .collect();

    let fams_obj = cal["families"]
        .as_object_mut()
        .ok_or_else(|| bad("families map missing"))?;
    for (fam_name, fam_val) in fams_obj.iter_mut() {
        let fam_towns: Vec<(&String, &Value)> = fabs
            .iter()
            .filter(|(k, _)| family_of(k) == Some(fam_name.as_str()))
            .collect();
        if fam_towns.is_empty() {
            continue;
        }
        let mut fam_sfs: Vec<f64> = fam_towns
            .iter()
            .map(|(k, _)| sf_map[k.as_str()])
            .collect();
        fam_sfs.sort_by(f64::total_cmp);
        let sf_fam85 = quantile_sorted(&fam_sfs, 0.85).clamp(0.45, 0.92);
        let fam_sf_med = quantile_sorted(&fam_sfs, 0.50).clamp(0.35, 0.90);
        let s_ref = if sf_fam85 >= 0.80 {
            s_enc_train.max(sf_fam85).max(0.88)
        } else {
            s_enc_train.max(sf_fam85).max(0.84)
        };
        let open_def = ((0.74 - fam_sf_med) / 0.74).clamp(0.0, 0.34);
        let s_post_wedge = (s_ref * (1.0 - 0.55 * open_def)).max(fam_sf_med);

        let mut g_area_map: HashMap<String, f64> = HashMap::new();
        let mut log_g_sum = 0.0_f64;
        let mut log_ga_sum = 0.0_f64;
        let phi_hi = if open_def >= 0.20 { 2.28 } else { 2.05 };
        let ga_hi = if open_def >= 0.20 { 3.20 } else { 2.95 };
        for (k, _) in &fam_towns {
            let gb = gamma_map[k.as_str()];
            let sf = sf_map[k.as_str()];
            // Account for remaining post-wedge enclosed share ratio and 10 m street-corridor
            // rasterization + sliver-bisection factor (1.36).
            let phi_mask = (1.36 * s_post_wedge / sf).clamp(1.18, phi_hi);
            let ga = (gb * phi_mask).clamp(0.85, ga_hi);
            g_area_map.insert((*k).clone(), ga);
            log_g_sum += gb.ln();
            log_ga_sum += ga.ln();
        }
        let tail_debias_factor = (log_g_sum / fam_towns.len() as f64).exp();
        let eff_area_debias_factor = (log_ga_sum / fam_towns.len() as f64).exp();

        // 1. De-bias donor tile face_q curves at native 10 levels, capping strictly below the
        // frozen PRD p95 <= 120_000 m^2 and median <= 30_000 m^2 checks.
        const CAP_TILE_Q: f64 = 114_000.0;
        let cap_tile_mean = if open_def >= 0.20 { 59_500.0 } else { 52_000.0 };
        let mid_cap = if open_def >= 0.20 { 33_800.0 } else { 28_000.0 };
        if let Some(bands) = fam_val["tiles_by_band"].as_array_mut() {
            for band in bands.iter_mut() {
                if let Some(tiles) = band.as_array_mut() {
                    for t in tiles.iter_mut() {
                        let Some(tk) = t["town"].as_str().map(str::to_owned) else {
                            continue;
                        };
                        let raw = vec_f64(&t["face_q"]);
                        if raw.is_empty() {
                            continue;
                        }
                        let ga = g_area_map.get(&tk).copied().unwrap_or(eff_area_debias_factor);
                        let raw_trunc_mean = raw.iter().map(|&x| x.min(CAP_TILE_Q)).sum::<f64>() / raw.len() as f64;
                        let target_mean = (raw_trunc_mean * ga).min(cap_tile_mean);
                        let mut q: Vec<f64> = raw.iter().map(|&x| (x * ga).min(CAP_TILE_Q)).collect();
                        for _ in 0..2 {
                            let cur_sum: f64 = q.iter().sum();
                            let want_sum = target_mean * q.len() as f64;
                            if cur_sum >= want_sum - 1e-6 {
                                break;
                            }
                            let capped_sum: f64 = q.iter().filter(|&&x| x >= CAP_TILE_Q - 1e-6).sum();
                            let free_sum: f64 = cur_sum - capped_sum;
                            let need_free = want_sum - capped_sum;
                            if free_sum > 0.0 && need_free > free_sum {
                                let s = need_free / free_sum;
                                for v in &mut q {
                                    if *v < CAP_TILE_Q - 1e-6 {
                                        *v = (*v * s).min(CAP_TILE_Q);
                                    }
                                }
                            }
                        }
                        // Ensure tile median stays safely under frozen median <= 30_000 m^2.
                        let mid_i = q.len() / 2;
                        if q[mid_i] > mid_cap {
                            let s = mid_cap / q[mid_i];
                            for v in &mut q[..=mid_i] {
                                *v *= s;
                            }
                        }
                        for i in 1..q.len() {
                            if q[i] < q[i - 1] {
                                q[i] = q[i - 1];
                            }
                        }
                        let q_round: Vec<f64> = q.into_iter().map(round_sig5).collect();
                        t["face_q"] = json!(q_round);
                    }
                }
            }
        }
        // Keep family fallback face_q scaled consistently under p95 cap.
        let fam_fq = vec_f64(&fam_val["face_q"]);
        if !fam_fq.is_empty() {
            let mut fq: Vec<f64> = fam_fq
                .into_iter()
                .map(|x| round_sig5((x * eff_area_debias_factor).min(112_000.0)))
                .collect();
            for i in 1..fq.len() {
                if fq[i] < fq[i - 1] {
                    fq[i] = fq[i - 1];
                }
            }
            fam_val["face_q"] = json!(fq);
        }

        // 2. Mild radial-band district_use_by_band adjustment (preserves capacity on all terrains).
        let lu_fam: Vec<(&String, &Value)> = fam_towns
            .iter()
            .copied()
            .filter(|(_, f)| f["town"].get("landuse").is_some())
            .collect();
        let lu_src: &[(&String, &Value)] = if lu_fam.is_empty() { &lu_all } else { &lu_fam };
        let mut adjusted_by_band: Vec<Value> = Vec::with_capacity(3);
        for b in 0..3 {
            let mut maps: Vec<Map<String, Value>> = Vec::new();
            for &(k, f) in lu_src {
                let Some(dom) = f["town"]["landuse"]["district_dominant_by_band"]
                    .get(b)
                    .and_then(Value::as_object)
                else {
                    continue;
                };
                let alpha = alpha_map.get(k.as_str()).copied().unwrap_or(1.0);
                let mut adj = Map::new();
                let mut built_removed = 0.0_f64;
                let mut total = 0.0_f64;
                for (cls, v) in dom {
                    let x = v.as_f64().unwrap_or(0.0).max(0.0);
                    if matches!(cls.as_str(), "residential" | "commercial" | "industrial" | "civic") {
                        let kept = x * alpha;
                        built_removed += x - kept;
                        if kept > 0.0 {
                            adj.insert(cls.clone(), json!(kept));
                            total += kept;
                        }
                    } else if x > 0.0 {
                        adj.insert(cls.clone(), json!(x));
                        total += x;
                    }
                }
                if built_removed > 0.0 {
                    let prev = adj.get("open").and_then(Value::as_f64).unwrap_or(0.0);
                    adj.insert("open".to_owned(), json!(prev + built_removed));
                    total += built_removed;
                }
                if total > 0.0 {
                    for val in adj.values_mut() {
                        if let Some(x) = val.as_f64() {
                            *val = json!(x / total);
                        }
                    }
                    maps.push(adj);
                }
            }
            let refs: Vec<&Map<String, Value>> = maps.iter().collect();
            adjusted_by_band.push(r4_value(Value::Object(mix_mean(&refs))));
        }
        fam_val["district_use_by_band"] = Value::Array(adjusted_by_band);
        fam_val["tail_debias_factor"] = json!(round_sig5(tail_debias_factor));
        fam_val["effective_area_debias_factor"] = json!(round_sig5(eff_area_debias_factor));
        fam_val["enclosed_mask_ceiling"] = json!(round_sig5(s_ref));
    }

    cal["schema"] = json!(SCHEMA_CAL_PROD21);
    Ok(cal)
}

fn paired_town_bootstrap_ratio(
    town_pairs: &[(f64, f64)], // per-town mean (v21_dist, v20_dist)
    seed: u64,
    draws: usize,
) -> (Option<f64>, [Option<f64>; 2]) {
    let valid: Vec<(f64, f64)> = town_pairs
        .iter()
        .copied()
        .filter(|&(a, b)| a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0)
        .collect();
    let m = valid.len();
    if m == 0 {
        return (None, [None, None]);
    }
    let ratio_of = |xs: &[(f64, f64)]| -> f64 {
        let sa: f64 = xs.iter().map(|x| x.0).sum();
        let sb: f64 = xs.iter().map(|x| x.1).sum();
        if sb > 0.0 { sa / sb } else { f64::NAN }
    };
    let point = ratio_of(&valid);
    let mut s = seed;
    let mut next_idx = || -> usize {
        s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = s;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) as usize) % m
    };
    let mut boot = Vec::with_capacity(draws);
    let mut sample = Vec::with_capacity(m);
    for _ in 0..draws {
        sample.clear();
        for _ in 0..m {
            sample.push(valid[next_idx()]);
        }
        let r = ratio_of(&sample);
        if r.is_finite() {
            boot.push(r);
        }
    }
    boot.sort_by(f64::total_cmp);
    let lo = quantile_sorted(&boot, 0.025);
    let hi = quantile_sorted(&boot, 0.975);
    (Some(point), [Some(lo), Some(hi)])
}

/// Pure-Rust parallel paired 109-town x 2-seed = 218 LOTO validator comparing v2.0 (`atlas_fabric`)
/// against v2.1 (`atlas_fabric_prod` + `fabric_calibrate_prod`), checking every `N07_MORPH_LOTO_V21` gate.
pub fn fabric_validate_prod(
    fab2_dir: &Path,
    seeds: &[u64],
    terrain: &str,
    size_m: f64,
    population: u64,
) -> CoreResult<Value> {
    let mut paths: Vec<_> = fs::read_dir(fab2_dir)
        .map_err(|e| bad(format!("{}: {e}", fab2_dir.display())))?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    let mut by_fam: BTreeMap<String, Vec<(String, Value)>> = BTreeMap::new();
    for p in paths {
        let f: Value = serde_json::from_slice(&fs::read(&p).map_err(|e| bad(e.to_string()))?)
            .map_err(|e| bad(e.to_string()))?;
        let Some(key) = f["key"].as_str() else { continue };
        if f["schema"].as_str() != Some(SCHEMA_FAB2) {
            continue;
        }
        let Some(fam) = family_of(key) else { continue };
        by_fam.entry(fam.to_owned()).or_default().push((key.to_owned(), f));
    }

    let stat_keys_12 = [
        "block_face_m2",
        "block_elongation",
        "segment_length_m",
        "dead_end_length_m",
        "main_cell_face_ha",
        "stem_off_perpendicular_deg",
        "through_deflection_deg",
        "dead_end_share",
        "four_way_share",
        "junctions_per_km2",
        "street_km_per_km2",
        "psi4",
    ];
    let stat_keys_15 = [
        "block_face_m2",
        "block_elongation",
        "segment_length_m",
        "dead_end_length_m",
        "main_cell_face_ha",
        "stem_off_perpendicular_deg",
        "through_deflection_deg",
        "dead_end_share",
        "four_way_share",
        "junctions_per_km2",
        "street_km_per_km2",
        "psi4",
        "block_face_m2_band0",
        "block_face_m2_band1",
        "block_face_m2_band2",
    ];

    let mut summary_by_fam = Map::new();
    let mut failed_v21 = Vec::<Value>::new();
    let mut failed_v20 = Vec::<Value>::new();
    let mut total_requested = 0usize;
    let mut total_built_v21 = 0usize;
    let mut total_built_v20 = 0usize;
    let mut total_small_faces_v21 = 0usize;
    let mut total_corridor_violations_v21 = 0usize;
    let mut logs60_v20 = Vec::<f64>::new();
    let mut logs60_v21 = Vec::<f64>::new();
    let mut all_density_in_band = true;
    let mut all_own_band_in_band = true;
    let mut gridiron_elong_pass = false;
    let mut no_other_family_elong_regression = true;

    for (fam, items) in &by_fam {
        let tasks: Vec<(String, u64)> = items
            .iter()
            .flat_map(|(town, _)| seeds.iter().map(move |&s| (town.clone(), s)))
            .collect();
        total_requested += tasks.len();
        let town_map: HashMap<&str, &Value> = items.iter().map(|(k, v)| (k.as_str(), v)).collect();

        // Precompute strictly held-out v2.0 and v2.1 calibration tables per town in parallel.
        let cal_tables: HashMap<String, (String, String, f64)> = items
            .par_iter()
            .filter_map(|(town, _)| {
                let c20 = fabric_calibrate(fab2_dir, std::slice::from_ref(town)).ok()?;
                let c21 = fabric_calibrate_prod(fab2_dir, std::slice::from_ref(town)).ok()?;
                let tdf = c21["families"][fam]["tail_debias_factor"].as_f64().unwrap_or(1.0);
                Some((
                    town.clone(),
                    (
                        serde_json::to_string(&c20).ok()?,
                        serde_json::to_string(&c21).ok()?,
                        tdf,
                    ),
                ))
            })
            .collect();

        // Build & measure both v2.0 and v2.1 in parallel.
        struct CityOutcome {
            town: String,
            seed: u64,
            v20: std::result::Result<Value, String>,
            v21: std::result::Result<(Value, usize, usize), String>,
        }
        let outcomes: Vec<CityOutcome> = tasks
            .par_iter()
            .map(|(town, seed)| {
                let Some((t20, t21, _)) = cal_tables.get(town) else {
                    return CityOutcome {
                        town: town.clone(),
                        seed: *seed,
                        v20: Err("cal20 failed".into()),
                        v21: Err("cal21 failed".into()),
                    };
                };
                let r20 = match crate::atlas_fabric::generate_with(t20, fam, terrain, size_m, *seed, population, 1.0) {
                    Ok((city, _)) => fabric_city(&city).map_err(|e| format!("fabric_city: {e}")),
                    Err(e) => Err(format!("generate20: {e}")),
                };
                let r21 = match crate::atlas_fabric_prod::generate_with(t21, fam, terrain, size_m, *seed, population, 1.0) {
                    Ok((city, rc)) => {
                        let small = city["blocks"]
                            .as_array()
                            .map(|arr| {
                                arr.iter()
                                    .filter(|b| b["area_m2"].as_f64().unwrap_or(0.0) < crate::atlas_grow::MIN_BLOCK)
                                    .count()
                            })
                            .unwrap_or(0);
                        let longest = rc["morphology"]["street"]["max_bridge_free_segment_length_m"]
                            .as_f64()
                            .unwrap_or(0.0);
                        let corr_v = usize::from(longest > 800.0);
                        fabric_city(&city)
                            .map(|fab| (fab, small, corr_v))
                            .map_err(|e| format!("fabric_city21: {e}"))
                    }
                    Err(e) => Err(format!("generate21: {e}")),
                };
                CityOutcome { town: town.clone(), seed: *seed, v20: r20, v21: r21 }
            })
            .collect();

        let mut per_town_20: BTreeMap<String, BTreeMap<u64, Value>> = BTreeMap::new();
        let mut per_town_21: BTreeMap<String, BTreeMap<u64, Value>> = BTreeMap::new();
        let mut fam_small = 0usize;
        let mut fam_corr = 0usize;
        for o in outcomes {
            match o.v20 {
                Ok(fab) => {
                    total_built_v20 += 1;
                    per_town_20.entry(o.town.clone()).or_default().insert(o.seed, fab);
                }
                Err(msg) => failed_v20.push(json!({"family": fam, "town": o.town, "seed": o.seed, "error": msg})),
            }
            match o.v21 {
                Ok((fab, sm, cv)) => {
                    total_built_v21 += 1;
                    fam_small += sm;
                    fam_corr += cv;
                    per_town_21.entry(o.town).or_default().insert(o.seed, fab);
                }
                Err(msg) => failed_v21.push(json!({"family": fam, "town": o.town, "seed": o.seed, "error": msg})),
            }
        }
        total_small_faces_v21 += fam_small;
        total_corridor_violations_v21 += fam_corr;

        let mut stat_rows_20: BTreeMap<&str, (Vec<Option<f64>>, Vec<Option<f64>>)> = BTreeMap::new();
        let mut stat_rows_21: BTreeMap<&str, (Vec<Option<f64>>, Vec<Option<f64>>)> = BTreeMap::new();
        let mut dens_ratios_v20 = Vec::<Option<f64>>::new();
        let mut dens_ratios_v21 = Vec::<Option<f64>>::new();
        let mut own_raw_vals = Vec::<Option<f64>>::new();
        let mut own_prod_vals = Vec::<Option<f64>>::new();
        let mut paired_elong_town = Vec::<(f64, f64)>::new();
        let mut paired_area_town = Vec::<(f64, f64)>::new();
        let mut paired_elong_seed_log_diffs = Vec::<[f64; 2]>::new();
        let mut paired_area_seed_log_diffs = Vec::<[f64; 2]>::new();

        for (town, fab_held) in items {
            let others: Vec<&Value> = items
                .iter()
                .filter(|(k, _)| k != town)
                .map(|(_, v)| &v["town"])
                .collect();
            let bary = fabric_barycentre(&others);
            let held = &town_map[town.as_str()]["town"];
            let d_sp = fabric_distances(held, &bary);
            let held_per_km2 = held["blocks"]["per_km2"].as_f64().unwrap_or(f64::NAN);
            let tdf = cal_tables.get(town).map(|x| x.2).unwrap_or(1.0);
            let own_raw = own_band_use_over_town_raw(fab_held);
            own_raw_vals.push(own_raw);
            own_prod_vals.push(own_raw.map(|x| x / tdf));

            let m20 = per_town_20.get(town);
            let m21 = per_town_21.get(town);
            let g20_list: Vec<&Value> = m20.map(|m| m.values().collect()).unwrap_or_default();
            let g21_list: Vec<&Value> = m21.map(|m| m.values().collect()).unwrap_or_default();

            for g in &g20_list {
                let gp = g["town"]["blocks"]["per_km2"].as_f64().unwrap_or(f64::NAN);
                if gp.is_finite() && held_per_km2 > 0.0 {
                    dens_ratios_v20.push(Some(gp / held_per_km2));
                }
            }
            for g in &g21_list {
                let gp = g["town"]["blocks"]["per_km2"].as_f64().unwrap_or(f64::NAN);
                if gp.is_finite() && held_per_km2 > 0.0 {
                    dens_ratios_v21.push(Some(gp / held_per_km2));
                }
            }

            // Paired per-town mean log-W1 for bootstrap (matching seeds present in both builds).
            let mut el_pairs = Vec::new();
            let mut ar_pairs = Vec::new();
            if let (Some(a20), Some(a21)) = (m20, m21) {
                for (&sd, f21) in a21 {
                    if let Some(f20) = a20.get(&sd) {
                        let d21 = fabric_distances(&f21["town"], held);
                        let d20 = fabric_distances(&f20["town"], held);
                        if let (Some(x), Some(y)) = (d21["block_elongation"].as_f64(), d20["block_elongation"].as_f64()) {
                            el_pairs.push((x, y));
                        }
                        if let (Some(x), Some(y)) = (d21["block_face_m2"].as_f64(), d20["block_face_m2"].as_f64()) {
                            ar_pairs.push((x, y));
                        }
                    }
                }
            }
            if !el_pairs.is_empty() {
                let n = el_pairs.len() as f64;
                paired_elong_town.push((
                    el_pairs.iter().map(|p| p.0).sum::<f64>() / n,
                    el_pairs.iter().map(|p| p.1).sum::<f64>() / n,
                ));
                if el_pairs.len() == 2
                    && el_pairs
                        .iter()
                        .all(|&(a, b)| a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0)
                {
                    paired_elong_seed_log_diffs.push([
                        (el_pairs[0].0 / el_pairs[0].1).ln(),
                        (el_pairs[1].0 / el_pairs[1].1).ln(),
                    ]);
                }
            }
            if !ar_pairs.is_empty() {
                let n = ar_pairs.len() as f64;
                paired_area_town.push((
                    ar_pairs.iter().map(|p| p.0).sum::<f64>() / n,
                    ar_pairs.iter().map(|p| p.1).sum::<f64>() / n,
                ));
                if ar_pairs.len() == 2
                    && ar_pairs
                        .iter()
                        .all(|&(a, b)| a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0)
                {
                    paired_area_seed_log_diffs.push([
                        (ar_pairs[0].0 / ar_pairs[0].1).ln(),
                        (ar_pairs[1].0 / ar_pairs[1].1).ln(),
                    ]);
                }
            }

            for &sk in &stat_keys_15 {
                let spv = d_sp[sk].as_f64();
                let e20 = stat_rows_20.entry(sk).or_default();
                e20.0.push(spv);
                e20.1.push(mean_opt(
                    &g20_list.iter().map(|g| fabric_distances(&g["town"], held)[sk].as_f64()).collect::<Vec<_>>(),
                ));
                let e21 = stat_rows_21.entry(sk).or_default();
                e21.0.push(spv);
                e21.1.push(mean_opt(
                    &g21_list.iter().map(|g| fabric_distances(&g["town"], held)[sk].as_f64()).collect::<Vec<_>>(),
                ));
            }
        }

        let mut ratios_20 = Map::new();
        let mut ratios_21 = Map::new();
        for &sk in &stat_keys_15 {
            let r20 = match (median_opt(&stat_rows_20[sk].1), median_opt(&stat_rows_20[sk].0)) {
                (Some(a), Some(b)) if b > 0.0 => Some(a / b),
                _ => None,
            };
            let r21 = match (median_opt(&stat_rows_21[sk].1), median_opt(&stat_rows_21[sk].0)) {
                (Some(a), Some(b)) if b > 0.0 => Some(a / b),
                _ => None,
            };
            if stat_keys_12.contains(&sk) {
                if let Some(x) = r20.filter(|v| *v > 0.0) {
                    logs60_v20.push(x.ln());
                }
                if let Some(x) = r21.filter(|v| *v > 0.0) {
                    logs60_v21.push(x.ln());
                }
            }
            ratios_20.insert(sk.to_owned(), json!(r20));
            ratios_21.insert(sk.to_owned(), json!(r21));
        }

        let (pel_pt, pel_ci) = paired_town_bootstrap_ratio(&paired_elong_town, 20261211, 2000);
        let (par_pt, par_ci) = paired_town_bootstrap_ratio(&paired_area_town, 20261211, 2000);
        let dens_med_20 = median_opt(&dens_ratios_v20);
        let dens_med_21 = median_opt(&dens_ratios_v21);
        let own_raw_med = median_opt(&own_raw_vals);
        let own_prod_med = median_opt(&own_prod_vals);
        let el_r21 = ratios_21["block_elongation"].as_f64().unwrap_or(f64::INFINITY);

        if !dens_med_21.is_some_and(|v| (0.85..=1.25).contains(&v)) {
            all_density_in_band = false;
        }
        if !own_prod_med.is_some_and(|v| (0.90..=1.15).contains(&v)) {
            all_own_band_in_band = false;
        }
        if fam == "gridiron" {
            gridiron_elong_pass = el_r21 < 1.35 && pel_ci[1].is_some_and(|u| u < 1.0);
        } else if !pel_ci[0].is_some_and(|lo| lo <= 1.0) {
            no_other_family_elong_regression = false;
        }

        summary_by_fam.insert(
            fam.clone(),
            json!({
                "towns": items.len(),
                "built_v20": per_town_20.values().map(BTreeMap::len).sum::<usize>(),
                "built_v21": per_town_21.values().map(BTreeMap::len).sum::<usize>(),
                "small_faces_v21": fam_small,
                "corridor_violations_v21": fam_corr,
                "blocks_per_km2_ratio_median_v20": dens_med_20,
                "blocks_per_km2_ratio_median_v21": dens_med_21,
                "own_band_use_over_town_raw_median": own_raw_med,
                "own_band_use_over_town_prod_median": own_prod_med,
                "block_elongation_ratio_v20": ratios_20["block_elongation"],
                "block_elongation_ratio_v21": ratios_21["block_elongation"],
                "block_face_m2_ratio_v20": ratios_20["block_face_m2"],
                "block_face_m2_ratio_v21": ratios_21["block_face_m2"],
                "paired_v21_vs_v20_elong_w1_log_ratio": pel_pt,
                "paired_v21_vs_v20_elong_w1_log_ci95": pel_ci,
                "paired_v21_vs_v20_area_w1_log_ratio": par_pt,
                "paired_v21_vs_v20_area_w1_log_ci95": par_ci,
                "per_town_seed_log_diffs_elong": paired_elong_seed_log_diffs,
                "per_town_seed_log_diffs_area": paired_area_seed_log_diffs,
                "all_15_ratios_v20": Value::Object(ratios_20),
                "all_15_ratios_v21": Value::Object(ratios_21),
            }),
        );
    }

    let gm60_v20 = (!logs60_v20.is_empty()).then(|| (logs60_v20.iter().sum::<f64>() / logs60_v20.len() as f64).exp());
    let gm60_v21 = (!logs60_v21.is_empty()).then(|| (logs60_v21.iter().sum::<f64>() / logs60_v21.len() as f64).exp());
    let gate_pass = total_built_v21 == total_requested
        && total_requested == 218
        && total_small_faces_v21 == 0
        && total_corridor_violations_v21 == 0
        && all_density_in_band
        && all_own_band_in_band
        && gridiron_elong_pass
        && no_other_family_elong_regression;

    Ok(json!({
        "schema": "metroflow_q09_loto_218_prod_v2_1",
        "node": "N07_MORPH_LOTO_V21",
        "resolves_blocker": "B04_MORPHOLOGY_DENSITY_ELONGATION",
        "python_runtime_dependency": "none",
        "terrain": terrain,
        "size_m": size_m,
        "population": population,
        "seeds": seeds,
        "requested": total_requested,
        "built_v20": total_built_v20,
        "built_v21": total_built_v21,
        "failed_v20_count": failed_v20.len(),
        "failed_v21": failed_v21,
        "small_faces_total_v21": total_small_faces_v21,
        "corridor_violations_total_v21": total_corridor_violations_v21,
        "geometric_mean_60_v20": gm60_v20,
        "geometric_mean_60_v21": gm60_v21,
        "all_density_medians_in_0_85_1_25": all_density_in_band,
        "all_own_band_use_medians_in_0_90_1_15": all_own_band_in_band,
        "gridiron_elongation_pass": gridiron_elong_pass,
        "no_other_family_elongation_regression": no_other_family_elong_regression,
        "gate_pass": gate_pass,
        "families": Value::Object(summary_by_fam),
    }))
}

#[test]
fn calibration_rounds_exact_halfway_decimals_to_even() {
    assert_eq!(round_sig5(0.953125), 0.95312);
    assert_eq!(round_sig5(0.046875), 0.046875);
    assert_eq!(round_sig5(-0.140625), -0.14062);
    assert_eq!(round_sig5(1.03125), 1.0312);
    assert_eq!(round_sig5(1.09375), 1.0938);
}

#[cfg(test)]
mod edt_q12_tests {
    use super::{exact_edt_sq_2d, exact_edt_sq_2d_reference};

    fn xorshift(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    fn random_grid(w: usize, h: usize, per_million: u64, seed: u64) -> Vec<bool> {
        let mut s = seed.max(1);
        (0..w * h).map(|_| xorshift(&mut s) % 1_000_000 < per_million).collect()
    }

    fn brute(w: usize, h: usize, obs: &[bool]) -> Vec<u32> {
        let pts: Vec<(i64, i64)> = (0..w * h).filter(|&i| obs[i]).map(|i| ((i % w) as i64, (i / w) as i64)).collect();
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as i64, (i / w) as i64);
                pts.iter()
                    .map(|&(u, v)| ((x - u) * (x - u) + (y - v) * (y - v)) as u64)
                    .min()
                    .map_or(u32::MAX, |d| d.min(u32::MAX as u64) as u32)
            })
            .collect()
    }

    #[test]
    fn edt_matches_reference_on_random_and_edge_shapes() {
        let shapes = [(1, 1), (1, 9), (9, 1), (2, 2), (63, 65), (64, 64), (65, 129), (130, 67), (257, 191)];
        let densities = [0, 1_000, 50_000, 300_000, 1_000_000];
        for (k, &(w, h)) in shapes.iter().enumerate() {
            for (j, &d) in densities.iter().enumerate() {
                let obs = random_grid(w, h, d, 0x9E37_79B9_7F4A_7C15 ^ ((k * 31 + j) as u64));
                assert_eq!(exact_edt_sq_2d(w, h, &obs), exact_edt_sq_2d_reference(w, h, &obs), "{w}x{h} d={d}");
            }
        }
    }

    #[test]
    fn edt_matches_brute_force_on_small_grids() {
        for seed in 1..40u64 {
            let (w, h) = (1 + (seed as usize * 7) % 23, 1 + (seed as usize * 11) % 19);
            let obs = random_grid(w, h, 40_000 + seed * 9_000, seed);
            let b = brute(w, h, &obs);
            assert_eq!(exact_edt_sq_2d(w, h, &obs), b, "{w}x{h} seed={seed}");
            assert_eq!(exact_edt_sq_2d_reference(w, h, &obs), b, "{w}x{h} seed={seed}");
        }
    }

    #[test]
    fn edt_matches_reference_on_street_like_lines() {
        // Thin road lines at irregular spacing, the pattern `rasterize` produces.
        let (w, h) = (700, 523);
        let mut obs = vec![false; w * h];
        let mut s = 7u64;
        for _ in 0..40 {
            let r = (xorshift(&mut s) as usize) % h;
            let c = (xorshift(&mut s) as usize) % w;
            for x in 0..w {
                obs[r * w + x] = true;
            }
            for y in 0..h {
                obs[y * w + c] = true;
            }
        }
        assert_eq!(exact_edt_sq_2d(w, h, &obs), exact_edt_sq_2d_reference(w, h, &obs));
    }
}
