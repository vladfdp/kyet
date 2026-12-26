"""Rebuild paired ratios, validate both orders and select confirmation cases."""

import csv
from collections import defaultdict
from pathlib import Path
from statistics import median
import sys


def parse(path, reverse):
    """Read one pass and check the sample numbers and control ordering."""
    data = defaultdict(list)
    with path.open() as handle:
        for record in csv.DictReader(handle, delimiter="\t"):
            row = {k:int(v) for k,v in record.items()}
            key = tuple(row[k] for k in ("bits", "method", "radix", "tile", "unroll", "eager"))
            assert row["bits"] in (64,128) and row["log_n"] == 20
            assert row["rev"] == reverse and row["sample"] == len(data[key])
            assert row["first"] == reverse ^ (row["sample"] % 2)
            assert all(row[k] > 0 for k in ("setup_ns", "base_setup_ns", "candidate_ns", "baseline_ns"))
            data[key].append(row)
    for field in (64,128):
        assert len({v[0]["base_setup_ns"] for k,v in data.items() if k[0] == field}) == 1
    return data


def aggregate(folder, phase, profile):
    """Produce one row per campaign, build and schedule."""
    a,b = [parse(folder / f"{phase}-{profile}-{i}.tsv", i) for i in (0,1)]
    assert list(a) == list(reversed(b))
    if phase == "screen":
        assert len(a) == 624
    else:
        selected = set((folder / "selected.txt").read_text().strip().split(","))
        assert {encode(k) for k in a} == selected
    assert len({len(v) for block in (a,b) for v in block.values()}) == 1
    output = {}
    for key in a:
        rows = a[key]+b[key]
        ratios = sorted(row["baseline_ns"]/row["candidate_ns"] for row in rows)
        half = len(ratios)//2
        assert len({r["bytes"] for r in rows}) == 1
        for group in (a[key],b[key]):
            assert len({r["setup_ns"] for r in group}) == 1
        stat = [len(rows), rows[0]["bytes"], median(r["setup_ns"] for r in rows),
                median(r["baseline_ns"] for r in rows), median(r["candidate_ns"] for r in rows),
                median(ratios), median(ratios[:half]), median(ratios[half:])]
        output[key] = stat
    return output


def encode(key):
    """Encode the six schedule coordinates consumed by PMULL_CASES."""
    return "-".join(map(str,key))


def write(folder, phase, profiles):
    """Write all validated medians and, on screen, select by absolute time."""
    best = set()
    with (folder / f"{phase}-summary.tsv").open("w") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow("profile bits method radix tile unroll eager pairs bytes setup_ns baseline_ns candidate_ns ratio q1 q3".split())
        for profile in profiles:
            data = aggregate(folder,phase,profile)
            for key,stats in sorted(data.items()):
                writer.writerow([profile,*key,*[round(x,6) for x in stats]])
            for bits in (64,128):
                keys = [k for k in data if k[0] == bits]
                keys.sort(key=lambda k:(data[k][4],k))
                best.update(keys[:6])
                best.add((bits,0,2,12,2,0))
                print(profile,bits,*(f"{encode(k)}={data[k][4]/1e6:.4f}ms/{data[k][5]:.3f}x" for k in keys[:6]))
    if phase == "screen":
        (folder / "selected.txt").write_text(",".join(encode(k) for k in sorted(best))+"\n")


if __name__ == "__main__":
    write(Path(sys.argv[1]),sys.argv[2],sys.argv[3:] or ["standard","thin1"])
