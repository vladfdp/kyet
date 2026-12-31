# Public API retest on Apple M1

This second-round report describes the earlier expanded factor tables. See the [million-point retest](million.md) for compact storage, the prepared parallel methods and the latest comparison.

**The reusable 512-point Tower64 plan took 649 ns, versus 3,519 ns for the fastest matched Plonky3 control.** The median paired advantage was 5.42–5.82× across four release builds. The Tower128 plan ranged from 4.99× to 5.52× against Binius64. This is a serial, zero-shift, width-one forward transform of an entire normalized coefficient vector already in native tower coordinates. Both plans had been prepared before timing. Converting a polynomial-basis input or building a plan per call changes the result.

The library comparison uses the [same harness and upstream pins](challenge.md) as the experiment. Plonky3 is at `0d803737`, Binius64 at `caaaf342`. All participants use Rust 1.100.1, the same optimization profile in each process, the same directions in the specified order and the same full-width data. The report lists other hardware and compiler limits in the [index](README.md). The M1 has four performance and four efficiency cores. Runs were serial without pinning on the 8 GiB machine running macOS 26.6.2.

## From experiments to library calls

| Input and use | Public API | Additional storage |
| --- | --- | --- |
| Native Tower64 or Tower128 words, unshifted Cantor prefix with at most 512 points | `prepare_tower_bytes()?.forward` or `inverse` on a Binary64 or Binary128 plan | At most 12 KiB of packed triples on M1, plus an inline correction. No transform allocation or conversion buffer |
| Repeated Binary64 or Binary128 normalized transforms on any public affine domain | `prepare_radix4()` then `forward`, `inverse`, `forward_batch` or `inverse_batch` | Two elements per four-way block and a row header per pair of levels. Constant call scratch |
| Repeated changes between monomial and normalized coefficients | `prepare_monomial()` then `monomial_to_novel` or `novel_to_monomial` | O(√n) geometric tables on general directions. No extra tables on Cantor chains |

The [algorithm guide](algorithm.md) gives contracts for validation, ordering and noncanonical directions. The added methods are opt-in. The original APIs keep their small plans and portable scalar schedules. The new tower specialization directly handles native words. It returns `None` if a shifted, noncanonical or oversized domain falls outside its contract. It validates before writing and handles a one-point input as the identity.

```rust
use kyet_field::{Binary64, Field, Tower64};
use kyet_polynomial::AdditiveNtt;

let domain = AdditiveNtt::<Binary64>::cantor(9, Binary64::ZERO).unwrap();
let plan = domain.prepare_tower_bytes().unwrap();
let mut data = [Tower64::ZERO; 512];
data[1] = Tower64::ONE;
let input = data;
plan.forward(&mut data).unwrap();
assert_eq!(data[511], domain.point(511).unwrap().to_tower());
plan.inverse(&mut data).unwrap();
assert_eq!(data, input);
```

## Warm 512-point calls

The [library at e3f7fa0](https://github.com/vladfdp/kyet/commit/e3f7fa0) implements the 8+1 split. Eight levels treat a tower word as byte coordinates with a shared Tower8 factor. The last layer uses the same low byte maps plus an upper-byte correction on half of the blocks. The ninth direction has upper byte v with z v = 1 for the tower generator z. The correction sends the input coordinate pair (p,q) to (vq, vp+q). This step therefore needs a byte swap, one map and the odd-byte mask. Interpolation undoes this layer first. A separate [6+3 experiment](split.md) trades a larger table for one fewer pass over the last layers.

Each timing group runs 128 complete transforms in sequence. One-call checks plus a grouped check verify all words. The table shows median ns per polynomial, 40 paired observations per case, and the median of the paired speedups. The [full comparison](challenge/prod-bands-pairs.tsv) includes every control, the [fastest per profile](challenge/prod-bands-best.tsv) includes quartiles and timing order, and [all medians](challenge/prod-bands-times.tsv) include the library's original mapped route.

| Field | LTO and codegen units | Fastest peer | Peer ns | Prepared ns | Speedup |
| --- | --- | --- | ---: | ---: | ---: |
| Tower64 | thin, 1 | Plonky3 mapped Basis | 3,518.72 | 649.09 | 5.42× |
| Tower64 | thin, default | Plonky3 mapped LCH | 3,783.86 | 650.71 | 5.82× |
| Tower64 | fat, 1 | Plonky3 mapped Basis | 3,519.37 | 649.09 | 5.42× |
| Tower64 | fat, default | Plonky3 mapped Basis | 3,560.88 | 649.74 | 5.48× |
| Tower128 | thin, 1 | Binius64 mapped 1× | 5,772.63 | 1,154.79 | 4.99× |
| Tower128 | thin, default | Binius64 mapped 1× | 6,391.28 | 1,156.90 | 5.52× |
| Tower128 | fat, 1 | Binius64 mapped 1× | 5,790.20 | 1,154.30 | 5.02× |
| Tower128 | fat, default | Binius64 mapped 2× | 6,164.71 | 1,161.46 | 5.31× |

Both coordinate conversions are included where an implementation requires them. Native Plonky3 and interleaved narrow-field schedules are also included. At 512 points the last layer leaves the byte subfield, so the complete single-byte transform available at 256 points cannot serve as a 512-point peer. For 4–256 points the [packed Binius64 Rijndael adapter](challenge.md) changed the ranking substantially. The public plan at [c988ac8](https://github.com/vladfdp/kyet/commit/c988ac8) reached 2.39–3.01× for 16–256 points in thin LTO with one codegen unit. See the [smallest sizes](challenge/prod-tiny-best.tsv), [16–256](challenge/prod-bytes-best.tsv), and [standalone setup and inverse study](subfield.md).

## Dense polynomial-basis callers

Here the [public radix-four plan](../../crates/polynomial/src/additive/binary.rs) uses two field elements for every block. The PMULL path forms the extra Binary128 columns on demand, whereas the prototype cached them. Thin LTO with one codegen unit at c988ac8, zero shift, 20 matched observations per case. Complete [comparisons](challenge/prod-binary-best.tsv) and [all peer pairs](challenge/prod-binary-pairs.tsv) include width eight.

| Workload | Field and size | Fastest peer µs | Prepared µs | Speedup |
| --- | --- | ---: | ---: | ---: |
| Forward | Binary64 4,096 × 1 | Plonky3 16.13 | 11.42 | 1.56× |
| Forward | Binary64 4,096 × 8 | Plonky3 88.85 | 80.92 | 1.10× |
| Forward | Binary64 65,536 × 1 | Plonky3 303.69 | 221.81 | 1.37× |
| Forward | Binary64 1,048,576 × 1 | Plonky3 6,384.42 | 4,492.06 | 1.42× |
| Forward | Binary128 4,096 × 1 | Binius64 24.03 | 21.42 | 1.12× |
| Forward | Binary128 65,536 × 1 | Binius64 549.13 | 458.10 | 1.20× |
| Forward | Binary128 65,536 × 8 | Binius64 4,115.23 | 3,470.81 | 1.19× |
| Forward | Binary128 1,048,576 × 1 | Binius64 11,208.02 | 9,352.25 | 1.20× |

A separate [40-case retest](split/prepared/prepared-summary.tsv) against the ordinary library covers inverse, odd-width batches and shifted bit directions. All 40 paired medians favored reuse. It uses stable Rust 1.92.0 with `rustc -O` and the default target, three widths, 18 pairs and fresh data copies outside each timed transform. Preparation is the median of seven constructions per process, reported separately from the warm timings and excluding drop. At 1,048,576 points construction took 489 µs in Binary64 and 891 µs in Binary128. The retained field data were 5,592,400 and 11,184,800 bytes. See [measure.rs](split/prepared/measure.rs), the [first order](split/prepared/prepared-a.tsv) and [second order](split/prepared/prepared-b.tsv).

For general bit directions at 65,536 points the public **conversion alone** reached 2.88× in Binary64 and 2.12× in Binary128 against the earlier sparse conversion. Its precomputed Taylor scales use no additional inversions. [The independent rerun](alternatives.md) also explains why the dyadic Cantor path remains in use.

## Reproduction

Run from the root at c988ac8 for the first block and e3f7fa0 for the 512-point block. Use the report scripts from the PR head. The [challenge instructions](challenge.md) cover the isolated Cargo lock and source checkouts. Default target flags, stable 1.92.0 for the internal recheck, Rust 1.100.1 for peers.

```sh
work=benches/ntt-compare
out=target/check-prod
mkdir -p "$out"
sh "$work/profiles.sh" thin1
cp "$work/target/release/challenge-thin1" "$work/target/release/challenge-prod-thin1"
python3 "$work/challenge.py" run "$out/binary" --profiles prod-thin1 --cuts 8,10,12,14 --rounds 10
python3 "$work/challenge.py" run "$out/bytes" --profiles prod-thin1 --bytes --rounds 12
python3 "$work/challenge.py" run "$out/tiny" --profiles prod-thin1 --tiny --rounds 16
sh reports/additive-ntt/split/prepared/run.sh target/check-affine
```

```sh
work=benches/ntt-compare
mkdir -p target/check-prod
for p in thin1 fat fat1 thin
do
    sh "$work/profiles.sh" "$p"
    cp "$work/target/release/challenge-$p" "$work/target/release/challenge-ship-$p"
done
python3 "$work/challenge.py" run target/check-prod/bands \
    --profiles ship-thin1,ship-fat,ship-fat1,ship-thin --bands --log-rows 9 --rounds 20
```

These four production suites contribute 18,672 grouped samples. [fastest.py](fastest.py) computes an additional [cross-build check](fastest.tsv) over every second-round capture, including all earlier peers with matching input and output contracts. It takes the lowest median for each side independently. This is a conservative control against picking slow external builds, and does not pair timings across processes. The library column includes only public calls. The local column also includes experimental code. The underlying per-profile tables retain the paired observations, regressions and variation between passes.

## Interpolation at 512 points

The [inverse harness at a066f64](https://github.com/vladfdp/kyet/commit/a066f64) uses the same complete, zero-shift, width-one domain. Interpolation returns normalized coefficients in their original order. After the corrected layer, each remaining inverse butterfly first recovers the high input by XOR and then undoes the low input’s multiply-add. The packed plan is unchanged. Every runner matched the ordinary mapped inverse on one application and on repeated applications. The two mirrored passes had 24 rounds each, for 48 paired observations per case and 128 full inverses per observation. Both coordinate changes are timed on mapped paths.

The first attempted Tower128 comparison stopped at the pinned Binius64 [single-thread inverse stub](https://github.com/binius-zk/binius64/blob/caaaf3428591e5dffb49e71535fd511b89d848ce/crates/math/src/ntt/neighbors_last.rs#L611-L618). The multithreaded implementation also has a stub. We discarded that incomplete run and rebuilt without this inverse. The measured inverse competitors are the applicable native, narrower, mapped and fused **Plonky3** schedules. No Binius64 inverse speedup is inferred. The forward comparisons are unaffected.

| Field | LTO and codegen units | Fastest Plonky3 | Peer ns | Prepared ns | Speedup |
| --- | --- | --- | ---: | ---: | ---: |
| Tower64 | thin, 1 | mapped Basis | 3,575.20 | 604.82 | 5.93× |
| Tower64 | thin, default | mapped LCH | 3,786.78 | 602.21 | 6.29× |
| Tower64 | fat, 1 | mapped Basis | 3,574.22 | 601.72 | 5.94× |
| Tower64 | fat, default | mapped Basis | 3,642.91 | 602.05 | 6.05× |
| Tower128 | thin, 1 | fused | 6,668.62 | 1,054.69 | 6.32× |
| Tower128 | thin, default | fused | 6,675.62 | 1,057.62 | 6.30× |
| Tower128 | fat, 1 | fused | 6,675.13 | 1,054.69 | 6.33× |
| Tower128 | fat, default | fused | 6,645.67 | 1,054.04 | 6.31× |

[Build hashes](challenge/prod-inverse-builds.tsv) · [Pass A](challenge/prod-inverse-a.tsv) · [Pass B](challenge/prod-inverse-b.tsv) · [Medians](challenge/prod-inverse-times.tsv) · [Every comparison](challenge/prod-inverse-pairs.tsv) · [Matched winners](challenge/prod-inverse-best.tsv) · [Cross-build minima](challenge/prod-inverse-minima.tsv)

At a066f64 or the PR head, run the following from the root.

```sh
work=benches/ntt-compare
mkdir -p target/check-prod
for p in thin1 fat1 fat thin
do
    sh "$work/profiles.sh" "$p"
    cp "$work/target/release/challenge-$p" "$work/target/release/challenge-ship-$p"
done
python3 "$work/challenge.py" run target/check-prod/inverse \
    --profiles ship-thin1,ship-fat1,ship-fat,ship-thin --inverse --tower --log-rows 9 --rounds 24
```

These 4,608 groups bring the second-round total to 204,640 across 19 suites. All 76 derived tables regenerated identically from the raw captures. To reproduce one set of tables without benchmarking, use `python3 -B benches/ntt-compare/challenge.py summarize reports/additive-ntt/challenge/prod-inverse`. Run `python3 -B reports/additive-ntt/fastest.py` to print the 74 matched workloads across all suites. Inverse shapes are tagged separately.
