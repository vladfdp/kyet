# 011 · One dependent mixed-fold chain

MT02–04 · Apple M1 · [Measured revision 74bcc6d6f396883e19d48f67dc25043aed1487a9](https://github.com/vladfdp/kyet/commit/74bcc6d6f396883e19d48f67dc25043aed1487a9) · [Run records](runs/) · [Index](README.md)

The [parallel chains](005-fold.md) amortize one dispatch over 2,048 independent pairs. This follow-up uses a single pair, with one useful thread carrying its own output into the next iteration. It isolates the effect of dependency depth at a fixed launch size. All comparisons below use only the follow-up revision.

The [fixture](../../crates/metal/examples/matrix/latency.rs) takes the first two Binary64 words of SplitMix64 at seed 42 and uses the next two words as a fixed Quadratic128 challenge. For d = a XOR b, one iteration maps the pair to (a XOR r₀d, r₁d). The next iteration treats those two coordinates as its new base pair. Repeating this map measures a dependency chain, distinct from evaluating successive variables of a polynomial. Every returned chain result is checked against repeated Rust fold_ext calls outside the timed interval.

Each GPU trial prepares the challenge and packs the pair before timing. A single dispatch carries the pair in a thread-local variable across repetitions. No register or spill counts are assumed. Wall time includes submission and waiting for the result to be available in Metal storage. Verification, materialization in Rust and returning the output buffer to the pool follow the timer. The shuffle executes a full SIMD group with padding to keep all 16 source lanes available. Only lane zero returns a result. Indexed windows and shuffle use public data. No timing guarantee applies to any variant.

The one-step control includes one mixed operation and the command overhead. The command interval covers GPU execution, whereas the filtered wall times below include the host wait. The reported byte estimates cover active table and map payloads. Shader registers, allocator overhead, the challenge and validation storage are excluded.

## CPU control

One scalar chain at depth one can be shorter than a clock tick. Each cpu_x256 sample times 256 repetitions from the same input pair, with barriers on the inputs and a preallocated result array. Divide the filtered sample time by 256 for the average per chain, then by the chain length for the average per mixed operation. These averages include loop overhead and storing the final result. They serve as a CPU reference without equating a batched CPU timing to a single GPU dispatch.

| Repetitions | Raw batch µs | Filtered batch µs | CPU ns / chain | CPU ns / step | Peak B |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 0.646 | 0.646 | 2.523 | 2.523 | 4112 |
| 64 | 160.000 | 160.000 | 625.000 | 9.766 | 4112 |
| 256 | 768.500 | 768.500 | 3001.953 | 11.726 | 4112 |

## One GPU dispatch

The baseline is the fixed-access 32-bit masked reference at the same chain length. Speedup divides its filtered wall time by the candidate's filtered wall time. Ratios below one indicate regressions. GPU ns per step divides the median available command interval by the number of steps. A dash means that the command interval is unavailable.

| Steps | Kernel | Ref32 µs | Wall µs | Speedup | GPU µs | GPU ns / step | Peak B |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | ref32 | 221.770 | 221.770 | 1.0000× | 18.666 | 18666.500 | 48 |
| 1 | ref64 | 221.770 | 219.583 | 1.0100× | 19.062 | 19062.500 | 48 |
| 1 | kara | 221.770 | 183.583 | 1.2080× | 16.500 | 16500.000 | 48 |
| 1 | win1 | 221.770 | 205.604 | 1.0786× | 13.625 | 13625.000 | 304 |
| 1 | win2 | 221.770 | 216.709 | 1.0234× | 13.459 | 13458.500 | 560 |
| 1 | win4 | 221.770 | 239.521 | 0.9259× | 11.416 | 11416.000 | 1072 |
| 1 | win8 | 221.770 | 214.208 | 1.0353× | 12.771 | 12771.000 | 2096 |
| 1 | win16 | 221.770 | 227.875 | 0.9732× | 10.666 | 10666.500 | 4144 |
| 1 | scan | 221.770 | 265.791 | 0.8344× | 34.187 | 34187.000 | 304 |
| 1 | shuffle | 221.770 | 219.271 | 1.0114× | 13.021 | 13021.500 | 304 |
| 64 | ref32 | 1019.042 | 1019.042 | 1.0000× | 753.875 | 11779.297 | 48 |
| 64 | ref64 | 1019.042 | 1091.292 | 0.9338× | 764.167 | 11940.102 | 48 |
| 64 | kara | 1019.042 | 338.854 | 3.0073× | 82.979 | 1296.547 | 48 |
| 64 | win1 | 1019.042 | 450.353 | 2.2628× | 215.542 | 3367.836 | 304 |
| 64 | win2 | 1019.042 | 411.646 | 2.4755× | 174.146 | 2721.031 | 560 |
| 64 | win4 | 1019.042 | 343.521 | 2.9665× | 114.167 | 1783.859 | 1072 |
| 64 | win8 | 1019.042 | 397.667 | 2.5626× | 191.812 | 2997.070 | 2096 |
| 64 | win16 | 1019.042 | 298.146 | 3.4179× | 75.041 | 1172.523 | 4144 |
| 64 | scan | 1019.042 | 1302.042 | 0.7826× | 1036.667 | 16197.914 | 304 |
| 64 | shuffle | 1019.042 | 531.667 | 1.9167× | 237.875 | 3716.797 | 304 |
| 256 | ref32 | 1725.167 | 1725.167 | 1.0000× | 1466.958 | 5730.305 | 48 |
| 256 | ref64 | 1725.167 | 1766.875 | 0.9764× | 1507.937 | 5890.379 | 48 |
| 256 | kara | 1725.167 | 464.041 | 3.7177× | 212.083 | 828.451 | 48 |
| 256 | win1 | 1725.167 | 867.730 | 1.9881× | 610.208 | 2383.625 | 304 |
| 256 | win2 | 1725.167 | 670.542 | 2.5728× | 398.188 | 1555.420 | 560 |
| 256 | win4 | 1725.167 | 491.375 | 3.5109× | 254.938 | 995.850 | 1072 |
| 256 | win8 | 1725.167 | 552.354 | 3.1233× | 301.853 | 1179.115 | 2096 |
| 256 | win16 | 1725.167 | 439.458 | 3.9257× | 152.812 | 596.924 | 4144 |
| 256 | scan | 1725.167 | 3253.500 | 0.5302× | 2951.083 | 11527.668 | 304 |
| 256 | shuffle | 1725.167 | 1525.062 | 1.1312× | 1206.688 | 4713.627 | 304 |

## Sensitivity to chain length

The endpoint slope subtracts the one-step command median from the 256-step median and divides by 255. This estimate includes per-iteration loop and data access costs. Noise in the two medians can affect it, and it does not establish hardware instruction latency. The intermediate measurement shows whether the command interval rises consistently.

| Kernel | GPU 1 step µs | GPU 64 steps µs | GPU 256 steps µs | Incremental ns / step |
| --- | ---: | ---: | ---: | ---: |
| ref32 | 18.666 | 753.875 | 1466.958 | 5679.575 |
| ref64 | 19.062 | 764.167 | 1507.937 | 5838.724 |
| kara | 16.500 | 82.979 | 212.083 | 766.994 |
| win1 | 13.625 | 215.542 | 610.208 | 2339.541 |
| win2 | 13.459 | 174.146 | 398.188 | 1508.741 |
| win4 | 11.416 | 114.167 | 254.938 | 954.986 |
| win8 | 12.771 | 191.812 | 301.853 | 1133.657 |
| win16 | 10.666 | 75.041 | 152.812 | 557.435 |
| scan | 34.187 | 1036.667 | 2951.083 | 11438.808 |
| shuffle | 13.021 | 237.875 | 1206.688 | 4681.047 |

The shortest observed fixed-access command at 256 steps was kara at 212.083 µs. Its filtered wall time was 464.041 µs.

The shortest observed public-input command at 256 steps was win16 at 152.812 µs. Its filtered wall time was 439.458 µs.

At 256 steps, 2 of the nine alternatives took longer on the wall clock than ref32. Small differences between these observations need repeated measurements before choosing a launch policy. The complete batched workload remains the relevant control for selecting a fold implementation.
