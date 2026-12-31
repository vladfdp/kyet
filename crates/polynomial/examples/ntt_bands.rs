//! Factor the upper byte out of bands of 64 consecutive radix-four blocks.
//!
//! The experiment uses one zero-shift Tower64 or Tower128 polynomial on
//! the Cantor domain. See reports/additive-ntt/split.md for the schedules.

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[path = "ntt_bands/leaf.rs"]
mod leaf;

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[path = "ntt_subfield/kernel.rs"]
#[allow(dead_code)]
mod kernel;

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[path = "ntt_bands/packed.rs"]
mod packed;

#[cfg(all(
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
fn run(m: usize, rounds: usize, reverse: bool) {
    use kyet_field::{Binary64, Binary128, Field, Tower64, Tower128};
    use kyet_polynomial::AdditiveNtt;
    use packed::{Bands, Mode};
    use std::{hint::black_box, time::Instant};

    let mut modes = if m <= 8 {
        vec!["leaf", "leaf4", "leaf8", "leaf16"]
    } else {
        vec!["Direct", "Cached", "Shared"]
    };
    if m == 9 {
        modes.extend(["Tail", "Triple"]);
    }
    if reverse {
        modes.reverse();
    }
    macro_rules! field {
        ($f:ty,$t:ty,$fast:ty,$leaf:ty,$apply:ident,$bits:literal) => {{
            let mut rng = 0xb362_8c74_26e1_2de3_f392_e1e4_2b4d_67e7u128;
            let source = (0..1 << m)
                .map(|_| {
                    rng ^= rng >> 14;
                    rng ^= rng << 19;
                    rng ^= rng >> 9;
                    <$t>::from_bits(rng as _).unwrap()
                })
                .collect::<Vec<_>>();
            let mut expected = source.clone();
            let plan = AdditiveNtt::<$f>::cantor(m, <$f>::ZERO).unwrap();
            plan.forward_tower(&mut expected, &mut vec![<$f>::ZERO; source.len()])
                .unwrap();
            let mut fast = <$fast>::new(m, <$f>::ZERO);
            let mut test = source.clone();
            fast.forward_tower(&mut test);
            assert_eq!(test, expected);
            for &mode in &modes {
                let compare = |bytes: usize, setup: u128, transform: &mut dyn FnMut(&mut [$t])| {
                    let mut fast = <$fast>::new(m, <$f>::ZERO);
                    let mut test = source.clone();
                    transform(&mut test);
                    assert_eq!(test, expected, "{mode} at {m}");
                    let count = (65536 / source.len()).max(1);
                    for i in 0..rounds {
                        let mut times = [0.0; 2];
                        let first = usize::from(reverse) ^ (i & 1);
                        let mut result = source.clone();
                        let mut base = |v: &mut [$t]| fast.forward_tower(v);
                        for who in [first, first ^ 1] {
                            test.copy_from_slice(&source);
                            let call: &mut dyn FnMut(&mut [$t]) =
                                if who == 0 { &mut base } else { &mut *transform };
                            let t = Instant::now();
                            for _ in 0..count {
                                call(black_box(&mut test));
                            }
                            times[who] = t.elapsed().as_nanos() as f64 / count as f64;
                            if who == first {
                                result.copy_from_slice(&test);
                            } else {
                                assert_eq!(test, result);
                            }
                        }
                        println!(
                            "{}\t{}\t0\t{mode}\t{}\t{setup}\t{i}\t{first}\t{}\t{}",
                            $bits,
                            source.len(),
                            bytes,
                            times[0],
                            times[1]
                        );
                    }
                };
                let begin = Instant::now();
                if m <= 8 {
                    if size_of_val(&*source)
                        < match mode {
                            "leaf4" => 64,
                            "leaf8" => 128,
                            "leaf16" => 256,
                            _ => 0,
                        }
                    {
                        continue;
                    }
                    let alt = <$leaf>::new(m, <$f>::ZERO);
                    let ns = begin.elapsed().as_nanos();
                    match mode {
                        "leaf4" => compare(alt.bytes(), ns, &mut |v| alt.fixed::<4>(v)),
                        "leaf8" => compare(alt.bytes(), ns, &mut |v| alt.fixed::<8>(v)),
                        "leaf16" => compare(alt.bytes(), ns, &mut |v| alt.fixed::<16>(v)),
                        _ => compare(alt.bytes(), ns, &mut |v| alt.forward_tower(v)),
                    }
                } else {
                    let alt = Bands::new(
                        m,
                        match mode {
                            "Shared" => Mode::Shared,
                            "Tail" => Mode::Tail,
                            "Triple" => Mode::Triple,
                            "Direct" => Mode::Direct,
                            "Cached" => Mode::Cached,
                            _ => unreachable!(),
                        },
                    );
                    compare(alt.bytes(), begin.elapsed().as_nanos(), &mut |v| {
                        alt.$apply(v)
                    });
                }
            }
        }};
    }
    field!(
        Binary64,
        Tower64,
        kernel::Plan64,
        leaf::Plan64,
        forward64,
        64
    );
    field!(
        Binary128,
        Tower128,
        kernel::Plan128,
        leaf::Plan128,
        forward128,
        128
    );
}

fn main() {
    #[cfg(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    ))]
    {
        let mut args = std::env::args().skip(1);
        let rounds = args.next().map(|x| x.parse().unwrap()).unwrap_or(15);
        let reverse = args.next().as_deref() == Some("reverse");
        let mut sizes = (2..=16).collect::<Vec<_>>();
        if reverse {
            sizes.reverse();
        }
        println!(
            "bits\tpoints\tshifted\tmethod\tbytes\tsetup_ns\tround\tcandidate_first\tfast_ns\tcandidate_ns"
        );
        for m in sizes {
            run(m, rounds, reverse);
        }
    }
    #[cfg(not(all(
        target_arch = "aarch64",
        target_feature = "neon",
        target_endian = "little"
    )))]
    eprintln!("This experiment needs little-endian AArch64 with NEON.");
}

#[cfg(all(
    test,
    target_arch = "aarch64",
    target_feature = "neon",
    target_endian = "little"
))]
#[test]
fn bands_agree() {
    for m in 2..=16 {
        run(m, 0, false);
    }
}
