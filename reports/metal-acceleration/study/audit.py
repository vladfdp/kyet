"""Cross-check campaign provenance, per-process ratios and the external-load veto."""
import csv
import json
from pathlib import Path
import statistics
import sys
sys.path.insert(0,str(Path("benches").resolve()))
from metal_summary import read_samples
from report import summarize


def validate(root):
    """Check all newly recorded calls and their selection from complete attempts."""
    for name in ("busy", "observed", "confirm", "first-rounds", "second-rounds", "rounds",
                 "interleave", "steady"):
        cases, count, measured = (103,8,9)
        if "rounds" in name:
            cases, count = 12, 6
        if name == "steady":
            cases, count, measured = 12, 6, 15
        if name == "interleave":
            cases, count, measured = 98, 6, 8
        cases_and_rows = [read_samples(root / f"{name}-{i}.tsv") for i in range(1,count+1)]
        assert all(peaks == cases_and_rows[0][0] for peaks, _ in cases_and_rows)
        runs = [run for _, run in cases_and_rows]
        assert all(len(run)==cases and run.keys()==runs[0].keys() for run in runs)
        assert all(set(samples)==set(range(measured+1)) for run in runs for samples in run.values())
        print(name,cases*count*measured)
    for i in (1,3,4,5,6):
        assert (root/f"observed-{i}.tsv").read_bytes()==(root/f"confirm-{i}.tsv").read_bytes()
    for study,count in [("m1-replace",3),("m1-steps",6),("m1-interleave",6),("m1-steady",6)]:
        records = json.loads((root/(study+".json")).read_text())
        ok = [item["samples"] for item in records if item["accepted"]]
        assert len(set(ok))==len(ok)==count
        for item in records:
            assert item["accepted"]==all(t[3]==0 and t[5]<=10 for t in item["load"])
            read_samples(root/item["samples"])
            if study=="m1-steady":
                warmups=[r for r in item["stderr"] if r.startswith("warmup")]
                assert len(warmups)==12
                assert all(int(r.split("measured_ns=")[1].split()[0])>=200_000_000 for r in warmups)
    records=json.loads((root/"fix-attempts.json").read_text())
    assert [r["slot"] for r in records if r["accepted"]]==list(range(1,13))
    for r in records:
        assert r["accepted"]==all(t[3]==0 and t[5]<=10 for t in r["load"])
        if not r["accepted"]:
            assert len(r["rejected"])==2
    data=[json.loads((root/(name+".json")).read_text()) for name in ("fix-busy","fix-overlap","fix")]
    for d in data:
        assert d["source"]==data[0]["source"] and d["settings"]==data[0]["settings"]
        assert len(d["runs"])==24
        assert [r["order"] for r in d["runs"][::2]]==["ab","ba","ba","ab"]*3
        assert all(len(r["samples"])==3 and all(len(s["iters"])==30 for s in r["samples"].values()) for r in d["runs"])
        print("retained",sum(v[2] for r in d["runs"] for v in summarize(r["samples"]).values()), "of 2160")
    for name in ("confirm-robust","interleave-compare","steady-compare"):
        with (root/(name+".tsv")).open() as f:
            for r in csv.DictReader(f,delimiter="\t"):
                ratios=[float(x) for k,x in r.items() if k.startswith("ratio")]
                assert abs(statistics.median(ratios)-float(r["median_ratio"]))<=1.1e-5
                assert abs(min(ratios)-float(r["min_ratio"]))<=1.1e-5
                assert abs(max(ratios)-float(r["max_ratio"]))<=1.1e-5
    print("ok")


if __name__=="__main__":
    validate(Path(sys.argv[1]))
