//! Paired timing of the final public affine plans, including separate setup measurements.
use kyet_field::{Binary64, Binary128, Field};
use kyet_polynomial::AdditiveNtt;
use std::{hint::black_box, time::Instant};

fn main() {
    let reverse = std::env::args().nth(1).as_deref() == Some("reverse");
    println!(
        "bits\tpoints\tshifted\tmethod\tbytes\tsetup_ns\tround\tcandidate_first\tkyet_ns\tcandidate_ns"
    );
    macro_rules! field{
        ($f:ty,$bits:literal)=>{{
            let word=|i:u128|<$f>::from_bits(i as _).unwrap();
            let mut cases=[(8,1),(12,1),(12,3),(12,8),(16,1),(16,8),(20,1)];
            if reverse{cases.reverse();}
            for (m,width) in cases{
                let mut seed=0x14379005e9acfc580123456789abcdefu128;
                let data=(0..width<<m).map(|_|{
                    seed^=seed>>14;seed^=seed<<19;seed^=seed>>9;
                    word(seed)
                }).collect::<Vec<_>>();
                let shifted=word(0x651eab56cf069e25c9ed983ac34e2643);
                let mut domains=vec![("cantor",AdditiveNtt::<$f>::cantor(m,<$f>::ZERO).unwrap())];
                if width==1 && m<=16 {
                    let directions=(0..m).map(|i|word(1<<i)).collect::<Vec<_>>();
                    domains.push(("bits",AdditiveNtt::new(&directions,shifted).unwrap()));
                }
                for (kind,plan) in domains{
                    let mut preparation=[0;7];
                    for ns in &mut preparation{
                        let start=Instant::now();
                        let p=black_box(&plan).prepare_radix4();
                        *ns=start.elapsed().as_nanos();
                        black_box(p);
                    }
                    preparation.sort();
                    let p=plan.prepare_radix4();
                    let mut x=data.clone();
                    let mut y=data.clone();
                    for direction in ["forward","inverse"]{
                        for round in 0..10{
                            let first=usize::from(reverse)^(round&1);
                            let mut times=[0;2];
                            for k in [first,first^1]{
                                let v=if k==0 {&mut x}else{&mut y};
                                v.copy_from_slice(&data);
                                let start=Instant::now();
                                match (k,direction){
                                    (0,"forward")=>plan.forward_batch(black_box(v),width),
                                    (0,_)=>plan.inverse_batch(black_box(v),width),
                                    (_,"forward")=>p.forward_batch(black_box(v),width),
                                    _=>p.inverse_batch(black_box(v),width),
                                }.unwrap();
                                times[k]=start.elapsed().as_nanos();
                            }
                            assert_eq!(x,y);
                            if round>0{
                                println!("{}\t{}\t{}\t{kind}-{direction}-{width}\t{}\t{}\t{}\t{first}\t{}\t{}",
                                    $bits,plan.size(),usize::from(!plan.shift().is_zero()),2*(plan.size()/3)*size_of::<$f>(),
                                    preparation[3],round-1,times[0],times[1]);
                            }
                        }
                    }
                }
            }
        }};
    }
    field!(Binary64, 64);
    field!(Binary128, 128);
}
