// Independent receipt/oracle comparisons; no MetroFlow library imports.
use serde_json::{json,Value};
use std::{fs,path::{Path,PathBuf}};
fn read(p:impl AsRef<Path>)->Value{serde_json::from_slice(&fs::read(p).unwrap()).unwrap()}
fn bits(v:&Value)->f64{f64::from_bits(u64::from_str_radix(v.as_str().unwrap(),16).unwrap())}
fn main(){
    let a=PathBuf::from("artifacts/akm4_e1_fallback_native_20261201");
    let expected=read(a.join("C01_PYTHON.json"));
    let native=read(a.join("C06_K06_1_scalar.json"));
    assert_eq!(native,expected);
    assert_eq!(native,read("artifacts/akm3_k06_timetable_20261129/C09_independent.json"));
    let bytes=fs::read(a.join("C06_K06_1_scalar.json")).unwrap();
    for w in [1,2,4] {for m in ["scalar","auto"]{
        assert_eq!(bytes,fs::read(a.join(format!("C06_K06_{w}_{m}.json"))).unwrap());
    }}
    assert_eq!(bytes,fs::read(a.join("C06_FRONTEND.json")).unwrap());
    assert_eq!(fs::read(a.join("C01_FINITE_K06.json")).unwrap(),fs::read(a.join("C06_FINITE_K06.json")).unwrap());
    let coverage=read(a.join("C06_K06_COVERAGE_4_auto.json"));
    assert_eq!(coverage["compatibility"],native);
    assert_eq!(coverage["source_candidate_visits"],153036);
    assert_eq!(coverage["source_cohorts"],153036);
    assert_eq!(coverage["retained_selected_cohorts"],36);
    assert_eq!(coverage["source_mass_q"],240000000000000u64);
    let capture=read(a.join("C06_ORACLE_CAPTURE.json"));
    let target=read("artifacts/akm3_k06_timetable_20261129/C07_matrix.json");
    let requests=capture["requests"].as_array().unwrap();
    assert_eq!(requests.len(),234);
    let grams=coverage["source_freight_grams"].as_array().unwrap();
    assert_eq!(grams.len(),234);
    for (g,r) in grams.iter().zip(requests) {assert_eq!(g["id"],r["id"]);assert_eq!(g["grams"],r["grams"]);}

    let total:u64=requests.iter().map(|x|x["grams"].as_u64().unwrap()).sum();
    assert_eq!(total,1_000_000);
    let mut request_checks=0;
    for arm in target["arms"].as_array().unwrap() {
        let rows=arm["receipt"]["freight"]["rows"].as_array().unwrap();
        assert_eq!(rows.len(),234);
        for(i,row) in rows.iter().enumerate(){assert_eq!(row["request"],requests[i]);request_checks+=1;}
    }
    let registry=&target["arms"][0]["receipt"]["registry"];
    let splits=capture["splits"].as_array().unwrap();
    assert_eq!(splits.len(),12);
    let mut paths=0;
    for(i,split) in splits.iter().enumerate(){
        let group=&registry["groups"][i];
        assert_eq!(split[0],group["hub"]);
        for(j,path) in split[1].as_array().unwrap().iter().enumerate(){
            assert_eq!(path,&group["connections"][j]["path"]);paths+=1;
        }
    }
    let choices=capture["choices"].as_array().unwrap();
    assert_eq!(choices.len(),8);
    for(i,choice) in choices.iter().enumerate(){
        assert_eq!(choice[1],registry["freight_connections"][2*i]["path"]);
        assert_eq!(choice[2],registry["freight_connections"][2*i+1]["path"]);paths+=2;
    }
    let mut decisions=0;let mut min_margin=f64::INFINITY;
    for row in capture["floating_sums"].as_array().unwrap(){
        let mut lo=bits(&row["start"]);let mut hi=lo;
        for term in row["terms"].as_array().unwrap(){
            let x=bits(term);assert!(x.is_finite()&&x>=0.);
            lo=(lo+x).next_down().max(0.);hi=(hi+x).next_up();
        }
        let python=bits(&row["python_sum"]);
        assert!(lo<=python&&python<=hi&&hi.is_finite());
        for threshold in [900.,1800.]{
            assert!(hi<=threshold || lo>threshold,"ambiguous recorded source threshold");
            assert_eq!(python<=threshold,hi<=threshold);
            min_margin=min_margin.min(if hi<=threshold{threshold-hi}else{lo-threshold});
            decisions+=1;
        }
    }
    assert!(decisions>0);
    println!("{}",json!({"status":"VERIFIED_SCOPED","complete_python_semantic_identity":true,
        "native_byte_variants":6,"frontend_native_bytes_equal":true,"prior_finite_audit_unchanged":true,
        "source_cohorts":native["original_cohorts"],"checks":native["checks"],
        "retained_cohorts":coverage["retained_selected_cohorts"],
        "simd_product_batches":coverage["simd_product_batches"],
        "scalar_product_batches":coverage["scalar_product_batches"],
        "native_cost_decisions":coverage["cost_decisions"].as_array().unwrap().len(),
        "native_minimum_certified_cost_margin_s":coverage["minimum_certified_cost_margin_s"],
        "decimal_requests":234,"cargo_request_equalities":request_checks,"oracle_chosen_paths":paths,
        "python_float_sum_threshold_decisions":decisions,"minimum_certified_threshold_margin_s":min_margin,
        "scope":"pinned full auditor and captured unchanged archived decisions, not universal float summation identity"}));
}
