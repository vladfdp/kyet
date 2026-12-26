//! Register throughput probes. These measure this CPU under its current power
//! policy, not architecture guarantees or complete arithmetic operations.

use super::*;

#[inline(never)]
fn probe(kind: usize, n: usize) {
    // SAFETY: the module requires AES + NEON. Each probe touches only declared
    // registers, neither branches out of the block nor accesses memory. Inputs
    // to independent probes are fixed, so instructions can overlap. Assembly
    // repetition amortizes the enclosing branch across at least 64 instructions.
    unsafe {
        let v = vdupq_n_u64(0x9fe0_ab65_ef45_fbf3);
        let c = vdupq_n_u64(if kind == 5 { 0x0706_0504_0302_0100 } else { C });
        macro_rules! issue {
            ($instructions:literal) => {
                for _ in 0..n {
                    core::arch::asm!(
                        ".rept 64",
                        $instructions,
                        ".endr",
                        inout("v0") v => _,
                        out("v1") _,
                        in("v2") v,
                        in("v3") c,
                        options(nomem, nostack, preserves_flags)
                    );
                }
            };
        }
        match kind {
            0 => issue!("pmull.1q v0, v2, v3"),
            1 => issue!("pmull2.1q v0, v2, v3"),
            2 => issue!("pmull.1q v0, v2, v3\npmull2.1q v1, v2, v3"),
            3 => issue!("pmull.1q v0, v0, v3"),
            4 => issue!("pmull.1q v0, v2, v3\npmull2.1q v1, v0, v3\npmull2.1q v0, v1, v3"),
            5 => issue!("tbl.16b v0, {{v2}}, v3"),
            6 => issue!("eor.16b v0, v2, v3"),
            _ => unreachable!(),
        }
    }
}

/// Reports elapsed nanoseconds per operation in shuffled probe order.
pub(super) fn run(rounds: usize) {
    let labels = [
        "pmull",
        "pmull2",
        "alternating",
        "dependent",
        "three-fold",
        "tbl",
        "eor",
    ];
    let mut order = [0, 1, 2, 3, 4, 5, 6];
    let mut seed =
        0x5ca7_3799_e593_d6a6 ^ std::env::var("NTT_SEED").map_or(0, |s| s.parse::<u64>().unwrap());
    let n = 1 << 15;
    println!("probe\tround\toperations\tns_per_op");
    for round in 0..=rounds {
        for i in (1..order.len()).rev() {
            let j = next(&mut seed) as usize % (i + 1);
            order.swap(i, j);
        }
        for &kind in &order {
            let start = Instant::now();
            probe(kind, n);
            let operations = n * 64 * if kind == 2 { 2 } else { 1 };
            let ns = start.elapsed().as_nanos() as f64 / operations as f64;
            if round != 0 {
                println!("{}\t{round}\t{operations}\t{ns:.5}", labels[kind]);
            }
        }
    }
}
