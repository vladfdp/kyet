# 021 · Sharing packed weights across multiple rows

**Question.** Can a smaller number of weight reads make the sustained 10× result reliable? Use 128 packed Boolean tables, 20 variables, seed 309 and the same two single-thread CPU implementations as in [018](018-confirmation.md). The [measurement revision](https://github.com/vladfdp/kyet/commit/bb37ec594dd14e1195da566ddbf01ca3b3e99947) retains the two-lane default.

## Where the time went

The [six sustained processes](020-sustained.md) each measured 15 calls per arm. Take the faster single-thread CPU median for that process and preparation boundary. Divide it by ten to get the complete-call budget. The [per-process breakdown](runs/budget.tsv) uses the [same numbered calls](study/budget.py) for command time and wall time. Time outside the interval includes CPU preparation when applicable, copying, scheduling and finishing the high weights. The driver cannot separate queueing latency from CPU work.

| Tables × 2²⁰ | Weights | GPU command exceeds budget | Wall clears 10× | Median CPU / command |
| --- | --- | ---: | ---: | ---: |
| 64 | fresh | 72/90 | 10/90 | 6.68× |
| 64 | prepared | 69/90 | 0/90 | 6.16× |
| 128 | fresh | 50/90 | 10/90 | 7.28× |
| 128 | prepared | 46/90 | 20/90 | 9.70× |

The last column is a diagnostic ratio with all non-command costs removed. All three process medians that exceeded 10× occurred in the same reverse run, number 4. In that run the fresh 128-table CPU control took 54.917 ms, versus 47.650–47.743 ms in the other five. The GPU was also faster in run 4. Prepared 128-table wall time rose from the first five calls to the last five in five of six processes. A single median conceals order effects and drift.

## Five new fixed-access kernels

The original two-lane path partitions each 1,024-bit row into even and odd words. Each input bit masks a complete 128-bit weight and the two lanes exchange their sums. The variant 7 control uses a different representation. Transpose the 32 low weights for each input word into 32 sets of four masks. Each lane supplies one bit of each output limb. The lane XORs the intersections of the masks and the input words, then takes parity once. This works because bit parity distributes over XOR.

- Variants 8, 9 and 10 reuse every transposed mask across two, four and eight adjacent rows respectively. A full group reads 16 KiB of masks, which corresponds to 8, 4 and 2 KiB per completed row. Each variant builds the transpose inside each call. The extra shared storage is 16 KiB.
- Variants 11 and 12 keep the original weights. Each pair of lanes handles two or four rows at a time, offset by 16 rows within the group. Reusing an entire low weight across these rows needs no transpose. All row sums remain live until the exchange. There is no direct register or spill measurement.

These counts describe shader accesses before caching. All 32 lanes participate in the final XOR. Padded rows read the last complete row and suppress stores. Input values never select a memory address. No constant-time property is asserted. Tests cover every one-hot low coordinate, all short parity tails, changed points with recycled storage, zero and one tables, high-coordinate boundaries, invalid shapes, ownership and dense CPU agreement.

## Balanced comparison

Use a Williams design with 11 treatments. Rotate the treatment labels by 0 through 10 and run each sequence forward and backward in adjacent processes. Each treatment occupies each position twice. Each distinct ordered pair occurs adjacently twice. Each treatment has one preflight, at least 200 ms of accumulated warm-up and 15 checked calls. The GPU copies the packed words, runs the kernel, waits once, finishes on CPU and returns Rust scalars. Prepared rows reuse factors. The two fresh controls build them inside every call. No dense packing is included. Warm payloads are 16,812,352 bytes for scalar CPU, 96 more for the panel, 35,686,720 for the default and 35,703,104 for parity. All rows use the same Rust input.

Take the median of each process's calls and the median across 22 processes for each time column. For prepared rows use the faster scalar or panel CPU median per process. For fresh rows use the fresh panel. Compute speedups within processes, then take the median. Wall and device times are in µs. The [ledger](runs/blocked-compare.tsv) includes per-process and GPU-to-GPU ratios. The [pooled summary](runs/blocked-summary.tsv) includes all trials and the outer Tukey sensitivity check.

| Weights and algorithm | CPU µs | GPU wall µs | Command µs | Median speedup | Range | Above 10× | Wins vs default |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Fresh two-lane | 47668.06 | 9189.00 | 6586.48 | 5.18× | 4.09–11.74× | 2/22 | — |
| Prepared two-lane | 47656.27 | 9029.29 | 5920.44 | 5.28× | 3.92–10.44× | 2/22 | — |
| Parity, one row | 47656.27 | 8984.50 | 6468.06 | 5.31× | 4.24–9.33× | 0/22 | 12/22 |
| Parity, two rows | 47656.27 | 8920.67 | 6259.00 | 5.35× | 4.41–9.12× | 0/22 | 13/22 |
| Parity, four rows | 47656.27 | 9506.69 | 6548.65 | 5.01× | 3.99–9.44× | 0/22 | 12/22 |
| Parity, eight rows | 47656.27 | 8809.85 | 5807.75 | 5.41× | 4.36–9.33× | 0/22 | 13/22 |
| Lane pair, two rows | 47656.27 | 20253.92 | 16689.44 | 2.35× | 2.24–2.70× | 0/22 | 0/22 |
| Lane pair, four rows | 47656.27 | 40690.90 | 36231.44 | 1.17× | 1.12–1.27× | 0/22 | 0/22 |

The panel CPU beat the scalar CPU in all 22 processes. All the Metal treatments beat that panel, including the slowest. Only the original two-lane path reached 10×, twice in each preparation mode. No new algorithm did. Variant 10 had the largest median ratio against the CPU among the prepared arms. It beat the default in 13 of 22 processes, with a median default / candidate ratio of 1.089× and range 0.417–1.503×. It beat the earlier parity control in only 11 of 22 processes. The two untransposed variants lost every direct comparison with the default. Sharing more inputs does not guarantee faster code on this device. Leave all five variants explicit.

The campaign ran 06:21:28–06:31:10 UTC on 26 December 2026. All 22 processes passed the load gate on their first attempt. All 3,630 measurements, 4,400 warm-up calls and 242 preflights passed value checks. At 06:22:14 the M1 was on AC, low power mode was off, and the system reported no recorded thermal warning. Background applications and prior machine state can still affect these data.

During the idle gap after slot 10, a command delimiter error applied part of the next edit to the source tree. We reversed those edits before slot 11 or any build began. A redundant development check ran under the shared lock after slot 11 on the restored sources. The optimized benchmark binary had the same SHA-256 digest before and after that build and again after the last slot, `520cd85f5f10f97622b490492cdb1437f1672a8b76c2ccb2f2e882039daa8ff5`. No timing process overlapped those edits or checks.

## Reproduce

Use the seven-core M1, 8 GiB, macOS 26.6.2, Rust 1.92.0, runtime MSL 3.0 and default Cargo release profile. Run on a clean bb37ec5 with an external copy of the report [scripts](study/) in `d`. Use a fresh directory. The [manifest](runs/m1-blocked.json) includes the treatment order, load samples, warm-up and raw file name for each attempt.

```sh
mkdir -p target/bench-runs
python3 "$d/lock.py" dev cargo build --locked --release -p kyet-metal --example alternatives
python3 "$d/lock.py" dev target/release/examples/alternatives --blocked --test
r=target/bench-runs/m1-blocked
python3 "$d/quiet.py" "$r" blocked $(seq 1 22)
python3 benches/metal_summary.py "$r"/blocked-{1..22}.tsv
```

With the archived reports at the repository root, recompute both ledgers below. The checker verifies every slot, rotation, ordered adjacency, case, peak, warm-up and sample count.

```sh
d=reports/metal-acceleration
python3 "$d/study/blocked_report.py" "$d/runs"
python3 "$d/study/budget.py" "$d/runs"
```

Workspace formatting, check, tests, all targets, strict documentation, the wasm32 library check, 68 ordinary tests, 47 validated device tests, smoke checks of forward and reversed rotations, and six Criterion dry runs passed. Independent review checked the two-lane mapping, transposed mask orientation, largest shader indices, padded lanes, allocation lifetime and order design.
