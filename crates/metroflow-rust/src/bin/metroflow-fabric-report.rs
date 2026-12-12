//! Held-out statistics for the file-backed, restartable 12 km experiment.
//! Input is one JSON request on stdin. Keep seed-level distances and receipts
//! separate from town-weighted medians (a town with more seeds gets no extra weight).
#[cfg(not(feature = "native-cli"))]
fn main() {
    eprintln!("metroflow-fabric-report requires native-cli");
    std::process::exit(2);
}

#[cfg(feature = "native-cli")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().len() > 1 {
        folds::cli(std::env::args().skip(1).collect()).map_err(|e| e.to_string())?;
        return Ok(());
    }
    let request = serde_json::from_reader(std::io::stdin().lock())?;
    let result = native::evaluate(&request)?;
    serde_json::to_writer(std::io::stdout().lock(), &result)?;
    Ok(())
}

#[cfg(feature = "native-cli")]
#[path = "fabric_report/folds.rs"]
mod folds;

#[cfg(feature = "native-cli")]
mod native {
    use _metroflow_rust::fabric_eval::{
        fabric_barycentre, fabric_distances, family_of, w1_distance,
    };
    use serde_json::{json, Map, Value};

    fn median(samples: &mut [f64]) -> Option<f64> {
        let n = samples.len();
        if n == 0 {
            return None;
        }
        samples.sort_unstable_by(f64::total_cmp);
        Some(if n % 2 == 0 {
            (samples[n / 2 - 1] + samples[n / 2]) / 2.0
        } else {
            samples[n / 2]
        })
    }

    fn seed_mean(series: &Value, stat: &str) -> Option<f64> {
        let mut count = 0;
        let mut total = 0.0;
        for d in series.as_array()? {
            if let Some(x) = d[stat].as_f64() {
                count += 1;
                total += x;
            }
        }
        (count > 0).then(|| total / count as f64)
    }

    fn summarize(rows: &Map<String, Value>) -> Value {
        let Some(stats) = rows.values().next().and_then(|r| r["spread"].as_object()) else {
            return json!({});
        };
        let mut summary = Map::new();
        for key in stats.keys() {
            let mut spreads = Vec::new();
            let mut generated = Vec::new();
            let mut fidelity = Vec::new();
            for row in rows.values() {
                spreads.extend(row["spread"][key].as_f64());
                generated.extend(seed_mean(&row["generated"], key));
                fidelity.extend(seed_mean(&row["fidelity"], key));
            }
            let (Some(sp), Some(ge)) = (median(&mut spreads), median(&mut generated)) else {
                continue;
            };
            summary.insert(
                key.clone(),
                json!({
                    "spread_median": sp,
                    "generated_median": ge,
                    "fidelity_median": median(&mut fidelity),
                    "ratio_generated_to_spread": (sp > 0.0).then(|| ge/sp),
                    "towns": spreads.len(),
                    "towns_generated": generated.len(),
                }),
            );
        }
        Value::Object(summary)
    }

    fn report(request: &Value) -> Result<Value, String> {
        let towns = request["towns"].as_object().ok_or("expected towns")?;
        let mut out = Map::new();
        for fam in request["families"].as_array().ok_or("expected families")? {
            let family = fam.as_str().ok_or("bad family name")?;
            let keys: Vec<_> = towns
                .keys()
                .filter(|k| family_of(k) == Some(family))
                .collect();
            let mut rows = Map::new();
            let mut missing = vec![];
            let mut failures = 0;
            for held in &keys {
                let rest: Vec<_> = keys
                    .iter()
                    .filter(|k| *k != held)
                    .map(|k| &towns[*k])
                    .collect();
                let bary = fabric_barycentre(&rest);
                let x = &towns[*held];
                let generated = request["generated"][*held]
                    .as_array()
                    .ok_or_else(|| format!("missing generated list for {held}"))?;
                if generated.is_empty() {
                    missing.push(*held);
                }
                let run = &request["runs"][*held];
                failures += run["failures"]
                    .as_array()
                    .ok_or_else(|| format!("missing run for {held}"))?
                    .len();
                rows.insert((*held).clone(), json!({
                    "spread":fabric_distances(x,&bary),
                    "generated":generated.iter().map(|g| fabric_distances(g,x)).collect::<Vec<_>>(),
                    "fidelity":generated.iter().map(|g| fabric_distances(g,&bary)).collect::<Vec<_>>(),
                    "run":run,
                }));
            }
            out.insert(
                family.to_owned(),
                json!({
                    "towns": keys, "held_out_without_city": missing, "failed_steps": failures,
                    "summary":summarize(&rows), "per_town":rows,
                }),
            );
        }
        Ok(Value::Object(out))
    }

    pub fn evaluate(r: &Value) -> Result<Value, String> {
        match r["op"].as_str() {
            Some("report") => report(r),
            Some("w1") => {
                let parse = |v: &Value| {
                    if v.is_null() {
                        Ok(Vec::new())
                    } else {
                        serde_json::from_value::<Vec<f64>>(v.clone()).map_err(|e| e.to_string())
                    }
                };
                Ok(json!(w1_distance(
                    &parse(&r["a"])?,
                    &parse(&r["b"])?,
                    r["scale"] == "log"
                )))
            }
            Some("distances") => Ok(fabric_distances(&r["a"], &r["b"])),
            Some("barycentre") => {
                let towns = r["towns"].as_array().ok_or("expected an array of towns")?;
                Ok(fabric_barycentre(&towns.iter().collect::<Vec<_>>()))
            }
            _ => Err("expected report, w1, distances or barycentre".into()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn unequal_seeds_are_averaged_per_town_and_fold_is_held_out() {
            let town = |psi: f64| json!({"orientation":{"psi4":psi}});
            let r = json!({
                "op":"report","families":["compact","mixed"],
                "towns":{"kr_a":town(0.0),"es_b":town(0.5),"fr_c":town(1.0)},
                "generated":{"kr_a":[town(0.0),town(0.5)],"es_b":[town(1.0)],"fr_c":[]},
                "runs":{"kr_a":{"failures":[]},"es_b":{"failures":[]},"fr_c":{"failures":[{"step":"generate"}]}}
            });
            let result = evaluate(&r).unwrap();
            let stats = &result["compact"]["summary"]["psi4"];
            assert_eq!(stats["spread_median"], 0.5);
            assert_eq!(stats["generated_median"], 0.375);
            assert_eq!(stats["ratio_generated_to_spread"], 0.75);
            assert_eq!(stats["fidelity_median"], 0.625);
            assert_eq!(result["mixed"]["held_out_without_city"], json!(["fr_c"]));
            assert_eq!(result["mixed"]["failed_steps"], 1);
            assert_eq!(result["mixed"]["summary"], json!({}));
        }

        #[test]
        fn no_positive_scale_or_no_spread_does_not_create_a_ratio() {
            assert_eq!(
                evaluate(&json!({"op":"w1","a":[0],"b":[1],"scale":"log"})).unwrap(),
                Value::Null
            );
            assert_eq!(
                evaluate(&json!({"op":"w1","a":[1,3],"b":[4],"scale":"lin"})).unwrap(),
                2.0
            );
            let rows = json!({"kr_a":{"spread":{"x":0.0},"generated":[{"x":1.0}],"fidelity":[]}});
            let s = summarize(rows.as_object().unwrap());
            assert_eq!(s["x"]["generated_median"], 1.0);
            assert!(s["x"]["ratio_generated_to_spread"].is_null());
        }
    }
}
#[cfg(all(test, feature = "native-cli"))]
mod archived_validation {
    use serde_json::{json, Value};
    use std::{fs, path::Path};
    fn read(p: &Path) -> Value {
        serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
    }
    fn compare(a: &Value, b: &Value, state: &mut (usize, f64), p: &str) {
        if let Some(x) = a.as_object() {
            let y = b.as_object().unwrap();
            assert_eq!(x.len(), y.len(), "{p}: keys");
            for (k, v) in x {
                compare(v, &y[k], state, &format!("{p}.{k}"))
            }
        } else if let Some(x) = a.as_array() {
            let y = b.as_array().unwrap();
            assert_eq!(x.len(), y.len(), "{p}: length");
            for (i, v) in x.iter().enumerate() {
                compare(v, &y[i], state, &format!("{p}[{i}]"))
            }
        } else if let Some(x) = a.as_f64() {
            let y = b.as_f64().unwrap();
            let d = (x - y).abs();
            state.0 += 1;
            state.1 = state.1.max(d);
            assert!(d <= 1e-11 * (1.0 + x.abs()), "{p}: {x} {y} delta={d}");
        } else {
            assert_eq!(a, b, "{p}");
        }
    }
    #[test]
    #[ignore = "needs the archived 109-town dataset"]
    fn archived_folds() {
        let arg = std::env::var("METROFLOW_Q06_RAW_DIR").unwrap();
        let raw = Path::new(&arg);
        let archived = read(&raw.join("fab_v2/loto_f_all.json"));
        let expected = &archived["families"];
        let families: Vec<_> = expected.as_object().unwrap().keys().collect();
        let mut request =
            json!({"op":"report","towns":{},"families":families,"runs":{},"generated":{}});
        let mut cases = 0;
        for family in families {
            for (key, row) in expected[family]["per_town"].as_object().unwrap() {
                request["towns"][key] =
                    read(&raw.join(format!("osm/fab2/{key}.json")))["town"].take();
                request["runs"][key] = row["run"].clone();
                let mut measured = vec![];
                for (seed, id) in row["run"]["identities"].as_object().unwrap() {
                    let mut fab = read(&raw.join(format!(
                        "fab_v2/loto_f_all/b22e6fde419e8a04/{key}/fab_{seed}.json"
                    )));
                    assert_eq!(&fab["identity"], id);
                    measured.push(fab["town"].take());
                    cases += 1;
                }
                request["generated"][key] = json!(measured);
            }
        }
        let actual = super::native::evaluate(&request).unwrap();
        assert_eq!(cases, 215);
        assert_eq!(request["towns"].as_object().unwrap().len(), 109);
        let mut state = (0usize, 0f64);
        compare(expected, &actual, &mut state, "families");
        println!(
            "towns={} cases={} numeric_fields={} max_abs_diff={}",
            request["towns"].as_object().unwrap().len(),
            cases,
            state.0,
            state.1
        );
    }
}
