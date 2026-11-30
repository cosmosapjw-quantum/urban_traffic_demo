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
fn advance(v:R,u:R,h:R,dr:R,t:R)->(R,R){
 let z=r(1)+t/r(2);let y0=v/z;let yu=(v+t*u/r(2))/z;
 let yg=(v+t*(h+dr/r(2))/r(8))/(z+t*t/r(16));
 let y=yg.max(y0).min(yu).min(v+t);
 (t*y,r(2)*y-v)
}
fn main(){
 let mut cases=0u64;let mut mono=0u64;let mut branches=[0u64;3];
 for uu in 1..=16{for vv in 0..=uu{for hh in 2*vv..=80{for rr in [0,1,4,8,16]{
  let u=R::new(uu,4);let v=R::new(vv,4);let h=R::new(hh,4);let dr=R::new(rr,4);
  let mut prev=r(0);
  for d in [64,32,16,8,4]{
   let t=R::new(1,d);let (dx,v1)=advance(v,u,h,dr,t);let y=(v+v1)/r(2);
   let hm=h+dr/r(2)-dx/r(2);let a=(v1-v)/t;
   let w=(hm/r(4)).max(r(0)).min(u);
   assert_eq!(a,(w-y).max(r(-4)).min(r(2)));
   assert!(v1>=r(0)&&v1<=u&&dx>=r(0)&&dx<=t*u&&hm>=r(0));
   let h0=h-r(2)*v;let h1=h+dr-dx-r(2)*v1;
   assert!(h1>=r(0)&&(r(1)+t/r(4))*h1>=(r(1)-t/r(4))*h0+dr);
   assert!(dx>=prev);prev=dx;mono+=1;
   let (dx2,_)=advance(v,u,h,dr+R::new(1,4),t);assert!(dx2>=dx);
   branches[if a==r(2){0}else if w==u{1}else{2}]+=1;
   cases+=1;
  }
 }}}}
 println!("{{\"exact_cases\":{cases},\"duration_monotonicity\":{mono},\"leader_increment_monotonicity\":{cases},\"cap_free_gap_cases\":{:?}}}",branches);
}
