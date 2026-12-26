"""Compare the staged reference and optimized library using the workspace recorder."""

import argparse
import csv
import json
import statistics
import subprocess
import sys
from pathlib import Path

BASE = "ef8b9167b0b1278fcb60a0ec3ed7eb5c8233a080"
NEW = "3813da76f7cea0848fdf27710bd39748f5db42fd"
FILTER = r"^ntt/|^field/kyet-(quadratic128|tower128)/(mul|mul_chain)$|^mle/(tower128|quadratic128)/fold_in_place/16$"
PAIRED = "779dabd50327ef70799ec7609721cdda2b16debd"
BINARY64_FILTER = r"^ntt/binary64/|^ntt/workflow/(batch8|extend4|evaluate|interpolate|padded4)/"
OPTIONS = ["--warm-up-time", "0.08", "--measurement-time", "0.25",
           "--sample-size", "15", "--nresamples", "5000"]


def record(directory, root, name, revision, selection):
    """Run the exact checkout, retaining completed matches when resuming."""
    path = root / name / "run.json"
    if not path.exists():
        head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=directory, text=True).strip()
        if head != revision or subprocess.check_output(["git", "status", "--short"], cwd=directory):
            raise ValueError(f"{directory} must be a clean checkout of {revision}")
        subprocess.run([sys.executable, "benches/record.py", "--root", root, "--run", name,
                        "--filter", selection, *OPTIONS], cwd=directory, check=True)
    data = json.loads(path.read_text())
    if data["source"] != {"revision": revision, "status": ""} or data["filter"] != selection:
        raise ValueError(f"{path} differs from the requested comparison")
    return data


def main():
    """Alternate revision order, verify each pair and summarize paired ratios."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ["baseline", "candidate", "root"]:
        parser.add_argument(key, type=Path)
    parser.add_argument("--paired-kernel", action="store_true",
                        help="compare the optimized scalar and paired Binary64 kernels")
    args = parser.parse_args()
    base, candidate, selection = (NEW, PAIRED, BINARY64_FILTER) if args.paired_kernel else (BASE, NEW, FILTER)
    root = args.root.resolve()
    root.mkdir(exist_ok=True, parents=True)
    runs = []
    for trial in range(1, 4):
        before, after = f"before-{trial}", f"after-{trial}"
        order = [(args.baseline, before, base), (args.candidate, after, candidate)]
        for cwd, name, revision in (order if trial % 2 else reversed(order)):
            print(f"Recording {name}", flush=True)
            data = record(cwd, root, name, revision, selection)
            # Store a compact copy of the complete manifest and raw samples.
            (root / f"{name}.json").write_text(json.dumps(data, separators=(",", ":"))+"\n")
        report = root / f"pair-{trial}.tsv"
        with report.open("w") as out:
            subprocess.run([sys.executable, "benches/report.py", "--root", root, "--run", after,
                            "--against", before], cwd=args.candidate, stdout=out, check=True)
        with report.open() as handle:
            runs.append({r["benchmark"]: r for r in csv.DictReader(handle, delimiter="\t")})
    if any(run.keys() != runs[0].keys() for run in runs):
        raise ValueError("the measured case sets differ")
    with (root / "summary.tsv").open("w") as out:
        writer = csv.writer(out, delimiter="\t", lineterminator="\n")
        writer.writerow(["case", "baseline_ns", "candidate_ns", "speedup", "min_ratio", "max_ratio"])
        for case in sorted(runs[0]):
            old = [float(r[case]["baseline_filtered_ns"]) for r in runs]
            new = [float(r[case]["filtered_ns"]) for r in runs]
            ratios = [a / b for a, b in zip(old, new, strict=True)]
            writer.writerow([case, *[f"{v:.4f}" for v in
                             [statistics.median(old), statistics.median(new), statistics.median(ratios),
                              min(ratios), max(ratios)]]])


if __name__ == "__main__":
    main()
