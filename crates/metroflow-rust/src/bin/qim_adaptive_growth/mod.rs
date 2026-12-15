//! Source-bound Q04 experiment. The fixed Q03 plan and acceptance are not modified.
mod factorial;
mod transfer;
mod supply;
mod verify;
mod gridrank;
mod nodewait;
mod strict_json;
mod full_response;
mod full_q04;
mod full_entry;
mod full_allocation;
mod full_verify;
mod full_parity;
mod physical_slots;
use super::{write, R};
use strict_json::read;
use _metroflow_rust::{
    frozen_city::Matrix,
    qim_access_audit::{scan_with_calendar, CalendarCheck},
    qim_luti::{init, spec_without_mm, step, Config, State},
    qim_mm_prepare::{prepare_lineage, verify_identity, Service},
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};
const ENGINE: &str = "metroflow-qim-run";
const UPDATE: &str = "metroflow-qim-mode-next";
const BALANCE: &str = "metroflow-qim-work-balance";
const CAP: u64 = 8 * 1024 * 1024 * 1024;
const SPEC: &str = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live";
const CAMPAIGN_SHA: &str = "90f638d8d82865d121b3512cb3f052085244b36c4ee192a2c0ca8dde037c1bde";

fn require(b: bool, s: &str) -> R<()> {
    if !b {
        return Err(s.to_owned().into());
    }
    Ok(())
}
fn num(v: &Value) -> R<f64> {
    v.as_f64()
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or_else(|| format!("nonnegative finite number required: {v}").into())
}
fn string(v: &Value) -> R<&str> {
    v.as_str()
        .filter(|x| !x.is_empty())
        .ok_or("missing string".into())
}
fn sha(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn file_sha(p: &Path) -> R<String> {
    Ok(sha(&fs::read(p)?))
}
fn seal(v: &mut Value, k: &str) -> R<String> {
    v[k] = json!("");
    let h = sha(&serde_json::to_vec(v)?);
    v[k] = json!(h);
    Ok(h)
}
fn reseal(m: &mut Value, mm: &mut Value) -> R<()> {
    let s = seal(&mut m["calendar"], "schedule_identity")?;
    m["static"]["schedule_identity"] = json!(s);
    let s = seal(&mut m["static"], "identity")?;
    mm["manifest_static_identity"] = json!(s);
    seal(mm, "identity")?;
    verify_identity(mm).map_err(|e| e.to_string())?;
    Ok(())
}
fn identity(m: &Value, mm: &Value) -> R<()> {
    let mut c = m["calendar"].clone();
    let mut s = m["static"].clone();
    require(
        m["schema"] == "metroflow_native_declaration_v1"
            && seal(&mut c, "schedule_identity")? == string(&m["calendar"]["schedule_identity"])?
            && seal(&mut s, "identity")? == string(&m["static"]["identity"])?
            && m["calendar"]["schedule_identity"] == m["static"]["schedule_identity"]
            && m["static"]["identity"] == mm["manifest_static_identity"]
            && m["calendar"]["city_identity"] == m["static"]["city_identity"]
            && mm["city_identity"] == m["static"]["city_identity"],
        "manifest/sidecar identity",
    )?;
    verify_identity(mm).map_err(|e| e.to_string())?;
    Ok(())
}
fn same_supply(old: &Value, new: &Value) -> R<()> {
    for k in ["rules", "profiles", "nodes", "xy", "walk", "bike", "doors"] {
        require(
            old[k] == new[k],
            &format!("sidecar fixed field changed: {k}"),
        )?;
    }
    let mut a = old["service"].clone();
    let mut b = new["service"].clone();
    a.as_object_mut()
        .ok_or("service")?
        .remove("residents_within_s");
    b.as_object_mut()
        .ok_or("service")?
        .remove("residents_within_s");
    require(a == b, "service supply changed")
}
struct Runner {
    bin: PathBuf,
    hashes: BTreeMap<String, String>,
}
impl Runner {
    fn new(bin: &Path) -> R<Self> {
        let bin = bin.canonicalize()?;
        let mut hashes = BTreeMap::new();
        for b in [ENGINE, UPDATE, BALANCE] {
            hashes.insert(b.to_owned(), file_sha(&bin.join(b))?);
        }
        Ok(Self { bin, hashes })
    }
    fn launch(&self, bin: &str, args: &[String], stem: &Path, access: Option<&Path>) -> R<Value> {
        self.launch_env(bin, args, stem, access, &[])
    }
    fn launch_env(&self, bin: &str, args: &[String], stem: &Path, access: Option<&Path>, observations: &[(&str, String)]) -> R<Value> {
        let exe = self.bin.join(bin);
        require(file_sha(&exe)? == self.hashes[bin], "binary changed")?;
        let usage = stem.with_extension("rusage");
        let preparation_started = Instant::now();
        let mut c = Command::new("/usr/bin/time");
        c.args(["-f", "%U %S %M", "-o"])
            .arg(&usage)
            .arg("/usr/bin/timeout")
            .args([
                "--kill-after=10s",
                "7200",
                "/usr/bin/prlimit",
                &format!("--as={CAP}"),
                "--",
            ])
            .arg(&exe)
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .env("RAYON_NUM_THREADS", "1")
            .stdout(Stdio::from(File::create_new(
                stem.with_extension("stdout"),
            )?))
            .stderr(Stdio::from(File::create_new(
                stem.with_extension("stderr"),
            )?));
        if let Some(a) = access {
            c.env("METROFLOW_QIM_ACCESS_OUT", a)
                .env("METROFLOW_QIM_CHOICE_OBSERVE", "1")
                .env("METROFLOW_QIM_DEST_OBSERVE", "1");
        }
        for (key, value) in observations {
            require(matches!(*key, "METROFLOW_QIM_TRIP_TABLE" | "METROFLOW_QIM_TRIP_CELLS"), "unapproved observation setting")?;
            c.env(key, value);
        }
        let lease = if bin == ENGINE { Some(physical_slots::acquire(&self.bin)?) } else { None };
        if let Some(slot) = &lease {
            require(file_sha(&exe)? == self.hashes[bin], "binary changed while waiting for physical slot")?;
            c.stdin(slot.inherited_stdin()?);
        }
        let started_unix_ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos();
        // The physical resource cap covers the child, excluding admission queue time.
        // Nonphysical commands retain their original timing and execution envelope.
        let t = if lease.is_some() { Instant::now() } else { preparation_started };
        let mut child = c.spawn()?;
        drop(c); // drop the parent's Command-owned duplicate of the locked stdin OFD
        let child_pid = child.id();
        let status = child.wait()?;
        let wall = t.elapsed().as_secs_f64();
        let slot_receipt = lease.as_ref().map(|slot| json!({
            "schema":"metroflow-physical-slot-v1", "index":slot.index,
            "file":slot.path, "limit":physical_slots::LIMIT,
            "mechanism":"linux-flock-exclusive-inherited-stdin",
            "queue_wait_s":slot.queue_wait_s
        }));
        drop(lease); // close only; never explicitly unlock an inherited OFD
        let u = fs::read_to_string(&usage)?;
        let rss = u
            .split_whitespace()
            .last()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(u64::MAX / 1024)
            .saturating_mul(1024);
        let mut rec = json!({"bin":bin,"sha256":self.hashes[bin],"args":args,"exit":status.code(),"wall_s":wall,"peak_rss_bytes":rss,"observation_environment":observations,"child_pid":child_pid,"started_unix_ns":started_unix_ns});
        if let Some(slot) = slot_receipt {
            rec["queue_wait_s"] = slot["queue_wait_s"].clone();
            rec["physical_slot"] = slot;
        }
        write(&stem.with_extension("execution.json"), &rec)?;
        require(
            status.success() && wall <= 7200. && rss <= CAP && file_sha(&exe)? == self.hashes[bin],
            &format!(
                "child failed or resource cap: {bin}, see {}",
                stem.display()
            ),
        )?;
        Ok(rec)
    }
    fn day(&self, man: &Path, mm: &Path, dir: &Path, end: u64, full: bool) -> R<Value> {
        self.day_spec(man, mm, dir, end, full, SPEC)
    }
    fn day_spec(&self, man: &Path, mm: &Path, dir: &Path, end: u64, full: bool, spec: &str) -> R<Value> {
        require(!spec.contains(";mm="), "day_spec binds its own multimodal input")?;
        fs::create_dir(dir)?;
        let a = dir.join("access_0.json");
        let args = vec![
            path(man)?,
            end.to_string(),
            path(&dir.join("day.json"))?,
            if full {
                "0,28800,86400".into()
            } else {
                String::new()
            },
            format!("{spec};mm={}", path(mm)?),
        ];
        let observations = if spec.split(';').any(|x| x == "routing=dynamic") {
            vec![("METROFLOW_QIM_TRIP_TABLE", path(&dir.join("trips.csv"))?), ("METROFLOW_QIM_TRIP_CELLS", "1586".to_owned())]
        } else { Vec::new() };
        self.launch_env(ENGINE, &args, &dir.join("run"), full.then_some(a.as_path()), &observations)
    }
}
fn path(p: &Path) -> R<String> {
    Ok(p.to_str().ok_or("non-UTF8 path")?.to_owned())
}
struct Source {
    dir: PathBuf,
    m: Value,
    mm: Value,
    day: Value,
    access: Value,
    hash: Value,
}
impl Source {
    fn read(dir: &Path, r: &Runner, case: &str) -> R<Self> {
        Self::read_checked(dir, r, case, None, 5.)
    }
    fn read_spec(dir: &Path, r: &Runner, case: &str, spec: &str, step_s: f64) -> R<Self> {
        Self::read_checked(dir, r, case, Some(spec), step_s)
    }
    fn read_checked(dir: &Path, r: &Runner, case: &str, expected_spec: Option<&str>, step_s: f64) -> R<Self> {
        require(step_s.is_finite() && step_s > 0., "expected physical grid")?;
        let mp = dir.join("balanced/manifest.json");
        let xp = dir.join("balanced/mm.json");
        let dp = dir.join("day/day.json");
        let ap = dir.join("day/access_0.json");
        let m = read(&mp)?;
        let mm = read(&xp)?;
        let day = read(&dp)?;
        let access = read(&ap)?;
        let hash = json!({"manifest_sha256":file_sha(&mp)?,"mm_sha256":file_sha(&xp)?,"day_sha256":file_sha(&dp)?,"access_sha256":file_sha(&ap)?,"static_identity":m["static"]["identity"],"schedule_identity":m["calendar"]["schedule_identity"],"mm_identity":mm["identity"]});
        identity(&m, &mm)?;
        let spec = string(&day["run_spec"])?;
        require(
            mm["case"] == case
                && day["manifest_sha256"] == hash["manifest_sha256"]
                && day["executable_sha256"] == r.hashes[ENGINE]
                && day["multimodal"]["input_identity"] == mm["identity"]
                && spec.rsplit_once(";mm=").map(|x| x.1) == mm["identity"].as_str()
                && num(&day["time_s"])? == 86400.
                && num(&day["step_s"])? == step_s
                && num(&day["threads"])? == 1.
                && day["python_runtime_dependency"] == "none"
                && access["binding"]["city_identity"] == mm["city_identity"]
                && access["binding"]["manifest_static_identity"] == m["static"]["identity"]
                && access["binding"]["run_spec"] == day["run_spec"]
                && access["binding"]["model_identity"] == day["model_identity"]
                && num(&access["binding"]["end_s"])? == 86400.
                && !access["full"]["choice_by_purpose_od"].is_null()
                && access["full"]["choice_by_purpose_od"] == day["qim_choice_by_purpose_od"]
                && !access["full"]["choice_by_purpose_hour"].is_null()
                && access["full"]["choice_by_purpose_hour"] == day["qim_choice_by_purpose_hour"],
            "day/access binding",
        )?;
        if let Some(expected) = expected_spec {
            require(!expected.contains(";mm="), "source spec binds its own multimodal input")?;
            let binding = _metroflow_rust::qim_spec_binding(&m, &format!("{expected};mm={}", path(&xp)?)).map_err(|e| e.to_string())?;
            require(day["run_spec"] == binding["run_spec"] && day["model_identity"] == binding["model_identity"] && m["static"]["identity"] == binding["manifest_static_identity"] && mm["city_identity"] == binding["city_identity"], "typed physical law binding")?;
        }
        let audit = scan_with_calendar(dir, 1, CalendarCheck::Intrinsic)?;
        require(
            audit.records == 1 && audit.violations == 0,
            "intrinsic access audit",
        )?;
        let s = audit.files[0]
            .summary
            .as_ref()
            .ok_or("missing audit summary")?;
        let demand = transfer::total(&m)?;
        require(
            (s.requested as f64 - demand).abs() <= 1. + 1e-9
                && s.residents as f64 == num(&m["calendar"]["config"][0])?,
            "declared demand or residents differs from access",
        )?;
        require(
            (num(&day["calendar_totals_fluid"][0])? - 2. * demand).abs() < 1e-5,
            "paired trip mass",
        )?;
        let totals = &access["full"]["totals"];
        require(num(&totals["unsupported"])? == 0., "unsupported trips")?;
        Ok(Self {
            dir: dir.to_owned(),
            m,
            mm,
            day,
            access,
            hash,
        })
    }
    fn unchanged(&self) -> R<()> {
        for (f, k) in [
            ("balanced/manifest.json", "manifest_sha256"),
            ("balanced/mm.json", "mm_sha256"),
            ("day/day.json", "day_sha256"),
            ("day/access_0.json", "access_sha256"),
        ] {
            require(
                file_sha(&self.dir.join(f))? == string(&self.hash[k])?,
                "causal source modified",
            )?;
        }
        Ok(())
    }
    fn bind_state(&self, s: &mut State) -> R<()> {
        s.run_city_identity = string(&self.m["calendar"]["city_identity"])?.into();
        s.manifest_static_identity = string(&self.m["static"]["identity"])?.into();
        s.mm_identity = string(&self.mm["identity"])?.into();
        s.run_spec = spec_without_mm(string(&self.day["run_spec"])?);
        Ok(())
    }
}
fn copy_new(src: &Path, dst: &Path) -> R<()> {
    let mut a = File::open(src)?;
    let mut b = File::create_new(dst)?;
    std::io::copy(&mut a, &mut b)?;
    Ok(())
}
fn capacity_only(before: &Value, after: &Value) -> R<()> {
    let strip = |m: &Value| -> R<Value> {
        let mut v = m.clone();
        let labels = v["calendar"]["labels"].as_array().ok_or("labels")?;
        let work = labels.iter().position(|x| x == "\"work\"").ok_or("work")? as u64;
        let choices = v["calendar"]["destination_choice"]
            .as_array()
            .ok_or("choices")?
            .iter()
            .filter(|r| r[1].as_u64() != Some(work))
            .cloned()
            .collect::<Vec<_>>();
        v["calendar"]["destination_choice"] = json!(choices);
        v["calendar"]["schedule_identity"] = Value::Null;
        v["static"]["schedule_identity"] = Value::Null;
        v["static"]["identity"] = Value::Null;
        Ok(v)
    };
    require(
        strip(before)? == strip(after)?,
        "balance altered nonwork or physical fields",
    )
}
pub fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, inputs, bins, case_id, epochs, out] = a else {
        return Err("adaptive ROOT MATRIX INPUTS BIN_DIR CASE EPOCHS NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let inputs = Path::new(inputs).canonicalize()?;
    let (matrix, _) = Matrix::load(Path::new(matrix_p))?;
    let case = matrix
        .cases
        .iter()
        .find(|c| &c.id == case_id)
        .ok_or("unknown case")?;
    let epochs: u32 = epochs.parse()?;
    require((1..=12).contains(&epochs), "bounded epoch count")?;
    let r = Runner::new(Path::new(bins))?;
    let campaign_p = root.join("artifacts/qim_q03_closure_20261203/C08_campaign.json");
    require(file_sha(&campaign_p)? == CAMPAIGN_SHA, "Q03 campaign bytes")?;
    let campaign = read(&campaign_p)?;
    let initial = campaign["cases"]
        .as_array()
        .ok_or("Q03 cases")?
        .iter()
        .find(|x| x["case"] == *case_id)
        .ok_or("Q03 case")?;
    require(
        initial["status"] == "VERIFIED_SCOPED" || initial["status"] == "PASS",
        "Q03 not accepted",
    )?;
    let config: Config = serde_json::from_value(
        json!({"case":case_id,"adapter":"full","rule":"B","increment":1000,"service":"arterial-high","bridge_urban":false,"tie_z":1.0}),
    )?;
    let (mut state, mut snap, base) =
        init(&root, &matrix, case, config).map_err(|e| e.to_string())?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let ep = out.join("epoch_0");
    fs::create_dir(&ep)?;
    fs::create_dir(ep.join("balanced"))?;
    fs::create_dir(ep.join("day"))?;
    let input = inputs.join(case_id);
    for (f, d) in [
        ("manifest.json", "balanced/manifest.json"),
        ("mm.json", "balanced/mm.json"),
        ("day.json", "day/day.json"),
        ("access.json", "day/access_0.json"),
    ] {
        copy_new(&input.join(f), &ep.join(d))?;
    }
    let mut source = Source::read(&ep, &r, case_id)?;
    require(
        source.hash == initial["final_input"],
        "initial source differs from Q03 final input",
    )?;
    require(
        state.run_city_identity == string(&source.m["calendar"]["city_identity"])?
            && state.stocks.iter().map(|s| s.residents()).sum::<u64>() as f64
                == num(&source.m["calendar"]["config"][0])?,
        "initial stock state",
    )?;
    source.bind_state(&mut state)?;
    write(&ep.join("state.json"), &serde_json::to_value(&state)?)?;
    write(&ep.join("snapshot.json"), &snap)?;
    write(&out.join("baseline_manifest.json"), &base)?;
    let r0 = if case.day == "weekday" { 0.15 } else { 0.4 };
    let mut latent = r0;
    let anchor = transfer::service_cost(&source.access)?.ok_or("no initial service reference")?;
    let mut rows = vec![];
    for epoch in 1..=epochs {
        let ep = out.join(format!("epoch_{epoch}"));
        fs::create_dir(&ep)?;
        source.unchanged()?;
        let joint = ep.join("joint");
        r.launch(
            UPDATE,
            &[
                "joint".into(),
                path(&source.dir.join("balanced/manifest.json"))?,
                path(&source.dir.join("balanced/mm.json"))?,
                path(&source.dir.join("day/access_0.json"))?,
                path(&source.dir.join("day/day.json"))?,
                "7200".into(),
                path(&joint)?,
            ],
            &ep.join("joint"),
            None,
        )?;
        let jm = read(&joint.join("manifest.json"))?;
        let jmm = read(&joint.join("mm.json"))?;
        identity(&jm, &jmm)?;
        let ju = read(&joint.join("update.json"))?;
        require(
            ju["prior_manifest_sha256"] == source.hash["manifest_sha256"]
                && ju["prior_day_sha256"] == source.hash["day_sha256"]
                && ju["policy"]["prior_access_sha256"] == source.hash["access_sha256"]
                && ju["next_mm_identity"] == jmm["identity"],
            "joint provenance",
        )?;
        let (mut next, ns, mut fresh, mut growth) =
            step(&matrix, case, &state, snap, &source.access).map_err(|e| e.to_string())?;
        growth["next_service"] = json!("arterial-high");
        next.services.push("arterial-high".into());
        *next.chain.last_mut().ok_or("missing growth lineage")? = growth.clone();
        let mut mm = prepare_lineage(
            &root,
            &matrix,
            case,
            &fresh,
            Service::parse("arterial-high").map_err(|e| e.to_string())?,
            false,
            Some((&json!({"chain":next.chain}), &base)),
        )
        .map_err(|e| e.to_string())?;
        same_supply(&source.mm, &mm)?;
        write(&ep.join("fresh_manifest.json"), &fresh)?;
        write(&ep.join("growth.json"), &growth)?;
        let cost = transfer::service_cost(&source.access)?;
        let nr = transfer::rate(latent, r0, cost, anchor);
        let report = transfer::transfer(&jm, &mut fresh, &case.day, latent, nr)?;
        mm["q04_growth_choice"] = json!({"schema":"q04_lagged_growth_v1","prior":source.hash,"joint_manifest_sha256":file_sha(&joint.join("manifest.json"))?,"growth_sha256":file_sha(&ep.join("growth.json"))?,"reference_cost_s":anchor,"prior_cost_s":cost,"transfer":report});
        reseal(&mut fresh, &mut mm)?;
        let prop = ep.join("proposal");
        fs::create_dir(&prop)?;
        write(&prop.join("manifest.json"), &fresh)?;
        write(&prop.join("mm.json"), &mm)?;
        let bal = ep.join("balanced");
        r.launch(
            BALANCE,
            &[
                "balance".into(),
                path(&prop.join("manifest.json"))?,
                path(&prop.join("mm.json"))?,
                path(&bal)?,
            ],
            &ep.join("balance"),
            None,
        )?;
        let bm = read(&bal.join("manifest.json"))?;
        let bmm = read(&bal.join("mm.json"))?;
        identity(&bm, &bmm)?;
        capacity_only(&fresh, &bm)?;
        let cert = read(&bal.join("update.json"))?;
        let policy = &cert["policy"];
        let tol = num(&policy["absolute_tolerance_persons"])?;
        let t = num(&report["T_new"])?;
        require(
            policy["prior_manifest_sha256"] == file_sha(&prop.join("manifest.json"))?
                && policy["prior_sidecar_sha256"] == file_sha(&prop.join("mm.json"))?
                && cert["next_mm_identity"] == bmm["identity"]
                && policy == &bmm["work_capacity_choice"],
            "capacity provenance",
        )?;
        require(
            (num(&policy["minimum_moved_persons"])? - t).abs() <= tol
                && (num(&policy["measured_l1_persons"])? - 2. * t).abs() <= tol
                && transfer::excess(&bm)? <= tol
                && tol == 1e-10 * num(&report["work"])?,
            "capacity result",
        )?;
        let exec = r.day(
            &bal.join("manifest.json"),
            &bal.join("mm.json"),
            &ep.join("day"),
            86400,
            true,
        )?;
        let observed = Source::read(&ep, &r, case_id)?;
        require(
            spec_without_mm(string(&observed.day["run_spec"])?) == state.run_spec,
            "run law changed",
        )?;
        observed.bind_state(&mut next)?;
        require(
            next.stocks.iter().map(|s| s.residents()).sum::<u64>() as f64
                == num(&report["population_after"])?,
            "growth state mass",
        )?;
        write(&ep.join("state.json"), &serde_json::to_value(&next)?)?;
        write(&ep.join("snapshot.json"), &ns)?;
        source.unchanged()?;
        let receipt = json!({"epoch":epoch,"case":case_id,"prior":source.hash,"next":observed.hash,"reference_cost_s":anchor,"prior_cost_s":cost,"next_cost_s":transfer::service_cost(&observed.access)?,"report":report,"capacity":policy,"fates":observed.access["full"]["totals"],"pending":next.pending,"execution":exec});
        write(&ep.join("receipt.json"), &receipt)?;
        println!(
            "{}",
            json!({"epoch":epoch,"case":case_id,"report":report,"fates":receipt["fates"]})
        );
        rows.push(receipt);
        source = observed;
        state = next;
        snap = ns;
        latent = nr;
    }
    write(
        &out.join("campaign.json"),
        &json!({"schema":"q04_lagged_growth_experiment_v1","case":case_id,"epochs":rows,"scope":"exploratory_fixed_support_no_calibration","executables":r.hashes,"passed":true}),
    )?;
    Ok(())
}

pub fn verify_run(args: &[String]) -> R<()> {
    verify::run(args)
}

 pub fn factorial_run(args: &[String]) -> R<()> { factorial::run(args) }
pub fn restart_run(args:&[String])->R<()> {verify::restart(args)}

pub fn trajectory_run(a:&[String])->R<()> {factorial::trajectory_run(a)}

pub fn supply_run(a:&[String])->R<()> {supply::run(a)}

pub fn sector_run(a:&[String])->R<()> {supply::sector_run(a)}
pub fn sector_path_run(a:&[String])->R<()> {supply::sector_path_run(a)}
pub fn land_run(a:&[String])->R<()> {supply::land_run(a)}
pub fn lexland_run(a:&[String])->R<()> {supply::lexland_run(a)}
pub fn pareto_run(a:&[String])->R<()> {supply::pareto_run(a)}
pub fn exchange_run(a:&[String])->R<()> {supply::exchange_run(a)}
pub fn gridrank_run(a:&[String])->R<()> {gridrank::run(a)}
pub fn grid_intervals(a:&[String])->R<()> {gridrank::intervals(a)}

pub fn nodewait_run(a: &[String]) -> R<()> { nodewait::run(a) }

pub fn full_q04_run(a: &[String]) -> R<()> { full_q04::run(a) }

pub fn full_q04_entry_run(a: &[String]) -> R<()> {
 if a.len()!=3 {return Err("full-q04-entry CONTRACT OLD_RAW NEW_DIR".into());}
 full_entry::run(Path::new(&a[0]),Path::new(&a[1]),Path::new(&a[2]))?; Ok(())
}
pub fn full_q04_frontier_run(a: &[String]) -> R<()> { supply::full_q04_frontier_run(a) }

pub fn full_q04_audit_run(a:&[String])->R<()> { full_q04::audit_run(a) }

pub fn full_q04_fixtures_run(a:&[String])->R<()> {
 if a.len()!=1 {return Err("full-q04-fixtures NEW_OUTPUT_JSON".into());}
 let v=full_allocation::validate()?; full_allocation::validate_receipt(&v)?; write(Path::new(&a[0]),&v)
}

pub fn full_q04_verify_run(a:&[String])->R<()> {full_verify::run(a)}
pub fn full_q04_parity_run(a:&[String])->R<()> {full_parity::run(a)}

pub fn full_q04_completion_run(a:&[String])->R<()> { supply::full_q04_completion_run(a) }
