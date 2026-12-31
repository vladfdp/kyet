"""Launch paired evaluation again using existing checked binaries after a quiet interval."""
import fcntl
import os
from pathlib import Path
import subprocess
import sys
import time


def available():
    """Require under two loaded cores, no competing benchmarks and little compilation."""
    rows = subprocess.check_output(["ps", "-A", "-o", "%cpu=,ucomm="], text=True)
    total = 0.0
    for line in rows.splitlines():
        pct, name = line.split(None, 1)
        if name.startswith(("ntt", "bench_ntt", "kyet-ntt", "sumcheck-", "additive-", "field-", "polynomial-")):
            return False
        if name.startswith(("rustc", "clang", "cc1", "swift-frontend")) and float(pct) > 5:
            return False
        total += float(pct)
    return total < 200


def launch(old, new):
    """Reuse the two cached source exports and write a distinct set of Criterion samples."""
    new.mkdir()
    for path in ["a", "b", "a.tar", "b.tar"]:
        (new / path).symlink_to((old / path).resolve())
    study = Path(__file__).parent
    with open(f"/private/tmp/kyet-ae42fa2-{os.getuid()}.timing.lock", "a") as lock:
        deadline = time.monotonic() + 1800
        while time.monotonic() < deadline:
            fcntl.flock(lock, fcntl.LOCK_EX)
            ready = True
            for _ in range(6):
                if not available():
                    ready = False
                    break
                time.sleep(1)
            if ready:
                with (new / "load.tsv").open("w") as out:
                    subprocess.run([sys.executable, study / "watch.py", sys.executable, study / "fix.py", new],
                                   stdout=out, check=True, pass_fds=(lock.fileno(),))
                return
            fcntl.flock(lock, fcntl.LOCK_UN)
            time.sleep(4)
    raise SystemExit("No quiet slot found")


if __name__ == "__main__":
    launch(Path(sys.argv[1]), Path(sys.argv[2]))
