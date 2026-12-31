# SC37 and SC45 matched comparison

Baseline `ba3a7eb955302a7adebc7206f1e355df9ec29128` and candidate `fe89c8c2c075739b611dc16e1073a13e7ed52a35`. Both orders divide baseline by candidate. A value above one favors the candidate.

In order A the baseline ran first. In order B the candidate ran first. Cases kept the same order within each executable. Each time is the unfiltered median of ten block means of at least one millisecond each. The [detailed table](review-matrix.tsv) gives all four times in nanoseconds and both ratios.

A win requires at least 1.05× in both orders. A loss requires the reciprocal or less in both. Split means the faster executable changed. Other includes smaller effects, ties and changes that passed the margin only once. Classification uses unrounded ratios.

| Group | Cases | Wins | Losses | Split | Other |
| --- | ---: | ---: | ---: | ---: | ---: |
| dead/0 | 1 | 0 | 0 | 0 | 1 |
| dead/4 | 1 | 1 | 0 | 0 | 0 |
| dead/9 | 1 | 1 | 0 | 0 | 0 |
| dense/plain | 252 | 204 | 0 | 5 | 43 |
| dense/offset | 252 | 252 | 0 | 0 | 0 |
| dense/scale | 252 | 252 | 0 | 0 | 0 |
| dense/both | 252 | 252 | 0 | 0 | 0 |
| forms | 12 | 4 | 0 | 6 | 2 |
| dots | 30 | 26 | 0 | 1 | 3 |
| stream | 36 | 11 | 0 | 11 | 14 |
| masked | 24 | 8 | 0 | 8 | 8 |
| packed | 6 | 2 | 0 | 1 | 3 |
| all | 1,119 | 1013 | 0 | 32 | 74 |

Compare identical IDs only. The [baseline methods](043-sc37.md) distinguish prover-only checks, whole proofs and standalone openings. Repeated inputs and short blocks limit generalization. The two orders test sensitivity to drift.

Recompute all 44,760 blocks with `python3 -B reports/sumcheck/matrix.py --audit` in a checkout containing both implementation commits.

[sc37-a](runs/review/sc37-a/run.json) ([blocks](runs/review/sc37-a/raw.tsv)) · [sc45-a](runs/review/sc45-a/run.json) ([blocks](runs/review/sc45-a/raw.tsv)) · [sc45-b](runs/review/sc45-b/run.json) ([blocks](runs/review/sc45-b/raw.tsv)) · [sc37-b](runs/review/sc37-b/run.json) ([blocks](runs/review/sc37-b/raw.tsv))
