use super::{bad, frozen_city, je, CoreResult, Value};
use serde_json::json;

/// Compile a separate physical network for feeder service. Platforms follow
/// the existing deck in 3D; no new intersection, turn to shore or portal is
/// introduced. The normal native snapshot validator checks both networks.
pub fn with_bridge_platforms(snapshot: Value) -> CoreResult<Value> {
    let (mut city, _) = frozen_city::bind_snapshot(snapshot)?;
    let sections = city["roadmap"]["sections"]
        .as_array_mut()
        .ok_or_else(|| bad("road sections"))?;
    let mut replacement = Vec::new();
    let mut nodes = Vec::new();
    for section in std::mem::take(sections) {
        let length = section["length_m"]
            .as_f64()
            .ok_or_else(|| bad("section length_m"))?;
        if section["facility"] != "bridge" || section["hierarchy"] == "expressway" || length <= 600.
        {
            replacement.push(section);
            continue;
        }
        let id = section["id"].as_str().ok_or_else(|| bad("bridge id"))?;
        let points: Vec<[f64; 3]> =
            serde_json::from_value(section["points"].clone()).map_err(je)?;
        // The 200 m difference between the allowed maximum and minimum
        // stop spacing supplies candidate positions, not mandatory stops.
        let count = (length / (600. - 400.)).ceil() as usize;
        let mut pieces = Vec::new();
        let mut piece = vec![points[0]];
        let mut travelled = 0.;
        for w in points.windows(2) {
            let [a, b] = [w[0], w[1]];
            let delta: [f64; 3] = std::array::from_fn(|k| b[k] - a[k]);
            let segment = delta[0].hypot(delta[1]).hypot(delta[2]);
            while pieces.len() + 1 < count {
                let cut = length * ((pieces.len() + 1) as f64 / count as f64);
                if cut > travelled + segment + 1e-8 {
                    break;
                }
                let t = ((cut - travelled) / segment).clamp(0., 1.);
                let xyz = if (1. - t) * segment <= 1e-8 {
                    b
                } else {
                    std::array::from_fn(|k| a[k] + delta[k] * t)
                };
                if piece.last() != Some(&xyz) {
                    piece.push(xyz);
                }
                pieces.push(std::mem::replace(&mut piece, vec![xyz]));
            }
            if piece.last() != Some(&b) {
                piece.push(b);
            }
            travelled += segment;
        }
        pieces.push(piece);
        let mut start = section["start"].clone();
        for (i, pts) in pieces.into_iter().enumerate() {
            let end = if i + 1 == count {
                section["end"].clone()
            } else {
                let node = json!(format!("platform:{id}:{}", i + 1));
                nodes.push(json!({"id":node,"layer":0,"xyz":pts.last()}));
                node
            };
            let mut len_m = 0.;
            let mut grade = 0f64;
            for w in pts.windows(2) {
                let d = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
                let dz = w[1][2] - w[0][2];
                if d < 1e-8 {
                    return Err(bad("degenerate feeder deck segment"));
                }
                len_m += d.hypot(dz);
                grade = grade.max(dz.abs() / d);
            }
            let mut child = section.clone();
            child["id"] = json!(format!("{id}:span:{i}"));
            child["start"] = start;
            child["end"] = end.clone();
            child["points"] = json!(pts);
            child["length_m"] = json!(len_m);
            child["max_grade"] = json!(grade);
            replacement.push(child);
            start = end;
        }
    }
    *sections = replacement;
    city["roadmap"]["nodes"]
        .as_array_mut()
        .ok_or_else(|| bad("road nodes"))?
        .extend(nodes);
    city["identity"] = json!("");
    Ok(frozen_city::bind_snapshot(city)?.0)
}
