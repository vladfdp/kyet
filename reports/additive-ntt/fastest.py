#!/usr/bin/env python3
"""Find the lowest warm median time per matched operation across every second-round build."""

import csv
from collections import defaultdict
from pathlib import Path
import sys


def load_runs(folder):
    """Retain every timed implementation with its source suite and build."""
    groups = defaultdict(lambda: defaultdict(list))
    for path in sorted(folder.glob("*-times.tsv")):
        suite = path.name.removesuffix("-times.tsv")
        with path.open() as stream:
            for row in csv.DictReader(stream, delimiter="\t"):
                shape = (row["representation"], *(int(row[k]) for k in ("bits", "log_rows", "width", "shifted")))
                trial = (float(row["median_ns"]), row["runner"], row["profile"], suite)
                role = row["role"]
                if role not in {"peer", "local"} or trial[0] <= 0:
                    raise ValueError(f"{path} invalid timing {row}")
                groups[shape][role].append(trial)
                if role == "local" and row["runner"] in {"kyet", "kyet-public", "prepared"}:
                    groups[shape]["library"].append(trial)
    return groups


def main():
    """Compare fastest measured builds, with library-only results shown separately."""
    root = Path(__file__).resolve().parent
    groups = load_runs(root / "challenge")
    if not groups:
        raise ValueError("no peer captures")
    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    header = ["coordinates", "bits", "log_rows", "width", "shifted"]
    for role in ["peer", "local", "library"]:
        header += [role + suffix for suffix in ("_ns", "_method", "_profile", "_suite")]
    out.writerow([*header, "fastest_ratio", "library_ratio"])
    for key, roles in sorted(groups.items()):
        peer, local, library = (min(roles[k]) for k in ("peer", "local", "library"))
        out.writerow([*key, *peer, *local, *library,
                      round(peer[0]/local[0], 5), round(peer[0]/library[0], 5)])


if __name__ == "__main__":
    main()
