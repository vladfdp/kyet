"""Check Binary64 finalists across compiler targets and coset shifts on Apple Silicon."""

import argparse
import subprocess
import time
from pathlib import Path

from run import measure, save


BUILDS = {
    "default": [],
    "native": ["-C", "target-cpu=native"],
    "portable": ["-C", "target-feature=-aes"],
}
BUILD_ROOT = Path("target/ntt-search-flags")
CANDIDATES = ("407", "1330", "1360", "1438", "1660", "1720", "1722", "1774")


def build():
    """Compile the field and the standalone harness with matching rustc flags."""
    for name, flags in BUILDS.items():
        directory = BUILD_ROOT / name
        directory.mkdir(parents=True, exist_ok=True)
        field = directory / "libkyet_field.rlib"
        compiler = ["rustc", "--edition=2024", "-O", *flags]
        subprocess.run(
            [*compiler, "--crate-name=kyet_field", "--crate-type=rlib",
             "crates/field/src/lib.rs", "-o", field],
            check=True,
        )
        harness = [
            *compiler, "--extern", f"kyet_field={field}",
            "crates/polynomial/examples/ntt_search.rs",
        ]
        subprocess.run([*harness, "-o", directory / "search"], check=True)
        subprocess.run([*harness, "--test", "-o", directory / "tests"], check=True)
        subprocess.run([directory / "tests"], check=True)


def bench(directory):
    """Alternate build and shift order and write all samples in one table."""
    directory.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    rows = []
    builds = list(BUILDS)
    for i, seed in enumerate([4021, 4022, 4023]):
        sizes = [12, 16] if i % 2 == 0 else [16, 12]
        for j, name in enumerate(builds[i:] + builds[:i]):
            program = BUILD_ROOT / name / "search"
            for zero in [bool((i + j) % 2), not (i + j) % 2]:
                for log_n in sizes:
                    batch = measure(log_n, 15, seed, CANDIDATES, program, zero)
                    rows.extend(
                        {"build": name, "zero": int(zero), "seed": seed, **row}
                        for row in batch
                    )
            print(f"{time.monotonic()-start:.1f} s, {seed=}, {name=}", flush=True)
    save(directory / "flags.tsv", rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--build", action="store_true")
    parser.add_argument("--measure", type=Path)
    args = parser.parse_args()
    if args.build:
        build()
    if args.measure:
        bench(args.measure)
