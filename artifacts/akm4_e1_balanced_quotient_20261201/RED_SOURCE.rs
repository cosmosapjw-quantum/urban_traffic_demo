use super::*;
fn period(word:&[usize])->usize {word.len()}
#[derive(Default)]
struct Audit {groups:usize, frozen:usize}
fn trial(c:&Context,p:&Points,dt:f64,a:&mut Audit)->Res<Points>{
    a.groups=8;
    Ok(rk(c,p,dt))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn balanced_ring_must_contract_pair_b_period(){
        let w=[0,0,0,1,0,1,1,1].repeat(4);
        assert_eq!(period(&w),8,"pair_b requires a deeper successor quotient, not singleton states");
    }
    #[test]
    fn balanced_open_must_eliminate_stationary_chain_and_preserve_state(){
        let s=initial(Case::Closed,256).unwrap();
        let p=s.points();let c=context(&s);
        let mut a=Audit::default();
        let x=trial(&c,&p,1./256.,&mut a).unwrap();
        assert_eq!(x,rk(&c,&p,1./256.));
        assert_eq!(a.groups,0,"contact chain anchored at the wall must allocate no active dynamic group");
        assert_eq!(a.frozen,8);
    }
}
