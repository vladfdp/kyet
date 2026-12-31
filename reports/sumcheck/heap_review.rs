//! Requested heap counters adapted from crates/sumcheck/benches/heap/heap.rs.
//! Compile with rustc from reports/sumcheck/ and
//! --extern for the workspace field, polynomial and parallel sumcheck rlibs.
//! The proof closures and fixtures are the review benchmark's own source.
//! No clock, Criterion, worker threads or measured witness setup.
#![deny(unsafe_op_in_unsafe_fn)]

use std::{
    alloc::{GlobalAlloc, Layout, System},
    hint::black_box,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};

use kyet_field::{Binary64, Quadratic128};

#[path = "../../crates/sumcheck/benches/review/storage.rs"]
mod storage;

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

// The same generator as benches/common/mod.rs, without Criterion.
const SEED: u64 = 0xffc7_451a_8e63_019b;
struct Inputs(u64);

impl Inputs {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut word = self.0;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d049bb133111eb);
        word ^ (word >> 31)
    }

    fn table<T>(&mut self, len: usize, mut sample: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..len).map(|_| sample(self)).collect()
    }
}

fn binary64(inputs: &mut Inputs) -> Binary64 {
    Binary64::from_bits(inputs.word()).unwrap()
}

fn quadratic128(inputs: &mut Inputs) -> Quadratic128 {
    Quadratic128::new(binary64(inputs), binary64(inputs))
}

// Count only known single-threaded cases. The masked worker path creates
// OS threads whose runtime allocations are not isolated by this diagnostic.
fn enabled(id: &str) -> bool {
    id.starts_with("storage/forms/")
        || id.starts_with("storage/dots/")
        || id.starts_with("storage/stream/")
        || id.starts_with("storage/packed/")
        || (id.starts_with("storage/masked/") && id.contains("/w1/"))
}

// Logical source bytes of the selected operation, excluding column headers,
// packed selector group metadata and any other columns in the fixture.
fn input_bytes(id: &str) -> usize {
    let n: u32 = id.rsplit('/').next().unwrap().parse().unwrap();
    let len = 1usize << n;
    match id.split('/').nth(1).unwrap() {
        "forms" => 48 * len,
        "dots" => 32 * len,
        "stream" if id.contains("/packed/") => 24 * len + len.div_ceil(8),
        "stream" | "masked" => 25 * len,
        "packed" => len.div_ceil(8) * if id.contains("/open8/") { 8 } else { 1 },
        _ => unreachable!("unknown heap fixture"),
    }
}

// Baseline includes precomputed full reference messages and openings.
// Each call constructs and destroys all proof state or the opening result.
fn measure<T>(id: &str, mut run: impl FnMut() -> T) {
    assert!(enabled(id));
    let input = input_bytes(id);
    drop(black_box(run()));
    let start = LIVE.load(Relaxed);
    PEAK.store(start, Relaxed);
    CALLS.store(0, Relaxed);
    REALLOCS.store(0, Relaxed);
    REQUESTED.store(0, Relaxed);
    drop(black_box(run()));
    let end = LIVE.load(Relaxed);
    let peak = PEAK.load(Relaxed);
    let calls = CALLS.load(Relaxed);
    let reallocs = REALLOCS.load(Relaxed);
    let bytes = REQUESTED.load(Relaxed);
    assert!(
        !INVALID.load(Relaxed),
        "allocator counter overflow or underflow"
    );
    assert_eq!(start, end, "unbalanced requests for {id}");
    let delta = peak - start;
    assert!(delta > 0 && bytes >= delta && calls > reallocs);
    println!("{id}\t{input}\t{start}\t{delta}\t{calls}\t{reallocs}\t{bytes}\t{end}");
}

fn main() {
    println!(
        "case\tinput_bytes\tbaseline_live_bytes\tpeak_extra_bytes\tallocation_calls\trealloc_calls\trequested_bytes\tend_live_bytes"
    );
    storage::run();
}
