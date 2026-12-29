//! Separate switches and the vehicle speed continuity rule.
use serde_json::Value;
use std::{env, fs};
fn read(p: &str) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
fn main() {
    let a: Vec<_> = env::args().collect();
    let (src, work, out) = (&a[1], &a[2], &a[3]);
    let city = "river_weekday_s17";
    let old = read(&format!("{src}/{city}/view/summary.json"));
    let mut s=String::from("condition,arm,completed,transit_mean_s,delta_mean_B_minus_A_s,departure_switches,enroute_switches,refreshes,mean_wait_s,road_vehicle_h\n");
    let mut check = vec![];
    for mode in ["fixed", "active", "suppressed", "legacy_speed"] {
        if mode == "legacy_speed" && !std::path::Path::new(&format!("{work}/slower")).exists() {
            continue;
        }
        let mut pre = 0.;
        for (i, arm) in ["A", "B"].iter().enumerate() {
            let b = &old["arms"][i];
            let stats;
            let (m, h) = if mode == "fixed" {
                stats = "0,0,0,".to_string();
                assert_eq!(b["transit_completed"], 24150);
                (
                    b["transit_time"]["mean"].as_f64().unwrap(),
                    b["road_time_h"].as_f64().unwrap(),
                )
            } else {
                let f = match mode {
                    "active" => format!("{work}/primary/{city}/{arm}0"),
                    "suppressed" => format!("{work}/placebos/{arm}"),
                    _ => format!("{work}/slower/{arm}"),
                };
                let r = read(&format!("{f}/run.json"));
                assert_eq!(r["manifest_sha256"], b["manifest_sha256"]);
                assert_eq!(r["time_s"].as_f64(), Some(86400.));
                assert_eq!(r["state_digests"].as_array().unwrap().len(), 288);
                let v = &r["vehicles"];
                assert_eq!(v["offered"], v["completed"]);
                assert_eq!(v["pending_entry"], 0);
                assert_eq!(v["on_road"], 0);
                let tr = &r["multimodal"]["by_mode"]["transit"];
                assert_eq!(tr["completed"], 24150);
                let c = &r["route_choice"]["counters"];
                assert_eq!(c["cost_refreshes"], 1440);
                assert_eq!(c["departure_switches"], 0);
                let spec = r["run_spec"].as_str().unwrap();
                if mode == "active" {
                    assert_eq!(c["enroute_switches"], 1);
                    check.push(spec.to_owned())
                } else {
                    assert_eq!(c["enroute_switches"], 0);
                    assert_eq!(check[i].replace("route_abs=5;", "route_abs=864000;"), spec);
                }
                stats = format!(
                    "{},{},{},{}",
                    c["departure_switches"],
                    c["enroute_switches"],
                    c["cost_refreshes"],
                    tr["wait_s"]["mean"]
                );
                let rd = &r["road_totals"];
                (
                    tr["door_to_door_s"]["mean"].as_f64().unwrap(),
                    (rd[3].as_f64().unwrap() - rd[2].as_f64().unwrap()) / 3600.,
                )
            };
            if i == 0 {
                pre = m
            }
            let d = if i == 0 {
                String::new()
            } else {
                format!("{:.12}", m - pre)
            };
            s += &format!("{mode},{arm},24150,{m:.12},{d},{stats},{h:.9}\n");
        }
    }
    fs::write(format!("{out}/effects.csv"), s).unwrap();
}
