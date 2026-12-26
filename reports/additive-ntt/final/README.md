# Final measurements against external implementations

This is the retest of [779dabd](https://github.com/vladfdp/kyet/commit/779dabd50327ef70799ec7609721cdda2b16debd) with the paired Binary64 forward kernel and NEON tower conversions. It supersedes the earlier performance estimates for the proposed API on this machine. The [first campaign](../comparison.md) explains the peer choice, domain checks, setup and memory boundaries, the build sensitivity of Binius64 and the upstream source revisions. Both campaigns remain available.

## Representative single-thread calls

One unshifted Cantor domain per size, in the default release build. Times in µs cover every column. The same ordered points and normalization are checked byte for byte. The baseline is the peer with the lowest median time on that exact job. Speeds are medians of the 20 pairwise ratios. Q1 and Q3 delimit the middle half of the observed ratios, without a statistical confidence claim.

| Workload | Field and points | External µs | kyet µs | Speedup | Q1–Q3 |
| --- | --- | ---: | ---: | ---: | ---: |
| Forward | Binary64, 65,536 | 350.77 | 295.85 | 1.193× | 1.191–1.200 |
| Inverse | Binary64, 65,536 | 352.79 | 287.15 | 1.230× | 1.226–1.235 |
| Forward | Binary128, 65,536 | 860.94 | 634.44 | 1.331× | 1.327–1.337 |
| Inverse | Binary128, 65,536 | 834.00 | 595.10 | 1.404× | 1.402–1.407 |
| Forward | Binary64, 1,048,576 | 8,805.71 | 7,129.94 | 1.248× | 1.219–1.259 |
| Forward | Binary128, 1,048,576 | 22,564.71 | 15,106.60 | 1.502× | 1.474–1.526 |
| Forward, eight columns | Binary64, 65,536 | 2,399.54 | 2,369.00 | 1.010× | 1.006–1.016 |
| Inverse, eight columns | Binary64, 65,536 | 2,328.42 | 2,424.31 | 0.958× | 0.945–0.964 |
| Forward, eight columns | Binary128, 65,536 | 6,510.29 | 5,146.75 | 1.266× | 1.261–1.271 |
| Extension with allocation | Binary64, 16,384 → 65,536 | 472.77 | 297.79 | 1.582× | 1.576–1.594 |
| Extension with allocation | Binary128, 16,384 → 65,536 | 1,027.71 | 606.33 | 1.690× | 1.680–1.698 |
| Forward including both maps | Tower64, 65,536 | 642.42 | 489.85 | 1.310× | 1.308–1.316 |
| Forward including both maps | Tower128, 65,536 | 1,285.08 | 1,347.40 | 0.953× | 0.952–0.958 |

Plonky3 LCH was the selected peer for the single-column polynomial rows and extension. Plonky3 BasisNtt won the eight-column selection. The tower rows use the faster of its polynomial and native tower paths at each size. In-place rows start with a warm buffer and a reused kyet plan. Input reset and allocation are excluded. Both extensions allocate, with a timed message clone on the consuming peer. The tower cases count two coordinate changes and reuse n elements of scratch. See [timing boundaries](../comparison.md#timing-boundaries).

## Effect of pairing and parallelism

The previous implementation performed independent scalar field products across a fused pair of layers. For the new [paired kernel](../../../crates/polynomial/src/additive/kernel.rs), two neighboring columns multiply by the same twiddle. A register shuffle supplies both final polynomial corrections at once. The existing zero-coset branch remains cheaper. Four-column groups avoid scalar tails. Inverse retained the previous arithmetic order because the paired pilot gave little benefit there. Temporary values occupy constant space.

At 65,536 points with eight columns the unshifted forward ratio against the best Cantor competitor moved from 0.861× in the first campaign to 1.010×. The smaller 4,096 × 8 forward case still loses. Across the 168 matched default serial cases on Plonky3 domains, 141 selected ratios favor kyet. Selecting the **lowest ratio** against any peer instead gives 140 wins. This sensitivity comes from one small Tower128 job where the kyet timings differed between peer comparisons. Comparing two speedups from different sessions does not isolate a code change. See [matched revisions](../revisions/README.md) for a controlled comparison.

In the default release build, four- and eight-worker runs each share a single warmed Rayon pool within each process. The common Cantor domain had 64 out of 64 paired medians above one, 59 with Q1 above one and 60 where both passes agreed on the winner. Four-worker Binary64 inverse at 1,048,576 unshifted points was close, at 1.020× with quartiles 0.834× and 1.214×. There is no guaranteed win on every run. Results on Binius64's own basis are a separate group, sensitive to compiler flags.

## Compiler sensitivity

Thin link-time optimization (LTO) changes which peer wins. In the shared thin-LTO serial executable, **Binius64 packed one element at a time** is the fastest external implementation for the four unshifted, single-column Binary128 forward cases on the Plonky3 chain. The speedups are 1.229×, 1.186×, 1.195× and 1.145× in increasing size order. In the default executable Plonky3 is the fastest comparison for each of those cases. The unshifted Binary128 forward at 1,048,576 points therefore falls from a 1.502× lead in the default build to 1.145× with thin LTO. For Binius64's own chain, building with thin LTO also brings every serial ratio below 1.23×. Ratios above 15× in the default build are a compiler warning sign.

| Reused plan or workflow | Default 64 bits | Thin LTO 64 bits | Default 128 bits | Thin LTO 128 bits |
| --- | ---: | ---: | ---: | ---: |
| Cantor, one column | 1.31× | 1.31× | 1.47× | 1.44× |
| Cantor, eight columns | 0.96× | 0.97× | 1.33× | 1.40× |
| Bit directions, one column | 1.75× | 1.75× | 1.62× | 1.62× |
| Bit directions, eight columns | 0.97× | 0.97× | 1.37× | 1.38× |
| Tower coordinates | 1.39× | 1.40× | 0.96× | 0.96× |
| Fourfold extension or padding | 1.67× | 1.66× | 1.89× | 1.87× |

The [grouped results](rollup.tsv) take medians of selected per-case speedups rounded to three decimal places. They also report minima, maxima and win counts. The Cantor and bit-direction groups include both directions and both shifts. Width one uses 256, 4,096, 65,536 and 1,048,576 points. Width eight uses 4,096 and 65,536. Encoding covers unshifted domains only. These groups assign equal weight to cases, independent of size. Ratios below one indicate a slowdown.

### Parallel thin LTO

In a second parallel build with thin LTO, the common Cantor medians favored kyet in 60 of 64 cases. All four regressions occurred at 65,536 Binary64 entries with eight workers. Their ratios ranged from 0.885× to 0.987×, with all four interquartile ranges crossing one. For example, the unshifted inverse took 282.77 µs against Plonky3's 245.85 µs. Thread scheduling costs matter most at the low end of the parallel sweep.

| Workers | Binary64 default | Binary64 thin LTO | Binary128 default | Binary128 thin LTO |
| --- | ---: | ---: | ---: | ---: |
| 4 | 1.31× | 1.39× | 1.47× | 1.51× |
| 8 | 1.23× | 1.11× | 1.37× | 1.32× |

Each cell takes the median over 16 cases, two directions × two shifts × four sizes from 2¹⁶ to 2²² points. On Binius64's own chain the eight-worker thin-LTO median was 1.16× against the fastest packed Binius64 variant. No parallel Plonky3 measurement on that separate chain is included.

## Captures and reproduction

| Build | Raw passes | All comparisons | Fastest external per domain |
| --- | --- | --- | --- |
| Serial | [A](serial-a.tsv) · [B](serial-b.tsv) | [272 cases](serial-summary.tsv) | [172 rows](serial-best.tsv) |
| Serial thin LTO | [A](thin-a.tsv) · [B](thin-b.tsv) | [272 cases](thin-summary.tsv) | [172 rows](thin-best.tsv) |
| Parallel | [A](parallel-a.tsv) · [B](parallel-b.tsv) | [112 cases](parallel-summary.tsv) | [72 rows](parallel-best.tsv) |
| Parallel thin LTO | [A](parallel_thin-a.tsv) · [B](parallel_thin-b.tsv) | [112 cases](parallel_thin-summary.tsv) | [72 rows](parallel_thin-best.tsv) |

All 15,360 timed pairs below passed exact output comparisons. Use Rust 1.100.1 for the standalone package on the same Apple M1 host. Each library in the executable has the same release profile. The main workspace uses Rust 1.92.0. The dependency lock pins [Plonky3](https://github.com/Plonky3/Plonky3/tree/0d803737b681774186cd283b1fd2d8e493655c82) and [Binius64](https://github.com/binius-zk/binius64/tree/caaaf3428591e5dffb49e71535fd511b89d848ce). Run from the report checkout. The measured Rust sources are identical to `779dabd`. The timing sessions used `--offline` once Cargo had fetched dependencies.

```sh
set -eu
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR CARGO_PROFILE_RELEASE_LTO
p=benches/ntt-compare
out=$(mktemp -d)
for mode in serial parallel thin parallel_thin
do
    set --
    case "$mode" in parallel*) set -- --features parallel ;; esac
    case "$mode" in
        *thin) export CARGO_PROFILE_RELEASE_LTO=thin ;;
        *) unset CARGO_PROFILE_RELEASE_LTO ;;
    esac
    cargo +1.100.1 build --locked --release --manifest-path "$p/Cargo.toml" "$@"
    bin="$p/target/release/kyet-ntt-compare"
    "$bin" > "$out/$mode-a.tsv"
    "$bin" --reverse > "$out/$mode-b.tsv"
    jq -nRrf "$p/summary.jq" "$out/$mode-a.tsv" "$out/$mode-b.tsv" > "$out/$mode-summary.tsv"
    jq --arg best yes -nRrf "$p/summary.jq" "$out/$mode-a.tsv" "$out/$mode-b.tsv" > "$out/$mode-best.tsv"
done
unset CARGO_PROFILE_RELEASE_LTO
jq -nRrf reports/additive-ntt/final/rollup.jq "$out"/*-best.tsv
```
