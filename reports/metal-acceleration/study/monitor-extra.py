"""Sample alternative benchmark executable names that are not hash-suffixed."""
import datetime
import subprocess
import time
from pathlib import Path

print("utc\tntt_processes\tntt_cpu_pct", flush=True)
for _ in range(1800):
    data = subprocess.check_output(["ps","-A","-o","%cpu=,ucomm="],text=True)
    values = [float(s.split()[0]) for s in data.splitlines() if s.split()[1].lower().startswith(("ntt", "kyet-ntt", "bench_ntt"))]
    print(datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="milliseconds"),len(values),round(sum(values),1), sep="\t",flush=True)
    if Path("target/bench-runs/m1-matched/fix.tsv").exists() and Path("target/bench-runs/m1-steps/rounds-6.tsv").exists():
        break
    time.sleep(1)
