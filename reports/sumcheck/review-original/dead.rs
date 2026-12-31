use kyet_field::{Binary64 as B, Quadratic128 as Q};
use kyet_polynomial::MultilinearEvaluationPolynomial as Mle;
use kyet_sumcheck::{*,Gate::*};
use std::time::Instant;
use std::hint::black_box;

fn main(){
 let mut seed=0xa0433f0b65cdf231u64;
 let mut next=||{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;B::from_bits(seed).unwrap()};
 let mut column=||Mle::from_evaluations((0..1024).map(|_|Q::new(next(),next())).collect()).unwrap();
 let a=column(); let b=column(); let tables=[Table::Extension(&a),Table::Extension(&b)];
 let point:[Q;10]=std::array::from_fn(|_|Q::new(next(),next()));
 let compact=Circuit::new(2,vec![Input(0),Input(1),Add(0,1)],2).unwrap();
 let mut gates=vec![Input(0),Input(1)];
 for i in 0..18{gates.push(Mul(i,i));}
 gates.push(Mul(18,19));gates.push(Add(0,1));let wide=Circuit::new(2,gates,21).unwrap();
 assert_eq!(wide.degree_bound(),1);
 let run=|mode:usize|{
 let mut p=match mode{
   0=>Prover::new(&wide,10,&tables),
   1=>Prover::with_options(&wide,10,&tables,Options{schedule:true,squares:true,..Options::default()},None),
   _=>Prover::new(&compact,10,&tables)
 }.unwrap();
 let mut messages=vec![];
 for &r in &point{messages.push(p.round_polynomial().unwrap());p.bind(r).unwrap();}
 (messages,p.finish().unwrap())};
 let reference=run(2);
 for m in [0,1,2]{assert_eq!(run(m),reference);}
 println!("repeat,mode,reps,ns");
 for repeat in 0..6{for m in if repeat%2==0{[0,1,2]}else{[2,1,0]}{
 let reps=if m==0{1}else{256}; let start=Instant::now();
 for _ in 0..reps{black_box(run(black_box(m)));}
 println!("{repeat},{m},{reps},{}",start.elapsed().as_nanos());}}
}
