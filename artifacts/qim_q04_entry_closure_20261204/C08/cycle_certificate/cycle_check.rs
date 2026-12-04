//! Read-only local two-cell certificate. No physical engine is launched.
//! Imports the frozen native response/transfer kernels unchanged.
#![allow(dead_code)]
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};
type R<T> = Result<T, Box<dyn std::error::Error>>;
fn require(b: bool, s: &str) -> R<()> {
    if b { Ok(()) } else { Err(s.to_owned().into()) }
}
fn num(v: &Value) -> R<f64> {
    v.as_f64().filter(|x| x.is_finite() && *x >= 0.)
        .ok_or_else(|| format!("nonnegative finite number required: {v}").into())
}
#[path="/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs"]
mod response;
#[path="/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs"]
mod transfer;
#[path="/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/strict_json.rs"]
mod strict_json;
const REPO: &str = "/home/cosmosapjw/metroflow_q04_entry_closure_20261204";
const RAW: &str = "/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204";
const ENGINE: &str = "4f75bcf24ac8ce40366b31de65fee3f26dda9411d68a1b73c5bcd0a38e95b0ad";
const CONTRACT: &str = "5d04d13a1bbb777b29f090d684650edff30b1f5e8dcd027ee866a3d2ddeb2556";
const LAW: &str = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=off";
fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn text(v: &Value) -> R<&str> { v.as_str().ok_or("string required".into()) }
fn path_text(p: &Path) -> R<&str> { p.to_str().ok_or("UTF8 path required".into()) }
fn pin(p: &Path, consumed: &mut BTreeMap<String, String>) -> R<String> {
    let h = digest(&fs::read(p)?);
    let k = path_text(p)?.to_owned();
    if let Some(old) = consumed.insert(k, h.clone()) {
        require(old == h, "input changed while reading")?;
    }
    Ok(h)
}
fn read(p: &Path, consumed: &mut BTreeMap<String, String>) -> R<Value> {
    pin(p, consumed)?;
    strict_json::read(p)
}
fn seal(v: &mut Value, key: &str) -> R<String> {
    v[key] = json!("");
    let h = digest(&serde_json::to_vec(v)?);
    v[key] = json!(h);
    Ok(h)
}
fn reseal(m: &mut Value, mm: &mut Value) -> R<()> {
    let s = seal(&mut m["calendar"], "schedule_identity")?;
    m["static"]["schedule_identity"] = json!(s);
    let s = seal(&mut m["static"], "identity")?;
    mm["manifest_static_identity"] = json!(s);
    seal(mm, "identity")?;
    Ok(())
}
fn mm_projection(mm: &Value) -> R<Value> {
    let mut p = serde_json::Map::new();
    for k in ["manifest_static_identity", "rules", "nodes", "xy", "walk", "bike", "doors", "service"] {
        p.insert(k.into(), mm.get(k).ok_or("missing decoded MM input")?.clone());
    }
    p.insert("closures".into(), mm.get("closures").cloned().unwrap_or(json!([])));
    Ok(Value::Object(p))
}
fn mm_without_response_identity(mm: &Value) -> R<Value> {
    let mut m = mm.as_object().ok_or("MM object")?.clone();
    m.remove("identity");
    m.remove("full_q04_response");
    Ok(Value::Object(m))
}
fn quota(p: f64, r: f64) -> u64 { (p * r).round() as u64 }
fn number(v: f64) -> Value {
    json!({"value":v, "bits":format!("{:016x}", v.to_bits())})
}
fn interval(lo: f64, hi: f64, population: f64) -> Value {
    json!({"lo":number(lo),"hi":number(hi),
        "quota_lo":quota(population,lo),"quota_hi":quota(population,hi)})
}
struct Epoch {
    n: usize, dir: PathBuf, cp: Value, rec: Value, m: Value, mm: Value,
    access: Value, day: Value, cost: f64, rate: f64, q: u64, config: Value,
}
fn load(n: usize, consumed: &mut BTreeMap<String, String>) -> R<Epoch> {
    let dir = Path::new(RAW).join(format!("campaign_v2/witness_h1a1/epoch_{n}"));
    let cp = read(&dir.join("checkpoint.json"), consumed)?;
    let rec = read(&dir.join("receipt.json"), consumed)?;
    let m = read(&dir.join("balanced/manifest.json"), consumed)?;
    let mm = read(&dir.join("balanced/mm.json"), consumed)?;
    let access = read(&dir.join("day/access_0.json"), consumed)?;
    let day = read(&dir.join("day/day.json"), consumed)?;
    let execution = read(&dir.join("day/run.execution.json"), consumed)?;
    require(cp["contract_sha256"] == CONTRACT && cp["job_id"] == "witness_h1a1"
        && cp["update_index"] == json!(n), "frozen checkpoint subject")?;
    require(rec["passed"] == true && rec["job_id"] == cp["job_id"]
        && rec["update_index"] == cp["update_index"], "native receipt subject")?;
    let current = if n == 0 { &rec["source"] } else { &rec["next"] };
    require(current == &cp["source"], "receipt/checkpoint source identity")?;
    for (file, field) in [
        ("balanced/manifest.json","manifest_sha256"), ("balanced/mm.json","mm_sha256"),
        ("day/access_0.json","access_sha256"), ("day/day.json","day_sha256")
    ] {
        let f = dir.join(file);
        require(text(&cp["source"][field])? == consumed[path_text(&f)?], "source byte binding")?;
    }
    let mut sealed_m = m.clone();
    let mut sealed_mm = mm.clone();
    reseal(&mut sealed_m, &mut sealed_mm)?;
    require(sealed_m == m && sealed_mm == mm, "complete manifest/MM identity seals")?;
    require(day["manifest_sha256"] == cp["source"]["manifest_sha256"]
        && day["executable_sha256"] == ENGINE, "physical day input/binary binding")?;
    require(rec["execution"] == execution && execution["sha256"] == ENGINE
        && execution["bin"] == "metroflow-qim-run" && execution["exit"] == 0,
        "actual native process receipt")?;
    let expected_args = json!([
        path_text(&dir.join("balanced/manifest.json"))?,
        "86400", path_text(&dir.join("day/day.json"))?, "0,28800,86400",
        format!("{LAW};mm={}", path_text(&dir.join("balanced/mm.json"))?)
    ]);
    require(execution["args"] == expected_args, "fixed law/observation argv")?;
    let expected_env = json!([
        ["METROFLOW_QIM_TRIP_TABLE", path_text(&dir.join("day/trips.csv"))?],
        ["METROFLOW_QIM_TRIP_CELLS", "1586"]
    ]);
    require(execution["observation_environment"] == expected_env,
        "fixed observation environment")?;
    require(day["step_s"] == 5.0 && day["time_s"] == 86400.0
        && day["steps"] == 17280 && day["threads"] == 1 && day["replica_scale"] == 1,
        "frozen physical grid/horizon/single-thread configuration")?;
    let mm_id = text(&mm["identity"])?;
    require(day["multimodal"]["input_identity"] == mm["identity"]
        && cp["source"]["mm_identity"] == mm["identity"], "MM report identity binding")?;
    let run_suffix = format!(";mm={mm_id}");
    let run = text(&day["run_spec"])?.strip_suffix(&run_suffix)
        .ok_or("run spec must bind this exact MM identity")?;
    let model_suffix = format!("+qim-mm-v3-{}", mm_id.get(..12).ok_or("MM hash length")?);
    let model = text(&day["model_identity"])?.strip_suffix(&model_suffix)
        .ok_or("model identity must bind this MM identity")?;
    let config = json!({
        "argv_law":LAW, "argv_end":"86400", "snapshots":"0,28800,86400",
        "engine":ENGINE, "observation_cells":"1586",
        "run_spec_without_derived_mm_identity":run,
        "model_identity_without_derived_mm_identity":model,
        "admission":day["admission"],"step_s":day["step_s"],"time_s":day["time_s"],
        "steps":day["steps"],"threads":day["threads"],"replica_scale":day["replica_scale"],
        "road_law":day["road_law"],"wave_speed_m_s":day["wave_speed_m_s"],
        "byte_budget":m["byte_budget"]
    });
    let cost = response::purpose_cost(&access,"service")?.ok_or("unobserved service")?;
    require(num(&rec["metrics"]["service_cost_s"])?.to_bits() == cost.to_bits(),
        "actual native cost readback")?;
    let rate = num(&cp["latent_rate"])?;
    let population = num(&m["calendar"]["config"][0])?;
    require(population == 103000., "fixed witness population")?;
    let q = quota(population, rate);
    if n > 0 {
        require(num(&rec["transfer"]["service_requested"])? == q as f64,
            "actual native requested quota")?;
    }
    Ok(Epoch {n, dir, cp, rec, m, mm, access, day, cost, rate, q, config})
}
fn same_input(a: &Epoch, b: &Epoch) -> R<bool> {
    Ok(a.m == b.m && mm_projection(&a.mm)? == mm_projection(&b.mm)?
        && mm_without_response_identity(&a.mm)? == mm_without_response_identity(&b.mm)?
        && a.config == b.config && a.cp["params"] == b.cp["params"])
}
fn pair(a: &Epoch, b: &Epoch) -> R<Value> {
    Ok(json!({
        "a":a.n,"b":b.n,"q_a":a.q,"q_b":b.q,
        "complete_manifest_equal":a.m==b.m,
        "decoded_mm_equal":mm_projection(&a.mm)?==mm_projection(&b.mm)?,
        "all_mm_except_response_and_identity_equal":
            mm_without_response_identity(&a.mm)?==mm_without_response_identity(&b.mm)?,
        "physical_config_equal":a.config==b.config,
        "complete_physical_input_equal":same_input(a,b)?,
        "actual_cost_bits_equal":a.cost.to_bits()==b.cost.to_bits(),
        "actual_metrics_equal":a.rec["metrics"]==b.rec["metrics"]
    }))
}
fn reconstruct(old: &Epoch, expected: &Epoch, prior: f64, p: &response::Params) -> R<Value> {
    let next = response::update_rate(prior,Some(old.cost),p)?;
    let mut manifest = old.m.clone();
    let transfer = transfer::transfer_q04(&old.m,&mut manifest,"weekday",prior,next)?;
    let mut mm = old.mm.clone();
    // The actual response overwrite changes only excluded metadata; all decoded
    // MM fields, including the new manifest binding, are resealed below.
    reseal(&mut manifest,&mut mm)?;
    let equal = manifest == expected.m && mm_projection(&mm)? == mm_projection(&expected.mm)?
        && mm_without_response_identity(&mm)? == mm_without_response_identity(&expected.mm)?;
    Ok(json!({"from":old.n,"to_input":expected.n,"prior_rate":number(prior),
        "next_rate":number(next),"complete_manifest_equal":manifest==expected.m,
        "decoded_mm_equal":mm_projection(&mm)?==mm_projection(&expected.mm)?,
        "all_mm_except_response_and_identity_equal":
            mm_without_response_identity(&mm)?==mm_without_response_identity(&expected.mm)?,
        "physical_input_reconstructed":equal,"transfer":transfer}))
}
fn main() -> R<()> {
    let through: usize = std::env::args().nth(1).unwrap_or_else(||"7".into()).parse()?;
    require((7..=12).contains(&through), "usage: cycle_check [completed_prefix_7_to_12]")?;
    let mut consumed = BTreeMap::new();
    let contract_path = Path::new(REPO).join("artifacts/qim_q04_entry_closure_20261204/full_q04_contract_v2.json");
    require(pin(&contract_path,&mut consumed)? == CONTRACT,"frozen v2 contract")?;
    let kernel_dir = Path::new(REPO).join("crates/metroflow-rust/src/bin/qim_adaptive_growth");
    for (name, bytes, expected) in [
        ("full_response.rs",include_bytes!("/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs").as_slice(),"3df14cba85af95816dfb48e3d89c4e5e4f00348772af42b103820f22c16a88cc"),
        ("transfer.rs",include_bytes!("/home/cosmosapjw/metroflow_q04_entry_closure_20261204/crates/metroflow-rust/src/bin/qim_adaptive_growth/transfer.rs").as_slice(),"7b2015bb039e41bea4079c24c1ac58b1b53c3901467cc4cb93f97c6359c2c896")
    ] {
        require(digest(bytes)==expected && pin(&kernel_dir.join(name),&mut consumed)?==expected,
            "unchanged compiled native response/transfer source")?;
    }
    for (name,expected) in [
        ("v1_qim_engine.rs","c65967b398811271eee23733338db5624e65cf184105f89615c5182a113720c1"),
        ("v1_qim_mm.rs","eb1790954bde5cd6c2b0285460f1d89e81d4cdd271f8f38a8b3242177cb5fab1"),
        ("v1_calendar.rs","bdb491e80999769b46847fa13bd45a3481bbb546b2e213a19d734d368bf580f3")
    ] {
        require(pin(&Path::new(REPO).join("crates/metroflow-rust/src").join(name),&mut consumed)?==expected,
            "fixed physical projection semantics source")?;
    }
    let epochs: Vec<Epoch> = (0..=through).map(|n|load(n,&mut consumed)).collect::<R<_>>()?;
    let p: response::Params = serde_json::from_value(epochs[0].cp["params"].clone())?;
    p.validate()?;
    require(p.alpha==0.5 && p.r0==0.15,"nominal half-memory witness")?;
    for (i,e) in epochs.iter().enumerate() {
        require(e.cp["params"]==epochs[0].cp["params"]
            && e.cp["reference"]==epochs[0].cp["reference"]
            && e.config==epochs[0].config, "constant calibration/reference/physical configuration")?;
        if i > 0 {
            let previous = &epochs[i-1];
            let computed = response::update_rate(previous.rate,Some(previous.cost),&p)?;
            require(computed.to_bits()==e.rate.to_bits(),"actual native own-prior rate transition")?;
        }
    }
    let a = &epochs[3];
    let b = &epochs[4];
    require(a.q==15465 && b.q==15462,"actual candidate cells")?;
    for e in epochs.iter().skip(3) {
        let reference = if e.n%2==1 {a} else {b};
        require(same_input(reference,e)? && reference.cost.to_bits()==e.cost.to_bits()
            && reference.rec["metrics"]==e.rec["metrics"],
            "observed two-cell itinerary must have complete identical input and readouts")?;
    }
    let population = 103000.;
    // Root's one preselected interval; no automatic search or outcome tuning.
    let alo = a.rate;
    let ahi = alo + 2.0f64.powi(-18);
    let blo = response::update_rate(alo,Some(a.cost),&p)?;
    let bhi = response::update_rate(ahi,Some(a.cost),&p)?;
    let back_lo = response::update_rate(blo,Some(b.cost),&p)?;
    let back_hi = response::update_rate(bhi,Some(b.cost),&p)?;
    let quota_a = quota(population,alo)==15465 && quota(population,ahi)==15465;
    let quota_b = quota(population,blo)==15462 && quota(population,bhi)==15462;
    let enclosure = alo<=ahi && blo<=bhi && alo<=back_lo && back_hi<=ahi;
    let observed_inside = epochs.iter().skip(3).all(|e| {
        let (lo,hi) = if e.n%2==1 {(alo,ahi)} else {(blo,bhi)};
        e.rate>=lo && e.rate<=hi
    });
    let mut reconstructions = Vec::new();
    if quota_a && quota_b && enclosure {
        for (old,expected,rate) in [(a,b,alo),(a,b,ahi),(b,a,blo),(b,a,bhi)] {
            reconstructions.push(reconstruct(old,expected,rate,&p)?);
        }
    }
    let reconstruction_ok = reconstructions.len()==4
        && reconstructions.iter().all(|r|r["physical_input_reconstructed"]==true);
    let certified = quota_a && quota_b && enclosure && observed_inside && reconstruction_ok;
    let ta = response::service_propensity(a.cost,&p)?;
    let tb = response::service_propensity(b.cost,&p)?;
    let mut scalar_tail = Vec::new();
    let mut eventual_native_cycle = Value::Null;
    if certified {
        let mut ra = alo;
        for k in 1..=512 {
            let rb = response::update_rate(ra,Some(a.cost),&p)?;
            let next = response::update_rate(rb,Some(b.cost),&p)?;
            require(ra>=alo && ra<=ahi && rb>=blo && rb<=bhi && next>=alo && next<=ahi,
                "native scalar iteration left certified interval")?;
            if k<=8 {scalar_tail.push(json!({"two_step":k,"a":number(ra),"b":number(rb),"next_a":number(next)}));}
            if next.to_bits()==ra.to_bits() {
                eventual_native_cycle=json!({"two_step":k,"a":number(ra),"b":number(rb),
                    "one_step_quotas":[quota(population,ra),quota(population,rb)],
                    "exact_two_step_fixed_bits":true});
                break;
            }
            ra=next;
        }
    }
    let mut comparisons=Vec::new();
    for (x,y) in [(1,5),(2,6),(3,7),(4,8),(3,5),(4,6)] {
        if y<=through {comparisons.push(pair(&epochs[x],&epochs[y])?);}
    }
    let observations:Vec<Value>=epochs.iter().map(|e|json!({
        "n":e.n,"dir":e.dir,"r":number(e.rate),"q":e.q,
        "native_cost":number(e.cost),"metrics":e.rec["metrics"],
        "source":e.cp["source"]
    })).collect();
    for (path,expected) in &consumed {
        require(digest(&fs::read(path)?)==*expected,"consumed input changed during diagnostic")?;
    }
    let report = json!({
        "schema":"q04-native-local-two-cell-certificate-v1",
        "status":if certified {"LOCAL_TWO_CELL_CERTIFICATE"} else {"UNRESOLVED"},
        "local_physical_input_cycle_certified":certified,
        "q04_scientific_verdict":"NOT_EVALUATED",
        "new_physical_processes":0,"saved_input_grid_s":5,
        "frozen_contract_sha256":CONTRACT,"observed_through":through,
        "period":2,"first_observed_cycle_epoch":3,"phase_quotas":[15465,15462],
        "observations":observations,"requested_pair_checks":comparisons,
        "native_targets":{"a_cost":number(a.cost),"b_cost":number(b.cost),"a_target":number(ta),"b_target":number(tb)},
        "interval_a":interval(alo,ahi,population),"interval_b":interval(blo,bhi,population),
        "back_image":interval(back_lo,back_hi,population),
        "endpoint_checks":{"a_quota":quota_a,"b_quota":quota_b,"back_image_subset_a":enclosure,
            "actual_observed_rates_inside":observed_inside,"full_endpoint_reconstruction":reconstruction_ok},
        "endpoint_reconstructions":reconstructions,
        "theorem_basis":"Native midpoint and Q are monotone; all rate-dependent physical manifest fields factor through Q at fixed canonical witness structure. Four endpoint native transfer/reseal reconstructions bind both cells to actual complete inputs. MM identity/response metadata affect provenance, not decoded dynamics.",
        "real_affine_two_step_slope":0.25,
        "real_cycle_center_binary64_approximation_only":{"a":(ta+2.*tb)/3.,"b":(2.*ta+tb)/3.},
        "roundoff_bound":{"premise":"all midpoint outputs in [1/8,1/4); half multiplications exact",
            "one_midpoint_absolute_error_at_most":2.0f64.powi(-56),
            "two_step_absolute_defect_at_most":1.5*2.0f64.powi(-56),
            "asymptotic_phase_error_bound_from_real_cycle":2.0f64.powi(-55),
            "not_used_for_endpoint_acceptance":true},
        "native_scalar_tail_first8":scalar_tail,
        "eventual_exact_native_two_cycle":eventual_native_cycle,
        "scope":"Conditional local physical-input two-cycle under the frozen deterministic day law; scalar native diagnostic only. No broad convergence claim.",
        "unchanged_obligations":"Actual n10/n11/n12, both saved-input grids, original exact signs, fates, physical repetitions, restart and resources remain mandatory.",
        "no_campaign_memoization_authorization":true,
        "consumed_files":consumed
    });
    println!("{}",serde_json::to_string_pretty(&report)?);
    Ok(())
}
