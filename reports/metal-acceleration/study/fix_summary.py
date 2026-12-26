"""Reproduce the original and the process-level paired summaries from exported data."""

import collections
import json
from pathlib import Path
import statistics
import sys

sys.path.insert(0, str(Path("benches").resolve()))
from report import check_compatibility, summarize

med = statistics.median

def compare(data):
    """Emit the process medians and the paired order-statistic interval for 12 pairs."""
    by_key = collections.defaultdict(list)
    assert len(data["runs"]) == 24
    for a,b in zip(data["runs"][::2], data["runs"][1::2]):
        order = a["order"]
        assert order == b["order"] == a["name"][-1] + b["name"][-1]
        if order == "ba":
            a, b = b, a
        cohort, number, _ = a["name"].split("-")
        assert b["name"] == f"{cohort}-{number}-b"
        check_compatibility(data, data, b["samples"], a["samples"])
        base = summarize(a["samples"])
        for case, (raw, filt, kept, _, _) in sorted(summarize(b["samples"]).items()):
            ref_raw, ref, ref_kept, _, _ = base[case]
            by_key[cohort, case].append((order,ref,filt))
            yield [cohort, number, order, case, ref_raw, ref, ref_kept, raw, filt, kept, 100*(filt/ref-1), ref/filt]
    for (cohort, case), rows in by_key.items():
        assert len(rows)==12
        q = sorted(b/a for _,a,b in rows)
        order = [med(b/a for o,a,b in rows if o==key) for key in ["ab","ba"]]
        print(cohort, case, "A,B µs", *(round(med(t[i] for t in rows)/1e3,3) for i in [1,2]),
              "min,lo,med,hi,max,AB,BA %", *(round(100*(r-1),2) for r in [q[0],q[2],med(q),q[9],q[-1],*order]),
              "slower", sum(r>1 for r in q), "speedup", round(med(1/r for r in q),4), file=sys.stderr)


if __name__ == "__main__":
    data = json.loads(Path(sys.argv[1]).read_text())
    print("campaign\tpair\torder\tid\ta_raw_ns\ta_ns\ta_kept\tb_raw_ns\tb_ns\tb_kept\tchange_pct\tspeedup")
    for row in compare(data):
        print("\t".join(f"{x:.6f}" if isinstance(x,float) else str(x) for x in row))
