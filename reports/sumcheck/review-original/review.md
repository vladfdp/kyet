# Independent review measurements before the follow-up

All observations use clean commit `decfd7104923b4f6349e72f005dcb94427adeb53` on an eight-core Apple M1 with macOS 26.6.2 arm64, rustc and Cargo 1.92.0, default release optimization and no extra Rust flags. Each measurement held the shared machine's exclusive timing lock. This is a fixed historical comparison of paths available at one commit. Use the subsequent matched comparisons to evaluate changes to those paths.

## What the measurements establish

- **Unused gates.** Two extension inputs, ten variables, output `A + B`. The two independent chains of nine squarings reach degree 512. The dead multiplication alone costs 513² × 1,023 = 269,221,887 products in the full scan. Automatic and scheduled proofs on the same 22 gates and an automatic proof on the three live gates returned identical messages and ordered evaluations. The separately timed prover includes initialization, folds, retained messages, finish and destruction. It excludes claim acquisition, verification and independent openings. The [exact probe](dead.rs) warms and checks each arm, then alternates forward and reverse order across six repeats. Each automatic full block contains one proof and each other block contains 256. The table shows medians of normalized block times without trimming. This deliberately extreme circuit isolates unnecessary work.
- **Claim acquisition.** The 18 ordinary product rows compare a typed separate sum followed by a known-claim prover (A) with combined first-message preparation (B). Match the same seeded shape and size after removing the `claimscan_` prefix only. B won 12 cases in both orders, lost square/8 twice and changed direction on five, including all three plain product sizes. Product and square use Binary64 inputs, cubic uses three Binary64 columns, extension uses three Quadratic128 columns, mixed and permuted use one F2, one Binary64 and one Quadratic128 column.
- **Equality.** Two extension columns and a public point. A includes creating the full equality column. B uses split weights. Both include claim preparation. B won all four sizes in both orders.
- **Workers.** Three Binary64 columns at 20 variables, with claim preparation. The ordinary four-worker setting disabled automatic typed scans at this revision. Explicit four-worker SIMD with 2,048 pairs per worker beat serial in both orders. The generic worker timings varied substantially between orders.
- **Offset.** A adds the extension generator to the mixed cubic, B uses that same cubic alone. Every input and challenge matches. These are elapsed-time ratios across two related expressions. They do not predict the speedup of a code change. The two repeated runs keep the same within-run case order.

## Median time per invocation

Criterion numbers show both repeats in chronological order. Each ratio divides A by B. The last component of ordinary and equality labels is the number of variables. Offset tests use 18 variables.

| Pair or case | A µs | B µs | A ÷ B |
| --- | ---: | ---: | ---: |
| Unused gates, automatic / scheduled | 570577.875 | 23.448 | 24334.178× |
| Unused gates, automatic / compact | 570577.875 | 23.336 | 24450.609× |
| cubic/total/12 | 51.433 / 55.382 | 48.649 / 51.105 | 1.057× / 1.084× |
| cubic/total/16 | 793.062 / 855.535 | 754.344 / 780.756 | 1.051× / 1.096× |
| cubic/total/8 | 4.499 / 4.748 | 4.280 / 4.524 | 1.051× / 1.049× |
| extension/total/12 | 90.869 / 101.892 | 75.544 / 78.416 | 1.203× / 1.299× |
| extension/total/16 | 1469.094 / 1527.583 | 1180.546 / 1346.241 | 1.244× / 1.135× |
| extension/total/8 | 6.971 / 8.053 | 6.026 / 6.111 | 1.157× / 1.318× |
| mixed/total/12 | 66.620 / 57.626 | 53.732 / 59.888 | 1.240× / 0.962× |
| mixed/total/16 | 947.004 / 945.038 | 822.383 / 917.677 | 1.152× / 1.030× |
| mixed/total/8 | 5.714 / 4.992 | 4.874 / 4.834 | 1.172× / 1.033× |
| permuted/total/12 | 55.790 / 61.679 | 53.701 / 53.766 | 1.039× / 1.147× |
| permuted/total/16 | 854.824 / 946.083 | 825.003 / 821.644 | 1.036× / 1.151× |
| permuted/total/8 | 4.921 / 5.696 | 4.709 / 4.844 | 1.045× / 1.176× |
| product/total/12 | 22.324 / 22.367 | 21.545 / 24.664 | 1.036× / 0.907× |
| product/total/16 | 341.956 / 352.579 | 324.617 / 374.286 | 1.053× / 0.942× |
| product/total/8 | 2.432 / 2.412 | 2.349 / 2.596 | 1.036× / 0.929× |
| square/total/12 | 14.768 / 15.809 | 14.545 / 16.475 | 1.015× / 0.960× |
| square/total/16 | 217.804 / 247.536 | 213.977 / 246.879 | 1.018× / 1.003× |
| square/total/8 | 1.879 / 2.031 | 1.890 / 2.062 | 0.994× / 0.985× |
| equality/total/12 | 96.318 / 109.332 | 79.441 / 79.979 | 1.212× / 1.367× |
| equality/total/16 | 1504.641 / 1708.113 | 1189.602 / 1232.208 | 1.265× / 1.386× |
| equality/total/18 | 6160.688 / 6840.396 | 4738.430 / 4750.694 | 1.300× / 1.440× |
| equality/total/8 | 7.240 / 7.281 | 6.526 / 6.640 | 1.109× / 1.097× |
| serial / generic4 | 12292.438 / 12244.541 | 12886.583 / 17539.104 | 0.954× / 0.698× |
| serial / SIMD4 | 12292.438 / 12244.541 | 6193.270 / 5957.583 | 1.985× / 2.055× |
| offset / plain claim | 4860.208 / 4850.014 | 168.742 / 167.425 | 28.803× / 28.968× |
| offset / plain total | 19433.458 / 19410.687 | 3361.651 / 3354.541 | 5.781× / 5.786× |

## Records and scope

[Metadata](metadata.json) includes the host, compiler, per-run modes and exact filters, harness and manifest hashes, seeds, original record checksums and data checksums. The [Criterion TSV](criterion.tsv) has one line per original case with its original ID, the common iteration count per batch and all 15 elapsed times in nanoseconds. Each sample cost is elapsed time divided by iterations. The file preserves raw medians, filtered medians and retained counts. Filtering uses the inclusive quartiles with outer fences at three interquartile ranges. The [probe TSV](dead.tsv) records its original blocks in execution order. Mode 0 used automatic dispatch on the wide circuit, mode 1 scheduled the same circuit with specialized squaring and mode 2 used automatic dispatch on the compact circuit.

Runs `review4-0` through `review4-7` use the default features. Runs `review4-8` through `review4-15` enable `kyet-sumcheck/parallel`. Each cohort runs four benchmark selections and then their reverse. Runs 1/0 and 6/7 give the ordinary A/B pairs. Runs 2/3 and 5/4 give the equality pairs. The worker runs are 8/9/10 and 15/14/13 for serial, generic and explicit typed workers. Runs 11 and 12 contain both offset cases. Short Criterion windows of 45 ms warmup, 160 ms measurement target and 1,000 resamples make these spot checks. Small differences need longer confirmation.

The total-proof timers include allocations, conversions, claim preparation, rounds, folds, terminal checks and teardown. Inputs, challenges and independent openings are prepared separately. Claim-only measures just the claim scan. Dense folded columns occupy `8 × 2^n` bytes per input, excluding the originals, scratch and verifier state. In the 20-variable three-base case the original columns plus retained folds occupy 48 MiB. The 18-variable mixed case occupies 12.25 MiB. Dense equality at 18 variables occupies 18 MiB, or 12 MiB of columns with split equality plus its weights. These are payload estimates. The synthetic unused-gate experiment uses two 16 KiB original columns and two 8 KiB folded columns plus gate scratch and messages.

## Verification and replay

From this archive directory run `python3 -B verify.py`. The verifier reconstructs every original Criterion JSON file byte for byte from the compact tables and shared settings, checks all SHA-256 digests, verifies filters and run coverage, and recomputes every table row. If the original recordings are available, pass `--raw` with the directory holding all `review4-*` runs. The probe's recorded compiler arguments use workspace-relative paths and a normalized temporary output name.

Save the archive path as `ARCHIVE`, then use a clean checkout of the exact measured revision with cached dependencies and the recorded toolchain. Hold the exclusive benchmark lock throughout timing. Inspect the emitted commands and run them in order using unused output names.

```sh
export ARCHIVE="$PWD"
# From the clean historical workspace root
python3 -B "$ARCHIVE/verify.py" --commands
```

Replay the standalone probe from that same workspace root with the archived Rust source and current Cargo artifact names.

```sh
python3 -B - <<'PY'
import json, os, subprocess as sp, tempfile
from pathlib import Path
archive = Path(os.environ["ARCHIVE"])
meta = json.loads((archive / "metadata.json").read_text())
assert sp.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == meta["revision"]
assert not sp.check_output(["git", "status", "--porcelain"])
args = []
for line in sp.check_output(meta["dead"]["build"], text=True).splitlines():
    event = json.loads(line)
    if event.get("reason") != "compiler-artifact":
        continue
    name = event["target"]["name"]
    for path in event["filenames"]:
        if name.startswith("kyet_") and path.endswith(".rlib"):
            args.extend(["--extern", f"{name}={path}"])
assert len(args) == 6
with tempfile.TemporaryDirectory(dir="target") as folder:
    binary = folder + "/review4"
    sp.run(["rustc", "-", "--edition=2024", "-Copt-level=3",
            "-L", "dependency=target/release/deps", "-o", binary, *args],
           input=(archive / "dead.rs").read_bytes(), check=True)
    sp.run([binary], check=True)
PY
```
