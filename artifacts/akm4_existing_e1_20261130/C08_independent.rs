// Independent receipt audit: no MetroFlow module imported; integer event deltas.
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
fn parent(x:&Value)->R{
 let d=u(&x["den"]);let source=u(&x["source"]);let rank=u(&x["source_rank"]);
 let ev=a(&x["physical"]["owners"]).iter().map(|o|["front","clear","done"].map(|k|o[k].as_u64().map(|t|t*M/d))).collect();
 let mut z=[0;4];let mut map=BTreeMap::from([(0,[0;4])]);
 for e in a(&x["events"]){let j=u(&e["out"])as usize;z[j]+=u(&e["enter"]);z[j+2]+=u(&e["leave"]);map.insert(u(&e["tick"])*M/d,z);}
 R{source,rank,events:ev,curve:map.into_iter().collect()}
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
 if es.is_empty(){assert!(c["matched_p95_s"].is_null())}else{let k=(es.len()*95).div_ceil(100)-1;approx(es[k]as f64/M as f64,f(&c["matched_p95_s"]));approx((refs[k]as f64/M as f64*0.01).max(1.),f(&c["p95_limit_s"]));}
 assert_eq!(cdf[2]*1000<=a.source,c["cdf_pass"].as_bool().unwrap());
 assert_eq!(raw.iter().all(|v|v*1000<=a.rank),c["raw_rank_flux_pass"].as_bool().unwrap());
 assert_eq!(sample.iter().all(|v|v*1000<=a.rank),c["common_quarter_rank_flux_pass"].as_bool().unwrap());
}
fn main(){
 let args=env::args().collect::<Vec<_>>();
 let m:Value=serde_json::from_slice(&fs::read(&args[1]).unwrap()).unwrap();
 let p:Value=serde_json::from_slice(&fs::read(&args[2]).unwrap()).unwrap();
 let mut rs=BTreeMap::new();let mut work=[0u64;5];let mut min=0f64;let mut er=0f64;let mut res=0f64;let mut curves=0;let mut owners=0;
 for x in a(&m["runs"]){let r=read(x);curves+=r.curve.len();owners+=r.events.len();
 let w=&x["work"];for (i,k) in ["steps","trials","scalar_checks","spatial_checks","brackets"].iter().enumerate(){work[i]+=u(&w[*k]);}
 min=min.min(f(&w["min_cone_m"]));er=er.max(f(&w["max_scalar_error"]));res=res.max(f(&w["max_residual"]));
 assert!(rs.insert((s(&x["case"]).to_owned(),s(&x["method"]).to_owned(),u(&x["den"])),r).is_none());}
 for x in a(&p["runs"]){if x["policy"]=="partial"{assert!(rs.insert((s(&x["case"]).to_owned(),"euler".into(),u(&x["den"])),parent(x)).is_none());}}
 let mut count=0;for c in a(&m["comparison_to_ordered_rk4"]).iter().chain(a(&m["adjacent_event_refinements"])){
 let case=s(&c["case"]).to_owned();
 let x=&rs[&(case.clone(),s(&c["method"]).into(),u(&c["den"]))];let y=&rs[&(case,s(&c["reference_method"]).into(),u(&c["reference_den"]))];compare(x,y,c);count+=1;
 }
 assert_eq!((rs.len(),count),(66,72));
 println!("{}",json!({"scope":"Independent receipt audit, not independent hybrid scheduler or full trajectory reintegration","arms":rs.len(),"comparisons":count,"new_owner_records":owners,"rank_curve_rows":curves,"common_rank_samples":48*2401,"steps":work[0],"trials":work[1],"scalar_checks":work[2],"spatial_checks":work[3],"event_brackets":work[4],"min_cone_m":min,"max_scalar_error":er,"max_midpoint_residual":res}));
}
