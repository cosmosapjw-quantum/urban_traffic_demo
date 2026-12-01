// Independent affine-flow receipt audit; reuse historical integer reconstruction.
// No MetroFlow solver module imported.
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
 assert_eq!(m["schema"],"akm4-e1-affine-flow-v0");assert_eq!(u(&m["microticks_per_s"]),M);
 let mut cases=BTreeSet::new();let(mut count,mut checked,mut owners,mut curves,mut aff,mut fall,mut zero,mut rk)=(0u64,0u64,0u64,0u64,0u64,0u64,0u64,0u64);
 let mut gates=[0u64;5];let mut improvements=[0u64;3];let mut adjacent=vec![];let mut per_den=BTreeMap::<u64,[u64;3]>::new();
 for g in a(&m["groups"]){
  let case=s(&g["case"]);assert!(cases.insert(case));
  let oldref=|method:&str,den:u64|a(&old["runs"]).iter().find(|r|r["case"]==case&&r["method"]==method&&r["den"]==den).unwrap();
  let rr=&g["ordered_rk4_reference"];
  for k in ["owners","rank_curve","common_rank","completed","source","source_rank"]{assert_eq!(rr[k],oldref("rk4",256)[k]);}
  let r=read(rr);let mut arm_map=BTreeMap::new();
  for row in a(&g["arms"]){
   assert_eq!(row["status"],"executed");let den=u(&row["den"]);let receipt=&row["receipt"];let x=read(receipt);
   assert_eq!(receipt["case"],case);assert_eq!(u(&receipt["den"]),den);assert_eq!(receipt["completed"],rr["completed"]);
   compare(&x,&r,&row["against_rk4"]);checked+=1;
   if den!=256{
    let o=read(oldref("event",den));compare(&x,&o,&row["against_midpoint"]);compare(&o,&r,&row["baseline_against_rk4"]);checked+=2;
    if let(Some(p),Some(q))=(row["against_rk4"]["matched_p95_s"].as_f64(),row["baseline_against_rk4"]["matched_p95_s"].as_f64()){improvements[if p<q{0}else if p==q{1}else{2}]+=1;}
   }else{assert!(row["against_midpoint"].is_null()&&row["baseline_against_rk4"].is_null());}
   let audit=&row["audit"];let w=&receipt["work"];
   let n=u(&audit["affine_steps"]);let k=u(&audit["fallback_steps"]);let z=u(&audit["zero_series_steps"]);
   assert_eq!(n+k,u(&w["steps"]));assert_eq!(u(&audit["affine_trials"])+u(&audit["fallback_trials"]),u(&w["trials"]));assert!(z<=n);
   aff+=n;fall+=k;zero+=z;rk+=u(&audit["independent_rk4_checks"]);
   owners+=x.events.len()as u64;curves+=x.curve.len()as u64;count+=1;
   let c=&row["against_rk4"];for(i,key)in ["cdf_pass","raw_rank_flux_pass","common_quarter_rank_flux_pass","p95_pass"].iter().enumerate(){gates[i]+=u64::from(c[*key]==true);}
   gates[4]+=u64::from(c["p95_pass"].is_null());
   let p=per_den.entry(den).or_default();p[0]+=1;p[1]+=u64::from(c["cdf_pass"]==true);p[2]+=u64::from(c["raw_rank_flux_pass"]==true);
   assert!(arm_map.insert(den,x).is_none());
  }
  for (d,next) in [(4,8),(8,16),(16,64),(64,256)]{adjacent.push(json!({"case":case,"den":d,"reference_den":next,"metrics":direct(&arm_map[&d],&arm_map[&next])}));}
 }
 assert_eq!((count,checked,cases.len()),(30,78,6));
 println!("{}",json!({"scope":"Independent receipt reconstruction, not an independently integrated trajectory","arms":count,"comparisons":checked,"owner_records":owners,"rank_curve_rows":curves,"affine_steps":aff,"fallback_steps":fall,"zero_series_steps":zero,"sampled_rk4_checks":rk,"gates_cdf_raw_sample_p95_undefined":gates,"same_den_p95_better_equal_worse":improvements,"by_den_total_cdf_raw":per_den,"adjacent":adjacent}));
}
