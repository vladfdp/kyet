# SC46 · Persistent worker comparisons

Measured `f4d99a5ea05413a1750d1a1b108a25578dd349fd` with `apple-m1` on `macOS-26.6.2-arm64-arm-64bit-Mach-O`.
The [first run](runs/review/sc46-a/run.json) measures the pool first in every pair.
The [second run](runs/review/sc46-b/run.json) measures scoped workers first.
Both runs use the same release benchmark executable and fixtures.
The [complete table](pool-results.tsv) lists all 360 matched pairs in nanoseconds.

Each time is the median of ten block averages after one warm-up and a full transcript check.
Each block runs complete proofs for at least 1 ms and includes clock polling.
No observations were removed. Speedup is scoped time divided by pooled time.
A win requires the same faster method in both orders. Split includes ties.
The two 1.05× columns require that margin in both orders.
These counts summarize the chosen grid on one host. They are not confidence intervals.

| Group | Pairs | Pool wins | Scoped wins | Split | Pool ≥1.05× | Scoped ≥1.05× | Median ratios A / B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| All | 360 | 225 | 58 | 77 | 215 | 19 | 1.164× / 1.171× |
| Persistent ranges | 270 | 225 | 22 | 23 | 215 | 6 | 1.236× / 1.272× |
| No persistent ranges | 90 | 0 | 36 | 54 | 0 | 13 | 0.944× / 1.073× |
| n 8 | 90 | 0 | 36 | 54 | 0 | 13 | 0.944× / 1.073× |
| n 16 | 90 | 54 | 15 | 21 | 48 | 2 | 1.095× / 1.189× |
| n 18 | 90 | 81 | 7 | 2 | 80 | 4 | 1.276× / 1.305× |
| n 20 | 90 | 90 | 0 | 0 | 87 | 0 | 1.287× / 1.289× |
| shape product | 72 | 44 | 21 | 7 | 44 | 5 | 1.210× / 1.192× |
| shape cubic | 72 | 43 | 4 | 25 | 38 | 4 | 1.097× / 1.131× |
| shape mixed | 72 | 47 | 4 | 21 | 43 | 1 | 1.137× / 1.192× |
| shape affine | 72 | 45 | 3 | 24 | 44 | 1 | 1.148× / 1.163× |
| shape square | 72 | 46 | 26 | 0 | 46 | 8 | 1.447× / 1.460× |
| packet full | 180 | 113 | 29 | 38 | 105 | 17 | 1.162× / 1.202× |
| packet compressed | 180 | 112 | 29 | 39 | 110 | 2 | 1.175× / 1.162× |
| count 2 | 120 | 83 | 16 | 21 | 80 | 6 | 1.162× / 1.166× |
| count 4 | 120 | 80 | 14 | 26 | 76 | 5 | 1.194× / 1.243× |
| count 8 | 120 | 62 | 28 | 30 | 59 | 8 | 1.042× / 1.131× |
| cutoff 256 | 120 | 90 | 12 | 18 | 88 | 5 | 1.290× / 1.358× |
| cutoff 2048 | 120 | 80 | 19 | 21 | 78 | 6 | 1.187× / 1.175× |
| cutoff 8192 | 120 | 55 | 27 | 38 | 49 | 8 | 0.986× / 1.125× |

Requests too small to create persistent ranges retain the existing scoped path.
The first round can still use scoped workers. The other rows compare complete
schedules, including the cost of splitting and joining tables.

## Four workers, a 2,048-pair minimum and full messages

| Inputs | Variables | Scoped A / B, ms | Pooled A / B, ms | Speedup A / B |
| --- | ---: | ---: | ---: | ---: |
| product | 8 | 0.002391 / 0.002387 | 0.002522 / 0.002527 | 0.948× / 0.944× |
| cubic | 8 | 0.004262 / 0.004847 | 0.004534 / 0.004413 | 0.940× / 1.098× |
| mixed | 8 | 0.004506 / 0.005076 | 0.004778 / 0.004639 | 0.943× / 1.094× |
| affine | 8 | 0.004685 / 0.005307 | 0.005002 / 0.004910 | 0.937× / 1.081× |
| square | 8 | 0.001256 / 0.001238 | 0.001331 / 0.001314 | 0.944× / 0.943× |
| product | 16 | 0.402861 / 0.392070 | 0.331347 / 0.320281 | 1.216× / 1.224× |
| cubic | 16 | 0.605375 / 0.603646 | 0.525635 / 0.588719 | 1.152× / 1.025× |
| mixed | 16 | 0.711125 / 0.730563 | 0.653229 / 0.586073 | 1.089× / 1.247× |
| affine | 16 | 0.670687 / 0.723083 | 0.553407 / 0.583438 | 1.212× / 1.239× |
| square | 16 | 0.259136 / 0.265953 | 0.211925 / 0.195222 | 1.223× / 1.362× |
| product | 18 | 0.876938 / 1.310688 | 0.686854 / 0.725969 | 1.277× / 1.805× |
| cubic | 18 | 1.750458 / 1.993771 | 1.275916 / 1.689542 | 1.372× / 1.180× |
| mixed | 18 | 2.104833 / 2.331833 | 1.521916 / 1.654230 | 1.383× / 1.410× |
| affine | 18 | 2.156001 / 2.288187 | 1.643938 / 1.654542 | 1.311× / 1.383× |
| square | 18 | 0.748521 / 0.799781 | 0.379222 / 0.399444 | 1.974× / 2.002× |
| product | 20 | 4.880000 / 4.876374 | 4.198646 / 2.928146 | 1.162× / 1.665× |
| cubic | 20 | 7.788105 / 7.918626 | 6.394334 / 6.445145 | 1.218× / 1.229× |
| mixed | 20 | 9.410312 / 9.437917 | 6.919791 / 6.966146 | 1.360× / 1.355× |
| affine | 20 | 9.422187 / 9.447792 | 6.923167 / 6.952999 | 1.361× / 1.359× |
| square | 20 | 2.887250 / 2.920729 | 1.117584 / 1.140500 | 2.583× / 2.561× |

## Reproduction

The product, cubic and square use Binary64 inputs. The mixed cubic uses
F2, Binary64 and Quadratic128. The affine case scales that cubic by
`1 + Y` and adds the same constant. Each size restarts SplitMix64 at
`0xffc7451a8e63019b`. Witnesses, challenges, independent openings and
full convolution checks are prepared outside timing. Both arms include
typed SIMD preparation, allocation, conversion, all folds, worker creation
and joins, message delivery, verification, opening comparison and teardown.

From the measured revision, build in a clean worktree under the shared
build lock. Hold the exclusive timing lock for both runs. The run IDs
below require fresh local destinations. To verify the committed results
run the final command on the report branch with the measured commit available.

```sh
python3 -B reports/sumcheck/review.py build replay46
python3 -B reports/sumcheck/review.py run sc46-a replay46 pool/
python3 -B reports/sumcheck/review.py run sc46-b replay46 pool/ --reverse
python3 -B reports/sumcheck/pool_review.py --audit
```
