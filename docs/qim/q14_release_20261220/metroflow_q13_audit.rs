//! MetroFlow v1.5.2 @ 811cdae3f2084e044aea8110673efd529a2d2de2
//! Copy to crates/metroflow-control/tests/metroflow_q13_audit.rs in a disposable tree.
//! cargo test --locked -p metroflow-control --test metroflow_q13_audit -- --nocapture
//! These are regression requirements. The two red tests document separate API hazards.
//! Neither establishes a failure in the sealed city run.
use metroflow_control::q10_tdsp::{CertifiedTdspGraph, SolveBudget, TripQuery};
use metroflow_control::q10_theory::{ExPostGraph, PathDomain};
use std::collections::HashMap;

fn example(succ: Vec<Vec<u32>>, free: Vec<f64>, cell: usize, a: f64, b: f64) -> ExPostGraph {
    let n = free.len();
    let mut windows = vec![vec![]; n];
    windows[cell].push((a,b,0.));
    let mut bin_delays = vec![HashMap::new(); 1440];
    bin_delays[0].insert((n-1) as u32,100.);
    ExPostGraph {
        n_cells:n, n_turns:succ.iter().map(Vec::len).sum(), succ,
        car_free:free, v_car:10., windows, bin_delays, n_windows:1, n_delay_entries:1
    }
}

fn solve(g:&CertifiedTdspGraph, target:usize,t0:f64) -> (bool,f64,f64) {
    let q=TripQuery{trip_id:0,start:0,target,t0};
    let b=SolveBudget{max_expansions:50000,max_frontier:100000,max_time_ms:2000};
    let r=g.solve_batch(&[q],PathDomain::SimpleCell,b).unwrap().remove(0);
    println!("status={:?} interval=[{},{}]",r.status,r.lower_s,r.upper_s);
    (r.status.is_exact(),r.lower_s,r.upper_s)
}

#[test]
fn consistent_closure_boundary_across_public_replays() {
    let t0 = 1.0 - 2.0f64.powi(-48);
    let b = 59.0_f64.next_down();
    let ex = example(vec![vec![1],vec![]],vec![1.,1.],0,0.,b);
    let cg=CertifiedTdspGraph::from_expost(&ex).unwrap();
    let p=&[0,1];
    let old=ex.replay_path(p,0,1,t0,PathDomain::SimpleCell).unwrap();
    let new=cg.replay_path(p,0,1,t0,PathDomain::SimpleCell).unwrap();
    println!("legacy entry={:.17}, compiled entry={:.17}, legacy cost={old}, compiled cost={new}",ex.through(0,t0),b+1.);
    assert_eq!(solve(&cg,1,t0),(true,new,new));
    assert_eq!(new, ((b+1.)+1.+100.)-t0);
    assert_eq!(old,new,"public replay APIs disagree on the same feasible path");
}

fn four_cells() -> ExPostGraph {
    example(vec![vec![1,2],vec![3],vec![1],vec![]],vec![1.,1.,59.,1.],3,61.,200.)
}

#[test]
fn rebuilt_graph_control() {
    let mut ex=four_cells();
    ex.windows[3].clear();
    ex.n_windows=0;
    let cg=CertifiedTdspGraph::from_expost(&ex).unwrap();
    assert!(!cg.all_fifo);
    assert_eq!(solve(&cg,3,0.),(true,62.,62.));
}

#[test]
fn changing_public_closures_must_not_leave_a_stale_certificate() {
    let mut cg=CertifiedTdspGraph::from_expost(&four_cells()).unwrap();
    assert!(cg.all_fifo);
    // Deliberately exercise an exposed field, outside the immutable graph contract.
    cg.closures[3].clear();
    let cost=|p:&[usize]| cg.replay_path(p,0,3,0.,PathDomain::SimpleCell).unwrap();
    let short=cost(&[0,1,3]);
    let detour=cost(&[0,2,1,3]);
    println!("cached all_fifo={}, direct={short}, detour={detour}",cg.all_fifo);
    let best=short.min(detour);
    assert_eq!(best,62.);
    let (exact,l,u)=solve(&cg,3,0.);
    assert!(l<=best && best<=u && (!exact || u==best),"certificate excludes a feasible optimum");
}
