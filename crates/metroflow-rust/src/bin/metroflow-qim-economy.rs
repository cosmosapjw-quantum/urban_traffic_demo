//! Native, fail-closed run/measurement and exact report-comparison harness.
//! run PLAN.json: sequential bounded native children; compare engine|observer|strict L R OUT;
//! bytes L R OUT; cost PAIRS.json OUT. Execution metadata never enters scientific state.
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn read_json<T: serde::de::DeserializeOwned>(p: impl AsRef<Path>) -> Result<T> {
    Ok(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}
fn write_new(p: impl AsRef<Path>, v: &Value) -> Result<()> {
    let mut f = OpenOptions::new().write(true).create_new(true).open(p)?;
    serde_json::to_writer_pretty(&mut f, v)?;
    f.write_all(b"\n")?;
    f.sync_all()?;
    Ok(())
}
fn digest(p: impl AsRef<Path>) -> Result<String> {
    let mut f = File::open(p)?;
    let mut h = Sha256::new();
    let mut b = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut b)?;
        if n == 0 { break; }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pin { path: PathBuf, sha256: String }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    id: String,
    executable: PathBuf,
    executable_sha256: String,
    args: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    pins: Vec<Pin>,
    #[serde(default = "time_limit")]
    time_limit_s: u64,
    #[serde(default = "address_limit")]
    address_limit_bytes: u64,
}
fn time_limit() -> u64 { 7200 }
fn address_limit() -> u64 { 8 * 1024 * 1024 * 1024 }
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan { schema: String, source_revision: String, output_root: PathBuf, runs: Vec<Run> }

fn checked_pins(run: &Run) -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    for (path, expected) in std::iter::once((&run.executable, &run.executable_sha256))
        .chain(run.pins.iter().map(|p| (&p.path, &p.sha256))) {
        let got = digest(path)?;
        if &got != expected { return Err(format!("pin mismatch at {}", path.display()).into()); }
        rows.push(json!({"path":path,"sha256":got,"bytes":fs::metadata(path)?.len()}));
    }
    Ok(rows)
}
fn run_plan(path: &str) -> Result<()> {
    let plan: Plan = read_json(path)?;
    if plan.schema != "metroflow_qim_economy_plan_v1" { return Err("invalid plan schema".into()); }
    let mut ids = BTreeSet::new();
    for r in &plan.runs {
        if r.id.is_empty() || !r.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            || !ids.insert(&r.id) { return Err("invalid/duplicate run id".into()); }
        if !r.executable.is_absolute() || !plan.output_root.is_absolute()
            || r.time_limit_s == 0 || r.address_limit_bytes == 0 {
            return Err("absolute paths and positive execution limits required".into());
        }
        // A plan can select native worker counts and model observers, but cannot inject a loader.
        for key in r.env.keys() {
            if !(key.starts_with("METROFLOW_") || key == "RAYON_NUM_THREADS") {
                return Err(format!("unsupported child environment key {key}").into());
            }
        }
    }
    fs::create_dir_all(&plan.output_root)?;
    for run in &plan.runs {
        let pinned_before = checked_pins(run)?;
        let out = plan.output_root.join(&run.id);
        fs::create_dir(&out)?; // no overwrite or silent reuse of an old experiment
        let out_s = out.to_str().ok_or("non-UTF8 output path")?;
        let args: Vec<String> = run.args.iter().map(|s| s.replace("{out}", out_s)).collect();
        let mut env = BTreeMap::from([
            ("PATH".to_owned(), "/usr/bin:/bin".to_owned()),
            ("LC_ALL".to_owned(), "C".to_owned()),
            ("RAYON_NUM_THREADS".to_owned(), "1".to_owned()),
        ]);
        for (k, v) in &run.env { env.insert(k.clone(), v.replace("{out}", out_s)); }
        write_new(out.join("launch.json"), &json!({
            "schema":"metroflow_qim_economy_launch_v1","source_revision":plan.source_revision,
            "plan_sha256":digest(path)?,"id":run.id,"executable":run.executable,"args":args,
            "environment":env,"pins_before":pinned_before,
            "time_limit_s":run.time_limit_s,"address_space_limit_bytes":run.address_limit_bytes,
            "limit_scope":"child address space; not a total-process-tree RSS theorem",
            "launch_unix_s":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs_f64(),
            "host_loadavg":fs::read_to_string("/proc/loadavg").ok(),
            "available_parallelism":std::thread::available_parallelism().ok().map(|n|n.get())
        }))?;
        let stdout = OpenOptions::new().create_new(true).write(true).open(out.join("stdout.log"))?;
        let stderr = OpenOptions::new().create_new(true).write(true).open(out.join("stderr.log"))?;
        let start = Instant::now();
        let status = Command::new("/usr/bin/time")
            .args(["-f","metroflow_measure\t%e\t%U\t%S\t%M","-o"])
            .arg(out.join("time.txt"))
            .args(["/usr/bin/timeout","--signal=TERM","--kill-after=30s"])
            .arg(run.time_limit_s.to_string())
            .args(["/usr/bin/prlimit"])
            .arg(format!("--as={}",run.address_limit_bytes)).arg("--")
            .arg(&run.executable).args(&args)
            .env_clear().envs(&env)
            .stdin(Stdio::null()).stdout(Stdio::from(stdout)).stderr(Stdio::from(stderr))
            .status();
        let elapsed = start.elapsed().as_secs_f64();
        let time_text = fs::read_to_string(out.join("time.txt")).unwrap_or_default();
        let measurement = time_text.lines().find_map(|line| {
            let fields: Vec<_> = line.split('\t').collect();
            if fields.len() != 5 || fields[0] != "metroflow_measure" { return None; }
            let wall = fields[1].parse::<f64>().ok()?;
            let user = fields[2].parse::<f64>().ok()?;
            let system = fields[3].parse::<f64>().ok()?;
            let rss = fields[4].parse::<u64>().ok()?.checked_mul(1024)?;
            Some(json!({"wall_s":wall,"user_s":user,"system_s":system,"max_rss_bytes":rss}))
        });
        let after = checked_pins(run);
        let (code, spawn_error) = match status {
            Ok(s) => (s.code(), None),
            Err(e) => (None, Some(e.to_string())),
        };
        let pass = code == Some(0) && after.is_ok() && measurement.is_some();
        let receipt = json!({
            "schema":"metroflow_qim_economy_run_v1","id":run.id,"pass":pass,
            "exit_code":code,"spawn_error":spawn_error,"elapsed_monotonic_s":elapsed,
            "measurement":measurement,"pins_after":after.as_ref().ok(),
            "pin_error":after.err().map(|e|e.to_string()),
            "stdout_sha256":digest(out.join("stdout.log"))?,
            "stderr_sha256":digest(out.join("stderr.log"))?,
            "child_launch_sha256":digest(out.join("launch.json"))?,
            "python_runtime_dependency":"none"
        });
        write_new(out.join("run.json"), &receipt)?;
        println!("{}", serde_json::to_string(&json!({"id":run.id,"pass":pass,"exit_code":code,"elapsed_s":elapsed}))?);
        if !pass { return Err(format!("run {} did not complete successfully; receipt preserved", run.id).into()); }
    }
    Ok(())
}

fn excluded(profile: &str, p: &[String]) -> bool {
    if profile == "observer" { return p.len()==1 && p[0]=="native_work"; }
    if profile != "engine" { return false; }
    if p.len()==1 && matches!(p[0].as_str(),"wall_s"|"peak_rss_bytes"|"executable_sha256"|"preview_workspace"|"simulation_s") { return true; }
    if p.len()==2 && p[0]=="timing_s" && matches!(p[1].as_str(),
        "original_registry_build"|"qim_integerize"|"simulation"|"final_check_encode") { return true; }
    p.len()==3 && p[0]=="hourly" && p[1].parse::<usize>().is_ok() && p[2]=="wall_s"
}
fn short(v: Option<&Value>) -> Value {
    match v {
        None => json!({"missing":true}),
        Some(v) => {
            let s = v.to_string();
            if s.len() <= 256 { v.clone() } else {
                json!({"type":if v.is_array(){"array"}else if v.is_object(){"object"}else{"scalar"},"serialized_bytes":s.len()})
            }
        }
    }
}
#[derive(Default)]
struct Comparison { leaves:u64, differences:u64, examples:Vec<Value>, ignored:Vec<Value> }
impl Comparison {
    fn diff(&mut self, p: &[String], a: Option<&Value>, b: Option<&Value>) {
        self.differences += 1;
        if self.examples.len()<32 { self.examples.push(json!({"path":p,"left":short(a),"right":short(b)})); }
    }
    fn walk(&mut self, profile:&str, p:&mut Vec<String>, a:Option<&Value>, b:Option<&Value>) {
        if excluded(profile,p) {
            self.ignored.push(json!({"path":p,"left":short(a),"right":short(b)})); return;
        }
        let (a,b) = match (a,b) {
            (Some(a),Some(b)) => (a,b),
            (a,b) => {self.diff(p,a,b);return;}
        };
        match (a,b) {
            (Value::Object(a),Value::Object(b)) => {
                let keys:BTreeSet<&String> = a.keys().chain(b.keys()).collect();
                for k in keys { p.push(k.clone());self.walk(profile,p,a.get(k),b.get(k));p.pop(); }
            }
            (Value::Array(a),Value::Array(b)) => {
                if a.len()!=b.len() {self.diff(p,Some(&json!({"length":a.len()})),Some(&json!({"length":b.len()})));}
                for i in 0..a.len().max(b.len()) {
                    p.push(i.to_string());self.walk(profile,p,a.get(i),b.get(i));p.pop();
                }
            }
            (Value::Number(a),Value::Number(b)) => {
                self.leaves+=1;
                let equal = if a.is_f64() || b.is_f64() {
                    a.is_f64() && b.is_f64() && a.as_f64().unwrap().to_bits()==b.as_f64().unwrap().to_bits()
                } else {a==b};
                if !equal {self.diff(p,Some(&Value::Number(a.clone())),Some(&Value::Number(b.clone())));}
            }
            _ => {self.leaves+=1;if a!=b {self.diff(p,Some(a),Some(b));}}
        }
    }
}
fn compare(profile:&str,left:&str,right:&str,out:&str) -> Result<()> {
    if !matches!(profile,"engine"|"observer"|"strict") {return Err("unknown comparison profile".into());}
    let a:Value=read_json(left)?;let b:Value=read_json(right)?;
    let mut c=Comparison::default();c.walk(profile,&mut Vec::new(),Some(&a),Some(&b));
    let v=json!({"schema":"metroflow_qim_exact_compare_v1","profile":profile,
        "left":{"path":left,"sha256":digest(left)?},"right":{"path":right,"sha256":digest(right)?},
        "equal":c.differences==0,"compared_leaves":c.leaves,"difference_count":c.differences,
        "differences":c.examples,"execution_fields_excluded":c.ignored,
        "number_equality":"integer versus float preserved; float bits exact; no tolerance"});
    write_new(out,&v)?;
    println!("{}",json!({"equal":c.differences==0,"differences":c.differences,"leaves":c.leaves}));
    if c.differences>0 {return Err("scientific report mismatch".into());} Ok(())
}
fn compare_bytes(left:&str,right:&str,out:&str) -> Result<()> {
    let mut a=BufReader::new(File::open(left)?);let mut b=BufReader::new(File::open(right)?);
    let alen=fs::metadata(left)?.len();let blen=fs::metadata(right)?.len();
    let mut equal=alen==blen;let mut offset=0u64;let mut first=None;
    let mut ab=vec![0u8;1<<20];let mut bb=vec![0u8;1<<20];
    while offset<alen.min(blen) {
        let n=(alen.min(blen)-offset).min(ab.len() as u64) as usize;
        a.read_exact(&mut ab[..n])?;b.read_exact(&mut bb[..n])?;
        if ab[..n]!=bb[..n] && first.is_none() {
            first=ab[..n].iter().zip(&bb[..n]).position(|(a,b)|a!=b).map(|i|offset+i as u64);
            equal=false;
        }
        offset+=n as u64;
    }
    if alen!=blen && first.is_none(){first=Some(alen.min(blen));}
    write_new(out,&json!({"schema":"metroflow_qim_bytes_compare_v1","equal":equal,
        "left":{"path":left,"bytes":alen,"sha256":digest(left)?},
        "right":{"path":right,"bytes":blen,"sha256":digest(right)?},
        "first_difference_offset":first,"comparison":"streamed exact bytes and independent SHA256"}))?;
    println!("{}",json!({"byte_equal":equal,"bytes":alen}));
    if !equal {return Err("state bytes differ".into());}Ok(())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {label:String,control:PathBuf,candidate:PathBuf}
fn measured(p:&Path) -> Result<Value> {
    let r:Value=read_json(p.join("run.json"))?;
    if r["pass"]!=true {return Err(format!("unpassed run {}",p.display()).into());}
    let e:Value=read_json(p.join("report.json"))?;
    Ok(json!({"run_path":p,"run_receipt_sha256":digest(p.join("run.json"))?,
        "report_sha256":digest(p.join("report.json"))?,
        "external_wall_s":r["measurement"]["wall_s"],"internal_wall_s":e["wall_s"],
        "external_user_s":r["measurement"]["user_s"],"external_system_s":r["measurement"]["system_s"],
        "simulation_s":e["timing_s"]["simulation"],"max_rss_bytes":r["measurement"]["max_rss_bytes"],
        "preview_workspace":e["preview_workspace"]}))
}
fn median(v:&mut [f64])->f64 {v.sort_by(f64::total_cmp);let n=v.len();if n%2==1{v[n/2]}else{(v[n/2-1]+v[n/2])/2.0}}
fn cost(input:&str,out:&str)->Result<()> {
    let pairs:Vec<Pair>=read_json(input)?;
    if pairs.is_empty(){return Err("no cost pairs".into());}
    let mut rows=Vec::new();let mut ratios=Vec::new();let mut controls=Vec::new();let mut candidates=Vec::new();
    for p in pairs {
        let a=measured(&p.control)?;let b=measured(&p.candidate)?;
        let aw=a["simulation_s"].as_f64().ok_or("missing control simulation time")?;
        let bw=b["simulation_s"].as_f64().ok_or("missing candidate simulation time")?;
        if !(aw>0.0 && bw>0.0 && aw.is_finite() && bw.is_finite()){return Err("invalid times".into());}
        ratios.push(bw/aw);controls.push(aw);candidates.push(bw);
        rows.push(json!({"label":p.label,"control":a,"candidate":b,"candidate_over_control":bw/aw}));
    }
    let v=json!({"schema":"metroflow_qim_paired_cost_v1","pairs":rows,
        "median_control_simulation_s":median(&mut controls),
        "median_candidate_simulation_s":median(&mut candidates),
        "median_paired_candidate_over_control":median(&mut ratios),
        "scope":"descriptive matched-input same-binary continuation timings; no universal speedup claim"});
    write_new(out,&v)?;println!("{}",v);Ok(())
}
fn main()->Result<()> {
    let a:Vec<String>=std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("run") if a.len()==3=>run_plan(&a[2]),
        Some("compare") if a.len()==6=>compare(&a[2],&a[3],&a[4],&a[5]),
        Some("bytes") if a.len()==5=>compare_bytes(&a[2],&a[3],&a[4]),
        Some("cost") if a.len()==4=>cost(&a[2],&a[3]),
        _=>Err("usage: run PLAN | compare engine|observer|strict LEFT RIGHT OUT | bytes LEFT RIGHT OUT | cost PAIRS OUT".into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn c(profile:&str,a:Value,b:Value)->Comparison {
        let mut c=Comparison::default();c.walk(profile,&mut Vec::new(),Some(&a),Some(&b));c
    }
    #[test]
    fn economy_comparator_preserves_science_bits_and_types() {
        assert_eq!(c("strict",json!(1),json!(1.0)).differences,1);
        assert_eq!(c("strict",json!(0.0),json!(-0.0)).differences,1);
        assert_eq!(c("strict",json!([1,2]),json!([1,2])).differences,0);
        assert_eq!(c("engine",json!({"state":{"wall_s":1}}),json!({"state":{"wall_s":2}})).differences,1);
        assert_eq!(c("engine",json!({"road_totals":[1.0]}),json!({"road_totals":[f64::from_bits(1.0f64.to_bits()+1)]})).differences,1);
    }
    #[test]
    fn economy_exclusions_are_named_and_profile_specific() {
        let a=json!({"wall_s":1.0,"hourly":[{"wall_s":2.0,"sinks":3}],"state_digests":[{"sha256":"a"}]});
        let b=json!({"wall_s":4.0,"hourly":[{"wall_s":5.0,"sinks":3}],"state_digests":[{"sha256":"a"}],"preview_workspace":{"snapshots":5}});
        let r=c("engine",a.clone(),b.clone());assert_eq!(r.differences,0);assert_eq!(r.ignored.len(),3);
        assert!(c("strict",a,b).differences>0);
        assert_eq!(c("observer",json!({"totals":{"a":0}}),json!({"totals":{"a":0},"native_work":{"pairs":1}})).differences,0);
    }
}
