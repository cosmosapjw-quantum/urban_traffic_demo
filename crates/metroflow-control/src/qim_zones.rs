//! Native Rust district/zone clustering (blocks joined across local streets) and
//! pre-projected SVG city_layer for zero-compute Python presentation (`Theorem R06.2`).

use crate::{read_json, require, Result};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

pub const FABRIC_RECEIPT: &str = "metroflow_fabric_city_receipt_v1";
const BANDS: [&str; 3] = ["inner", "middle", "outer"];

fn inside_ring(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let (x, y) = (p[0], p[1]);
    let n = ring.len();
    if n < 3 {
        return false;
    }
    let mut hit = false;
    for i in 0..n {
        let [x1, y1] = ring[i];
        let [x2, y2] = ring[(i + 1) % n];
        if (y1 > y) != (y2 > y) && x < x1 + (y - y1) * (x2 - x1) / (y2 - y1) {
            hit = !hit;
        }
    }
    hit
}

fn edge_key(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.to_owned(), b.to_owned())
    } else {
        (b.to_owned(), a.to_owned())
    }
}

fn round_dec(v: f64, places: i32) -> f64 {
    let m = 10.0_f64.powi(places);
    (v * m).round() / m
}

/// Exact native Rust counterpart of `frontend/src/metroflow_frontend/zones.py::city_zones`.
pub fn city_zones_value(city: &Value, receipt: Option<&Value>) -> Result<Vec<Value>> {
    let city_id = city["identity"].as_str().unwrap_or("");
    if let Some(rec) = receipt {
        require(
            rec["schema"].as_str() == Some(FABRIC_RECEIPT),
            "zone receipt is not a fabric city receipt",
        )?;
        require(
            rec["identity"].as_str() == Some(city_id),
            "zone receipt belongs to a different city",
        )?;
    }
    let mut hierarchy: HashMap<(String, String), String> = HashMap::new();
    if let Some(sections) = city["roadmap"]["sections"].as_array() {
        for s in sections {
            if let (Some(u), Some(v), Some(h)) = (
                s["start"].as_str(),
                s["end"].as_str(),
                s["hierarchy"].as_str(),
            ) {
                hierarchy.insert(edge_key(u, v), h.to_owned());
            }
        }
    }
    let blocks = city["blocks"].as_array().cloned().unwrap_or_default();
    let nb = blocks.len();
    let mut parent: Vec<usize> = (0..nb).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }

    let mut owner: HashMap<(String, String), usize> = HashMap::new();
    let mut edges_of: Vec<Vec<(String, String)>> = Vec::with_capacity(nb);
    for (i, b) in blocks.iter().enumerate() {
        let ring = b["boundary"]
            .as_array()
            .ok_or("block.boundary missing")?;
        let m = ring.len();
        let mut mine = Vec::with_capacity(m);
        for k in 0..m {
            let a = ring[k].as_str().ok_or("boundary node")?;
            let c = ring[(k + 1) % m].as_str().ok_or("boundary node")?;
            if a == c {
                continue;
            }
            let key = edge_key(a, c);
            mine.push(key.clone());
            if hierarchy.get(&key).map(String::as_str) != Some("local") {
                continue;
            }
            if let Some(&prev) = owner.get(&key) {
                let ra = find(&mut parent, i);
                let rb = find(&mut parent, prev);
                if ra != rb {
                    parent[ra.max(rb)] = ra.min(rb);
                }
            } else {
                owner.insert(key, i);
            }
        }
        edges_of.push(mine);
    }

    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..nb {
        let r = find(&mut parent, i);
        groups.entry(r).or_default().push(i);
    }
    let area_of = |i: usize| blocks[i]["area_m2"].as_f64().unwrap_or(0.0);
    let xy_of = |i: usize| -> [f64; 2] {
        let arr = blocks[i]["xy"].as_array();
        [
            arr.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
            arr.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    };
    let total_raw: f64 = (0..nb).map(area_of).sum();
    let total = if total_raw == 0.0 { 1.0 } else { total_raw };
    let cx: f64 = (0..nb).map(|i| xy_of(i)[0] * area_of(i)).sum::<f64>() / total;
    let cy: f64 = (0..nb).map(|i| xy_of(i)[1] * area_of(i)).sum::<f64>() / total;

    struct RawZone {
        blocks: Vec<String>,
        area_m2: f64,
        mix: Vec<(String, f64)>,
        residents: Value,
        jobs: Value,
        use_name: String,
        label_xy: [f64; 2],
        outline: Vec<[String; 2]>,
        anchor: [f64; 2],
        r2: f64,
    }
    let mut raw_zones: Vec<RawZone> = Vec::with_capacity(groups.len());
    for members in groups.values() {
        let area: f64 = members.iter().map(|&i| area_of(i)).sum();
        let x: f64 = members.iter().map(|&i| xy_of(i)[0] * area_of(i)).sum::<f64>() / area;
        let y: f64 = members.iter().map(|&i| xy_of(i)[1] * area_of(i)).sum::<f64>() / area;
        let mut by_use: BTreeMap<String, f64> = BTreeMap::new();
        for &i in members {
            let u = blocks[i]["use"].as_str().unwrap_or("unknown").to_owned();
            *by_use.entry(u).or_insert(0.0) += area_of(i);
        }
        let mut count: HashMap<(String, String), usize> = HashMap::new();
        for &i in members {
            for key in &edges_of[i] {
                *count.entry(key.clone()).or_insert(0) += 1;
            }
        }
        let mut outline: Vec<[String; 2]> = count
            .into_iter()
            .filter_map(|((a, b), c)| (c == 1).then_some([a, b]))
            .collect();
        outline.sort();
        let largest = *members
            .iter()
            .max_by(|&&a, &&b| area_of(a).total_cmp(&area_of(b)))
            .unwrap();
        let mut mix: Vec<(String, f64)> = by_use
            .iter()
            .map(|(u, &a)| (u.clone(), a / area))
            .collect();
        mix.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        mix.truncate(3);
        let use_name = by_use
            .iter()
            .max_by(|a, b| a.1.total_cmp(b.1).then_with(|| b.0.cmp(a.0)))
            .map(|(u, _)| u.clone())
            .unwrap_or_default();
        let mut block_ids: Vec<String> = members
            .iter()
            .map(|&i| blocks[i]["id"].as_str().unwrap_or("").to_owned())
            .collect();
        block_ids.sort();
        let residents = if members.iter().all(|&i| blocks[i]["residents"].is_u64()) {
            let n = members.iter().try_fold(0u64, |n, &i| {
                n.checked_add(blocks[i]["residents"].as_u64()?)
            });
            json!(n.ok_or("zone population overflow")?)
        } else {
            // Legacy fractional map layers are separate from the integer city summary.
            json!(members
                .iter()
                .map(|&i| blocks[i]["residents"].as_f64().unwrap_or(0.0))
                .sum::<f64>())
        };
        let job_sum: f64 = members.iter().map(|&i| blocks[i]["jobs"].as_f64().unwrap_or(0.0)).sum();
        let all_int_job = members.iter().all(|&i| blocks[i]["jobs"].is_u64() || blocks[i]["jobs"].is_i64());
        raw_zones.push(RawZone {
            blocks: block_ids,
            area_m2: area,
            mix: mix.into_iter().map(|(u, v)| (u, round_dec(v, 4))).collect(),
            residents,
            jobs: if all_int_job { json!(job_sum.round() as i64) } else { json!(job_sum) },
            use_name,
            label_xy: [x, y],
            outline,
            anchor: xy_of(largest),
            r2: (x - cx).powi(2) + (y - cy).powi(2),
        });
    }
    raw_zones.sort_by(|a, b| {
        a.r2.total_cmp(&b.r2)
            .then_with(|| a.blocks.first().cmp(&b.blocks.first()))
    });

    let mut districts: Vec<(&Value, Vec<[f64; 2]>)> = Vec::new();
    if let Some(rec) = receipt {
        if let Some(zs) = rec["zones"].as_array() {
            for d in zs {
                let ring: Vec<[f64; 2]> = d["ring"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|p| {
                                let pa = p.as_array()?;
                                Some([pa.first()?.as_f64()?, pa.get(1)?.as_f64()?])
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                districts.push((d, ring));
            }
        }
    }

    let mut out = Vec::with_capacity(raw_zones.len());
    for (k, z) in raw_zones.into_iter().enumerate() {
        let mut district = Value::Null;
        for (d, ring) in &districts {
            if inside_ring(z.anchor, ring) {
                let band_idx = d["band"].as_u64().unwrap_or(0).min(2) as usize;
                district = json!({
                    "class": d["class"],
                    "band": BANDS[band_idx],
                    "donor_town": d["donor_town"],
                    "receipt_zone": d["id"],
                });
                break;
            }
        }
        out.push(json!({
            "id": format!("Z{}", k + 1),
            "blocks": z.blocks,
            "area_m2": z.area_m2,
            "mix": z.mix.into_iter().map(|(u, v)| json!([u, v])).collect::<Vec<_>>(),
            "residents": z.residents,
            "jobs": z.jobs,
            "use": z.use_name,
            "label_xy": z.label_xy,
            "outline": z.outline,
            "district": district,
        }));
    }
    Ok(out)
}

/// Pre-projected SVG `city_layer` (`blocks` and `zones` in `(x, -y)` frame) for `spatial.py`.
pub fn city_layer_value(city: &Value, receipt: Option<&Value>) -> Result<Value> {
    let mut xy: HashMap<String, [f64; 2]> = HashMap::new();
    for n in city["roadmap"]["nodes"].as_array().ok_or("roadmap.nodes missing")? {
        let id = n["id"].as_str().ok_or("node.id")?;
        let xyz = n["xyz"].as_array().ok_or("node.xyz")?;
        xy.insert(
            id.to_owned(),
            [
                xyz[0].as_f64().ok_or("x")?,
                -xyz[1].as_f64().ok_or("y")?,
            ],
        );
    }
    let mut blocks_out = Vec::new();
    for b in city["blocks"].as_array().ok_or("blocks missing")? {
        let mut ring = Vec::new();
        for nid in b["boundary"].as_array().ok_or("boundary")? {
            let p = xy.get(nid.as_str().ok_or("boundary id")?).ok_or("unknown boundary node")?;
            ring.push(json!([round_dec(p[0], 1), round_dec(p[1], 1)]));
        }
        blocks_out.push(json!({
            "id": b["id"],
            "use": b["use"],
            "residents": b["residents"],
            "jobs": b["jobs"],
            "area_m2": b["area_m2"],
            "ring": ring,
        }));
    }
    let zones = city_zones_value(city, receipt)?;
    let mut zones_out = Vec::with_capacity(zones.len());
    for mut z in zones {
        let obj = z.as_object_mut().unwrap();
        let outline = obj.remove("outline").unwrap();
        let mut segments = Vec::new();
        for pair in outline.as_array().unwrap() {
            let a = xy.get(pair[0].as_str().unwrap()).ok_or("outline node")?;
            let b = xy.get(pair[1].as_str().unwrap()).ok_or("outline node")?;
            segments.push(json!([
                round_dec(a[0], 1),
                round_dec(a[1], 1),
                round_dec(b[0], 1),
                round_dec(b[1], 1)
            ]));
        }
        let lxy = obj["label_xy"].as_array().unwrap();
        let lx = lxy[0].as_f64().unwrap();
        let ly = -lxy[1].as_f64().unwrap();
        obj.insert("segments".to_owned(), Value::Array(segments));
        obj.insert("label_xy".to_owned(), json!([lx, ly]));
        zones_out.push(z);
    }
    Ok(json!({
        "blocks": blocks_out,
        "zones": zones_out,
    }))
}

/// The map shows residents placed on blocks. The requested population may
/// include unplaced residents. An identity-only preview has no such ledger.
pub fn city_summary_value(city: &Value, receipt: Option<&Value>) -> Result<Value> {
    let residents = match city.get("blocks") {
        None => None,
        Some(blocks) => {
            let placed = blocks
                .as_array()
                .ok_or("invalid city blocks")?
                .iter()
                .try_fold(0u64, |total, b| {
                    let count = b["residents"].as_u64().ok_or("invalid block residents")?;
                    total.checked_add(count).ok_or("block population overflow")
                })?;
            if let (Some(requested), Some(unplaced)) = (
                city.get("requested_population"),
                city.get("unplaced_residents"),
            ) {
                let requested = requested.as_u64().ok_or("invalid requested population")?;
                let unplaced = unplaced.as_u64().ok_or("invalid unplaced residents")?;
                require(
                    placed.checked_add(unplaced) == Some(requested),
                    "city population ledger",
                )?;
            }
            Some(placed)
        }
    };
    Ok(json!({"residents": residents, "zones": city_zones_value(city, receipt)?}))
}

pub fn command(args: &[String]) -> Result<Value> {
    let mut view = None;
    let mut pos: Vec<&str> = Vec::new();
    for a in args {
        if matches!(a.as_str(), "--layer" | "--summary") {
            require(view.is_none(), "choose one zone view")?;
            view = Some(a.as_str());
        } else {
            pos.push(a.as_str());
        }
    }
    require(
        pos.len() == 1 || pos.len() == 2,
        "usage: metroflow qim-zones CITY_JSON [ZONE_RECEIPT_JSON] [--layer|--summary]",
    )?;
    let city = read_json(Path::new(pos[0]))?;
    let rec = pos.get(1).map(|p| read_json(Path::new(p))).transpose()?;
    match view {
        Some("--layer") => city_layer_value(&city, rec.as_ref()),
        Some("--summary") => city_summary_value(&city, rec.as_ref()),
        _ => Ok(Value::Array(city_zones_value(&city, rec.as_ref())?)),
    }
}
