#!/usr/bin/env python3
"""Find the lowest median per side for the same full Cantor transform on M1."""

import csv
from pathlib import Path
from typing import NamedTuple

ROOT = Path(__file__).resolve().parent


class Timing(NamedTuple):
    """One summary row with provenance and no rounding before selection."""

    suite: str
    bits: int
    direction: str
    role: str
    profile: str
    workers: int
    runner: str
    samples: int
    ns: float


def read(path):
    """Read an archived tab-separated summary as named columns."""
    with path.open() as stream:
        yield from csv.DictReader(stream, delimiter="\t")


def earlier():
    """Filter out other directions, bases, shifts, widths and field representations."""
    for folder in ("comparison", "final"):
        for path in sorted((ROOT / folder).glob("*-summary.tsv")):
            for r in read(path):
                name = r["external"]
                if name not in ("p3-cantor", "p3-lch") and not name.startswith("binius64-p3-"):
                    continue
                if (r["log_rows"], r["width"], r["shifted"]) != ("20", "1", "0"):
                    continue
                yield Timing(str(path.relative_to(ROOT)), int(r["bits"]), r["op"],
                             "peer", path.stem, int(r["workers"]), name,
                             int(r["pairs"]), float(r["external_ns"]))
    for path in sorted((ROOT / "challenge").glob("*-times.tsv")):
        for r in read(path):
            if (r["role"], r["representation"], r["log_rows"], r["width"], r["shifted"]) != (
                    "peer", "binary", "20", "1", "0"):
                continue
            assert "inverse" not in path.stem
            yield Timing(str(path.relative_to(ROOT)), int(r["bits"]), "forward", "peer",
                         r["profile"], 1, r["runner"], int(r["samples"]), float(r["median_ns"]))


def current(suite):
    """Read either the peer suite or an independent repeat on the same binaries."""
    path = ROOT / f"{suite}-times.tsv"
    for r in read(path):
        if r["role"] == "local" and "screen-" in suite:
            continue  # The early screen predates the final library revision.
        yield Timing(str(path.relative_to(ROOT)), int(r["bits"]), r["direction"],
                     r["role"], r["profile"], int(r["workers"]), r["runner"],
                     int(r["samples"]), float(r["median_ns"]))


def rows(timings, selection, modes):
    """Compute independent minima. These are never paired-ratio estimates."""
    for mode in modes:
        for bits in (64, 128):
            for op in ("forward", "inverse"):
                eligible = [r for r in timings if r.bits == bits and r.direction == op
                            and (mode == r.workers or (mode == "parallel" and r.workers > 1))]
                local, peer = (min((r for r in eligible if r.role == role), key=lambda r: r.ns)
                               for role in ("local", "peer"))
                assert local.ns > 0 and peer.ns > 0
                yield [selection, mode, bits, op, *local[4:], local.suite,
                       *peer[4:], peer.suite, round(peer.ns / local.ns, 6), peer.ns / 5]


def main():
    """Preserve final-suite, held-out and historical comparisons separately."""
    final = [*current("million-peers/serial"), *current("million-peers/parallel")]
    unseen = list(current("million-repeat/unseen"))
    public = [*current("million-public/serial"), *current("million-public/parallel"),
              *current("million-public/fat")]
    archive = [*final, *unseen, *current("million-repeat/seen"),
               *current("million-peers/screen-serial"), *current("million-peers/screen-parallel"),
               *current("million-inline/inline"), *earlier()]
    # Only the shipping library on the local side, all measured controls on the peer side.
    combined = [*public, *(r for r in archive if r.role == "peer")]
    columns = ["profile", "workers", "runner", "samples", "ns", "file"]
    with (ROOT / "million-strongest.tsv").open("w") as stream:
        out = csv.writer(stream, delimiter="\t", lineterminator="\n")
        out.writerow(["selection", "pool", "bits", "direction",
                      *(f"{role}_{col}" for role in ("local", "peer") for col in columns),
                      "unpaired_ratio", "five_x_target_ns"])
        modes = [1, 2, 3, 4, 5, 6, 7, 8, "parallel"]
        out.writerows(rows(final, "bf08864", modes))
        out.writerows(rows(unseen, "unseen", [8]))
        out.writerows(rows(public, "3117957", [1, 8, "parallel"]))
        out.writerows(rows(combined, "all", [1, 8, "parallel"]))


if __name__ == "__main__":
    main()
