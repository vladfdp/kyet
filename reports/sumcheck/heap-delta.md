# Serial heap requests across the review changes

Before [heap37](runs/review/heap37/heap.json) at `6d0c09ff32de34a36c6acb270a14ce06379f5d46`.
After [heap45](runs/review/heap45/heap.json) at `fe89c8c2c075739b611dc16e1073a13e7ed52a35`.

The [96 matched rows](heap-delta.tsv) cover 8, 16 and 18 variables. Each recording required identical results in two processes and a return to the starting live byte count. One invocation follows an untimed warmup. The fixtures, independent openings and reference traces are already live. Only serial operations are counted.

Peak extra bytes measure the largest increase in live allocation sizes. Requested bytes sum all successful requests, including the full new size on each resize. Calls include resizes. Neither counter measures RSS, stack scratch or elapsed time. Positive deltas mean increases.

| Counter | Lower | Same | Higher | Largest saving | Largest increase |
| --- | ---: | ---: | ---: | ---: | ---: |
| peak_extra_bytes | 46 | 20 | 30 | 4,194,304 | 1,592 |
| requested_bytes | 40 | 26 | 30 | 4,416 | 1,592 |
| allocation_calls | 40 | 26 | 30 | 5 | 1 |
| realloc_calls | 0 | 96 | 0 | 0 | 0 |

## Full delivery and packed openings at 18 variables, plus every regression

These rows include every increase, even when other counters fell. Releasing one form at a time can reduce the peak while requesting the same total space. Smaller temporary tables can cut requests without changing a peak dominated by folded columns.

| Case | Peak B before | Peak B after | Δ peak B | Δ requested B | Δ calls | Δ resizes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| storage/dots/cancel/compact/16 | 2,107,728 | 2,109,288 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/cancel/compact/18 | 8,399,216 | 8,400,776 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/cancel/compact/8 | 18,640 | 20,200 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/cancel/full/16 | 2,107,664 | 2,109,224 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/cancel/full/18 | 8,399,152 | 8,400,712 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/cancel/full/8 | 18,576 | 20,136 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/distinct/compact/16 | 2,098,608 | 2,098,760 | +152 | +152 | +1 | 0 |
| storage/dots/distinct/compact/18 | 8,390,096 | 8,390,248 | +152 | +152 | +1 | 0 |
| storage/dots/distinct/compact/8 | 9,520 | 9,672 | +152 | +152 | +1 | 0 |
| storage/dots/distinct/full/16 | 2,098,544 | 2,098,696 | +152 | +152 | +1 | 0 |
| storage/dots/distinct/full/18 | 8,390,032 | 8,390,184 | +152 | +152 | +1 | 0 |
| storage/dots/distinct/full/8 | 9,456 | 9,608 | +152 | +152 | +1 | 0 |
| storage/dots/duplicates/compact/16 | 2,107,728 | 2,109,288 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/duplicates/compact/18 | 8,399,216 | 8,400,776 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/duplicates/compact/8 | 18,640 | 20,200 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/duplicates/full/16 | 2,107,664 | 2,109,224 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/duplicates/full/18 | 8,399,152 | 8,400,712 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/duplicates/full/8 | 18,576 | 20,136 | +1,560 | +1,560 | +1 | 0 |
| storage/dots/mixed/compact/16 | 2,107,728 | 2,109,320 | +1,592 | +1,592 | +1 | 0 |
| storage/dots/mixed/compact/18 | 8,399,216 | 8,400,808 | +1,592 | +1,592 | +1 | 0 |
| storage/dots/mixed/compact/8 | 18,640 | 20,232 | +1,592 | +1,592 | +1 | 0 |
| storage/dots/mixed/full/16 | 2,107,664 | 2,109,256 | +1,592 | +1,592 | +1 | 0 |
| storage/dots/mixed/full/18 | 8,399,152 | 8,400,744 | +1,592 | +1,592 | +1 | 0 |
| storage/dots/mixed/full/8 | 18,576 | 20,168 | +1,592 | +1,592 | +1 | 0 |
| storage/dots/square/compact/16 | 2,107,728 | 2,109,272 | +1,544 | +1,544 | +1 | 0 |
| storage/dots/square/compact/18 | 8,399,216 | 8,400,760 | +1,544 | +1,544 | +1 | 0 |
| storage/dots/square/compact/8 | 18,640 | 20,184 | +1,544 | +1,544 | +1 | 0 |
| storage/dots/square/full/16 | 2,107,664 | 2,109,208 | +1,544 | +1,544 | +1 | 0 |
| storage/dots/square/full/18 | 8,399,152 | 8,400,696 | +1,544 | +1,544 | +1 | 0 |
| storage/dots/square/full/8 | 18,576 | 20,120 | +1,544 | +1,544 | +1 | 0 |
| storage/forms/materialize/full/18 | 12,583,624 | 8,389,320 | -4,194,304 | 0 | 0 | 0 |
| storage/forms/recompute/full/18 | 12,583,760 | 12,583,760 | 0 | 0 | 0 | 0 |
| storage/masked/d3/w1/full/18 | 4,756,160 | 4,756,160 | 0 | -320 | -2 | 0 |
| storage/masked/d4/w1/full/18 | 4,498,112 | 4,498,112 | 0 | -4,416 | -4 | 0 |
| storage/packed/open1/18 | 14,352 | 10,384 | -3,968 | -4,096 | -1 | 0 |
| storage/packed/open8/18 | 43,136 | 39,168 | -3,968 | -4,096 | -1 | 0 |
| storage/stream/dense/all/full/18 | 5,072 | 5,040 | -32 | -80 | -1 | 0 |
| storage/stream/dense/immediate/full/18 | 6,292,216 | 6,292,184 | -32 | 0 | 0 | 0 |
| storage/stream/dense/penultimate/full/18 | 5,072 | 5,040 | -32 | -200 | -5 | 0 |
| storage/stream/packed/all/full/18 | 5,072 | 5,040 | -32 | -80 | -1 | 0 |
| storage/stream/packed/immediate/full/18 | 6,292,216 | 6,292,184 | -32 | 0 | 0 | 0 |
| storage/stream/packed/penultimate/full/18 | 5,072 | 5,040 | -32 | -200 | -5 | 0 |

To reproduce each input, run `python3 -B reports/sumcheck/heap_review.py NAME` from a clean checkout at the corresponding commit with an unused run name. Compare its `target/bench-runs/NAME/heap.tsv` checksum to the archived manifest. To verify this report, run `python3 -B reports/sumcheck/heap_diff.py --audit`.
