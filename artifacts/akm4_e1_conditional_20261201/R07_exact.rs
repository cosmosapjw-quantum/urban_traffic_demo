use std::ops::{Add,Sub,Mul,Div};
use std::cmp::Ordering;
#[derive(Clone,Copy,Debug,Eq,PartialEq)]struct R(i128,i128);
fn gcd(mut a:i128,mut b:i128)->i128{a=a.abs();b=b.abs();while b!=0{let t=a%b;a=b;b=t;}a}
impl R{fn new(a:i128,b:i128)->Self{assert!(b!=0);let g=gcd(a,b);let s=b.signum();Self(s*a/g,s*b/g)}}
impl Ord for R{fn cmp(&self,b:&Self)->Ordering{(self.0*b.1).cmp(&(b.0*self.1))}}
impl PartialOrd for R{fn partial_cmp(&self,b:&Self)->Option<Ordering>{Some(self.cmp(b))}}
impl Add for R{type Output=Self;fn add(self,b:Self)->Self{Self::new(self.0*b.1+b.0*self.1,self.1*b.1)}}
impl Sub for R{type Output=Self;fn sub(self,b:Self)->Self{Self::new(self.0*b.1-b.0*self.1,self.1*b.1)}}
impl Mul for R{type Output=Self;fn mul(self,b:Self)->Self{Self::new(self.0*b.0,self.1*b.1)}}
impl Div for R{type Output=Self;fn div(self,b:Self)->Self{Self::new(self.0*b.1,self.1*b.0)}}
fn r(x:i128)->R{R(x,1)}
fn floor(a:R)->i128 {a.0.div_euclid(a.1)}
fn low(x:R,b:R)->R{if b==r(0){x}else{r(floor(x/b))*b}}
fn response(w:R,e:R)->R{
 if e==r(0){return w}
 let k=r(floor(w/e))*e;
 k+(r(2)*(w-k)-e).max(r(0))
}
fn midpoint(v:R,u:R,c:R,t:R,e:R)->R{
 let z=r(1)+t/r(2);let alpha=t/r(8);
 let y0=v/z;let yu=(v+t*u/r(2))/z;
 if c-alpha*y0<=r(0){return y0}
 if c-alpha*yu>=u{return yu.min(v+t)}
 if e==r(0){return ((v+t*c/r(2))/(z+t*alpha/r(2))).min(v+t)}
 let count=floor(u/e)*2;
 for j in 0..count{
  let a=r(j)*e/r(2);let b=r(j+1)*e/r(2);
  let s=if j%2==0{r(0)}else{r(2)};
  let intercept=response(a,e)-s*a;
  let y=(v+t*(s*c+intercept)/r(2))/(z+t*s*alpha/r(2));
  let w=c-alpha*y;
  if w>=a && w<=b{return y.min(v+t)}
 }
 panic!("no exact branch")
}
fn main(){
 let(mut cases,mut monotone,mut perturbation)=(0u64,0u64,0u64);
 for uu in [2,3,4] {let u=r(uu);
  for vv in 0..=4*uu{let v=R::new(vv,4);
   for hh in (2*vv..=64).step_by(3){let h=R::new(hh,4);
    for rr in [0,1,4,16]{let dr=R::new(rr,4);
     let x=R::new(-3,8);let rear=x+h;
     for b in [r(0),R::new(1,2),R::new(1,8)]{
      for e in [r(0),r(1),R::new(1,4)]{
       let c=(low(rear,b)+low(rear+dr,b)-r(2)*x)/r(8);
       let mut previous=r(0);
       for den in [64,16,8,4]{
        let t=R::new(1,den);
        let y=midpoint(v,u,c,t,e);let dx=t*y;let v1=r(2)*y-v;
        let hm=h+dr/r(2)-dx/r(2);
        let w=response((c-t*y/r(8)).max(r(0)).min(u),e);
        let acc=(v1-v)/t;
        assert_eq!(acc,(w-y).max(r(-4)).min(r(2)));
        assert!(v1>=r(0)&&v1<=u&&hm>=r(0)&&dx>=previous&&dx<=t*u);
        let h0=h-r(2)*v;let h1=h+dr-dx-r(2)*v1;
        assert!((r(1)+t/r(4))*h1>=(r(1)-t/r(4))*h0+dr);
        let exact=midpoint(v,u,(h+dr/r(2))/r(4),t,r(0));
        let eps=b/r(4)+e/r(2);
        assert!(exact>=y && (exact-y)*(r(1)+t/r(2))<=t*eps/r(2));
        let c2=(low(rear,b)+low(rear+dr+R::new(1,4),b)-r(2)*x)/r(8);
        assert!(midpoint(v,u,c2,t,e)>=y);
        previous=dx;cases+=1;monotone+=1;perturbation+=1;
       }
      }
     }
    }
   }
  }
 }
 println!("{{\"exact_conditional_cases\":{cases},\"duration_and_rear_monotonicity\":{monotone},\"local_perturbation_bounds\":{perturbation}}}");
}
