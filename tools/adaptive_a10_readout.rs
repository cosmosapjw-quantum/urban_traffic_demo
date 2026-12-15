// Render the completed, bounded native runs without rerunning the engine.
// rustc --edition=2021 -L dependency=target/debug/deps --extern serde_json=<rlib> tools/adaptive_a10_readout.rs
use serde_json::{json,Value};
use std::{env,fs,path::Path};

fn json_file(p:&Path)->Value { serde_json::from_slice(&fs::read(p).unwrap()).unwrap() }
fn main(){
    let input=env::args().nth(1).expect("run directory");
    let p=Path::new(&input);
    let plan=json_file(Path::new("docs/adaptive_routing/PLAN.proposed.json"));
    let suite=&plan["experiments"]["A10"];
    let mut cases=Vec::new();
    let mut status=std::collections::BTreeMap::new();
    let mut resumes=Vec::new();
    let mut pending=Vec::new();
    let mut max_wall=0.0_f64;
    let mut sum_wall=0.0_f64;
    let mut max_rss=0_u64;
    let mut invocations=0;
    for line in fs::read_to_string(p.join("exit.tsv")).unwrap().lines(){
        let (id,exit)=line.split_once('\t').unwrap();
        assert_eq!(exit,"0","failed process {id}");
        let row=fs::read_to_string(p.join(format!("{id}.time"))).unwrap();
        let f:Vec<_>=row.split_whitespace().collect();
        let wall=f[0].parse::<f64>().unwrap();
        let rss=f[3].parse::<u64>().unwrap()*1024;
        assert!(wall<=60. && rss<=8_589_934_592);
        assert!(status.insert(id.to_owned(),json!({"execution":"completed","exit_code":0,"scope":"bound_fixture","wall_s":wall,"peak_rss_bytes":rss})).is_none());
        max_rss=max_rss.max(rss);max_wall=max_wall.max(wall);sum_wall+=wall;invocations+=1;
    }
    for case in suite["cases"].as_array().unwrap(){
        let id=case["id"].as_str().unwrap();
        let arm=|s:&str|json_file(&p.join(format!("{id}_{s}.json")));
        let a=arm("A");
        if case["family_id"]=="F2" {
            pending.push(format!("{id}_B"));
            status.get_mut(&format!("{id}_A")).unwrap()["scope"]=json!("local_delayed_braking_reference");
            cases.push(json!({"id":id,"basis":"local_reference_only","minimum_gap_m":a["minimum_gap_m"]}));
            continue;
        }
        let b=arm("B");
        assert_eq!(a["end_s"],1200.);assert_eq!(b["end_s"],1200.);
        assert!(a["fixture_preflight_only"]==false && b["fixture_preflight_only"]==false);
        let exits=|v:&Value|v["trips"].as_array().unwrap().iter().map(|t|t[4].as_f64().unwrap()).collect::<Vec<_>>();
        let (ea,eb)=(exits(&a),exits(&b));assert_eq!(ea.len(),eb.len());
        let max_diff=ea.iter().zip(&eb).map(|(x,y)|(x-y).abs()).fold(0f64,f64::max);
        let counts=|r:&Value|json!([r["routes"]["counters"]["departure_switches"],r["routes"]["counters"]["enroute_switches"]]);
        let matched=a["preprobe"]==b["preprobe"];
        if case["family_id"]=="F5" {status.get_mut(&format!("{id}_A")).unwrap()["scope"]=json!("earlier_closure_predictor_only");}
        if case["family_id"]=="F6" && !matched {for arm in ["A","B"] {status.get_mut(&format!("{id}_{arm}")).unwrap()["scope"]=json!("executed_pair_unmatched_preprobe");}}
        let scope=if case["family_id"]=="F5" {"earlier_announced_closure_predictor_in_arm_A"} else if case["family_id"]=="F6" && !matched {"preprobe_state_unmatched"} else {"bound_fixture"};
        if id=="A10_CTL_ZERO_COUPLING" || id=="A10_CTL_SPATIAL_SUPPORT" || case["family_id"]=="F4" {assert_eq!(a["trips"],b["trips"]);}
        if id=="A10_CTL_UNRELEASED_INFORMATION" {assert!(matched && !a["preprobe"].as_array().unwrap().is_empty());}
        cases.push(json!({"id":id,"scope":scope,"trips_per_arm":ea.len(),"preprobe_rows":a["preprobe"].as_array().unwrap().len(),"same_recorded_preprobe":matched,
        "identical_trip_rows":a["trips"]==b["trips"],"max_paired_exit_difference_s":max_diff,"A_departure_enroute_switches":counts(&a),"B_departure_enroute_switches":counts(&b)}));
    }
    for c in suite["continuations"].as_array().unwrap(){
        let src=c["source_run_id"].as_str().unwrap();
        let path=p.join(format!("{src}_resume.json"));
        if !path.exists(){pending.push(c["id"].as_str().unwrap().to_owned());continue;}
        let a=json_file(&p.join(format!("{src}.json")));let b=json_file(&path);
        assert_eq!(a["sha256"],b["sha256"]);resumes.push(json!({"id":c["id"],"terminal_state_sha256":a["sha256"]}));
    }
    for id in &pending {assert!(status.insert(id.clone(),json!({"execution":"not_run","scope":"BLOCKED_DEPENDENCY","reason":"missing delayed-leader history receiver or its required source checkpoint"})).is_none());}
    assert_eq!(invocations+pending.len(),162);assert_eq!(status.len(),162);
    println!("{}",serde_json::to_string_pretty(&json!({"execution_binary_sha256":fs::read_to_string(p.join("binary.sha256")).unwrap().split_whitespace().next(),
    "node_terminal":"RESTRICTED_RESULT","launched":invocations,"zero_exit":invocations,"not_run_requires_production_leader_history":pending,
    "invocations":status,"max_wall_s":max_wall,"sum_wall_s":sum_wall,"max_rss_bytes":max_rss,"continuations":resumes,"cases":cases})).unwrap());
}
