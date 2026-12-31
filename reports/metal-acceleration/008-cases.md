# 008 · Individual matrix cases

[Index](README.md) · [Tracker](experiments.md) · [Run records](runs/)

Every row pools the two runs [`m1-forward`](runs/m1-forward.tsv) and [`m1-reverse`](runs/m1-reverse.tsv) on [implementation `f388ba02a54095d8d9f9c54ac50939a62b755096`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096). The ledger contains 598 distinct cases and 5,884 timed observations. The wall-time filter retained 5,678. The case lists, sample indices and peak payloads must agree before pooling.

Each warm path has a separate sample zero followed by five timed samples per run. Setup has a single observation per process. Raw and filtered columns give elapsed medians in nanoseconds, excluding warm-up. Elapsed filtering uses inclusive quartiles with outer fences at three interquartile ranges. The GPU column takes the median of available command-buffer intervals independently. A dash means no interval was recorded. Peak bytes count the logical payload of the operation, excluding validation copies and driver allocations.

Passed means the matrix checked the output before writing each sample. Resident results were read after the timer. Prepared maps were exercised outside the timer. CPU controls check against presampled results, so their repeated equality does not supply an independent oracle. The context and pipeline setup rows check successful construction. Only the probe performs a numerical readback during setup.

The section identifies each case’s primary experiment and tracker assignments. Assignments alone do not certify review completion. Shared controls appear once. In particular, borrowed r0 supplies the all-GPU baseline, and borrowed r4 and r8 also control for a CPU finish in the tail comparison.

## Shape coverage and exclusions

The batch input is S = 8B·2ⁿ bytes. The harness limits S to 128 MiB. At the next larger scheduled size the 5S validation budget exceeded the observed reclaimable memory. The budget allows a Rust input and output, shared input and output, and a retained CPU answer. The device also limits one buffer to 4 GiB. The harness checks 3S against its 5,726,633,984-byte recommended working set. Private buffers share the same physical memory.

The table counts fold, evaluation and tuning cases. The two-table controls supplement the scale grid. Excluded shapes have no timing or speedup estimate.

| n | B | S (MiB) | 5S (MiB) | Cases | Outcome |
| ---: | ---: | ---: | ---: | ---: | --- |
| 16 | 1 | 0.5 | 2.5 | 53 | Measured |
| 16 | 2 | 1 | 5 | 49 | Measured |
| 16 | 4 | 2 | 10 | 89 | Measured |
| 16 | 16 | 8 | 40 | 19 | Measured |
| 16 | 64 | 32 | 160 | 15 | Measured |
| 20 | 1 | 8 | 40 | 49 | Measured |
| 20 | 2 | 16 | 80 | 49 | Measured |
| 20 | 4 | 32 | 160 | 82 | Measured |
| 20 | 16 | 128 | 640 | 15 | Measured |
| 20 | 64 | 512 | 2560 | 0 | Excluded by 5S validation budget |
| 22 | 1 | 32 | 160 | 15 | Measured |
| 22 | 4 | 128 | 640 | 39 | Measured |
| 22 | 16 | 512 | 2560 | 0 | Excluded by 5S validation budget |
| 22 | 64 | 2048 | 10240 | 0 | Excluded by 5S validation budget, GPU working set |
| 24 | 1 | 128 | 640 | 15 | Measured |
| 24 | 4 | 512 | 2560 | 0 | Excluded by 5S validation budget |
| 24 | 16 | 2048 | 10240 | 0 | Excluded by 5S validation budget, GPU working set |
| 24 | 64 | 8192 | 40960 | 0 | Excluded by 5S validation budget, single-buffer limit, GPU working set |

## MT01 · Device and runtime

Lead owns these 12 cases. Review assigned to Products. Requires Apple Silicon.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `setup/context` | 45,200,958.5 | 45,200,958.5 | — | 0 | 2/2 | Opened |
| `setup/kara` | 126,395.5 | 126,395.5 | — | 0 | 2/2 | Compiled |
| `setup/probe` | 2,917,667.0 | 2,917,667.0 | 5,312.5 | 16 | 2/2 | Passed |
| `setup/ref32` | 146,000.5 | 146,000.5 | — | 0 | 2/2 | Compiled |
| `setup/ref64` | 56,729.0 | 56,729.0 | — | 0 | 2/2 | Compiled |
| `setup/scan` | 528,562.5 | 528,562.5 | — | 0 | 2/2 | Compiled |
| `setup/shuffle` | 225,042.0 | 225,042.0 | — | 0 | 2/2 | Compiled |
| `setup/win1` | 29,062.5 | 29,062.5 | — | 0 | 2/2 | Compiled |
| `setup/win16` | 27,416.5 | 27,416.5 | — | 0 | 2/2 | Compiled |
| `setup/win2` | 30,958.5 | 30,958.5 | — | 0 | 2/2 | Compiled |
| `setup/win4` | 167,062.5 | 167,062.5 | — | 0 | 2/2 | Compiled |
| `setup/win8` | 42,166.5 | 42,166.5 | — | 0 | 2/2 | Compiled |

## MT02 · Reference arithmetic

Reference owns these 16 cases. Review assigned to Products. Requires MT01.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `micro/base/chain/cpu` | 29,458.5 | 29,458.5 | — | 32,784 | 10/10 | Passed |
| `micro/base/chain/ref32` | 12,553,916.5 | 12,553,916.5 | 12,212,000.0 | 65,568 | 10/10 | Passed |
| `micro/base/chain/ref64` | 12,847,416.0 | 12,847,416.0 | 12,605,854.5 | 65,568 | 10/10 | Passed |
| `micro/base/independent/cpu` | 26,875.0 | 26,875.0 | — | 1,572,864 | 10/10 | Passed |
| `micro/base/independent/ref32` | 545,416.5 | 545,416.5 | 303,437.5 | 3,145,728 | 10/10 | Passed |
| `micro/base/independent/ref64` | 477,812.5 | 477,812.5 | 246,125.5 | 3,145,728 | 10/10 | Passed |
| `micro/extension/chain/cpu` | 63,750.0 | 63,750.0 | — | 65,568 | 10/10 | Passed |
| `micro/extension/chain/ref32` | 34,864,625.0 | 34,864,625.0 | 34,540,166.0 | 131,136 | 10/10 | Passed |
| `micro/extension/chain/ref64` | 37,756,958.0 | 37,756,958.0 | 37,298,687.5 | 131,136 | 10/10 | Passed |
| `micro/extension/independent/cpu` | 181,604.0 | 181,604.0 | — | 3,145,728 | 10/10 | Passed |
| `micro/extension/independent/ref32` | 640,000.0 | 639,458.0 | 255,375.5 | 6,291,456 | 9/10 | Passed |
| `micro/extension/independent/ref64` | 647,667.0 | 647,667.0 | 336,041.5 | 6,291,456 | 10/10 | Passed |
| `mixed/ref32/chain` | 691,895.5 | 691,895.5 | 438,937.5 | 98,304 | 10/10 | Passed |
| `mixed/ref32/independent` | 284,958.0 | 284,958.0 | 10,249.5 | 98,304 | 10/10 | Passed |
| `mixed/ref64/chain` | 823,416.0 | 823,416.0 | 577,750.0 | 98,304 | 10/10 | Passed |
| `mixed/ref64/independent` | 264,958.5 | 264,958.5 | 12,437.0 | 98,304 | 10/10 | Passed |

## MT03 · Spaced-bit products

Products owns these 6 cases. Review assigned to Reference. Requires MT02.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `micro/base/chain/kara` | 2,682,750.0 | 2,675,333.0 | 2,432,646.0 | 65,568 | 9/10 | Passed |
| `micro/base/independent/kara` | 321,625.0 | 321,625.0 | 90,813.0 | 3,145,728 | 10/10 | Passed |
| `micro/extension/chain/kara` | 6,353,583.5 | 6,353,583.5 | 6,011,500.0 | 131,136 | 10/10 | Passed |
| `micro/extension/independent/kara` | 450,854.0 | 450,854.0 | 129,979.5 | 6,291,456 | 10/10 | Passed |
| `mixed/kara/chain` | 415,666.5 | 415,666.5 | 177,958.5 | 98,304 | 10/10 | Passed |
| `mixed/kara/independent` | 212,354.5 | 212,354.5 | 6,521.0 | 98,304 | 10/10 | Passed |

## MT04 · Shared windows

Windows owns these 21 cases. Review assigned to Products. Requires MT02.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `mixed/scan/chain` | 1,116,250.0 | 1,105,083.0 | 908,687.5 | 98,560 | 9/10 | Passed |
| `mixed/scan/independent` | 213,375.5 | 213,375.5 | 18,875.0 | 98,560 | 10/10 | Passed |
| `mixed/shuffle/chain` | 574,583.5 | 574,583.5 | 369,208.0 | 98,560 | 10/10 | Passed |
| `mixed/shuffle/independent` | 202,187.5 | 202,187.5 | 9,646.5 | 98,560 | 10/10 | Passed |
| `mixed/win1/chain` | 392,708.5 | 392,708.5 | 178,479.0 | 98,560 | 10/10 | Passed |
| `mixed/win1/independent` | 204,979.0 | 204,417.0 | 6,145.5 | 98,560 | 9/10 | Passed |
| `mixed/win16/chain` | 242,333.5 | 242,333.5 | 51,708.5 | 102,400 | 10/10 | Passed |
| `mixed/win16/independent` | 177,458.5 | 177,458.5 | 5,249.5 | 102,400 | 10/10 | Passed |
| `mixed/win2/chain` | 315,812.5 | 315,812.5 | 122,250.0 | 98,816 | 10/10 | Passed |
| `mixed/win2/independent` | 194,958.5 | 194,958.5 | 6,312.5 | 98,816 | 10/10 | Passed |
| `mixed/win4/chain` | 282,125.0 | 282,125.0 | 82,729.0 | 99,328 | 10/10 | Passed |
| `mixed/win4/independent` | 175,062.0 | 175,062.0 | 5,145.5 | 99,328 | 10/10 | Passed |
| `mixed/win8/chain` | 308,375.5 | 308,375.5 | 92,666.5 | 100,352 | 10/10 | Passed |
| `mixed/win8/independent` | 195,958.0 | 195,958.0 | 5,687.5 | 100,352 | 10/10 | Passed |
| `prepare/scan` | 6,000.0 | 6,000.0 | — | 512 | 10/10 | Passed |
| `prepare/shuffle` | 8,000.0 | 8,000.0 | — | 512 | 10/10 | Passed |
| `prepare/win1` | 11,500.0 | 11,500.0 | — | 512 | 10/10 | Passed |
| `prepare/win16` | 6,958.0 | 6,958.0 | — | 8,192 | 10/10 | Passed |
| `prepare/win2` | 7,062.5 | 7,062.5 | — | 1,024 | 10/10 | Passed |
| `prepare/win4` | 8,395.5 | 8,395.5 | — | 2,048 | 10/10 | Passed |
| `prepare/win8` | 7,292.0 | 7,292.0 | — | 4,096 | 10/10 | Passed |

## MT05 · Mixed fold

Lead owns these 246 cases. Review assigned to Windows. Requires MT02–04.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `fold/n16/b1/cpu` | 62,458.5 | 62,458.5 | — | 1,048,576 | 10/10 | Passed |
| `fold/n16/b1/kara/fresh` | 759,500.0 | 759,500.0 | 127,062.5 | 2,097,152 | 10/10 | Passed |
| `fold/n16/b1/kara/resident` | 413,979.0 | 413,979.0 | 128,291.5 | 1,572,864 | 10/10 | Passed |
| `fold/n16/b1/kara/reuse` | 588,625.5 | 520,417.0 | 128,771.0 | 2,097,152 | 9/10 | Passed |
| `fold/n16/b1/pack_alloc` | 129,938.0 | 129,938.0 | — | 1,048,576 | 10/10 | Passed |
| `fold/n16/b1/pack_reuse` | 24,437.5 | 24,437.5 | — | 1,048,576 | 10/10 | Passed |
| `fold/n16/b1/read` | 132,708.0 | 132,708.0 | — | 1,572,864 | 10/10 | Passed |
| `fold/n16/b1/ref32/fresh` | 991,146.0 | 991,146.0 | 272,166.5 | 2,097,152 | 10/10 | Passed |
| `fold/n16/b1/ref32/resident` | 574,562.5 | 575,750.0 | 272,854.0 | 1,572,864 | 9/10 | Passed |
| `fold/n16/b1/ref32/reuse` | 804,313.0 | 804,313.0 | 273,604.5 | 2,097,152 | 10/10 | Passed |
| `fold/n16/b1/ref64/fresh` | 1,006,646.0 | 1,006,646.0 | 373,437.0 | 2,097,152 | 10/10 | Passed |
| `fold/n16/b1/ref64/resident` | 697,791.5 | 692,916.0 | 371,021.0 | 1,572,864 | 9/10 | Passed |
| `fold/n16/b1/ref64/reuse` | 874,521.0 | 874,521.0 | 370,354.0 | 2,097,152 | 10/10 | Passed |
| `fold/n16/b1/scan/fresh` | 1,172,583.5 | 1,172,583.5 | 499,500.5 | 2,097,408 | 10/10 | Passed |
| `fold/n16/b1/scan/rebuild` | 1,015,020.5 | 1,015,020.5 | 499,562.5 | 2,097,408 | 10/10 | Passed |
| `fold/n16/b1/scan/resident` | 828,375.0 | 819,833.0 | 498,812.0 | 1,573,120 | 9/10 | Passed |
| `fold/n16/b1/scan/reuse` | 1,027,916.5 | 1,026,667.0 | 498,750.0 | 2,097,408 | 9/10 | Passed |
| `fold/n16/b1/shuffle/fresh` | 944,000.0 | 944,000.0 | 241,354.0 | 2,097,408 | 10/10 | Passed |
| `fold/n16/b1/shuffle/rebuild` | 751,104.5 | 751,104.5 | 242,750.0 | 2,097,408 | 10/10 | Passed |
| `fold/n16/b1/shuffle/resident` | 547,896.0 | 547,896.0 | 241,604.5 | 1,573,120 | 10/10 | Passed |
| `fold/n16/b1/shuffle/reuse` | 750,083.0 | 716,708.0 | 245,167.0 | 2,097,408 | 9/10 | Passed |
| `fold/n16/b1/win1/fresh` | 719,937.5 | 608,333.0 | 91,563.0 | 2,097,408 | 9/10 | Passed |
| `fold/n16/b1/win1/rebuild` | 619,208.0 | 619,208.0 | 91,062.5 | 2,097,408 | 10/10 | Passed |
| `fold/n16/b1/win1/resident` | 381,458.0 | 381,458.0 | 90,458.0 | 1,573,120 | 10/10 | Passed |
| `fold/n16/b1/win1/reuse` | 546,708.0 | 546,708.0 | 91,291.5 | 2,097,408 | 10/10 | Passed |
| `fold/n16/b1/win16/fresh` | 700,875.0 | 700,875.0 | 47,708.0 | 2,101,248 | 10/10 | Passed |
| `fold/n16/b1/win16/rebuild` | 612,500.0 | 612,500.0 | 48,999.5 | 2,101,248 | 10/10 | Passed |
| `fold/n16/b1/win16/resident` | 374,458.5 | 374,458.5 | 47,916.0 | 1,576,960 | 10/10 | Passed |
| `fold/n16/b1/win16/reuse` | 533,458.5 | 533,458.5 | 48,416.5 | 2,101,248 | 10/10 | Passed |
| `fold/n16/b1/win2/fresh` | 969,208.0 | 969,208.0 | 68,291.5 | 2,097,664 | 10/10 | Passed |
| `fold/n16/b1/win2/rebuild` | 554,792.0 | 554,792.0 | 64,917.0 | 2,097,664 | 10/10 | Passed |
| `fold/n16/b1/win2/resident` | 390,791.5 | 390,791.5 | 64,812.0 | 1,573,376 | 10/10 | Passed |
| `fold/n16/b1/win2/reuse` | 592,250.0 | 592,250.0 | 64,895.5 | 2,097,664 | 10/10 | Passed |
| `fold/n16/b1/win4/fresh` | 760,062.5 | 760,062.5 | 53,187.5 | 2,098,176 | 10/10 | Passed |
| `fold/n16/b1/win4/rebuild` | 611,791.5 | 611,791.5 | 51,208.5 | 2,098,176 | 10/10 | Passed |
| `fold/n16/b1/win4/resident` | 358,708.0 | 358,708.0 | 51,417.0 | 1,573,888 | 10/10 | Passed |
| `fold/n16/b1/win4/reuse` | 551,396.0 | 551,396.0 | 51,062.5 | 2,098,176 | 10/10 | Passed |
| `fold/n16/b1/win8/fresh` | 795,312.5 | 795,312.5 | 52,187.5 | 2,099,200 | 10/10 | Passed |
| `fold/n16/b1/win8/rebuild` | 680,813.0 | 680,813.0 | 51,750.0 | 2,099,200 | 10/10 | Passed |
| `fold/n16/b1/win8/resident` | 365,687.5 | 365,687.5 | 51,645.5 | 1,574,912 | 10/10 | Passed |
| `fold/n16/b1/win8/reuse` | 574,124.5 | 574,124.5 | 52,916.5 | 2,099,200 | 10/10 | Passed |
| `fold/n16/b2/cpu` | 154,791.5 | 154,791.5 | — | 2,097,152 | 10/10 | Passed |
| `fold/n16/b2/kara/fresh` | 1,425,645.5 | 1,403,958.0 | 244,291.5 | 4,194,304 | 9/10 | Passed |
| `fold/n16/b2/kara/resident` | 554,792.0 | 554,167.0 | 242,521.0 | 3,145,728 | 9/10 | Passed |
| `fold/n16/b2/kara/reuse` | 959,792.0 | 915,334.0 | 244,208.0 | 4,194,304 | 9/10 | Passed |
| `fold/n16/b2/pack_alloc` | 257,166.5 | 257,166.5 | — | 2,097,152 | 10/10 | Passed |
| `fold/n16/b2/pack_reuse` | 61,083.5 | 61,083.5 | — | 2,097,152 | 10/10 | Passed |
| `fold/n16/b2/read` | 268,646.0 | 268,646.0 | — | 3,145,728 | 10/10 | Passed |
| `fold/n16/b2/ref32/fresh` | 1,875,479.5 | 1,875,479.5 | 534,041.5 | 4,194,304 | 10/10 | Passed |
| `fold/n16/b2/ref32/resident` | 857,771.0 | 857,771.0 | 532,854.0 | 3,145,728 | 10/10 | Passed |
| `fold/n16/b2/ref32/reuse` | 1,288,500.0 | 1,127,666.0 | 533,083.5 | 4,194,304 | 9/10 | Passed |
| `fold/n16/b2/ref64/fresh` | 1,824,250.0 | 1,824,250.0 | 727,604.5 | 4,194,304 | 10/10 | Passed |
| `fold/n16/b2/ref64/resident` | 1,050,375.0 | 1,050,375.0 | 726,583.5 | 3,145,728 | 10/10 | Passed |
| `fold/n16/b2/ref64/reuse` | 1,507,896.0 | 1,507,896.0 | 728,437.0 | 4,194,304 | 10/10 | Passed |
| `fold/n16/b2/scan/fresh` | 2,152,208.5 | 2,152,208.5 | 974,396.0 | 4,194,560 | 10/10 | Passed |
| `fold/n16/b2/scan/rebuild` | 1,630,145.5 | 1,546,833.0 | 969,645.5 | 4,194,560 | 9/10 | Passed |
| `fold/n16/b2/scan/resident` | 1,290,479.0 | 1,288,458.0 | 971,375.0 | 3,145,984 | 9/10 | Passed |
| `fold/n16/b2/scan/reuse` | 1,831,312.5 | 1,831,312.5 | 971,104.0 | 4,194,560 | 10/10 | Passed |
| `fold/n16/b2/shuffle/fresh` | 1,366,625.5 | 1,366,625.5 | 465,791.5 | 4,194,560 | 10/10 | Passed |
| `fold/n16/b2/shuffle/rebuild` | 1,034,437.5 | 1,034,437.5 | 466,375.0 | 4,194,560 | 10/10 | Passed |
| `fold/n16/b2/shuffle/resident` | 763,000.0 | 757,437.0 | 468,312.5 | 3,145,984 | 8/10 | Passed |
| `fold/n16/b2/shuffle/reuse` | 1,117,729.0 | 1,117,729.0 | 465,625.0 | 4,194,560 | 10/10 | Passed |
| `fold/n16/b2/win1/fresh` | 1,319,854.5 | 1,319,854.5 | 171,145.5 | 4,194,560 | 10/10 | Passed |
| `fold/n16/b2/win1/rebuild` | 880,958.5 | 875,792.0 | 171,479.5 | 4,194,560 | 9/10 | Passed |
| `fold/n16/b2/win1/resident` | 470,708.0 | 470,166.0 | 171,271.0 | 3,145,984 | 9/10 | Passed |
| `fold/n16/b2/win1/reuse` | 833,104.0 | 819,958.0 | 169,834.0 | 4,194,560 | 9/10 | Passed |
| `fold/n16/b2/win16/fresh` | 1,161,666.0 | 1,161,666.0 | 86,312.5 | 4,198,400 | 10/10 | Passed |
| `fold/n16/b2/win16/rebuild` | 841,583.5 | 833,875.0 | 84,145.5 | 4,198,400 | 9/10 | Passed |
| `fold/n16/b2/win16/resident` | 382,500.0 | 382,500.0 | 86,292.0 | 3,149,824 | 10/10 | Passed |
| `fold/n16/b2/win16/reuse` | 823,999.5 | 807,541.0 | 83,646.5 | 4,198,400 | 9/10 | Passed |
| `fold/n16/b2/win2/fresh` | 1,227,083.0 | 1,227,083.0 | 119,312.5 | 4,194,816 | 10/10 | Passed |
| `fold/n16/b2/win2/rebuild` | 795,063.0 | 795,063.0 | 127,645.5 | 4,194,816 | 10/10 | Passed |
| `fold/n16/b2/win2/resident` | 449,292.0 | 446,667.0 | 123,646.0 | 3,146,240 | 9/10 | Passed |
| `fold/n16/b2/win2/reuse` | 839,687.5 | 839,687.5 | 123,812.5 | 4,194,816 | 10/10 | Passed |
| `fold/n16/b2/win4/fresh` | 1,134,833.0 | 1,124,833.0 | 91,666.0 | 4,195,328 | 9/10 | Passed |
| `fold/n16/b2/win4/rebuild` | 793,791.5 | 793,791.5 | 94,854.0 | 4,195,328 | 10/10 | Passed |
| `fold/n16/b2/win4/resident` | 416,854.5 | 411,667.0 | 93,208.0 | 3,146,752 | 9/10 | Passed |
| `fold/n16/b2/win4/reuse` | 811,979.5 | 811,979.5 | 93,396.0 | 4,195,328 | 10/10 | Passed |
| `fold/n16/b2/win8/fresh` | 1,134,270.5 | 1,134,270.5 | 93,750.5 | 4,196,352 | 10/10 | Passed |
| `fold/n16/b2/win8/rebuild` | 803,145.5 | 803,145.5 | 94,791.5 | 4,196,352 | 10/10 | Passed |
| `fold/n16/b2/win8/resident` | 393,062.0 | 393,062.0 | 94,958.0 | 3,147,776 | 10/10 | Passed |
| `fold/n16/b2/win8/reuse` | 787,708.5 | 782,958.0 | 95,166.0 | 4,196,352 | 9/10 | Passed |
| `fold/n16/b4/cpu` | 186,375.0 | 186,375.0 | — | 4,194,304 | 10/10 | Passed |
| `fold/n16/b4/kara/fresh` | 1,894,229.5 | 1,894,229.5 | 474,250.0 | 8,388,608 | 10/10 | Passed |
| `fold/n16/b4/kara/resident` | 760,854.5 | 760,854.5 | 473,479.0 | 6,291,456 | 10/10 | Passed |
| `fold/n16/b4/kara/reuse` | 1,496,500.0 | 1,476,750.0 | 473,583.5 | 8,388,608 | 9/10 | Passed |
| `fold/n16/b4/pack_alloc` | 372,604.5 | 372,604.5 | — | 4,194,304 | 10/10 | Passed |
| `fold/n16/b4/pack_reuse` | 102,688.0 | 102,688.0 | — | 4,194,304 | 10/10 | Passed |
| `fold/n16/b4/read` | 419,000.0 | 419,000.0 | — | 6,291,456 | 10/10 | Passed |
| `fold/n16/b4/ref32/fresh` | 2,579,333.5 | 2,579,333.5 | 1,045,645.5 | 8,388,608 | 10/10 | Passed |
| `fold/n16/b4/ref32/resident` | 1,366,396.5 | 1,366,396.5 | 1,046,375.0 | 6,291,456 | 6/10 | Passed |
| `fold/n16/b4/ref32/reuse` | 2,301,896.0 | 2,301,896.0 | 1,043,750.0 | 8,388,608 | 10/10 | Passed |
| `fold/n16/b4/ref64/fresh` | 3,402,104.0 | 3,402,104.0 | 1,433,020.5 | 8,388,608 | 10/10 | Passed |
| `fold/n16/b4/ref64/resident` | 1,765,104.0 | 1,754,062.5 | 1,430,958.5 | 6,291,456 | 8/10 | Passed |
| `fold/n16/b4/ref64/reuse` | 2,716,125.0 | 2,716,125.0 | 1,432,187.5 | 8,388,608 | 10/10 | Passed |
| `fold/n16/b4/scan/fresh` | 3,871,916.5 | 3,871,916.5 | 1,926,333.0 | 8,388,864 | 10/10 | Passed |
| `fold/n16/b4/scan/rebuild` | 2,974,229.0 | 2,854,770.5 | 1,919,729.0 | 8,388,864 | 8/10 | Passed |
| `fold/n16/b4/scan/resident` | 2,307,875.0 | 2,307,875.0 | 1,920,479.0 | 6,291,712 | 10/10 | Passed |
| `fold/n16/b4/scan/reuse` | 3,055,500.0 | 3,044,917.0 | 1,919,229.0 | 8,388,864 | 9/10 | Passed |
| `fold/n16/b4/shuffle/fresh` | 2,370,500.0 | 2,370,500.0 | 917,333.5 | 8,388,864 | 10/10 | Passed |
| `fold/n16/b4/shuffle/rebuild` | 1,920,458.5 | 1,794,250.0 | 914,771.5 | 8,388,864 | 9/10 | Passed |
| `fold/n16/b4/shuffle/resident` | 1,257,667.0 | 1,257,667.0 | 914,646.0 | 6,291,712 | 10/10 | Passed |
| `fold/n16/b4/shuffle/reuse` | 2,007,792.0 | 1,995,500.0 | 915,958.0 | 8,388,864 | 9/10 | Passed |
| `fold/n16/b4/win1/fresh` | 1,816,270.5 | 1,803,708.0 | 331,812.5 | 8,388,864 | 9/10 | Passed |
| `fold/n16/b4/win1/rebuild` | 1,314,645.5 | 1,314,645.5 | 332,895.5 | 8,388,864 | 10/10 | Passed |
| `fold/n16/b4/win1/resident` | 659,792.0 | 656,875.0 | 328,563.0 | 6,291,712 | 9/10 | Passed |
| `fold/n16/b4/win1/reuse` | 1,421,646.0 | 1,421,646.0 | 327,625.5 | 8,388,864 | 10/10 | Passed |
| `fold/n16/b4/win16/fresh` | 1,594,229.0 | 1,594,229.0 | 159,041.5 | 8,392,704 | 10/10 | Passed |
| `fold/n16/b4/win16/rebuild` | 1,174,187.5 | 1,174,187.5 | 164,958.5 | 8,392,704 | 10/10 | Passed |
| `fold/n16/b4/win16/resident` | 446,062.5 | 402,292.0 | 155,437.5 | 6,295,552 | 9/10 | Passed |
| `fold/n16/b4/win16/reuse` | 1,423,000.0 | 1,423,000.0 | 164,916.0 | 8,392,704 | 10/10 | Passed |
| `fold/n16/b4/win2/fresh` | 1,571,416.5 | 1,571,416.5 | 228,500.0 | 8,389,120 | 10/10 | Passed |
| `fold/n16/b4/win2/rebuild` | 1,084,521.0 | 1,084,521.0 | 259,520.5 | 8,389,120 | 10/10 | Passed |
| `fold/n16/b4/win2/resident` | 570,521.0 | 566,250.0 | 273,063.0 | 6,291,968 | 9/10 | Passed |
| `fold/n16/b4/win2/reuse` | 1,074,687.5 | 1,074,687.5 | 265,562.5 | 8,389,120 | 10/10 | Passed |
| `fold/n16/b4/win4/fresh` | 1,643,625.0 | 1,640,500.0 | 171,812.0 | 8,389,632 | 9/10 | Passed |
| `fold/n16/b4/win4/rebuild` | 1,095,291.5 | 1,095,291.5 | 177,708.5 | 8,389,632 | 10/10 | Passed |
| `fold/n16/b4/win4/resident` | 481,396.0 | 478,917.0 | 176,812.5 | 6,292,480 | 9/10 | Passed |
| `fold/n16/b4/win4/reuse` | 1,065,249.5 | 885,333.0 | 170,749.5 | 8,389,632 | 9/10 | Passed |
| `fold/n16/b4/win8/fresh` | 1,906,500.0 | 1,906,500.0 | 175,624.5 | 8,390,656 | 10/10 | Passed |
| `fold/n16/b4/win8/rebuild` | 1,033,333.0 | 1,033,333.0 | 190,417.0 | 8,390,656 | 10/10 | Passed |
| `fold/n16/b4/win8/resident` | 505,875.0 | 501,583.0 | 192,625.0 | 6,293,504 | 9/10 | Passed |
| `fold/n16/b4/win8/reuse` | 1,059,479.5 | 1,059,479.5 | 171,812.5 | 8,390,656 | 10/10 | Passed |
| `fold/n20/b1/cpu` | 480,937.5 | 480,937.5 | — | 16,777,216 | 10/10 | Passed |
| `fold/n20/b1/kara/fresh` | 5,187,291.0 | 5,187,291.0 | 1,629,375.0 | 33,554,432 | 10/10 | Passed |
| `fold/n20/b1/kara/resident` | 2,184,833.0 | 2,182,729.0 | 1,856,187.5 | 25,165,824 | 8/10 | Passed |
| `fold/n20/b1/kara/reuse` | 3,816,604.0 | 3,764,000.0 | 1,857,167.0 | 33,554,432 | 9/10 | Passed |
| `fold/n20/b1/pack_alloc` | 1,218,417.0 | 1,218,417.0 | — | 16,777,216 | 10/10 | Passed |
| `fold/n20/b1/pack_reuse` | 341,812.5 | 340,729.0 | — | 16,777,216 | 8/10 | Passed |
| `fold/n20/b1/read` | 1,108,771.0 | 1,108,771.0 | — | 25,165,824 | 10/10 | Passed |
| `fold/n20/b1/ref32/fresh` | 7,880,729.0 | 7,880,729.0 | 4,102,125.0 | 33,554,432 | 10/10 | Passed |
| `fold/n20/b1/ref32/resident` | 4,592,562.5 | 4,592,562.5 | 4,137,645.5 | 25,165,824 | 8/10 | Passed |
| `fold/n20/b1/ref32/reuse` | 6,847,708.0 | 6,847,708.0 | 4,139,646.0 | 33,554,432 | 10/10 | Passed |
| `fold/n20/b1/ref64/fresh` | 8,496,729.0 | 8,293,833.0 | 4,576,687.5 | 33,554,432 | 9/10 | Passed |
| `fold/n20/b1/ref64/resident` | 6,038,813.0 | 6,050,542.0 | 5,677,917.0 | 25,165,824 | 7/10 | Passed |
| `fold/n20/b1/ref64/reuse` | 7,561,917.0 | 7,561,917.0 | 5,339,999.5 | 33,554,432 | 10/10 | Passed |
| `fold/n20/b1/scan/fresh` | 8,249,729.0 | 8,249,729.0 | 4,510,792.0 | 33,554,688 | 10/10 | Passed |
| `fold/n20/b1/scan/rebuild` | 8,212,979.0 | 8,212,979.0 | 5,741,583.5 | 33,554,688 | 10/10 | Passed |
| `fold/n20/b1/scan/resident` | 5,654,375.0 | 5,654,375.0 | 5,299,708.5 | 25,166,080 | 10/10 | Passed |
| `fold/n20/b1/scan/reuse` | 7,916,354.5 | 7,916,354.5 | 5,853,792.0 | 33,554,688 | 10/10 | Passed |
| `fold/n20/b1/shuffle/fresh` | 8,091,833.5 | 8,091,833.5 | 3,618,729.5 | 33,554,688 | 10/10 | Passed |
| `fold/n20/b1/shuffle/rebuild` | 5,382,979.5 | 5,382,979.5 | 3,268,187.5 | 33,554,688 | 10/10 | Passed |
| `fold/n20/b1/shuffle/resident` | 4,163,875.0 | 4,163,875.0 | 3,613,104.0 | 25,166,080 | 10/10 | Passed |
| `fold/n20/b1/shuffle/reuse` | 5,726,354.0 | 5,726,354.0 | 3,296,791.5 | 33,554,688 | 10/10 | Passed |
| `fold/n20/b1/win1/fresh` | 5,039,166.5 | 5,013,583.5 | 1,271,834.0 | 33,554,688 | 8/10 | Passed |
| `fold/n20/b1/win1/rebuild` | 3,185,624.5 | 3,145,520.5 | 1,272,145.5 | 33,554,688 | 8/10 | Passed |
| `fold/n20/b1/win1/resident` | 1,578,979.5 | 1,570,021.0 | 1,268,208.5 | 25,166,080 | 8/10 | Passed |
| `fold/n20/b1/win1/reuse` | 3,352,354.5 | 3,352,354.5 | 1,270,813.0 | 33,554,688 | 10/10 | Passed |
| `fold/n20/b1/win16/fresh` | 4,223,020.5 | 4,223,020.5 | 595,062.5 | 33,558,528 | 10/10 | Passed |
| `fold/n20/b1/win16/rebuild` | 2,554,166.5 | 2,480,583.0 | 596,271.0 | 33,558,528 | 9/10 | Passed |
| `fold/n20/b1/win16/resident` | 904,000.0 | 900,833.0 | 594,271.0 | 25,169,920 | 9/10 | Passed |
| `fold/n20/b1/win16/reuse` | 2,506,041.5 | 2,506,041.5 | 595,333.5 | 33,558,528 | 10/10 | Passed |
| `fold/n20/b1/win2/fresh` | 4,471,646.0 | 4,471,646.0 | 867,958.0 | 33,554,944 | 10/10 | Passed |
| `fold/n20/b1/win2/rebuild` | 2,750,771.0 | 2,750,771.0 | 868,021.5 | 33,554,944 | 10/10 | Passed |
| `fold/n20/b1/win2/resident` | 1,165,395.5 | 1,157,521.0 | 862,500.0 | 25,166,336 | 8/10 | Passed |
| `fold/n20/b1/win2/reuse` | 2,699,083.0 | 2,699,083.0 | 865,917.0 | 33,554,944 | 10/10 | Passed |
| `fold/n20/b1/win4/fresh` | 4,230,145.5 | 4,230,145.5 | 627,312.5 | 33,555,456 | 10/10 | Passed |
| `fold/n20/b1/win4/rebuild` | 2,506,875.0 | 2,477,625.0 | 630,958.5 | 33,555,456 | 8/10 | Passed |
| `fold/n20/b1/win4/resident` | 946,042.0 | 946,042.0 | 622,395.5 | 25,166,848 | 10/10 | Passed |
| `fold/n20/b1/win4/reuse` | 2,734,479.0 | 2,734,479.0 | 625,500.5 | 33,555,456 | 10/10 | Passed |
| `fold/n20/b1/win8/fresh` | 4,163,854.5 | 4,157,834.0 | 651,666.5 | 33,556,480 | 9/10 | Passed |
| `fold/n20/b1/win8/rebuild` | 2,524,188.0 | 2,519,917.0 | 643,271.0 | 33,556,480 | 9/10 | Passed |
| `fold/n20/b1/win8/resident` | 943,042.0 | 939,292.0 | 639,541.5 | 25,167,872 | 9/10 | Passed |
| `fold/n20/b1/win8/reuse` | 2,571,854.0 | 2,571,854.0 | 642,395.5 | 33,556,480 | 10/10 | Passed |
| `fold/n20/b2/cpu` | 848,812.0 | 848,812.0 | — | 33,554,432 | 10/10 | Passed |
| `fold/n20/b2/kara/fresh` | 10,557,708.5 | 10,557,708.5 | 3,702,000.0 | 67,108,864 | 10/10 | Passed |
| `fold/n20/b2/kara/resident` | 4,198,854.5 | 4,197,042.0 | 3,700,708.5 | 50,331,648 | 7/10 | Passed |
| `fold/n20/b2/kara/reuse` | 7,492,104.0 | 7,489,625.0 | 3,701,354.0 | 67,108,864 | 7/10 | Passed |
| `fold/n20/b2/pack_alloc` | 2,197,979.5 | 2,196,792.0 | — | 33,554,432 | 9/10 | Passed |
| `fold/n20/b2/pack_reuse` | 918,270.5 | 918,270.5 | — | 33,554,432 | 10/10 | Passed |
| `fold/n20/b2/read` | 2,121,104.0 | 2,121,104.0 | — | 50,331,648 | 10/10 | Passed |
| `fold/n20/b2/ref32/fresh` | 13,753,375.0 | 13,753,375.0 | 6,816,437.5 | 67,108,864 | 10/10 | Passed |
| `fold/n20/b2/ref32/resident` | 8,497,312.5 | 8,497,312.5 | 7,944,416.5 | 50,331,648 | 10/10 | Passed |
| `fold/n20/b2/ref32/reuse` | 10,355,854.0 | 10,355,854.0 | 6,312,833.5 | 67,108,864 | 10/10 | Passed |
| `fold/n20/b2/ref64/fresh` | 13,949,895.5 | 13,949,895.5 | 6,597,812.5 | 67,108,864 | 10/10 | Passed |
| `fold/n20/b2/ref64/resident` | 7,843,020.5 | 7,843,020.5 | 7,397,979.5 | 50,331,648 | 10/10 | Passed |
| `fold/n20/b2/ref64/reuse` | 11,042,333.5 | 11,042,333.5 | 6,943,249.5 | 67,108,864 | 10/10 | Passed |
| `fold/n20/b2/scan/fresh` | 13,783,375.0 | 13,783,375.0 | 7,165,459.0 | 67,109,120 | 10/10 | Passed |
| `fold/n20/b2/scan/rebuild` | 12,622,562.5 | 12,622,562.5 | 8,541,750.0 | 67,109,120 | 10/10 | Passed |
| `fold/n20/b2/scan/resident` | 7,394,458.5 | 7,394,458.5 | 6,813,916.5 | 50,331,904 | 10/10 | Passed |
| `fold/n20/b2/scan/reuse` | 10,593,375.0 | 10,593,375.0 | 6,765,021.0 | 67,109,120 | 10/10 | Passed |
| `fold/n20/b2/shuffle/fresh` | 14,193,000.0 | 14,193,000.0 | 7,220,917.0 | 67,109,120 | 10/10 | Passed |
| `fold/n20/b2/shuffle/rebuild` | 11,139,896.0 | 11,166,209.0 | 7,210,937.5 | 67,109,120 | 9/10 | Passed |
| `fold/n20/b2/shuffle/resident` | 5,693,688.0 | 5,693,688.0 | 5,276,896.0 | 50,331,904 | 10/10 | Passed |
| `fold/n20/b2/shuffle/reuse` | 11,223,604.0 | 11,223,604.0 | 7,195,812.0 | 67,109,120 | 10/10 | Passed |
| `fold/n20/b2/win1/fresh` | 9,424,312.5 | 9,414,125.0 | 2,523,353.5 | 67,109,120 | 9/10 | Passed |
| `fold/n20/b2/win1/rebuild` | 6,417,958.0 | 6,417,958.0 | 2,525,333.5 | 67,109,120 | 10/10 | Passed |
| `fold/n20/b2/win1/resident` | 2,963,771.0 | 2,963,771.0 | 2,520,750.0 | 50,331,904 | 10/10 | Passed |
| `fold/n20/b2/win1/reuse` | 6,298,104.0 | 6,268,875.0 | 2,521,687.5 | 67,109,120 | 9/10 | Passed |
| `fold/n20/b2/win16/fresh` | 7,888,125.0 | 7,888,125.0 | 1,180,604.0 | 67,112,960 | 10/10 | Passed |
| `fold/n20/b2/win16/rebuild` | 4,783,000.5 | 4,738,667.0 | 1,181,229.0 | 67,112,960 | 9/10 | Passed |
| `fold/n20/b2/win16/resident` | 1,640,896.0 | 1,624,417.0 | 1,179,354.0 | 50,335,744 | 9/10 | Passed |
| `fold/n20/b2/win16/reuse` | 4,806,291.5 | 4,805,416.0 | 1,182,708.0 | 67,112,960 | 9/10 | Passed |
| `fold/n20/b2/win2/fresh` | 8,479,833.5 | 8,479,833.5 | 1,724,500.0 | 67,109,376 | 10/10 | Passed |
| `fold/n20/b2/win2/rebuild` | 5,463,812.0 | 5,455,791.0 | 1,726,354.5 | 67,109,376 | 9/10 | Passed |
| `fold/n20/b2/win2/resident` | 2,254,458.0 | 2,250,583.0 | 1,712,208.5 | 50,332,160 | 9/10 | Passed |
| `fold/n20/b2/win2/reuse` | 5,421,958.5 | 5,421,958.5 | 1,715,875.0 | 67,109,376 | 10/10 | Passed |
| `fold/n20/b2/win4/fresh` | 8,011,812.0 | 8,011,812.0 | 1,249,604.0 | 67,109,888 | 10/10 | Passed |
| `fold/n20/b2/win4/rebuild` | 5,171,958.5 | 5,171,958.5 | 1,249,895.5 | 67,109,888 | 10/10 | Passed |
| `fold/n20/b2/win4/resident` | 1,723,812.5 | 1,723,812.5 | 1,233,083.0 | 50,332,672 | 10/10 | Passed |
| `fold/n20/b2/win4/reuse` | 4,921,166.5 | 4,921,166.5 | 1,235,854.0 | 67,109,888 | 10/10 | Passed |
| `fold/n20/b2/win8/fresh` | 8,122,271.0 | 8,122,271.0 | 1,282,874.0 | 67,110,912 | 10/10 | Passed |
| `fold/n20/b2/win8/rebuild` | 4,943,479.5 | 4,943,479.5 | 1,276,396.0 | 67,110,912 | 10/10 | Passed |
| `fold/n20/b2/win8/resident` | 1,738,187.5 | 1,738,187.5 | 1,268,375.5 | 50,333,696 | 10/10 | Passed |
| `fold/n20/b2/win8/reuse` | 4,902,146.0 | 4,902,146.0 | 1,269,958.5 | 67,110,912 | 10/10 | Passed |
| `fold/n20/b4/cpu` | 1,694,979.0 | 1,694,979.0 | — | 67,108,864 | 10/10 | Passed |
| `fold/n20/b4/kara/fresh` | 20,095,771.0 | 20,095,771.0 | 6,488,146.0 | 134,217,728 | 10/10 | Passed |
| `fold/n20/b4/kara/resident` | 6,274,166.5 | 6,274,166.5 | 5,788,479.5 | 100,663,296 | 10/10 | Passed |
| `fold/n20/b4/kara/reuse` | 13,918,291.5 | 13,918,291.5 | 6,488,312.5 | 134,217,728 | 10/10 | Passed |
| `fold/n20/b4/pack_alloc` | 4,215,208.5 | 4,215,208.5 | — | 67,108,864 | 10/10 | Passed |
| `fold/n20/b4/pack_reuse` | 1,608,229.0 | 1,600,083.0 | — | 67,108,864 | 9/10 | Passed |
| `fold/n20/b4/read` | 4,238,562.0 | 4,238,562.0 | — | 100,663,296 | 10/10 | Passed |
| `fold/n20/b4/ref32/fresh` | 22,837,666.5 | 22,837,666.5 | 9,175,500.0 | 134,217,728 | 10/10 | Passed |
| `fold/n20/b4/ref32/resident` | 8,008,666.5 | 8,008,666.5 | 7,356,021.5 | 100,663,296 | 10/10 | Passed |
| `fold/n20/b4/ref32/reuse` | 14,951,270.5 | 14,951,270.5 | 7,552,271.0 | 134,217,728 | 10/10 | Passed |
| `fold/n20/b4/ref64/fresh` | 23,008,875.0 | 23,008,875.0 | 9,355,895.5 | 134,217,728 | 10/10 | Passed |
| `fold/n20/b4/ref64/resident` | 8,091,437.5 | 8,056,583.0 | 7,577,251.0 | 100,663,296 | 9/10 | Passed |
| `fold/n20/b4/ref64/reuse` | 15,757,188.0 | 15,757,188.0 | 8,552,645.0 | 134,217,728 | 10/10 | Passed |
| `fold/n20/b4/scan/fresh` | 23,386,417.0 | 23,386,417.0 | 9,646,707.5 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/scan/rebuild` | 17,359,500.0 | 17,359,500.0 | 9,996,813.0 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/scan/resident` | 10,068,249.5 | 10,068,249.5 | 9,431,208.5 | 100,663,552 | 10/10 | Passed |
| `fold/n20/b4/scan/reuse` | 17,311,021.0 | 17,311,021.0 | 9,756,687.0 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/shuffle/fresh` | 23,034,937.5 | 23,034,937.5 | 9,763,250.0 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/shuffle/rebuild` | 15,705,375.0 | 15,705,375.0 | 8,460,354.0 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/shuffle/resident` | 8,458,521.0 | 8,458,521.0 | 7,586,062.5 | 100,663,552 | 10/10 | Passed |
| `fold/n20/b4/shuffle/reuse` | 16,263,874.5 | 16,263,874.5 | 8,899,458.5 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/win1/fresh` | 18,327,333.5 | 18,327,333.5 | 5,028,228.5 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/win1/rebuild` | 12,299,812.0 | 12,299,812.0 | 5,027,770.5 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/win1/resident` | 5,527,437.5 | 5,527,437.5 | 5,023,020.5 | 100,663,552 | 10/10 | Passed |
| `fold/n20/b4/win1/reuse` | 12,246,021.0 | 12,246,021.0 | 5,041,791.5 | 134,217,984 | 10/10 | Passed |
| `fold/n20/b4/win16/fresh` | 15,170,354.5 | 15,170,354.5 | 2,344,937.5 | 134,221,824 | 10/10 | Passed |
| `fold/n20/b4/win16/rebuild` | 8,952,499.5 | 8,952,499.5 | 1,966,937.0 | 134,221,824 | 10/10 | Passed |
| `fold/n20/b4/win16/resident` | 2,856,916.5 | 2,856,750.0 | 2,350,854.5 | 100,667,392 | 9/10 | Passed |
| `fold/n20/b4/win16/reuse` | 9,271,646.0 | 9,271,646.0 | 2,355,542.0 | 134,221,824 | 10/10 | Passed |
| `fold/n20/b4/win2/fresh` | 16,746,729.0 | 16,746,729.0 | 3,421,208.5 | 134,218,240 | 10/10 | Passed |
| `fold/n20/b4/win2/rebuild` | 10,246,416.5 | 10,246,416.5 | 3,420,937.5 | 134,218,240 | 10/10 | Passed |
| `fold/n20/b4/win2/resident` | 3,935,562.0 | 3,921,020.5 | 3,412,791.0 | 100,663,808 | 8/10 | Passed |
| `fold/n20/b4/win2/reuse` | 10,477,792.0 | 10,477,792.0 | 3,416,583.0 | 134,218,240 | 10/10 | Passed |
| `fold/n20/b4/win4/fresh` | 15,416,250.5 | 15,416,250.5 | 2,473,583.0 | 134,218,752 | 10/10 | Passed |
| `fold/n20/b4/win4/rebuild` | 9,305,312.5 | 9,305,312.5 | 2,480,396.0 | 134,218,752 | 10/10 | Passed |
| `fold/n20/b4/win4/resident` | 2,960,771.0 | 2,960,771.0 | 2,454,438.0 | 100,664,320 | 10/10 | Passed |
| `fold/n20/b4/win4/reuse` | 10,202,708.5 | 10,202,708.5 | 2,457,938.0 | 134,218,752 | 10/10 | Passed |
| `fold/n20/b4/win8/fresh` | 15,420,042.0 | 15,420,042.0 | 2,547,520.5 | 134,219,776 | 10/10 | Passed |
| `fold/n20/b4/win8/rebuild` | 9,351,083.5 | 9,319,771.5 | 2,536,458.5 | 134,219,776 | 8/10 | Passed |
| `fold/n20/b4/win8/resident` | 3,020,187.5 | 3,018,875.0 | 2,524,499.5 | 100,665,344 | 9/10 | Passed |
| `fold/n20/b4/win8/reuse` | 9,357,666.0 | 9,306,291.0 | 2,525,604.0 | 134,219,776 | 9/10 | Passed |

## MT06 · Evaluation and tuning

Reference + Lead owns these 96 cases. Review assigned to Products. Requires MT05.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `eval/n16/b1/allocated/r0` | 1,126,167.0 | 1,126,167.0 | 439,375.0 | 1,835,024 | 10/10 | Passed |
| `eval/n16/b1/borrowed/r0` | 823,146.0 | 823,146.0 | 439,208.0 | 1,835,024 | 10/10 | Passed |
| `eval/n16/b1/cpu/r0` | 287,270.5 | 287,270.5 | — | 1,048,592 | 10/10 | Passed |
| `eval/n16/b1/resident/r0` | 744,999.5 | 744,999.5 | 439,187.5 | 1,835,024 | 10/10 | Passed |
| `eval/n16/b2/allocated/r0` | 1,481,292.0 | 1,481,292.0 | 713,249.5 | 3,670,048 | 10/10 | Passed |
| `eval/n16/b2/borrowed/r0` | 1,147,312.0 | 1,147,312.0 | 727,750.0 | 3,670,048 | 10/10 | Passed |
| `eval/n16/b2/cpu/r0` | 428,541.5 | 428,541.5 | — | 1,572,896 | 10/10 | Passed |
| `eval/n16/b2/resident/r0` | 1,043,958.0 | 1,043,958.0 | 728,666.5 | 3,670,048 | 10/10 | Passed |
| `eval/n16/b4/allocated/r0` | 2,354,062.5 | 2,354,062.5 | 1,304,166.5 | 7,340,096 | 10/10 | Passed |
| `eval/n16/b4/borrowed/r0` | 1,748,354.0 | 1,705,000.0 | 1,285,041.5 | 7,340,096 | 9/10 | Passed |
| `eval/n16/b4/cpu/r0` | 950,208.5 | 950,208.5 | — | 2,621,504 | 10/10 | Passed |
| `eval/n16/b4/resident/r0` | 1,651,396.0 | 1,647,000.0 | 1,313,375.5 | 7,340,096 | 9/10 | Passed |
| `eval/n20/b1/allocated/r0` | 4,901,083.0 | 4,901,083.0 | 2,671,750.0 | 29,360,144 | 10/10 | Passed |
| `eval/n20/b1/borrowed/r0` | 3,386,062.0 | 3,386,062.0 | 2,413,541.5 | 29,360,144 | 10/10 | Passed |
| `eval/n20/b1/cpu/r0` | 1,991,729.5 | 1,991,729.5 | — | 16,777,232 | 10/10 | Passed |
| `eval/n20/b1/resident/r0` | 2,420,687.5 | 2,389,250.0 | 2,130,250.5 | 29,360,144 | 9/10 | Passed |
| `eval/n20/b2/allocated/r0` | 7,698,666.5 | 7,698,666.5 | 3,367,500.0 | 58,720,288 | 10/10 | Passed |
| `eval/n20/b2/borrowed/r0` | 5,485,625.0 | 5,485,625.0 | 3,903,541.5 | 58,720,288 | 10/10 | Passed |
| `eval/n20/b2/cpu/r0` | 4,164,708.0 | 4,164,708.0 | — | 25,165,856 | 10/10 | Passed |
| `eval/n20/b2/resident/r0` | 3,724,312.5 | 3,724,312.5 | 3,304,708.5 | 58,720,288 | 10/10 | Passed |
| `eval/n20/b4/allocated/r0` | 14,159,521.0 | 14,159,521.0 | 5,859,395.5 | 117,440,576 | 10/10 | Passed |
| `eval/n20/b4/borrowed/r0` | 8,661,187.0 | 8,661,187.0 | 6,260,187.5 | 117,440,576 | 10/10 | Passed |
| `eval/n20/b4/cpu/r0` | 6,923,937.5 | 6,923,937.5 | — | 41,943,104 | 10/10 | Passed |
| `eval/n20/b4/resident/r0` | 6,186,187.5 | 6,186,187.5 | 5,851,895.5 | 117,440,576 | 10/10 | Passed |
| `tune/n16/b4/kara/w1/p1` | 786,187.5 | 786,187.5 | 473,250.5 | 6,291,456 | 10/10 | Passed |
| `tune/n16/b4/kara/w1/p2` | 772,562.5 | 768,250.0 | 476,584.0 | 6,291,456 | 9/10 | Passed |
| `tune/n16/b4/kara/w1/p4` | 781,958.5 | 781,958.5 | 478,625.0 | 6,291,456 | 10/10 | Passed |
| `tune/n16/b4/kara/w2/p1` | 786,187.5 | 780,041.0 | 473,645.5 | 6,291,456 | 9/10 | Passed |
| `tune/n16/b4/kara/w2/p2` | 786,167.0 | 782,750.0 | 476,416.5 | 6,291,456 | 9/10 | Passed |
| `tune/n16/b4/kara/w2/p4` | 799,729.5 | 799,729.5 | 478,979.5 | 6,291,456 | 10/10 | Passed |
| `tune/n16/b4/kara/w4/p1` | 795,771.0 | 795,771.0 | 473,250.5 | 6,291,456 | 10/10 | Passed |
| `tune/n16/b4/kara/w4/p2` | 750,312.0 | 725,041.0 | 477,166.5 | 6,291,456 | 9/10 | Passed |
| `tune/n16/b4/kara/w4/p4` | 787,042.0 | 787,042.0 | 479,375.0 | 6,291,456 | 10/10 | Passed |
| `tune/n16/b4/kara/w8/p1` | 788,604.0 | 788,604.0 | 476,146.0 | 6,291,456 | 10/10 | Passed |
| `tune/n16/b4/kara/w8/p2` | 795,083.0 | 793,833.0 | 477,895.5 | 6,291,456 | 9/10 | Passed |
| `tune/n16/b4/kara/w8/p4` | 784,312.5 | 784,312.5 | 491,645.5 | 6,291,456 | 10/10 | Passed |
| `tune/n16/b4/win16/w1/p1` | 487,604.5 | 483,583.5 | 174,125.0 | 6,295,552 | 8/10 | Passed |
| `tune/n16/b4/win16/w1/p2` | 439,458.0 | 424,500.0 | 171,187.5 | 6,295,552 | 9/10 | Passed |
| `tune/n16/b4/win16/w1/p4` | 474,416.5 | 467,625.0 | 187,687.5 | 6,295,552 | 9/10 | Passed |
| `tune/n16/b4/win16/w2/p1` | 499,666.5 | 499,083.0 | 166,354.0 | 6,295,552 | 9/10 | Passed |
| `tune/n16/b4/win16/w2/p2` | 478,041.5 | 478,041.5 | 174,625.0 | 6,295,552 | 10/10 | Passed |
| `tune/n16/b4/win16/w2/p4` | 480,228.5 | 474,416.0 | 179,917.0 | 6,295,552 | 9/10 | Passed |
| `tune/n16/b4/win16/w4/p1` | 478,916.5 | 478,916.5 | 160,771.5 | 6,295,552 | 10/10 | Passed |
| `tune/n16/b4/win16/w4/p2` | 453,542.0 | 453,542.0 | 171,479.0 | 6,295,552 | 10/10 | Passed |
| `tune/n16/b4/win16/w4/p4` | 461,937.5 | 448,312.5 | 181,646.5 | 6,295,552 | 8/10 | Passed |
| `tune/n16/b4/win16/w8/p1` | 480,041.5 | 480,041.5 | 155,791.5 | 6,295,552 | 10/10 | Passed |
| `tune/n16/b4/win16/w8/p2` | 458,187.5 | 458,187.5 | 159,958.5 | 6,295,552 | 10/10 | Passed |
| `tune/n16/b4/win16/w8/p4` | 505,458.0 | 500,166.0 | 166,791.5 | 6,295,552 | 9/10 | Passed |
| `tune/n20/b4/kara/w1/p1` | 7,573,812.5 | 7,512,875.0 | 7,106,083.5 | 100,663,296 | 9/10 | Passed |
| `tune/n20/b4/kara/w1/p2` | 6,462,958.0 | 6,462,958.0 | 5,999,500.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w1/p4` | 7,263,062.5 | 7,263,062.5 | 6,677,104.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w2/p1` | 6,743,770.5 | 6,743,770.5 | 6,221,083.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w2/p2` | 8,085,437.5 | 8,085,437.5 | 7,375,937.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w2/p4` | 6,194,792.0 | 6,194,792.0 | 5,563,916.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w4/p1` | 8,132,604.5 | 8,132,604.5 | 7,384,666.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w4/p2` | 6,752,417.0 | 6,752,417.0 | 6,251,020.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w4/p4` | 7,575,479.0 | 7,575,479.0 | 7,083,916.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w8/p1` | 7,632,770.5 | 7,632,770.5 | 7,146,437.5 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w8/p2` | 7,549,979.5 | 7,549,979.5 | 6,995,313.0 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/kara/w8/p4` | 7,999,708.5 | 7,999,708.5 | 7,377,917.0 | 100,663,296 | 10/10 | Passed |
| `tune/n20/b4/win16/w1/p1` | 2,843,250.0 | 2,843,250.0 | 2,353,583.5 | 100,667,392 | 10/10 | Passed |
| `tune/n20/b4/win16/w1/p2` | 2,856,604.5 | 2,850,292.0 | 2,363,604.0 | 100,667,392 | 9/10 | Passed |
| `tune/n20/b4/win16/w1/p4` | 2,868,812.0 | 2,867,958.0 | 2,366,958.0 | 100,667,392 | 9/10 | Passed |
| `tune/n20/b4/win16/w2/p1` | 2,886,104.0 | 2,864,833.0 | 2,347,083.5 | 100,667,392 | 9/10 | Passed |
| `tune/n20/b4/win16/w2/p2` | 2,908,937.5 | 2,894,708.0 | 2,365,375.0 | 100,667,392 | 9/10 | Passed |
| `tune/n20/b4/win16/w2/p4` | 2,927,270.5 | 2,927,270.5 | 2,368,792.0 | 100,667,392 | 8/10 | Passed |
| `tune/n20/b4/win16/w4/p1` | 2,847,750.5 | 2,852,667.0 | 2,352,000.0 | 100,667,392 | 7/10 | Passed |
| `tune/n20/b4/win16/w4/p2` | 2,886,229.0 | 2,886,229.0 | 2,361,645.5 | 100,667,392 | 10/10 | Passed |
| `tune/n20/b4/win16/w4/p4` | 2,888,125.0 | 2,878,875.0 | 2,370,291.5 | 100,667,392 | 9/10 | Passed |
| `tune/n20/b4/win16/w8/p1` | 2,895,333.5 | 2,881,250.0 | 2,351,478.5 | 100,667,392 | 9/10 | Passed |
| `tune/n20/b4/win16/w8/p2` | 2,900,250.0 | 2,900,250.0 | 2,364,125.5 | 100,667,392 | 10/10 | Passed |
| `tune/n20/b4/win16/w8/p4` | 2,928,271.0 | 2,925,708.0 | 2,372,458.0 | 100,667,392 | 7/10 | Passed |
| `tune/n22/b4/kara/w1/p1` | 16,365,437.0 | 16,343,833.0 | 15,787,938.0 | 402,653,184 | 9/10 | Passed |
| `tune/n22/b4/kara/w1/p2` | 16,002,500.0 | 16,002,500.0 | 15,629,562.5 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w1/p4` | 14,604,458.0 | 14,604,458.0 | 14,023,374.5 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w2/p1` | 16,039,584.0 | 16,039,584.0 | 15,461,937.0 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w2/p2` | 16,220,687.5 | 16,220,687.5 | 15,523,770.5 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w2/p4` | 14,257,521.0 | 14,257,521.0 | 13,668,104.0 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w4/p1` | 13,799,771.0 | 13,799,771.0 | 13,210,708.5 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w4/p2` | 13,403,249.5 | 13,403,249.5 | 12,744,562.0 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w4/p4` | 15,073,312.5 | 15,073,312.5 | 14,495,562.0 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w8/p1` | 14,774,916.5 | 14,774,916.5 | 14,241,916.5 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w8/p2` | 14,846,479.5 | 14,846,479.5 | 14,359,625.5 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/kara/w8/p4` | 13,726,791.5 | 13,726,791.5 | 13,116,083.5 | 402,653,184 | 10/10 | Passed |
| `tune/n22/b4/win16/w1/p1` | 9,279,688.0 | 9,324,417.0 | 8,698,791.5 | 402,657,280 | 9/10 | Passed |
| `tune/n22/b4/win16/w1/p2` | 9,943,104.0 | 9,943,104.0 | 9,382,083.5 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w1/p4` | 9,206,666.5 | 9,206,666.5 | 8,822,042.5 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w2/p1` | 9,780,541.5 | 9,780,541.5 | 9,380,582.5 | 402,657,280 | 8/10 | Passed |
| `tune/n22/b4/win16/w2/p2` | 9,764,063.0 | 9,764,063.0 | 9,296,250.5 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w2/p4` | 9,959,249.5 | 9,959,249.5 | 9,450,250.0 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w4/p1` | 10,146,541.5 | 10,146,541.5 | 9,380,812.5 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w4/p2` | 9,155,416.5 | 9,155,416.5 | 8,468,145.5 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w4/p4` | 10,471,354.5 | 10,471,354.5 | 9,910,708.5 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w8/p1` | 9,369,875.0 | 9,369,875.0 | 8,597,333.0 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w8/p2` | 9,577,312.5 | 9,577,312.5 | 8,956,354.5 | 402,657,280 | 10/10 | Passed |
| `tune/n22/b4/win16/w8/p4` | 10,030,604.0 | 10,030,604.0 | 9,538,437.5 | 402,657,280 | 10/10 | Passed |

## MT07 · Scratch storage

Lead owns these 2 cases. Review assigned to Products. Requires MT06.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `eval/n20/b4/private/r0` | 8,954,937.5 | 8,954,937.5 | 6,269,896.0 | 117,440,640 | 10/10 | Passed |
| `eval/n20/b4/shared/r0` | 9,724,083.0 | 9,724,083.0 | 7,083,042.0 | 117,440,640 | 10/10 | Passed |

## MT08 · CPU finish

Reference + Lead owns these 14 cases. Review assigned to Products. Requires MT06.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `eval/n16/b1/borrowed/r12` | 715,666.5 | 713,416.0 | 310,125.0 | 1,900,560 | 9/10 | Passed |
| `eval/n16/b1/borrowed/r2` | 844,645.5 | 818,958.0 | 419,063.0 | 1,835,088 | 9/10 | Passed |
| `eval/n16/b1/borrowed/r4` | 761,562.5 | 761,417.0 | 403,937.5 | 1,835,280 | 9/10 | Passed |
| `eval/n16/b1/borrowed/r8` | 730,041.5 | 730,041.5 | 363,666.5 | 1,839,120 | 10/10 | Passed |
| `eval/n16/b16/borrowed/r12` | 3,209,042.0 | 3,209,042.0 | 2,327,458.0 | 29,425,920 | 10/10 | Passed |
| `eval/n16/b16/borrowed/r2` | 3,085,937.5 | 3,082,208.0 | 2,241,375.0 | 29,360,448 | 9/10 | Passed |
| `eval/n16/b16/borrowed/r4` | 3,441,979.0 | 3,441,979.0 | 2,635,750.0 | 29,360,640 | 10/10 | Passed |
| `eval/n16/b16/borrowed/r8` | 3,316,333.5 | 3,316,333.5 | 2,601,646.0 | 29,364,480 | 10/10 | Passed |
| `eval/n16/b4/borrowed/r12` | 1,752,520.5 | 1,752,520.5 | 1,117,708.5 | 7,405,632 | 10/10 | Passed |
| `eval/n16/b4/borrowed/r2` | 1,779,770.5 | 1,768,083.0 | 1,290,520.5 | 7,340,160 | 9/10 | Passed |
| `eval/n16/b4/borrowed/r4` | 1,774,791.5 | 1,761,666.0 | 1,261,250.0 | 7,340,352 | 9/10 | Passed |
| `eval/n16/b4/borrowed/r8` | 1,752,375.0 | 1,752,375.0 | 1,230,062.5 | 7,344,192 | 8/10 | Passed |
| `eval/n20/b4/borrowed/r4` | 8,598,979.5 | 8,598,979.5 | 5,859,062.5 | 117,440,832 | 10/10 | Passed |
| `eval/n20/b4/borrowed/r8` | 9,410,437.0 | 9,410,437.0 | 6,360,833.0 | 117,444,672 | 10/10 | Passed |

## MT09 · Ownership and layout

Products + Reference owns these 43 cases. Review assigned to Windows. Requires MT06.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `eval/n16/b1/compact/r0` | 847,646.0 | 847,646.0 | 432,750.0 | 1,310,736 | 10/10 | Passed |
| `eval/n16/b1/strided/r0` | 795,208.0 | 795,208.0 | 443,083.0 | 1,048,592 | 10/10 | Passed |
| `eval/n16/b16/compact/r0` | 3,319,604.0 | 3,319,604.0 | 2,525,521.0 | 20,971,776 | 10/10 | Passed |
| `eval/n16/b16/strided/r0` | 3,393,937.5 | 3,393,937.5 | 2,679,729.5 | 16,777,472 | 10/10 | Passed |
| `eval/n16/b2/compact/r0` | 1,074,354.5 | 1,074,354.5 | 651,145.5 | 2,621,472 | 10/10 | Passed |
| `eval/n16/b2/strided/r0` | 1,030,750.0 | 1,030,750.0 | 644,646.0 | 2,097,184 | 10/10 | Passed |
| `eval/n16/b4/compact/r0` | 1,778,208.5 | 1,771,917.0 | 1,298,937.5 | 5,242,944 | 9/10 | Passed |
| `eval/n16/b4/compact/r4` | 1,627,000.0 | 1,609,875.0 | 1,197,895.5 | 5,243,200 | 9/10 | Passed |
| `eval/n16/b4/compact/r8` | 1,572,063.0 | 1,572,063.0 | 1,110,770.5 | 5,247,040 | 10/10 | Passed |
| `eval/n16/b4/separate/r0` | 1,853,437.5 | 1,830,792.0 | 1,297,583.0 | 6,291,520 | 9/10 | Passed |
| `eval/n16/b4/separate/r4` | 1,778,812.5 | 1,775,000.0 | 1,255,083.5 | 6,291,776 | 9/10 | Passed |
| `eval/n16/b4/separate/r8` | 1,743,500.0 | 1,624,854.0 | 1,221,500.5 | 6,295,616 | 8/10 | Passed |
| `eval/n16/b4/strided/r0` | 1,754,708.5 | 1,754,708.5 | 1,299,896.0 | 4,194,368 | 10/10 | Passed |
| `eval/n16/b4/strided/r4` | 1,826,833.5 | 1,819,542.0 | 1,258,645.5 | 4,194,624 | 9/10 | Passed |
| `eval/n16/b4/strided/r8` | 1,669,000.0 | 1,575,792.0 | 1,204,188.0 | 4,198,464 | 9/10 | Passed |
| `eval/n16/b64/compact/r0` | 8,166,083.5 | 8,166,083.5 | 5,815,354.0 | 83,887,104 | 10/10 | Passed |
| `eval/n16/b64/strided/r0` | 8,966,083.5 | 8,966,083.5 | 6,955,562.5 | 67,109,888 | 10/10 | Passed |
| `eval/n20/b1/compact/r0` | 3,267,062.5 | 3,267,062.5 | 2,581,104.0 | 20,971,536 | 10/10 | Passed |
| `eval/n20/b1/strided/r0` | 3,351,916.5 | 3,326,250.0 | 2,627,999.5 | 16,777,232 | 9/10 | Passed |
| `eval/n20/b16/compact/r0` | 31,743,520.5 | 31,743,520.5 | 23,765,979.5 | 335,544,576 | 10/10 | Passed |
| `eval/n20/b16/strided/r0` | 36,370,979.0 | 36,363,125.0 | 28,092,750.5 | 268,435,712 | 9/10 | Passed |
| `eval/n20/b2/compact/r0` | 5,058,417.0 | 5,058,417.0 | 3,896,249.5 | 41,943,072 | 10/10 | Passed |
| `eval/n20/b2/strided/r0` | 5,536,208.0 | 5,536,208.0 | 4,115,437.0 | 33,554,464 | 10/10 | Passed |
| `eval/n20/b4/compact/r0` | 8,633,125.0 | 8,633,125.0 | 6,306,562.5 | 83,886,144 | 10/10 | Passed |
| `eval/n20/b4/strided/r0` | 9,871,083.5 | 9,871,083.5 | 7,535,417.5 | 67,108,928 | 10/10 | Passed |
| `eval/n22/b1/compact/r0` | 8,544,979.0 | 8,544,979.0 | 6,459,395.5 | 83,886,096 | 10/10 | Passed |
| `eval/n22/b1/strided/r0` | 9,269,333.5 | 9,269,333.5 | 7,000,437.0 | 67,108,880 | 10/10 | Passed |
| `eval/n22/b4/compact/r0` | 31,891,292.0 | 31,891,292.0 | 23,808,541.0 | 335,544,384 | 10/10 | Passed |
| `eval/n22/b4/strided/r0` | 37,913,687.5 | 37,913,687.5 | 29,136,375.0 | 268,435,520 | 10/10 | Passed |
| `eval/n24/b1/compact/r0` | 31,397,708.0 | 31,346,228.5 | 23,810,416.5 | 335,544,336 | 8/10 | Passed |
| `eval/n24/b1/strided/r0` | 38,124,020.5 | 38,093,333.0 | 30,067,875.0 | 268,435,472 | 9/10 | Passed |
| `fold/n16/b1/kara/owned` | 615,896.0 | 615,896.0 | 138,187.0 | 1,572,864 | 10/10 | Passed |
| `fold/n16/b16/kara/owned` | 4,251,791.5 | 4,251,791.5 | 1,833,063.0 | 25,165,824 | 10/10 | Passed |
| `fold/n16/b2/kara/owned` | 1,032,020.5 | 1,032,020.5 | 247,729.0 | 3,145,728 | 10/10 | Passed |
| `fold/n16/b4/kara/owned` | 1,450,646.5 | 1,428,959.0 | 478,896.0 | 6,291,456 | 9/10 | Passed |
| `fold/n16/b64/kara/owned` | 14,218,437.5 | 14,265,416.5 | 7,297,063.0 | 100,663,296 | 8/10 | Passed |
| `fold/n20/b1/kara/owned` | 4,031,604.5 | 4,021,167.0 | 1,834,374.5 | 25,165,824 | 9/10 | Passed |
| `fold/n20/b16/kara/owned` | 43,170,229.5 | 43,170,229.5 | 16,661,604.0 | 402,653,184 | 10/10 | Passed |
| `fold/n20/b2/kara/owned` | 7,508,562.0 | 7,505,541.0 | 3,654,541.5 | 50,331,648 | 9/10 | Passed |
| `fold/n20/b4/kara/owned` | 14,437,458.5 | 14,432,020.5 | 7,296,916.5 | 100,663,296 | 8/10 | Passed |
| `fold/n22/b1/kara/owned` | 14,383,291.5 | 14,383,291.5 | 7,164,916.5 | 100,663,296 | 10/10 | Passed |
| `fold/n22/b4/kara/owned` | 39,822,604.0 | 39,822,604.0 | 13,539,458.5 | 402,653,184 | 10/10 | Passed |
| `fold/n24/b1/kara/owned` | 41,063,167.0 | 41,063,167.0 | 15,845,542.0 | 402,653,184 | 10/10 | Passed |

## MT10 · First two folds

Reference owns these 2 cases. Review assigned to Products. Requires MT06.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `eval/n16/b4/early/r0` | 1,939,812.5 | 1,939,812.5 | 1,296,520.5 | 5,767,232 | 10/10 | Passed |
| `eval/n20/b4/early/r0` | 9,727,312.5 | 9,636,125.0 | 7,373,978.5 | 92,274,752 | 9/10 | Passed |

## MT11 · Last folds

Products owns these 8 cases. Review assigned to Reference. Requires MT06, MT08.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `eval/n16/b4/tail2/r0` | 1,741,979.5 | 1,741,979.5 | 1,274,479.0 | 7,340,096 | 10/10 | Passed |
| `eval/n16/b4/tail4/r0` | 1,647,645.5 | 1,647,645.5 | 1,011,999.5 | 7,340,096 | 10/10 | Passed |
| `eval/n16/b4/tail8/r0` | 1,597,646.0 | 1,597,646.0 | 1,020,541.5 | 7,340,096 | 10/10 | Passed |
| `eval/n16/b4/tail9/r0` | 1,784,145.5 | 1,781,125.0 | 1,280,416.0 | 7,340,096 | 9/10 | Passed |
| `eval/n20/b4/tail2/r0` | 9,486,041.5 | 9,486,041.5 | 6,959,062.5 | 117,440,576 | 10/10 | Passed |
| `eval/n20/b4/tail4/r0` | 9,540,417.0 | 9,540,417.0 | 6,611,562.5 | 117,440,576 | 10/10 | Passed |
| `eval/n20/b4/tail8/r0` | 9,676,333.5 | 9,676,333.5 | 6,603,812.5 | 117,440,576 | 10/10 | Passed |
| `eval/n20/b4/tail9/r0` | 9,636,354.5 | 9,636,354.5 | 6,831,313.0 | 117,440,576 | 10/10 | Passed |

## MT12 · Equality

Products owns these 6 cases. Review assigned to Windows. Requires MT03.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `equality/n16/cpu` | 530,271.0 | 530,271.0 | — | 1,048,832 | 10/10 | Passed |
| `equality/n16/gpu` | 674,417.0 | 674,417.0 | 184,708.5 | 2,097,408 | 10/10 | Passed |
| `equality/n16/one_product` | 337,083.5 | 337,083.5 | — | 1,048,832 | 10/10 | Passed |
| `equality/n20/cpu` | 5,434,604.0 | 5,434,604.0 | — | 16,777,536 | 10/10 | Passed |
| `equality/n20/gpu` | 6,673,562.5 | 6,673,562.5 | 3,489,666.5 | 33,554,752 | 10/10 | Passed |
| `equality/n20/one_product` | 3,415,729.5 | 3,415,729.5 | — | 16,777,536 | 10/10 | Passed |

## MT13 · Basis change

Windows owns these 48 cases. Review assigned to Reference. Requires MT01.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `convert/b128-q128/public/cpu` | 422,541.0 | 422,541.0 | — | 2,097,152 | 10/10 | Passed |
| `convert/b128-q128/public/cpu_prealloc` | 414,396.0 | 414,396.0 | — | 2,097,152 | 10/10 | Passed |
| `convert/b128-q128/public/fresh` | 946,687.5 | 946,687.5 | 409,958.0 | 4,259,840 | 10/10 | Passed |
| `convert/b128-q128/public/gpu` | 1,012,500.0 | 1,012,500.0 | 537,188.5 | 4,259,840 | 10/10 | Passed |
| `convert/b128-q128/public/map` | 19,062.5 | 19,062.5 | — | 67,584 | 10/10 | Passed |
| `convert/b128-q128/public/prepare` | 45,062.5 | 45,062.5 | — | 131,072 | 10/10 | Passed |
| `convert/b128-q128/scan/cpu` | 1,855,166.5 | 1,855,166.5 | — | 2,097,152 | 10/10 | Passed |
| `convert/b128-q128/scan/cpu_prealloc` | 1,847,687.0 | 1,847,687.0 | — | 2,097,152 | 10/10 | Passed |
| `convert/b128-q128/scan/fresh` | 1,237,125.5 | 1,237,125.5 | 749,896.0 | 4,196,352 | 10/10 | Passed |
| `convert/b128-q128/scan/gpu` | 1,148,645.5 | 1,081,083.0 | 661,042.0 | 4,196,352 | 9/10 | Passed |
| `convert/b128-q128/scan/map` | 7,688.0 | 7,688.0 | — | 2,048 | 10/10 | Passed |
| `convert/b128-q128/scan/prepare` | 15,271.0 | 15,271.0 | — | 4,096 | 10/10 | Passed |
| `convert/b64-t64/public/cpu` | 108,042.0 | 108,042.0 | — | 1,048,576 | 10/10 | Passed |
| `convert/b64-t64/public/cpu_prealloc` | 102,271.0 | 102,271.0 | — | 1,048,576 | 10/10 | Passed |
| `convert/b64-t64/public/fresh` | 482,375.0 | 482,375.0 | 60,895.5 | 2,113,536 | 10/10 | Passed |
| `convert/b64-t64/public/gpu` | 461,604.5 | 461,604.5 | 62,688.0 | 2,113,536 | 10/10 | Passed |
| `convert/b64-t64/public/map` | 6,708.5 | 6,542.0 | — | 16,896 | 9/10 | Passed |
| `convert/b64-t64/public/prepare` | 22,333.0 | 22,333.0 | — | 32,768 | 8/10 | Passed |
| `convert/b64-t64/scan/cpu` | 671,604.0 | 671,583.0 | — | 1,048,576 | 9/10 | Passed |
| `convert/b64-t64/scan/cpu_prealloc` | 662,729.0 | 665,541.5 | — | 1,048,576 | 8/10 | Passed |
| `convert/b64-t64/scan/fresh` | 739,583.5 | 739,125.0 | 329,541.0 | 2,097,664 | 9/10 | Passed |
| `convert/b64-t64/scan/gpu` | 677,312.5 | 674,750.0 | 329,312.5 | 2,097,664 | 9/10 | Passed |
| `convert/b64-t64/scan/map` | 1,708.0 | 1,708.0 | — | 512 | 9/10 | Passed |
| `convert/b64-t64/scan/prepare` | 7,542.0 | 7,542.0 | — | 1,024 | 10/10 | Passed |
| `convert/q128-b128/public/cpu` | 429,250.0 | 429,250.0 | — | 2,097,152 | 10/10 | Passed |
| `convert/q128-b128/public/cpu_prealloc` | 423,916.5 | 423,916.5 | — | 2,097,152 | 10/10 | Passed |
| `convert/q128-b128/public/fresh` | 1,101,062.5 | 1,101,062.5 | 537,708.5 | 4,259,840 | 10/10 | Passed |
| `convert/q128-b128/public/gpu` | 1,058,187.5 | 1,058,187.5 | 539,375.0 | 4,259,840 | 10/10 | Passed |
| `convert/q128-b128/public/map` | 19,854.5 | 19,854.5 | — | 67,584 | 10/10 | Passed |
| `convert/q128-b128/public/prepare` | 45,000.0 | 45,000.0 | — | 131,072 | 10/10 | Passed |
| `convert/q128-b128/scan/cpu` | 1,864,291.5 | 1,864,291.5 | — | 2,097,152 | 8/10 | Passed |
| `convert/q128-b128/scan/cpu_prealloc` | 1,848,000.0 | 1,848,000.0 | — | 2,097,152 | 10/10 | Passed |
| `convert/q128-b128/scan/fresh` | 1,298,979.0 | 1,298,979.0 | 751,584.0 | 4,196,352 | 10/10 | Passed |
| `convert/q128-b128/scan/gpu` | 1,274,437.5 | 1,273,167.0 | 753,791.5 | 4,196,352 | 9/10 | Passed |
| `convert/q128-b128/scan/map` | 8,104.0 | 8,104.0 | — | 2,048 | 10/10 | Passed |
| `convert/q128-b128/scan/prepare` | 14,687.5 | 14,687.5 | — | 4,096 | 10/10 | Passed |
| `convert/t64-b64/public/cpu` | 108,104.5 | 108,104.5 | — | 1,048,576 | 10/10 | Passed |
| `convert/t64-b64/public/cpu_prealloc` | 102,166.5 | 102,166.5 | — | 1,048,576 | 10/10 | Passed |
| `convert/t64-b64/public/fresh` | 471,916.5 | 470,708.0 | 60,958.5 | 2,113,536 | 9/10 | Passed |
| `convert/t64-b64/public/gpu` | 465,916.5 | 465,916.5 | 62,500.0 | 2,113,536 | 10/10 | Passed |
| `convert/t64-b64/public/map` | 6,729.0 | 6,729.0 | — | 16,896 | 10/10 | Passed |
| `convert/t64-b64/public/prepare` | 23,583.5 | 23,459.0 | — | 32,768 | 9/10 | Passed |
| `convert/t64-b64/scan/cpu` | 672,729.5 | 672,729.5 | — | 1,048,576 | 10/10 | Passed |
| `convert/t64-b64/scan/cpu_prealloc` | 663,750.0 | 663,791.0 | — | 1,048,576 | 9/10 | Passed |
| `convert/t64-b64/scan/fresh` | 694,646.0 | 683,020.5 | 329,375.5 | 2,097,664 | 8/10 | Passed |
| `convert/t64-b64/scan/gpu` | 677,396.0 | 675,792.0 | 329,146.0 | 2,097,664 | 9/10 | Passed |
| `convert/t64-b64/scan/map` | 1,646.0 | 1,646.0 | — | 512 | 10/10 | Passed |
| `convert/t64-b64/scan/prepare` | 6,666.5 | 6,604.0 | — | 1,024 | 8/10 | Passed |

## MT14 · Scale and decisions

Lead owns these 78 cases. Review assigned to Independent audit. Requires MT05–13.

| Matrix ID | Raw ns | Filtered ns | GPU ns | Peak bytes | Kept / total | Check |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `eval/n16/b1/combined/r0` | 756,208.0 | 756,208.0 | 434,250.0 | 1,441,808 | 10/10 | Passed |
| `eval/n16/b16/allocated/r0` | 4,947,458.0 | 4,947,458.0 | 2,751,375.0 | 29,360,384 | 10/10 | Passed |
| `eval/n16/b16/borrowed/r0` | 3,272,208.5 | 3,272,208.5 | 2,634,646.0 | 29,360,384 | 10/10 | Passed |
| `eval/n16/b16/combined/r0` | 3,277,000.0 | 3,277,000.0 | 2,545,687.5 | 23,068,928 | 10/10 | Passed |
| `eval/n16/b16/cpu/r0` | 2,127,791.5 | 2,127,791.5 | — | 8,913,152 | 10/10 | Passed |
| `eval/n16/b16/resident/r0` | 2,576,333.5 | 2,576,333.5 | 2,327,708.0 | 29,360,384 | 10/10 | Passed |
| `eval/n16/b2/combined/r0` | 1,069,083.5 | 1,069,083.5 | 697,375.0 | 2,883,616 | 10/10 | Passed |
| `eval/n16/b4/combined/r0` | 1,708,104.5 | 1,711,542.0 | 1,281,562.5 | 5,767,232 | 9/10 | Passed |
| `eval/n16/b64/allocated/r0` | 14,496,667.0 | 14,496,667.0 | 6,638,666.5 | 117,441,536 | 10/10 | Passed |
| `eval/n16/b64/borrowed/r0` | 8,873,499.5 | 8,564,583.0 | 6,425,603.5 | 117,441,536 | 9/10 | Passed |
| `eval/n16/b64/combined/r0` | 8,588,125.0 | 8,559,500.0 | 6,574,187.5 | 92,275,712 | 9/10 | Passed |
| `eval/n16/b64/cpu/r0` | 7,076,833.0 | 7,076,833.0 | — | 34,079,744 | 10/10 | Passed |
| `eval/n16/b64/resident/r0` | 6,135,250.0 | 6,135,250.0 | 5,833,854.5 | 117,441,536 | 10/10 | Passed |
| `eval/n20/b1/combined/r0` | 3,427,520.5 | 3,427,520.5 | 2,674,833.5 | 23,068,688 | 10/10 | Passed |
| `eval/n20/b16/allocated/r0` | 57,333,438.0 | 57,333,438.0 | 23,763,375.0 | 469,762,304 | 10/10 | Passed |
| `eval/n20/b16/borrowed/r0` | 32,002,687.5 | 32,002,687.5 | 23,852,104.0 | 469,762,304 | 10/10 | Passed |
| `eval/n20/b16/combined/r0` | 32,094,063.0 | 32,094,063.0 | 23,805,125.5 | 369,099,008 | 10/10 | Passed |
| `eval/n20/b16/cpu/r0` | 27,012,042.0 | 27,011,875.0 | — | 142,606,592 | 9/10 | Passed |
| `eval/n20/b16/resident/r0` | 24,189,417.0 | 24,189,417.0 | 23,857,562.5 | 469,762,304 | 10/10 | Passed |
| `eval/n20/b2/combined/r0` | 4,874,729.5 | 4,874,729.5 | 3,550,916.5 | 46,137,376 | 10/10 | Passed |
| `eval/n20/b4/combined/r0` | 8,571,875.0 | 8,571,875.0 | 5,865,250.0 | 92,274,752 | 10/10 | Passed |
| `eval/n22/b1/allocated/r0` | 14,621,104.0 | 14,621,104.0 | 5,957,187.5 | 117,440,528 | 10/10 | Passed |
| `eval/n22/b1/borrowed/r0` | 8,608,583.0 | 8,608,583.0 | 5,868,666.5 | 117,440,528 | 10/10 | Passed |
| `eval/n22/b1/combined/r0` | 8,392,896.0 | 8,209,125.0 | 6,096,333.0 | 92,274,704 | 9/10 | Passed |
| `eval/n22/b1/cpu/r0` | 6,979,062.5 | 6,979,062.5 | — | 67,108,880 | 10/10 | Passed |
| `eval/n22/b1/resident/r0` | 6,165,729.0 | 6,165,729.0 | 5,862,603.5 | 117,440,528 | 10/10 | Passed |
| `eval/n22/b4/allocated/r0` | 55,369,750.0 | 55,369,750.0 | 23,872,042.0 | 469,762,112 | 10/10 | Passed |
| `eval/n22/b4/borrowed/r0` | 32,087,250.0 | 32,054,833.0 | 23,901,729.5 | 469,762,112 | 9/10 | Passed |
| `eval/n22/b4/combined/r0` | 31,688,771.0 | 31,667,417.0 | 23,791,187.5 | 369,098,816 | 9/10 | Passed |
| `eval/n22/b4/cpu/r0` | 27,021,479.0 | 27,020,833.0 | — | 167,772,224 | 9/10 | Passed |
| `eval/n22/b4/resident/r0` | 24,253,521.0 | 24,253,521.0 | 23,873,813.0 | 469,762,112 | 10/10 | Passed |
| `eval/n24/b1/allocated/r0` | 57,465,250.0 | 57,465,250.0 | 23,863,708.5 | 469,762,064 | 10/10 | Passed |
| `eval/n24/b1/borrowed/r0` | 31,548,667.0 | 31,355,979.5 | 23,860,750.0 | 469,762,064 | 8/10 | Passed |
| `eval/n24/b1/combined/r0` | 31,862,333.5 | 31,862,333.5 | 23,864,041.5 | 369,098,768 | 10/10 | Passed |
| `eval/n24/b1/cpu/r0` | 28,317,479.5 | 28,317,479.5 | — | 268,435,472 | 10/10 | Passed |
| `eval/n24/b1/resident/r0` | 24,236,396.0 | 24,236,396.0 | 23,879,666.5 | 469,762,064 | 10/10 | Passed |
| `fold/n16/b16/cpu` | 747,354.5 | 747,354.5 | — | 16,777,216 | 10/10 | Passed |
| `fold/n16/b16/kara/fresh` | 5,676,374.5 | 5,200,916.0 | 1,858,208.0 | 33,554,432 | 9/10 | Passed |
| `fold/n16/b16/kara/resident` | 2,426,562.5 | 2,426,562.5 | 1,856,917.0 | 25,165,824 | 10/10 | Passed |
| `fold/n16/b16/kara/reuse` | 4,746,479.0 | 4,746,479.0 | 1,857,812.5 | 33,554,432 | 10/10 | Passed |
| `fold/n16/b16/win16/fresh` | 4,393,583.0 | 4,393,583.0 | 905,208.5 | 33,558,528 | 10/10 | Passed |
| `fold/n16/b16/win16/resident` | 724,750.0 | 592,125.0 | 438,604.0 | 25,169,920 | 9/10 | Passed |
| `fold/n16/b16/win16/reuse` | 2,281,145.5 | 2,281,145.5 | 471,333.5 | 33,558,528 | 10/10 | Passed |
| `fold/n16/b64/cpu` | 1,754,250.0 | 1,738,875.0 | — | 67,108,864 | 9/10 | Passed |
| `fold/n16/b64/kara/fresh` | 20,578,854.0 | 20,578,854.0 | 6,948,374.5 | 134,217,728 | 10/10 | Passed |
| `fold/n16/b64/kara/resident` | 7,900,771.0 | 7,895,458.0 | 7,388,271.0 | 100,663,296 | 9/10 | Passed |
| `fold/n16/b64/kara/reuse` | 13,595,021.0 | 13,595,021.0 | 6,796,875.0 | 134,217,728 | 10/10 | Passed |
| `fold/n16/b64/win16/fresh` | 14,953,333.5 | 14,953,333.5 | 2,344,062.5 | 134,221,824 | 10/10 | Passed |
| `fold/n16/b64/win16/resident` | 2,765,479.5 | 2,765,479.5 | 2,110,146.0 | 100,667,392 | 10/10 | Passed |
| `fold/n16/b64/win16/reuse` | 8,794,854.5 | 8,788,209.0 | 2,352,708.0 | 134,221,824 | 9/10 | Passed |
| `fold/n20/b16/cpu` | 6,879,749.5 | 6,866,749.5 | — | 268,435,456 | 8/10 | Passed |
| `fold/n20/b16/kara/fresh` | 69,053,937.0 | 69,053,937.0 | 17,324,480.0 | 536,870,912 | 10/10 | Passed |
| `fold/n20/b16/kara/resident` | 13,925,395.5 | 13,925,395.5 | 13,323,812.5 | 402,653,184 | 10/10 | Passed |
| `fold/n20/b16/kara/reuse` | 42,976,375.0 | 42,976,375.0 | 16,174,396.0 | 536,870,912 | 10/10 | Passed |
| `fold/n20/b16/win16/fresh` | 61,560,500.0 | 61,560,500.0 | 9,108,750.0 | 536,875,008 | 10/10 | Passed |
| `fold/n20/b16/win16/resident` | 10,584,083.5 | 10,584,083.5 | 10,075,875.0 | 402,657,280 | 10/10 | Passed |
| `fold/n20/b16/win16/reuse` | 34,674,021.0 | 34,674,021.0 | 9,383,187.5 | 536,875,008 | 10/10 | Passed |
| `fold/n22/b1/cpu` | 1,774,791.5 | 1,774,791.5 | — | 67,108,864 | 10/10 | Passed |
| `fold/n22/b1/kara/fresh` | 18,925,541.5 | 18,925,541.5 | 5,359,312.5 | 134,217,728 | 10/10 | Passed |
| `fold/n22/b1/kara/resident` | 6,189,479.0 | 6,189,479.0 | 5,700,021.0 | 100,663,296 | 10/10 | Passed |
| `fold/n22/b1/kara/reuse` | 14,580,771.0 | 14,580,771.0 | 7,389,083.5 | 134,217,728 | 10/10 | Passed |
| `fold/n22/b1/win16/fresh` | 15,649,979.5 | 15,631,834.0 | 2,337,895.5 | 134,221,824 | 9/10 | Passed |
| `fold/n22/b1/win16/resident` | 2,267,813.0 | 2,267,813.0 | 1,799,124.5 | 100,667,392 | 10/10 | Passed |
| `fold/n22/b1/win16/reuse` | 9,103,062.5 | 9,103,062.5 | 2,351,250.0 | 134,221,824 | 10/10 | Passed |
| `fold/n22/b4/cpu` | 6,559,167.0 | 6,559,167.0 | — | 268,435,456 | 10/10 | Passed |
| `fold/n22/b4/kara/fresh` | 73,878,312.0 | 72,461,520.5 | 16,835,083.0 | 536,870,912 | 8/10 | Passed |
| `fold/n22/b4/kara/resident` | 14,948,208.0 | 14,948,208.0 | 14,280,355.0 | 402,653,184 | 10/10 | Passed |
| `fold/n22/b4/kara/reuse` | 42,688,000.0 | 42,688,000.0 | 16,051,375.0 | 536,870,912 | 10/10 | Passed |
| `fold/n22/b4/win16/fresh` | 64,017,458.5 | 64,017,458.5 | 9,403,562.5 | 536,875,008 | 10/10 | Passed |
| `fold/n22/b4/win16/resident` | 9,635,916.5 | 9,635,916.5 | 9,196,250.5 | 402,657,280 | 10/10 | Passed |
| `fold/n22/b4/win16/reuse` | 37,103,583.5 | 37,024,958.0 | 9,693,062.5 | 536,875,008 | 9/10 | Passed |
| `fold/n24/b1/cpu` | 6,773,458.5 | 6,773,458.5 | — | 268,435,456 | 10/10 | Passed |
| `fold/n24/b1/kara/fresh` | 69,657,854.0 | 69,657,854.0 | 17,255,084.0 | 536,870,912 | 10/10 | Passed |
| `fold/n24/b1/kara/resident` | 14,569,854.0 | 14,569,854.0 | 13,902,958.0 | 402,653,184 | 10/10 | Passed |
| `fold/n24/b1/kara/reuse` | 41,080,083.5 | 41,080,083.5 | 14,983,312.5 | 536,870,912 | 10/10 | Passed |
| `fold/n24/b1/win16/fresh` | 63,727,666.0 | 63,727,666.0 | 9,376,479.0 | 536,875,008 | 10/10 | Passed |
| `fold/n24/b1/win16/resident` | 9,920,417.0 | 9,920,417.0 | 9,369,228.5 | 402,657,280 | 10/10 | Passed |
| `fold/n24/b1/win16/reuse` | 34,101,167.0 | 34,101,167.0 | 9,111,104.0 | 536,875,008 | 10/10 | Passed |
