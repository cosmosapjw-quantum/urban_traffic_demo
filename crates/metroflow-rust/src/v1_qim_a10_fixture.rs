// Native short-run fixture, included by the QIM engine test module to use the same
// QimEngine::advance, source event, motion, decision and checkpoint paths as the CLI.
#[test]
#[ignore = "run with a predeclared A10 case ID, arm and output directory"]
fn adaptive_a10_native_fixture() {
    use sha2::{Digest, Sha256};
    use std::{env, fs, path::Path};
    let id = env::var("A10_CASE").unwrap();
    let arm = env::var("A10_ARM").unwrap();
    assert!(arm == "A" || arm == "B");
    let plan: serde_json::Value = serde_json::from_str(include_str!("../../../docs/adaptive_routing/PLAN.proposed.json")).unwrap();
    let case = plan["experiments"]["A10"]["cases"].as_array().unwrap().iter().find(|x|x["id"]==id).unwrap();
    let family=case["family_id"].as_str().unwrap();
    let spatial=id=="A10_CTL_SPATIAL_SUPPORT";
    let unreleased=id=="A10_CTL_UNRELEASED_INFORMATION";
    let frozen=id=="A10_CTL_FROZEN_STATE";
    let p=&case["parameters"];
    let dt=p["road_dt_s"].as_f64().unwrap();
    let tau=p["tau_a_s"].as_f64().unwrap();
    if family=="F2" {
        assert_eq!(arm,"A","production QIM has no delayed leader history receiver");
        let mut minimum=f64::INFINITY;
        let mut final_state=(0.,0.,0.);
        // Delayed full-braking preparation (A02). Leader parked 17 m ahead.
        // The road is 100 m long and no vehicle crosses its exit.
        for tick in 0..=(1200./dt) as usize {
            let t=tick as f64*dt;
            let braking=(t-1.).clamp(0.,2.);
            let x=8.*t.min(1.)+8.*braking-2.*braking*braking;
            let v=(8.-4.*braking).max(0.);
            let gap=17.-x;
            minimum=minimum.min(gap);
            final_state=(x,v,gap);
        }
        // v_F >= 0 throughout; the final gap is the continuous minimum, including sub-step switches.
        assert_eq!(minimum,1.);
        let out=Path::new(&env::var("A10_OUT").unwrap()).join(format!("{id}_A.json"));
        fs::write(out,serde_json::to_vec_pretty(&serde_json::json!({"case":id,"arm":arm,"scope":"A02 delayed-braking local reference","dt_s":dt,
            "end_s":1200.,"initial_speed_m_s":8.,"reaction_s":1.,"brake_m_s2":4.,"minimum_gap_m":minimum,"final_x_v_gap":final_state,"exits":0})).unwrap()).unwrap();
        return;
    }
    let mode=if frozen && arm=="B" {"frozen"} else if tau==0. {"instant"} else {"finite"};
    let spec=format!("kinematic-wave;source=causal;admit=offer;wait_clock=offer;clock=anchors;routing=dynamic;enroute=on;adaptive={mode};activity_tau={tau};activity_kappa={};info_latency={};route_update={}",
        p["kappa"],p["additional_information_latency_s"],p["information_refresh_s"]);
    // A delayed release at 610 s leaves a physical vehicle on each side of the 600 s checkpoint.
    let (arcs, length, paths, turns, releases): (Vec<(&str,&str)>,Vec<f64>,Vec<Vec<usize>>,Vec<(usize,usize)>,Vec<(f64,u32)>)=match (family,arm.as_str()) {
        ("F1","A")=>(vec![("O","D")],vec![12.4],vec![vec![0]],vec![],vec![(599.5,0),(610.,0)]),
        ("F1","B")=>(vec![("O","J"),("J","D")],vec![6.2,6.2],vec![vec![0,1]],vec![(0,1)],vec![(599.5,0),(610.,0)]),
        ("F3" | "F5" | "F6",arm)=>{
            let mut arcs=vec![("O","J"),("J","K"),("K","D")];
            let mut len=vec![100.,300.,100.];
            let mut turns=vec![(0,1),(1,2)];
            if spatial {arcs.push(("X","Y")); len.push(100.);}
            else if arm=="B" || family!="F3" || unreleased {arcs.push(("J","K")); len.push(100.); turns.extend([(0,3),(3,2)]);}
            let releases=if family=="F6" {vec![(0.,0),(0.,0),(0.,0)]} else {(0..40).map(|i|(if i<32 {0.} else {600.+(i-32) as f64*15.},0)).collect()};
            (arcs,len,vec![vec![0,1,2]],turns,releases)
        }
        ("F4",_)=>{
            let releases=(0..32).map(|i|(if i<24 {0.} else {600.},i%2)).collect();
            (vec![("A","J"),("B","J"),("J","D")],vec![100.;3],vec![vec![0,2],vec![1,2]],vec![(0,2),(1,2)],releases)
        }
        _=>panic!("no physical fixture binding for this family")
    };
    assert!(arcs.len()<=4 && releases.len()<=64);
    let class=vec![10.,2.,2.,4.,2.,1.,5.,1.,0.2,0.3,10.,0.,5.];
    let mut groups=Vec::new();
    for (i,l) in length.iter().enumerate() {
        assert!(*l>dt*10. && *l>dt*5.);
        let service=if (family=="F3" && i==1) || (family=="F4" && i==2) {0.08} else {2.};
        groups.push(vec![*l,10.,service,service,100.,1.]);
    }
    let ids=(0..arcs.len()).map(|i|format!("e{i}")).collect::<Vec<_>>();
    let cost=length.iter().enumerate().map(|(i,l)|(&ids[i],l/10.)).collect::<Vec<_>>();
    let physical_windows=if family=="F5" {vec![(1usize,0.,630.,0.)]} else if family=="F6" {vec![(0,0.,700.,0.)]} else if spatial && arm=="B" {vec![(3,0.,300.,0.)]} else {vec![]};
    let announced_windows=if family=="F5" && arm=="A" {physical_windows.clone()} else {vec![]};
    let manifest=serde_json::json!({"static":{"identity":"a10-v1","link_ids":ids,
        "route_arcs":arcs.iter().enumerate().map(|(i,(s,t))|(&ids[i],s,t)).collect::<Vec<_>>(),
        "route_costs":cost,"allowed_turns":turns.iter().map(|(s,t)|(&ids[*s],&ids[*t])).collect::<Vec<_>>(),
        "groups":groups,"classes":[class,class],"signals":vec![None::<u8>;arcs.len()],"windows":announced_windows}});
    let mut incoming=std::collections::BTreeMap::new();
    for (i,(_,v)) in arcs.iter().enumerate() {incoming.entry(v).or_insert_with(Vec::new).push(i);}
    let tags=(0..paths.len()).map(|i|(i,0)).collect();
    let road=V1Road::new_shared_routes(format!("a10-{family}-{arm}"),dt,groups,vec![None;arcs.len()],
        paths,tags,vec![class.clone(),class],incoming.into_values().collect(),physical_windows,100000,Some(100000),true).unwrap();
    let preflight=env::var_os("A10_LEGACY_PREFLIGHT").is_some();
    let spec=if preflight {"kinematic-wave;source=causal;admit=offer;wait_clock=offer;clock=anchors;routing=dynamic;enroute=off".to_owned()} else {spec};
    let cfg=QimRunConfig::parse(&spec).unwrap();
    let road_cfg=QimConfig {source_causal:true,clock_events:true,clock_anchors:true,admit_offer:true,wait_from_offer:true,..QimConfig::new(QimLaw::KinematicWave)};
    let mut q=event_anchor_fixture(&road,dt);
    q.cfg=cfg.clone();
    q.road_state=road.qim_blank_config(0.,&road_cfg).unwrap();
    q.vtrips.clear(); q.tours.clear(); q.trucks_dispatched=0; q.vehicles_offered=[0;3];
    q.legs=vec![("cars".into(),releases.len() as f64,None,0.,Arc::new(vec![]),0,Arc::new(vec![(0.,1.)]),Arc::new(vec![(0.,1.)]))];
    q.amounts=vec![[releases.len() as f64,0.,0.]]; q.children=vec![vec![]]; q.leg_tag=vec![Some(0)];
    q.leg_completed=vec![0];q.leg_completion_times=vec![vec![]];q.leg_vehicles=vec![releases.len() as u32];q.persons_requested[0]=releases.len() as u64;
    let mut inputs:Vec<_>=releases.into_iter().enumerate().collect();
    if family=="F4" && arm=="B" {inputs.reverse();}
    inputs.sort_by_key(|(id,_)|*id);
    for (id,(release,tag)) in inputs {
        q.vtrips.push(VTrip{tag,leg:0,mode:0,vehicle:id as u32,occupants:1,release,offered:NAN,exit:NAN,complete:NAN,egress:0.,cargo:0.,run:0});
        q.schedule(release,Ev::Offer,id as u32);
    }
    q.attach_routing(QimRouter::from_manifest(&manifest).unwrap(),cfg.routing.clone(),vec![]).unwrap();
    q.enable_route_probes().unwrap();
    let output=env::var("A10_OUT").unwrap();
    let dir=Path::new(&output);
    let checkpoint=dir.join(format!("{id}_{arm}.checkpoint"));
    let resumed=env::var_os("A10_RESUME").is_some();
    let mut preprobe=Vec::new();
    let mut advance=|q:&mut QimEngine<'_>, end:f64| {
        while q.road_state.t<end {
            let t=q.road_state.t;
            let refresh=p["information_refresh_s"].as_f64().unwrap();
            if !preflight && (family=="F6" || unreleased) && t % refresh==0. {
                let mut delays=vec![0.;arcs.len()];
                if family=="F6" {
                    delays[1]=if t<300. {if arm=="B" || frozen {480.} else {0.}} else {80.};
                } else if t==600. && arm=="B" {delays[1]=480.;}
                q.adaptive_test_observation(t,delays);
            }
            let next=(t+refresh).min(end);
            q.advance(next,&mut 0.).unwrap();
            if (family=="F6" && next<=600.) || (unreleased && next<=600.+p["additional_information_latency_s"].as_f64().unwrap()) {
                preprobe.push(serde_json::json!([next,q.road_state.totals,q.vtrips.iter().map(|v|(v.tag,v.offered,v.exit)).collect::<Vec<_>>()]));
            }
        }
    };
    if resumed {q.decode(&fs::read(&checkpoint).unwrap()).unwrap();} else {
        advance(&mut q,600.); q.check().unwrap();
        if arm=="B" && case["kind"]=="nominal" {fs::write(&checkpoint,q.encode()).unwrap();}
    }
    advance(&mut q,1200.); q.check().unwrap();
    let digest=format!("{:x}",Sha256::digest(q.encode()));
    let report=serde_json::json!({"case":id,"arm":arm,"resumed":resumed,"fixture_preflight_only":preflight,"end_s":q.road_state.t,
        "sha256":digest,"spec":q.cfg.canonical(),"vehicles_offered":q.vehicles_offered,
        "vehicles_completed":q.vehicles_completed,"trips":q.vtrips.iter().map(|v|serde_json::json!([v.vehicle,v.tag,v.release,v.offered,v.exit])).collect::<Vec<_>>(),
        "preprobe":preprobe, "probes":q.route_probes_report(),"routes":q.route_report()});
    let suffix=if resumed {"_resume"} else {""};
    fs::write(dir.join(format!("{id}_{arm}{suffix}.json")),serde_json::to_vec_pretty(&report).unwrap()).unwrap();
}
