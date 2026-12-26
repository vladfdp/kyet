//! Side-by-side before/after retest, including preparation, use and drop.
use std::hint::black_box;
use std::time::Instant;

fn word(seed: &mut u128) -> u128 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 43;
    *seed
}

macro_rules! comparison {
    ($name:ident,$f:ident) => {
        fn $name(log:usize, workers:usize, shifted:bool, inverse:bool, rounds:usize, rev:bool){
            use old_field::Field as _;
            use new_field::Field as _;
            type Old=old_field::$f;
            type New=new_field::$f;
            let bits=size_of::<New>()*8;
            let n=1<<log;
            macro_rules! plan {
                ($lib:ident,$t:ty)=>{{
                    if shifted {
                        let basis=(0..log).map(|i|<$t>::from_bits(1<<i).unwrap()).collect::<Vec<_>>();
                        $lib::AdditiveNtt::<$t>::new(&basis,<$t>::from_bits(0xdc3a_b9ef_7bc0_3af1_b61a_f05c_c491_db1a_u128 as _).unwrap()).unwrap()
                    }else{
                        $lib::AdditiveNtt::<$t>::cantor(log,<$t>::ZERO).unwrap()
                    }
                }}
            }
            let old=plan!(old_poly,Old);
            let new=plan!(new_poly,New);
            let prev=old.prepare_radix4();
            let next=new.prepare_radix4();
            let mut input=vec![Old::ZERO;n];
            let mut converted=vec![New::ZERO;n];
            let mut reference=input.clone();
            let mut a=input.clone();
            let mut b=converted.clone();
            let mut seed=0x13d5_1ce3_7c9a_eb86_8a56_acda_a6e1_2a6e_u128;
            for step in 0..=rounds{
                for (x,y) in input.iter_mut().zip(&mut converted) {
                    let v=word(&mut seed);
                    *x=Old::from_bits(v as _).unwrap();
                    *y=New::from_bits(v as _).unwrap();
                }
                reference.copy_from_slice(&input);
                if inverse{old.inverse(&mut reference).unwrap()}else{old.forward(&mut reference).unwrap()}
                let mut tests=if workers==1{vec!["warm","setup","oneshot"]}else{vec!["parallel"]};
                if step%2==1 {tests.reverse();}
                for test in tests{
                    for pos in 0..2 {
                        let first=(step%2==0)^rev;
                        let before=(pos==0)==first;
                        macro_rules! measure {
                            ($data:ident,$src:ident,$domain:ident,$prepared:ident,$parallel:ident,$lib:ident,$ty:ty)=>{{
                                $data.copy_from_slice(&$src);
                                let v=black_box(&mut $data[..]);
                                let time=Instant::now();
                                match test {
                                    "warm"=>if inverse{$prepared.inverse(v).unwrap()}else{$prepared.forward(v).unwrap()},
                                    "setup"=>drop(black_box(black_box(&$domain).prepare_radix4())),
                                    "oneshot"=>{
                                        let owner=plan!($lib,$ty);
                                        let prepared=owner.prepare_radix4();
                                        if inverse{prepared.inverse(v).unwrap()}else{prepared.forward(v).unwrap()}
                                        drop(black_box(prepared));
                                        drop(black_box(owner));
                                    }
                                    "parallel"=>if inverse{$parallel.inverse_parallel(v).unwrap()}else{$parallel.forward_parallel(v).unwrap()},
                                    _=>unreachable!()
                                }
                                let ns=time.elapsed().as_nanos();
                                if test!="setup"{
                                    assert!(v.iter().zip(&reference).all(|(x,y)|x.to_bits()==y.to_bits()));
                                }
                                ns
                            }}
                        }
                        let (version,ns)=if before{
                            ("before", measure!(a,input,old,prev,old,old_poly,Old))
                        }else{
                            ("after", measure!(b,converted,new,next,next,new_poly,New))
                        };
                        if step>0{
                            println!("{bits}\t{log}\t{workers}\t{}\t{}\t{}\t{step}\t{test}\t{pos}\t{version}\t{ns}", u8::from(shifted),u8::from(inverse),u8::from(rev));
                        }
                    }
                }
            }
        }
    }
}
comparison!(small, Binary64);
comparison!(large, Binary128);

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let get = |i: usize| args[i].parse::<usize>().unwrap();
    let workers = get(0);
    let rounds = get(1);
    let rev = get(2) != 0;
    let shape = &args[3];
    let mut cases = Vec::new();
    for bits in [64, 128] {
        for inv in [false, true] {
            let sizes: &[usize] = match shape.as_str() {
                "wide" => &[19, 20, 21],
                "main" => &[20],
                "near" => &[12, 14, 15, 16, 18],
                _ => panic!("expected wide, main or near"),
            };
            for &log in sizes {
                for shifted in [false, true] {
                    if shifted && log != 20 && log != 15 {
                        continue;
                    }
                    cases.push((bits, log, inv, shifted));
                }
            }
        }
    }
    if rev {
        cases.reverse()
    }
    println!(
        "bits\tlog_rows\tworkers\tbit_directions_shifted\tinverse\treverse\tround\tmode\tposition\tversion\tns"
    );
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap();
    pool.install(|| {
        for (bits, log, inv, shifted) in cases {
            let bench = if bits == 64 { small } else { large };
            bench(log, workers, shifted, inv, rounds, rev);
        }
    });
}
