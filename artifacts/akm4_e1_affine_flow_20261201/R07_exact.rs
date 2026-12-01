// Independent finite arithmetic, no MetroFlow imports. A4=4*A.
fn main() {
    let mut cases=0u64; let mut powers=0u64;
    for code in 0..64 {
        let modes: [usize;3]=std::array::from_fn(|i|(code>>(2*i))&3);
        let mut a=[[0i64;6];6];
        for i in 0..3 {
            a[2*i][2*i+1]=4;
            if modes[i]>0 {a[2*i+1][2*i+1]=-4;}
            if modes[i]>=2 {a[2*i+1][2*i]=-1;}
            if modes[i]==3 && i>0 {a[2*i+1][2*(i-1)]=1;}
        }
        assert!(a.iter().all(|r|r.iter().map(|x|x.abs()).sum::<i64>()<=6));
        for n in 0..729usize {
            let mut q=n;
            let f:[i64;6]=std::array::from_fn(|_|{let x=[-4,0,4][q%3];q/=3;x});
            let mut v=f;
            for k in 1..=12 {
                let dense:[i64;6]=std::array::from_fn(|i|(0..6).map(|j|a[i][j]*v[j]).sum());
                let mut sparse=[0;6];
                for i in 0..3 {
                    sparse[2*i]=4*v[2*i+1];
                    sparse[2*i+1]=match modes[i]{0=>0,1=>-4*v[2*i+1],2=>-4*v[2*i+1]-v[2*i],_=>-4*v[2*i+1]-v[2*i]+if i>0{v[2*(i-1)]}else{0}};
                }
                assert_eq!(dense,sparse);
                assert!(dense.iter().all(|x|x.abs()<=4*6i64.pow(k)));
                v=dense;powers+=1;
            }
            cases+=1;
        }
    }
    let numerator=3i128.pow(12)*112;
    let denominator=8i128.pow(12)*(1..=13i128).product::<i128>()*109;
    assert!(numerator*100_000_000_000_000_000_000i128<=127611*denominator);
    let mut analytic=0;
    let mut max_error=0f64;
    for h0 in [0.125f64,1.,2.,8.] {
        for den in [4,8,16,64,256] {
            let t=1./den as f64;
            let mut x=[-h0,0.];let mut c=[0.,h0*t/4.];
            for k in 1..=12 {
                x[0]+=c[0];x[1]+=c[1];
                c=[t*c[1]/(k+1)as f64,t*(-0.25*c[0]-c[1])/(k+1)as f64];
            }
            let expect=[-h0*(1.+t/2.)*(-t/2.).exp(), h0*t/4.*(-t/2.).exp()];
            let err=(x[0]-expect[0]).abs().max((x[1]-expect[1]).abs());
            assert!(err<=2e-14);max_error=max_error.max(err);analytic+=1;
        }
    }
    println!("{{\"matrix_cases\":{cases},\"exact_power_checks\":{powers},\"tail_rational_bound\":true,\"analytic_stationary_cases\":{analytic},\"max_analytic_error\":{max_error}}}");
}
