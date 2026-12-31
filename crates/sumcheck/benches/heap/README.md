### Requested heap bytes for single-threaded proofs

Run the standalone example from the workspace root.

```sh
cargo run --locked --release -p kyet-sumcheck --example sumcheck-heap > target/sumcheck-heap.tsv
```

If `target` does not yet exist, create it before shell redirection.
The example prints a header and 66 tab-separated records. Each record
covers one proof and its checks at 8, 16 or 18 variables. Use a release
build with the same target, toolchain and flags for comparisons. The
example records no times. Its global allocator is private to the binary.

Each fixture resets SplitMix64 to `0xffc7451a8e63019b`. The inputs,
point, original circuit, expected sum and independently evaluated
openings are ready before measurement. A dense reference records each
round. Every method checks the whole trace before the diagnostic
releases it. The measured proof obtains its own claim, constructs the
prover and original verifier, delivers all full messages, binds every
challenge, compares the complete point and every opening, and checks
the original terminal relation. The proof state is dropped before
reading the counters. Each record requires a return to the exact
starting live byte count.

- `reference` and `default` include a separate claim scan. `prepared`
  obtains the claim with the first message.
- `simd` uses prepared typed product slices on the two-base product
  and the single-selector cubic. `monomial` uses the balanced prepared
  scan on the eight-base product.
- `selector`, `selector_blocks` and `packed_selector` group eight selectors, construct
  a smaller three-factor circuit and use `Direct::Simd`. They recover
  all ten original openings with split row weights, blockwise marginals or packed column
  buckets respectively. The packed-selector timing experiment uses
  `Direct::Deferred`, so its arithmetic differs from this diagnostic.
- `packed`, `delay2`, `delay4` and `stream` use the original ten-input
  circuit with zero, two, four or all folds deferred. Every packed
  method includes conversion from dense inputs. The dense originals
  stay live for the whole measurement.

### Reading the counters

| Field | Meaning |
| --- | --- |
| `input_bytes` | Original dense table payload before allocator or vector overhead |
| `baseline_live_bytes` | Process-wide requested heap bytes live immediately before the proof, including inputs and fixture state |
| `peak_extra_bytes` | Largest observed live count during the proof minus the starting count |
| `allocation_calls` | Successful allocation, zeroed allocation and reallocation calls |
| `realloc_calls` | Reallocations already included in `allocation_calls` |
| `requested_bytes` | Gross sum of requested sizes, including the full new size of each successful reallocation |
| `end_live_bytes` | Live count after proof teardown |

Add the baseline and peak delta for the observed live peak. Adding
`input_bytes` again would count inputs twice. To compare with table
estimates, look at the delta alone. For example, at 18 variables the
ten-column dense fold retains 20 MiB beyond the 8 MiB inputs. The
grouped variants add 6.5 MiB of tables. Immediate, two-delay, four-delay
and full streaming add 20.25, 5.25, 1.5 and 0.25 MiB respectively.
Expect additional requests for vector capacity, descriptors, scratch,
protocol state and output buffers. Earlier validation may have higher
peaks and is outside each interval.

### Allocator safety and limitations

The example forwards each `GlobalAlloc` call unchanged to
`std::alloc::System`. It never reads, writes or retains the returned
memory. The only bookkeeping inside a callback consists of integer
operations and atomics. Counters use wrapping updates and record any
overflow or underflow in a sticky flag checked after the interval.
Failed requests leave the totals unchanged. A successful reallocation
replaces the old requested size with the new one. The counters cannot
see transient overlap or copying inside the system allocator.

The executable runs proofs sequentially with no worker requests.
Relaxed atomic counters are sufficient for this single-threaded use.
The readings cover requests that reach this allocator in the optimized
binary. The compiler can eliminate or combine allocations. The figures
exclude stack space, allocator metadata and rounding, mapped pages,
resident memory and allocations that bypass the Rust global allocator.
An unchanged final total checks byte balance only, without identifying
individual allocations.
