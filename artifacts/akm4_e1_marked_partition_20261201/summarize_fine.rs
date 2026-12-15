use serde_json::{Value,json};
use std::{fs,path::Path};
fn read(p:impl AsRef<Path>)->Value {serde_json::from_slice(&fs::read(p).unwrap()).unwrap()}
fn yes(v:&Value,key:&str)->bool {v[key].as_bool().unwrap()}
fn main(){
    let a=Path::new("artifacts/akm4_e1_marked_partition_20261201");
    let r=read(a.join("FINE_REFERENCE.json"));
    let m=read(a.join("FINE_CANDIDATE.json"));
    let rg=r["groups"].as_array().unwrap();
    let mg=m["groups"].as_array().unwrap();
    assert_eq!(rg.len(),6);assert_eq!(mg.len(),6);
    let widths=[(0.125,0.),(0.03125,0.),(0.0078125,0.),(0.,0.25),(0.,0.0625),(0.,0.015625)];
    let mut axes=Vec::new();let mut case_rows=Vec::new();
    let(mut same,mut cdf,mut rank,mut frozen_cdf,mut frozen_rank)=(0,0,0,0,0);
    let(mut steps,mut cell_updates,mut face_checks,mut stock_checks,mut span_checks)=(0,0,0,0,0);
    for (refg,g) in rg.iter().zip(mg){
        assert_eq!(g["case"],refg["case"]);
        let ex=g["exact_runs"].as_array().unwrap();assert_eq!(ex.len(),2);
        for (k,x) in ex.iter().enumerate(){
            let rr=&refg["runs"][k+1];
            assert_eq!(x["den"],rr["den"]);
            assert_eq!(x["receipt_sha256"],rr["receipt_sha256"]);
            assert!(yes(x,"same_den_receipt_bytes"));same+=1;
            let s=x["work"]["steps"].as_u64().unwrap();steps+=s;
            let partitions=x["spatial_partitions"].as_array().unwrap();
            assert_eq!(partitions.len(),3);
            for (j,p) in partitions.iter().enumerate(){
                assert_eq!(p["cells"].as_u64().unwrap(),[1,2,4][j]);
                let a=&p["audit"];
                assert_eq!(a["commits"].as_u64().unwrap(),s);
                cell_updates+=a["owner_cell_updates"].as_u64().unwrap();
                face_checks+=a["face_increments"].as_u64().unwrap();
                stock_checks+=a["stock_checks"].as_u64().unwrap();
                span_checks+=a["marked_span_checks"].as_u64().unwrap();
            }
        }
        let adj=&g["marked_adjacent"];
        assert_eq!(adj,&refg["adjacent"][1]["observers"]);
        cdf+=yes(adj,"cdf_pass") as u64;rank+=yes(adj,"raw_rank_flux_pass") as u64;
        let frozen=&g["fine_vs_frozen_d256"];
        frozen_cdf+=yes(frozen,"cdf_pass") as u64;frozen_rank+=yes(frozen,"raw_rank_flux_pass") as u64;
        case_rows.push(json!({"case":g["case"],"adjacent":adj,"frozen_d256":frozen}));
        assert_eq!(g["axes"].as_array().unwrap().len(),6);
    }
    for (i,(dx,eta)) in widths.iter().enumerate(){
        let(mut ok,mut bad,mut cdf,mut rank,mut ccdf,mut crank,mut ppass,mut undef,mut active,mut eval)=(0,0,0,0,0,0,0,0,0,0);
        let(mut pmax,mut max_loss)=(0.0f64,0.0f64);let mut cases=Vec::new();
        for g in mg {
            let x=&g["axes"][i];
            assert_eq!(x["dx_m"].as_f64().unwrap(),*dx);assert_eq!(x["eta_mps"].as_f64().unwrap(),*eta);
            let audit=&x["response_audit"];
            active+=audit["active_losses"].as_u64().unwrap();eval+=audit["evaluations"].as_u64().unwrap();
            max_loss=max_loss.max(audit["max_target_loss_mps"].as_f64().unwrap());
            if x["status"]=="executed"{
                ok+=1;
                let s=&x["same_den_closure_error"];let f=&x["combined_error"];
                assert_eq!(s["unmatched"],0);assert_eq!(f["unmatched"],0);
                cdf+=yes(s,"cdf_pass") as u64;rank+=yes(s,"raw_rank_flux_pass") as u64;
                ccdf+=yes(f,"cdf_pass") as u64;crank+=yes(f,"raw_rank_flux_pass") as u64;
                if let Some(x)=s["p95_pass"].as_bool(){ppass+=x as u64}else{undef+=1}
                if let Some(x)=s["matched_p95_s"].as_f64(){pmax=pmax.max(x);}
                cases.push(json!({"case":g["case"],"status":"executed","closure":s,"combined":f}));
            }else{
                assert_eq!(x["status"],"failed");bad+=1;cases.push(json!({"case":g["case"],"status":"failed","error":x["error"]}));
            }
        }
        assert!(max_loss<=dx/16.+eta/4.+1e-12);
        axes.push(json!({"dx_m":dx,"eta_mps":eta,"executed":ok,"failed":bad,"closure_cdf_pass":cdf,
            "closure_rank_pass":rank,"combined_cdf_pass":ccdf,"combined_rank_pass":crank,"p95_pass":ppass,"p95_undefined":undef,
            "max_closure_p95_s":pmax,"active_loss_evaluations":active,"evaluations":eval,"max_target_loss_mps":max_loss,"cases":cases}));
    }
    let summary=json!({"scope":"finite exact marked primary consumer plus strict-lower approximate response/context axes; no velocity-state binning or product acceptance",
        "same_den_byte_matches":same,"reference_digest_matches":same,"fine_adjacent_cdf_pass":cdf,"fine_adjacent_rank_pass":rank,
        "fine_vs_frozen_d256_cdf_pass":frozen_cdf,"fine_vs_frozen_d256_rank_pass":frozen_rank,
        "exact_fine_physical_commits":steps,"exact_fine_cell_updates":cell_updates,"exact_fine_face_checks":face_checks,
        "exact_fine_stock_checks":stock_checks,"exact_fine_span_checks":span_checks,"exact_cases":case_rows,"axes":axes});
    fs::write(a.join("FINE_SUMMARY.json"),serde_json::to_vec_pretty(&summary).unwrap()).unwrap();
    println!("{}",json!({"same_den":same,"adjacent_cdf":cdf,"adjacent_rank":rank,"frozen_cdf":frozen_cdf,"frozen_rank":frozen_rank,
    "steps":steps,"cell_updates":cell_updates,"axes":summary["axes"].as_array().unwrap().iter().map(|x|json!({"dx":x["dx_m"],"eta":x["eta_mps"],"ok":x["executed"],"fail":x["failed"],"cdf":x["closure_cdf_pass"],"rank":x["closure_rank_pass"],"combined_cdf":x["combined_cdf_pass"],"combined_rank":x["combined_rank_pass"],"p95":x["max_closure_p95_s"],"active":x["active_loss_evaluations"]})).collect::<Vec<_>>() }));
}
