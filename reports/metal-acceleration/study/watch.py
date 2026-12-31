"""Sample background load on macOS, logging only aggregate activity."""
import datetime
from pathlib import Path
import subprocess
import sys
import time


def sample():
    """Summarize process CPU without retaining identifiers or command lines."""
    ps = subprocess.check_output(["ps", "-A", "-o", "%cpu=,ucomm="], text=True)
    total = own = compiler = other = 0.0
    count = 0
    for line in ps.splitlines():
        percent, name = line.split(None, 1)
        cpu = float(percent)
        total += cpu
        if name.startswith(("alternatives", "metal-")):
            own += cpu
        if name.startswith(("ntt", "bench_ntt", "kyet-ntt", "sumcheck-", "additive-", "field-", "polynomial-")):
            count += 1
            other += cpu
        if name.startswith(("rustc", "clang", "cc1", "swift-frontend")):
            compiler += cpu
    utc = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds")
    return [utc, round(total, 1), round(own, 1), count, round(other, 1), round(compiler, 1)]


def watch(args):
    """Observe a child for its lifetime, or sample until the named file exists."""
    print("utc\ttotal_pct\tworkload_pct\tother_count\tother_pct\tcompiler_pct", flush=True)
    until = args[0] == "--until"
    child = None if until else subprocess.Popen(args, stdout=sys.stderr, close_fds=False)
    deadline = time.monotonic() + 1800
    while True:
        print(*sample(), sep="\t", flush=True)
        if until:
            if Path(args[1]).exists() or time.monotonic() >= deadline:
                return
        elif child.poll() is not None:
            raise SystemExit(child.returncode)
        time.sleep(1)


if __name__ == "__main__":
    watch(sys.argv[1:])
