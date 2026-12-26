# 009 · Correctness and review boundaries

At f388ba02a54095d8d9f9c54ac50939a62b755096, workspace formatting (including check mode), build, all-target check, tests and strict Rustdoc completed successfully. Explicit Metal execution under the validation layer ran 16 additional tests. A normal CPU-only workspace test ignores those device cases.

| Layer | Evidence |
| --- | --- |
| Device | Runtime compilation, two-word probe, limits, missing function, rejected invalid dispatch and buffer size |
| Arithmetic | Independent reduction through bit 127, 32/64 limbs, all three 32×32 products including mulhi outputs, Karatsuba recombination, base and extension agreement |
| Folds | Both coordinates for all digits, seeded edges, challenge changes, explicit reuse, owned overwrite, partial groups, constants, wrong shapes and wrong contexts |
| Scheduling | Portable ownership simulation plus every active device slot, repeated preserved inputs, Boolean points, hybrid cutoffs, disjoint early and tail combinations and scratch capacities |
| Equality | Empty, Boolean and random points, every weight, sum one, CPU one-product control |
| Conversion | All columns, both access policies and directions, seeded round trips, zero, one, addition, multiplication, inversion and compatible embeddings |
| Timing | All six Criterion IDs listed and dry-run, matrix smoke test, every recorded matrix output checked outside the timer |

The reference, products and windows implementers cross-checked arithmetic. Reviewers outside the owning implementation also checked the consuming addresses, barriers, separate scratch capacities, strided gather, map cache policy, checked indices, completion and Rust mappings. One review tightened the parameter pointer and alignment guards. Another required a separate result allocation in both C1 paths. The review also added a static 512-slot tail bound, fallible reservations for large output payloads, and matching pooled-input behavior for the allocation comparison.

Only explicit Metal methods dispatch. They do not retry failed operations on the CPU. Short metadata vectors, runtime framework allocations and independent CPU reference allocations are outside the recoverable large-result reservation checks. Command failure propagation is checked by inspection of the completed-status gate. No invalid GPU address or deliberate device fault was submitted. A separate [schedule report](003-schedules.md) explains the hazards and test coverage. The source inspection and differential tests are not a formal proof or a timing-side-channel audit.

```sh
cargo fmt --all
cargo fmt --all -- --check
cargo check --workspace
cargo check --workspace --all-targets
cargo test --workspace
RUSTDOCFLAGS="-D missing_docs -D warnings" cargo doc --workspace --no-deps
MTL_DEBUG_LAYER=1 cargo test -p kyet-metal -- --ignored --nocapture --test-threads=1
```
