#!/bin/bash
set -euo pipefail
file=crates/metroflow-control/tests/q13_adjacent_v02.rs
test ! -e "$file"
trap 'rm -f "$file"' EXIT
sed -e 's/^const T0:.*/fn start(i:u64)->f64{f64::from_bits(4675665019499708430-64+i)}/' -e 's/fn enumerate(g:/fn enumerate(t0:f64,g:/' -e 's/T0/t0/g' -e '/^#\[test\]/,$d' docs/qim/q13_route_certification_20261215/metroflow_boundary.rs > "$file"
cat >> "$file" <<'RS'
#[test]
fn adjacent_times() {
 let g=graph();
 for i in 0..=128 {
 let t0=start(i);
 let best=enumerate(t0,&g);
 for max_expansions in [0,1,17,50000] {
 let q=TripQuery{trip_id:i as usize,start:0,target:TARGET,t0};
 let budget=SolveBudget{max_expansions,max_frontier:100000,max_time_ms:0};
 let r=g.solve_batch(&[q],PathDomain::SimpleCell,budget).unwrap().remove(0);
 assert!(r.lower_s<=best && best<=r.upper_s);
 if r.status.is_exact(){assert_eq!(r.upper_s,best);}
 if max_expansions==50000{assert!(r.status.is_exact());}
 }
 }
}
RS
git research cargo test --locked --offline --release -p metroflow-control --test q13_adjacent_v02 --test q13_input --test q13_gate --test metroflow_boundary
