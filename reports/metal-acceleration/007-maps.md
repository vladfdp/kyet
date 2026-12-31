# 007 · Equality weights and field basis changes

[Index](README.md) · [Experiment tracker](experiments.md) · [Decision log](decisions.md) · [Run records](runs/)

Measured revision [`f388ba02a54095d8d9f9c54ac50939a62b755096`](https://github.com/vladfdp/kyet/commit/f388ba02a54095d8d9f9c54ac50939a62b755096). Both sides of each comparison use this revision.

Runs `m1-forward`, `m1-reverse`.

The [matrix](../../crates/metal/examples/matrix/maps.rs) uses SplitMix64 seed 42. Each ratio divides a baseline filtered wall median by a candidate filtered wall median. Values below one indicate a regression. The GPU interval measures the submitted command buffer. Wall times include any requested allocation, packing, synchronization and materialization. A dash means unavailable. The [device report](001-reference.md) records the Apple M1 environment.

## MT12 · Equality weights

The CPU reference multiplies each parent weight by both r and 1 − r. In characteristic two, the low child equals w XOR (w·r). The [CPU control](../../crates/metal/src/equality.rs) and [GPU expansion](../../crates/metal/shaders/equality.metal) compute the product once and append the high child at the previous table length. This assigns bit zero to the first coordinate and preserves the sum of weights. The empty point yields a single one.

With n coordinates the two CPU implementations perform 2(2ⁿ − 1) and 2ⁿ − 1 products. The GPU uses n ordered dispatches, a single wait and one 16·2ⁿ-byte shared table plus a Rust vector of the same size. Each thread owns both child slots. Early levels expose few threads. Effective GPU bandwidth counts one read and two writes per parent, or 48(2ⁿ − 1) logical bytes. It excludes cache effects, metadata, parameters and copies outside the command.

| n | CPU µs | One-product CPU µs | CPU / one | GPU wall µs | GPU interval µs | CPU / GPU | One / GPU | GPU GB/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 16 | 530.271 | 337.084 | 1.573× | 674.417 | 184.708 | 0.786× | 0.500× | 17.03 |
| 20 | 5,434.604 | 3,415.729 | 1.591× | 6,673.562 | 3,489.666 | 0.814× | 0.512× | 14.42 |

The one-product CPU path beat the two-product CPU reference in 2 of 2 matched cases. No measured case regressed.

GPU equality beat the one-product CPU path in 0 of 2 matched cases. Every measured case regressed. The largest slowdown was 2.00× at n = 16.

## MT13 · Basis changes

The [map builder](../../crates/metal/src/conversions.rs) applies existing field isomorphisms to every one-hot input, preserving the established roots. Each output is the XOR of the images of the set input bits. The [shader](../../crates/metal/shaders/conversions.metal) either scans all columns in fixed order or indexes each byte position's 256 possible images. Indexed access requires public inputs. The scan has no constant-time guarantee.

Each trial converts 65,536 elements in order with low word or constant coordinate first. The CPU baseline allocates its output. The preallocated control writes an existing slice. The fresh GPU path clears the prior map, builds and uploads the requested one, then converts. The cached GPU path reuses just the map. Both allocate disjoint shared buffers and copy back to Rust. The GPU bandwidth column counts one full input and output per conversion, excluding map reads.


| Direction | Mode | CPU prealloc µs | CPU µs | Fresh GPU µs | CPU / fresh | Cached GPU µs | CPU / cached | Cached interval µs | GPU GB/s |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Binary64 → Tower64 | scan | 665.542 | 671.583 | 739.125 | 0.909× | 674.750 | 0.995× | 329.312 | 3.18 |
| Binary64 → Tower64 | public | 102.271 | 108.042 | 482.375 | 0.224× | 461.604 | 0.234× | 62.688 | 16.73 |
| Tower64 → Binary64 | scan | 663.791 | 672.730 | 683.020 | 0.985× | 675.792 | 0.995× | 329.146 | 3.19 |
| Tower64 → Binary64 | public | 102.166 | 108.105 | 470.708 | 0.230× | 465.916 | 0.232× | 62.500 | 16.78 |
| Quadratic128 → Binary128 | scan | 1,848.000 | 1,864.292 | 1,298.979 | 1.435× | 1,273.167 | 1.464× | 753.792 | 2.78 |
| Quadratic128 → Binary128 | public | 423.916 | 429.250 | 1,101.062 | 0.390× | 1,058.188 | 0.406× | 539.375 | 3.89 |
| Binary128 → Quadratic128 | scan | 1,847.687 | 1,855.167 | 1,237.126 | 1.500× | 1,081.083 | 1.716× | 661.042 | 3.17 |
| Binary128 → Quadratic128 | public | 414.396 | 422.541 | 946.688 | 0.446× | 1,012.500 | 0.417× | 537.188 | 3.90 |

Fresh GPU conversion beat the allocating CPU path in 2 of 8 matched cases. Regressions occurred at Binary64 → Tower64 scan, Binary64 → Tower64 public, Tower64 → Binary64 scan, Tower64 → Binary64 public, Quadratic128 → Binary128 public, Binary128 → Quadratic128 public.

Cached GPU conversion beat the allocating CPU path in 2 of 8 matched cases. Regressions occurred at Binary64 → Tower64 scan, Binary64 → Tower64 public, Tower64 → Binary64 scan, Tower64 → Binary64 public, Quadratic128 → Binary128 public, Binary128 → Quadratic128 public.

### Preparation and reuse

The [host](../../crates/metal/src/maps.rs) caches one direction and access mode at a time. Building a byte table temporarily retains the fixed columns as well. Upload holds both CPU and shared copies of the final map. Preparation times include eviction, CPU construction and upload, followed by an untimed check using the uploaded map. The fresh-to-cached ratio compares complete calls. Short differences can reflect trial noise.

| Direction | Mode | Retained bytes | CPU map µs | Preparation µs | Fresh GPU interval µs | Fresh / cached |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Binary64 → Tower64 | scan | 512 | 1.708 | 7.542 | 329.541 | 1.095× |
| Binary64 → Tower64 | public | 16384 | 6.542 | 22.333 | 60.895 | 1.045× |
| Tower64 → Binary64 | scan | 512 | 1.646 | 6.604 | 329.375 | 1.011× |
| Tower64 → Binary64 | public | 16384 | 6.729 | 23.459 | 60.959 | 1.010× |
| Quadratic128 → Binary128 | scan | 2048 | 8.104 | 14.688 | 751.584 | 1.020× |
| Quadratic128 → Binary128 | public | 65536 | 19.855 | 45.000 | 537.708 | 1.041× |
| Binary128 → Quadratic128 | scan | 2048 | 7.688 | 15.271 | 749.896 | 1.144× |
| Binary128 → Quadratic128 | public | 65536 | 19.062 | 45.062 | 409.958 | 0.935× |

Map reuse beat fresh GPU conversion in 7 of 8 matched cases. Regressions occurred at Binary128 → Quadratic128 public.

These observations apply only to the sampled sizes and access policies. A single conversion size cannot locate a size crossover.

## Checks and storage

The [hardware tests](../../crates/metal/tests/maps.rs) cover empty, Boolean and seeded equality points, conservation of the sum, all basis vectors, round trips, field operations and compatible subfield embeddings. The matrix compares every returned weight and converted word with the CPU reference outside the timer. The fixed columns and byte tables also have exhaustive single-byte CPU controls.

Peak payload is derived from the buffers used by each timed operation. Equality includes its point. Conversion counts the Rust source and output plus both same-sized shared buffers and the map for GPU calls. Standalone map preparation counts only map-building and upload storage. Oracle arrays, read-only library constants, allocator rounding, Rust descriptors, pipeline state and device-managed overhead are excluded. Raw and filtered columns below are wall medians in microseconds. The retained count and wall range cover pooled measured samples, excluding warm-up. The range includes outliers. The GPU median uses every available command interval.


| Case | Raw µs | Filtered µs | Kept | Range µs | GPU µs | Peak bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `convert/b128-q128/public/cpu` | 422.541 | 422.541 | 10/10 | 404.375–448.833 | — | 2,097,152 |
| `convert/b128-q128/public/cpu_prealloc` | 414.396 | 414.396 | 10/10 | 396.875–453.541 | — | 2,097,152 |
| `convert/b128-q128/public/fresh` | 946.688 | 946.688 | 10/10 | 771.667–1,150.208 | 409.958 | 4,259,840 |
| `convert/b128-q128/public/gpu` | 1,012.500 | 1,012.500 | 10/10 | 754.167–2,203.709 | 537.188 | 4,259,840 |
| `convert/b128-q128/public/map` | 19.062 | 19.062 | 10/10 | 18.459–19.833 | — | 67,584 |
| `convert/b128-q128/public/prepare` | 45.062 | 45.062 | 10/10 | 40.500–47.125 | — | 131,072 |
| `convert/b128-q128/scan/cpu` | 1,855.167 | 1,855.167 | 10/10 | 1,719.208–1,981.292 | — | 2,097,152 |
| `convert/b128-q128/scan/cpu_prealloc` | 1,847.687 | 1,847.687 | 10/10 | 1,712.459–1,999.458 | — | 2,097,152 |
| `convert/b128-q128/scan/fresh` | 1,237.126 | 1,237.126 | 10/10 | 1,013.416–1,742.292 | 749.896 | 4,196,352 |
| `convert/b128-q128/scan/gpu` | 1,148.646 | 1,081.083 | 9/10 | 1,036.083–2,779.792 | 661.042 | 4,196,352 |
| `convert/b128-q128/scan/map` | 7.688 | 7.688 | 10/10 | 7.125–8.250 | — | 2,048 |
| `convert/b128-q128/scan/prepare` | 15.271 | 15.271 | 10/10 | 14.500–16.750 | — | 4,096 |
| `convert/b64-t64/public/cpu` | 108.042 | 108.042 | 10/10 | 102.709–110.500 | — | 1,048,576 |
| `convert/b64-t64/public/cpu_prealloc` | 102.271 | 102.271 | 10/10 | 98.625–111.458 | — | 1,048,576 |
| `convert/b64-t64/public/fresh` | 482.375 | 482.375 | 10/10 | 449.500–524.417 | 60.895 | 2,113,536 |
| `convert/b64-t64/public/gpu` | 461.604 | 461.604 | 10/10 | 417.708–492.334 | 62.688 | 2,113,536 |
| `convert/b64-t64/public/map` | 6.708 | 6.542 | 9/10 | 6.459–11.125 | — | 16,896 |
| `convert/b64-t64/public/prepare` | 22.333 | 22.333 | 8/10 | 19.084–30.792 | — | 32,768 |
| `convert/b64-t64/scan/cpu` | 671.604 | 671.583 | 9/10 | 665.083–703.125 | — | 1,048,576 |
| `convert/b64-t64/scan/cpu_prealloc` | 662.729 | 665.542 | 8/10 | 623.625–669.750 | — | 1,048,576 |
| `convert/b64-t64/scan/fresh` | 739.583 | 739.125 | 9/10 | 685.458–2,896.500 | 329.541 | 2,097,664 |
| `convert/b64-t64/scan/gpu` | 677.312 | 674.750 | 9/10 | 662.667–736.375 | 329.312 | 2,097,664 |
| `convert/b64-t64/scan/map` | 1.708 | 1.708 | 9/10 | 1.541–4.708 | — | 512 |
| `convert/b64-t64/scan/prepare` | 7.542 | 7.542 | 10/10 | 6.542–12.750 | — | 1,024 |
| `convert/q128-b128/public/cpu` | 429.250 | 429.250 | 10/10 | 428.292–433.875 | — | 2,097,152 |
| `convert/q128-b128/public/cpu_prealloc` | 423.916 | 423.916 | 10/10 | 420.667–432.083 | — | 2,097,152 |
| `convert/q128-b128/public/fresh` | 1,101.062 | 1,101.062 | 10/10 | 1,071.542–1,130.250 | 537.708 | 4,259,840 |
| `convert/q128-b128/public/gpu` | 1,058.188 | 1,058.188 | 10/10 | 1,029.292–1,103.042 | 539.375 | 4,259,840 |
| `convert/q128-b128/public/map` | 19.855 | 19.855 | 10/10 | 19.667–19.917 | — | 67,584 |
| `convert/q128-b128/public/prepare` | 45.000 | 45.000 | 10/10 | 41.250–49.875 | — | 131,072 |
| `convert/q128-b128/scan/cpu` | 1,864.292 | 1,864.292 | 8/10 | 1,717.833–1,954.125 | — | 2,097,152 |
| `convert/q128-b128/scan/cpu_prealloc` | 1,848.000 | 1,848.000 | 10/10 | 1,712.375–2,130.542 | — | 2,097,152 |
| `convert/q128-b128/scan/fresh` | 1,298.979 | 1,298.979 | 10/10 | 1,275.500–1,336.041 | 751.584 | 4,196,352 |
| `convert/q128-b128/scan/gpu` | 1,274.438 | 1,273.167 | 9/10 | 1,205.542–3,596.833 | 753.792 | 4,196,352 |
| `convert/q128-b128/scan/map` | 8.104 | 8.104 | 10/10 | 7.125–9.000 | — | 2,048 |
| `convert/q128-b128/scan/prepare` | 14.688 | 14.688 | 10/10 | 13.542–21.583 | — | 4,096 |
| `convert/t64-b64/public/cpu` | 108.105 | 108.105 | 10/10 | 103.041–121.708 | — | 1,048,576 |
| `convert/t64-b64/public/cpu_prealloc` | 102.166 | 102.166 | 10/10 | 98.458–105.833 | — | 1,048,576 |
| `convert/t64-b64/public/fresh` | 471.916 | 470.708 | 9/10 | 435.750–538.500 | 60.959 | 2,113,536 |
| `convert/t64-b64/public/gpu` | 465.916 | 465.916 | 10/10 | 421.500–482.833 | 62.500 | 2,113,536 |
| `convert/t64-b64/public/map` | 6.729 | 6.729 | 10/10 | 6.500–7.042 | — | 16,896 |
| `convert/t64-b64/public/prepare` | 23.584 | 23.459 | 9/10 | 22.708–29.625 | — | 32,768 |
| `convert/t64-b64/scan/cpu` | 672.730 | 672.730 | 10/10 | 621.833–728.916 | — | 1,048,576 |
| `convert/t64-b64/scan/cpu_prealloc` | 663.750 | 663.791 | 9/10 | 634.417–674.875 | — | 1,048,576 |
| `convert/t64-b64/scan/fresh` | 694.646 | 683.020 | 8/10 | 660.833–1,882.833 | 329.375 | 2,097,664 |
| `convert/t64-b64/scan/gpu` | 677.396 | 675.792 | 9/10 | 650.334–763.417 | 329.146 | 2,097,664 |
| `convert/t64-b64/scan/map` | 1.646 | 1.646 | 10/10 | 1.542–1.750 | — | 512 |
| `convert/t64-b64/scan/prepare` | 6.667 | 6.604 | 8/10 | 6.417–14.542 | — | 1,024 |
| `equality/n16/cpu` | 530.271 | 530.271 | 10/10 | 310.666–913.500 | — | 1,048,832 |
| `equality/n16/gpu` | 674.417 | 674.417 | 10/10 | 588.417–738.375 | 184.708 | 2,097,408 |
| `equality/n16/one_product` | 337.084 | 337.084 | 10/10 | 196.750–480.417 | — | 1,048,832 |
| `equality/n20/cpu` | 5,434.604 | 5,434.604 | 10/10 | 4,994.500–8,482.459 | — | 16,777,536 |
| `equality/n20/gpu` | 6,673.562 | 6,673.562 | 10/10 | 4,926.459–10,983.791 | 3,489.666 | 33,554,752 |
| `equality/n20/one_product` | 3,415.729 | 3,415.729 | 10/10 | 3,276.000–3,688.042 | — | 16,777,536 |
