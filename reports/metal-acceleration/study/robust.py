"""Evaluate confirmation cases with both CPU kernels and without sample filtering."""
import csv
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path("benches").resolve()))
from metal_summary import read_samples


def summarize(root, stem):
    """Report treatment medians within each process and the faster of two controls."""
    data = [read_samples(root / f"{stem}-{i}.tsv")[1] for i in range(1, 9)]
    assert len(data[0]) == 103 and all(d.keys() == data[0].keys() for d in data)
    med = statistics.median

    def times(prefix, name):
        key = prefix + "/" + name
        return [med(t for i, (t, _) in d[key].items() if i) / 1000 for d in data]

    print("case\tcontrol\tnew\tcontrol_us\tnew_us\tmin_ratio\tmedian_ratio\tmax_ratio\twins\tabove_10\t" +
          "\t".join(f"ratio{i}" for i in range(1, 9)))
    for prefix in sorted({k.rsplit("/", 1)[0] for k in data[0]}):
        if prefix.startswith("densecheck"):
            pairs = [("cpu", "tables"), ("cpu-split-k8", "tables"),
                     ("trial-drop", "tables"), ("trial-release", "tables"),
                     ("trial-drop", "default-drop"), ("trial-resident", "default-resident")]
        elif prefix.startswith("mapcheck"):
            pairs = [("cpu", "default"), ("fresh", "default"), ("pooled", "default")]
        else:
            pairs = [("cpu", "default"), ("panels", "default"), ("faster", "default"),
                     ("wide", "default")]
        for base, new in pairs:
            if prefix+"/"+new not in data[0] or (base=="wide" and prefix.startswith("fresh")):
                continue
            if base == "faster":
                control = list(map(min, times(prefix, "cpu"), times(prefix, "panels")))
            else:
                control = times(prefix, base)
            candidate = times(prefix, new)
            ratios = [a / b for a, b in zip(control, candidate)]
            values = [prefix, base, new, med(control), med(candidate), min(ratios),
                      med(ratios), max(ratios), sum(x > 1 for x in ratios),
                      sum(x > 10 for x in ratios), *ratios]
            print("\t".join(f"{x:.5f}" if isinstance(x, float) else str(x) for x in values))


if __name__ == "__main__":
    summarize(Path(sys.argv[1]), sys.argv[2] if len(sys.argv) > 2 else 'confirm')
