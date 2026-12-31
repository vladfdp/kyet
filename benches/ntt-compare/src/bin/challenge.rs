//! Serial, paired comparisons on the same normalized Cantor domain.
//!
//! For inverse comparisons use `--inverse --tower --log-rows 9`.
//! Build this binary explicitly with `--bin challenge` and no parallel feature.
//! Each measured round uses identical inputs for every participant. Run with
//! `--reverse` for the mirrored ordering. `--check` only checks one application.
//! On little-endian NEON, `--bytes` challenges 16–256 tower points with Binius64's
//! Rijndael field, counting both changes of byte coordinates on every call.
//! Use `--tiny` for the same comparison on four and eight points.
//! Use `--bands` for the degree-sixteen schedules at 512–65,536 points.

#[cfg(all(
    target_arch = "aarch64",
    target_endian = "little",
    target_feature = "neon"
))]
#[path = "challenge/bytes.rs"]
mod bytes;
#[path = "challenge/candidates.rs"]
mod candidates;
#[path = "challenge/peers.rs"]
mod peers;
#[path = "challenge/tower.rs"]
mod tower;

use std::{hint::black_box, time::Instant};

use kyet_field::{Binary64, Binary128, BinaryField};
use kyet_polynomial::AdditiveNtt;

const SHIFT: u128 = 0x7a23_f09a_3391_ef53_ef28_23e2_24c5_b348;

struct Options {
    profile: String,
    rounds: usize,
    reverse: bool,
    check: bool,
    shifted: bool,
    tower: bool,
    bytes: bool,
    tiny: bool,
    bands: bool,
    wide: bool,
    bits: Option<usize>,
    log_rows: Option<usize>,
    width: Option<usize>,
    cuts: Vec<usize>,
    peers_only: bool,
    inverse: bool,
}

impl Options {
    fn parse() -> Self {
        let mut options = Self {
            profile: "standalone".into(),
            rounds: 10,
            reverse: false,
            check: false,
            shifted: false,
            tower: false,
            bytes: false,
            tiny: false,
            bands: false,
            wide: false,
            bits: None,
            log_rows: None,
            width: None,
            cuts: vec![10],
            peers_only: false,
            inverse: false,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().expect("missing option value");
            match arg.as_str() {
                "--profile" => options.profile = value(),
                "--rounds" => options.rounds = value().parse().unwrap(),
                "--reverse" => options.reverse = true,
                "--check" => options.check = true,
                "--shifted" => options.shifted = true,
                "--tower" => options.tower = true,
                "--bytes" => options.bytes = true,
                "--tiny" => options.tiny = true,
                "--bands" => options.bands = true,
                "--wide" => options.wide = true,
                "--bits" => options.bits = Some(value().parse().unwrap()),
                "--log-rows" => options.log_rows = Some(value().parse().unwrap()),
                "--width" => options.width = Some(value().parse().unwrap()),
                "--cuts" => options.cuts = value().split(',').map(|s| s.parse().unwrap()).collect(),
                "--inverse" => options.inverse = true,
                "--peers-only" => options.peers_only = true,
                _ => panic!("unknown option {arg}"),
            }
        }
        options.bytes |= options.tiny;
        if options.inverse {
            assert!(
                options.tower && !options.bytes && !options.bands && options.log_rows == Some(9),
                "inverse suite requires --tower --log-rows 9"
            );
        }
        if options.bytes || options.bands {
            assert!(!(options.bytes && options.bands), "pick one tower suite");
            assert!(
                !options.shifted,
                "this tower comparison requires zero shift"
            );
            if !cfg!(all(
                target_arch = "aarch64",
                target_endian = "little",
                target_feature = "neon"
            )) {
                panic!("this tower comparison needs little-endian AArch64 NEON");
            }
            options.tower = true;
        }
        assert!(options.rounds > 0);
        assert!(options.bits.is_none_or(|b| [64, 128].contains(&b)));
        assert!(options.width.is_none_or(|w| [1, 8].contains(&w)));
        assert!(
            options
                .log_rows
                .is_none_or(|m| (2..=12).contains(&m) || [16, 20].contains(&m))
        );
        assert!(
            options.cuts.contains(&10),
            "include the upstream default cutoff of 10"
        );
        options.cuts.sort_unstable();
        options.cuts.dedup();
        options
    }
}

#[derive(Clone, Copy, Debug)]
struct Shape {
    log_rows: usize,
    width: usize,
}

impl Shape {
    fn len(self) -> usize {
        self.width << self.log_rows
    }
}

type TimedRun<'a, F> = Box<dyn FnMut(&[F], &[F], usize) -> u128 + 'a>;

struct Runner<'a, F> {
    label: String,
    role: &'static str,
    run: TimedRun<'a, F>,
}

impl<'a, F: BinaryField + 'a> Runner<'a, F> {
    fn new<T>(
        label: impl Into<String>,
        role: &'static str,
        prepare: impl Fn(&[F]) -> T + 'a,
        mut transform: impl FnMut(T) -> T + 'a,
        equal: impl Fn(&T, &[F]) -> bool + 'a,
    ) -> Self {
        let label = label.into();
        let name = label.clone();
        let run = Box::new(move |input: &[F], expected: &[F], repeats| {
            let mut data = prepare(input);
            // The one dynamic dispatch per runner lies outside both timestamps.
            let start = Instant::now();
            for _ in 0..repeats {
                data = black_box(transform(black_box(data)));
            }
            let elapsed = start.elapsed().as_nanos();
            assert!(
                equal(&data, expected),
                "{name} disagrees after {repeats} call(s)"
            );
            elapsed
        });
        Self { label, role, run }
    }

    fn local(label: &'static str, mut forward: impl FnMut(&mut [F]) + 'a) -> Self {
        Self::new(
            label,
            "local",
            <[F]>::to_vec,
            move |mut data| {
                forward(&mut data);
                data
            },
            |data, expected| data == expected,
        )
    }
}

fn next_word(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let z = (*seed ^ (*seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn measure<F: BinaryField>(
    options: &Options,
    shape: Shape,
    mut reference: impl FnMut(&mut [F]),
    from_word: impl Fn(u128) -> F,
    runners: &mut [Runner<'_, F>],
) {
    let count = runners.len();
    let mut order: Vec<_> = (0..count).collect();
    let repeats = (1usize << 16).div_ceil(shape.len());
    let last = if options.check { 0 } else { options.rounds + 1 };
    for trial in 0..=last {
        // Trial 0 verifies a single call, trial 1 warms a full group.
        let iters = if trial == 0 { 1 } else { repeats };
        let mut seed =
            0x726f_6f74_6e74_7431u64 ^ (trial as u64).wrapping_mul(0xb347_72ab_a1c6_6193);
        let input: Vec<_> = (0..shape.len())
            .map(|_| {
                let lo = u128::from(next_word(&mut seed));
                from_word(lo | (u128::from(next_word(&mut seed)) << 64))
            })
            .collect();
        let mut expected = input.clone();
        for _ in 0..iters {
            reference(&mut expected);
        }
        // Shuffle deterministically, then exactly mirror that permutation in pass B.
        for i in (1..count).rev() {
            let j = next_word(&mut seed) as usize % (i + 1);
            order.swap(i, j);
        }
        for pos in 0..count {
            let index = order[if options.reverse {
                count - 1 - pos
            } else {
                pos
            }];
            let runner = &mut runners[index];
            let ns = (runner.run)(&input, &expected, iters);
            if trial >= 2 {
                println!(
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    options.profile,
                    if options.inverse {
                        "tower-inverse"
                    } else if options.tower {
                        "tower"
                    } else {
                        "binary"
                    },
                    u8::from(options.reverse),
                    F::DEGREE,
                    shape.log_rows,
                    shape.width,
                    u8::from(options.shifted),
                    trial - 1,
                    pos,
                    runner.role,
                    runner.label,
                    iters,
                    ns
                );
            }
        }
    }
    eprintln!("checked {}-bit {shape:?} with {count} runners", F::DEGREE);
}

fn binary64(options: &Options, shape: Shape) {
    let from_word = |x| Binary64::from_bits(x as u64).unwrap();
    let shift = from_word(if options.shifted { SHIFT } else { 0 });
    let plan = AdditiveNtt::<Binary64>::cantor(shape.log_rows, shift).unwrap();
    let mut runners = vec![Runner::local("kyet", |v| {
        plan.forward_batch(v, shape.width).unwrap()
    })];
    peers::binary64(&mut runners, shape, shift, plan.basis());
    if !options.peers_only {
        let prepared = plan.prepare_radix4();
        runners.push(Runner::local("prepared", move |v| {
            prepared.forward_batch(v, shape.width).unwrap()
        }));
        candidates::binary64(&mut runners, shape, shift);
    }
    measure(
        options,
        shape,
        |v| plan.forward_batch(v, shape.width).unwrap(),
        from_word,
        &mut runners,
    );
}

fn binary128(options: &Options, shape: Shape) {
    let from_word = |x| Binary128::from_bits(x).unwrap();
    let shift = from_word(if options.shifted { SHIFT } else { 0 });
    let plan = AdditiveNtt::<Binary128>::cantor(shape.log_rows, shift).unwrap();
    let binius = (!options.shifted).then(|| peers::binius_domain(plan.basis()));
    let mut runners = vec![Runner::local("kyet", |v| {
        plan.forward_batch(v, shape.width).unwrap()
    })];
    peers::binary128(&mut runners, shape, shift, plan.basis());
    if let Some(context) = binius.as_ref() {
        peers::binius(&mut runners, shape, context, &options.cuts);
    }
    if !options.peers_only {
        let prepared = plan.prepare_radix4();
        runners.push(Runner::local("prepared", move |v| {
            prepared.forward_batch(v, shape.width).unwrap()
        }));
        candidates::binary128(&mut runners, shape, shift);
    }
    measure(
        options,
        shape,
        |v| plan.forward_batch(v, shape.width).unwrap(),
        from_word,
        &mut runners,
    );
}

fn main() {
    if cfg!(feature = "parallel") {
        panic!("build challenge without the parallel feature");
    }
    let options = Options::parse();
    let mut shapes = if options.bands {
        vec![(9, 1), (10, 1), (11, 1), (12, 1), (16, 1)]
    } else if options.tiny {
        vec![(2, 1), (3, 1)]
    } else if options.bytes {
        (4..=8).map(|m| (m, 1)).collect()
    } else if options.tower {
        (4..=12).chain([16, 20]).map(|m| (m, 1)).collect::<Vec<_>>()
    } else {
        vec![(12, 1), (12, 8), (16, 1), (16, 8), (20, 1), (20, 8)]
    };
    if options.reverse {
        shapes.reverse();
    }
    if !options.check {
        println!(
            "profile\trepresentation\treverse\tbits\tlog_rows\twidth\tshifted\tround\tposition\trole\trunner\titers\tns"
        );
    }
    let mut ran = false;
    for (log_rows, width) in shapes {
        if (width == 8 && log_rows == 20 && !options.wide)
            || options.log_rows.is_some_and(|m| log_rows != m)
            || options.width.is_some_and(|w| width != w)
        {
            continue;
        }
        let shape = Shape { log_rows, width };
        for bits in if options.reverse {
            [128, 64]
        } else {
            [64, 128]
        } {
            if options.bits.is_none_or(|target| target == bits) {
                match (options.tower, bits) {
                    (true, 64) if options.inverse => tower::tower64::<true>(&options, shape),
                    (true, _) if options.inverse => tower::tower128::<true>(&options, shape),
                    (true, 64) => tower::tower64::<false>(&options, shape),
                    (true, _) => tower::tower128::<false>(&options, shape),
                    (false, 64) => binary64(&options, shape),
                    (false, _) => binary128(&options, shape),
                }
                ran = true;
            }
        }
    }
    assert!(ran, "no matching case, add --wide for 2^20 × 8");
}
