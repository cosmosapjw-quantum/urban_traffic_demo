//! E8 bounded approximate resident-stock remap; never the default law.
use super::*;
const MAX_HEADS:usize=32;
const MAX_KEYS:usize=4096;
const ENTRY_SPAN:f64=10.;
const MASS:f64=0.020;
#[derive(Default,Debug)]
pub(super) struct Audit{
    pub groups:usize,pub input_rows:usize,pub output_rows:usize,pub retired_packets:usize,
    pub max_group_mass:f64,pub max_span:f64,pub max_mass_residual:f64,pub max_birth_residual:f64,
    pub mass_delay:f64,
}
pub(super) struct Allocation{pub base:usize,pub added:usize,pub limit:Option<usize>}
pub(super) fn coalesce(_q:&mut Vec<Packet>,_alloc:&mut Allocation,_audit:&mut Audit)->CoreResult<()> {
    // RED: original resident path has no nonpoint coalescence.
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    fn p(target:f64,a:f64,b:f64,m:[f64;2])->Packet{
        Packet{target,parts:PacketParts::Uniform{a:PackedTime::new(Some(a)).unwrap(),b:PackedTime::new(Some(b)).unwrap(),rows:Arc::new(vec![
            CorePart{tag:1,offset:0,mass:m[0],birth:m[0]*2.},
            CorePart{tag:2,offset:1,mass:m[1],birth:m[1]*3.}])}}
    }
    fn allocation()->Allocation{Allocation{base:0,added:0,limit:Some(10_000_000)}}
    #[test]fn e8_nonpoint_resident_reduces_actual_rows_and_preserves_marks(){
        let mut q=vec![p(10.,1.,2.,[0.001,0.002]),p(10.,2.,3.,[0.002,0.001]),p(11.,3.,4.,[0.001,0.002])];
        let mut audit=Audit::default();
        coalesce(&mut q,&mut allocation(),&mut audit).unwrap();
        assert_eq!(q.len(),2,"same-target nonpoint resident stock must actually shrink");
        assert_eq!(q[0].target,10.);
        let rows=q[0].parts.iter().collect::<Vec<_>>();
        assert_eq!(rows.len(),2);assert_eq!((rows[0].tag,rows[0].offset),(1,0));assert_eq!((rows[1].tag,rows[1].offset),(2,1));
        assert_eq!(rows[0].mass,0.003);assert_eq!(rows[1].mass,0.003);
        assert_eq!(rows[0].birth,0.006);assert!((rows[1].birth-0.009).abs()<1e-17);
        assert!(rows.iter().all(|r|r.a.unwrap()==3.&&r.b.unwrap()==3.));
        assert_eq!(audit.input_rows,4);assert_eq!(audit.output_rows,2);
        assert_eq!(q[1].target,11.);
    }
    #[test]fn e8_protects_mass_time_target_and_key_order(){
        let mut q=vec![p(10.,0.,1.,[0.01,0.01]),p(10.,1.,2.,[0.001,0.002]),p(11.,2.,3.,[0.001,0.002]),p(11.,13.,14.,[0.001,0.002])];
        let mut a=Audit::default();coalesce(&mut q,&mut allocation(),&mut a).unwrap();assert_eq!(q.len(),4);assert_eq!(a.groups,0);
        let mut q=vec![p(10.,1.,2.,[0.001,0.002]),p(10.,2.,3.,[0.001,0.002])];
        let mut a=Audit::default();let mut budget=Allocation{base:0,added:0,limit:Some(1)};
        assert!(coalesce(&mut q,&mut budget,&mut a).is_err());assert_eq!(q.len(),2);
    }
}
