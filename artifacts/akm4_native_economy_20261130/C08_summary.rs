use std::{collections::BTreeMap,env,fs};
use serde_json::json;
fn main(){
 let p=env::args().nth(1).unwrap();let text=fs::read_to_string(p).unwrap();
 let mut groups:BTreeMap<(String,String),Vec<(usize,f64,u64)>>=BTreeMap::new();
 for l in text.lines().skip(1){let v=l.split('\t').collect::<Vec<_>>();assert_eq!(v.len(),5);groups.entry((v[1].into(),v[2].into())).or_default().push((v[0].parse().unwrap(),v[3].parse().unwrap(),v[4].parse().unwrap()));}
 assert_eq!(groups.len(),8);
 let mut base=BTreeMap::new();
 for (k,v) in &groups {assert_eq!(v.len(),3);assert_eq!(v.iter().map(|x|x.0).collect::<Vec<_>>(),vec![1,2,3]);let mut a=v.iter().map(|x|x.1).collect::<Vec<_>>();a.sort_by(f64::total_cmp);assert!(a[0]>0.);if k.1=="baseline"||k.1=="python"{base.insert(k.0.clone(),a[1]);}}
 let mut out=vec![];
 for((work,variant),v)in groups{let mut w=v.iter().map(|x|x.1).collect::<Vec<_>>();w.sort_by(f64::total_cmp);let mut r=v.iter().map(|x|x.2).collect::<Vec<_>>();r.sort_unstable();out.push(json!({"workload":work,"variant":variant,"wall_s":v.iter().map(|x|x.1).collect::<Vec<_>>(),"rss_kib":v.iter().map(|x|x.2).collect::<Vec<_>>(),"median_wall_s":w[1],"median_rss_kib":r[1],"max_rss_kib":r[2],"speedup_vs_original":base[&work]/w[1]}));}
 println!("{}",json!({"scope":"same output repeated fresh process, wall includes JSON/gzip and checks; no production city speedup","rows":out,"total_runs":24}));
}
