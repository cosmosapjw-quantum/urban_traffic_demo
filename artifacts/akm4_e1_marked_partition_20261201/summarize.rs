// Read-only receipt summary with independent cardinality and cross-run checks.
use serde_json::{Value,json};
use std::{fs,path::Path};
fn read(p:impl AsRef<Path>)->Value{serde_json::from_slice(&fs::read(p).unwrap()).unwrap()}
fn n(v:&Value)->u64{v.as_u64().unwrap()}
fn stats(groups:&[Value],key:&str,dens:&[(u64,u64)])->Vec<Value>{
    dens.iter().map(|&(lo,hi)|{
        let mut cdf=0;let mut rank=0;let mut common=0;let mut p95_pass=0;let mut p95_undefined=0;
        let mut max_p95=0f64;let mut max_raw=0f64;let mut lower_fail=0;let mut owner_stamp_changes=0;let mut max_ticks=0u64;
        let mut cases=Vec::new();
        for g in groups {
            let rows=g[key].as_array().unwrap();
            let row=rows.iter().find(|r|n(&r["coarse_den"])==lo&&n(&r["fine_den"])==hi).unwrap();
            let o=&row["observers"];
            assert_eq!(o["unmatched"],0);
            let c=o["cdf_pass"]==true;let r=o["raw_rank_flux_pass"]==true;
            cdf+=usize::from(c);rank+=usize::from(r);common+=usize::from(o["common_quarter_rank_flux_pass"]==true);
            match o["p95_pass"].as_bool(){Some(true)=>p95_pass+=1,Some(false)=>{},None=>p95_undefined+=1}
            if let Some(x)=o["matched_p95_s"].as_f64(){max_p95=max_p95.max(x)}
            let raw=o["raw_rank_flux_sup"].as_array().unwrap().iter().map(|x|x.as_f64().unwrap()).fold(0.,f64::max);
            let lower=row["jump_witness"]["lower_bound"].as_array().unwrap().iter().map(|x|x.as_f64().unwrap()).fold(0.,f64::max);
            assert!(lower<=raw+1e-15);max_raw=max_raw.max(raw);lower_fail+=usize::from(lower>0.001);
            let mut diff=0;let mut ticks=0u64;
            let done:Vec<&Value>=if key=="adjacent" {row["stamps"].as_array().unwrap().iter().map(|x|&x["done"]).collect()} else {row["matched_done_ticks"].as_array().unwrap().iter().collect()};
            for x in done{
                match (x[0].as_u64(),x[1].as_u64()){
                    (Some(a),Some(b))=>{diff+=usize::from(a!=b);ticks=ticks.max(a.abs_diff(b));}
                    (None,None)=>{},
                    _=>panic!("censor mismatch"),
                }
            }
            owner_stamp_changes+=diff;max_ticks=max_ticks.max(ticks);
            cases.push(json!({"case":g["case"],"cdf":c,"raw_rank":r,"done_timestamp_changes":diff,"max_done_tick_difference":ticks,"p95_s":o["matched_p95_s"],"raw_rank_sup":raw,"jump_bound":lower}));
        }
        json!({"pair":[lo,hi],"cases":groups.len(),"cdf_pass":cdf,"raw_rank_pass":rank,"common_quarter_diagnostic_pass":common,"p95_pass":p95_pass,"p95_undefined":p95_undefined,"p95_fail":groups.len()-p95_pass-p95_undefined,"max_p95_s":max_p95,"max_raw_rank_sup":max_raw,"cases_jump_lower_bound_exceeds_gate":lower_fail,"owner_done_timestamp_changes":owner_stamp_changes,"max_done_tick_difference":max_ticks,"by_case":cases})
    }).collect()
}
fn main(){
    let a=Path::new("artifacts/akm4_e1_marked_partition_20261201");
    let main=read(a.join("MATRIX4.json"));
    let shadow=read(a.join("SHADOW_MATRIX.json"));
    let fine=read(a.join("FINE_REFERENCE.json"));
    assert_eq!(main["rank_consumer"],"partition4_primary_with_1_2_exact_projection_checks");
    assert!(main["groups"]==shadow["groups"],"primary and shadow scientific receipts differ");
    assert_eq!(fs::read(a.join("MATRIX4.json")).unwrap(),fs::read(a.join("MATRIX1.json")).unwrap());
    let groups=main["groups"].as_array().unwrap();let fg=fine["groups"].as_array().unwrap();
    assert_eq!(groups.len(),6);assert_eq!(fg.len(),6);
    let mut arms=0;let mut steps=0;let mut cell_updates=0;let mut stock_checks=0;let mut face_checks=0;let mut projection_checks=0;let mut primary_internal_transfers=0;
    for(g,f) in groups.iter().zip(fg){
        assert_eq!(g["case"],f["case"]);
        let runs=g["runs"].as_array().unwrap();
        assert_eq!(runs.len(),4);assert_eq!(runs[3]["den"],1024);
        assert_eq!(runs[3]["receipt_sha256"],f["runs"][0]["receipt_sha256"]);
        for run in runs{
            assert_eq!(run["same_den_receipt_bytes"],true);
            arms+=1;steps+=n(&run["work"]["steps"]);
            let parts=run["spatial_partitions"].as_array().unwrap();assert_eq!(parts.len(),3);
            for (i,p) in parts.iter().enumerate(){
                assert_eq!(n(&p["cells"]),[1,2,4][i]);
                let audit=&p["audit"];
                assert_eq!(audit["commits"],run["work"]["steps"]);
                cell_updates+=n(&audit["owner_cell_updates"]);stock_checks+=n(&audit["stock_checks"]);
                face_checks+=n(&audit["face_increments"]);projection_checks+=n(&audit["marked_span_checks"]);
            }
            assert_eq!(parts[0]["audit"]["peak_total_rank"],parts[2]["audit"]["peak_total_rank"]);
            primary_internal_transfers+=n(&parts[2]["audit"]["internal_transferred_rank"]);
        }
    }
    assert_eq!(arms,24);
    let summary=json!({"same_den_receipt_byte_matches":arms,"spatial_consumers":arms*3,"physical_commits":steps,
        "owner_cell_updates_all_partitions":cell_updates,"stock_checks_all_partitions":stock_checks,
        "face_increments_all_partitions":face_checks,"nonempty_marked_span_union_checks_all_partitions":projection_checks,
        "internal_rank_transfers_primary_four_cells_sum_over_distinct_arms":primary_internal_transfers,
        "reference_1024_receipt_hash_matches":6,"worker_1_4_byte_match":true,"primary_shadow_group_identity":true,
        "free":main["free"],"adjacent_matrix":stats(groups,"adjacent_ordered_reference",&[(16,64),(64,256),(256,1024)]),
        "adjacent_fine":stats(fg,"adjacent",&[(1024,4096),(4096,16384)]),
        "scope":"Counts refer to executed finite fixtures and separate partition consumers; no full-city or lossy closure credit."});
    fs::write(a.join("SUMMARY.json"),serde_json::to_vec_pretty(&summary).unwrap()).unwrap();
    println!("{}",json!({"same_den":arms,"steps":steps,"owner_cell_updates":cell_updates,"stock_checks":stock_checks,"face_checks":face_checks,"marked_span_checks":projection_checks,
      "gates":summary["adjacent_matrix"].as_array().unwrap().iter().chain(summary["adjacent_fine"].as_array().unwrap()).map(|r|json!({"pair":r["pair"],"cdf":r["cdf_pass"],"raw":r["raw_rank_pass"],"p95":r["max_p95_s"],"changed":r["owner_done_timestamp_changes"],"max_ticks":r["max_done_tick_difference"],"jump_gate_fails":r["cases_jump_lower_bound_exceeds_gate"]})).collect::<Vec<_>>() }));
}
