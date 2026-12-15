//! Restartable 12 km leave-one-town-out experiment. Each indexed job owns a
//! separate directory. Never infer scientific success from process exit alone.
use _metroflow_rust::fabric_eval::family_of;
use rayon::prelude::*;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
};
type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
const FAMILIES: &[&str] = &["compact", "finegrain", "estates", "gridiron", "mixed"];
const SIZE: u64 = 12000;
fn read(p: &Path) -> Res<Value> {
    Ok(serde_json::from_slice(&fs::read(p)?)?)
}
fn digest(p: &Path) -> Res<String> {
    let mut state = Sha256::new();
    io::copy(&mut File::open(p)?, &mut state)?;
    Ok(format!("{:x}", state.finalize()))
}
fn as_str(p: &Path) -> Res<String> {
    Ok(p.to_str().ok_or("require UTF-8 paths")?.to_owned())
}
fn aside(p: &Path) -> Res<()> {
    let stem = as_str(p)?;
    for n in 0..=u32::MAX {
        let mut dest = format!("{stem}.orphan");
        if n != 0 {
            dest.push_str(&n.to_string())
        }
        if !Path::new(&dest).try_exists()? {
            fs::rename(p, dest)?;
            return Ok(());
        }
    }
    Err("orphan name space exhausted".into())
}
fn fail(step: &str, seed: Option<u64>, rc: Option<i32>, why: String) -> Value {
    let mut msg = json!({"step":step,"returncode":rc,"log_tail":[why]});
    if let Some(s) = seed {
        msg["seed"] = json!(s);
    }
    msg
}
fn unique<T: Ord>(x: &[T]) -> bool {
    !x.is_empty() && x.iter().collect::<BTreeSet<_>>().len() == x.len()
}
#[derive(Clone)]
struct Job {
    src: PathBuf,
    work: PathBuf,
    family: String,
    held: String,
    seeds: Vec<u64>,
    terrain: String,
    population: u64,
    binary: PathBuf,
}
#[derive(Default, Debug, PartialEq)]
struct Outcome {
    made: Vec<Value>,
    table_sha: Option<String>,
    ids: Map<String, Value>,
    failures: Vec<Value>,
}
impl Job {
    fn check(&self) -> Res<()> {
        if !unique(&self.seeds) {
            return Err("provide distinct seeds".into());
        }
        if self.held.contains(['/', '\\', '\0'])
            || family_of(&self.held) != Some(self.family.as_str())
        {
            return Err("invalid held-out town or family".into());
        }
        Ok(())
    }
}
fn city_id(city: &Path, rec: &Path, job: &Job, seed: u64, sha: &str) -> Res<String> {
    let r = read(rec)?;
    if r["style"] != format!("fabric-{}", job.family)
        || r["terrain"] != job.terrain
        || r["size_m"].as_f64() != Some(SIZE as f64)
        || r["seed"] != seed
        || r["population"] != job.population
        || r["calibration"]["sha256"] != sha
    {
        return Err("receipt style, terrain, size, seed, population or table hash mismatch".into());
    }
    // Skip geometry, road and parcel values instead of allocating an entire city DOM.
    #[derive(serde::Deserialize)]
    struct Header {
        identity: String,
    }
    let Header { identity: id } = serde_json::from_slice(&fs::read(city)?)?;
    if id.is_empty() {
        return Err("missing city identity".into());
    }
    if r["identity"] != id {
        return Err("different city in receipt".into());
    }
    Ok(id)
}
fn measure(p: &Path, id: &str) -> Res<Value> {
    let mut v = read(p)?;
    if v["identity"] != id || !v["town"].is_object() {
        return Err("measurement city mismatch or missing town".into());
    }
    Ok(v["town"].take())
}
fn fold(job: &Job, launch: &mut impl FnMut(&str, &[String], &Path) -> Res<i32>) -> Res<Outcome> {
    job.check()?;
    let mut out = Outcome::default();
    let dir = job.work.join(&job.held);
    fs::create_dir_all(&dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(".lock"))?;
    lock.try_lock()
        .map_err(|e| format!("unable to lock town {}: {e}", job.held))?;
    let log = dir.join("log.txt");
    let cal = dir.join("calibration.json");
    let fresh = !cal.try_exists()?;
    if fresh {
        let rc = launch(
            "calibrate",
            &[
                as_str(&job.src)?,
                as_str(&cal)?,
                "--exclude".into(),
                job.held.clone(),
            ],
            &log,
        )?;
        if rc != 0 {
            if cal.try_exists()? {
                aside(&cal)?;
            }
            out.failures
                .push(fail("calibrate", None, Some(rc), "check log.txt".into()));
            return Ok(out);
        }
    }
    match read(&cal) {
        Ok(c) if c["excluded"] == json!([job.held]) => (),
        _ => {
            out.failures.push(fail(
                if fresh { "calibrate" } else { "reuse" },
                None,
                None,
                "missing or mismatched held-out calibration".into(),
            ));
            return Ok(out);
        }
    }
    let sha = digest(&cal)?;
    out.table_sha = Some(sha.clone());
    for &s in &job.seeds {
        let city = dir.join(format!("city_{s}.json"));
        let rec = dir.join(format!("receipt_{s}.json"));
        let fab = dir.join(format!("fab_{s}.json"));
        let fresh = !city.try_exists()?;
        if fresh {
            for path in [&rec, &fab] {
                if path.try_exists()? {
                    aside(path)?;
                }
            }
            let rc = launch(
                "generate",
                &[
                    as_str(&cal)?,
                    format!("fabric-{}", job.family),
                    job.terrain.clone(),
                    SIZE.to_string(),
                    s.to_string(),
                    job.population.to_string(),
                    as_str(&city)?,
                    as_str(&rec)?,
                ],
                &log,
            )?;
            if rc != 0 {
                for path in [&city, &rec] {
                    if path.try_exists()? {
                        aside(path)?;
                    }
                }
                out.failures
                    .push(fail("generate", Some(s), Some(rc), "check log.txt".into()));
                continue;
            }
        }
        // Check the fresh receipt too, before publishing or accepting a measurement.
        let id = match city_id(&city, &rec, job, s, &sha) {
            Ok(id) => id,
            Err(e) => {
                out.failures.push(fail(
                    if fresh { "generate" } else { "reuse" },
                    Some(s),
                    None,
                    e.to_string(),
                ));
                continue;
            }
        };
        let existing = if fab.try_exists()? {
            match measure(&fab, &id) {
                Ok(t) => Some(t),
                Err(_) => {
                    aside(&fab)?;
                    None
                }
            }
        } else {
            None
        };
        let town = if let Some(t) = existing {
            t
        } else {
            let part = dir.join(format!("fab_{s}.json.part"));
            if part.try_exists()? {
                aside(&part)?;
            }
            let rc = launch("measure", &[as_str(&city)?, as_str(&part)?], &log)?;
            match measure(&part, &id) {
                Ok(t) if rc == 0 => {
                    fs::rename(&part, &fab)?;
                    t
                }
                _ => {
                    out.failures.push(fail(
                        "measure",
                        Some(s),
                        Some(rc),
                        "missing or unrelated measurement, check log.txt".into(),
                    ));
                    continue;
                }
            }
        };
        out.ids.insert(s.to_string(), json!(id));
        out.made.push(town);
    }
    Ok(out)
}
fn schedule(
    jobs: &[Job],
    workers: usize,
    run: impl Fn(&Job) -> Res<Outcome> + Sync,
) -> Res<Vec<Outcome>> {
    if workers == 0 {
        return Err("jobs must be positive".into());
    }
    let keys: Vec<_> = jobs.iter().map(|j| &j.held).collect();
    if jobs.is_empty() || !unique(&keys) {
        return Err("no jobs or duplicate held-out town".into());
    }
    for j in jobs {
        j.check()?;
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers.min(jobs.len()))
        .build()?;
    let run = &run;
    Ok(pool.install(|| {
        jobs.par_iter()
            .map(|j| {
                run(j).unwrap_or_else(|e| Outcome {
                    failures: vec![fail("error", None, None, e.to_string())],
                    ..Default::default()
                })
            })
            .collect()
    }))
}
fn native_launch(morph: &Path, job: &Job, op: &str, args: &[String], log: &Path) -> Res<i32> {
    let (bin, command) = match op {
        "generate" => (job.binary.as_path(), "generate-with"),
        "measure" => (morph, "fabric-city"),
        "calibrate" => (morph, "fabric-calibrate"),
        _ => return Err("unknown operation".into()),
    };
    let f = OpenOptions::new().create(true).append(true).open(log)?;
    let status = Command::new(bin)
        .arg(command)
        .args(args)
        .env("RAYON_NUM_THREADS", "1")
        .stdout(f.try_clone()?)
        .stderr(f)
        .status()?;
    Ok(status.code().unwrap_or(-1))
}

// Only legacy fv.one callers use this newline-delimited subprocess bridge.
// The batch command launches its children directly, with no Python dependency.
fn bridge() -> Res<()> {
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    let (src, work, family, held, seeds, terrain, population, binary) =
        serde_json::from_str(&line)?;
    let job = Job {
        src,
        work,
        family,
        held,
        seeds,
        terrain,
        population,
        binary,
    };
    let out = fold(&job, &mut |op, args, log| {
        println!("{}", json!({"op":op,"args":args,"log":log}));
        io::stdout().flush()?;
        line.clear();
        io::stdin().read_line(&mut line)?;
        Ok(line.trim().parse::<i32>()?)
    })?;
    println!(
        "{}",
        json!({"result":[job.held,out.made,out.table_sha,out.ids,out.failures]})
    );
    Ok(())
}
fn fingerprints(path: &Path) -> Res<(Map<String, Value>, String)> {
    let mut paths = fs::read_dir(path)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    let mut towns = Map::new();
    let mut state = Sha256::new();
    for p in paths {
        if p.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let bytes = fs::read(&p)?;
        let mut v: Value = serde_json::from_slice(&bytes)?;
        if v["schema"] != "metroflow_street_fabric_v2" {
            continue;
        }
        let key = v["key"]
            .as_str()
            .ok_or("missing fingerprint key")?
            .to_owned();
        if family_of(&key).is_none() {
            continue;
        }
        if !v["town"].is_object() {
            return Err(format!("missing data for {key}").into());
        }
        if towns.insert(key.clone(), v["town"].take()).is_some() {
            return Err(format!("duplicate fingerprint key {key}").into());
        }
        state.update(
            p.file_name()
                .and_then(|n| n.to_str())
                .ok_or("non-UTF-8 source name")?
                .as_bytes(),
        );
        state.update(Sha256::digest(&bytes));
    }
    Ok((towns, format!("{:x}", state.finalize())))
}
fn git_state() -> Value {
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    json!({"revision":git(&["rev-parse","HEAD"]),"commit_time":git(&["log","-1","--format=%cI"]),
    "uncommitted_changes_to_tracked_files":git(&["status","--porcelain","--untracked-files=no"]).map(|s|!s.is_empty())})
}
pub(super) fn cli(args: Vec<String>) -> Res<()> {
    match args.first().map(String::as_str){
  Some("one") if args.len()==1=>return bridge(),
  Some("sha256") if args.len()==2=>{println!("{}",digest(Path::new(&args[1]))?);return Ok(())}
  Some("validate") if args.len()>=4 && args.len().is_multiple_of(2)=>(),
  _=>return Err("usage: validate FAB2_DIR WORK_DIR OUT_JSON [--seeds 11,12] [--terrain flat] [--population 100000] [--jobs 8] [--families a,b] [--bin GENERATOR] [--morph MORPH]".into())
 }
    let src = Path::new(&args[1]).canonicalize()?;
    let target = Path::new(&args[3]);
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    if parent.starts_with(&src) {
        return Err("refusing to write a report inside fingerprint data".into());
    }
    let exe = std::env::current_exe()?;
    let mut morph = exe.with_file_name("metroflow-morph-city");
    let mut generator = None;
    let (mut seeds, mut workers, mut terrain, mut population, mut families) = (
        vec![11_u64, 12],
        8_usize,
        "flat",
        100000_u64,
        FAMILIES.to_vec(),
    );
    let mut seen = BTreeSet::new();
    for a in args[4..].chunks_exact(2) {
        if !seen.insert(&a[0]) {
            return Err("duplicate option".into());
        }
        match a[0].as_str() {
            "--seeds" => seeds = a[1].split(',').map(str::parse).collect::<Result<_, _>>()?,
            "--jobs" => workers = a[1].parse()?,
            "--population" => population = a[1].parse()?,
            "--terrain" => terrain = &a[1],
            "--families" => families = a[1].split(',').collect(),
            "--morph" => morph = PathBuf::from(&a[1]),
            "--bin" => generator = Some(PathBuf::from(&a[1])),
            _ => return Err(format!("unknown option {}", a[0]).into()),
        }
    }
    if !unique(&families)
        || families.iter().any(|f| !FAMILIES.contains(f))
        || !unique(&seeds)
        || workers == 0
    {
        return Err("require distinct known families, distinct seeds and positive jobs".into());
    }
    let morph = morph.canonicalize()?;
    let binary = generator.unwrap_or_else(|| morph.clone()).canonicalize()?;
    let (towns, source_sha) = fingerprints(&src)?;
    let binary_sha = digest(&binary)?;
    let native = json!({"metroflow-morph-city":if morph==binary{binary_sha.clone()}else{digest(&morph)?},"metroflow-fabric-report":digest(&exe)?});
    // Workers and the subset of requested seeds/families do not change a city's inputs.
    let natural_key = serde_json::to_vec(&json!([
        "native-fold-v1",
        binary_sha,
        source_sha,
        native,
        terrain,
        population,
        SIZE
    ]))?;
    let full_key = format!("{:x}", Sha256::digest(natural_key));
    let key = &full_key[..16];
    let work = Path::new(&args[2]).join(key);
    let jobs: Vec<Job> = towns
        .keys()
        .filter_map(|k| {
            let family = family_of(k)?;
            families.contains(&family).then(|| Job {
                src: src.clone(),
                work: work.clone(),
                family: family.to_owned(),
                held: k.clone(),
                seeds: seeds.clone(),
                terrain: terrain.to_owned(),
                population,
                binary: binary.clone(),
            })
        })
        .collect();
    fs::create_dir_all(&work)?;
    if parent.starts_with(work.canonicalize()?) {
        return Err("refusing to overwrite cached input with a report".into());
    }
    // Lock at the town level so different families can share the same cache.
    let git = git_state();
    let batch = schedule(&jobs, workers, |j| {
        fold(j, &mut |op, args, log| {
            native_launch(&morph, j, op, args, log)
        })
    })?;
    let mut req = json!({"op":"report","families":families,"runs":{},"generated":{}});
    req["towns"] = Value::Object(towns);
    for (j, o) in jobs.iter().zip(batch) {
        req["runs"][&j.held] =
            json!({"table_sha256":o.table_sha,"identities":o.ids,"failures":o.failures});
        req["generated"][&j.held] = Value::Array(o.made);
    }
    let report = json!({"schema":"metroflow_fabric_validation_v1","seeds":seeds,"terrain":terrain,"population":population,
    "distance":"1-Wasserstein between quantile functions (of logarithms for positive scale quantities); absolute difference for scalars",
    "provenance":{"git":git,"binary":binary,"binary_sha256":binary_sha,"fingerprints_sha256":source_sha,"native_sha256":native,"cache_key":key,"cache_sha256":full_key},
    "note":"The generator design used these towns. Held-out ratios assess calibration only.",
    "families":super::native::evaluate(&req)?});
    let part = parent.join(format!(".fabric-report-{}.part", std::process::id()));
    let mut f = File::create_new(&part)?;
    f.write_all(&serde_json::to_vec_pretty(&report)?)?;
    f.sync_all()?;
    fs::rename(part, target)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn fixture(name: &str) -> (Tmp, Job) {
        let dir = std::env::temp_dir().join(format!("mf-fold-test-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let job = Job {
            src: dir.clone(),
            work: dir.clone(),
            family: "estates".into(),
            held: "gb_a".into(),
            seeds: vec![11],
            terrain: "flat".into(),
            population: 100000,
            binary: "no-executable".into(),
        };
        (Tmp(dir), job)
    }
    fn mock(op: &str, args: &[String], _: &Path) -> Res<i32> {
        match op {
            "calibrate" => fs::write(
                &args[1],
                json!({"excluded":[args.last().unwrap()]}).to_string(),
            )?,
            "generate" => {
                fs::write(&args[6], json!({"identity":"city"}).to_string())?;
                fs::write(&args[7],json!({"identity":"city","style":args[1],"terrain":args[2],"size_m":12000.,"seed":11,"population":100000,"calibration":{"sha256":digest(Path::new(&args[0]))?}}).to_string())?;
            }
            "measure" => fs::write(
                &args[1],
                json!({"identity":"city","town":{"blocks":{"n":10}}}).to_string(),
            )?,
            _ => panic!("bad command"),
        }
        Ok(0)
    }
    #[test]
    fn duplicate_seed_and_unsafe_key_are_rejected_before_work() {
        let (_tmp, mut j) = fixture("duplicates");
        j.seeds.push(11);
        assert!(j.check().is_err());
        j.seeds.pop();
        j.held = "gb_/../a".into();
        assert!(j.check().is_err());
    }
    #[test]
    fn reject_fresh_and_reused_mismatched_receipts() {
        let (_tmp, j) = fixture("receipt");
        let mut bad = |op: &str, args: &[String], log: &Path| -> Res<i32> {
            assert_ne!(op, "measure");
            mock(op, args, log)?;
            if op == "generate" {
                fs::write(&args[7], b"{}")?;
            }
            Ok(0)
        };
        let x = fold(&j, &mut bad).unwrap();
        assert!(x.made.is_empty());
        assert_eq!(x.failures[0]["step"], "generate");
        let y = fold(&j, &mut |_, _, _| panic!("must not reuse")).unwrap();
        assert!(y.made.is_empty());
        assert_eq!(y.failures[0]["step"], "reuse");
    }
    #[test]
    fn valid_reuse_and_orphan_preservation() {
        let (tmp, j) = fixture("preserve");
        let first = fold(&j, &mut mock).unwrap();
        assert!(first.failures.is_empty());
        assert_eq!(first.made.len(), 1);
        assert_eq!(
            fold(&j, &mut |_, _, _| panic!("expected reuse")).unwrap(),
            first
        );
        let d = tmp.0.join("gb_a");
        fs::write(d.join("fab_11.json"), b"bad").unwrap();
        assert_eq!(fold(&j, &mut mock).unwrap(), first);
        assert_eq!(fs::read(d.join("fab_11.json.orphan")).unwrap(), b"bad");
        fs::remove_file(d.join("city_11.json")).unwrap();
        assert_eq!(fold(&j, &mut mock).unwrap(), first);
        assert!(
            d.join("fab_11.json.orphan1").exists() && d.join("receipt_11.json.orphan").exists()
        );
        fs::write(d.join("calibration.json"), br#"{"excluded":["other"]}"#).unwrap();
        assert_eq!(fold(&j, &mut mock).unwrap().failures[0]["step"], "reuse");
    }
    #[test]
    fn parallel_job_order_and_isolated_failure() {
        let (_tmp, j) = fixture("parallel");
        let jobs: Vec<Job> = (0..8)
            .map(|k| Job {
                held: format!("gb_{k}"),
                ..j.clone()
            })
            .collect();
        let mut results = vec![];
        for workers in [1, 4] {
            let batch = schedule(&jobs, workers, |job| {
                if job.held == "gb_3" {
                    return Err("reported failure".into());
                }
                fold(job, &mut mock)
            })
            .unwrap();
            assert_eq!(batch.len(), 8);
            assert_eq!(batch[3].failures[0]["step"], "error");
            assert_eq!(batch.iter().filter(|x| x.made.len() == 1).count(), 7);
            results.push(batch);
        }
        assert_eq!(results[0], results[1]);
    }

    #[test]
    fn duplicate_sources_are_not_silently_overwritten() {
        let (tmp, _) = fixture("dupe-input");
        let bytes = br#"{"schema":"metroflow_street_fabric_v2","key":"gb_x","town":{}}"#;
        fs::write(tmp.0.join("a.json"), bytes).unwrap();
        assert_eq!(fingerprints(&tmp.0).unwrap().0.len(), 1);
        fs::write(tmp.0.join("b.json"), bytes).unwrap();
        assert!(fingerprints(&tmp.0)
            .unwrap_err()
            .to_string()
            .contains("duplicate"));
    }
    #[test]
    fn a_failed_child_cannot_publish_reusable_products() {
        let (tmp, j) = fixture("exit");
        for step in ["calibrate", "generate", "measure"] {
            let x = fold(&j, &mut |op, args, log| {
                mock(op, args, log)?;
                Ok(if op == step { 1 } else { 0 })
            })
            .unwrap();
            assert_eq!(x.failures[0]["step"], step);
            assert!(x.made.is_empty());
            let file = match step {
                "calibrate" => "calibration.json",
                "generate" => "city_11.json",
                _ => "fab_11.json",
            };
            assert!(!tmp.0.join("gb_a").join(file).exists());
        }
        assert_eq!(fold(&j, &mut mock).unwrap().made.len(), 1);
    }
}
