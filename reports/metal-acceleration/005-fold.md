# 005 · Mixed folds and launch geometry

MT04–06 · Apple M1 · [Reproduction](README.md) · [Run records](runs/) · [Experiment tracker](experiments.md)

Measured implementation [`f388ba02a54095d8d9f9c54ac50939a62b755096`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096).

One mixed fold binds the low coordinate of each Binary64 table at the same Quadratic128 challenge. For adjacent inputs a and b, both output coordinates use d = a XOR b. The kernel multiplies each challenge coordinate by d and XORs a into the constant term. This gives one 16-byte result per 16-byte pair, in table-major order.

Filtered wall times are medians after applying outer Tukey fences to the pooled trials, excluding warm-ups. Each interval includes the caller’s wait and ends before correctness checks and result destruction. GPU times are medians of available command-buffer intervals. Speedups divide the filtered baseline by the filtered candidate. Values below 1× indicate regressions. A dash means no comparable measurement. The GPU payload rate divides bytes logically read and written by GPU nanoseconds, in decimal GB/s. Cache effects, map loads, register spills and CPU copies are outside that numerator.

The reference kernels and Karatsuba use fixed arithmetic access patterns. The scan reads all entries in a fixed order. The indexed windows and SIMD shuffle are public-input experiments only. A public challenge alone does not make d public. None of these timings establishes constant-time execution.

## Initial sweep

42 of 42 initial fresh GPU cases have timings. Of 42 matched CPU comparisons, 42 fresh calls took longer than the CPU. The initial seven kernels are ref32, kara and all five window sizes. The fastest observations below also consider the ref64, scan and shuffle controls where measured. Selecting the smallest median in a sweep can favor noise, especially for close results.

| n | Tables | CPU µs | Fastest fixed | Fresh µs | CPU / fixed | Fastest public | Fresh µs | CPU / public |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 1 | 62.459 | kara | 759.500 | 0.082× | win1 | 608.333 | 0.103× |
| 16 | 2 | 154.792 | kara | 1403.958 | 0.110× | win4 | 1124.833 | 0.138× |
| 16 | 4 | 186.375 | kara | 1894.229 | 0.098× | win2 | 1571.417 | 0.119× |
| 20 | 1 | 480.938 | kara | 5187.291 | 0.093× | win8 | 4157.834 | 0.116× |
| 20 | 2 | 848.812 | kara | 10557.709 | 0.080× | win16 | 7888.125 | 0.108× |
| 20 | 4 | 1694.979 | kara | 20095.771 | 0.084× | win16 | 15170.354 | 0.112× |

The fastest fixed-access candidate beat the CPU on 0 of 6 measured shapes. The largest CPU-to-GPU ratio was 0.1103× for kara at n16/b2. This comparison applies only to the sampled calls.

The fastest public-input candidate beat the CPU on 0 of 6 measured shapes. The largest CPU-to-GPU ratio was 0.1376× for win4 at n16/b2. This comparison applies only to the sampled calls.

## Complete calls, preparation reuse and packed inputs

The CPU control calls the Rust mixed fold on each table. Fresh calls clear the buffer pool, pack the Rust source, prepare the challenge, dispatch and return ordinary Rust tables. Reuse also packs and materializes but starts with a prepared challenge and a warm pool. Their ratio includes both sources of reuse. The resident path starts with a packed input and prepared challenge, and ends with a completed Metal batch. Its separate readback and correctness check are outside the timer. Each measured case below uses the same n and batch size as its control. Peak MiB reports the fresh path's payload estimate. The logical GPU traffic of one pass is 16 × tables × 2ⁿ bytes.

| n | Tables | Kernel | CPU µs | Fresh µs | CPU / fresh | Reuse µs | Fresh / reuse | Resident µs | Fresh GPU µs | GB/s | Peak MiB |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 1 | ref32 | 62.459 | 991.146 | 0.063× | 804.313 | 1.232× | 575.750 | 272.166 | 3.85 | 2.000 |
| 16 | 1 | ref64 | 62.459 | 1006.646 | 0.062× | 874.521 | 1.151× | 692.916 | 373.437 | 2.81 | 2.000 |
| 16 | 1 | kara | 62.459 | 759.500 | 0.082× | 520.417 | 1.459× | 413.979 | 127.062 | 8.25 | 2.000 |
| 16 | 1 | win1 | 62.459 | 608.333 | 0.103× | 546.708 | 1.113× | 381.458 | 91.563 | 11.45 | 2.000 |
| 16 | 1 | win2 | 62.459 | 969.208 | 0.064× | 592.250 | 1.636× | 390.791 | 68.291 | 15.35 | 2.000 |
| 16 | 1 | win4 | 62.459 | 760.062 | 0.082× | 551.396 | 1.378× | 358.708 | 53.188 | 19.71 | 2.001 |
| 16 | 1 | win8 | 62.459 | 795.312 | 0.079× | 574.125 | 1.385× | 365.688 | 52.188 | 20.09 | 2.002 |
| 16 | 1 | win16 | 62.459 | 700.875 | 0.089× | 533.458 | 1.314× | 374.459 | 47.708 | 21.98 | 2.004 |
| 16 | 1 | scan | 62.459 | 1172.583 | 0.053× | 1026.667 | 1.142× | 819.833 | 499.500 | 2.10 | 2.000 |
| 16 | 1 | shuffle | 62.459 | 944.000 | 0.066× | 716.708 | 1.317× | 547.896 | 241.354 | 4.34 | 2.000 |
| 16 | 2 | ref32 | 154.792 | 1875.479 | 0.083× | 1127.666 | 1.663× | 857.771 | 534.042 | 3.93 | 4.000 |
| 16 | 2 | ref64 | 154.792 | 1824.250 | 0.085× | 1507.896 | 1.210× | 1050.375 | 727.605 | 2.88 | 4.000 |
| 16 | 2 | kara | 154.792 | 1403.958 | 0.110× | 915.334 | 1.534× | 554.167 | 244.292 | 8.58 | 4.000 |
| 16 | 2 | win1 | 154.792 | 1319.854 | 0.117× | 819.958 | 1.610× | 470.166 | 171.145 | 12.25 | 4.000 |
| 16 | 2 | win2 | 154.792 | 1227.083 | 0.126× | 839.688 | 1.461× | 446.667 | 119.312 | 17.58 | 4.000 |
| 16 | 2 | win4 | 154.792 | 1124.833 | 0.138× | 811.980 | 1.385× | 411.667 | 91.666 | 22.88 | 4.001 |
| 16 | 2 | win8 | 154.792 | 1134.271 | 0.136× | 782.958 | 1.449× | 393.062 | 93.751 | 22.37 | 4.002 |
| 16 | 2 | win16 | 154.792 | 1161.666 | 0.133× | 807.541 | 1.439× | 382.500 | 86.312 | 24.30 | 4.004 |
| 16 | 2 | scan | 154.792 | 2152.209 | 0.072× | 1831.312 | 1.175× | 1288.458 | 974.396 | 2.15 | 4.000 |
| 16 | 2 | shuffle | 154.792 | 1366.626 | 0.113× | 1117.729 | 1.223× | 757.437 | 465.791 | 4.50 | 4.000 |
| 16 | 4 | ref32 | 186.375 | 2579.334 | 0.072× | 2301.896 | 1.121× | 1366.397 | 1045.646 | 4.01 | 8.000 |
| 16 | 4 | ref64 | 186.375 | 3402.104 | 0.055× | 2716.125 | 1.253× | 1754.062 | 1433.021 | 2.93 | 8.000 |
| 16 | 4 | kara | 186.375 | 1894.229 | 0.098× | 1476.750 | 1.283× | 760.855 | 474.250 | 8.84 | 8.000 |
| 16 | 4 | win1 | 186.375 | 1803.708 | 0.103× | 1421.646 | 1.269× | 656.875 | 331.812 | 12.64 | 8.000 |
| 16 | 4 | win2 | 186.375 | 1571.417 | 0.119× | 1074.688 | 1.462× | 566.250 | 228.500 | 18.36 | 8.000 |
| 16 | 4 | win4 | 186.375 | 1640.500 | 0.114× | 885.333 | 1.853× | 478.917 | 171.812 | 24.41 | 8.001 |
| 16 | 4 | win8 | 186.375 | 1906.500 | 0.098× | 1059.479 | 1.799× | 501.583 | 175.625 | 23.88 | 8.002 |
| 16 | 4 | win16 | 186.375 | 1594.229 | 0.117× | 1423.000 | 1.120× | 402.292 | 159.042 | 26.37 | 8.004 |
| 16 | 4 | scan | 186.375 | 3871.916 | 0.048× | 3044.917 | 1.272× | 2307.875 | 1926.333 | 2.18 | 8.000 |
| 16 | 4 | shuffle | 186.375 | 2370.500 | 0.079× | 1995.500 | 1.188× | 1257.667 | 917.333 | 4.57 | 8.000 |
| 20 | 1 | ref32 | 480.938 | 7880.729 | 0.061× | 6847.708 | 1.151× | 4592.562 | 4102.125 | 4.09 | 32.000 |
| 20 | 1 | ref64 | 480.938 | 8293.833 | 0.058× | 7561.917 | 1.097× | 6050.542 | 4576.688 | 3.67 | 32.000 |
| 20 | 1 | kara | 480.938 | 5187.291 | 0.093× | 3764.000 | 1.378× | 2182.729 | 1629.375 | 10.30 | 32.000 |
| 20 | 1 | win1 | 480.938 | 5013.583 | 0.096× | 3352.354 | 1.496× | 1570.021 | 1271.834 | 13.19 | 32.000 |
| 20 | 1 | win2 | 480.938 | 4471.646 | 0.108× | 2699.083 | 1.657× | 1157.521 | 867.958 | 19.33 | 32.000 |
| 20 | 1 | win4 | 480.938 | 4230.145 | 0.114× | 2734.479 | 1.547× | 946.042 | 627.312 | 26.74 | 32.001 |
| 20 | 1 | win8 | 480.938 | 4157.834 | 0.116× | 2571.854 | 1.617× | 939.292 | 651.667 | 25.75 | 32.002 |
| 20 | 1 | win16 | 480.938 | 4223.020 | 0.114× | 2506.041 | 1.685× | 900.833 | 595.062 | 28.19 | 32.004 |
| 20 | 1 | scan | 480.938 | 8249.729 | 0.058× | 7916.355 | 1.042× | 5654.375 | 4510.792 | 3.72 | 32.000 |
| 20 | 1 | shuffle | 480.938 | 8091.833 | 0.059× | 5726.354 | 1.413× | 4163.875 | 3618.729 | 4.64 | 32.000 |
| 20 | 2 | ref32 | 848.812 | 13753.375 | 0.062× | 10355.854 | 1.328× | 8497.312 | 6816.438 | 4.92 | 64.000 |
| 20 | 2 | ref64 | 848.812 | 13949.896 | 0.061× | 11042.334 | 1.263× | 7843.020 | 6597.812 | 5.09 | 64.000 |
| 20 | 2 | kara | 848.812 | 10557.709 | 0.080× | 7489.625 | 1.410× | 4197.042 | 3702.000 | 9.06 | 64.000 |
| 20 | 2 | win1 | 848.812 | 9414.125 | 0.090× | 6268.875 | 1.502× | 2963.771 | 2523.354 | 13.30 | 64.000 |
| 20 | 2 | win2 | 848.812 | 8479.834 | 0.100× | 5421.958 | 1.564× | 2250.583 | 1724.500 | 19.46 | 64.000 |
| 20 | 2 | win4 | 848.812 | 8011.812 | 0.106× | 4921.167 | 1.628× | 1723.812 | 1249.604 | 26.85 | 64.001 |
| 20 | 2 | win8 | 848.812 | 8122.271 | 0.105× | 4902.146 | 1.657× | 1738.188 | 1282.874 | 26.16 | 64.002 |
| 20 | 2 | win16 | 848.812 | 7888.125 | 0.108× | 4805.416 | 1.642× | 1624.417 | 1180.604 | 28.42 | 64.004 |
| 20 | 2 | scan | 848.812 | 13783.375 | 0.062× | 10593.375 | 1.301× | 7394.458 | 7165.459 | 4.68 | 64.000 |
| 20 | 2 | shuffle | 848.812 | 14193.000 | 0.060× | 11223.604 | 1.265× | 5693.688 | 7220.917 | 4.65 | 64.000 |
| 20 | 4 | ref32 | 1694.979 | 22837.666 | 0.074× | 14951.271 | 1.527× | 8008.667 | 9175.500 | 7.31 | 128.000 |
| 20 | 4 | ref64 | 1694.979 | 23008.875 | 0.074× | 15757.188 | 1.460× | 8056.583 | 9355.896 | 7.17 | 128.000 |
| 20 | 4 | kara | 1694.979 | 20095.771 | 0.084× | 13918.291 | 1.444× | 6274.167 | 6488.146 | 10.34 | 128.000 |
| 20 | 4 | win1 | 1694.979 | 18327.334 | 0.092× | 12246.021 | 1.497× | 5527.438 | 5028.229 | 13.35 | 128.000 |
| 20 | 4 | win2 | 1694.979 | 16746.729 | 0.101× | 10477.792 | 1.598× | 3921.021 | 3421.209 | 19.62 | 128.000 |
| 20 | 4 | win4 | 1694.979 | 15416.251 | 0.110× | 10202.709 | 1.511× | 2960.771 | 2473.583 | 27.13 | 128.001 |
| 20 | 4 | win8 | 1694.979 | 15420.042 | 0.110× | 9306.291 | 1.657× | 3018.875 | 2547.521 | 26.34 | 128.002 |
| 20 | 4 | win16 | 1694.979 | 15170.354 | 0.112× | 9271.646 | 1.636× | 2856.750 | 2344.938 | 28.62 | 128.004 |
| 20 | 4 | scan | 1694.979 | 23386.417 | 0.072× | 17311.021 | 1.351× | 10068.249 | 9646.708 | 6.96 | 128.000 |
| 20 | 4 | shuffle | 1694.979 | 23034.938 | 0.074× | 16263.874 | 1.416× | 8458.521 | 9763.250 | 6.87 | 128.000 |

Across the indexed windows, reuse reduced elapsed time in 30 of 30 comparisons. Fresh-to-reuse ratios ranged from 1.1127× (win1 at n16/b1) to 1.8530× (win4 at n16/b4). Changes near 1× require the individual runs to assess repeatability.

## Isolated packing and materialization

The allocation case drops cached buffers before copying the Rust tables. Reuse starts with an available shared allocation. Both include zeroing and packing. The read case copies a completed, in-place folded batch into newly allocated Rust tables. These measurements time separate calls and need not add up to a complete fold. GB/s here counts S useful bytes per copy. The harness keeps the original Rust fixture live and excludes oracle storage from these peak estimates.

| n | Tables | Pack alloc µs | Pack reuse µs | Pack speedup | Reuse GB/s | Read µs | Read GB/s | Pack MiB | Read MiB |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 1 | 129.938 | 24.438 | 5.317× | 21.45 | 132.708 | 3.95 | 1.000 | 1.500 |
| 16 | 2 | 257.166 | 61.084 | 4.210× | 17.17 | 268.646 | 3.90 | 2.000 | 3.000 |
| 16 | 4 | 372.604 | 102.688 | 3.629× | 20.42 | 419.000 | 5.01 | 4.000 | 6.000 |
| 20 | 1 | 1218.417 | 340.729 | 3.576× | 24.62 | 1108.771 | 7.57 | 16.000 | 24.000 |
| 20 | 2 | 2196.792 | 918.270 | 2.392× | 18.27 | 2121.104 | 7.91 | 32.000 | 48.000 |
| 20 | 4 | 4215.208 | 1600.083 | 2.634× | 20.97 | 4238.562 | 7.92 | 64.000 | 96.000 |

## Isolated challenge reuse

The rebuild trial packs and reads back with a warm pool but prepares the same challenge again. Fresh / rebuild measures the effect of reusing table allocations. Rebuild / reuse measures the effect of retaining the challenge map.

Retaining the map gave a lower wall time in 20 of 42 matched cases. Ratios ranged from 0.8251× to 1.2372×. Read the small differences alongside the run-to-run variation.

| n | Tables | Kernel | Fresh µs | Rebuild µs | Reuse µs | Fresh / rebuild | Rebuild / reuse |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 1 | win1 | 608.333 | 619.208 | 546.708 | 0.982× | 1.133× |
| 16 | 1 | win2 | 969.208 | 554.792 | 592.250 | 1.747× | 0.937× |
| 16 | 1 | win4 | 760.062 | 611.792 | 551.396 | 1.242× | 1.110× |
| 16 | 1 | win8 | 795.312 | 680.813 | 574.125 | 1.168× | 1.186× |
| 16 | 1 | win16 | 700.875 | 612.500 | 533.458 | 1.144× | 1.148× |
| 16 | 1 | scan | 1172.583 | 1015.020 | 1026.667 | 1.155× | 0.989× |
| 16 | 1 | shuffle | 944.000 | 751.105 | 716.708 | 1.257× | 1.048× |
| 16 | 2 | win1 | 1319.854 | 875.792 | 819.958 | 1.507× | 1.068× |
| 16 | 2 | win2 | 1227.083 | 795.063 | 839.688 | 1.543× | 0.947× |
| 16 | 2 | win4 | 1124.833 | 793.792 | 811.980 | 1.417× | 0.978× |
| 16 | 2 | win8 | 1134.271 | 803.145 | 782.958 | 1.412× | 1.026× |
| 16 | 2 | win16 | 1161.666 | 833.875 | 807.541 | 1.393× | 1.033× |
| 16 | 2 | scan | 2152.209 | 1546.833 | 1831.312 | 1.391× | 0.845× |
| 16 | 2 | shuffle | 1366.626 | 1034.438 | 1117.729 | 1.321× | 0.925× |
| 16 | 4 | win1 | 1803.708 | 1314.646 | 1421.646 | 1.372× | 0.925× |
| 16 | 4 | win2 | 1571.417 | 1084.521 | 1074.688 | 1.449× | 1.009× |
| 16 | 4 | win4 | 1640.500 | 1095.292 | 885.333 | 1.498× | 1.237× |
| 16 | 4 | win8 | 1906.500 | 1033.333 | 1059.479 | 1.845× | 0.975× |
| 16 | 4 | win16 | 1594.229 | 1174.188 | 1423.000 | 1.358× | 0.825× |
| 16 | 4 | scan | 3871.916 | 2854.771 | 3044.917 | 1.356× | 0.938× |
| 16 | 4 | shuffle | 2370.500 | 1794.250 | 1995.500 | 1.321× | 0.899× |
| 20 | 1 | win1 | 5013.583 | 3145.521 | 3352.354 | 1.594× | 0.938× |
| 20 | 1 | win2 | 4471.646 | 2750.771 | 2699.083 | 1.626× | 1.019× |
| 20 | 1 | win4 | 4230.145 | 2477.625 | 2734.479 | 1.707× | 0.906× |
| 20 | 1 | win8 | 4157.834 | 2519.917 | 2571.854 | 1.650× | 0.980× |
| 20 | 1 | win16 | 4223.020 | 2480.583 | 2506.041 | 1.702× | 0.990× |
| 20 | 1 | scan | 8249.729 | 8212.979 | 7916.355 | 1.004× | 1.037× |
| 20 | 1 | shuffle | 8091.833 | 5382.980 | 5726.354 | 1.503× | 0.940× |
| 20 | 2 | win1 | 9414.125 | 6417.958 | 6268.875 | 1.467× | 1.024× |
| 20 | 2 | win2 | 8479.834 | 5455.791 | 5421.958 | 1.554× | 1.006× |
| 20 | 2 | win4 | 8011.812 | 5171.958 | 4921.167 | 1.549× | 1.051× |
| 20 | 2 | win8 | 8122.271 | 4943.480 | 4902.146 | 1.643× | 1.008× |
| 20 | 2 | win16 | 7888.125 | 4738.667 | 4805.416 | 1.665× | 0.986× |
| 20 | 2 | scan | 13783.375 | 12622.562 | 10593.375 | 1.092× | 1.192× |
| 20 | 2 | shuffle | 14193.000 | 11166.209 | 11223.604 | 1.271× | 0.995× |
| 20 | 4 | win1 | 18327.334 | 12299.812 | 12246.021 | 1.490× | 1.004× |
| 20 | 4 | win2 | 16746.729 | 10246.416 | 10477.792 | 1.634× | 0.978× |
| 20 | 4 | win4 | 15416.251 | 9305.312 | 10202.709 | 1.657× | 0.912× |
| 20 | 4 | win8 | 15420.042 | 9319.772 | 9306.291 | 1.655× | 1.001× |
| 20 | 4 | win16 | 15170.354 | 8952.499 | 9271.646 | 1.695× | 0.966× |
| 20 | 4 | scan | 23386.417 | 17359.500 | 17311.021 | 1.347× | 1.003× |
| 20 | 4 | shuffle | 23034.938 | 15705.375 | 16263.874 | 1.467× | 0.966× |

## Consuming the packed copy

Both Karatsuba paths start with Rust inputs and warm shared storage. Both return materialized Rust tables. The separate path uses a prepared challenge and writes to a second buffer. The consuming path binds the challenge directly and loads the whole pair before overwriting its own 16-byte slot. No other thread reads this slot. The comparison includes any difference in dispatch overhead between the general and in-place kernels.

| n | Tables | Kernel | Separate µs | Owned µs | Separate / owned | Separate MiB | Owned MiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 1 | kara | 520.417 | 615.896 | 0.845× | 2.000 | 1.500 |
| 16 | 2 | kara | 915.334 | 1032.021 | 0.887× | 4.000 | 3.000 |
| 16 | 4 | kara | 1476.750 | 1428.959 | 1.033× | 8.000 | 6.000 |
| 20 | 1 | kara | 3764.000 | 4021.167 | 0.936× | 32.000 | 24.000 |
| 20 | 2 | kara | 7489.625 | 7505.541 | 0.998× | 64.000 | 48.000 |
| 20 | 4 | kara | 13918.291 | 14432.021 | 0.964× | 128.000 | 96.000 |

## Four-bit maps and mixed-product chains

Each positional row holds 16 reduced coordinate pairs. For k rows the high-to-low Horner loop performs 16 logical selections and 16/k − 1 advances by X^(4k). The scan replaces each selection by a masked scan of all 16 entries. The shuffle loads fixed entries across active SIMD lanes. A preparation timing includes constructing the challenge data and creating its Metal copy when present.

| Case | Rows | Map B | Advances | Prepare ns | Peak B |
| --- | --- | --- | --- | --- | --- |
| prepare/win1 | 1 | 256 | 15 | 11500.00 | 512 |
| prepare/win2 | 2 | 512 | 7 | 7062.50 | 1024 |
| prepare/win4 | 4 | 1024 | 3 | 8395.50 | 2048 |
| prepare/win8 | 8 | 2048 | 1 | 7292.00 | 4096 |
| prepare/win16 | 16 | 4096 | 0 | 6958.00 | 8192 |
| prepare/scan | 1 | 256 | 15 | 6000.00 | 512 |
| prepare/shuffle | 1 | 256 | 15 | 8000.00 | 512 |

The mixed cases use one packed 12-variable table and a prepared challenge. Output verification and materialization are untimed. The independent pass has 2,048 output pairs. The chain feeds the two output coordinates into the next mixed operation 64 times per thread. Dividing the GPU interval by the number of operations gives an amortized rate across parallel chains. It cannot isolate single-lane instruction latency.

| Kernel | Dependency | Ref32 µs | Wall µs | Ref32 / wall | GPU µs | GPU ns / pair | Peak MiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ref32 | independent | 284.958 | 284.958 | 1.000× | 10.249 | 5.0046 | 0.094 |
| ref32 | chain | 691.895 | 691.895 | 1.000× | 438.938 | 3.3488 | 0.094 |
| ref64 | independent | 284.958 | 264.959 | 1.075× | 12.437 | 6.0728 | 0.094 |
| ref64 | chain | 691.895 | 823.416 | 0.840× | 577.750 | 4.4079 | 0.094 |
| kara | independent | 284.958 | 212.355 | 1.342× | 6.521 | 3.1841 | 0.094 |
| kara | chain | 691.895 | 415.666 | 1.665× | 177.958 | 1.3577 | 0.094 |
| win1 | independent | 284.958 | 204.417 | 1.394× | 6.146 | 3.0007 | 0.094 |
| win1 | chain | 691.895 | 392.709 | 1.762× | 178.479 | 1.3617 | 0.094 |
| win2 | independent | 284.958 | 194.958 | 1.462× | 6.312 | 3.0823 | 0.094 |
| win2 | chain | 691.895 | 315.812 | 2.191× | 122.250 | 0.9327 | 0.094 |
| win4 | independent | 284.958 | 175.062 | 1.628× | 5.146 | 2.5125 | 0.095 |
| win4 | chain | 691.895 | 282.125 | 2.452× | 82.729 | 0.6312 | 0.095 |
| win8 | independent | 284.958 | 195.958 | 1.454× | 5.688 | 2.7771 | 0.096 |
| win8 | chain | 691.895 | 308.375 | 2.244× | 92.666 | 0.7070 | 0.096 |
| win16 | independent | 284.958 | 177.458 | 1.606× | 5.250 | 2.5632 | 0.098 |
| win16 | chain | 691.895 | 242.333 | 2.855× | 51.709 | 0.3945 | 0.098 |
| scan | independent | 284.958 | 213.375 | 1.335× | 18.875 | 9.2163 | 0.094 |
| scan | chain | 691.895 | 1105.083 | 0.626× | 908.688 | 6.9327 | 0.094 |
| shuffle | independent | 284.958 | 202.188 | 1.409× | 9.646 | 4.7102 | 0.094 |
| shuffle | chain | 691.895 | 574.583 | 1.204× | 369.208 | 2.8168 | 0.094 |

## Threadgroup width and outputs per thread

The n16 and n20 trials also include an n22 follow-up where the working set permits. Inputs and output stay resident during timing. Each w is a count of the pipeline's SIMD widths. Each p is a count of output pairs per thread. For multiple outputs, the next pair is one grid length away so consecutive lanes still access adjacent pairs. Compare each configuration to w1/p1 of its own kernel and shape. All observed configurations are included, even when slower.

| n | Tables | Kernel | w1/p1 µs | Fastest | Wall µs | Speedup | Slower cases |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 4 | kara | 786.188 | w4/p2 | 725.041 | 1.084× | 5 |
| 16 | 4 | win16 | 483.584 | w1/p2 | 424.500 | 1.139× | 2 |
| 20 | 4 | kara | 7512.875 | w2/p4 | 6194.792 | 1.213× | 6 |
| 20 | 4 | win16 | 2843.250 | w1/p1 | 2843.250 | 1.000× | 11 |
| 22 | 4 | kara | 16343.833 | w4/p2 | 13403.249 | 1.219× | 0 |
| 22 | 4 | win16 | 9324.417 | w4/p2 | 9155.416 | 1.018× | 9 |

| n | Tables | Kernel | w | p | w1/p1 µs | Wall µs | Speedup | GPU µs | GB/s |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 4 | kara | 1 | 1 | 786.188 | 786.188 | 1.000× | 473.250 | 8.86 |
| 16 | 4 | kara | 1 | 2 | 786.188 | 768.250 | 1.023× | 476.584 | 8.80 |
| 16 | 4 | kara | 1 | 4 | 786.188 | 781.958 | 1.005× | 478.625 | 8.76 |
| 16 | 4 | kara | 2 | 1 | 786.188 | 780.041 | 1.008× | 473.646 | 8.86 |
| 16 | 4 | kara | 2 | 2 | 786.188 | 782.750 | 1.004× | 476.416 | 8.80 |
| 16 | 4 | kara | 2 | 4 | 786.188 | 799.730 | 0.983× | 478.979 | 8.76 |
| 16 | 4 | kara | 4 | 1 | 786.188 | 795.771 | 0.988× | 473.250 | 8.86 |
| 16 | 4 | kara | 4 | 2 | 786.188 | 725.041 | 1.084× | 477.166 | 8.79 |
| 16 | 4 | kara | 4 | 4 | 786.188 | 787.042 | 0.999× | 479.375 | 8.75 |
| 16 | 4 | kara | 8 | 1 | 786.188 | 788.604 | 0.997× | 476.146 | 8.81 |
| 16 | 4 | kara | 8 | 2 | 786.188 | 793.833 | 0.990× | 477.896 | 8.78 |
| 16 | 4 | kara | 8 | 4 | 786.188 | 784.312 | 1.002× | 491.646 | 8.53 |
| 16 | 4 | win16 | 1 | 1 | 483.584 | 483.584 | 1.000× | 174.125 | 24.09 |
| 16 | 4 | win16 | 1 | 2 | 483.584 | 424.500 | 1.139× | 171.188 | 24.50 |
| 16 | 4 | win16 | 1 | 4 | 483.584 | 467.625 | 1.034× | 187.688 | 22.35 |
| 16 | 4 | win16 | 2 | 1 | 483.584 | 499.083 | 0.969× | 166.354 | 25.21 |
| 16 | 4 | win16 | 2 | 2 | 483.584 | 478.041 | 1.012× | 174.625 | 24.02 |
| 16 | 4 | win16 | 2 | 4 | 483.584 | 474.416 | 1.019× | 179.917 | 23.31 |
| 16 | 4 | win16 | 4 | 1 | 483.584 | 478.916 | 1.010× | 160.772 | 26.09 |
| 16 | 4 | win16 | 4 | 2 | 483.584 | 453.542 | 1.066× | 171.479 | 24.46 |
| 16 | 4 | win16 | 4 | 4 | 483.584 | 448.312 | 1.079× | 181.647 | 23.09 |
| 16 | 4 | win16 | 8 | 1 | 483.584 | 480.041 | 1.007× | 155.792 | 26.92 |
| 16 | 4 | win16 | 8 | 2 | 483.584 | 458.188 | 1.055× | 159.958 | 26.22 |
| 16 | 4 | win16 | 8 | 4 | 483.584 | 500.166 | 0.967× | 166.792 | 25.15 |
| 20 | 4 | kara | 1 | 1 | 7512.875 | 7512.875 | 1.000× | 7106.083 | 9.44 |
| 20 | 4 | kara | 1 | 2 | 7512.875 | 6462.958 | 1.162× | 5999.501 | 11.19 |
| 20 | 4 | kara | 1 | 4 | 7512.875 | 7263.062 | 1.034× | 6677.105 | 10.05 |
| 20 | 4 | kara | 2 | 1 | 7512.875 | 6743.770 | 1.114× | 6221.083 | 10.79 |
| 20 | 4 | kara | 2 | 2 | 7512.875 | 8085.438 | 0.929× | 7375.938 | 9.10 |
| 20 | 4 | kara | 2 | 4 | 7512.875 | 6194.792 | 1.213× | 5563.917 | 12.06 |
| 20 | 4 | kara | 4 | 1 | 7512.875 | 8132.605 | 0.924× | 7384.667 | 9.09 |
| 20 | 4 | kara | 4 | 2 | 7512.875 | 6752.417 | 1.113× | 6251.020 | 10.74 |
| 20 | 4 | kara | 4 | 4 | 7512.875 | 7575.479 | 0.992× | 7083.917 | 9.47 |
| 20 | 4 | kara | 8 | 1 | 7512.875 | 7632.770 | 0.984× | 7146.438 | 9.39 |
| 20 | 4 | kara | 8 | 2 | 7512.875 | 7549.980 | 0.995× | 6995.313 | 9.59 |
| 20 | 4 | kara | 8 | 4 | 7512.875 | 7999.708 | 0.939× | 7377.917 | 9.10 |
| 20 | 4 | win16 | 1 | 1 | 2843.250 | 2843.250 | 1.000× | 2353.584 | 28.51 |
| 20 | 4 | win16 | 1 | 2 | 2843.250 | 2850.292 | 0.998× | 2363.604 | 28.39 |
| 20 | 4 | win16 | 1 | 4 | 2843.250 | 2867.958 | 0.991× | 2366.958 | 28.35 |
| 20 | 4 | win16 | 2 | 1 | 2843.250 | 2864.833 | 0.992× | 2347.084 | 28.59 |
| 20 | 4 | win16 | 2 | 2 | 2843.250 | 2894.708 | 0.982× | 2365.375 | 28.37 |
| 20 | 4 | win16 | 2 | 4 | 2843.250 | 2927.271 | 0.971× | 2368.792 | 28.33 |
| 20 | 4 | win16 | 4 | 1 | 2843.250 | 2852.667 | 0.997× | 2352.000 | 28.53 |
| 20 | 4 | win16 | 4 | 2 | 2843.250 | 2886.229 | 0.985× | 2361.646 | 28.42 |
| 20 | 4 | win16 | 4 | 4 | 2843.250 | 2878.875 | 0.988× | 2370.291 | 28.31 |
| 20 | 4 | win16 | 8 | 1 | 2843.250 | 2881.250 | 0.987× | 2351.479 | 28.54 |
| 20 | 4 | win16 | 8 | 2 | 2843.250 | 2900.250 | 0.980× | 2364.126 | 28.39 |
| 20 | 4 | win16 | 8 | 4 | 2843.250 | 2925.708 | 0.972× | 2372.458 | 28.29 |
| 22 | 4 | kara | 1 | 1 | 16343.833 | 16343.833 | 1.000× | 15787.938 | 17.00 |
| 22 | 4 | kara | 1 | 2 | 16343.833 | 16002.500 | 1.021× | 15629.562 | 17.17 |
| 22 | 4 | kara | 1 | 4 | 16343.833 | 14604.458 | 1.119× | 14023.374 | 19.14 |
| 22 | 4 | kara | 2 | 1 | 16343.833 | 16039.584 | 1.019× | 15461.937 | 17.36 |
| 22 | 4 | kara | 2 | 2 | 16343.833 | 16220.688 | 1.008× | 15523.771 | 17.29 |
| 22 | 4 | kara | 2 | 4 | 16343.833 | 14257.521 | 1.146× | 13668.104 | 19.64 |
| 22 | 4 | kara | 4 | 1 | 16343.833 | 13799.771 | 1.184× | 13210.709 | 20.32 |
| 22 | 4 | kara | 4 | 2 | 16343.833 | 13403.249 | 1.219× | 12744.562 | 21.06 |
| 22 | 4 | kara | 4 | 4 | 16343.833 | 15073.312 | 1.084× | 14495.562 | 18.52 |
| 22 | 4 | kara | 8 | 1 | 16343.833 | 14774.916 | 1.106× | 14241.916 | 18.85 |
| 22 | 4 | kara | 8 | 2 | 16343.833 | 14846.479 | 1.101× | 14359.626 | 18.69 |
| 22 | 4 | kara | 8 | 4 | 16343.833 | 13726.791 | 1.191× | 13116.084 | 20.47 |
| 22 | 4 | win16 | 1 | 1 | 9324.417 | 9324.417 | 1.000× | 8698.791 | 30.86 |
| 22 | 4 | win16 | 1 | 2 | 9324.417 | 9943.104 | 0.938× | 9382.084 | 28.61 |
| 22 | 4 | win16 | 1 | 4 | 9324.417 | 9206.666 | 1.013× | 8822.042 | 30.43 |
| 22 | 4 | win16 | 2 | 1 | 9324.417 | 9780.541 | 0.953× | 9380.583 | 28.62 |
| 22 | 4 | win16 | 2 | 2 | 9324.417 | 9764.063 | 0.955× | 9296.251 | 28.88 |
| 22 | 4 | win16 | 2 | 4 | 9324.417 | 9959.249 | 0.936× | 9450.250 | 28.41 |
| 22 | 4 | win16 | 4 | 1 | 9324.417 | 10146.541 | 0.919× | 9380.812 | 28.62 |
| 22 | 4 | win16 | 4 | 2 | 9324.417 | 9155.416 | 1.018× | 8468.146 | 31.70 |
| 22 | 4 | win16 | 4 | 4 | 9324.417 | 10471.354 | 0.890× | 9910.709 | 27.09 |
| 22 | 4 | win16 | 8 | 1 | 9324.417 | 9369.875 | 0.995× | 8597.333 | 31.22 |
| 22 | 4 | win16 | 8 | 2 | 9324.417 | 9577.312 | 0.974× | 8956.354 | 29.97 |
| 22 | 4 | win16 | 8 | 4 | 9324.417 | 10030.604 | 0.930× | 9538.438 | 28.14 |
