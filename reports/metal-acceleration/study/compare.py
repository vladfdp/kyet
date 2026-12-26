"""Compare single-call alternatives with CPU paths within one recorded revision."""
import csv
from pathlib import Path
import statistics
import sys
sys.path.insert(0,str(Path("benches").resolve()))
from metal_summary import read_samples


def baseline(case):
    """Match latency and throughput to a control for the same mathematical workload."""
    pieces=case.split("/")
    prefix="/".join(pieces[:-1])+"/"
    if pieces[0]=="dense":
        return "/".join(pieces[:3])+"/cpu/k0"
    if pieces[0]=="additive":
        if pieces[-1] in ("cpu-plan","upload"):
            return None
        return prefix+("cpu-fresh" if pieces[-1].endswith("-fresh") else "cpu")
    if pieces[0]=="round":
        return prefix+("message" if pieces[-1] in ("message","resident") else "cpu")
    if pieces[0]=="boolean":
        if pieces[-1] in ("dense","pack-call"):
            return prefix+"dense"
        return prefix+("sliced-cpu" if pieces[-1].startswith("sliced") else "packed-cpu")
    return prefix+"cpu"


def compare(root, stem, count):
    """Report pooled filtered ratios and per-process unfiltered ratios."""
    with (root/f"{stem}-summary.tsv").open() as f:
        summary={row['case']:row for row in csv.DictReader(f,delimiter="\t")}
    runs=[read_samples(root/f"{stem}-{i}.tsv")[1] for i in range(1,count+1)]
    for run in runs:
        assert run.keys()==summary.keys()
    def wall(case):
        return float(summary[case]["filtered_ns"])/1000
    def single(run,case):
        return statistics.median(v[0] for i,v in run[case].items() if i>0)
    print("case\tcontrol\tcontrol_us\twall_us\tgpu_us\tpeak_B\tspeedup\twins\t"+"\t".join(f"ratio{i+1}" for i in range(count)))
    for case, row in sorted(summary.items()):
        cpu=baseline(case)
        ratios=[single(run,cpu)/single(run,case) for run in runs] if cpu else []
        cols=[case,cpu or "-",f"{wall(cpu):.3f}" if cpu else "-",f"{wall(case):.3f}",f"{float(row['gpu_ns'])/1000:.3f}",row["peak_bytes"],
              f"{wall(cpu)/wall(case):.4f}" if cpu else "-",str(sum(x>1 for x in ratios)) if ratios else "-"]
        cols+= [f"{x:.4f}" for x in ratios] if cpu else ["-"]*count
        print("\t".join(cols))


if __name__=="__main__":
    compare(Path(sys.argv[1]),sys.argv[2],int(sys.argv[3]))
