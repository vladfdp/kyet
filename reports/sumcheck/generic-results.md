# SC47 · Generic prover comparisons

Measured `39c474b302f16fe4b9f2d5042e14a392708df714` on `macOS-26.6.2-arm64-arm-64bit-Mach-O`
with `apple-m1` and `rustc 1.92.0 (ded5c06cf 2025-12-08)` in the locked bench profile.
The [metadata](runs/generic/metadata.json) records settings and snapshot hashes.
The [flat batches](runs/generic/samples.tsv) reproduce all eight snapshots.
The [paired table](generic-results.tsv) gives raw and filtered medians in ns per proof,
retained counts and filtered baseline ÷ candidate ratios for orders A and B.

Each raw median uses 10 batch averages. Filtered medians retain
averages in [Q1 − 3×IQR, Q3 + 3×IQR] using inclusive quartiles. A measures the baseline
first and B measures the candidate first. Wins and losses require agreement in both
orders. Split includes ties. Margin wins require both ratios ≥1.05 and margin losses
require both ratios ≤1/1.05. Wins favor the selected or SIMD candidate.
The last column reports the median of case ratios separately for each order.

| Group | Pairs | Wins | Losses | Split | Wins ≥1.05× | Losses ≥1.05× | Median A / B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| check | 144 | 93 | 26 | 25 | 85 | 5 | 1.532× / 1.497× |
| check stage prepare | 48 | 30 | 10 | 8 | 29 | 2 | 2.166× / 2.050× |
| check stage supplied | 48 | 33 | 8 | 7 | 28 | 2 | 1.770× / 1.598× |
| check stage total | 48 | 30 | 8 | 10 | 28 | 1 | 1.454× / 1.422× |
| check n 7 | 33 | 11 | 9 | 13 | 4 | 3 | 1.008× / 0.992× |
| check n 8 | 33 | 25 | 5 | 3 | 24 | 0 | 1.655× / 1.510× |
| check n 12 | 33 | 24 | 6 | 3 | 24 | 1 | 1.897× / 1.832× |
| check n 16 | 33 | 24 | 5 | 4 | 24 | 1 | 1.735× / 1.923× |
| check n 18 | 12 | 9 | 1 | 2 | 9 | 0 | 1.809× / 1.811× |
| scale | 19 | 19 | 0 | 0 | 19 | 0 | 2.406× / 2.246× |
| scale n 8 | 2 | 2 | 0 | 0 | 2 | 0 | 4.792× / 4.814× |
| scale n 12 | 2 | 2 | 0 | 0 | 2 | 0 | 6.424× / 6.126× |
| scale n 16 | 5 | 5 | 0 | 0 | 5 | 0 | 1.967× / 1.905× |
| scale n 18 | 5 | 5 | 0 | 0 | 5 | 0 | 2.254× / 2.215× |
| scale n 20 | 5 | 5 | 0 | 0 | 5 | 0 | 2.406× / 2.395× |

## Timed work

Check compares one-worker `previous` (generic) with `selected` (automatic),
using seed `0x71b4983a26d51ce7`. Total computes the initial claim separately,
supplied starts from an existing claim and prepare computes it during preparation.
Scale compares `scale_generic4` with `scale_threads4` (SIMD) at four requested
workers, including preparation and ordered opening checks, seed `0x6a09e667c39d52f1`.
For mixed10 the SIMD path groups eight selectors and recovers their original openings.
These are whole-proof comparisons. Both suites include allocation, conversion,
binding, full messages and verification. Fixture generation, reference checks and
independent opening computation are outside timing.

Inputs are dense low-bit-first tables. Extension uses three Quadratic128 columns.
Mixed, mixed10, constant and permuted use F2, Binary64 and Quadratic128.
Other shapes use Binary64. All challenges are Quadratic128.

## Reproduction

Use the measured clean revision, fresh destinations and the exclusive timing lock.
The recorder has no timestamps. The loop gives the operator’s recorded order.

```sh
(
for order in a b; do
  set -- previous selected scale_generic4 scale_threads4
  if [ "$order" = b ]; then set -- scale_threads4 scale_generic4 selected previous; fi
  for mode in "$@"; do
    case $mode in scale_*) suite=scale ;; *) suite=check ;; esac
    KYET_SUMCHECK=$mode python3 -B benches/record.py --run "sc47-$order-$mode" \
      --features kyet-sumcheck/parallel --filter "^sumcheck/${suite}_" \
      --measurement-time 0.06 --nresamples 1000 --sample-size 10 --warm-up-time 0.02 || exit 1
  done
done
)
```

On the report branch run `python3 -B reports/sumcheck/generic_check.py --audit`
to verify the committed evidence offline. Add `--raw` to check the original local
snapshots byte for byte. Add `--git` to verify benchmark sources, manifests and
the lockfile at the recorded revision. Omit all flags to regenerate the archive.
