# 006 · Shared-point evaluation results

[Index](README.md) · [Tracker](experiments.md) · [Schedule and memory derivations](003-schedules.md) · [Run records](runs/)

Measured implementation [`f388ba02a54095d8d9f9c54ac50939a62b755096`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096).

This comparison covers 117 evaluation IDs across 12 input shapes. Each shape has B tables of 2ⁿ Binary64 evaluations and one shared Quadratic128 point. Each sample checks every returned scalar against CPU evaluation. The point is known in advance.

Elapsed times are filtered medians in µs unless marked raw. Speedup divides the baseline time by the candidate time. Values below 1× are regressions. Device intervals cover the command buffer. The CPU finish, packing and host materialization are visible in elapsed time. Ratios near one require the individual runs to judge repeatability.

## MT14 · CPU comparisons

The CPU folds each table in turn. All GPU paths in this table include input packing and return ordinary Rust scalars, except resident, which starts from a packed batch. Combined fuses the first two and last eight coordinates. The fastest end-to-end case is selected from these measurements and may vary in another run.

| n | B | CPU µs | Fastest from Rust | Wall µs | CPU speedup | Resident µs | CPU / resident |
| ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 16 | 1 | 287.271 | `borrowed/r12` | 713.416 | 0.4027× | 745.000 | 0.3856× |
| 16 | 2 | 428.541 | `strided/r0` | 1,030.750 | 0.4158× | 1,043.958 | 0.4105× |
| 16 | 4 | 950.208 | `compact/r8` | 1,572.063 | 0.6044× | 1,647.000 | 0.5769× |
| 16 | 16 | 2,127.791 | `borrowed/r2` | 3,082.208 | 0.6903× | 2,576.334 | 0.8259× |
| 16 | 64 | 7,076.833 | `compact/r0` | 8,166.083 | 0.8666× | 6,135.250 | 1.1535× |
| 20 | 1 | 1,991.729 | `compact/r0` | 3,267.062 | 0.6096× | 2,389.250 | 0.8336× |
| 20 | 2 | 4,164.708 | `combined/r0` | 4,874.730 | 0.8543× | 3,724.312 | 1.1182× |
| 20 | 4 | 6,923.938 | `combined/r0` | 8,571.875 | 0.8078× | 6,186.188 | 1.1193× |
| 20 | 16 | 27,011.875 | `compact/r0` | 31,743.520 | 0.8509× | 24,189.417 | 1.1167× |
| 22 | 1 | 6,979.062 | `combined/r0` | 8,209.125 | 0.8502× | 6,165.729 | 1.1319× |
| 22 | 4 | 27,020.833 | `combined/r0` | 31,667.417 | 0.8533× | 24,253.521 | 1.1141× |
| 24 | 1 | 28,317.480 | `compact/r0` | 31,346.229 | 0.9034× | 24,236.396 | 1.1684× |

- The end-to-end comparison showed no GPU win in 12 measured shapes.
- The end-to-end ratios span 0.4027× at `eval/n16/b1/borrowed/r12` through 0.9034× at `eval/n24/b1/compact/r0`.
- The resident comparison favored the GPU at 7 of 12 measured shapes (`n16/b64`, `n20/b2`, `n20/b4`, `n20/b16`, `n22/b1`, `n22/b4`, `n24/b1`).
- The resident ratios span 0.3856× at `eval/n16/b1/resident/r0` through 1.1684× at `eval/n24/b1/resident/r0`.

Each row is a sampled shape. These measurements do not establish a continuous threshold or justify automatic backend dispatch.

Scale shapes without evaluation samples are `n20/b64`, `n22/b16`, `n22/b64`, `n24/b4`, `n24/b16`, `n24/b64`. See the tracker for exclusions.

## MT06 · Allocation, reuse and residency

Allocated clears the pool on each timed iteration. Borrowed repacks into reusable storage. Resident also keeps the packed input. Each variant preserves its input during evaluation and uses the same dense dispatches.

| n | B | Baseline | Candidate | Baseline µs | Candidate µs | Speedup | GPU µs | Peak bytes |
| ---: | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 16 | 1 | `allocated/r0` | `borrowed/r0` | 1,126.167 | 823.146 | 1.3681× | 439.208 | 1,835,024 |
| 16 | 1 | `borrowed/r0` | `resident/r0` | 823.146 | 745.000 | 1.1049× | 439.188 | 1,835,024 |
| 16 | 2 | `allocated/r0` | `borrowed/r0` | 1,481.292 | 1,147.312 | 1.2911× | 727.750 | 3,670,048 |
| 16 | 2 | `borrowed/r0` | `resident/r0` | 1,147.312 | 1,043.958 | 1.0990× | 728.667 | 3,670,048 |
| 16 | 4 | `allocated/r0` | `borrowed/r0` | 2,354.062 | 1,705.000 | 1.3807× | 1,285.042 | 7,340,096 |
| 16 | 4 | `borrowed/r0` | `resident/r0` | 1,705.000 | 1,647.000 | 1.0352× | 1,313.376 | 7,340,096 |
| 16 | 16 | `allocated/r0` | `borrowed/r0` | 4,947.458 | 3,272.209 | 1.5120× | 2,634.646 | 29,360,384 |
| 16 | 16 | `borrowed/r0` | `resident/r0` | 3,272.209 | 2,576.334 | 1.2701× | 2,327.708 | 29,360,384 |
| 16 | 64 | `allocated/r0` | `borrowed/r0` | 14,496.667 | 8,564.583 | 1.6926× | 6,425.604 | 117,441,536 |
| 16 | 64 | `borrowed/r0` | `resident/r0` | 8,564.583 | 6,135.250 | 1.3960× | 5,833.855 | 117,441,536 |
| 20 | 1 | `allocated/r0` | `borrowed/r0` | 4,901.083 | 3,386.062 | 1.4474× | 2,413.541 | 29,360,144 |
| 20 | 1 | `borrowed/r0` | `resident/r0` | 3,386.062 | 2,389.250 | 1.4172× | 2,130.251 | 29,360,144 |
| 20 | 2 | `allocated/r0` | `borrowed/r0` | 7,698.667 | 5,485.625 | 1.4034× | 3,903.541 | 58,720,288 |
| 20 | 2 | `borrowed/r0` | `resident/r0` | 5,485.625 | 3,724.312 | 1.4729× | 3,304.709 | 58,720,288 |
| 20 | 4 | `allocated/r0` | `borrowed/r0` | 14,159.521 | 8,661.187 | 1.6348× | 6,260.188 | 117,440,576 |
| 20 | 4 | `borrowed/r0` | `resident/r0` | 8,661.187 | 6,186.188 | 1.4001× | 5,851.895 | 117,440,576 |
| 20 | 16 | `allocated/r0` | `borrowed/r0` | 57,333.438 | 32,002.688 | 1.7915× | 23,852.104 | 469,762,304 |
| 20 | 16 | `borrowed/r0` | `resident/r0` | 32,002.688 | 24,189.417 | 1.3230× | 23,857.562 | 469,762,304 |
| 22 | 1 | `allocated/r0` | `borrowed/r0` | 14,621.104 | 8,608.583 | 1.6984× | 5,868.667 | 117,440,528 |
| 22 | 1 | `borrowed/r0` | `resident/r0` | 8,608.583 | 6,165.729 | 1.3962× | 5,862.604 | 117,440,528 |
| 22 | 4 | `allocated/r0` | `borrowed/r0` | 55,369.750 | 32,054.833 | 1.7273× | 23,901.730 | 469,762,112 |
| 22 | 4 | `borrowed/r0` | `resident/r0` | 32,054.833 | 24,253.521 | 1.3217× | 23,873.813 | 469,762,112 |
| 24 | 1 | `allocated/r0` | `borrowed/r0` | 57,465.250 | 31,355.980 | 1.8327× | 23,860.750 | 469,762,064 |
| 24 | 1 | `borrowed/r0` | `resident/r0` | 31,355.980 | 24,236.396 | 1.2938× | 23,879.666 | 469,762,064 |

No increase in the filtered median appeared in these 24 comparisons.

## MT07 · Intermediate storage

Both cases use a separate shared final buffer and the same dispatches. Only the storage mode of GPU-only intermediates changes.

| n | B | Baseline | Candidate | Baseline µs | Candidate µs | Speedup | GPU µs | Peak bytes |
| ---: | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 20 | 4 | `shared/r0` | `private/r0` | 9,724.083 | 8,954.938 | 1.0859× | 6,269.896 | 117,440,640 |

No increase in the filtered median appeared in this comparison.

## MT08 · CPU completion

The suffix r counts the trailing coordinates gathered and folded on the CPU. The all-GPU baseline returns final scalars directly from shared storage.

| n | B | Baseline | Candidate | Baseline µs | Candidate µs | Speedup | GPU µs | Peak bytes |
| ---: | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 16 | 1 | `borrowed/r0` | `borrowed/r2` | 823.146 | 818.958 | 1.0051× | 419.063 | 1,835,088 |
| 16 | 1 | `borrowed/r0` | `borrowed/r4` | 823.146 | 761.417 | 1.0811× | 403.938 | 1,835,280 |
| 16 | 1 | `borrowed/r0` | `borrowed/r8` | 823.146 | 730.042 | 1.1275× | 363.666 | 1,839,120 |
| 16 | 1 | `borrowed/r0` | `borrowed/r12` | 823.146 | 713.416 | 1.1538× | 310.125 | 1,900,560 |
| 16 | 4 | `borrowed/r0` | `borrowed/r2` | 1,705.000 | 1,768.083 | 0.9643× | 1,290.521 | 7,340,160 |
| 16 | 4 | `borrowed/r0` | `borrowed/r4` | 1,705.000 | 1,761.666 | 0.9678× | 1,261.250 | 7,340,352 |
| 16 | 4 | `borrowed/r0` | `borrowed/r8` | 1,705.000 | 1,752.375 | 0.9730× | 1,230.062 | 7,344,192 |
| 16 | 4 | `borrowed/r0` | `borrowed/r12` | 1,705.000 | 1,752.521 | 0.9729× | 1,117.708 | 7,405,632 |
| 16 | 16 | `borrowed/r0` | `borrowed/r2` | 3,272.209 | 3,082.208 | 1.0616× | 2,241.375 | 29,360,448 |
| 16 | 16 | `borrowed/r0` | `borrowed/r4` | 3,272.209 | 3,441.979 | 0.9507× | 2,635.750 | 29,360,640 |
| 16 | 16 | `borrowed/r0` | `borrowed/r8` | 3,272.209 | 3,316.334 | 0.9867× | 2,601.646 | 29,364,480 |
| 16 | 16 | `borrowed/r0` | `borrowed/r12` | 3,272.209 | 3,209.042 | 1.0197× | 2,327.458 | 29,425,920 |
| 20 | 4 | `borrowed/r0` | `borrowed/r4` | 8,661.187 | 8,598.979 | 1.0072× | 5,859.062 | 117,440,832 |
| 20 | 4 | `borrowed/r0` | `borrowed/r8` | 8,661.187 | 9,410.437 | 0.9204× | 6,360.833 | 117,444,672 |

The candidate took longer in 7 of 14 comparisons. The largest relative increase was 8.65% for `eval/n20/b4/borrowed/r8` against `eval/n20/b4/borrowed/r0`.

## MT09 · Consuming layouts

Separate consumes the packed input with a disjoint first result. Compact and strided overwrite the first pair in place. Compare strided directly to compact at the same handoff point. Payload totals include the retained Rust fixture.

| n | B | Baseline | Candidate | Baseline µs | Candidate µs | Speedup | GPU µs | Peak bytes |
| ---: | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 16 | 1 | `borrowed/r0` | `compact/r0` | 823.146 | 847.646 | 0.9711× | 432.750 | 1,310,736 |
| 16 | 1 | `compact/r0` | `strided/r0` | 847.646 | 795.208 | 1.0659× | 443.083 | 1,048,592 |
| 16 | 2 | `borrowed/r0` | `compact/r0` | 1,147.312 | 1,074.354 | 1.0679× | 651.145 | 2,621,472 |
| 16 | 2 | `compact/r0` | `strided/r0` | 1,074.354 | 1,030.750 | 1.0423× | 644.646 | 2,097,184 |
| 16 | 4 | `borrowed/r0` | `separate/r0` | 1,705.000 | 1,830.792 | 0.9313× | 1,297.583 | 6,291,520 |
| 16 | 4 | `borrowed/r0` | `compact/r0` | 1,705.000 | 1,771.917 | 0.9622× | 1,298.938 | 5,242,944 |
| 16 | 4 | `compact/r0` | `strided/r0` | 1,771.917 | 1,754.708 | 1.0098× | 1,299.896 | 4,194,368 |
| 16 | 4 | `borrowed/r4` | `separate/r4` | 1,761.666 | 1,775.000 | 0.9925× | 1,255.083 | 6,291,776 |
| 16 | 4 | `borrowed/r4` | `compact/r4` | 1,761.666 | 1,609.875 | 1.0943× | 1,197.896 | 5,243,200 |
| 16 | 4 | `compact/r4` | `strided/r4` | 1,609.875 | 1,819.542 | 0.8848× | 1,258.646 | 4,194,624 |
| 16 | 4 | `borrowed/r8` | `separate/r8` | 1,752.375 | 1,624.854 | 1.0785× | 1,221.501 | 6,295,616 |
| 16 | 4 | `borrowed/r8` | `compact/r8` | 1,752.375 | 1,572.063 | 1.1147× | 1,110.771 | 5,247,040 |
| 16 | 4 | `compact/r8` | `strided/r8` | 1,572.063 | 1,575.792 | 0.9976× | 1,204.188 | 4,198,464 |
| 16 | 16 | `borrowed/r0` | `compact/r0` | 3,272.209 | 3,319.604 | 0.9857× | 2,525.521 | 20,971,776 |
| 16 | 16 | `compact/r0` | `strided/r0` | 3,319.604 | 3,393.938 | 0.9781× | 2,679.729 | 16,777,472 |
| 16 | 64 | `borrowed/r0` | `compact/r0` | 8,564.583 | 8,166.083 | 1.0488× | 5,815.354 | 83,887,104 |
| 16 | 64 | `compact/r0` | `strided/r0` | 8,166.083 | 8,966.084 | 0.9108× | 6,955.562 | 67,109,888 |
| 20 | 1 | `borrowed/r0` | `compact/r0` | 3,386.062 | 3,267.062 | 1.0364× | 2,581.104 | 20,971,536 |
| 20 | 1 | `compact/r0` | `strided/r0` | 3,267.062 | 3,326.250 | 0.9822× | 2,627.999 | 16,777,232 |
| 20 | 2 | `borrowed/r0` | `compact/r0` | 5,485.625 | 5,058.417 | 1.0845× | 3,896.249 | 41,943,072 |
| 20 | 2 | `compact/r0` | `strided/r0` | 5,058.417 | 5,536.208 | 0.9137× | 4,115.437 | 33,554,464 |
| 20 | 4 | `borrowed/r0` | `compact/r0` | 8,661.187 | 8,633.125 | 1.0033× | 6,306.562 | 83,886,144 |
| 20 | 4 | `compact/r0` | `strided/r0` | 8,633.125 | 9,871.084 | 0.8746× | 7,535.417 | 67,108,928 |
| 20 | 16 | `borrowed/r0` | `compact/r0` | 32,002.688 | 31,743.520 | 1.0082× | 23,765.980 | 335,544,576 |
| 20 | 16 | `compact/r0` | `strided/r0` | 31,743.520 | 36,363.125 | 0.8730× | 28,092.750 | 268,435,712 |
| 22 | 1 | `borrowed/r0` | `compact/r0` | 8,608.583 | 8,544.979 | 1.0074× | 6,459.395 | 83,886,096 |
| 22 | 1 | `compact/r0` | `strided/r0` | 8,544.979 | 9,269.334 | 0.9219× | 7,000.437 | 67,108,880 |
| 22 | 4 | `borrowed/r0` | `compact/r0` | 32,054.833 | 31,891.292 | 1.0051× | 23,808.541 | 335,544,384 |
| 22 | 4 | `compact/r0` | `strided/r0` | 31,891.292 | 37,913.688 | 0.8412× | 29,136.375 | 268,435,520 |
| 24 | 1 | `borrowed/r0` | `compact/r0` | 31,355.980 | 31,346.229 | 1.0003× | 23,810.416 | 335,544,336 |
| 24 | 1 | `compact/r0` | `strided/r0` | 31,346.229 | 38,093.333 | 0.8229× | 30,067.875 | 268,435,472 |

The candidate took longer in 16 of 31 comparisons. The largest relative increase was 21.52% for `eval/n24/b1/strided/r0` against `eval/n24/b1/compact/r0`.

## MT10–11 · Fused passes

Early fusion skips the first intermediate. Each tail replaces the indicated number of terminal passes. The matched r4 and r8 controls instead finish those coordinates on the CPU. Combined uses early fusion and tail8 together.

| n | B | Baseline | Candidate | Baseline µs | Candidate µs | Speedup | GPU µs | Peak bytes |
| ---: | ---: | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 16 | 1 | `borrowed/r0` | `combined/r0` | 823.146 | 756.208 | 1.0885× | 434.250 | 1,441,808 |
| 16 | 2 | `borrowed/r0` | `combined/r0` | 1,147.312 | 1,069.083 | 1.0732× | 697.375 | 2,883,616 |
| 16 | 4 | `borrowed/r0` | `early/r0` | 1,705.000 | 1,939.812 | 0.8790× | 1,296.521 | 5,767,232 |
| 16 | 4 | `borrowed/r0` | `tail2/r0` | 1,705.000 | 1,741.979 | 0.9788× | 1,274.479 | 7,340,096 |
| 16 | 4 | `borrowed/r0` | `tail4/r0` | 1,705.000 | 1,647.646 | 1.0348× | 1,012.000 | 7,340,096 |
| 16 | 4 | `borrowed/r0` | `tail8/r0` | 1,705.000 | 1,597.646 | 1.0672× | 1,020.542 | 7,340,096 |
| 16 | 4 | `borrowed/r0` | `tail9/r0` | 1,705.000 | 1,781.125 | 0.9573× | 1,280.416 | 7,340,096 |
| 16 | 4 | `borrowed/r0` | `combined/r0` | 1,705.000 | 1,711.542 | 0.9962× | 1,281.562 | 5,767,232 |
| 16 | 4 | `borrowed/r4` | `tail4/r0` | 1,761.666 | 1,647.646 | 1.0692× | 1,012.000 | 7,340,096 |
| 16 | 4 | `borrowed/r8` | `tail8/r0` | 1,752.375 | 1,597.646 | 1.0968× | 1,020.542 | 7,340,096 |
| 16 | 4 | `early/r0` | `combined/r0` | 1,939.812 | 1,711.542 | 1.1334× | 1,281.562 | 5,767,232 |
| 16 | 4 | `tail8/r0` | `combined/r0` | 1,597.646 | 1,711.542 | 0.9335× | 1,281.562 | 5,767,232 |
| 16 | 16 | `borrowed/r0` | `combined/r0` | 3,272.209 | 3,277.000 | 0.9985× | 2,545.688 | 23,068,928 |
| 16 | 64 | `borrowed/r0` | `combined/r0` | 8,564.583 | 8,559.500 | 1.0006× | 6,574.188 | 92,275,712 |
| 20 | 1 | `borrowed/r0` | `combined/r0` | 3,386.062 | 3,427.521 | 0.9879× | 2,674.834 | 23,068,688 |
| 20 | 2 | `borrowed/r0` | `combined/r0` | 5,485.625 | 4,874.730 | 1.1253× | 3,550.916 | 46,137,376 |
| 20 | 4 | `borrowed/r0` | `early/r0` | 8,661.187 | 9,636.125 | 0.8988× | 7,373.979 | 92,274,752 |
| 20 | 4 | `borrowed/r0` | `tail2/r0` | 8,661.187 | 9,486.041 | 0.9130× | 6,959.062 | 117,440,576 |
| 20 | 4 | `borrowed/r0` | `tail4/r0` | 8,661.187 | 9,540.417 | 0.9078× | 6,611.562 | 117,440,576 |
| 20 | 4 | `borrowed/r0` | `tail8/r0` | 8,661.187 | 9,676.334 | 0.8951× | 6,603.812 | 117,440,576 |
| 20 | 4 | `borrowed/r0` | `tail9/r0` | 8,661.187 | 9,636.354 | 0.8988× | 6,831.313 | 117,440,576 |
| 20 | 4 | `borrowed/r0` | `combined/r0` | 8,661.187 | 8,571.875 | 1.0104× | 5,865.250 | 92,274,752 |
| 20 | 4 | `borrowed/r4` | `tail4/r0` | 8,598.979 | 9,540.417 | 0.9013× | 6,611.562 | 117,440,576 |
| 20 | 4 | `borrowed/r8` | `tail8/r0` | 9,410.437 | 9,676.334 | 0.9725× | 6,603.812 | 117,440,576 |
| 20 | 4 | `early/r0` | `combined/r0` | 9,636.125 | 8,571.875 | 1.1242× | 5,865.250 | 92,274,752 |
| 20 | 4 | `tail8/r0` | `combined/r0` | 9,676.334 | 8,571.875 | 1.1288× | 5,865.250 | 92,274,752 |
| 20 | 16 | `borrowed/r0` | `combined/r0` | 32,002.688 | 32,094.063 | 0.9972× | 23,805.125 | 369,099,008 |
| 22 | 1 | `borrowed/r0` | `combined/r0` | 8,608.583 | 8,209.125 | 1.0487× | 6,096.333 | 92,274,704 |
| 22 | 4 | `borrowed/r0` | `combined/r0` | 32,054.833 | 31,667.417 | 1.0122× | 23,791.188 | 369,098,816 |
| 24 | 1 | `borrowed/r0` | `combined/r0` | 31,355.980 | 31,862.334 | 0.9841× | 23,864.041 | 369,098,768 |

The candidate took longer in 16 of 30 comparisons. The largest relative increase was 13.77% for `eval/n16/b4/early/r0` against `eval/n16/b4/borrowed/r0`.

## All evaluation samples

The ID encodes variables, batch size, execution mode and CPU suffix. Peak bytes count logical table payloads, including retained Rust input and the returned scalars. The point, oracle answer, allocator overhead, descriptors and group-local memory are separate. Effective GB/s divides logical device table bytes by command-buffer nanoseconds. This metric excludes host copies and cannot measure physical memory traffic or spills. A dash indicates missing or inapplicable device timing.

| Matrix ID | Raw µs | Filtered µs | GPU µs | Peak bytes | Logical GB/s | CPU speedup |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `eval/n16/b1/allocated/r0` | 1,126.167 | 1,126.167 | 439.375 | 1,835,024 | 5.966 | 0.2551× |
| `eval/n16/b1/borrowed/r0` | 823.146 | 823.146 | 439.208 | 1,835,024 | 5.968 | 0.3490× |
| `eval/n16/b1/combined/r0` | 756.208 | 756.208 | 434.250 | 1,441,808 | 3.603 | 0.3799× |
| `eval/n16/b1/compact/r0` | 847.646 | 847.646 | 432.750 | 1,310,736 | 6.058 | 0.3389× |
| `eval/n16/b1/cpu/r0` | 287.271 | 287.271 | — | 1,048,592 | — | — |
| `eval/n16/b1/resident/r0` | 745.000 | 745.000 | 439.188 | 1,835,024 | 5.969 | 0.3856× |
| `eval/n16/b1/strided/r0` | 795.208 | 795.208 | 443.083 | 1,048,592 | 5.916 | 0.3613× |
| `eval/n16/b1/borrowed/r2` | 844.645 | 818.958 | 419.063 | 1,835,088 | 6.255 | 0.3508× |
| `eval/n16/b1/borrowed/r4` | 761.562 | 761.417 | 403.938 | 1,835,280 | 6.488 | 0.3773× |
| `eval/n16/b1/borrowed/r8` | 730.042 | 730.042 | 363.666 | 1,839,120 | 7.175 | 0.3935× |
| `eval/n16/b1/borrowed/r12` | 715.667 | 713.416 | 310.125 | 1,900,560 | 7.819 | 0.4027× |
| `eval/n16/b2/allocated/r0` | 1,481.292 | 1,481.292 | 713.250 | 3,670,048 | 7.351 | 0.2893× |
| `eval/n16/b2/borrowed/r0` | 1,147.312 | 1,147.312 | 727.750 | 3,670,048 | 7.204 | 0.3735× |
| `eval/n16/b2/combined/r0` | 1,069.083 | 1,069.083 | 697.375 | 2,883,616 | 4.487 | 0.4008× |
| `eval/n16/b2/compact/r0` | 1,074.354 | 1,074.354 | 651.145 | 2,621,472 | 8.052 | 0.3989× |
| `eval/n16/b2/cpu/r0` | 428.541 | 428.541 | — | 1,572,896 | — | — |
| `eval/n16/b2/resident/r0` | 1,043.958 | 1,043.958 | 728.667 | 3,670,048 | 7.195 | 0.4105× |
| `eval/n16/b2/strided/r0` | 1,030.750 | 1,030.750 | 644.646 | 2,097,184 | 8.133 | 0.4158× |
| `eval/n16/b4/allocated/r0` | 2,354.062 | 2,354.062 | 1,304.167 | 7,340,096 | 8.040 | 0.4036× |
| `eval/n16/b4/borrowed/r0` | 1,748.354 | 1,705.000 | 1,285.042 | 7,340,096 | 8.160 | 0.5573× |
| `eval/n16/b4/combined/r0` | 1,708.104 | 1,711.542 | 1,281.562 | 5,767,232 | 4.884 | 0.5552× |
| `eval/n16/b4/compact/r0` | 1,778.208 | 1,771.917 | 1,298.938 | 5,242,944 | 8.072 | 0.5363× |
| `eval/n16/b4/cpu/r0` | 950.208 | 950.208 | — | 2,621,504 | — | — |
| `eval/n16/b4/early/r0` | 1,939.812 | 1,939.812 | 1,296.521 | 5,767,232 | 4.852 | 0.4898× |
| `eval/n16/b4/resident/r0` | 1,651.396 | 1,647.000 | 1,313.376 | 7,340,096 | 7.984 | 0.5769× |
| `eval/n16/b4/separate/r0` | 1,853.438 | 1,830.792 | 1,297.583 | 6,291,520 | 8.081 | 0.5190× |
| `eval/n16/b4/strided/r0` | 1,754.708 | 1,754.708 | 1,299.896 | 4,194,368 | 8.066 | 0.5415× |
| `eval/n16/b4/tail2/r0` | 1,741.979 | 1,741.979 | 1,274.479 | 7,340,096 | 8.227 | 0.5455× |
| `eval/n16/b4/tail4/r0` | 1,647.646 | 1,647.646 | 1,012.000 | 7,340,096 | 10.359 | 0.5767× |
| `eval/n16/b4/tail8/r0` | 1,597.646 | 1,597.646 | 1,020.542 | 7,340,096 | 10.243 | 0.5948× |
| `eval/n16/b4/tail9/r0` | 1,784.146 | 1,781.125 | 1,280.416 | 7,340,096 | 8.138 | 0.5335× |
| `eval/n16/b4/borrowed/r2` | 1,779.771 | 1,768.083 | 1,290.521 | 7,340,160 | 8.125 | 0.5374× |
| `eval/n16/b4/borrowed/r4` | 1,774.792 | 1,761.666 | 1,261.250 | 7,340,352 | 8.311 | 0.5394× |
| `eval/n16/b4/compact/r4` | 1,627.000 | 1,609.875 | 1,197.896 | 5,243,200 | 8.751 | 0.5902× |
| `eval/n16/b4/separate/r4` | 1,778.812 | 1,775.000 | 1,255.083 | 6,291,776 | 8.352 | 0.5353× |
| `eval/n16/b4/strided/r4` | 1,826.833 | 1,819.542 | 1,258.646 | 4,194,624 | 8.329 | 0.5222× |
| `eval/n16/b4/borrowed/r8` | 1,752.375 | 1,752.375 | 1,230.062 | 7,344,192 | 8.485 | 0.5422× |
| `eval/n16/b4/compact/r8` | 1,572.063 | 1,572.063 | 1,110.771 | 5,247,040 | 9.396 | 0.6044× |
| `eval/n16/b4/separate/r8` | 1,743.500 | 1,624.854 | 1,221.501 | 6,295,616 | 8.544 | 0.5848× |
| `eval/n16/b4/strided/r8` | 1,669.000 | 1,575.792 | 1,204.188 | 4,198,464 | 8.667 | 0.6030× |
| `eval/n16/b4/borrowed/r12` | 1,752.521 | 1,752.521 | 1,117.708 | 7,405,632 | 8.678 | 0.5422× |
| `eval/n16/b16/allocated/r0` | 4,947.458 | 4,947.458 | 2,751.375 | 29,360,384 | 15.244 | 0.4301× |
| `eval/n16/b16/borrowed/r0` | 3,272.209 | 3,272.209 | 2,634.646 | 29,360,384 | 15.920 | 0.6503× |
| `eval/n16/b16/combined/r0` | 3,277.000 | 3,277.000 | 2,545.688 | 23,068,928 | 9.834 | 0.6493× |
| `eval/n16/b16/compact/r0` | 3,319.604 | 3,319.604 | 2,525.521 | 20,971,776 | 16.607 | 0.6410× |
| `eval/n16/b16/cpu/r0` | 2,127.791 | 2,127.791 | — | 8,913,152 | — | — |
| `eval/n16/b16/resident/r0` | 2,576.334 | 2,576.334 | 2,327.708 | 29,360,384 | 18.019 | 0.8259× |
| `eval/n16/b16/strided/r0` | 3,393.938 | 3,393.938 | 2,679.729 | 16,777,472 | 15.652 | 0.6269× |
| `eval/n16/b16/borrowed/r2` | 3,085.938 | 3,082.208 | 2,241.375 | 29,360,448 | 18.712 | 0.6903× |
| `eval/n16/b16/borrowed/r4` | 3,441.979 | 3,441.979 | 2,635.750 | 29,360,640 | 15.908 | 0.6182× |
| `eval/n16/b16/borrowed/r8` | 3,316.334 | 3,316.334 | 2,601.646 | 29,364,480 | 16.046 | 0.6416× |
| `eval/n16/b16/borrowed/r12` | 3,209.042 | 3,209.042 | 2,327.458 | 29,425,920 | 16.669 | 0.6631× |
| `eval/n16/b64/allocated/r0` | 14,496.667 | 14,496.667 | 6,638.667 | 117,441,536 | 25.272 | 0.4882× |
| `eval/n16/b64/borrowed/r0` | 8,873.499 | 8,564.583 | 6,425.604 | 117,441,536 | 26.109 | 0.8263× |
| `eval/n16/b64/combined/r0` | 8,588.125 | 8,559.500 | 6,574.188 | 92,275,712 | 15.232 | 0.8268× |
| `eval/n16/b64/compact/r0` | 8,166.083 | 8,166.083 | 5,815.354 | 83,887,104 | 28.849 | 0.8666× |
| `eval/n16/b64/cpu/r0` | 7,076.833 | 7,076.833 | — | 34,079,744 | — | — |
| `eval/n16/b64/resident/r0` | 6,135.250 | 6,135.250 | 5,833.855 | 117,441,536 | 28.758 | 1.1535× |
| `eval/n16/b64/strided/r0` | 8,966.084 | 8,966.084 | 6,955.562 | 67,109,888 | 24.120 | 0.7893× |
| `eval/n20/b1/allocated/r0` | 4,901.083 | 4,901.083 | 2,671.750 | 29,360,144 | 15.699 | 0.4064× |
| `eval/n20/b1/borrowed/r0` | 3,386.062 | 3,386.062 | 2,413.541 | 29,360,144 | 17.378 | 0.5882× |
| `eval/n20/b1/combined/r0` | 3,427.521 | 3,427.521 | 2,674.834 | 23,068,688 | 9.405 | 0.5811× |
| `eval/n20/b1/compact/r0` | 3,267.062 | 3,267.062 | 2,581.104 | 20,971,536 | 16.250 | 0.6096× |
| `eval/n20/b1/cpu/r0` | 1,991.729 | 1,991.729 | — | 16,777,232 | — | — |
| `eval/n20/b1/resident/r0` | 2,420.688 | 2,389.250 | 2,130.251 | 29,360,144 | 19.689 | 0.8336× |
| `eval/n20/b1/strided/r0` | 3,351.916 | 3,326.250 | 2,627.999 | 16,777,232 | 15.960 | 0.5988× |
| `eval/n20/b2/allocated/r0` | 7,698.667 | 7,698.667 | 3,367.500 | 58,720,288 | 24.910 | 0.5410× |
| `eval/n20/b2/borrowed/r0` | 5,485.625 | 5,485.625 | 3,903.541 | 58,720,288 | 21.490 | 0.7592× |
| `eval/n20/b2/combined/r0` | 4,874.730 | 4,874.730 | 3,550.916 | 46,137,376 | 14.170 | 0.8543× |
| `eval/n20/b2/compact/r0` | 5,058.417 | 5,058.417 | 3,896.249 | 41,943,072 | 21.530 | 0.8233× |
| `eval/n20/b2/cpu/r0` | 4,164.708 | 4,164.708 | — | 25,165,856 | — | — |
| `eval/n20/b2/resident/r0` | 3,724.312 | 3,724.312 | 3,304.709 | 58,720,288 | 25.384 | 1.1182× |
| `eval/n20/b2/strided/r0` | 5,536.208 | 5,536.208 | 4,115.437 | 33,554,464 | 20.383 | 0.7523× |
| `eval/n20/b4/allocated/r0` | 14,159.521 | 14,159.521 | 5,859.395 | 117,440,576 | 28.633 | 0.4890× |
| `eval/n20/b4/borrowed/r0` | 8,661.187 | 8,661.187 | 6,260.188 | 117,440,576 | 26.800 | 0.7994× |
| `eval/n20/b4/combined/r0` | 8,571.875 | 8,571.875 | 5,865.250 | 92,274,752 | 17.157 | 0.8078× |
| `eval/n20/b4/compact/r0` | 8,633.125 | 8,633.125 | 6,306.562 | 83,886,144 | 26.603 | 0.8020× |
| `eval/n20/b4/cpu/r0` | 6,923.938 | 6,923.938 | — | 41,943,104 | — | — |
| `eval/n20/b4/early/r0` | 9,727.312 | 9,636.125 | 7,373.979 | 92,274,752 | 13.651 | 0.7185× |
| `eval/n20/b4/private/r0` | 8,954.938 | 8,954.938 | 6,269.896 | 117,440,640 | 26.758 | 0.7732× |
| `eval/n20/b4/resident/r0` | 6,186.188 | 6,186.188 | 5,851.895 | 117,440,576 | 28.670 | 1.1193× |
| `eval/n20/b4/shared/r0` | 9,724.083 | 9,724.083 | 7,083.042 | 117,440,640 | 23.686 | 0.7120× |
| `eval/n20/b4/strided/r0` | 9,871.084 | 9,871.084 | 7,535.417 | 67,108,928 | 22.264 | 0.7014× |
| `eval/n20/b4/tail2/r0` | 9,486.041 | 9,486.041 | 6,959.062 | 117,440,576 | 24.108 | 0.7299× |
| `eval/n20/b4/tail4/r0` | 9,540.417 | 9,540.417 | 6,611.562 | 117,440,576 | 25.375 | 0.7257× |
| `eval/n20/b4/tail8/r0` | 9,676.334 | 9,676.334 | 6,603.812 | 117,440,576 | 25.400 | 0.7156× |
| `eval/n20/b4/tail9/r0` | 9,636.354 | 9,636.354 | 6,831.313 | 117,440,576 | 24.550 | 0.7185× |
| `eval/n20/b4/borrowed/r4` | 8,598.979 | 8,598.979 | 5,859.062 | 117,440,832 | 28.634 | 0.8052× |
| `eval/n20/b4/borrowed/r8` | 9,410.437 | 9,410.437 | 6,360.833 | 117,444,672 | 26.368 | 0.7358× |
| `eval/n20/b16/allocated/r0` | 57,333.438 | 57,333.438 | 23,763.375 | 469,762,304 | 28.240 | 0.4711× |
| `eval/n20/b16/borrowed/r0` | 32,002.688 | 32,002.688 | 23,852.104 | 469,762,304 | 28.135 | 0.8441× |
| `eval/n20/b16/combined/r0` | 32,094.063 | 32,094.063 | 23,805.125 | 369,099,008 | 16.909 | 0.8416× |
| `eval/n20/b16/compact/r0` | 31,743.520 | 31,743.520 | 23,765.980 | 335,544,576 | 28.237 | 0.8509× |
| `eval/n20/b16/cpu/r0` | 27,012.042 | 27,011.875 | — | 142,606,592 | — | — |
| `eval/n20/b16/resident/r0` | 24,189.417 | 24,189.417 | 23,857.562 | 469,762,304 | 28.129 | 1.1167× |
| `eval/n20/b16/strided/r0` | 36,370.979 | 36,363.125 | 28,092.750 | 268,435,712 | 23.888 | 0.7428× |
| `eval/n22/b1/allocated/r0` | 14,621.104 | 14,621.104 | 5,957.188 | 117,440,528 | 28.163 | 0.4773× |
| `eval/n22/b1/borrowed/r0` | 8,608.583 | 8,608.583 | 5,868.667 | 117,440,528 | 28.588 | 0.8107× |
| `eval/n22/b1/combined/r0` | 8,392.896 | 8,209.125 | 6,096.333 | 92,274,704 | 16.511 | 0.8502× |
| `eval/n22/b1/compact/r0` | 8,544.979 | 8,544.979 | 6,459.395 | 83,886,096 | 25.973 | 0.8167× |
| `eval/n22/b1/cpu/r0` | 6,979.062 | 6,979.062 | — | 67,108,880 | — | — |
| `eval/n22/b1/resident/r0` | 6,165.729 | 6,165.729 | 5,862.604 | 117,440,528 | 28.617 | 1.1319× |
| `eval/n22/b1/strided/r0` | 9,269.334 | 9,269.334 | 7,000.437 | 67,108,880 | 23.966 | 0.7529× |
| `eval/n22/b4/allocated/r0` | 55,369.750 | 55,369.750 | 23,872.042 | 469,762,112 | 28.112 | 0.4880× |
| `eval/n22/b4/borrowed/r0` | 32,087.250 | 32,054.833 | 23,901.730 | 469,762,112 | 28.077 | 0.8430× |
| `eval/n22/b4/combined/r0` | 31,688.771 | 31,667.417 | 23,791.188 | 369,098,816 | 16.923 | 0.8533× |
| `eval/n22/b4/compact/r0` | 31,891.292 | 31,891.292 | 23,808.541 | 335,544,384 | 28.187 | 0.8473× |
| `eval/n22/b4/cpu/r0` | 27,021.479 | 27,020.833 | — | 167,772,224 | — | — |
| `eval/n22/b4/resident/r0` | 24,253.521 | 24,253.521 | 23,873.813 | 469,762,112 | 28.110 | 1.1141× |
| `eval/n22/b4/strided/r0` | 37,913.688 | 37,913.688 | 29,136.375 | 268,435,520 | 23.033 | 0.7127× |
| `eval/n24/b1/allocated/r0` | 57,465.250 | 57,465.250 | 23,863.709 | 469,762,064 | 28.122 | 0.4928× |
| `eval/n24/b1/borrowed/r0` | 31,548.667 | 31,355.980 | 23,860.750 | 469,762,064 | 28.125 | 0.9031× |
| `eval/n24/b1/combined/r0` | 31,862.334 | 31,862.334 | 23,864.041 | 369,098,768 | 16.872 | 0.8887× |
| `eval/n24/b1/compact/r0` | 31,397.708 | 31,346.229 | 23,810.416 | 335,544,336 | 28.185 | 0.9034× |
| `eval/n24/b1/cpu/r0` | 28,317.480 | 28,317.480 | — | 268,435,472 | — | — |
| `eval/n24/b1/resident/r0` | 24,236.396 | 24,236.396 | 23,879.666 | 469,762,064 | 28.103 | 1.1684× |
| `eval/n24/b1/strided/r0` | 38,124.020 | 38,093.333 | 30,067.875 | 268,435,472 | 22.319 | 0.7434× |
