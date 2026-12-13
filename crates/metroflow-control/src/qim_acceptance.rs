//! Native reproducible acceptance campaign for the QIM candidate.
//! Each solver is a fresh, bounded Rust process. A failed case never promotes release.
use crate::{file_sha, qim_plan as plan, read_json, require, sha, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};

const BINS: [&str; 4] = [
    "metroflow-frozen-prepare",
    "metroflow-qim-mm-prepare",
    "metroflow-qim-run",
    "metroflow-qim-access-audit",
];
const CHECKPOINTS: &str = "28800,43200,86400";

pub fn path(p: &Path) -> Result<String> {
    p.to_str()
        .map(str::to_owned)
        .ok_or_else(|| format!("non-UTF8 path {}", p.display()))
}

pub fn write(p: &Path, v: &Value) -> Result<()> {
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)
        .map_err(|e| format!("{}: {e}", p.display()))?;
    serde_json::to_writer_pretty(file, v).map_err(|e| e.to_string())
}

pub fn number(v: &Value, field: &str) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or_else(|| format!("missing/invalid nonnegative {field}"))
}

fn array(v: &Value, n: usize, field: &str) -> Result<Vec<f64>> {
    let a = v.as_array().ok_or_else(|| format!("missing {field}"))?;
    require(a.len() == n, &format!("wrong array length {field}"))?;
    a.iter().map(|x| number(x, field)).collect()
}

pub fn count(v: &Value, field: &str) -> Result<u64> {
    if let Some(x) = v.as_u64() {
        require(x <= 1 << 53, "unsafe integer count")?;
        return Ok(x);
    }
    let x = number(v, field)?;
    require(
        x <= (1u64 << 53) as f64 && x.fract() == 0.,
        "nonintegral or oversized count",
    )?;
    Ok(x as u64)
}
fn digest_ok(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

pub struct Harness {
    pub(crate) root: PathBuf,
    pub(crate) bins: PathBuf,
    pub(crate) hashes: BTreeMap<String, String>,
}
impl Harness {
    fn new(root: PathBuf, bins: PathBuf) -> Result<Self> {
        Self::with_extra(root, bins, &[])
    }
    pub fn with_extra(root: PathBuf, bins: PathBuf, extra: &[&str]) -> Result<Self> {
        let mut hashes = BTreeMap::new();
        for bin in BINS.into_iter().chain(extra.iter().copied()) {
            hashes.insert(bin.to_string(), file_sha(&bins.join(bin))?);
        }
        Ok(Self { root, bins, hashes })
    }
    pub fn unchanged(&self) -> Result<()> {
        for (bin, sha) in &self.hashes {
            require(
                file_sha(&self.bins.join(bin))? == *sha,
                "executable changed",
            )?;
        }
        require(
            file_sha(&self.root.join(plan::MATRIX))? == plan::MATRIX_SHA,
            "matrix changed",
        )
    }
    pub(crate) fn launch(
        &self,
        bin: &str,
        args: &[String],
        stem: &Path,
        access: Option<&Path>,
    ) -> Result<f64> {
        self.launch_observed(bin, args, stem, access, false)
    }
    pub(crate) fn launch_observed(
        &self,
        bin: &str,
        args: &[String],
        stem: &Path,
        access: Option<&Path>,
        observe_choices: bool,
    ) -> Result<f64> {
        self.launch_recorded(bin, args, stem, access, observe_choices, &[])
    }
    pub fn launch_recorded(
        &self,
        bin: &str,
        args: &[String],
        stem: &Path,
        access: Option<&Path>,
        observe_choices: bool,
        extras: &[(&str, String)],
    ) -> Result<f64> {
        let exe = self.bins.join(bin);
        require(
            file_sha(&exe)? == self.hashes[bin],
            "executable changed before invocation",
        )?;
        let log = |suffix: &str| -> Result<File> {
            File::create_new(stem.with_extension(suffix)).map_err(|e| e.to_string())
        };
        let t = Instant::now();
        let rusage_path = stem.with_extension("rusage");
        let mut cmd = Command::new("/usr/bin/time");
        cmd.args(["-f", "%U %S %M", "-o"])
            .arg(&rusage_path)
            .arg("/usr/bin/timeout")
            .args([
                "--kill-after=10s",
                "7200",
                "/usr/bin/prlimit",
                &format!("--as={}", plan::BYTES),
                "--",
            ])
            .arg(&exe)
            .args(args)
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("LC_ALL", "C")
            .env("RAYON_NUM_THREADS", "1")
            .stdout(Stdio::from(log("stdout")?))
            .stderr(Stdio::from(log("stderr")?));
        if let Some(out) = access {
            cmd.env("METROFLOW_QIM_ACCESS_OUT", out);
        }
        if observe_choices {
            cmd.env("METROFLOW_QIM_CHOICE_OBSERVE", "1")
                .env("METROFLOW_QIM_DEST_OBSERVE", "1");
        }
        for (key, value) in extras {
            require(
                matches!(
                    *key,
                    "METROFLOW_QIM_EVENT_FAST"
                        | "METROFLOW_QIM_TRIP_TABLE"
                        | "METROFLOW_QIM_PHYSICS"
                        | "METROFLOW_QIM_QUEUE_CERT"
                        | "METROFLOW_QIM_TRIP_CELLS"
                        | "METROFLOW_QIM_MM_TRIPS"
                        | "METROFLOW_QIM_MOVE_TRACE"
                        | "METROFLOW_QIM_TRACE_WINDOW"
                        | "METROFLOW_QIM_TRIP_CAUSES"
                        | "METROFLOW_QIM_LINK_TRAJ"
                ),
                "unknown observational output",
            )?;
            cmd.env(key, value);
        }
        let status = cmd.status().map_err(|e| e.to_string());
        let wall = t.elapsed().as_secs_f64();
        let rusage = fs::read_to_string(&rusage_path).ok().and_then(|s| {
            let line = s.lines().last()?;
            let v = line
                .split_whitespace()
                .map(str::parse::<f64>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .ok()?;
            (v.len() == 3 && v.iter().all(|n| n.is_finite() && *n >= 0.)).then_some(v)
        });
        let mut execution = json!({"bin":bin,"sha256":self.hashes[bin],"args":args,
            "wall_s":wall,"rusage_user_system_maxrss_kib":rusage,"address_space_bytes":plan::BYTES,"threads":1,"access_out":access,
            "exit_code":status.as_ref().ok().and_then(|s|s.code()),"launch_error":status.as_ref().err(),
            "choice_observers":observe_choices});
        if !extras.is_empty() {
            execution["observation_env"] = json!(extras);
            let mut hashes = serde_json::Map::new();
            for (key, path) in extras {
                if matches!(
                    *key,
                    "METROFLOW_QIM_TRIP_TABLE"
                        | "METROFLOW_QIM_PHYSICS"
                        | "METROFLOW_QIM_QUEUE_CERT"
                        | "METROFLOW_QIM_MM_TRIPS"
                        | "METROFLOW_QIM_MOVE_TRACE"
                        | "METROFLOW_QIM_TRIP_CAUSES"
                )
                    && Path::new(path).is_file()
                {
                    hashes.insert((*key).to_owned(), json!(file_sha(Path::new(path))?));
                }
            }
            execution["observed_file_sha256"] = Value::Object(hashes);
        }
        write(&stem.with_extension("execution.json"), &execution)?;

        require(
            status?.success(),
            &format!("{bin} invocation failed at {}", stem.display()),
        )?;
        require(
            rusage
                .as_ref()
                .is_some_and(|r| r[2] > 0. && 1024. * r[2] <= plan::BYTES as f64),
            "missing or excessive process RSS",
        )?;
        require(
            wall <= plan::WALL_S as f64,
            "fresh process wall limit exceeded",
        )?;
        require(
            file_sha(&exe)? == self.hashes[bin],
            "executable changed during invocation",
        )?;
        Ok(wall)
    }
    fn prepare(&self, case: &str, dt: f64, dir: &Path) -> Result<Prepared> {
        fs::create_dir(dir).map_err(|e| e.to_string())?;
        let man = dir.join("manifest.json");
        let mm = dir.join("mm.json");
        let prep = dir.join("prepare.json");
        let args = vec![
            path(&self.root)?,
            path(&self.root.join(plan::MATRIX))?,
            case.into(),
            "1".into(),
            dt.to_string(),
            path(&man)?,
            path(&prep)?,
        ];
        self.launch(BINS[0], &args, &dir.join("prepare"), None)?;
        let args = vec![
            path(&self.root)?,
            path(&self.root.join(plan::MATRIX))?,
            case.into(),
            path(&man)?,
            "arterial-high".into(),
            path(&mm)?,
        ];
        self.launch(BINS[1], &args, &dir.join("prepare_mm"), None)?;
        let m = read_json(&man)?;
        let s = read_json(&mm)?;
        let prep_report = read_json(&prep)?;
        require(
            number(&m["calendar"]["config"][0], "population")? == 100000.
                && number(&m["static"]["step_s"], "step_s")? == dt
                && s["case"] == case
                && s["service"]["id"] == "arterial-high"
                && s["manifest_static_identity"] == m["static"]["identity"]
                && s["city_identity"] == m["calendar"]["city_identity"]
                && digest_ok(&s["identity"])
                && prep_report["matrix_sha256"] == plan::MATRIX_SHA,
            "prepared inputs not bound to case/step/matrix",
        )?;
        Ok(Prepared {
            dt,
            manifest: man,
            mm,
            manifest_value: m,
            mm_value: s,
            mm_sha: file_sha(&dir.join("mm.json"))?,
            manifest_sha: file_sha(&dir.join("manifest.json"))?,
        })
    }
    fn day(&self, prepared: &Prepared, dir: &Path, end: u64, full: bool) -> Result<Value> {
        self.day_observed(prepared, dir, end, full, false)
    }
    pub(crate) fn day_observed(
        &self,
        prepared: &Prepared,
        dir: &Path,
        end: u64,
        full: bool,
        observe_choices: bool,
    ) -> Result<Value> {
        fs::create_dir(dir).map_err(|e| e.to_string())?;
        let access = dir.join("access_0.json");
        let receipt = dir.join("day.json");
        let args = vec![
            path(&prepared.manifest)?,
            end.to_string(),
            path(&receipt)?,
            if full {
                CHECKPOINTS.into()
            } else {
                String::new()
            },
            prepared.spec()?,
        ];
        self.launch_observed(
            BINS[2],
            &args,
            &dir.join("run"),
            full.then_some(access.as_path()),
            observe_choices,
        )?;
        let r = read_json(&receipt)?;
        prepared.check_receipt(&r, &self.hashes[BINS[2]], end, false)?;
        require(
            r["threads"] == 1
                && r["python_runtime_dependency"] == "none"
                && number(&r["step_s"], "step_s")? == prepared.dt
                && number(&r["steps"], "steps")? == end as f64 / prepared.dt,
            "run mode, step or iteration identity",
        )?;
        if full {
            require(
                r["schema"] == "metroflow_qim_receipt_v1",
                "full receipt schema",
            )?;
            let a = read_json(&access)?;
            prepared.check_access(&a, &r)?;
            fs::hard_link(&prepared.manifest, dir.join("manifest_0.dt5.json"))
                .map_err(|e| e.to_string())?;
        }
        Ok(r)
    }
}

pub struct Prepared {
    pub(crate) dt: f64,
    pub(crate) manifest: PathBuf,
    pub(crate) mm: PathBuf,
    pub(crate) manifest_sha: String,
    pub(crate) mm_sha: String,
    pub(crate) manifest_value: Value,
    pub(crate) mm_value: Value,
}
pub fn reseal(v: &mut Value, key: &str) -> Result<String> {
    require(v.as_object().is_some(), "identity owner must be an object")?;
    v[key] = json!("");
    let id = sha(&serde_json::to_vec(v).map_err(|e| e.to_string())?);
    v[key] = json!(id);
    Ok(id)
}
pub(crate) fn verify_seal(v: &Value, key: &str) -> Result<()> {
    require(
        digest_ok(&v[key]),
        "supplied input identity is missing or malformed",
    )?;
    let mut copy = v.clone();
    require(
        reseal(&mut copy, key)? == v[key].as_str().unwrap(),
        "supplied input identity mismatch",
    )
}
pub(crate) fn validate_supplied_values(m: &Value, mm: &Value, case: &str) -> Result<()> {
    require(
        m["schema"] == "metroflow_native_declaration_v1"
            && mm["schema"] == "qim_multimodal_input_v1",
        "supplied manifest/sidecar schema mismatch",
    )?;
    verify_seal(&m["calendar"], "schedule_identity")?;
    verify_seal(&m["static"], "identity")?;
    verify_seal(mm, "identity")?;
    require(
        mm["case"] == case
            && mm["service"]["id"] == "arterial-high"
            && number(&m["calendar"]["config"][0], "population")? == 100000.
            && m["static"]["city_identity"] == m["calendar"]["city_identity"]
            && mm["city_identity"] == m["calendar"]["city_identity"]
            && mm["manifest_static_identity"] == m["static"]["identity"]
            && m["static"]["schedule_identity"] == m["calendar"]["schedule_identity"],
        "supplied case, city, service or input identity mismatch",
    )?;
    require(
        digest_ok(&m["calendar"]["city_identity"]),
        "supplied city identity malformed",
    )
}
impl Prepared {
    pub(crate) fn supplied(manifest: &Path, mm: &Path, case: &str) -> Result<Self> {
        let m = read_json(manifest)?;
        let s = read_json(mm)?;
        validate_supplied_values(&m, &s, case)?;
        let dt = number(&m["static"]["step_s"], "supplied step_s")?;
        require(dt == 5., "supplied candidate must use the fixed 5 s step")?;
        Ok(Self {
            dt,
            manifest: manifest.to_owned(),
            mm: mm.to_owned(),
            manifest_sha: file_sha(manifest)?,
            mm_sha: file_sha(mm)?,
            manifest_value: m,
            mm_value: s,
        })
    }
    fn spec(&self) -> Result<String> {
        Ok(format!("{};mm={}", plan::CANDIDATE_SPEC, path(&self.mm)?))
    }
    pub(crate) fn unchanged(&self) -> Result<()> {
        require(
            file_sha(&self.manifest)? == self.manifest_sha && file_sha(&self.mm)? == self.mm_sha,
            "prepared input changed",
        )
    }
    pub(crate) fn check_receipt(
        &self,
        r: &Value,
        exe_sha: &str,
        end: u64,
        restart: bool,
    ) -> Result<()> {
        self.unchanged()?;
        require(
            r["executable_sha256"] == exe_sha
                && r["manifest_sha256"] == self.manifest_sha
                && number(&r["time_s"], "time_s")? == end as f64,
            "wrong process identity or horizon",
        )?;
        require(
            number(&r["wall_s"], "wall")? <= plan::WALL_S as f64
                && number(&r["peak_rss_bytes"], "VmHWM")? <= plan::BYTES as f64
                && number(&r["peak_rss_bytes"], "VmHWM")? > 0.,
            "solver process budget",
        )?;
        let spec = r["run_spec"].as_str().ok_or("run_spec")?;
        let tokens: Vec<&str> = spec.split(';').collect();
        let mm = format!(
            "mm={}",
            self.mm_value["identity"].as_str().ok_or("mm identity")?
        );
        require(
            tokens.first() == Some(&"kinematic-wave")
                && [
                    "w=5",
                    "admission=whole",
                    "replica=1",
                    "freight=consolidated",
                    "capacity_kg=2000",
                    "max_stops=20",
                    "holes=event",
                    "source=event",
                    "merge=fair",
                    "admit=offer",
                    "wait_clock=offer",
                    "transfers=live",
                    &mm,
                ]
                .iter()
                .all(|token| tokens.contains(token)),
            "candidate law, source/transfer clock or multimodal input differs",
        )?;
        require(
            r["model_identity"].as_str().is_some(),
            "missing model identity",
        )?;
        if restart && r["mode"] == "--save" {
            return Ok(());
        }
        require(
            r["road_law"] == "kinematic-wave-holes-finite-response"
                && r["admission"] == "whole-footprint"
                && r["replica_scale"] == 1
                && r["multimodal"]["input_identity"] == self.mm_value["identity"],
            "physical model binding",
        )?;
        let offered = array(&r["vehicles"]["offered"], 3, "vehicles offered")?;
        let complete = array(&r["vehicles"]["completed"], 3, "vehicles completed")?;
        require(
            offered.iter().zip(&complete).all(|(a, b)| a >= b),
            "negative vehicle remainder",
        )?;
        let outstanding = offered.iter().sum::<f64>() - complete.iter().sum::<f64>();
        let road = number(&r["vehicles"]["on_road"], "on road")?
            + number(&r["vehicles"]["pending_entry"], "pending entry")?;
        // A bus road exit in the final pass can await stop dispatch at the horizon.
        // The native road ledger counts physical exits; vehicle completion is a visible event.
        require(road <= outstanding + 1e-8, "vehicle ledger")?;
        let totals = array(&r["road_totals"], 7, "road totals")?;
        require(
            (totals[0] - totals[1] - road).abs() <= 1e-8,
            "road mass ledger",
        )?;
        require(
            number(&r["cargo_kg"]["delivered"], "cargo delivered")?
                <= number(&r["cargo_kg"]["requested"], "cargo requested")? + 1e-7,
            "cargo ledger",
        )?;
        let audit = r["offer_entry_audit"]["rows"]
            .as_array()
            .ok_or("offer audit")?;
        require(
            audit.len() == 3
                && audit.iter().all(|a| {
                    a["entries_before_offer"].as_f64() == Some(0.)
                        && a["releases_after_offer"].as_f64() == Some(0.)
                }),
            "offer causality",
        )?;
        let times = if end == 86400 && !restart {
            vec![28800., 43200., 86400.]
        } else {
            vec![end as f64]
        };
        let d = r["state_digests"].as_array().ok_or("state_digests")?;
        require(
            d.len() == times.len()
                && d.iter()
                    .zip(times)
                    .all(|(x, t)| x["time_s"].as_f64() == Some(t) && digest_ok(&x["sha256"])),
            "missing/reordered checkpoint observations",
        )
    }
    pub(crate) fn check_access(&self, a: &Value, r: &Value) -> Result<()> {
        require(
            a["binding"]["manifest_static_identity"] == self.manifest_value["static"]["identity"]
                && a["binding"]["city_identity"]
                    == self.manifest_value["calendar"]["city_identity"]
                && a["binding"]["run_spec"] == r["run_spec"]
                && a["binding"]["model_identity"] == r["model_identity"]
                && number(&a["binding"]["end_s"], "access end")? == 86400.,
            "access receipt binding",
        )?;
        let z = &r["integerization"];
        let requested = count(&a["full"]["totals"]["requested"], "requested")?;
        let integer = [
            "car_persons_integer",
            "internal_persons_integer",
            "unsupported_persons_integer",
            "bus_persons_integer",
        ]
        .iter()
        .try_fold(0u64, |acc, key| Ok::<_, String>(acc + count(&z[key], key)?))?;
        require(integer == requested, "integerized demand mismatch")?;
        let target = self.manifest_value["calendar"]["targets"]
            .as_array()
            .ok_or("calendar target")?
            .iter()
            .try_fold(0., |acc, x| {
                Ok::<_, String>(acc + number(&x[3], "target mass")?)
            })?;
        let fluid = [
            "car_person_mass_fluid",
            "internal_person_mass_fluid",
            "unsupported_person_mass_fluid",
        ]
        .iter()
        .try_fold(0., |acc, key| Ok::<_, String>(acc + number(&z[key], key)?))?;
        require(
            (target - fluid).abs() < 1e-5
                && (target - number(&r["calendar_totals_fluid"][0], "fluid calendar")? / 2.).abs()
                    < 1e-5,
            "fluid demand ledger",
        )
    }
}

pub fn equal_inputs(a: &Prepared, b: &Prepared) -> Result<()> {
    let mut a_man = a.manifest_value.clone();
    let mut b_man = b.manifest_value.clone();
    for m in [&mut a_man, &mut b_man] {
        let static_fields = m["static"].as_object_mut().ok_or("manifest static")?;
        static_fields.remove("step_s");
        static_fields.remove("identity");
    }
    require(
        a_man == b_man,
        "refinement manifest changed beyond step and static identity",
    )?;
    let mut a_mm = a.mm_value.clone();
    let mut b_mm = b.mm_value.clone();
    for m in [&mut a_mm, &mut b_mm] {
        let fields = m.as_object_mut().ok_or("mm")?;
        fields.remove("identity");
        fields.remove("manifest_static_identity");
    }
    require(
        a_mm == b_mm,
        "refinement multimodal service or geometry changed",
    )
}

fn physical_equal(a: &Value, b: &Value) -> Result<()> {
    for key in [
        "model_identity",
        "run_spec",
        "persons",
        "vehicles",
        "cargo_kg",
        "freight",
        "product",
        "multimodal",
        "road_ledger_by_class",
        "road_totals",
        "offer_entry_audit",
        "car_travel_time_s",
    ] {
        require(
            !a[key].is_null() && a[key] == b[key],
            &format!("physical replay differs: {key}"),
        )?;
    }
    Ok(())
}
fn hourly(r: &Value, hours: usize) -> Result<Vec<f64>> {
    let rows = r["hourly"].as_array().ok_or("missing hourly bins")?;
    require(
        rows.len() == hours,
        "complete hourly bins required for refinement window",
    )?;
    let mut total = 0.;
    rows.iter()
        .enumerate()
        .map(|(i, x)| {
            require(
                x["hour"].as_u64() == Some(i as u64),
                "missing/duplicate/out-of-order hourly bin",
            )?;
            total += number(&x["sinks"], "hourly sinks")?;
            Ok(total)
        })
        .collect()
}
pub fn refinement(coarse: &Value, fine: &Value, demand: f64, hours: usize) -> Result<Value> {
    require(
        demand > 0. && demand.is_finite(),
        "positive full-day demand required",
    )?;
    let mut metrics = serde_json::Map::new();
    let mut pass = true;
    for key in [
        "outward_release_to_completion",
        "return_release_to_completion",
        "road_offer_to_exit",
    ] {
        let x = &coarse["car_travel_time_s"][key];
        let y = &fine["car_travel_time_s"][key];
        let nx = count(&x["count"], key)?;
        let ny = count(&y["count"], key)?;
        let result = if nx == 0 && ny == 0 && key != "outward_release_to_completion" {
            json!({"status":"NA_NO_COMPLETION_IN_BOTH","passed":true,"counts":[nx,ny]})
        } else if nx == 0 || ny == 0 {
            json!({"status":"UNDEFINED_REQUIRED_MEAN","passed":false,"counts":[nx,ny]})
        } else {
            let a = number(&x["mean"], key)?;
            let b = number(&y["mean"], key)?;
            let d = (a - b).abs();
            let tol = (0.02 * b).max(1.);
            json!({"means_s":[a,b],"counts":[nx,ny],"difference_s":d,"tolerance_s":tol,"passed":d<=tol})
        };
        pass &= result["passed"] == true;
        metrics.insert(key.into(), result);
    }
    require(hours > 0 && hours <= 24, "invalid refinement window")?;
    let x = hourly(coarse, hours)?;
    let y = hourly(fine, hours)?;
    let error = x
        .iter()
        .zip(&y)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f64::max)
        / demand;
    pass &= error <= 0.02;
    Ok(
        json!({"passed":pass,"means":metrics,"curve":{"cumulative_sinks":[x,y],"denominator_full_day_vehicles":demand,
        "max_absolute_fraction":error,"tolerance":0.02,"passed":error<=0.02}}),
    )
}

fn run_case(h: &Harness, case: &str, dir: &Path, horizon: u64) -> Result<Value> {
    let dt5 = h.prepare(case, 5., &dir.join("dt5"))?;
    let dt10 = h.prepare(case, 10., &dir.join("dt10"))?;
    let dt2_5 = h.prepare(case, 2.5, &dir.join("dt2_5"))?;
    run_prepared_case(h, case, dir, horizon, dt5, dt10, dt2_5)
}

fn regrid_values(source: &Prepared, dt: f64) -> Result<(Value, Value)> {
    require([10., 5., 2.5].contains(&dt), "unsupported acceptance grid")?;
    let mut m = source.manifest_value.clone();
    let mut mm = source.mm_value.clone();
    m["static"]["step_s"] = json!(dt);
    let static_id = reseal(&mut m["static"], "identity")?;
    mm["manifest_static_identity"] = json!(static_id);
    reseal(&mut mm, "identity")?;
    Ok((m, mm))
}
fn prepare_supplied(source: &Prepared, dt: f64, dir: &Path) -> Result<Prepared> {
    source.unchanged()?;
    fs::create_dir(dir).map_err(|e| e.to_string())?;
    let manifest = dir.join("manifest.json");
    let sidecar = dir.join("mm.json");
    let (m, mm) = if dt == source.dt {
        fs::copy(&source.manifest, &manifest).map_err(|e| e.to_string())?;
        fs::copy(&source.mm, &sidecar).map_err(|e| e.to_string())?;
        (source.manifest_value.clone(), source.mm_value.clone())
    } else {
        let (m, mm) = regrid_values(source, dt)?;
        write(&manifest, &m)?;
        write(&sidecar, &mm)?;
        (m, mm)
    };
    source.unchanged()?;
    Ok(Prepared {
        dt,
        manifest_sha: file_sha(&manifest)?,
        mm_sha: file_sha(&sidecar)?,
        manifest,
        mm: sidecar,
        manifest_value: m,
        mm_value: mm,
    })
}
pub(crate) fn run_supplied_case(
    h: &Harness,
    case: &str,
    dir: &Path,
    horizon: u64,
    source: &Prepared,
) -> Result<Value> {
    let dt5 = prepare_supplied(source, 5., &dir.join("dt5"))?;
    let dt10 = prepare_supplied(source, 10., &dir.join("dt10"))?;
    let dt2_5 = prepare_supplied(source, 2.5, &dir.join("dt2_5"))?;
    let mut result = run_prepared_case(h, case, dir, horizon, dt5, dt10, dt2_5)?;
    source.unchanged()?;
    result["input_kind"] = json!("supplied_q03_candidate");
    result["source_manifest_sha256"] = json!(source.manifest_sha);
    result["source_mm_sha256"] = json!(source.mm_sha);
    Ok(result)
}
fn run_prepared_case(
    h: &Harness,
    case: &str,
    dir: &Path,
    horizon: u64,
    dt5: Prepared,
    dt10: Prepared,
    dt2_5: Prepared,
) -> Result<Value> {
    equal_inputs(&dt5, &dt10)?;
    equal_inputs(&dt5, &dt2_5)?;
    let mut full: Vec<Option<Value>> = Vec::new();
    let mut full_runs = Vec::new();
    for i in 0..3 {
        let p = dir.join(format!("full_{i}"));
        let run = h.day(&dt5, &p, 86400, true);
        let result = (|| -> Result<Value> {
            let r = run.as_ref().map_err(Clone::clone)?;
            if i > 0 {
                let baseline = full[0].as_ref().ok_or("baseline day failed")?;
                physical_equal(baseline, r)?;
                require(
                    baseline["state_digests"] == r["state_digests"]
                        && file_sha(&dir.join("full_0/access_0.json"))?
                            == file_sha(&p.join("access_0.json"))?,
                    "full day replay differs",
                )?;
            }
            Ok(
                json!({"repeat":i,"passed":true,"time_s":86400,"wall_s":r["wall_s"],
                "peak_rss_bytes":r["peak_rss_bytes"],"day_sha256":file_sha(&p.join("day.json"))?,
                "access_sha256":file_sha(&p.join("access_0.json"))?,
                "state_hashes":r["state_digests"].as_array().unwrap().iter().map(|x|x["sha256"].clone()).collect::<Vec<_>>()}),
            )
        })();
        full_runs
            .push(result.unwrap_or_else(|error| json!({"repeat":i,"passed":false,"error":error})));
        full.push(run.ok());
    }
    let audit = (|| -> Result<Value> {
        let audit_path = dir.join("access_audit.json");
        h.launch(
            BINS[3],
            &[path(dir)?, path(&audit_path)?, "1".into(), "auto".into()],
            &dir.join("access_audit"),
            None,
        )?;
        let audit = read_json(&audit_path)?;
        require(
            audit["records"] == 3 && audit["violations"] == 0,
            "native access ledger audit",
        )?;
        Ok(json!({"passed":true,"records":3,"violations":0,"sha256":file_sha(&audit_path)?}))
    })()
    .unwrap_or_else(|error| json!({"passed":false,"error":error}));
    // Execute all three grids before deciding the numerical predicate.
    let r10 = h.day(&dt10, &dir.join("refine_10"), horizon, false);
    let r5 = h.day(&dt5, &dir.join("refine_5"), horizon, false);
    let r2 = h.day(&dt2_5, &dir.join("refine_2_5"), horizon, false);
    let refinement_report = (|| -> Result<Value> {
        let r10 = r10?;
        let r5 = r5?;
        let r2 = r2?;
        let baseline = full[0].as_ref().ok_or("baseline day failed")?;
        require(
            r10["integerization"] == r5["integerization"]
                && r5["integerization"] == r2["integerization"],
            "refinement changed demand integerization",
        )?;
        require(
            r5["state_digests"][0]["sha256"] == baseline["state_digests"]
                .as_array().unwrap().iter().find(|d|d["time_s"].as_f64()==Some(horizon as f64))
                .ok_or("full-day refinement checkpoint absent")?["sha256"],
            "dt5 prefix not equal to full run checkpoint",
        )?;
        let demand = array(
            &baseline["vehicles"]["offered"],
            3,
            "full day vehicle demand",
        )?
        .iter()
        .sum();
        let refinements = [
            refinement(&r10, &r5, demand, (horizon/3600) as usize)?,
            refinement(&r5, &r2, demand, (horizon/3600) as usize)?,
        ];
        Ok(json!({"passed":refinements.iter().all(|r|r["passed"]==true),"pairs":refinements,"horizon_s":horizon}))
    })()
    .unwrap_or_else(|error| json!({"passed":false,"error":error}));
    write(&dir.join("refinement.json"), &refinement_report)?;
    let restart=(||->Result<Value>{
    let baseline=full[0].as_ref().ok_or("baseline day failed")?;
    let chk = dir.join("state.qim");
    let save_path = dir.join("save.json");
    let resume_path = dir.join("resume.json");
    h.launch(
        BINS[2],
        &[
            "--save".into(),
            path(&dt5.manifest)?,
            "28800".into(),
            dt5.spec()?,
            path(&chk)?,
            path(&save_path)?,
        ],
        &dir.join("save"),
        None,
    )?;
    let save = read_json(&save_path)?;
    dt5.check_receipt(&save, &h.hashes[BINS[2]], 28800, true)?;
    let checkpoint_sha = file_sha(&chk)?;
    require(
        save["sha256"] == checkpoint_sha && baseline["state_digests"][0]["sha256"] == checkpoint_sha,
        "save checkpoint identity",
    )?;
    h.launch(
        BINS[2],
        &[
            "--resume".into(),
            path(&dt5.manifest)?,
            path(&chk)?,
            "86400".into(),
            dt5.spec()?,
            path(&resume_path)?,
        ],
        &dir.join("resume"),
        None,
    )?;
    let resume = read_json(&resume_path)?;
    dt5.check_receipt(&resume, &h.hashes[BINS[2]], 86400, true)?;
    physical_equal(baseline, &resume)?;
    require(
        resume["resumed_state_sha256"] == checkpoint_sha
            && resume["resumed_from_s"].as_f64() == Some(28800.)
            && resume["state_digests"][0]["sha256"] == baseline["state_digests"][2]["sha256"],
        "fresh process restart equivalence",
    )?;
    Ok(json!({"passed":true,"checkpoint_s":28800,"end_s":86400,"checkpoint_sha256":checkpoint_sha,
        "save_receipt_sha256":file_sha(&save_path)?,"resume_receipt_sha256":file_sha(&resume_path)?,"final_state_sha256":resume["state_digests"][0]["sha256"]}))
    })().unwrap_or_else(|error|json!({"passed":false,"error":error}));
    dt5.unchanged()?;
    dt10.unchanged()?;
    dt2_5.unchanged()?;
    let pass = full_runs.iter().all(|r| r["passed"] == true)
        && audit["passed"] == true
        && refinement_report["passed"] == true
        && restart["passed"] == true;
    Ok(
        json!({"case":case,"status":if pass{"VERIFIED_SCOPED"}else{"FAILED"},"full_runs":full_runs,
        "access_audit":audit,"refinement":refinement_report,"restart":restart,
        "inputs":{"manifest_dt5_sha256":dt5.manifest_sha,"mm_dt5_sha256":dt5.mm_sha,
        "manifest_dt10_sha256":dt10.manifest_sha,"mm_dt10_sha256":dt10.mm_sha,
        "manifest_dt2_5_sha256":dt2_5.manifest_sha,"mm_dt2_5_sha256":dt2_5.mm_sha}}),
    )
}

/// Run all cases or a scoped case. A named case result never claims aggregate acceptance.
pub fn command(bins: &Path, args: &[String]) -> Result<Value> {
    let mut options = BTreeMap::new();
    for slice in args.chunks(2) {
        require(
            slice.len() == 2
                && ["--root", "--out", "--case", "--manifest", "--mm"].contains(&slice[0].as_str())
                && options
                    .insert(slice[0].as_str(), slice[1].as_str())
                    .is_none(),
            "usage: metroflow qim-acceptance --root REPO --out NEW_DIR [--case CASE [--manifest FILE --mm FILE]]",
        )?;
    }
    let root = Path::new(options.get("--root").copied().unwrap_or("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let active_plan = plan::validate(&root)?;
    let bins = bins.canonicalize().map_err(|e| e.to_string())?;
    let selection = options.get("--case").copied().unwrap_or("all");
    require(
        selection == "all" || plan::CASES.contains(&selection),
        "unknown acceptance case",
    )?;
    require(
        options.contains_key("--manifest") == options.contains_key("--mm"),
        "supplied manifest and mm must be provided together",
    )?;
    require(
        !options.contains_key("--manifest") || selection != "all",
        "supplied input requires one named case",
    )?;
    let supplied = options
        .get("--manifest")
        .map(|m| Prepared::supplied(Path::new(m), Path::new(options["--mm"]), selection))
        .transpose()?;
    let h = Harness::new(root, bins)?;
    let out = Path::new(options.get("--out").copied().ok_or("missing --out")?);
    fs::create_dir(out).map_err(|e| format!("new acceptance directory required: {e}"))?;
    let out = out.canonicalize().map_err(|e| e.to_string())?;
    let mut results = Vec::new();
    for case in plan::CASES
        .iter()
        .filter(|&&c| selection == "all" || selection == c)
    {
        let dir = out.join(case);
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        eprintln!("QIM acceptance case {case}");
        let horizon = plan::refinement_horizon(active_plan["version"].as_str().unwrap(), case);
        let run = if let Some(source) = &supplied {
            run_supplied_case(&h, case, &dir, horizon, source)
        } else {
            run_case(&h, case, &dir, horizon)
        };
        let result =
            run.unwrap_or_else(|error| json!({"case":case,"status":"FAILED","error":error}));
        write(&dir.join("case_receipt.json"), &result)?;
        results.push(result);
    }
    let unchanged = h.unchanged().is_ok();
    let pass = unchanged && results.iter().all(|r| r["status"] == "VERIFIED_SCOPED");
    let report = json!({"schema":"metroflow_qim_acceptance_v1","scope":selection,"matrix_sha256":plan::MATRIX_SHA,"contract_revision":active_plan["version"],
        "plan_sha256":file_sha(&h.root.join(plan::AUTHORITY))?,"candidate_spec":plan::CANDIDATE_SPEC,
        "executables":h.hashes,"input_identity_unchanged":unchanged,"cases":results,
        "status":if pass {"VERIFIED_SCOPED"}else{"FAILED"},"release_accepted":false,"original_exact_credit":0});
    let mut report = report;
    if let Some(source) = &supplied {
        report["input_kind"] = json!("supplied_q03_candidate");
        report["supplied_inputs"] = json!({
            "manifest_sha256":source.manifest_sha, "mm_sha256":source.mm_sha,
            "city_identity":source.manifest_value["calendar"]["city_identity"],
            "schedule_identity":source.manifest_value["calendar"]["schedule_identity"],
            "static_identity":source.manifest_value["static"]["identity"],
            "mm_identity":source.mm_value["identity"]});
    }
    write(&out.join("acceptance.json"), &report)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run_with_mean(mean: f64) -> Value {
        json!({"car_travel_time_s":{"outward_release_to_completion":{"count":20,"mean":mean},
            "return_release_to_completion":{"count":0},"road_offer_to_exit":{"count":20,"mean":mean}},
            "hourly":(0..8).map(|hour|json!({"hour":hour,"sinks":hour})).collect::<Vec<_>>()})
    }
    #[test]
    fn refinement_validates_means_and_every_bin() {
        let a = run_with_mean(110.);
        let b = run_with_mean(100.);
        assert_eq!(refinement(&a, &b, 1000., 8).unwrap()["passed"], false);
        let a = run_with_mean(101.);
        assert_eq!(refinement(&a, &b, 1000., 8).unwrap()["passed"], true);
        let mut a = a;
        a["hourly"][1]["hour"] = json!(2);
        assert!(refinement(&a, &b, 1000., 8).is_err());
    }

    fn sealed_fixture() -> (Value, Value) {
        let city = "a".repeat(64);
        let mut m = json!({"schema":"metroflow_native_declaration_v1","byte_budget":1024,
            "calendar":{"city_identity":city,"schedule_identity":"","config":[100000.,0.2],
                "profiles":[[[0.,3600.,1.]]],"targets":[[0,0,0,60000.,40000.,false,[[0,40000.]]]],
                "modes":[[0,0,1.,1.,false]],"destination_choice":[]},
            "static":{"city_identity":city,"identity":"","schedule_identity":"","step_s":5.}});
        let schedule = reseal(&mut m["calendar"], "schedule_identity").unwrap();
        m["static"]["schedule_identity"] = json!(schedule);
        let static_id = reseal(&mut m["static"], "identity").unwrap();
        let mut mm = json!({"schema":"qim_multimodal_input_v1","case":"valley_weekday_s7",
            "city_identity":city,"manifest_static_identity":static_id,"identity":"",
            "service":{"id":"arterial-high","runs":2},"joint_choice":{"prior_day":"kept"}});
        reseal(&mut mm, "identity").unwrap();
        (m, mm)
    }
    #[test]
    fn supplied_inputs_reject_tamper_and_foreign_case_before_resealing() {
        let (m, mm) = sealed_fixture();
        assert!(validate_supplied_values(&m, &mm, "valley_weekday_s7").is_ok());
        let mut bad = m.clone();
        bad["calendar"]["config"][0] = json!(90000.);
        assert!(validate_supplied_values(&bad, &mm, "valley_weekday_s7").is_err());
        let mut wrong = mm.clone();
        wrong["case"] = json!("river_weekday_s17");
        reseal(&mut wrong, "identity").unwrap();
        assert!(validate_supplied_values(&m, &wrong, "valley_weekday_s7").is_err());
        let mut wrong = mm;
        wrong["manifest_static_identity"] = json!("b".repeat(64));
        reseal(&mut wrong, "identity").unwrap();
        assert!(validate_supplied_values(&m, &wrong, "valley_weekday_s7").is_err());
    }
    #[test]
    fn supplied_regridding_preserves_calendar_policy_and_dt5_bytes() {
        let (m, mm) = sealed_fixture();
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("q03-supplied-{}-{nonce}", std::process::id()));
        fs::create_dir(&root).unwrap();
        write(&root.join("manifest.json"), &m).unwrap();
        write(&root.join("mm.json"), &mm).unwrap();
        let source = Prepared::supplied(
            &root.join("manifest.json"),
            &root.join("mm.json"),
            "valley_weekday_s7",
        )
        .unwrap();
        let dt5 = prepare_supplied(&source, 5., &root.join("dt5")).unwrap();
        assert_eq!(source.manifest_sha, dt5.manifest_sha);
        assert_eq!(source.mm_sha, dt5.mm_sha);
        for (name, dt) in [("dt10", 10.), ("dt2_5", 2.5)] {
            let grid = prepare_supplied(&source, dt, &root.join(name)).unwrap();
            equal_inputs(&dt5, &grid).unwrap();
            validate_supplied_values(&grid.manifest_value, &grid.mm_value, "valley_weekday_s7")
                .unwrap();
            assert_eq!(grid.manifest_value["calendar"], m["calendar"]);
            assert_eq!(grid.mm_value["joint_choice"], mm["joint_choice"]);
            assert_eq!(grid.manifest_value["static"]["step_s"], json!(dt));
        }
        fs::write(&source.manifest, b"changed").unwrap();
        assert!(source.unchanged().is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
