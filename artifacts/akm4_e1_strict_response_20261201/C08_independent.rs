// Independent strict-response receipt audit: no MetroFlow module imported; integer event deltas.
// Reuses the validated historical receipt reconstruction; tighter final-map loss bounds.
use serde_json::{Value,json};
use std::{collections::{BTreeMap,BTreeSet},env,fs};
const M:u64=1<<24; const H:u64=600*M;const Q:u64=1920;
fn u(x:&Value)->u64{x.as_u64().unwrap()}
fn f(x:&Value)->f64{x.as_f64().unwrap()}
fn a(x:&Value)->&Vec<Value>{x.as_array().unwrap()}
fn s(x:&Value)->&str{x.as_str().unwrap()}
fn approx(a:f64,b:f64){assert!((a-b).abs()<1e-12,"{a} != {b}")}
#[derive(Clone)]
struct R{source:u64,rank:u64,events:Vec<[Option<u64>;3]>,curve:Vec<(u64,[u64;4])>}
fn read(x:&Value)->R{
 let source=u(&x["source"]);let rank=u(&x["source_rank"]);
 let owners=a(&x["owners"]);assert_eq!(source as usize,owners.len());
 let mut terminal=[0;4];let mut mass=0;
 let mut seen=BTreeSet::new();let mut ev=vec![];
 for (i,o) in owners.iter().enumerate(){
  assert_eq!(u(&o["id"]),i as u64);
  assert_eq!(u(&o["lane"]),i as u64/4);
  let l=[5.,8.,4.,6.][i%4];let v=[4.,3.,4.,3.][i%4];
  assert_eq!(f(&o["length"]),l);assert_eq!(f(&o["u"]),v);
  let out=u(&o["out"])as usize;
  assert_eq!(out,if s(&x["case"])=="merge"{0}else{(i/4+i%4)%2});
  let aa=u(&o["a"]);let bb=u(&o["b"]);let q=l as u64*Q;
  assert!(bb<=aa&&aa<=q);mass+=q;terminal[out]+=aa;terminal[2+out]+=bb;
  let px=f(&o["x"]);let vv=f(&o["v"]);assert!(vv>=-1e-10&&vv<=v+1e-10);
  // Independent terminal geometry check: compare to floor, with exact endpoint cases.
  let pref=|z:f64|{if px<=z{0}else if px>=z+l{q}else{((px-z)*Q as f64).floor()as u64}};
  assert_eq!(aa,pref(10.));assert_eq!(bb,pref([40.,60.][out]));
  let e=["front","clear","done"].map(|k|o[k].as_u64());
  assert_eq!(e[2].is_some(),bb==q);
  if let Some(t)=e[2]{assert!(e[0].unwrap()<=e[1].unwrap()&&e[1].unwrap()<=t&&t<=H);}
  if !o["grant"].is_null(){let g=u(&o["grant"]["tick"]);assert!(seen.insert(g));if let Some(t)=e[0]{assert!(g<t)}}
  ev.push(e);
 }
 assert_eq!(mass,rank);assert_eq!(ev.iter().filter(|e|e[2].is_some()).count()as u64,u(&x["completed"]));
 let curve=a(&x["rank_curve"]).iter().map(|r|(u(&r[0]),std::array::from_fn(|k|u(&r[k+1])))).collect::<Vec<_>>();
 assert_eq!(curve[0],(0,[0;4]));assert_eq!(curve.last().unwrap().1,terminal);
 for w in curve.windows(2){assert!(w[0].0<w[1].0&&w[1].0<=H);for k in 0..4{assert!(w[0].1[k]<=w[1].1[k]);}}
 for (_,z)in &curve{for j in 0..2{assert!(z[j]>=z[j+2]&&z[j]-z[j+2]<=[30,50][j]*Q);}}
 let common=a(&x["common_rank"]);assert_eq!(common.len(),2401);
 for (i,z) in common.iter().enumerate(){let t=i as u64*M/4;let k=curve.partition_point(|(p,_)|*p<=t)-1;assert_eq!(curve[k].1,std::array::from_fn(|k|u(&z[k])));}
 let w=&x["work"];assert_eq!(u(&w["spatial_checks"]),6*u(&w["steps"]));assert_eq!(u(&w["localized"]),u(&w["brackets"]));
 assert!(f(&w["min_cone_m"])>=-1e-9&&f(&w["max_scalar_error"])<=2e-12&&f(&w["max_residual"])<=2e-12);
 R{source,rank,events:ev,curve}
}
fn compare(a:&R,b:&R,c:&Value){
 assert_eq!((a.source,a.rank),(b.source,b.rank));let mut cdf=[0;3];
 for k in 0..3{
  let mut d=BTreeMap::<u64,i64>::new();
  for t in a.events.iter().filter_map(|e|e[k]){*d.entry(t).or_default()+=1}
  for t in b.events.iter().filter_map(|e|e[k]){*d.entry(t).or_default()-=1}
  let mut x=0i64;for v in d.values(){x+=v;cdf[k]=cdf[k].max(x.unsigned_abs());}
  approx(cdf[k]as f64/a.source as f64,f(&c["cdf_sup_front_clear_sink"][k]));
 }
 let mut raw=[0;2];let mut sample=[0;2];
 let diff=|t:u64|{let x=a.curve[a.curve.partition_point(|(s,_)|*s<=t)-1].1;let y=b.curve[b.curve.partition_point(|(s,_)|*s<=t)-1].1;
 [(x[0]+x[1]).abs_diff(y[0]+y[1]),(x[2]+x[3]).abs_diff(y[2]+y[3])]};
 let times=a.curve.iter().chain(&b.curve).map(|(t,_)|*t).collect::<BTreeSet<_>>();
 for t in times{let z=diff(t);for k in 0..2{raw[k]=raw[k].max(z[k]);}}
 for i in 0..=2400{let z=diff(i*M/4);for k in 0..2{sample[k]=sample[k].max(z[k]);}}
 for k in 0..2{approx(raw[k]as f64/a.rank as f64,f(&c["raw_rank_flux_sup"][k]));approx(sample[k]as f64/a.rank as f64,f(&c["common_quarter_rank_flux_sup"][k]));}
 let mut aa=vec![];let mut bb=vec![];let mut es=vec![];let mut refs=vec![];let mut unmatched=0;
 for (x,y) in a.events.iter().zip(&b.events){aa.push(x[2].unwrap_or(H));bb.push(y[2].unwrap_or(H));match(x[2],y[2]){(Some(x),Some(y))=>{es.push(x.abs_diff(y));refs.push(y)},(None,None)=>{},_=>unmatched+=1}}
 aa.sort_unstable();bb.sort_unstable();
 let w=aa.iter().zip(&bb).map(|(x,y)|x.abs_diff(*y)).sum::<u64>()as f64/(M as f64*a.source as f64);approx(w,f(&c["capped_w1_s"]));
 assert_eq!(unmatched,u(&c["unmatched"]));es.sort_unstable();refs.sort_unstable();
 if es.is_empty(){assert!(c["matched_p95_s"].is_null()&&c["p95_limit_s"].is_null()&&c["p95_pass"].is_null())}else{let k=(es.len()*95).div_ceil(100)-1;let p=es[k]as f64/M as f64;let limit=(refs[k]as f64/M as f64*0.01).max(1.);approx(p,f(&c["matched_p95_s"]));approx(limit,f(&c["p95_limit_s"]));assert_eq!(p<=limit,c["p95_pass"].as_bool().unwrap());}
 assert_eq!(cdf[2]*1000<=a.source,c["cdf_pass"].as_bool().unwrap());
 assert_eq!(raw.iter().all(|v|v*1000<=a.rank),c["raw_rank_flux_pass"].as_bool().unwrap());
 assert_eq!(sample.iter().all(|v|v*1000<=a.rank),c["common_quarter_rank_flux_pass"].as_bool().unwrap());
}
// New cross-configuration comparisons, using event enumeration and independent binary search.
fn direct(a:&R,b:&R)->Value {
    assert_eq!((a.source,a.rank),(b.source,b.rank));
    let mut sink=0u64;
    let t=a.events.iter().chain(&b.events).filter_map(|e|e[2]).collect::<BTreeSet<_>>();
    for t in t {
        let n=|r:&R|r.events.iter().filter(|e|e[2].is_some_and(|x|x<=t)).count();
        sink=sink.max(n(a).abs_diff(n(b)) as u64);
    }
    let mut peak=[0u64;2];
    for (t,_) in a.curve.iter().chain(&b.curve){
        let get=|r:&R|r.curve[r.curve.partition_point(|(p,_)|p<=t)-1].1;
        let x=get(a);let y=get(b);
        peak[0]=peak[0].max((x[0]+x[1]).abs_diff(y[0]+y[1]));
        peak[1]=peak[1].max((x[2]+x[3]).abs_diff(y[2]+y[3]));
    }
    let mut es=a.events.iter().zip(&b.events).filter_map(|(x,y)|Some(x[2]?.abs_diff(y[2]?))).collect::<Vec<_>>();
    es.sort_unstable();
    let p95=if es.is_empty(){None}else{Some(es[(es.len()*95).div_ceil(100)-1]as f64/M as f64)};
    json!({"sink_cdf_sup":sink as f64/a.source as f64,"raw_rank_sup":peak.map(|v|v as f64/a.rank as f64),"sink_cdf_pass":sink*1000<=a.source,"raw_rank_pass":peak.iter().all(|v|v*1000<=a.rank),"matched_p95_s":p95})
}
fn main(){
    let args=env::args().collect::<Vec<_>>();
    let m:Value=serde_json::from_slice(&fs::read(&args[1]).unwrap()).unwrap();
    let old:Value=serde_json::from_slice(&fs::read(&args[2]).unwrap()).unwrap();
    assert_eq!(m["schema"],"akm4-e1-strict-response-v0");
    assert_eq!(u(&m["microticks_per_s"]),M);
    let mut count=0u64;let mut checked=0u64;let mut zero=0u64;let mut owner_count=0u64;let mut curves=0u64;
    let mut roots=0u64;let mut steps=0u64;let mut brackets=0u64;
    let mut root_error=0f64;let mut residual=0f64;let mut cone=0f64;
    let mut axis=vec![];let mut adjacent=vec![];
    let mut gate_counts=[0u64;5];
    let mut order_changes=0u64;
    let mut near=0u64;let mut near_error=0f64;
    let mut cases=BTreeSet::new();
    for g in a(&m["groups"]){
        let case=s(&g["case"]);assert!(cases.insert(case));
        let oldref=|method:&str,den:u64|a(&old["runs"]).iter().find(|r|r["case"]==case && r["method"]==method && r["den"]==den).unwrap();
        let rr=&g["ordered_rk4_reference"];let oo=&g["ordered64_reference"];
        for (v,b) in [(rr,oldref("rk4",256)),(oo,oldref("event",64))]{
            for k in ["owners","rank_curve","common_rank","completed","source","source_rank"]{assert_eq!(v[k],b[k],"{case}: {k}");}
        }
        let r=read(rr);let o=read(oo);
        let mut arm_map=BTreeMap::new();
        let grant_order=|v:&Value|{
            let mut r=a(&v["owners"]).iter().filter_map(|o|Some((o["grant"]["tick"].as_u64()?,u(&o["id"])))).collect::<Vec<_>>();
            r.sort_unstable();r.into_iter().map(|(_,i)|i).collect::<Vec<_>>()
        };
        let old_order=grant_order(oo);
        for row in a(&g["arms"]){
            assert_eq!(row["status"],"executed");let den=u(&row["den"]);
            let dx=f(&row["bins"]["dx"]);let eta=f(&row["bins"]["eta"]);
            let receipt=&row["receipt"];let x=read(receipt);
            assert_eq!(receipt["source"],oo["source"]);assert_eq!(receipt["completed"],oo["completed"]);
            assert_eq!(row["case"],case);assert_eq!(receipt["den"],den);
            compare(&x,&r,&row["against_rk4"]);compare(&x,&o,&row["against_ordered64"]);checked+=2;
            if dx==0. && eta==0. {
                assert_eq!(den,64);assert_eq!(row["zero_identity"],true);
                for k in ["owners","rank_curve","common_rank"]{assert_eq!(receipt[k],oo[k]);}
                zero+=1;
            }
            let audit=&row["audit"];let w=&receipt["work"];
            assert!(f(&audit["max_context_loss_m"])<=dx/4.+1e-12 && f(&audit["max_response_loss_mps"])<=eta/4.+1e-12 && f(&audit["max_local_bound_excess"])<=2e-12);
            assert!(f(&audit["max_root_error"])<=2e-12&&f(&audit["max_residual"])<=2e-12);
            near+=u(&audit["near_stop_checks"]);near_error=near_error.max(f(&audit["max_near_stop_error"]));
            assert!(f(&audit["max_near_stop_error"])<=2e-12);
            roots+=u(&audit["roots"]);steps+=u(&w["steps"]);brackets+=u(&w["brackets"]);
            root_error=root_error.max(f(&audit["max_root_error"]));residual=residual.max(f(&audit["max_residual"]));cone=cone.min(f(&w["min_cone_m"]));
            owner_count+=x.events.len() as u64;curves+=x.curve.len() as u64;
            count+=1;
            let c=&row["against_rk4"];
            for (i,k) in ["cdf_pass","raw_rank_flux_pass","common_quarter_rank_flux_pass","p95_pass"].iter().enumerate(){gate_counts[i]+=u64::from(c[*k]==true);}
            gate_counts[4]+=u64::from(c["p95_pass"].is_null());
            let changed=grant_order(receipt)!=old_order;order_changes+=u64::from(changed);
            axis.push(json!({"case":case,"den":den,"dx":dx,"eta":eta,"p95_rk4_s":c["matched_p95_s"],"p95_ordered64_s":row["against_ordered64"]["matched_p95_s"],"raw_rk4":c["raw_rank_flux_sup"],"grant_order_changed":changed}));
            assert!(arm_map.insert((den,dx.to_bits(),eta.to_bits()),x).is_none());
        }
        let x=1f64/32.;let y=1f64/16.;
        for d in [4,8] {
            let a0=&arm_map[&(d,x.to_bits(),y.to_bits())];
            let next=2*d;let b0=&arm_map[&(next,x.to_bits(),y.to_bits())];
            adjacent.push(json!({"case":case,"den":d,"reference_den":next,"metrics":direct(a0,b0)}));
        }
    }
    assert_eq!((count,checked,zero,cases.len()),(78,156,6,6));
    println!("{}",json!({"scope":"Independent receipt replay of frozen comparisons and adjacent time comparisons; not independent hybrid trajectory integration","near_stop_checks":near,"max_near_stop_error":near_error,"arms":count,"comparisons":checked,"zero_identity":zero,"owner_records":owner_count,"rank_curve_rows":curves,"roots":roots,"steps":steps,"event_brackets":brackets,"max_root_error":root_error,"max_residual":residual,"min_cone":cone,"gate_counts_cdf_raw_sample_p95_undefined":gate_counts,"grant_order_changes":order_changes,"axis":axis,"adjacent_time":adjacent}));
}
