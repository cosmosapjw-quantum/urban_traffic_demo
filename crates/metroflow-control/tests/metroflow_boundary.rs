//! MetroFlow v1.5.1 regression, commit 7fc4e451556d13196a7656bb42f787ccfc0db650.
//! Put this file in crates/metroflow-control/tests/ of a disposable checkout.
//! cargo test --locked -p metroflow-control --test metroflow_boundary -- --nocapture
//! The second test should FAIL on v1.5.1. Model under test = sequential f64 replay.
//! No claim about the exact real-arithmetic costs of decimal literals.
use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveBudget, TripQuery};
use metroflow_control::q10_theory::{ExPostGraph, PathDomain};
use std::collections::HashMap;

const TARGET:usize=107;
const T0:f64=f64::from_bits(4675665019499708430);
const PENALTY:f64=2.0+6.0*(39600.0_f64.next_up()-39600.0);

fn graph()->CertifiedTdspGraph {
    let mut edges=vec![vec![1,2], vec![3], vec![3], vec![4,5], vec![6], vec![6]];
    for i in 6..TARGET {edges.push(vec![(i+1) as u32]);}
    edges.push(vec![]);
    let mut free=vec![1.,1.,2.,1.,1.,2.];
    free.extend([0.1;100]);
    free.extend([59.5,1.0]);
    let mut bin_delays=vec![HashMap::new();1440];
    bin_delays[658].insert(106,PENALTY);
    bin_delays[660].insert(107,54.);
    CertifiedTdspGraph::from_expost(&ExPostGraph {
        n_cells:108, succ:edges, car_free:free,v_car:10.,
        windows:vec![vec![];108],bin_delays,n_turns:109,
        n_windows:0,n_delay_entries:2,
    }).unwrap()
}

// No loops or closures. Two binary choices give all four legal simple paths.
fn enumerate(g:&CertifiedTdspGraph)->f64 {
    let mut best=f64::INFINITY;
    for a in [1,2] {for b in [4,5] {
        let mut path=vec![0,a,3,b];
        path.extend(6..=TARGET);
        let mut t=T0;
        for v in [1.,a as f64,1.,(b-3) as f64] {t+=v;}
        for _ in 0..100 {t+=0.1;}
        let d=if (39480.0..39540.0).contains(&t) {PENALTY} else {0.0};
        t+=59.5;
        t+=d;
        let entry=t;
        let delay=if (39600.0..39660.0).contains(&t) {54.} else {0.};
        t+=1.;
        t+=delay;
        let cost=t-T0;
        let replay=g.replay_path(&path,0,TARGET,T0,PathDomain::SimpleCell).unwrap();
        assert_eq!(cost.to_bits(),replay.to_bits());
        println!("choices=({a},{b}) target_entry={entry:.17} cost={cost:.17}");
        best=best.min(cost);
    }}
    best
}

#[test]
fn replay_matches_independent_four_path_enumeration(){
    let best=enumerate(&graph());
    assert!((best-76.5).abs()<1e-9);
}

#[test]
fn batch_certificate_must_contain_the_feasible_minimum(){
    let g=graph();
    let best=enumerate(&g);
    let q=TripQuery{trip_id:0,start:0,target:TARGET,t0:T0};
    let budget=SolveBudget{max_expansions:50000,max_frontier:100000,max_time_ms:2000};
    let r=g.solve_batch(&[q],PathDomain::SimpleCell,budget).unwrap().remove(0);
    println!("status={:?} returned=[{}, {}] four_path_min={best}",r.status,r.lower_s,r.upper_s);
    assert!(r.lower_s<=best && best<=r.upper_s,"invalid lower/upper certificate");
    if r.status.is_exact(){assert_eq!(r.upper_s,best);}
}
