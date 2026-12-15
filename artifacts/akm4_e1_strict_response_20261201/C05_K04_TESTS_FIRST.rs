// Behavioral specifications written before the complete port.
// This is an archived test source, not independently buildable before module implementation.

#[cfg(test)]
mod tests {
    use super::*;
    fn selected_calendars() -> ([u8; LANES], [u8; LANES]) {
        ([0, 63, 63, 21, 42, 1, 32, 17], [63, 0, 63, 42, 21, 32, 1, 17])
    }
    #[test]
    fn source_sink_storage_and_first_passage() {
        let (a,b)=selected_calendars();
        let h=simulate_scalar(SPECS[0],a,b);
        validate(&h,SPECS[0],a,b).unwrap();
        for t in 0..TIMES {
            assert_eq!(h.0[0][t][0],0,"no source creates no admitted mass");
            assert_eq!(h.0[1][t][0],0,"no source creates no completed mass");
            assert_eq!(h.0[1][t][1],0,"closed sink cannot complete mass");
            assert_eq!(h.0[0][t][1],(2*t as i32).min(18));
        }
        assert_eq!(h.0[1][3][2],0);
        assert_eq!(h.0[1][4][2],2,"entry at t=1 plus forward lag3 exits at t=4");
        assert_eq!(h.0[1][30][2],54);
        assert_eq!(h.0[0][30][2],60);
    }
    #[test]
    fn subdivisions_preserve_complete_boundary_histories() {
        let (a,b)=selected_calendars();
        let base=simulate_scalar(SPECS[0],a,b);
        for spec in &SPECS[1..] {
            let h=simulate_scalar(*spec,a,b);
            validate(&h,*spec,a,b).unwrap();
            assert_eq!(h.0[0],base.0[0]);
            assert_eq!(h.0[spec.k],base.0[1]);
        }
    }
    #[test]
    fn all_scalar_simd_histories_are_identical() {
        if !avx2_available() { return; }
        for batch in 0..BATCHES {
            let (a,b)=calendars(batch);
            for spec in SPECS {
                let scalar=simulate_scalar(spec,a,b);
                let vector=simulate(spec,a,b,true);
                assert_eq!(scalar,vector,"batch={batch},segments={}",spec.k);
            }
        }
    }
    #[test]
    fn frozen_finite_oracle_fields() {
        assert_eq!(audit(1,"scalar").unwrap(),serde_json::json!({
            "status":"VERIFIED_SCOPED",
            "calendar_pairs":4096,"full_storage_pairs":57,
            "chain_cases":12288,"finite_volume_cone_cases":3993,
            "ceil_counterexample":[3,4],"shock_speed":"-5/3"
        }));
    }
    #[test]
    fn worker_and_runtime_dispatch_outputs_are_identical() {
        let scalar=audit(1,"scalar").unwrap();
        for workers in [1,2,4] {
            assert_eq!(scalar,audit(workers,"auto").unwrap());
        }
    }
    #[test]
    fn exact_fv_extremes_and_ceil_witness() {
        assert_eq!(flux6(0,10),0);
        assert_eq!(flux6(10,0),20);
        assert_eq!(fv_scaled(10,0,0,10),(100,300));
        assert_eq!(fv_scaled(0,10,0,10),(200,300));
        assert_eq!(finite_volume_checks().unwrap(),3993);
        assert_eq!(ceil_positive(3,1),3);
        assert_eq!(2*ceil_positive(3,2),4);
        assert_eq!(shock_speed(),"-5/3");
    }
    #[test]
    fn rejects_unregistered_resources_and_modes() {
        for n in [0,3,5,usize::MAX] { assert!(audit(n,"scalar").is_err()); }
        assert!(audit(1,"avx2-forced").is_err());
    }
}
