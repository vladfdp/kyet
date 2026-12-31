# SC45 isolated and combined changes

These [matched cases](factors.tsv) compare successive implementations in two executable orders. F runs the listed builds left to right and R runs them right to left. The order inside each executable stays fixed. Times are unfiltered medians of ten block means, each covering at least one millisecond. Ratios divide control by candidate.

A win requires at least 1.05× twice. A loss requires the reciprocal or less twice. Split means the faster executable changed. Other includes smaller effects, ties and one-order changes. All decisions use exact values before display rounding. Contrasts reuse observations. Counts across rows are not independent.

| Group | Control → candidate | Cases | Median ratio F / R | Wins | Losses | Split | Other |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| squares | c38 → c39 | 108 | 1.646× / 1.640× | 82 | 0 | 20 | 6 |
| wrappers | c39 → c40 | 180 | 3.323× / 3.525× | 151 | 9 | 12 | 8 |
| workers | c40 → c41 | 180 | 1.085× / 1.078× | 101 | 0 | 43 | 36 |
| buffers | c41 → c42 | 48 | 1.015× / 1.027× | 0 | 0 | 12 | 36 |
| dots | c42 → c43s | 30 | 0.997× / 1.010× | 12 | 0 | 8 | 10 |
| dots | c42 → c43m | 30 | 9.186× / 8.401× | 24 | 0 | 6 | 0 |
| dots | c42 → c43b | 30 | 9.720× / 10.251× | 24 | 0 | 3 | 3 |
| dots | c43s → c43b | 30 | 5.939× / 5.870× | 24 | 0 | 1 | 5 |
| dots | c43m → c43b | 30 | 1.010× / 1.106× | 8 | 0 | 13 | 9 |
| masks | c43b → c44h | 24 | 1.002× / 1.007× | 4 | 0 | 12 | 8 |
| masks | c43b → c44m | 24 | 0.998× / 0.996× | 4 | 0 | 8 | 12 |
| masks | c43b → c44b | 24 | 1.004× / 1.001× | 4 | 0 | 6 | 14 |
| masks | c44h → c44b | 24 | 1.002× / 0.997× | 4 | 0 | 10 | 10 |
| masks | c44m → c44b | 24 | 1.006× / 1.003× | 4 | 0 | 6 | 14 |
| packed | c43b → c44b | 6 | 1.013× / 1.011× | 1 | 0 | 1 | 4 |
| pending | c44b → c45 | 468 | 1.009× / 1.076× | 153 | 11 | 127 | 177 |

## Wins / losses by group

For workers the one-worker and explicit SIMD arms are controls. At eight variables the cutoff prevents thread creation. Dots use c43s for squares, c43m for merging and c43b for both. Masks use c44h for handoff, c44m for marginal sums and c44b for both. The handoff change applies only at depth four. Packed openings use the shared marginal reduction from 256 bytes per column. The pending-message comparison covers three square fields with every wrapper and a plain product control. Buffers cover both materialized forms and streamed final pairs.

| Method / worker limit / variables | Cases | c40 → c41 |
| --- | ---: | ---: |
| prepare / 1 / 8 | 10 | 0 / 0 |
| prepare / 4 / 8 | 10 | 10 / 0 |
| claim / 1 / 8 | 10 | 0 / 0 |
| claim / 4 / 8 | 10 | 10 / 0 |
| simd / 1 / 8 | 10 | 0 / 0 |
| simd / 4 / 8 | 10 | 0 / 0 |
| prepare / 1 / 16 | 10 | 6 / 0 |
| prepare / 4 / 16 | 10 | 10 / 0 |
| claim / 1 / 16 | 10 | 4 / 0 |
| claim / 4 / 16 | 10 | 10 / 0 |
| simd / 1 / 16 | 10 | 5 / 0 |
| simd / 4 / 16 | 10 | 3 / 0 |
| prepare / 1 / 18 | 10 | 2 / 0 |
| prepare / 4 / 18 | 10 | 10 / 0 |
| claim / 1 / 18 | 10 | 9 / 0 |
| claim / 4 / 18 | 10 | 10 / 0 |
| simd / 1 / 18 | 10 | 8 / 0 |
| simd / 4 / 18 | 10 | 4 / 0 |

| Dot shape | Cases | c42 → c43s | c42 → c43m | c42 → c43b | c43s → c43b | c43m → c43b |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| distinct | 6 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| duplicates | 6 | 0 / 0 | 6 / 0 | 6 / 0 | 6 / 0 | 0 / 0 |
| cancel | 6 | 0 / 0 | 6 / 0 | 6 / 0 | 6 / 0 | 0 / 0 |
| square | 6 | 6 / 0 | 6 / 0 | 6 / 0 | 6 / 0 | 4 / 0 |
| mixed | 6 | 6 / 0 | 6 / 0 | 6 / 0 | 6 / 0 | 4 / 0 |

| Delay / worker limit / variables | Cases | c43b → c44h | c43b → c44m | c43b → c44b | c44h → c44b | c44m → c44b |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| d3 / w1 / 8 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d3 / w4 / 8 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d4 / w1 / 8 | 2 | 2 / 0 | 2 / 0 | 2 / 0 | 2 / 0 | 2 / 0 |
| d4 / w4 / 8 | 2 | 2 / 0 | 2 / 0 | 2 / 0 | 2 / 0 | 2 / 0 |
| d3 / w1 / 16 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d3 / w4 / 16 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d4 / w1 / 16 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d4 / w4 / 16 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d3 / w1 / 18 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d3 / w4 / 18 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d4 / w1 / 18 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |
| d4 / w4 / 18 | 2 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 | 0 / 0 |

## Evidence

See the [timing boundaries](043-sc37.md) and each build’s original manifest for the commit, compiler and flags. The records below each have a sibling raw.tsv. Recheck the 40 runs, 43,920 blocks and both output files with `python3 -B reports/sumcheck/factors.py --audit`.

[c38 at 593c8e2182](runs/review/sc38-a/run.json) · [c39 at f2c990314f](runs/review/sc39-a/run.json) · [c40 at 8731da9d71](runs/review/sc40-a/run.json) · [c41 at 8602e79307](runs/review/sc41-a/run.json) · [c42 at c90fb8b4ae](runs/review/sc42-a/run.json) · [c43b at 24aac3f99f](runs/review/sc43-b/run.json) · [c43m at d965cb6f78](runs/review/sc43-m/run.json) · [c43s at d7dc06b3d8](runs/review/sc43-s/run.json) · [c44b at 3c763fc788](runs/review/sc44-b/run.json) · [c44h at b5eb66b9c4](runs/review/sc44-h/run.json) · [c44m at de4c6fa0c7](runs/review/sc44-m/run.json) · [c45 at fe89c8c2c0](runs/review/sc45-a/run.json)

| Group | Builds, in forward order |
| --- | --- |
| squares | c38 [F](runs/review/factor-squares-f-c38/run.json) [R](runs/review/factor-squares-r-c38/run.json) · c39 [F](runs/review/factor-squares-f-c39/run.json) [R](runs/review/factor-squares-r-c39/run.json) |
| wrappers | c39 [F](runs/review/factor-wrappers-f-c39/run.json) [R](runs/review/factor-wrappers-r-c39/run.json) · c40 [F](runs/review/factor-wrappers-f-c40/run.json) [R](runs/review/factor-wrappers-r-c40/run.json) |
| workers | c40 [F](runs/review/factor-workers-f-c40/run.json) [R](runs/review/factor-workers-r-c40/run.json) · c41 [F](runs/review/factor-workers-f-c41/run.json) [R](runs/review/factor-workers-r-c41/run.json) |
| buffers | c41 [F](runs/review/factor-buffers-f-c41/run.json) [R](runs/review/factor-buffers-r-c41/run.json) · c42 [F](runs/review/factor-buffers-f-c42/run.json) [R](runs/review/factor-buffers-r-c42/run.json) |
| dots | c42 [F](runs/review/factor-dots-f-c42/run.json) [R](runs/review/factor-dots-r-c42/run.json) · c43s [F](runs/review/factor-dots-f-c43s/run.json) [R](runs/review/factor-dots-r-c43s/run.json) · c43m [F](runs/review/factor-dots-f-c43m/run.json) [R](runs/review/factor-dots-r-c43m/run.json) · c43b [F](runs/review/factor-dots-f-c43b/run.json) [R](runs/review/factor-dots-r-c43b/run.json) |
| masks | c43b [F](runs/review/factor-masks-f-c43b/run.json) [R](runs/review/factor-masks-r-c43b/run.json) · c44h [F](runs/review/factor-masks-f-c44h/run.json) [R](runs/review/factor-masks-r-c44h/run.json) · c44m [F](runs/review/factor-masks-f-c44m/run.json) [R](runs/review/factor-masks-r-c44m/run.json) · c44b [F](runs/review/factor-masks-f-c44b/run.json) [R](runs/review/factor-masks-r-c44b/run.json) |
| packed | c43b [F](runs/review/factor-packed-f-c43b/run.json) [R](runs/review/factor-packed-r-c43b/run.json) · c44b [F](runs/review/factor-packed-f-c44b/run.json) [R](runs/review/factor-packed-r-c44b/run.json) |
| pending | c44b [F](runs/review/factor-pending-f-c44b/run.json) [R](runs/review/factor-pending-r-c44b/run.json) · c45 [F](runs/review/factor-pending-f-c45/run.json) [R](runs/review/factor-pending-r-c45/run.json) |
