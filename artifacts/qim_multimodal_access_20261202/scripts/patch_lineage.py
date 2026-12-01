import sys
p = sys.argv[1]
s = open(p).read()


def sub(a, b):
    global s
    assert s.count(a) == 1, a[:80]
    s = s.replace(a, b)


sub("""/// Build the multimodal input of `case` (identity: SHA-256 of the JSON with a blank identity).
pub fn prepare(root: &Path, matrix: &Matrix, case: &Case, manifest: &Value, service: Service, bridge_urban: bool) -> CoreResult<Value> {
    let city = frozen_city::load(root, case, matrix.population)?;
    let raw = raw_city(root, case)?;
    let st = &manifest["static"];
    if st["city_identity"].as_str() != Some(city.identity.as_str()) {
        return Err(bad("manifest city identity differs from the frozen city"));
    }
""", """/// Build the multimodal input of `case` (identity: SHA-256 of the JSON with a blank identity).
pub fn prepare(root: &Path, matrix: &Matrix, case: &Case, manifest: &Value, service: Service, bridge_urban: bool) -> CoreResult<Value> {
    prepare_lineage(root, matrix, case, manifest, service, bridge_urban, None)
}

/// Doors (block -> door node index) of a manifest's activity rows.
fn manifest_doors(st: &Value, node_ix: &HashMap<&str, usize>) -> CoreResult<BTreeMap<String, usize>> {
    let acts: Vec<Value> = serde_json::from_value(st["activities"].clone()).map_err(je)?;
    let mut doors: BTreeMap<String, usize> = BTreeMap::new();
    for a in &acts {
        let block = a[1].as_str().ok_or_else(|| bad("activity block"))?.to_string();
        if let Some(d) = a[3].as_str() {
            let i = *node_ix.get(d).ok_or_else(|| bad("door node unknown"))?;
            if doors.get(&block).is_some_and(|&j| j != i) {
                return Err(bad("block with two doors"));
            }
            doors.insert(block, i);
        }
    }
    Ok(doors)
}

/// As `prepare`, for a manifest of a later land-use epoch of the frozen city. `lineage` = (the
/// growth step's summary, the frozen city's manifest it started from). Accepted only when the
/// growth step was applied to the frozen city and produced this manifest's city, and the road
/// tables and block doors are those of the frozen city (growth changes residents, not streets);
/// the walking and cycling graphs then remain the frozen city's. The lineage enters the input.
pub fn prepare_lineage(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    manifest: &Value,
    service: Service,
    bridge_urban: bool,
    lineage: Option<(&Value, &Value)>,
) -> CoreResult<Value> {
    let city = frozen_city::load(root, case, matrix.population)?;
    let raw = raw_city(root, case)?;
    let st = &manifest["static"];
    let mut lineage_json = Value::Null;
    if st["city_identity"].as_str() != Some(city.identity.as_str()) {
        let Some((growth, base)) = lineage else {
            return Err(bad("manifest city identity differs from the frozen city"));
        };
        let bs = &base["static"];
        if bs["city_identity"].as_str() != Some(city.identity.as_str()) {
            return Err(bad("lineage: the base manifest is not of the frozen city"));
        }
        if growth["status"].as_str() != Some("APPLIED") || growth["next_city_identity"] != st["city_identity"] {
            return Err(bad("lineage: the growth step did not produce this manifest's city"));
        }
        for k in ["link_ids", "route_arcs", "route_costs", "groups", "allowed_turns", "classes", "class_names", "incoming", "corridors", "corridor_routes"] {
            if bs[k] != st[k] {
                return Err(bad(format!("lineage: road table {k} differs from the frozen city")));
            }
        }
        let ix: HashMap<&str, usize> = raw.roadmap.nodes.iter().enumerate().map(|(i, n)| (n.id.as_str(), i)).collect();
        if manifest_doors(bs, &ix)? != manifest_doors(st, &ix)? {
            return Err(bad("lineage: block doors differ from the frozen city"));
        }
        lineage_json = json!({"base_city_identity": city.identity, "base_manifest_static_identity": bs["identity"],
            "growth_summary_sha256": frozen_city::hash(&serde_json::to_vec(growth).map_err(je)?),
            "growth_model": growth["growth_model"], "next_city_identity": st["city_identity"]});
    }
""")
sub("""        "city_identity": city.identity,
        "manifest_static_identity": st["identity"],""", """        "city_identity": st["city_identity"],
        "manifest_static_identity": st["identity"],""")
sub("""    let id = frozen_city::hash(&serde_json::to_vec(&out).map_err(je)?);
    out["identity"] = json!(id);
    Ok(out)
}""", """    if !lineage_json.is_null() {
        out["lineage"] = lineage_json;
    }
    let id = frozen_city::hash(&serde_json::to_vec(&out).map_err(je)?);
    out["identity"] = json!(id);
    Ok(out)
}""")
open(p, "w").write(s)

b = sys.argv[2]
s = open(b).read()
sub("""//! usage: metroflow-qim-mm-prepare ROOT MATRIX CASE MANIFEST SERVICE OUT [bridge_urban]""",
    """//! usage: metroflow-qim-mm-prepare ROOT MATRIX CASE MANIFEST SERVICE OUT [bridge_urban] [lineage=GROWTH_SUMMARY,BASE_MANIFEST]""")
sub("""use _metroflow_rust::qim_mm_prepare::{prepare, Service};""", """use _metroflow_rust::qim_mm_prepare::{prepare_lineage, Service};""")
sub("""    if a.len() != 7 && a.len() != 8 {
        return Err("usage: metroflow-qim-mm-prepare ROOT MATRIX CASE MANIFEST SERVICE OUT [bridge_urban]".into());
    }
    let bridge_urban = match a.get(7).map(|s| s.as_str()) {
        None => false,
        Some("bridge_urban") => true,
        _ => return Err("option must be bridge_urban".into()),
    };""", """    if a.len() < 7 || a.len() > 9 {
        return Err("usage: metroflow-qim-mm-prepare ROOT MATRIX CASE MANIFEST SERVICE OUT [bridge_urban] [lineage=GROWTH_SUMMARY,BASE_MANIFEST]".into());
    }
    let mut bridge_urban = false;
    let mut lineage: Option<(serde_json::Value, serde_json::Value)> = None;
    for o in &a[7..] {
        if o == "bridge_urban" {
            bridge_urban = true;
        } else if let Some(v) = o.strip_prefix("lineage=") {
            let (g, b) = v.split_once(',').ok_or("lineage=GROWTH_SUMMARY,BASE_MANIFEST")?;
            lineage = Some((serde_json::from_reader(BufReader::new(File::open(g)?))?, serde_json::from_reader(BufReader::new(File::open(b)?))?));
        } else {
            return Err("options: bridge_urban, lineage=GROWTH_SUMMARY,BASE_MANIFEST".into());
        }
    }""")
sub("""    let out = prepare(Path::new(&a[1]), &matrix, case, &manifest, service, bridge_urban).map_err(|e| e.to_string())?;""",
    """    let out = prepare_lineage(Path::new(&a[1]), &matrix, case, &manifest, service, bridge_urban, lineage.as_ref().map(|(g, b)| (g, b)))
        .map_err(|e| e.to_string())?;""")
open(b, "w").write(s)
print("ok")
