# SC48 · Held-out comparison of CPU workers

The [SC46 measurements](052-sc46.md) led to a preselected candidate of four pooled workers with a 256-pair minimum. This confirmation changes the seed and reverses the complete case order. It compares times within SC48 only.

Revision `0ed2bf8ca624b8008537f76c568f79a37b4ee122` on `apple-m1` with `macOS-26.6.2-arm64-arm-64bit-Mach-O` and `rustc 1.92.0 (ded5c06cf 2025-12-08)`. Each size restarts SplitMix64 at `0xa43d81bc27e9f065`. The [forward run](runs/confirmation/sc48-a/run.json) starts each pair with the pool. The [reverse run](runs/confirmation/sc48-b/run.json) reverses all 720 cases. The [complete table](confirmation.tsv) includes all 360 matched pairs in nanoseconds.

Each time is the unfiltered median of ten block means from the same executable. Blocks run for at least 1 ms after a transcript check and one warm-up. Both arms request `Direct::Simd` and time claim preparation, allocation, conversion, all folds, thread creation and joins, message delivery, verification and teardown. Witness and challenge generation, independent opening evaluation and the reference transcript are outside timing. Two orders on this host describe the tested grid only.

## Scoped time divided by pooled time

After the first fold each of s ranges starts with 2ⁿ/(4s) pairs. Count one scan each time this meets the minimum, halving after each scan. A single range stays on the scoped path and counts as zero. These are scheduled scans per range.

Wins require the same faster method in both orders. Split includes ties. The two margin columns require at least 1.05× in both orders in the stated direction.

| Group | Pairs | Pool wins | Scoped wins | Split | Pool ≥1.05× | Scoped ≥1.05× | Median ratios A / B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 360 | 225 | 112 | 23 | 209 | 20 | 1.138× / 1.182× |
| Persistent ranges | 270 | 225 | 24 | 21 | 209 | 12 | 1.227× / 1.265× |
| At least two scans | 220 | 213 | 2 | 5 | 207 | 0 | 1.293× / 1.301× |
| 0 scans | 90 | 0 | 88 | 2 | 0 | 8 | 0.977× / 0.985× |
| 1 scan | 50 | 12 | 22 | 16 | 2 | 12 | 0.975× / 1.009× |
| 2 scans | 20 | 18 | 2 | 0 | 15 | 0 | 1.158× / 1.184× |
| 3 scans | 40 | 37 | 0 | 3 | 36 | 0 | 1.171× / 1.186× |
| 4 scans | 30 | 29 | 0 | 1 | 28 | 0 | 1.385× / 1.388× |
| 5 scans | 40 | 40 | 0 | 0 | 40 | 0 | 1.296× / 1.373× |
| 6 scans | 30 | 29 | 0 | 1 | 29 | 0 | 1.403× / 1.426× |
| 7 scans | 20 | 20 | 0 | 0 | 20 | 0 | 1.623× / 1.520× |
| 8 scans | 20 | 20 | 0 | 0 | 20 | 0 | 1.415× / 1.368× |
| 9 scans | 10 | 10 | 0 | 0 | 9 | 0 | 1.563× / 1.281× |
| 10 scans | 10 | 10 | 0 | 0 | 10 | 0 | 1.206× / 1.223× |
| n = 8 | 90 | 0 | 88 | 2 | 0 | 8 | 0.977× / 0.985× |
| n = 16 | 90 | 60 | 14 | 16 | 49 | 6 | 1.123× / 1.169× |
| n = 18 | 90 | 80 | 10 | 0 | 78 | 6 | 1.297× / 1.297× |
| n = 20 | 90 | 85 | 0 | 5 | 82 | 0 | 1.278× / 1.259× |
| 4/256, n ≥ 16 | 30 | 30 | 0 | 0 | 29 | 0 | 1.616× / 1.583× |
| 4/2048, n ≥ 16 | 30 | 29 | 0 | 1 | 28 | 0 | 1.262× / 1.268× |
| 8/2048, n ≥ 16 | 30 | 20 | 8 | 2 | 20 | 6 | 1.179× / 1.196× |

## Absolute time across the 18 settings

For each size the table shows the median of ten proof times across five shapes and two packet formats, in milliseconds. Rank settings separately on each shape, size, packet and order before taking any cross-fixture medians. Fastest includes ties. Within 5% means time ≤ 1.05 times the fastest. The last column counts fixtures where each setting was fastest in both orders.

| Method | Workers/minimum | n = 16 A / B | n = 18 A / B | n = 20 A / B | Fastest / 60 | Within 5% / 60 | Fastest twice / 30 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| pooled | 2/256 | 0.612 / 0.638 | 2.196 / 2.199 | 8.605 / 9.154 | 0 | 0 | 0 |
| pooled | 2/2048 | 0.613 / 0.678 | 2.076 / 2.410 | 9.172 / 9.166 | 2 | 5 | 0 |
| pooled | 2/8192 | 0.684 / 0.818 | 2.294 / 2.703 | 9.324 / 9.827 | 1 | 2 | 0 |
| pooled | 4/256 | 0.463 / 0.474 | 1.247 / 1.704 | 5.474 / 7.129 | 33 | 43 | 10 |
| pooled | 4/2048 | 0.530 / 0.555 | 1.519 / 1.685 | 6.444 / 7.286 | 8 | 16 | 3 |
| pooled | 4/8192 | 0.647 / 0.792 | 1.988 / 2.229 | 8.635 / 7.967 | 0 | 1 | 0 |
| pooled | 8/256 | 0.589 / 0.634 | 1.659 / 1.685 | 6.534 / 6.500 | 7 | 12 | 0 |
| pooled | 8/2048 | 0.752 / 0.811 | 1.975 / 1.799 | 6.989 / 6.210 | 6 | 10 | 0 |
| pooled | 8/8192 | 0.693 / 0.732 | 2.735 / 2.488 | 8.142 / 6.600 | 0 | 3 | 0 |
| scoped | 2/256 | 0.747 / 0.840 | 2.807 / 2.808 | 10.361 / 10.935 | 0 | 0 | 0 |
| scoped | 2/2048 | 0.664 / 0.783 | 2.537 / 2.944 | 10.573 / 10.954 | 0 | 0 | 0 |
| scoped | 2/8192 | 0.675 / 0.861 | 2.550 / 3.336 | 10.326 / 12.590 | 2 | 4 | 0 |
| scoped | 4/256 | 0.709 / 0.702 | 2.038 / 2.547 | 7.641 / 9.133 | 0 | 0 | 0 |
| scoped | 4/2048 | 0.604 / 0.622 | 1.975 / 2.170 | 7.885 / 8.959 | 0 | 0 | 0 |
| scoped | 4/8192 | 0.644 / 0.773 | 2.082 / 2.293 | 9.254 / 9.173 | 0 | 2 | 0 |
| scoped | 8/256 | 0.809 / 0.870 | 2.373 / 2.358 | 8.526 / 8.635 | 0 | 0 | 0 |
| scoped | 8/2048 | 0.658 / 0.667 | 2.192 / 1.956 | 8.376 / 7.467 | 0 | 0 | 0 |
| scoped | 8/8192 | 0.690 / 0.712 | 2.076 / 1.921 | 8.510 / 6.265 | 1 | 3 | 0 |

### Individual pooled proofs

Times are in milliseconds. The last column compares the preselected 4/256 with the fastest of all 18 choices for that fixture and order. Ratios above one mean 4/256 took longer.

| n | Shape | Packet | 4/256 A / B | 4/2048 A / B | 8/2048 A / B | 4/256 time ÷ fastest A / B |
| ---: | --- | --- | ---: | ---: | ---: | ---: |
| 16 | product | full | 0.322 / 0.307 | 0.323 / 0.335 | 0.467 / 0.495 | 1.000× / 1.000× |
| 16 | product | compressed | 0.327 / 0.309 | 0.322 / 0.322 | 0.465 / 0.474 | 1.254× / 1.000× |
| 16 | cubic | full | 0.484 / 0.500 | 0.532 / 0.551 | 0.754 / 0.825 | 1.000× / 1.000× |
| 16 | cubic | compressed | 0.495 / 0.458 | 0.529 / 0.560 | 0.750 / 0.810 | 1.000× / 1.000× |
| 16 | mixed | full | 0.673 / 0.535 | 0.716 / 0.586 | 0.812 / 0.869 | 1.169× / 1.000× |
| 16 | mixed | compressed | 0.678 / 0.493 | 0.617 / 0.585 | 0.869 / 0.947 | 1.126× / 1.000× |
| 16 | affine | full | 0.472 / 0.492 | 0.546 / 0.586 | 0.876 / 0.816 | 1.000× / 1.000× |
| 16 | affine | compressed | 0.453 / 0.491 | 0.541 / 0.588 | 0.859 / 0.811 | 1.000× / 1.000× |
| 16 | square | full | 0.208 / 0.204 | 0.197 / 0.192 | 0.294 / 0.333 | 1.211× / 1.154× |
| 16 | square | compressed | 0.217 / 0.206 | 0.203 / 0.193 | 0.314 / 0.334 | 1.247× / 1.139× |
| 18 | product | full | 0.641 / 0.862 | 0.720 / 0.886 | 1.023 / 0.978 | 1.000× / 1.000× |
| 18 | product | compressed | 0.647 / 0.773 | 0.717 / 0.799 | 1.033 / 0.979 | 1.000× / 1.000× |
| 18 | cubic | full | 1.198 / 1.759 | 1.521 / 1.682 | 1.951 / 1.808 | 1.000× / 1.046× |
| 18 | cubic | compressed | 1.297 / 1.697 | 1.518 / 1.688 | 2.000 / 1.806 | 1.000× / 1.037× |
| 18 | mixed | full | 1.332 / 1.711 | 1.649 / 2.744 | 2.125 / 1.924 | 1.000× / 1.000× |
| 18 | mixed | compressed | 1.421 / 1.744 | 2.202 / 2.674 | 2.135 / 1.937 | 1.000× / 1.000× |
| 18 | affine | full | 1.413 / 1.923 | 2.106 / 2.045 | 2.107 / 1.905 | 1.000× / 1.024× |
| 18 | affine | compressed | 1.420 / 1.713 | 1.668 / 1.833 | 2.111 / 1.792 | 1.000× / 1.000× |
| 18 | square | full | 0.387 / 0.418 | 0.370 / 0.400 | 0.537 / 0.547 | 1.047× / 1.044× |
| 18 | square | compressed | 0.387 / 0.421 | 0.370 / 0.403 | 0.509 / 0.544 | 1.047× / 1.046× |
| 20 | product | full | 2.688 / 3.132 | 2.946 / 3.165 | 2.883 / 2.893 | 1.000× / 1.083× |
| 20 | product | compressed | 2.707 / 3.116 | 2.953 / 3.166 | 2.941 / 2.926 | 1.000× / 1.065× |
| 20 | cubic | full | 5.452 / 7.138 | 6.420 / 7.277 | 7.193 / 6.195 | 1.000× / 1.152× |
| 20 | cubic | compressed | 6.309 / 7.119 | 6.468 / 7.295 | 7.360 / 6.226 | 1.000× / 1.202× |
| 20 | mixed | full | 5.600 / 9.944 | 8.317 / 7.927 | 7.050 / 6.468 | 1.000× / 1.537× |
| 20 | mixed | compressed | 9.259 / 8.444 | 8.245 / 7.942 | 6.927 / 6.432 | 1.382× / 1.313× |
| 20 | affine | full | 5.496 / 7.759 | 6.973 / 7.998 | 8.190 / 7.496 | 1.000× / 1.142× |
| 20 | affine | compressed | 9.274 / 7.778 | 9.501 / 7.961 | 8.251 / 6.464 | 1.174× / 1.203× |
| 20 | square | full | 1.134 / 1.133 | 1.111 / 1.137 | 1.533 / 1.469 | 1.021× / 1.000× |
| 20 | square | compressed | 1.135 / 1.139 | 1.110 / 1.127 | 1.643 / 1.206 | 1.022× / 1.011× |

## Reducing the worker limit at a fixed minimum

At these two settings eight workers have one persistent scan each. Four have two. Both arms use the pool. Divide eight-worker time by four-worker time, so ratios above one favor four. Changing the limit affects the first scan, fold, partitioning and serial tail as well as worker reuse.

| n | Minimum | Pairs | Four faster twice | Eight faster twice | Split | Four ≥1.05× | Eight ≥1.05× | Median ratios A / B |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 2048 | 10 | 10 | 0 | 0 | 10 | 0 | 1.445× / 1.480× |
| 18 | 8192 | 10 | 8 | 1 | 1 | 7 | 1 | 1.376× / 1.139× |

| n | Minimum | Shape | Packet | Eight A / B, ms | Four A / B, ms | Speedup A / B |
| ---: | ---: | --- | --- | ---: | ---: | ---: |
| 16 | 2048 | product | full | 0.467 / 0.495 | 0.323 / 0.335 | 1.445× / 1.476× |
| 16 | 2048 | product | compressed | 0.465 / 0.474 | 0.322 / 0.322 | 1.445× / 1.472× |
| 16 | 2048 | cubic | full | 0.754 / 0.825 | 0.532 / 0.551 | 1.418× / 1.497× |
| 16 | 2048 | cubic | compressed | 0.750 / 0.810 | 0.529 / 0.560 | 1.417× / 1.448× |
| 16 | 2048 | mixed | full | 0.812 / 0.869 | 0.716 / 0.586 | 1.135× / 1.484× |
| 16 | 2048 | mixed | compressed | 0.869 / 0.947 | 0.617 / 0.585 | 1.408× / 1.620× |
| 16 | 2048 | affine | full | 0.876 / 0.816 | 0.546 / 0.586 | 1.604× / 1.393× |
| 16 | 2048 | affine | compressed | 0.859 / 0.811 | 0.541 / 0.588 | 1.588× / 1.380× |
| 16 | 2048 | square | full | 0.294 / 0.333 | 0.197 / 0.192 | 1.490× / 1.736× |
| 16 | 2048 | square | compressed | 0.314 / 0.334 | 0.203 / 0.193 | 1.546× / 1.728× |
| 18 | 8192 | product | full | 1.302 / 1.254 | 0.897 / 0.991 | 1.451× / 1.266× |
| 18 | 8192 | product | compressed | 1.309 / 1.288 | 0.978 / 0.994 | 1.338× / 1.296× |
| 18 | 8192 | cubic | full | 2.735 / 2.537 | 1.983 / 2.228 | 1.379× / 1.138× |
| 18 | 8192 | cubic | compressed | 2.735 / 2.539 | 1.992 / 2.229 | 1.373× / 1.139× |
| 18 | 8192 | mixed | full | 2.854 / 2.827 | 2.835 / 3.150 | 1.007× / 0.897× |
| 18 | 8192 | mixed | compressed | 2.846 / 2.633 | 3.086 / 3.168 | 0.922× / 0.831× |
| 18 | 8192 | affine | full | 3.058 / 2.638 | 2.127 / 2.360 | 1.438× / 1.118× |
| 18 | 8192 | affine | compressed | 2.787 / 2.440 | 2.140 / 2.366 | 1.302× / 1.031× |
| 18 | 8192 | square | full | 0.589 / 0.657 | 0.412 / 0.454 | 1.431× / 1.446× |
| 18 | 8192 | square | compressed | 0.592 / 0.708 | 0.410 / 0.455 | 1.444× / 1.555× |

## Reproduction

From the measured revision, build under the shared lock and record under the exclusive timing lock using fresh destinations. Run the audit from the report revision with the measured commit available.

```sh
python3 -B reports/sumcheck/review.py build replay48
python3 -B reports/sumcheck/review.py run sc48-a replay48 poolconfirm/
python3 -B reports/sumcheck/review.py run sc48-b replay48 poolconfirm/ --reverse
python3 -B reports/sumcheck/pool_confirm.py --audit
```
