//! Single-threaded requested-heap accounting for complete sumcheck proofs.
//! Run as a separate example. The allocator belongs only to this binary.
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};

use kyet_field::{Binary64 as B, F2, Field, Quadratic128 as Q};
use kyet_polynomial::{MultilinearEvaluationPolynomial as Mle, MultilinearPoly};
use kyet_sumcheck::{
    Circuit, Direct, Gate::*, Monomial, PackedBits, PackedSelectors, Prover, RoundPolynomial,
    SelectorGroup, SelectorWeights, Source, StreamingProver, Table, Verifier, initial_claim,
};

struct Counted;

#[global_allocator]
static HEAP: Counted = Counted;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
static INVALID: AtomicBool = AtomicBool::new(false);

// Never panic, format, allocate or take a lock in an allocator callback.
fn add(counter: &AtomicUsize, bytes: usize) -> usize {
    let old = counter.fetch_add(bytes, Relaxed);
    let new = old.wrapping_add(bytes);
    if new < old {
        INVALID.store(true, Relaxed);
    }
    new
}

fn release(bytes: usize) {
    if LIVE.fetch_sub(bytes, Relaxed) < bytes {
        INVALID.store(true, Relaxed);
    }
}

fn request(bytes: usize) {
    add(&CALLS, 1);
    add(&REQUESTED, bytes);
    PEAK.fetch_max(add(&LIVE, bytes), Relaxed);
}

// SAFETY: Forward unchanged arguments to System, return its exact pointers,
// and access only atomic counters. No pointer is dereferenced or retained.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: The caller guarantees a valid nonzero allocation layout.
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            request(layout.size());
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: The same valid layout is forwarded to the zeroing allocator.
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() {
            request(layout.size());
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: System owns the caller's live pointer with this exact layout.
        unsafe { System.dealloc(ptr, layout) };
        release(layout.size());
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: Forward the live allocation, original layout and valid new size.
        let next = unsafe { System.realloc(ptr, layout, size) };
        if !next.is_null() {
            release(layout.size());
            add(&REALLOCS, 1);
            request(size);
        }
        next
    }
}

struct Sample<'a> {
    circuit: Circuit<Q>,
    tables: Vec<Table<'a>>,
    point: Vec<Q>,
    sum: Q,
    openings: Vec<Q>,
}

impl Sample<'_> {
    fn prove(&self, method: &str, mut observe: impl FnMut(usize, &RoundPolynomial<Q>)) -> Q {
        let c = &self.circuit;
        let n = self.point.len();
        let t = self.tables.as_slice();
        // Keep exactly the same full-message verifier for dense and streamed inputs.
        macro_rules! play {
            ($sum:expr, $prover:expr) => {{
                let sum = $sum;
                let mut p = $prover;
                assert_eq!(sum, self.sum);
                let mut v = Verifier::new(c, n, self.sum).unwrap();
                for (i, &r) in self.point.iter().enumerate() {
                    let g = p.round_polynomial().unwrap();
                    observe(i, &g);
                    v.receive_round(g).unwrap();
                    let r = black_box(r);
                    v.bind(r).unwrap();
                    p.bind(r).unwrap();
                }
                (v.finish().unwrap(), p.finish().unwrap())
            }};
        }
        let selectors = || {
            t[..8].iter().map(|&x| {
                let Table::Bit(bit) = x else { unreachable!() };
                bit
            })
        };
        let pack = || selectors().map(PackedBits::pack).collect::<Vec<_>>();
        let (terminal, opened) = match method {
            "selector" | "selector_blocks" | "packed_selector" => {
                enum Group<'a> {
                    Dense(SelectorGroup),
                    Packed(PackedSelectors<'a>),
                }
                let bits;
                let group = if method != "packed_selector" {
                    Group::Dense(SelectorGroup::new(&selectors().collect::<Vec<_>>()).unwrap())
                } else {
                    bits = pack();
                    Group::Packed(PackedSelectors::new(&bits.iter().collect::<Vec<_>>()).unwrap())
                };
                let parity = match &group {
                    Group::Dense(x) => x.sum(),
                    Group::Packed(x) => x.sum(),
                };
                let product = Circuit::from_products(3, &[(Q::ONE, &[0, 1, 2])]).unwrap();
                let inputs = [Table::Bit(parity), t[8], t[9]];
                let (sum, p) = Prover::prepare_direct(&product, n, &inputs, Direct::Simd).unwrap();
                let (terminal, last) = play!(sum, p);
                let mut opened = match &group {
                    Group::Dense(x) => x.openings(
                        &terminal.point,
                        if method == "selector_blocks" {
                            SelectorWeights::Blocks
                        } else {
                            SelectorWeights::Split
                        },
                    ),
                    Group::Packed(x) => x.openings(&terminal.point),
                }
                .unwrap();
                assert_eq!(last[0], opened.iter().fold(Q::ZERO, |s, &x| s + x));
                opened.extend_from_slice(&last[1..]);
                (terminal, opened)
            }
            "packed" | "delay2" | "delay4" | "stream" => {
                let delay = match method {
                    "packed" => 0,
                    "delay2" => 2,
                    "delay4" => 4,
                    _ => n,
                };
                let bits = pack();
                let sources = bits
                    .iter()
                    .map(Source::Packed)
                    .chain(t[8..].iter().copied().map(Source::Dense))
                    .collect::<Vec<_>>();
                let p = StreamingProver::new(c, n, &sources, delay).unwrap();
                play!(p.initial_claim(), p)
            }
            _ => {
                let (sum, p) = match method {
                    "reference" => (
                        initial_claim(c, n, t).unwrap(),
                        Prover::reference(c, n, t).unwrap(),
                    ),
                    "default" => (
                        initial_claim(c, n, t).unwrap(),
                        Prover::new(c, n, t).unwrap(),
                    ),
                    "prepared" => Prover::prepare(c, n, t).unwrap(),
                    "simd" => Prover::prepare_direct(c, n, t, Direct::Simd).unwrap(),
                    "monomial" => Prover::prepare_monomial(c, n, t, Monomial::Balanced).unwrap(),
                    _ => unreachable!(),
                };
                play!(sum, p)
            }
        };
        assert_eq!(terminal.point, self.point);
        let independent = black_box(self.openings.as_slice());
        assert_eq!(opened, independent);
        terminal.check(c, independent).unwrap();
        terminal.value
    }
}

// SplitMix64, reset for each fixture. Match the ordinary benchmark stream.
struct Rng(u64);
impl Rng {
    fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }
    fn base(&mut self) -> B {
        B::from_bits(self.word()).unwrap()
    }
    fn scalar(&mut self) -> Q {
        Q::new(self.base(), self.base())
    }
}

fn exercise(shape: &str, n: usize) {
    let (bit_count, base_count, methods): (usize, usize, &[&str]) = match shape {
        "product" => (0, 2, &["reference", "default", "prepared", "simd"]),
        "mixed" => (1, 1, &["reference", "default", "prepared", "simd"]),
        "degree8" => (0, 8, &["reference", "default", "prepared", "monomial"]),
        "mixed10" => (
            8,
            1,
            &[
                "reference",
                "default",
                "prepared",
                "selector",
                "selector_blocks",
                "packed_selector",
                "packed",
                "delay2",
                "delay4",
                "stream",
            ],
        ),
        _ => unreachable!(),
    };
    let len = 1usize << n;
    let mut rng = Rng(0xffc7_451a_8e63_019b);
    let bits: Vec<_> = (0..bit_count)
        .map(|_| {
            Mle::from_evaluations((0..len).map(|_| F2::from(rng.word() & 1 == 1)).collect())
                .unwrap()
        })
        .collect();
    let base: Vec<_> = (0..base_count)
        .map(|_| Mle::from_evaluations((0..len).map(|_| rng.base()).collect()).unwrap())
        .collect();
    let wide = (bit_count > 0)
        .then(|| Mle::from_evaluations((0..len).map(|_| rng.scalar()).collect()).unwrap());
    let point: Vec<_> = (0..n).map(|_| rng.scalar()).collect();
    let tables: Vec<_> = bits
        .iter()
        .map(Table::Bit)
        .chain(base.iter().map(Table::Base))
        .chain(wide.iter().map(Table::Extension))
        .collect();
    let input_bytes = len * (bit_count + base_count * 8 + usize::from(wide.is_some()) * 16);
    let circuit = if shape == "mixed10" {
        let mut gates: Vec<_> = (0..10).map(Input).collect();
        gates.push(Add(0, 1));
        gates.extend((2..8).map(|i| Add(i + 8, i)));
        gates.extend([Mul(16, 8), Mul(17, 9)]);
        Circuit::new(10, gates, 18).unwrap()
    } else {
        let ids = (0..tables.len()).collect::<Vec<_>>();
        Circuit::from_products(ids.len(), &[(Q::ONE, &ids)]).unwrap()
    };
    let sum = initial_claim(&circuit, n, &tables).unwrap();
    let openings = tables
        .iter()
        .map(|t| {
            let values = (0..len).map(|i| t.value(i)).collect();
            Mle::from_evaluations(values)
                .unwrap()
                .evaluate(&point)
                .unwrap()
        })
        .collect();
    let sample = Sample {
        circuit,
        tables,
        point,
        sum,
        openings,
    };

    let mut trace = Vec::with_capacity(n);
    let expected = sample.prove("reference", |_, g| trace.push(g.clone()));
    assert_eq!(trace.len(), n);
    for &method in methods {
        let value = sample.prove(method, |i, g| assert_eq!(g, &trace[i]));
        assert_eq!(value, expected);
    }
    drop(trace);
    for &method in methods {
        let baseline = LIVE.load(Relaxed);
        PEAK.store(baseline, Relaxed);
        CALLS.store(0, Relaxed);
        REALLOCS.store(0, Relaxed);
        REQUESTED.store(0, Relaxed);
        let value = black_box(&sample).prove(black_box(method), |_, _| {});
        let end = LIVE.load(Relaxed);
        let peak = PEAK.load(Relaxed);
        let calls = CALLS.load(Relaxed);
        let reallocs = REALLOCS.load(Relaxed);
        let bytes = REQUESTED.load(Relaxed);
        assert!(
            !INVALID.load(Relaxed),
            "allocator counter overflow or underflow"
        );
        assert_eq!(value, expected);
        assert_eq!(
            end, baseline,
            "unbalanced allocations for {shape}/{n}/{method}"
        );
        let delta = peak - baseline;
        assert!(delta > 0 && bytes >= delta && calls > reallocs);
        println!(
            "{shape}\t{n}\t{method}\t{input_bytes}\t{baseline}\t{delta}\t{calls}\t{reallocs}\t{bytes}\t{end}"
        );
    }
}

fn main() {
    println!(
        "shape\tvariables\tmethod\tinput_bytes\tbaseline_live_bytes\tpeak_extra_bytes\tallocation_calls\trealloc_calls\trequested_bytes\tend_live_bytes"
    );
    for n in [8, 16, 18] {
        for shape in ["product", "mixed", "degree8", "mixed10"] {
            exercise(shape, n);
        }
    }
}
