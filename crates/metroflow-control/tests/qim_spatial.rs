use metroflow_control::sha;
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
};
static NEXT: AtomicU64 = AtomicU64::new(0);
fn seal(v: &mut Value, key: &str) -> String {
    v[key] = json!("");
    let s = sha(&serde_json::to_vec(v).unwrap());
    v[key] = json!(s);
    s
}
fn fixture() -> (Value, Value, Value) {
    let mut city = json!({"schema":"metroflow_city_v1","identity_scheme":"metroflow_native_city_v1","identity":"","roadmap":{
        "nodes":[{"id":"a","xyz":[0.0,0.0,0.0],"layer":0},{"id":"b","xyz":[10.0,5.0,0.0],"layer":0}],
        "sections":[{"id":"road","start":"a","end":"b","length_m":12.0,"points":[[0.0,0.0,0.0],[10.0,5.0,0.0]],"forward_lanes":1,"backward_lanes":1,"facility":"surface","hierarchy":"local"}]
    }});
    let id = seal(&mut city, "identity");
    let mut cal = json!({"city_identity":id,"schedule_identity":""});
    let schedule = seal(&mut cal, "schedule_identity");
    // Deliberately reverse the link order relative to geometry order.
    let mut st = json!({"schema":"native_calendar_static_v1","identity":"","city_identity":id,"schedule_identity":schedule,"step_s":5.0,
      "groups":[[12.0,10.0,1.0,1.0,12.0,1.0],[12.0,10.0,1.0,1.0,12.0,1.0]],
      "link_ids":["road|1","road|0"],"route_arcs":[["road|0","a","b"],["road|1","b","a"]]});
    let sid = seal(&mut st, "identity");
    let manifest = json!({"schema":"metroflow_native_declaration_v1","static":st,"calendar":cal});
    let receipt = json!({"schema":"metroflow_qim_receipt_v1","manifest_sha256":sha(&serde_json::to_vec(&manifest).unwrap()),
      "original_identity":format!("native-whole-v1:{sid}:6442450944:bounded_bytes_v1:retained_capacity_v3"),
      "executable_sha256":"a".repeat(64),"model_identity":"qim-engine-v2+fixture","run_spec":"kinematic-wave;replica=1",
      "replica_scale":1,"time_s":180.0,"step_s":5.0,"series_per_minute":[[60,1,0,0,0,0,0],[120,2,1,0,0,0,0],[180,0,0,0,0,0,0]],
      "state_digests":[
        {"time_s":60.0,"sha256":"b".repeat(64),"cells":{"mass":[1,0],"pending":[0,0],"entered":[3.0,0.0],"exited":[2.0,0.0],"speed":[0.0,0.0]}},
        {"time_s":120.0,"sha256":"c".repeat(64),"cells":{"mass":[1,1],"pending":[0,1],"entered":[3.0,1.0],"exited":[2.0,0.0],"speed":[0.0,0.0]}},
        {"time_s":180.0,"sha256":"d".repeat(64)}]
    });
    (city, manifest, receipt)
}
fn invoke(c: &Value, m: &Value, r: &Value, parallel: bool, wrong_hash: bool) -> Output {
    let dir = std::env::temp_dir().join(format!(
        "metroflow-spatial-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).unwrap();
    let mut args: Vec<String> = vec!["qim-spatial".into()];
    for (i, v) in [c, m, r].into_iter().enumerate() {
        let p: PathBuf = dir.join(format!("{i}.json"));
        let raw = serde_json::to_vec(v).unwrap();
        fs::write(&p, &raw).unwrap();
        args.push(p.to_string_lossy().into_owned());
        args.push(if wrong_hash && i == 2 {
            "0".repeat(64)
        } else {
            sha(&raw)
        });
    }
    if parallel {
        args.push("--parallel".into());
    }
    let out = Command::new(env!("CARGO_BIN_EXE_metroflow"))
        .args(&args)
        .env("RAYON_NUM_THREADS", "2")
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    out
}
#[test]
fn maps_direction_and_never_invents_final_frame() {
    let (c, m, r) = fixture();
    let out = invoke(&c, &m, &r, false, false);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["schema"], "metroflow_qim_spatial_v1");
    assert_eq!(v["links"][0]["id"], "road|1");
    assert_eq!(v["links"][0]["direction"], 1);
    assert_eq!(v["links"][0]["tail"], "b");
    assert_eq!(v["links"][0]["head"], "a");
    assert_eq!(v["sections"].as_array().unwrap().len(), 1);
    assert_eq!(v["frames"][0]["rows"][0], json!([1, 0, 3, 2, 0.0]));
    assert_eq!(v["frames"][1]["total_atoms"], 2);
    assert_eq!(v["frames"][1]["changed_count"], 1);
    assert_eq!(v["unobserved_digest_times_s"], json!([180.0]));
    assert_eq!(v["frames"].as_array().unwrap().len(), 2);
    assert_eq!(out.stdout, invoke(&c, &m, &r, true, false).stdout);
}
#[test]
fn rejects_false_conservation_and_unbound_receipt() {
    let (c, m, mut r) = fixture();
    r["state_digests"][0]["cells"]["mass"][0] = json!(2);
    assert!(!invoke(&c, &m, &r, false, false).status.success());
    let (c, m, r) = fixture();
    assert!(!invoke(&c, &m, &r, false, true).status.success());
    let (c, m, mut r) = fixture();
    r["replica_scale"] = json!(2);
    assert!(!invoke(&c, &m, &r, false, false).status.success());
}

#[test]
fn sparse_replacement_and_dense_fallback_are_lossless() {
    let (c, m, r) = fixture();
    let o = invoke(&c, &m, &r, false, false);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let v: Value = serde_json::from_slice(&o.stdout).unwrap();
    let fs = v["frames"].as_array().unwrap();
    let mut current = Vec::<Value>::new();
    for (j, f) in fs.iter().enumerate() {
        let rows = f["rows"].as_array().unwrap();
        match f["encoding"].as_str().unwrap() {
            "dense" => current = rows.clone(),
            "delta" => {
                for update in rows {
                    current[update[0].as_u64().unwrap() as usize] = update[1].clone();
                }
            }
            e => panic!("bad encoding {e}"),
        }
        let cells = &r["state_digests"][j]["cells"];
        let expected = (0..2)
            .map(|i| {
                json!([
                    cells["mass"][i].as_u64().unwrap(),
                    cells["pending"][i].as_u64().unwrap(),
                    cells["entered"][i].as_f64().unwrap() as u64,
                    cells["exited"][i].as_f64().unwrap() as u64,
                    cells["speed"][i]
                ])
            })
            .collect::<Vec<_>>();
        assert_eq!(current, expected);
        let dense = f["dense_payload_bytes"].as_u64().unwrap() as usize;
        let actual = serde_json::to_vec(rows).unwrap().len();
        assert!(actual <= dense);
    }
    let (c, m, mut r) = fixture();
    // Every row changes: dense must be selected when indices increase byte count.
    r["state_digests"][1]["cells"]["entered"][0] = json!(4.0);
    r["state_digests"][1]["cells"]["exited"][0] = json!(3.0);
    let out = invoke(&c, &m, &r, false, false);
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["frames"][1]["changed_count"], 2);
    assert_eq!(v["frames"][1]["encoding"], "dense");
    assert!(
        v["frames"][1]["delta_payload_bytes"].as_u64().unwrap()
            >= v["frames"][1]["dense_payload_bytes"].as_u64().unwrap()
    );
}
fn bind_manifest(m: &mut Value, r: &mut Value) {
    let static_id = seal(&mut m["static"], "identity");
    r["original_identity"] = json!(format!(
        "native-whole-v1:{static_id}:6442450944:bounded_bytes_v1:retained_capacity_v3"
    ));
    r["manifest_sha256"] = json!(sha(&serde_json::to_vec(m).unwrap()));
}
#[test]
fn rejects_semantically_crosswired_geometry_and_clocks() {
    let (c, mut m, mut r) = fixture();
    // Reseal a genuinely incorrect endpoint, so hash checks alone cannot pass it.
    m["static"]["route_arcs"][0][1] = json!("b");
    bind_manifest(&mut m, &mut r);
    assert!(!invoke(&c, &m, &r, false, false).status.success());
    let (c, mut m, mut r) = fixture();
    m["static"]["link_ids"][0] = json!("road|0");
    bind_manifest(&mut m, &mut r);
    assert!(!invoke(&c, &m, &r, false, false).status.success());
    let (c, m, mut r) = fixture();
    r["state_digests"][1]["cells"]["entered"][0] = json!(2.0);
    r["state_digests"][1]["cells"]["exited"][0] = json!(1.0);
    assert!(!invoke(&c, &m, &r, false, false).status.success());
    let (c, m, mut r) = fixture();
    r["series_per_minute"][0][1] = json!(2);
    assert!(!invoke(&c, &m, &r, false, false).status.success());
    let (c, m, mut r) = fixture();
    r["state_digests"].as_array_mut().unwrap().pop();
    assert!(!invoke(&c, &m, &r, false, false).status.success());
    let (c, m, mut r) = fixture();
    r["state_digests"][0]["cells"]["speed"] = json!([0.0]);
    assert!(!invoke(&c, &m, &r, false, false).status.success());
}
