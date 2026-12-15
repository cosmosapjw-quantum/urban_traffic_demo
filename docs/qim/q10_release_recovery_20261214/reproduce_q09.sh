#!/usr/bin/env bash
# MetroFlow | 2026-12-14 | Read-only reproduction of the route counterexamples.
# Run inside the Git repository. $1 is the Q09 raw experiment directory.
# Requires Linux, Git, Rust/Cargo with cached dependencies, GNU sed and sha256sum.
# A successful run reproduces the discrepancy. It does not certify optimality.
set -euo pipefail
rev=46287c815894a3511b5bf8897d40b0e3c6b4f822
r=$(realpath "${1:-$HOME/metroflow_city_morphology_raw_20261207/q09_prod.3k0VVuDW}")
(cd "$r" && sha256sum -c - <<'HASHES'
844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e  input/connected/closure0.manifest.sparse.json
5f6b2bc9cc778452d42733e78ac53487950b490ca39876f60024d7b67bc68e39  n04_route/runs/fixed/coarse/trips.csv
811a89e382711cd8bdca22a5c4013fe74691ead3b114ede8c6f0d64bbb20ad47  n04_route/runs/spillback_enroute_off/coarse/trips.csv
811a89e382711cd8bdca22a5c4013fe74691ead3b114ede8c6f0d64bbb20ad47  n04_route/runs/spillback_enroute_on/coarse/trips.csv
298faabd36a0bca797466a593fca08375f2188a6bfb531b64aa8841a06ead532  n04_route/runs/uncontrolled_q08_enroute_on/coarse/trips.csv
7bfb7d2ceac2c0f57e7d103ba2026a73b897ea677ee6099e68c2adfc102669b8  n04_route/runs/fixed/coarse/link_traj.json
82e68a35defbf9255767c8f8d0eaa3e26b22395ad8113000e3d064957c1e045f  n04_route/runs/spillback_enroute_off/coarse/link_traj.json
82e68a35defbf9255767c8f8d0eaa3e26b22395ad8113000e3d064957c1e045f  n04_route/runs/spillback_enroute_on/coarse/link_traj.json
e7d01ec578aeb1a4776adda563f9b3af80e46be95dd851e31aad5c0402d4fc7d  n04_route/runs/uncontrolled_q08_enroute_on/coarse/link_traj.json
HASHES
)
git cat-file -e "$rev^{commit}"
work=$(mktemp -d /tmp/metroflow-route-audit.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT
git archive "$rev" | tar -x -C "$work"
cd "$work"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$work/target"
cargo build --locked --offline -j3 -p metroflow-control --bin metroflow
cc=crates/metroflow-control/src
cr=crates/metroflow-rust/src
# Copy unmodified cost, trip loader and reference solver. Add an instrumented clone for parents.
src="$cc/bin/metroflow-q09-route-service.rs"
sed -n '1,335p' "$src" > probe.rs
sed -n '147,164p' "$cr/v1_qim_engine.rs" >>probe.rs
echo 'impl WardropGraph {' >>probe.rs
sed -n '257,283p' "$src"|sed 's/best_response_road_s/trace/;s/sid: u32)/sid: u32, pred: \&mut [usize], block: (usize,usize))/; /let v = v_u32 as usize;/a\                if (u,v)==block {continue;}
/dist\[v\] = a;/a\                    pred[v]=u;
' >>probe.rs
echo '}' >>probe.rs
cat >>probe.rs <<'RS'
fn main()->Result<()> {
let m=f64::from_bits(0.5f64.to_bits()-1);
println!("m={m:?} count={:?}",systematic(&[m]));
let r=PathBuf::from(std::env::args().nth(1).unwrap());
for arm in ["spillback_enroute_on","fixed","spillback_enroute_off","uncontrolled_q08_enroute_on"] {
let p=r.join("n04_route/runs").join(arm).join("coarse");
let g=WardropGraph::load(&r.join("input/connected/closure0.manifest.sparse.json"), &p.join("link_traj.json"))?;
if arm=="spillback_enroute_on" {println!("cell 2750 exits {} {}",g.through(2750,41339.),g.through(2750,41340.));}
let trips=load_outward_cars(&p.join("trips.csv"))?;
let n=g.n_cells;
// Incoming allowed turns, to splice a different prefix into each path.
let mut inc=vec![Vec::new();n];
for (i,row) in g.succ.iter().enumerate(){for &j in row{inc[j as usize].push(i);}}
let result:Vec<_>=trips.par_iter().map_init(||(vec![0.;n],vec![0u32;n],vec![0usize;n],0u32),|(ds,sn,pr,s),t|{
*s+=1;
let best=g.best_response_road_s(t.first,t.last,t.offer,ds,sn,*s);
*s+=1;
let b=g.trace(t.first,t.last,t.offer,ds,sn,*s,pr,(n,n));
assert_eq!(b,best);
if !b.is_finite(){return (0.,0.,false,t.id,0.,true);}
let prefix=|i:usize|{let mut v=vec![i];while v.last()!=Some(&t.first){v.push(pr[*v.last().unwrap()]);assert!(v.len()<=n);} v.reverse();v};
let p0=prefix(t.last);
let cost=|v:&[usize]|v.iter().fold(t.offer,|time,&i|g.through(i,time))-t.offer;
assert_eq!(cost(&p0),best);
let mut alt=best;
for j in 1..p0.len(){
for &i in &inc[p0[j]]{
if i==p0[j-1] || sn[i]!=*s || ds[i]>=t.offer+alt{continue}
// Evaluate the original suffix at the new arrival time, without waiting.
let new=p0[j..].iter().fold(ds[i],|time,&c|g.through(c,time))-t.offer;
if new+1e-8>=alt{continue}
let mut v=prefix(i);
if v.iter().any(|x|p0[j..].contains(x)){continue}
v.extend_from_slice(&p0[j..]);
assert!(v.windows(2).all(|w|g.succ[w[0]].contains(&(w[1] as u32))));
assert_eq!(cost(&v),new);
alt=new;
}
}
if arm=="spillback_enroute_on" && t.id==13 {println!("trip 13 base={best} candidate={alt}");}
let orig=(t.road_cost()-best).max(0.);let after=(t.road_cost()-alt).max(0.);
(orig,after,best-alt>1e-6,t.id,best-alt,false)
}).collect();
let mean=|mut a:Vec<f64>|{a.sort_by(f64::total_cmp);a.iter().sum::<f64>()/a.len() as f64};
println!("{arm} n={} orig={} lower={} better={} regret_grew={} unreachable={} max_improvement={:?}",result.len(),mean(result.iter().map(|x|x.0).collect()),mean(result.iter().map(|x|x.1).collect()),result.iter().filter(|x|x.2).count(),result.iter().filter(|x|x.1>x.0+1e-6).count(),result.iter().filter(|x|x.5).count(),result.iter().max_by(|a,b|a.4.total_cmp(&b.4)));
}
Ok(())
}
RS
rustc --edition=2021 -O -Awarnings probe.rs -L dependency=target/debug/deps \
  --extern metroflow_control="$(ls target/debug/deps/libmetroflow_control-*.rlib | head -1)" \
  --extern rayon="$(ls target/debug/deps/librayon-*.rlib | head -1)" \
  --extern serde_json="$(ls target/debug/deps/libserde_json-*.rlib | head -1)"
RAYON_NUM_THREADS=4 nice -n 10 ./probe "$r"
