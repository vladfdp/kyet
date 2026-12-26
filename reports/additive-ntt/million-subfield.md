# Million-point transforms with split factors and extra coordinates

**The best Binary128 result here was 7.946 ms for 1,048,576 points.** With a 4,096-word tile and an 8 + 10 split of the factor index, pretransposed columns and early XOR accumulation ran 1.207× as fast as the matched library control from [2063da5](https://github.com/vladfdp/kyet/commit/2063da59eb0852d7ff25bd18403829eed0c4ee68). For this Cantor prefix, **9 + 9** gives nearly the same speed with smaller tables. It took 7.954 ms, within 0.11% of the lowest median, and retained 65,568 bytes of factor payload instead of 81,952.

The fastest Binary64 candidate here deferred reduction across the last 12 levels. It took 4.505 ms and beat its matched library control by 1.061×. The direct compact Binary64 kernel lost in every table comparison. Splitting Binary128 into two Binary64 coordinate transforms also lost once both changes of representation were timed.

These serial experiments compare two internal controls on the same host. No method came close to 5× on this workload. Comparing with external implementations or later production revisions requires a separate matched run. All inputs and outputs are full-width, normalized and in natural order. The three experiments checked **22,632 measured complete outputs** plus warm-ups.

## Three ways to change the arithmetic

The input has n = 2²⁰ arbitrary full-field coefficients in [normalized novel order](algorithm.md), one column, with no affine shift. The output has n values in the library's natural point order. All comparisons are single-threaded forwards. A Binary128 input remains a single polynomial even when its implementation uses two coordinate arrays.

### Reuse one pair of short factor tables

The [Lin–Chung–Han basis](https://arxiv.org/abs/1404.3458) uses the normalized subspace polynomials wᵢ. On the fixed Cantor prefix, wᵢ is the i-fold iterate of L(x) = x² + x. Since L(βₖ₊₁) = βₖ, a group j in **any** two-layer pass uses

```text
parent t(j) = sum of βₖ₊₁ for bits k set in j
left   l(j) = sum of βₖ₊₂ for bits k set in j
right  r(j) = l(j) + β₁
```

[The compact implementation](../../crates/polynomial/examples/ntt_million_subfield/compact.rs) reuses the same pair (t, l) across all ten passes. The earlier [split lookup](search.md) built separate rows per layer. Here the flat variant stores one row of 2¹⁸ records. The split variant writes j = a + 2ᵇc with a < 2ᵇ and reconstructs each record by XOR of its entries for a and 2ᵇc. Building either table uses one cumulative change per counter increment. The upper entry stays fixed while streaming a segment of the lower table. Each segment covers the smaller of one low table or the block count at the current level of the tile. The same low table can be reused across tiles.

Both layouts use the [shared reduction formula](split.md) with two independent Binary64 values per register or one Binary128. Let D = X⁶⁴ in the Binary128 polynomial representation. For an input a + bD and multiplier t, compute the two products with the prepared columns t and Dt, then combine their overlapping limbs and reduce. Multiplying by D is linear, so one can either reconstruct t and then derive and transpose the two columns at runtime, or store the transposed columns of the two tables and combine those directly. The arithmetic after column construction is identical.

| Representation | Bytes per record | Flat bytes | Split 9 + 9 bytes |
| --- | ---: | ---: | ---: |
| Binary64, packed | 16 | 4,194,304 | 16,384 |
| Binary128, runtime columns | 32 | 8,388,608 | 32,768 |
| Binary128, prepared columns | 64 | 16,777,216 | 65,536 |

Among these two-table layouts the 9 + 9 split minimizes storage. It reduces 262,144 records to 1,024. The raw byte column also counts one resident β₁ multiplier, 16 or 32 bytes. No transform scratch is allocated. With tile parameter t, the first 20−t levels run on the whole array. Each 2ᵗ-element tile then finishes its t levels locally. The ten paired passes read and write the full coefficient payload once each, except that a zero factor can avoid a write. These are logical accesses. Traffic to main memory depends on cache residency.

### Carry two limbs across several Binary64 levels

[This variant](../../crates/polynomial/examples/ntt_million_subfield/lazy.rs) changes the representation of intermediate values. In Binary64 write D = X⁶⁴ ≡ 0x1b. A 128-bit register (a, b) represents the residue of a + bD. A prepared multiplier stores the canonical words t and Dt. The polynomial

```text
PMULL(a, t) XOR PMULL(b, Dt)
```

represents the product. Its degree is at most 126, so the two-limb representation is closed under the multiply and XOR operations. A butterfly can use two polynomial products, one three-way XOR and an ordinary XOR before any reduction. Normalization is postponed to tile exit. The ordinary variant expands the tile separately and reduces each answer with two folds. The fused variant enters the representation during the first pair of levels when there are at least four levels, then handles two final residues per register lookup using [Lemire and Kaser §4.4](https://arxiv.org/pdf/1503.03465#page=7). [Arm's intrinsic tables](https://arm-software.github.io/acle/neon_intrinsics/advsimd.html) specify PMULL, PMULL2, EOR3 and TBL.

For a T = 2ᵗ-word tile the ordinary upper transform has size n/T and width T. The lower transform uses t/2 paired passes on 16T bytes of additional storage. Its split table contains T/4 + n/T records of 32 bytes apiece. Fusing entry removes one expansion pass at T ≥ 16. The last pass writes canonical Binary64 words to the original slice. Carrying twice the normal word width can cost more than the reductions saved.

### Split one Binary128 transform into two Binary64 transforms

Since L iterated 32 times sends x to x^(2³²) + x, the first 20 Cantor directions belong to the degree-32 subfield, hence also the degree-64 subfield. [The split plan](../../crates/polynomial/examples/ntt_million_subfield/quadratic.rs) checks that the actual Binary128 directions map to exactly (βᵢ, 0) in kyet's chosen Quadratic128 basis, with βᵢ from Binary64. This is stronger than subfield membership. A factor (t, 0) acts by scaling both coordinates by t, so the two ordinary Binary64 transforms and the inverse coordinate map give the required Binary128 output.

Both coordinate changes, including splitting and joining the arrays, are timed. Tile zero uses the old two-layer Binary64 plan. Positive tile sizes use the two-limb variant. The separate register-shuffle map transposes sixteen inputs into byte planes and uses two nibble tables per input and output byte pair. The **public** alternative calls the library's input-indexed byte lookups. Its 64 KiB of static tables in each direction and the row pointers are excluded from the per-plan count. This path requires public coefficients. The register version stores 16 KiB of map data per plan. No method promises constant-time behavior.

The two coordinate buffers together use 16 MiB per plan. Both coordinates share one Binary64 plan and any tile storage, processing the coordinates sequentially. Conversion visits the wide input and two coordinate arrays in both directions. Each array then incurs the entire Binary64 transform cost once.

## Results

All times are medians for one million-point transform. Speedups are medians of the ratios of matching rounds. Where aggregate ratios are given, each configuration has equal weight. The selected tile has 4,096 coefficients and each split table has 512 records in the direct comparisons unless the row states otherwise.

### Scan

[All scan summaries](million-subfield/scan/summary.tsv) cover 66 table configurations per field, ten two-limb tiles and six coordinate choices. The two processes each ran nine measured rounds per method. There are 724 labeled rows and 13,032 individual transform timings. The repeated controls and flat methods share the same arithmetic across different split widths.

| Workload | Field | Control ms | Candidate ms | Speedup |
| --- | --- | ---: | ---: | ---: |
| Flat pairs | Binary64 | 4.5764 | 4.8805 | 0.937× |
| Split pairs | Binary64 | 4.5764 | 4.9292 | 0.929× |
| Redundant limbs | Binary64 | 4.7750 | 4.8451 | 0.986× |
| Redundant, fused entry and exit | Binary64 | 4.7750 | 4.5054 | 1.061× |
| Redundant, fused, whole array | Binary64 | 5.1054 | 5.4569 | 0.910× |
| Runtime, flat | Binary128 | 10.1332 | 8.9138 | 1.137× |
| Runtime, split | Binary128 | 10.1332 | 8.9381 | 1.133× |
| Prepared, flat | Binary128 | 10.1332 | 8.6370 | 1.173× |
| Prepared, split | Binary128 | 10.1332 | 8.5239 | 1.189× |
| Quadratic, public, old kernel | Binary128 | 10.6969 | 22.6266 | 0.468× |
| Quadratic, registers, old kernel | Binary128 | 10.6969 | 26.1877 | 0.404× |
| Quadratic, public, redundant | Binary128 | 10.5021 | 22.2281 | 0.477× |
| Quadratic, registers, redundant | Binary128 | 10.5021 | 26.3180 | 0.400× |

The table group uses log₂ tile sizes 4, 8, 10, 12, 14 and 20 crossed with low-index widths 1, 4, 6, 7, 8, 9, 10, 11, 12, 15 and 17. Pretransposing beat runtime construction at all 66 split settings in Binary128, with a median ratio of 1.047×. Splitting the prepared table itself had a smaller effect on time, winning 23 of 66 cases with a median ratio of 0.995×. Splitting has a reliable benefit in retained storage. In Binary64 the split version lost to its flat counterpart in all 66 cases.

The extra-limb scan uses every even tile exponent from 2 through 20. Fused entry and paired reduction beat the library in five of ten cases. The quadratic scan uses the old kernel plus the ordinary extra-limb kernels at tile exponents 8, 10, 12, 16 and 20. Both mapping strategies lost in all six settings. These are end-to-end outcomes. The experiment does not isolate a time for the maps alone.

### Retest near the best settings

[The tighter retest](million-subfield/tight/summary.tsv) used the same binary with two fresh processes and 15 rounds per method, totaling 6,000 transforms. It covers tile exponents 8, 10, 12 and 14 crossed with low-index widths 7 through 11. Matching the arithmetic across the two layouts helps isolate the effect of storing transposed columns.

| Workload | Field | Control ms | Candidate ms | Speedup |
| --- | --- | ---: | ---: | ---: |
| Split vs flat pairs | Binary64 | 4.8487 | 4.8871 | 0.992× |
| Split vs flat, runtime | Binary128 | 8.4868 | 8.5045 | 0.997× |
| Split vs flat, prepared | Binary128 | 8.2271 | 8.1083 | 1.014× |
| Prepared vs runtime, flat | Binary128 | 8.4868 | 8.2271 | 1.032× |
| Prepared vs runtime, split | Binary128 | 8.5045 | 8.1083 | 1.049× |
| Prepared, split vs library | Binary128 | 9.6408 | 8.1083 | 1.189× |

The 20 split Binary128 cases favored prepared columns by 1.046–1.052×. In the 9 + 9 case above, the prepared full row and split table took about 420 and 3.7 µs to construct. This is the median of two observations for each. The library control dropped from 10.1332 ms in the matching scan case to 9.6408 ms in the retest. The relative ratio stayed near 1.189×, which is why cross-run absolute minima alone would be misleading.

### Adding the input directly to the overlapping products

A follow-up combines the compact tables with the early accumulation idea from [the other PMULL experiment](../../crates/polynomial/examples/ntt_million_pmull/kernel.rs). Write M(v,t) as two overlapping 128-bit polynomials (p,q) whose field value is p + Dq. Including the addend a in the first component as (a,0) before reduction gives the same answer as applying XOR after reduction. The implementation uses EOR3 on a and the two low-column products. It does this for both parent multiplications in the four-word block. The shared first parent contribution is then available for both child rows.

[The follow-up](million-subfield/fold/summary.tsv) compared the two variants head to head on the same 20 Binary128 configurations. It uses two processes with 15 rounds per method, totaling 3,600 transforms. Both variants use the **same split** for each case. The post variant XORs the addend after reduction. The fused variant includes the low addend before reduction. In each case both prepared and runtime versions are present.

| Workload | Field | Control ms | Candidate ms | Speedup |
| --- | --- | ---: | ---: | ---: |
| Fused vs post, runtime | Binary128 | 8.4957 | 8.3045 | 1.023× |
| Fused vs post, prepared | Binary128 | 8.1024 | 7.9538 | 1.018× |
| Prepared vs runtime, fused | Binary128 | 8.3045 | 7.9538 | 1.044× |
| Fused prepared vs library | Binary128 | 9.5932 | 7.9538 | 1.205× |
| Fused prepared vs library, split 8 + 10 | Binary128 | 9.5951 | 7.9455 | 1.207× |

Every one of the 20 cases favored early accumulation, with a median 1.017× benefit for prepared columns and 1.023× for runtime columns. Within the fused pair, preparing the columns still gave 1.042× at the median. Both improvements are small relative to the complete transform. Differences among the closest choices of split width are smaller still.

## Measurement and correctness

The [pinned experimental source](https://github.com/vladfdp/kyet/commit/640c08121a6e06cb6abfb0aba2320c52c218f4f2) contains the [driver](../../crates/polynomial/examples/ntt_million_subfield/bench.rs). It ran on an Apple M1 MacBook Air with 8 GiB, macOS 26.6.2, Rust 1.92.0 and LLVM 21.1.3, `aarch64-apple-darwin`. It used the ordinary Cargo release profile and default target features, with one thread and no affinity or frequency lock. Other planned heavy runs paused. The timings are observations on this host. A small difference may not persist across builds.

The legacy control is the [compact two-layer plan](../../crates/polynomial/examples/ntt_split/plan.rs) in [29bd5db](https://github.com/vladfdp/kyet/commit/29bd5dbb90c9203b70baff24879d9a6119693f80), using the 12-bit tile. It stores separate rows of parent and left factors and uses the same reduction-sharing identity as the new direct kernels. Its code was unchanged in [2063da5](https://github.com/vladfdp/kyet/commit/2063da59eb0852d7ff25bd18403829eed0c4ee68), the actual workspace library source for this experiment. The additional library control calls [prepare_radix4](../../crates/polynomial/src/additive/binary.rs) on the same Cantor domain and times the resulting serial forward method. An ordinary [library forward transform](../../crates/polynomial/src/additive.rs) without preparation gives the reference output. The benchmark links all candidates and the controls in one executable. The inputs are synthetic. Starting at `0x5baffed59c855374`, a 64-bit xorshift uses consecutive left-13, right-7 and left-17 updates. It emits two words per coefficient, low first. The upper word is dropped for Binary64, and the first two coefficients are overwritten by zero and all ones.

The scan and retest ran from 10:34:11 to 10:37:16 UTC on December 26, 2026. The addend comparison ran from 10:37:32 to 10:38:10 UTC. Its script compiled the two crates directly with stable Rust, optimization enabled, default target settings and no optional features. All ratios in that comparison use its own controls.

One case is a group at a fixed width, tile size and factor split. Each call starts on a fresh warm copy. One warm-up per method precedes the measured rounds, rotating method order by one each round. The second process reverses the order of the fields and of the cases within each group. It also reverses method order in every matching round. Every output word is checked after every call, including warm-ups. Each logged observation is exactly one complete transform. Input reset, output checks, allocation and plan construction are outside the measured region. Construction is timed separately once per instance. Setup times are repeated metadata in the raw rows. The legacy and library instances are shared across cases. The two redundant-limb methods share their plan within each tile size. Setup comparisons therefore have far fewer independent observations.

The driver retains input, expected output and one work array in addition to the competing plans in the current group. The plans coexist. All groups include the two controls. The direct group compares them with both flat and split tables for each representation. The lanes group adds the two redundant-limb methods. The quadratic group holds both sets of coordinate buffers. The borrowed library control reports payload as NA because it has no public size accessor. Its setup excludes the already existing domain. Reported payload bytes exclude vector metadata, allocator rounding, static maps and benchmark copies.

The tests cover every admissible even tile and split point in the direct kernel at dimensions 4 through 13, including odd dimensions that leave an initial XOR layer. Separate tests check the redundant residue identity, all columns of the quadratic maps and every normalized basis function on 64 points against literal products over the defining subspaces. No optimized field pointer casts are needed. The standalone Cargo example enables the kernels only on Apple AArch64 with AES and NEON. The temporary addend experiment assumes this target. The only array loads and stores through pointers in the matrix conversion operate on complete fixed-size word groups.

### Reproduce

Run from the root of a checkout containing this report on an Apple AArch64 host with AES and NEON. Use the archived sources to reproduce the measurements even if later revisions changed the library. The generated benchmark output stays under `$out`. The archived reducer used blank cells for inapplicable ratios. The commands below use the published reducer and its updated [checksum manifest](million-subfield/inputs.sha256) for all three summaries. This marks those cells `NA` without changing the timing data or any numeric results.

```sh
set -eu
unset RUSTFLAGS CARGO_ENCODED_RUSTFLAGS
dir=reports/additive-ntt/million-subfield
out=$(mktemp -d)
git archive 640c08121a6e06cb6abfb0aba2320c52c218f4f2 Cargo.toml Cargo.lock crates "$dir" | tar -xf - -C "$out"
cp "$dir/reduce.py" "$dir/inputs.sha256" "$out/$dir/"
(
    cd "$out"
    shasum -a 256 -c "$dir/inputs.sha256"
    cargo test --locked --release --example ntt_million_subfield
    cargo build --locked --release --example ntt_million_subfield
    sh "$dir/collect.sh" "$out/scan" scan 9
    sh "$dir/collect.sh" "$out/tight" tight 15
)
sh "$dir/fold.sh" "$out/fold"
```

[The collector](million-subfield/collect.sh) preserves both raw orders. [The reducer](million-subfield/reduce.py) reconstructs the expected grid and every method position, rejects missing, duplicate or unpaired timings and checks the metadata. It reports pooled medians and interpolated quartiles, separate per-pass medians, and medians of within-round ratios. Ratios above one favor the method in the row. The `vs_flat` column compares the same layout without splitting. The `vs_runtime` column compares the same split choice with columns built at runtime. No sample is filtered or downweighted.

[The addend builder](million-subfield/fold.sh) extracts the pinned source again. [The generator](million-subfield/fold.py) preserves a copy of the original kernel and creates the fused variant, matching controls and reducer in that temporary directory. In these results `vs_post` compares the two positions of the addend. All four Rust example tests passed in both builds. Strict Clippy passed for the archived example.

To check the published summaries from their raw timings without rebuilding or rerunning the benchmark, use the following commands.

```sh
set -eu
dir=reports/additive-ntt/million-subfield
out=$(mktemp -d)
git archive 640c08121a6e06cb6abfb0aba2320c52c218f4f2 crates/polynomial/examples/ntt_million_subfield.rs \
    crates/polynomial/examples/ntt_million_subfield | tar -xf - -C "$out"
python3 -B "$dir/fold.py" "$out"
for group in scan tight fold
do
    rounds=15
    grid=tight
    reducer="$dir/reduce.py"
    if [ "$group" = scan ]; then rounds=9; grid=scan; fi
    if [ "$group" = fold ]; then reducer="$out/$dir/reduce.py"; fi
    python3 -B "$reducer" --grid "$grid" --rounds "$rounds" \
        "$dir/$group/a.tsv" "$dir/$group/b.tsv" > "$out/$group.tsv"
    cmp "$dir/$group/summary.tsv" "$out/$group.tsv"
done
```

| Captures | First process | Reverse process | Summary |
| --- | --- | --- | --- |
| Scan | [A](million-subfield/scan/a.tsv) | [B](million-subfield/scan/b.tsv) | [724 rows](million-subfield/scan/summary.tsv) |
| Retest | [A](million-subfield/tight/a.tsv) | [B](million-subfield/tight/b.tsv) | [200 rows](million-subfield/tight/summary.tsv) |
| Addend | [A](million-subfield/fold/a.tsv) | [B](million-subfield/fold/b.tsv) | [120 rows](million-subfield/fold/summary.tsv) |
