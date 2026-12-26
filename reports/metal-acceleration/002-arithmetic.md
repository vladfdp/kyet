# 002 · Field arithmetic and access policy

[Tracker](experiments.md) · [Device reference](001-reference.md) · [Timing protocol](004-measurements.md) · [Mixed folds](005-fold.md)

## From serial reduction to independent subproducts

The [reference](../../crates/metal/shaders/reference.metal) at 2382e5a selects each coefficient by a mask, shifts by one and reduces the top bit by 0x1b. Its two limb widths use the same eight bytes. The paired-uint path carries bit 31 into the second limb, while the ulong path performs full-width shifts. These source-level differences alone cannot establish instruction throughput.

At ac7ba94 the [alternative](../../crates/metal/shaders/karatsuba.metal) partitions each 32-bit operand into four residues modulo four using shifted 0x11111111 masks. For each of 16 integer products, contributions to a particular coefficient start four bits apart from its neighbors. At most eight contributions fit in a four-bit slot. Keeping the aligned low bit of each slot in both integer halves recovers parity. The high half comes from mulhi. This is the [spaced-bit multiplication technique](https://bearssl.org/constanttime.html) applied before field reduction.

Write the two 32-bit limbs of each polynomial as a₀,a₁ and b₀,b₁. Compute low and high products and the product of the two limb XORs. XORing low and high out of that last product leaves the cross term shifted by 32. The three subproducts need 48 integer product pairs in the source. The raw high half folds by the degree-64 modulus. Folding its at-most-four overflow bits first also handles bit 127. Live intermediates grow, while independent subproducts shorten serial dependence. No register or occupancy counts were available.

The extension identity Y² = 1 + xY gives constant ac + bd and linear (a+b)(c+d) + (ac+bd) + xbd. The product probe saved seven 16-byte slots per input pair for inspection. GPU partial, unreduced, reduced and quadratic outputs agreed for 36 edge cases, 16,384 one-hot pairs and 1,000 seeded pairs. The portable differential test also checked all 4,096 base monomial pairs against polynomial long division. Independent review checked cross-limb placement and 0x1b overflow.

## Fixed challenges

At ce5d1b2 the [four-bit shader](../../crates/metal/shaders/window.metal) uses one reduced table per challenge, storing r times the nibble polynomial times X^(4j) in row j. The row omits the factor X^(4kg) of group g. Starting with the high group and multiplying the accumulator by X^(4k) between groups restores exactly those omitted factors. The last XOR adds the left base element only to the constant coordinate.

| k | Map bytes | Lookups | Advances | Power per advance |
| ---: | ---: | ---: | ---: | --- |
| 1 | 256 | 16 | 15 | X⁴ |
| 2 | 512 | 16 | 7 | X⁸ |
| 4 | 1,024 | 16 | 3 | X¹⁶ |
| 8 | 2,048 | 16 | 1 | X³² |
| 16 | 4,096 | 16 | 0 | none |

Building a map holds both the Rust words and their uploaded copy. The fixed-access scan visits 16 entries per digit. The public shuffle variant loads one entry per lane with fixed addressing and selects one of the first 16 lanes using four scalar shuffles. The host checks width, rounds up the grid, feeds inactive logical positions zeros and guards stores. The M1 ran this path at width 32, including partial final groups. The runtime compiler rejected a mixed scalar and vector grid declaration during development. Using scalar grid parameters throughout fixed it. Without instruction inspection the shuffle remains public-only. Indexed maps require public differences even for public challenges. There is no constant-time claim.

Every digit at all 16 positions, high-bit reduction, two-table vectors, zero, one, generator and changing challenges passed comparison with CPU folds. An independent portable control checked 64- and 128-column scans, full positional four-bit and byte maps, and equality complements for eight challenges and 128 seeded examples per width. The full-width fixed and byte challenge maps are controls outside the five mixed shader variants. Direct Binary128 multiplication and retained bit-plane layouts remain future alternatives.

The compared pipelines at f388ba02a54095d8d9f9c54ac50939a62b755096 share one launch wrapper. Work per output is fixed at each chosen setting. Threads with several outputs advance by the grid width to maintain consecutive accesses within each sweep. Repetition feeds the two resulting coordinates back as the next input pair. See the [complete ledger](008-cases.md) for all retained and slower cases.
