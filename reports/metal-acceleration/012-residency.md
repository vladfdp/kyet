# 012 · Input residency and packing

[Run details](013-retest.md) · [Tracker](experiments.md) · [Follow-up summary](runs/follow-summary.tsv)

Implementation [74bcc6d6f396883e19d48f67dc25043aed1487a9](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9). Four processes alternate forward, reverse, forward and reverse order. Each case has 20 timed calls, five after warm-up in each process. Wall medians pool those calls and remove severe outliers. Win counts compare all four unfiltered per-run medians to their own CPU controls. Neither an isolated win nor a minimum over multiple candidates establishes an automatic cutoff.

## Evaluation by folding

The resident and packed-on-call columns use the same unfused, borrowed, all-shared Karatsuba schedule. Resident starts with a previously packed batch. Packed on call includes populating reused shared input storage. All paths return ordinary Rust scalars, including any CPU suffix. The fastest column selects among all nonresident GPU schedules actually run for each shape. The number of candidates varies with shape. There are no timings for interactive challenges.

| n | B | CPU µs | Resident µs | CPU / resident | Wins | Packed on call µs | Fastest from Rust | Wall µs | CPU / best | Wins |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: | ---: | ---: |
| 16 | 8 | 1,686.375 | 2,399.666 | 0.703× | 0/4 | 2,590.000 | combined/r0 | 2,212.875 | 0.762× | 1/4 |
| 16 | 16 | 3,050.125 | 3,246.751 | 0.939× | 2/4 | 4,151.229 | borrowed/r8 | 3,277.896 | 0.931× | 2/4 |
| 16 | 32 | 6,044.083 | 3,507.542 | 1.723× | 4/4 | 6,040.230 | compact/r0 | 4,468.500 | 1.353× | 4/4 |
| 16 | 64 | 10,518.625 | 6,281.312 | 1.675× | 4/4 | 9,348.562 | combined/r0 | 7,978.605 | 1.318× | 3/4 |
| 18 | 1 | 753.334 | 994.187 | 0.758× | 1/4 | 1,194.667 | strided/r0 | 857.459 | 0.879× | 0/4 |
| 19 | 1 | 1,515.666 | 1,651.688 | 0.918× | 1/4 | 2,554.833 | compact/r0 | 2,324.271 | 0.652× | 0/4 |
| 20 | 1 | 3,039.354 | 2,470.458 | 1.230× | 4/4 | 3,254.583 | combined/r0 | 3,229.687 | 0.941× | 2/4 |
| 20 | 2 | 5,409.188 | 3,616.375 | 1.496× | 3/4 | 5,142.146 | compact/r0 | 4,490.562 | 1.205× | 2/4 |
| 20 | 4 | 9,108.188 | 6,158.958 | 1.479× | 4/4 | 8,006.104 | borrowed/r0 | 8,006.104 | 1.138× | 2/4 |
| 21 | 1 | 5,245.249 | 3,313.333 | 1.583× | 4/4 | 6,119.250 | compact/r0 | 4,718.312 | 1.112× | 3/4 |
| 22 | 1 | 11,535.249 | 6,180.062 | 1.867× | 4/4 | 9,471.833 | combined/r0 | 8,420.626 | 1.370× | 3/4 |
| 24 | 1 | 34,267.438 | 24,247.333 | 1.413× | 4/4 | 32,904.709 | combined/r0 | 30,814.792 | 1.112× | 2/4 |

## Isolating the packing pass

The earlier pack path zeroed each row before copying the typed field words. Reading coordinates into the entire destination makes those extra stores redundant. Public fill callbacks still start from zero to avoid exposing a previously returned allocation. Both controls reuse exact-sized storage. Each row has one live Rust input and one shared copy. Readback and the full comparison occur after timing. This is a within-revision experiment with a control that uses the zeroing callback API.

| n | B | Cleared µs | Direct µs | Cleared / direct | Direct wins |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 20 | 1 | 544.500 | 349.729 | 1.557× | 4/4 |
| 20 | 4 | 2,154.917 | 1,423.729 | 1.514× | 4/4 |
| 22 | 1 | 2,429.209 | 1,578.896 | 1.539× | 4/4 |
| 24 | 1 | 10,385.313 | 7,012.458 | 1.481× | 3/4 |
